//! What the Linux app does its own way: the microphone and the trash.
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::Sender;

/// Records until dropped.
pub struct Mic(Child);

impl Mic {
    pub fn open(tx: Sender<Vec<f32>>) -> Result<Mic, String> {
        let mut c = Command::new("parec")
            .args(["--raw", "--format=float32le", "--rate=16000", "--channels=1", "--latency-msec=40", "--client-name=Steno"])
            .stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
            .map_err(|e| format!("Cannot start parec (pulseaudio-utils): {e}"))?;
        let mut out = c.stdout.take().unwrap();
        std::thread::spawn(move || {
            let mut b = [0u8; crate::engine::RATE / 25 * 4]; // 40 ms
            while out.read_exact(&mut b).is_ok() {
                if tx.send(b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()).is_err() { break }
            }
        });
        Ok(Mic(c))
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn trash(p: &Path) -> Result<(), String> {
    use gtk::{gio, prelude::*};
    gio::File::for_path(p).trash(gio::Cancellable::NONE).map_err(|e| e.to_string())
}
