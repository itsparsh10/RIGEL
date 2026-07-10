#!/usr/bin/env bash
# Download Qwen2.5-1.5B-Instruct (Q4_K_M) — recommended upgrade from 0.5B for memory recall.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
MODELS_DIR="${ROOT}/models"
FILENAME="Qwen2.5-1.5B-Instruct-Q4_K_M.gguf"
DEST="${MODELS_DIR}/${FILENAME}"

# Official Qwen GGUF repo (q4_k_m ≈ 1.0 GB)
URL="https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf"

mkdir -p "${MODELS_DIR}"

if [[ -f "${DEST}" ]]; then
  SIZE=$(stat -f%z "${DEST}" 2>/dev/null || stat -c%s "${DEST}")
  if [[ "${SIZE}" -gt 900000000 ]]; then
    echo "Model already present: ${DEST} ($(du -h "${DEST}" | cut -f1))"
    exit 0
  fi
  echo "Incomplete download detected — resuming..."
fi

echo "Downloading ${FILENAME} to ${MODELS_DIR} ..."
echo "Source: ${URL}"
echo "Size: ~1.0 GB — this may take a few minutes."

curl -L --fail --continue-at - \
  -o "${DEST}.partial" \
  "${URL}"

mv "${DEST}.partial" "${DEST}"
echo "Done: ${DEST}"
ls -lh "${DEST}"
