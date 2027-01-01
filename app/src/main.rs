#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// The speech engine and the notes are the same code as in the Linux app.
#[path = "../../src/engine.rs"]
mod engine;
#[path = "../../src/notes.rs"]
mod notes;
mod platform;

use engine::{Engine, Event};
use notes::Note;
use serde::Serialize;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State, path::BaseDirectory};

struct Steno {
    engine: Engine,
    notes: Mutex<Vec<Note>>,
    lang: Mutex<String>, // of the recording
}

#[derive(Serialize, Clone)]
struct Shown { id: i64, lang: String, text: String, seconds: u64 }

#[derive(Serialize, Clone)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Heard {
    Live { text: String, level: f32 },
    Saved { id: i64 },
    Nothing { why: String },
}

fn on_engine(app: &AppHandle, ev: Event) {
    let s: State<Steno> = app.state();
    let heard = match ev {
        Event::Live { text, level } => Heard::Live { text, level },
        Event::Error(why) => Heard::Nothing { why },
        Event::Done { text, audio } => {
            let ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64;
            match notes::from_recording(ms, &s.lang.lock().unwrap(), text, &audio) {
                Err(why) => Heard::Nothing { why: why.into() },
                Ok(n) => {
                    let saved = n.save_audio(&audio).and_then(|_| n.save());
                    s.notes.lock().unwrap().insert(0, n);
                    if let Err(e) = saved { let _ = app.emit("heard", Heard::Nothing { why: format!("Could not save the note: {e}") }); }
                    Heard::Saved { id: ms }
                }
            }
        }
    };
    let _ = app.emit("heard", heard);
}

#[tauri::command]
fn load(s: State<Steno>, lang: String) {
    s.engine.load(&lang)
}
#[tauri::command]
fn start(s: State<Steno>, lang: String) {
    *s.lang.lock().unwrap() = lang.clone();
    s.engine.start(&lang, vec![])
}
#[tauri::command]
fn stop(s: State<Steno>) {
    s.engine.stop()
}
#[tauri::command]
fn find(s: State<Steno>, query: String) -> Vec<Shown> {
    notes::search(&s.notes.lock().unwrap(), &query).into_iter().map(|n| Shown { id: n.ms, seconds: n.seconds(), lang: n.lang, text: n.text }).collect()
}
#[tauri::command]
fn edit(s: State<Steno>, id: i64, text: String) -> Result<(), String> {
    let mut all = s.notes.lock().unwrap();
    let n = all.iter_mut().find(|n| n.ms == id).ok_or("This note is gone")?;
    n.text = text;
    n.save().map_err(|e| e.to_string())
}
#[tauri::command]
fn delete(s: State<Steno>, id: i64) -> Result<(), String> {
    let mut all = s.notes.lock().unwrap();
    all.iter().find(|n| n.ms == id).ok_or("This note is gone")?.trash()?;
    all.retain(|n| n.ms != id);
    Ok(())
}
#[tauri::command]
fn audio(s: State<Steno>, id: i64) -> Result<tauri::ipc::Response, String> {
    let wav = s.notes.lock().unwrap().iter().find(|n| n.ms == id).ok_or("This note is gone")?.wav();
    std::fs::read(wav).map(tauri::ipc::Response::new).map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            notes::set_dir(app.path().app_data_dir()?.join("notes"));
            let models = match std::env::var_os("STENO_MODELS") { Some(d) => d.into(), None => app.path().resolve("models", BaseDirectory::Resource)? };
            let h = app.handle().clone();
            app.manage(Steno { engine: Engine::new(models, move |ev| on_engine(&h, ev)), notes: Mutex::new(notes::load()), lang: Mutex::new("en".into()) });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![load, start, stop, find, edit, delete, audio])
        .run(tauri::generate_context!())
        .expect("Steno Notes could not start");
}
