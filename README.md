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

    cargo build --release
    ./install.sh

## Keys

Bind these commands in your desktop: `steno start` (key down), `steno stop` (key up), `steno panel`, `steno lang`, `steno`.

In the window: Ctrl+1 notebook, Ctrl+2 steno pad, Ctrl+3 quick panel, Ctrl+R record, Ctrl+L language, Ctrl+D dark or light, Ctrl+F search, Ctrl+P play, Ctrl+Shift+C copy, Ctrl+Delete delete, Alt+Left / Alt+Right previous / next day.

## Files

- Notes: `~/.local/share/steno/notes`, one `.txt` and one `.wav` each
- Your own words, one per line: `~/.config/steno/words.txt`
