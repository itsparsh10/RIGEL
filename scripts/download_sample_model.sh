#!/bin/bash
# Download the starter sample model (~300 MB) into models/
set -e
cd "$(dirname "$0")/.."
mkdir -p models
URL="https://huggingface.co/HuggingFaceTB/SmolLM2-360M-Instruct-GGUF/resolve/main/SmolLM2-360M-Instruct-Q4_K_M.gguf"
OUT="models/SmolLM2-360M-Instruct-Q4_K_M.gguf"
if [ -f "$OUT" ]; then
  echo "Sample model already exists: $OUT"
  exit 0
fi
echo "Downloading RIGEL — MK-I sample model (~300 MB)..."
curl -L --continue-at - -o "$OUT" "$URL"
echo "Done. Place USB on any PC and double-click RIGEL.command / RIGEL.bat"
