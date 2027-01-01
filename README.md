# Steno

Hold a key, talk, release: the text lands in the app you are using. Works offline, in English and in Tamil mixed with English.

Three views: a notebook, a steno pad (one page per day) and a quick panel to search and paste what you said earlier.

There are two apps in this repository:

- **Steno for Linux:** dictates into any app, and keeps your notes.
- **Steno Notes for Windows and macOS** (new, in testing): open it, press Record, and talk. It keeps your notes, and does not type into other apps.

While you hold the key (Linux):

![The floating pill](screenshots/pill.png)

Notebook, light and dark:

![Notebook, light](screenshots/notebook-light.png)
![Notebook, dark](screenshots/notebook-dark.png)

Steno pad:

![Steno pad](screenshots/steno-pad.png)

Quick panel:

![Quick panel](screenshots/quick-panel.png)

Steno Notes on macOS and Windows:

![Steno Notes on macOS](screenshots/notes-macos.png)
![Steno Notes on Windows](screenshots/notes-windows.png)

## Download

Steno Notes for Windows and macOS: [Releases](https://github.com/kannan983/steno/releases). The apps are not signed yet; each release says how to open them. Steno for Linux is built from source, below.

## Build

    git clone https://github.com/kannan983/steno
    cd steno

**Steno for Linux** needs Rust, GTK 4.14+, gtk4-layer-shell, wl-clipboard and pulseaudio-utils; on Wayland desktops other than Hyprland also wtype.

    ./models.sh models        # speech engine and models, about 85 MB
    cargo build --release
    ./install.sh

**Steno Notes** needs Rust, Node.js and Tauri's [system requirements](https://tauri.app/start/prerequisites/). On Windows, run the first command in Git Bash.

    ./models.sh app/models
    cd app
    npx @tauri-apps/cli@2 build

## Keys

Bind these commands in your desktop: `steno start` (key down), `steno stop` (key up), `steno panel`, `steno lang`, `steno`.

In the window: Ctrl+1 notebook, Ctrl+2 steno pad, Ctrl+3 quick panel, Ctrl+R record, Ctrl+L language, Ctrl+D dark or light, Ctrl+F search, Ctrl+P play, Ctrl+Shift+C copy, Ctrl+Delete delete, Alt+Left / Alt+Right previous / next day.

## Files

- Notes: `~/.local/share/steno/notes`, one `.txt` and one `.wav` each
- Your own words, one per line: `~/.config/steno/words.txt`

## How it compares

Steno's speech engine against three sizes of Whisper, a speech model many offline dictation apps use, on one laptop:

![Steno needs the smallest download, the least memory and the least time; all three Whisper models get more words right](screenshots/comparison.svg)

**Steno is the smallest and fastest here, and Whisper makes fewer mistakes.** Steno suits quick notes on an ordinary computer. If accuracy matters most, a larger Whisper model is better.

<details><summary>How this was measured</summary>

- 73 English clips, 8 minutes in total, from LibriSpeech: people reading books aloud in a quiet room. Everyday speech and other accents will give different numbers.
- Intel i7-13700H, 4 threads, no GPU, January 2027. Whisper ran in whisper.cpp (c331e9c) with default settings; "large turbo" is large-v3-turbo-q5_0.
- Time includes loading the model once, and is the better of two runs (one run for large turbo), with the laptop in light use. Whisper works in 30-second windows, so short clips cost it extra time. A GPU would make it much faster.
- Memory is the peak of the speech engine alone, without Steno's window.
- Both outputs went through Whisper's English text normalizer before counting wrong words.
- Tamil has not been compared.

</details>

Other dictation apps, from their own pages in January 2027 ([Wispr Flow](https://wisprflow.ai/pricing), [its data controls](https://wisprflow.ai/data-controls), [Handy](https://github.com/cjpais/Handy)):

| | Steno | Wispr Flow | Handy |
|---|---|---|---|
| Speech is processed | On your device | In the cloud | On your device |
| Price | Free | Free with a weekly limit, or from $12 a month | Free |
| Open source | Yes, Apache 2.0 | No | Yes, MIT |
| Dictates into other apps | Linux only | Yes | Yes |
| Systems | Linux, Windows, macOS | Windows, macOS, Linux, iPhone, iPad, Android | Windows, macOS, Linux |
| Languages | English, Tamil with English | 100+ | Depends on the model chosen |

## Limits today, and what comes later

| | Steno for Linux | Steno Notes, Windows | Steno Notes, macOS |
|---|---|---|---|
| Record, edit, search and play back notes | Yes | Yes | Yes |
| Notebook, steno pad, dark and light mode | Yes | Yes | Yes |
| English, and Tamil with English | Yes | Yes | Yes |
| Dictate into other apps | Yes | Later | Later |
| Hold-to-talk key from anywhere | Hyprland; others set up their own | Later | Later |
| Floating pill over other apps | Yes, not on GNOME | Later | Later |
| Quick panel | Yes | Later | Later |
| Own word list | Yes | Later | Later |
| Signed installer | Not needed | Later: Windows shows a warning | Later: must be allowed in System Settings |
| Packages | Later: `.rpm`, `.deb` | `.exe` installer | `.dmg` |

Also planned: Android, then iOS. In every version:

- The language is chosen by hand, one per recording.
- In mixed speech, English words are often written in Tamil script, and some words are wrong. Check the text against the recording.
- Notes stay on one device. There is no sync.

## What it is built on, and why

The full specification, with the status of every requirement, is in [SPEC.md](SPEC.md).

| Need | Choice | Why |
|---|---|---|
| Speech to text on the device | tinyasr | Small models (about 32 MB for English, 37 MB for Tamil), fast on a normal CPU, no GPU or server |
| English and Tamil | One model for each, switched by the user | The engine recognizes one language at a time; its Tamil model can also write English words |
| Programming language | Rust | The engine is a Rust library, so there is one small program and no Python |
| Window on Windows and macOS | Tauri | One Rust app for both, small, and it can grow to phones |
| Window on Linux | GTK 4 | Native on Linux, and it draws Tamil script correctly |
| Floating pill and quick panel | gtk4-layer-shell | Sits above other windows without taking the focus |
| Microphone and playback | `parec`, `paplay` | Work with both PipeWire and PulseAudio |
| Text into other apps | Clipboard plus a paste key press | Works for any script, including Tamil |
| Storage | Plain `.txt` and `.wav` files | Easy to read, back up and move; no database |
| Dark and light mode | Two own colour palettes | Stays readable whatever the system theme is |

## Licence

Copyright 2027 kannan983. Steno is licensed under the [Apache License 2.0](LICENSE). The licences of everything it includes are in [THIRD-PARTY.md](THIRD-PARTY.md).

## Credits

Steno's speech recognition is **[tinyasr](https://github.com/dkaraush/tinyasr)** by [dkaraush](https://github.com/dkaraush) and its contributors, used unmodified under the [Apache License 2.0](https://github.com/dkaraush/tinyasr/blob/main/LICENSE). The library and its speech models do the hard part; thank you for making them open.

tinyasr in turn credits:

- [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (ESPnet, CC BY 3.0), the main training data of its models
- [Silero VAD](https://github.com/snakers4/silero-vad) (MIT), which detects when someone is speaking
