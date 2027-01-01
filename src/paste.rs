//! Puts text on the clipboard and into the focused app.
use std::io::Write;
use std::process::{Command, Stdio};

pub fn copy(text: &str) -> Result<(), String> {
    put(text, &[])?;
    // Shift+Insert (below) pastes this one in terminals
    if hyprland() { Ok(()) } else { put(text, &["--primary"]) }
}

fn hyprland() -> bool {
    std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
}

fn put(text: &str, args: &[&str]) -> Result<(), String> {
    let run = || {
        let mut c = Command::new("wl-copy").args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        c.stdin.take().unwrap().write_all(text.as_bytes())?;
        c.wait()
    };
    match run() {
        Ok(s) if s.success() => Ok(()),
        Ok(_) => Err("wl-copy failed".into()),
        Err(e) => Err(format!("Cannot run wl-copy (wl-clipboard): {e}")),
    }
}

/// Presses the paste keys in the focused app. False: this desktop has no way to do it, the user pastes by hand.
pub fn press() -> bool {
    if hyprland() {
        let win = Command::new("hyprctl").args(["activewindow", "-j"]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase()).unwrap_or_default();
        let class = win.split("\"class\": \"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("");
        let term = ["ghostty", "alacritty", "kitty", "foot", "konsole", "wezterm", "term", "tui."].iter().any(|t| class.contains(t));
        let mods = if term { "CTRL SHIFT" } else { "CTRL" };
        let key = |state| format!("hl.dispatch(hl.dsp.send_key_state({{ mods = \"{mods}\", key = \"V\", state = \"{state}\" }}))");
        let lua = format!("{} hl.timer(function() {} end, {{ timeout = 50, type = \"oneshot\" }})", key("down"), key("up"));
        return ok(Command::new("hyprctl").args(["eval", &lua]));
    }
    ok(Command::new("wtype").args(["-M", "shift", "-s", "60", "-k", "Insert", "-m", "shift"]))
}

fn ok(c: &mut Command) -> bool {
    c.stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}
