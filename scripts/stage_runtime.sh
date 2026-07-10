#!/usr/bin/env bash
# Copy llama-server + required libs into runtime/bin/ (slim production layout).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SRC="$ROOT/runtime/llama.cpp/build/bin"
DEST="$ROOT/runtime/bin"

if [ ! -f "$SRC/llama-server" ] && [ ! -f "$SRC/llama-server.exe" ]; then
  if [ -f "$DEST/llama-server" ] || [ -f "$DEST/llama-server.exe" ]; then
    echo "llama-server already staged in $DEST. Skipping staging."
    exit 0
  fi
  echo "ERROR: llama-server not built at $SRC"
  echo "Build llama.cpp first, then re-run this script."
  exit 1
fi

mkdir -p "$DEST"
echo "Staging llama runtime to $DEST ..."

if [ "$(uname)" = "Darwin" ]; then
  cp "$SRC/llama-server" "$DEST/"
  cp "$SRC"/lib*.dylib "$DEST/" 2>/dev/null || true
elif [ "$(uname)" = "Linux" ]; then
  cp "$SRC/llama-server" "$DEST/"
  cp "$SRC"/lib*.so* "$DEST/" 2>/dev/null || true
else
  cp "$SRC/llama-server.exe" "$DEST/" 2>/dev/null || cp "$SRC/llama-server" "$DEST/"
fi

chmod +x "$DEST"/llama-server* 2>/dev/null || true
echo "Done. $(du -sh "$DEST" | cut -f1) staged."
