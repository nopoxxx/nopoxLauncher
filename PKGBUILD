# Maintainer: nopox <nopoxxx@users.noreply.github.com>
pkgname=yoru
pkgver=1.0.0
pkgrel=1
pkgdesc="Yoru — native Rust GPU game launcher for Linux (GPUI / Vulkan / Wayland)"
arch=('x86_64')
url="https://github.com/nopoxxx/yoru"
license=('MIT')
depends=(
  'vulkan-icd-loader'
  'wayland'
  'libxkbcommon'
  'fontconfig'
  'pipewire'
  'sqlite'
)
optdepends=(
  'umu-launcher: run Windows games via Proton outside Steam'
  'gamemode: automatic performance governor for games'
  'gamescope: micro-compositor for FSR, HDR and resolution scaling'
  'mangohud: Vulkan/OpenGL performance HUD overlay'
  'aria2: background downloads and torrent queue'
  'prismlauncher: native Minecraft instance integration'
  'ludusavi: automated save game backups'
)
makedepends=('cargo' 'rust')
provides=('nopox-launcher')
replaces=('nopox-launcher')
source=("$pkgname-$pkgver.tar.gz::https://github.com/nopoxxx/yoru/archive/refs/tags/v$pkgver.tar.gz")
sha256sums=('SKIP')

build() {
  cd "$srcdir/$pkgname-$pkgver/yoru-gpui"
  cargo build --release --locked -p yoru
}

package() {
  cd "$srcdir/$pkgname-$pkgver"
  install -Dm755 "yoru-gpui/target/release/yoru" "$pkgdir/usr/bin/yoru"
  install -Dm644 "yoru.desktop" "$pkgdir/usr/share/applications/yoru.desktop"
  install -Dm644 "yoru-gpui/assets/yoru-logo.png" "$pkgdir/usr/share/icons/hicolor/512x512/apps/yoru.png"
  install -Dm644 "yoru-gpui/assets/yoru-logo.svg" "$pkgdir/usr/share/icons/hicolor/scalable/apps/yoru.svg"
  install -Dm644 "LICENSE" "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
}
