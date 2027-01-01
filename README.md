# Steno

Hold a key, talk, release: the text lands in the app you are using. Works offline, in English and in Tamil mixed with English.

Three views: a notebook, a steno pad (one page per day) and a quick panel to search and paste what you said earlier.

While you hold the key:

![The floating pill](screenshots/pill.png)

Notebook, light and dark:

![Notebook, light](screenshots/notebook-light.png)
![Notebook, dark](screenshots/notebook-dark.png)

Steno pad:

![Steno pad](screenshots/steno-pad.png)

Quick panel:

![Quick panel](screenshots/quick-panel.png)

## Build

Needs Rust, GTK 4.14+, gtk4-layer-shell, wl-clipboard and pulseaudio-utils; on Wayland desktops other than Hyprland also wtype.

The speech engine is built from a copy next to this folder:

    git clone --depth 1 https://github.com/dkaraush/tinyasr
    git clone https://github.com/kannan983/steno
    cd steno
    cargo build --release
    ./install.sh

## Keys

Bind these commands in your desktop: `steno start` (key down), `steno stop` (key up), `steno panel`, `steno lang`, `steno`.

In the window: Ctrl+1 notebook, Ctrl+2 steno pad, Ctrl+3 quick panel, Ctrl+R record, Ctrl+L language, Ctrl+D dark or light, Ctrl+F search, Ctrl+P play, Ctrl+Shift+C copy, Ctrl+Delete delete, Alt+Left / Alt+Right previous / next day.

## Files

- Notes: `~/.local/share/steno/notes`, one `.txt` and one `.wav` each
- Your own words, one per line: `~/.config/steno/words.txt`

## What it is built on, and why

The full specification, with the status of every requirement, is in [SPEC.md](SPEC.md).

| Need | Choice | Why |
|---|---|---|
| Speech to text on the device | tinyasr | Small models (about 32 MB for English, 37 MB for Tamil), fast on a normal CPU, no GPU or server |
| English and Tamil | One model for each, switched by the user | The engine recognizes one language at a time; its Tamil model can also write English words |
| Programming language | Rust | The engine is a Rust library, so there is one small program and no Python |
| Window | GTK 4 | Native on Linux, and it draws Tamil script correctly |
| Floating pill and quick panel | gtk4-layer-shell | Sits above other windows without taking the focus |
| Microphone and playback | `parec`, `paplay` | Work with both PipeWire and PulseAudio |
| Text into other apps | Clipboard plus a paste key press | Works for any script, including Tamil |
| Storage | Plain `.txt` and `.wav` files | Easy to read, back up and move; no database |
| Dark and light mode | Two own colour palettes | Stays readable whatever the system theme is |

## Credits

Steno's speech recognition is **[tinyasr](https://github.com/dkaraush/tinyasr)** by [dkaraush](https://github.com/dkaraush) and its contributors, used unmodified under the [Apache License 2.0](https://github.com/dkaraush/tinyasr/blob/main/LICENSE). The library and its speech models do the hard part; thank you for making them open.

tinyasr in turn credits:

- [YODAS v3](https://huggingface.co/datasets/espnet/yodas3) (ESPnet, CC BY 3.0), the main training data of its models
- [Silero VAD](https://github.com/snakers4/silero-vad) (MIT), which detects when someone is speaking
