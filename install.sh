#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_SRC="$SCRIPT_DIR/nopox-launcher"
if [[ ! -f "$BIN_SRC" && -f "$SCRIPT_DIR/src-tauri/target/release/nopox-launcher" ]]; then
  BIN_SRC="$SCRIPT_DIR/src-tauri/target/release/nopox-launcher"
fi
ICON_SRC="$SCRIPT_DIR/icon.png"
if [[ ! -f "$ICON_SRC" && -f "$SCRIPT_DIR/src-tauri/icons/icon.png" ]]; then
  ICON_SRC="$SCRIPT_DIR/src-tauri/icons/icon.png"
fi

mkdir -p "$HOME/.local/bin" \
         "$HOME/.local/share/icons/hicolor/256x256/apps" \
         "$HOME/.local/share/applications"

install -m 755 "$BIN_SRC" "$HOME/.local/bin/nopox-launcher"
install -m 644 "$ICON_SRC" "$HOME/.local/share/icons/hicolor/256x256/apps/nopox-launcher.png"
sed "s|^Exec=.*|Exec=$HOME/.local/bin/nopox-launcher|" "$SCRIPT_DIR/nopox-launcher.desktop" \
  > "$HOME/.local/share/applications/nopox-launcher.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$HOME/.local/share/applications" || true
fi

echo "Installed nopoxLauncher to $HOME/.local/bin/nopox-launcher"
echo "Desktop entry: $HOME/.local/share/applications/nopox-launcher.desktop"
