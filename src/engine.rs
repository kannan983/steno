//! Microphone and speech recognition, on their own thread.
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use tinyasr::{Event as Asr, Models, Session, Word};

pub const RATE: usize = 16_000;
const CHUNK: usize = RATE / 25; // 40 ms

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
    pub fn new(emit: impl Fn(Event) + Send + 'static) -> Engine {
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::spawn(move || {
            let mut models = None;
            for cmd in rx {
                let r = match cmd {
                    Cmd::Load(lang) => load(&mut models, &lang).map(|_| None),
                    Cmd::Record { lang, words } => record(&mut models, &lang, &words, &flag, &emit).map(Some),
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

fn model_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("STENO_MODELS") {
        return d.into();
    }
    let user = gtk::glib::user_data_dir().join("steno/models");
    if user.exists() { user } else { "/usr/share/steno/models".into() }
}

// Only one language model is kept in memory.
fn load<'a>(slot: &'a mut Option<(String, Models)>, lang: &str) -> Result<&'a Models, String> {
    if slot.as_ref().is_none_or(|(l, _)| l != lang) {
        *slot = None;
        let d = model_dir();
        let file = if lang == "ta" { "ta-te-kn-ml.tzf" } else { "en-ru-uk.tzf" };
        let mut m = Models::load_file(d.join(file), d.join("silero_vad.onnx")).map_err(|e| format!("Speech model in {}: {e}", d.display()))?;
        m.set_para_file(Some(&d.join("tinypar.tpar")))?;
        m.set_threads(4);
        *slot = Some((lang.into(), m));
    }
    Ok(&slot.as_ref().unwrap().1)
}

fn record(
    models: &mut Option<(String, Models)>, lang: &str, words: &[String], stop: &AtomicBool, emit: &impl Fn(Event),
) -> Result<(String, Vec<f32>), String> {
    // The microphone opens first, so nothing is missed while a model loads.
    let mut mic = Command::new("parec")
        .args(["--raw", "--format=float32le", "--rate=16000", "--channels=1", "--latency-msec=40", "--client-name=Steno"])
        .stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
        .map_err(|e| format!("Cannot start parec (pulseaudio-utils): {e}"))?;
    let mut out = mic.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel::<Vec<f32>>();
    std::thread::spawn(move || {
        let mut b = [0u8; CHUNK * 4];
        while out.read_exact(&mut b).is_ok() {
            let x = b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
            if tx.send(x).is_err() { break }
        }
    });
    let r = listen(models, lang, words, stop, emit, &rx, &mut mic);
    let _ = mic.kill();
    let _ = mic.wait();
    r
}

fn listen(
    models: &mut Option<(String, Models)>, lang: &str, words: &[String], stop: &AtomicBool, emit: &impl Fn(Event),
    rx: &mpsc::Receiver<Vec<f32>>, mic: &mut std::process::Child,
) -> Result<(String, Vec<f32>), String> {
    let mut s = Session::new(load(models, lang)?, lang, Default::default())?;
    s.set_context_phrases(&words.iter().map(String::as_str).collect::<Vec<_>>(), 0.0);
    let (mut audio, mut sure, mut live) = (Vec::new(), Vec::new(), Vec::new());
    let mut stopped: Option<Instant> = None;
    loop {
        // Keep listening for a moment after the key is released: the last word is still in the sound buffer.
        if stop.load(SeqCst) && stopped.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(200) {
            let _ = mic.kill();
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(x) => {
                let level = x.iter().fold(0f32, |a, v| a.max(v.abs()));
                apply(s.push(&x), &mut sure, &mut live);
                audio.extend(x);
                emit(Event::Live { text: join(sure.iter().chain(&live)), level });
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    if audio.is_empty() && stopped.is_none() {
        return Err("No microphone found".into());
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
    use super::clean;
    #[test]
    fn fillers() {
        assert_eq!(clean("Um, send the report."), "Send the report.");
        assert_eq!(clean("Send the, uh, report, uh."), "Send the, report.");
        assert_eq!(clean("The umbrella hums.\nUh yes."), "The umbrella hums.\nYes.");
        assert_eq!(clean("Um."), "");
    }
}
