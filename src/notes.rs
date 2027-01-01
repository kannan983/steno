//! Notes on disk: <notes dir>/<time in ms>-<language>.txt, with the recording next to it as .wav.
//! Shared by the Linux app and the Tauri app.
use crate::engine::RATE;
use std::sync::OnceLock;
use std::{fs, io, path::PathBuf};

static DIR: OnceLock<PathBuf> = OnceLock::new();

/// Called once, before anything else here.
pub fn set_dir(d: PathBuf) {
    let _ = DIR.set(d);
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub ms: i64,
    pub lang: String,
    pub text: String,
}

impl Note {
    fn path(&self, ext: &str) -> PathBuf {
        DIR.get().expect("set_dir").join(format!("{}-{}.{ext}", self.ms, self.lang))
    }
    pub fn wav(&self) -> PathBuf {
        self.path("wav")
    }
    pub fn save(&self) -> io::Result<()> {
        write(self.path("txt"), self.text.as_bytes())
    }
    pub fn save_audio(&self, pcm: &[f32]) -> io::Result<()> {
        let n = pcm.len() as u32 * 2;
        let mut b = Vec::with_capacity(44 + n as usize);
        b.extend(b"RIFF");
        b.extend((36 + n).to_le_bytes());
        b.extend(b"WAVEfmt ");
        for v in [16u32, 0x0001_0001, RATE as u32, RATE as u32 * 2, 0x0010_0002] { b.extend(v.to_le_bytes()) } // mono, 16 bit
        b.extend(b"data");
        b.extend(n.to_le_bytes());
        for v in pcm { b.extend(((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()) }
        write(self.wav(), &b)
    }
    pub fn seconds(&self) -> u64 {
        fs::metadata(self.wav()).map_or(0, |m| m.len().saturating_sub(44) / (RATE as u64 * 2))
    }
    /// Moves the note to the system's trash, so it can be restored from there.
    pub fn trash(&self) -> Result<(), String> {
        for p in [self.path("txt"), self.wav()] {
            if p.exists() { crate::platform::trash(&p)? }
        }
        Ok(())
    }
}

/// The note for a finished recording, or what to tell the user when there is nothing worth keeping.
/// Speech that gave no text is kept for its audio; a tap of the key or silence is not.
pub fn from_recording(ms: i64, lang: &str, text: String, audio: &[f32]) -> Result<Note, &'static str> {
    let peak = audio.iter().fold(0f32, |a, v| a.max(v.abs()));
    if text.is_empty() && (peak < 0.02 || audio.len() < 2 * RATE) {
        return Err(if peak < 0.001 && audio.len() > RATE { "No sound from the microphone. Is it muted?" } else { "Didn't hear anything" });
    }
    Ok(Note { ms, lang: lang.into(), text })
}

/// The notes containing `q`, in any case.
pub fn search(notes: &[Note], q: &str) -> Vec<Note> {
    let q = q.trim().to_lowercase();
    notes.iter().filter(|n| n.text.to_lowercase().contains(&q)).cloned().collect()
}

// Written to a temporary file first: a crash never leaves half a note.
fn write(path: PathBuf, data: &[u8]) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data)?;
    fs::rename(tmp, path)
}

/// Newest first.
pub fn load() -> Vec<Note> {
    let mut v: Vec<Note> = fs::read_dir(DIR.get().expect("set_dir")).into_iter().flatten().flatten().filter_map(|e| {
        let p = e.path();
        if p.extension()? != "txt" { return None }
        let (ms, lang) = p.file_stem()?.to_str()?.split_once('-')?;
        Some(Note { ms: ms.parse().ok()?, lang: lang.into(), text: fs::read_to_string(&p).ok()? })
    }).collect();
    v.sort_by_key(|n| -n.ms);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(ms: i64, text: &str) -> Note {
        set_dir(std::env::temp_dir().join(format!("steno-test-{}", std::process::id())));
        Note { ms, lang: "ta".into(), text: text.into() }
    }

    #[test]
    fn n5_an_edited_note_is_read_back() {
        let mut n = note(1_000, "first");
        n.save().unwrap();
        n.text = "நாளைக்கு meeting\nsecond line".into();
        n.save().unwrap();
        assert!(load().contains(&n));
    }
    #[test]
    fn n7_a_half_written_file_is_not_a_note() {
        note(2_000, "whole").save().unwrap();
        fs::write(note(2_001, "").path("tmp"), "hal").unwrap();
        let all = load();
        assert!(all.iter().any(|n| n.ms == 2_000) && !all.iter().any(|n| n.ms == 2_001));
    }
    #[test]
    fn n4_search_ignores_case_and_finds_tamil() {
        let all = [note(1, "Call the Bank"), note(2, "நாளைக்கு client meeting"), note(3, "milk")];
        let ids = |q| search(&all, q).iter().map(|n| n.ms).collect::<Vec<_>>();
        assert_eq!(ids("bank "), [1]);
        assert_eq!(ids("நாளை"), [2]);
        assert_eq!(ids(""), [1, 2, 3]);
        assert!(ids("zebra").is_empty());
    }
    #[test]
    fn n4_recording_is_a_valid_wav() {
        let n = note(3_000, "");
        n.save_audio(&vec![0.5; RATE * 2]).unwrap();
        let b = fs::read(n.wav()).unwrap();
        assert_eq!((&b[0..4], &b[8..16], b.len()), (&b"RIFF"[..], &b"WAVEfmt "[..], 44 + RATE * 4));
        assert_eq!(n.seconds(), 2);
    }
    #[test]
    fn d6_a_tap_or_silence_makes_no_note() {
        assert!(from_recording(1, "en", "".into(), &[0.5; RATE / 2]).is_err());
        assert!(from_recording(1, "en", "".into(), &vec![0.001; RATE * 5]).is_err());
    }
    #[test]
    fn d7_speech_without_text_keeps_the_recording() {
        assert!(from_recording(1, "ta", "".into(), &vec![0.5; RATE * 5]).is_ok());
    }
    #[test]
    fn d5_text_always_makes_a_note() {
        assert_eq!(from_recording(7, "en", "Yes.".into(), &[0.01; 100]).unwrap().text, "Yes.");
    }
}
