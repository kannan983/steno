//! Notes on disk: <data dir>/steno/notes/<time in ms>-<language>.txt, with the recording next to it as .wav.
use crate::engine::RATE;
use gtk::{gio, glib, prelude::*};
use std::{fs, io, path::PathBuf};

#[derive(Clone)]
pub struct Note {
    pub ms: i64,
    pub lang: String,
    pub text: String,
}

fn dir() -> PathBuf {
    glib::user_data_dir().join("steno/notes")
}

impl Note {
    fn path(&self, ext: &str) -> PathBuf {
        dir().join(format!("{}-{}.{ext}", self.ms, self.lang))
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
    /// Moves the note to the desktop's trash, so it can be restored from there.
    pub fn trash(&self) -> Result<(), glib::Error> {
        for p in [self.path("txt"), self.wav()] {
            if p.exists() { gio::File::for_path(p).trash(gio::Cancellable::NONE)? }
        }
        Ok(())
    }
    pub fn time(&self) -> glib::DateTime {
        glib::DateTime::from_unix_local(self.ms / 1000).unwrap()
    }
    pub fn day(&self) -> String {
        self.time().format("%Y-%m-%d").unwrap().into()
    }
}

// Written to a temporary file first: a crash never leaves half a note.
fn write(path: PathBuf, data: &[u8]) -> io::Result<()> {
    fs::create_dir_all(dir())?;
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data)?;
    fs::rename(tmp, path)
}

/// Newest first.
pub fn load() -> Vec<Note> {
    let mut v: Vec<Note> = fs::read_dir(dir()).into_iter().flatten().flatten().filter_map(|e| {
        let p = e.path();
        if p.extension()? != "txt" { return None }
        let (ms, lang) = p.file_stem()?.to_str()?.split_once('-')?;
        Some(Note { ms: ms.parse().ok()?, lang: lang.into(), text: fs::read_to_string(&p).ok()? })
    }).collect();
    v.sort_by_key(|n| -n.ms);
    v
}
