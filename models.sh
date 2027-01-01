#!/bin/sh
# Fetches the speech engine's source (next to this folder) and the speech models into the folder given.
set -e
rev=388ffb2
cd "$(dirname "$0")"
if [ ! -d ../tinyasr ]; then
  git clone -q --filter=blob:none --no-checkout https://github.com/dkaraush/tinyasr ../tinyasr
  git -C ../tinyasr sparse-checkout set --no-cone /src /Cargo.toml /LICENSE
  git -C ../tinyasr checkout -q "$rev"
fi
mkdir -p "$1"
for m in en-ru-uk.tzf ta-te-kn-ml.tzf silero_vad.onnx tinypar.tpar; do
  [ -f "$1/$m" ] && continue
  curl -fsSL --retry 3 "https://raw.githubusercontent.com/dkaraush/tinyasr/$rev/models/$m.gz" | gunzip -c > "$1/$m.part"
  mv "$1/$m.part" "$1/$m"
done
