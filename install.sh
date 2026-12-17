#!/usr/bin/env sh
# Sentez Code kurulum betiği: kaynaktan derler ve ~/.cargo/bin içine kurar.
set -e
if ! command -v cargo >/dev/null 2>&1; then
  echo "Rust bulunamadı. Kuruluyor (rustup)…"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
  . "$HOME/.cargo/env"
fi
cargo install --path "$(dirname "$0")" --locked --force
echo
echo "Hazır! Başlatmak için: sentez"
echo "API anahtarı için: sentez login   (NVIDIA NIM anahtarı: https://build.nvidia.com)"
