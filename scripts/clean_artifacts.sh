#!/usr/bin/env bash
# Remove build artifacts and legacy duplicates. Safe to run anytime.
# Does NOT delete models, data, or llama-server binary.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

echo "Cleaning RIGEL — MK-I artifacts in $ROOT ..."

# Build caches (~13 GB)
rm -rf target/ launcher/target/

# Duplicate embedding caches (fastembed re-downloads into cache/ on next run)
rm -rf .fastembed_cache/ core/.fastembed_cache/

# Legacy Python launcher remnants
rm -rf launcher/__pycache__/ launcher/core/

# Stale logs (recreated on boot)
rm -f logs/*.log 2>/dev/null || true

# User data and SQLite databases (recreated on boot)
rm -f data/*.db data/*.db-journal data/*.db-wal data/*.db-shm 2>/dev/null || true

# Legacy config duplicates
rm -f config/chats.db
rm -f config/settings.json config/runtime.json config/theme.json config/hardware.json

# Frontend build info caches
rm -f frontend/*.tsbuildinfo 2>/dev/null || true

# Legacy launchers (use RIGEL.command / RIGEL.bat)
rm -f "Start macOS.command" Start\ Linux.sh Start\ Windows.bat

# Dev one-offs
rm -f check_braces.js check_braces2.js models_update.patch package-lock.json .DS_Store

# Empty legacy directories
rmdir database/ ai_models/ tests/ 2>/dev/null || true

# Redundant nested lockfile (workspace root Cargo.lock is canonical)
rm -f launcher/Cargo.lock

echo "Done. Reclaimable space freed."
echo "Rebuild: cargo build -p rigel-launcher --release"
