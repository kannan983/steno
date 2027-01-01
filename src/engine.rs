//! Recording and speech recognition, on their own thread. Shared by the Linux app and the Tauri app.
use crate::platform::Mic;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use tinyasr::{Event as Asr, Models, Session, Word};

pub const RATE: usize = 16_000;

pub enum Event {
    Live { text: String, level: f32 },
    Done { text: String, audio: Vec<f32> },
    Error(String),
}

enum Cmd {
    Load(String),
    Record { lang: String, words: Vec<String> },
}

pub struct Engine {
    tx: mpsc::Sender<Cmd>,
    stop: Arc<AtomicBool>,
}

impl Engine {
    pub fn new(dir: PathBuf, emit: impl Fn(Event) + Send + 'static) -> Engine {
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::spawn(move || {
            let mut models = None;
            for cmd in rx {
                let r = match cmd {
                    Cmd::Load(lang) => load(&mut models, &dir, &lang).map(|_| None),
                    Cmd::Record { lang, words } => record(&mut models, &dir, &lang, &words, &flag, &emit).map(Some),
                };
                match r {
                    Ok(Some((text, audio))) => emit(Event::Done { text, audio }),
                    Ok(None) => {}
                    Err(e) => emit(Event::Error(e)),
                }
            }
        });
        Engine { tx, stop }
    }
    pub fn load(&self, lang: &str) {
        let _ = self.tx.send(Cmd::Load(lang.into()));
    }
    pub fn start(&self, lang: &str, words: Vec<String>) {
        self.stop.store(false, SeqCst);
        let _ = self.tx.send(Cmd::Record { lang: lang.into(), words });
    }
    pub fn stop(&self) {
        self.stop.store(true, SeqCst);
    }
}

// Only one language model is kept in memory.
fn load<'a>(slot: &'a mut Option<(String, Models)>, d: &Path, lang: &str) -> Result<&'a Models, String> {
    if slot.as_ref().is_none_or(|(l, _)| l != lang) {
        *slot = None;
        let file = if lang == "ta" { "ta-te-kn-ml.tzf" } else { "en-ru-uk.tzf" };
        let mut m = Models::load_file(d.join(file), d.join("silero_vad.onnx")).map_err(|e| format!("Speech model in {}: {e}", d.display()))?;
        m.set_para_file(Some(&d.join("tinypar.tpar")))?;
        m.set_threads(4);
        *slot = Some((lang.into(), m));
    }
    Ok(&slot.as_ref().unwrap().1)
}

fn record(
    models: &mut Option<(String, Models)>, dir: &Path, lang: &str, words: &[String], stop: &AtomicBool, emit: &impl Fn(Event),
) -> Result<(String, Vec<f32>), String> {
    // The microphone opens first, so nothing is missed while a model loads.
    let (tx, rx) = mpsc::channel();
    let mut mic = Some(Mic::open(tx)?);
    let m = load(models, dir, lang)?;
    let began = Instant::now();
    let mut stopped: Option<Instant> = None;
    let mut heard = false;
    let next = || loop {
        // Keep listening for a moment after the key is released: the last word is still in the sound buffer.
        if stop.load(SeqCst) && stopped.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(200) { mic = None }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(x) => { heard = true; return Ok(Some(x)) }
            Err(mpsc::RecvTimeoutError::Timeout) if !heard && began.elapsed() > Duration::from_secs(5) => return Err("The microphone sends no sound".into()),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) if !heard && stopped.is_none() => return Err("No microphone found".into()),
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(None),
        }
    };
    transcribe(m, lang, words, next, emit)
}

/// Recognizes the audio that `next` gives, until it gives None.
fn transcribe(
    m: &Models, lang: &str, words: &[String], mut next: impl FnMut() -> Result<Option<Vec<f32>>, String>, emit: &impl Fn(Event),
) -> Result<(String, Vec<f32>), String> {
    let mut s = Session::new(m, lang, Default::default())?;
    s.set_context_phrases(&words.iter().map(String::as_str).collect::<Vec<_>>(), 0.0);
    let (mut audio, mut sure, mut live) = (Vec::new(), Vec::new(), Vec::new());
    while let Some(x) = next()? {
        let level = x.iter().fold(0f32, |a, v| a.max(v.abs()));
        apply(s.push(&x), &mut sure, &mut live);
        audio.extend(x);
        emit(Event::Live { text: join(sure.iter().chain(&live)), level });
    }
    apply(s.finish(), &mut sure, &mut live);
    let text = join(sure.iter());
    let text = text.strip_suffix(".'").map_or(text.clone(), |t| format!("{t}.")); // the Tamil model often ends this way
    Ok((if lang == "en" { clean(&text) } else { text }, audio))
}

fn apply(ev: Vec<Asr>, sure: &mut Vec<Word>, live: &mut Vec<Word>) {
    for e in ev {
        match e {
            Asr::Commit(w) => { sure.extend(w); live.clear() }
            Asr::Replace(w) => { *sure = w; live.clear() }
            Asr::Partial { open, tail } => { *live = open; live.extend(tail) }
            Asr::Eou { .. } => {}
        }
    }
}

fn join<'a>(words: impl Iterator<Item = &'a Word>) -> String {
    let mut s = String::new();
    for w in words {
        if !(w.join || s.is_empty() || s.ends_with('\n')) { s.push(' ') }
        s.push_str(&w.text);
    }
    s
}

/// Drops "um", "uh" and the like, and keeps the sentence's capital letter.
fn clean(s: &str) -> String {
    let mut out = String::new();
    let mut capital = false;
    for piece in s.split_inclusive([' ', '\n']) {
        let w = piece.trim();
        let bare = w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
        if matches!(bare.as_str(), "um" | "umm" | "uh" | "uhh" | "uhm" | "erm" | "hmm") {
            capital |= w.chars().next().is_some_and(char::is_uppercase);
            if w.ends_with(['.', '?', '!']) {  // "done, uh." -> "done."
                let keep = out.trim_end().trim_end_matches(',').len();
                out.truncate(keep);
                if !out.is_empty() && !out.ends_with(['.', '?', '!']) { out.push(w.chars().last().unwrap()) }
                out.push(' ');
            }
            if piece.ends_with('\n') { out.push('\n') }
            continue;
        }
        if std::mem::take(&mut capital) {
            let mut c = piece.chars();
            if let Some(f) = c.next() { out.extend(f.to_uppercase()); out.push_str(c.as_str()) }
        } else {
            out.push_str(piece)
        }
    }
    out.trim().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs the speech models: STENO_MODELS=<folder> cargo test
    fn hear(file: &str, lang: &str) -> String {
        let dir = std::env::var_os("STENO_MODELS").expect("set STENO_MODELS to the folder with the speech models");
        let wav = std::fs::read(Path::new(env!("STENO_TESTS")).join(file)).unwrap();
        let data = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
        let pcm: Vec<f32> = wav[data..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        let mut chunks = pcm.chunks(RATE / 25).map(<[f32]>::to_vec);
        let mut slot = None;
        let m = load(&mut slot, Path::new(&dir), lang).unwrap();
        transcribe(m, lang, &[], || Ok(chunks.next()), &|_| {}).unwrap().0
    }
    #[test]
    fn s1_english() {
        let t = hear("en.wav", "en").to_lowercase();
        for w in ["quilter", "apostle", "middle classes", "glad to welcome"] { assert!(t.contains(w), "{w:?} not in {t:?}") }
    }
    #[test]
    fn s2_tamil() {
        let t = hear("ta.wav", "ta");
        for w in ["கலெக்டர்", "திருநெல்வேலி", "உத்தரவிட்டார்"] { assert!(t.contains(w), "{w:?} not in {t:?}") }
        assert!(!t.ends_with('\''));
    }
    #[test]
    fn s4_fillers() {
        assert_eq!(clean("Um, send the report."), "Send the report.");
        assert_eq!(clean("Send the, uh, report, uh."), "Send the, report.");
        assert_eq!(clean("The umbrella hums.\nUh yes."), "The umbrella hums.\nYes.");
        assert_eq!(clean("Um."), "");
    }
}
