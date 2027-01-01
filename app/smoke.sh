#!/bin/bash
# CI: installs the built app as a user would, opens it with sample notes and takes screenshots in ./shots.
set -e
cd "$(dirname "$0")/.."
mkdir -p shots
id=io.github.kannan983.steno-notes
if [ "$RUNNER_OS" = Windows ]; then data="$APPDATA/$id"; else data="$HOME/Library/Application Support/$id"; fi
mkdir -p "$data/notes"
now=$(date +%s)
printf 'Milk, bread and vegetables on the way home.' > "$data/notes/$((now - 7200))000-en.txt"
printf 'நாளைக்கு காலையில 10 மணிக்கு client meeting இருக்கு, presentation ready பண்ணணும்.' > "$data/notes/$((now - 3600))000-ta.txt"
printf 'Send the project report to my manager before the meeting tomorrow morning. Also restart the Docker container and check the server logs.' > "$data/notes/$((now - 60))000-en.txt"
cp tests/en.wav "$data/notes/$((now - 60))000-en.wav"

if [ "$RUNNER_OS" = Windows ]; then
  app/target/release/bundle/nsis/*.exe //S
  exe=$(find "$LOCALAPPDATA/Steno Notes" -iname 'steno-notes.exe' | head -1)
  find "$LOCALAPPDATA/Steno Notes" -type f | head -20
  "$exe" & 
  shot() { powershell -Command "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; \$b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; \$i=New-Object System.Drawing.Bitmap \$b.Width,\$b.Height; [System.Drawing.Graphics]::FromImage(\$i).CopyFromScreen(0,0,0,0,\$i.Size); \$i.Save('shots/$1.png')"; }
  sleep 12; shot open
  powershell -Command "Get-Process steno-notes | Format-List Name,WorkingSet64,Responding"
  powershell -Command "Add-Type -AssemblyName System.Windows.Forms; \$w=New-Object -ComObject WScript.Shell; [void]\$w.AppActivate('Steno Notes'); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait('^2')"
  sleep 2; shot pad
  powershell -Command "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait('^r')"
  sleep 1; shot record
  powershell -Command "if (-not (Get-Process steno-notes -ErrorAction SilentlyContinue)) { exit 1 }"
else
  hdiutil attach -quiet -mountpoint /tmp/steno app/target/universal-apple-darwin/release/bundle/dmg/*.dmg
  cp -R "/tmp/steno/Steno Notes.app" /Applications/
  codesign --verify --deep --strict -v "/Applications/Steno Notes.app"
  lipo -archs "/Applications/Steno Notes.app/Contents/MacOS/"*
  ls -l "/Applications/Steno Notes.app/Contents/Resources" "/Applications/Steno Notes.app/Contents/Resources/models"
  plutil -p "/Applications/Steno Notes.app/Contents/Info.plist" | grep -i microphone
  open "/Applications/Steno Notes.app"
  sleep 12; screencapture -x shots/open.png || true
  ps -axo rss,comm | grep -i "steno-notes" | grep -v grep
fi
