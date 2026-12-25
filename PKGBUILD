# Maintainer: nopox <nopox@users.noreply.github.com>
pkgname=nopox-launcher
pkgver=0.2.5
pkgrel=1
pkgdesc="Unified dark-glass Linux game launcher for Wayland / niri + iNiR (Steam, Proton/umu, PrismLauncher, aria2c)"
arch=('x86_64')
url="https://github.com/nopoxxx/nopoxLauncher"
license=('MIT')
depends=(
  'gtk3'
  'webkit2gtk-4.1'
  'sqlite'
  'openssl'
  'libayatana-appindicator'
)
makedepends=(
  'cargo'
  'nodejs'
  'pnpm'
)
optdepends=(
  'aria2: built-in torrent & download manager'
  'gamemode: CPU performance governor when launching games'
  'gamescope: microcompositor (FSR, HDR, VRR, resolution scaling)'
  'mangohud: in-game performance overlay'
  'umu-launcher: run Windows games with GE-Proton / Proton-CachyOS'
  'winetricks: 1-click DLL & runtime installation via Crash Doctor'
  'ludusavi: versioned save game backups'
  'grim: automatic screenshots when unlocking achievements'
  'wl-clipboard: copy screenshots directly to Wayland clipboard'
  'prismlauncher: Minecraft modpack integration'
  '7zip: automatic archive extraction (.zip/.7z)'
  'unrar: automatic archive extraction (.rar)'
)
options=('!lto')
source=()
sha256sums=()

build() {
  cd "$startdir"
  pnpm install --frozen-lockfile
  pnpm build
  cd src-tauri
  cargo build --release --locked
}

package() {
  cd "$startdir"
  install -Dm755 "src-tauri/target/release/nopox-launcher" "$pkgdir/usr/bin/nopox-launcher"
  install -Dm644 "src-tauri/icons/icon.png" "$pkgdir/usr/share/icons/hicolor/256x256/apps/nopox-launcher.png"
  sed 's|^Exec=.*|Exec=/usr/bin/nopox-launcher|' "nopox-launcher.desktop" \
    | install -Dm644 /dev/stdin "$pkgdir/usr/share/applications/nopox-launcher.desktop"
}
