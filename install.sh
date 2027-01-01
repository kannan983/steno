#!/bin/sh
# Installs Steno for the current user: program, speech models, app launcher entry.
set -e
cd "$(dirname "$0")"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
mkdir -p ~/.local/bin "$data/steno/models" "$data/applications"
./models.sh "$data/steno/models"
install -m755 target/release/steno ~/.local/bin/steno
cat > "$data/applications/.steno.tmp" <<D
[Desktop Entry]
Type=Application
Name=Steno
Comment=Dictation and voice notes
Exec=$HOME/.local/bin/steno
Icon=audio-input-microphone
Categories=Utility;
StartupWMClass=io.github.kannan983.Steno
D
mv "$data/applications/.steno.tmp" "$data/applications/io.github.kannan983.Steno.desktop"
echo "Installed. Start it with: steno"
