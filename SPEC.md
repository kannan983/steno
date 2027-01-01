# Steno specification

## Purpose

Turn speech into text quickly and privately. Open Steno or hold a key, talk, and the words are saved as a note or typed into the app in use.

## Principles

1. **Private:** audio and text stay on the device. Steno makes no network connections.
2. **Light:** no CPU use when idle, and a small memory footprint.
3. **Simple:** one action to record, and nothing to set up first.
4. **No lost words:** the recording is kept with the note, so a wrong transcription can be checked.
5. **Open files:** notes are plain text and WAV files that any program can read.

## Two apps

| | Steno for Linux | Steno Notes |
|---|---|---|
| Systems | Fedora, Debian, Ubuntu | Windows, macOS, Android, iOS |
| Dictates into other apps | Yes | No |
| Notebook and steno pad | Yes | Yes |
| Built with | Rust, GTK 4 | Rust, Tauri |
| Status | Working on Hyprland | Windows and macOS in testing; phones planned |

## Requirements

Status: **done** = built and checked, **partly** = works with the limits given, **planned** = not built.

### Dictation (Linux)

| ID | Requirement | Status |
|---|---|---|
| D1 | Holding a key records; releasing it puts the text into the focused app | Partly: pastes by itself on Hyprland and on desktops where `wtype` works. Elsewhere the text is copied and the user pastes it |
| D2 | A floating pill shows the sound level, the live text and the language | Partly: needs a desktop with layer-shell, so not GNOME |
| D3 | The pill never takes the focus from the app being dictated into | Done |
| D4 | Text from a 10-second recording arrives within 1 second of releasing the key | Done: about 0.5 s on an Intel i7-13700H |
| D5 | Every dictation is also saved as a note | Done |
| D6 | A tap of the key, or silence, creates no note | Done, tested automatically |
| D7 | If speech gives no text, the recording is still saved | Done, tested automatically |

### Speech

| ID | Requirement | Status |
|---|---|---|
| S1 | English | Done |
| S2 | Tamil mixed with English | Partly: understandable, but English words are often written in Tamil script and some words are wrong |
| S3 | The user picks the language, and the choice is remembered | Done |
| S4 | "Um", "uh" and similar are removed from English text | Done |
| S5 | The user can list their own words to improve recognition | Built, effect not yet measured |
| S6 | Only one language model is in memory at a time | Done |

### Notes

| ID | Requirement | Status |
|---|---|---|
| N1 | Notebook: a list of notes with an editor | Done |
| N2 | Steno pad: one page per day, time on the left, text on the right | Done |
| N3 | Quick panel: search earlier notes and paste one again, by keyboard only | Done |
| N4 | Search, edit, copy, delete and play back | Done |
| N5 | Edits are saved as they are typed | Done |
| N6 | Deleted notes go to the system trash | Done |
| N7 | A crash while saving never leaves half a file | Done by design: each file is written under a temporary name, then renamed |

### Look

| ID | Requirement | Status |
|---|---|---|
| L1 | Light and dark mode: follows the system until the user picks one | Done |
| L2 | Readable whatever system theme is in use | Done: checked with Breeze dark |
| L3 | Tamil text is shaped correctly and sits on the ruled lines | Done |
| L4 | Every main action has a keyboard shortcut | Done |

### Packages and platforms

| ID | Requirement | Status |
|---|---|---|
| P1 | `.rpm` for Fedora, `.deb` for Debian and Ubuntu | Planned |
| P2 | Hold-to-talk on GNOME | Planned |
| P3 | Steno Notes for Windows | In testing: not yet tried on a real PC |
| P4 | Steno Notes for macOS | In testing: not yet tried on a real Mac |
| P7 | Steno Notes for Android | Planned |
| P5 | Steno Notes for iOS | Planned: needs a paid Apple developer account |
| P6 | Builds published on GitHub Releases, with the licences of everything they contain | Planned |

## Not in scope

- Accounts, sync or cloud transcription
- Rewriting or summarizing notes with AI
- Detecting the language automatically
- Dictating into other apps on Windows, macOS, Android or iOS

## Data

| What | Where (Linux) | Format |
|---|---|---|
| Notes | `~/.local/share/steno/notes` | `<time in ms>-<language>.txt`, UTF-8 |
| Recordings | Next to the note, same name | `.wav`, 16 kHz, mono, 16-bit |
| Settings | `~/.config/steno` | One small text file each: `lang`, `view`, `theme`, `words.txt` |

## Testing

Work is test first:

1. Write a test named after the requirement, and see it fail.
2. Write the code that makes it pass.
3. Change the status in this file in the same commit.

The tests run on Linux, Windows and macOS for every push. They cover S1, S2, S4, D5, D6, D7, N4 (search, recordings), N5, N7 and the conversion of microphone sound. The speech tests use one real English and one real Tamil recording.

    ./models.sh models
    STENO_MODELS="$PWD/models" cargo test --release

Windows, shortcuts, pasting and the look are still checked by hand.
