#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_SRC="$ROOT_DIR/yoru-gpui/target/release/yoru"

if [ ! -f "$BIN_SRC" ]; then
  echo "Building Yoru release binary..."
  cargo build --release --manifest-path "$ROOT_DIR/yoru-gpui/Cargo.toml" -p yoru
fi

install -Dm755 "$BIN_SRC" "$HOME/.local/bin/yoru"
install -Dm644 "$ROOT_DIR/yoru-gpui/assets/yoru-logo.png" "$HOME/.local/share/icons/hicolor/512x512/apps/yoru.png"
install -Dm644 "$ROOT_DIR/yoru-gpui/assets/yoru-logo.png" "$HOME/.local/share/icons/hicolor/256x256/apps/yoru.png"
install -Dm644 "$ROOT_DIR/yoru-gpui/assets/yoru-logo.png" "$HOME/.local/share/pixmaps/yoru.png"
install -Dm644 "$ROOT_DIR/yoru-gpui/assets/yoru-logo.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/yoru.svg"
install -Dm644 "$ROOT_DIR/yoru.desktop" "$HOME/.local/share/applications/yoru.desktop"
sed -i "s|^Exec=.*|Exec=$HOME/.local/bin/yoru|" "$HOME/.local/share/applications/yoru.desktop"
sed -i "s|^Icon=.*|Icon=$HOME/.local/share/icons/hicolor/256x256/apps/yoru.png|" "$HOME/.local/share/applications/yoru.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
fi

echo "Yoru installed to ~/.local/bin/yoru"
