<p align="center">
  <img src="yoru-gpui/assets/yoru-logo.png" width="128" height="128" alt="Yoru Logo" />
</p>

<h1 align="center">Yoru</h1>

<p align="center">
  <strong>Your Night Lobby</strong> — a native Rust GPU game launcher for Linux built with <code>GPUI</code> + <code>wgpu/Vulkan</code> + <code>Wayland</code>.
</p>

<p align="center">
  <strong>English</strong> · <a href="README.ru.md">Русский</a>
</p>

---

## ✨ Features (`v1.0.0`)

- **Native 240 Hz GPU Interface (`gpui 0.3.0` + Vulkan)**:
  - Silky physical spring scrolling, sliding active indicators across sidebar and tab bars, unified component system, and ~60 MB RAM footprint (zero Electron / WebKitGTK).
  - Live desktop theme palette sync (`colors.json`) and smooth 640×360 radial-bubble dynamic ambient lighting on hover.
- **Unified Game Library**:
  - **Steam**: automatic local `libraryfolders.vdf` / `appmanifest_*.acf` scan + uninstalled games & playtime via Steam Web API.
  - **Windows Games on Linux**: powered by `umu-run` + Proton with isolated per-game `WINEPREFIX`, `GameMode`, `PROTON_ENABLE_WAYLAND`, and full **Gamescope** (`FSR`, `HDR`, resolution, FPS limit).
  - **Linux Native** binaries and **PrismLauncher** (Minecraft instances inside a single library card).
  - Collections & Auto-Collections (smart filters), right-click context menu, Roulette (*"What to play?"*), and automatic artwork fetching (SteamGridDB posters, hero banners & transparent logos).
- **Rich Game Pages**:
  - Full-bleed hero banner with scroll-fading transparent logo, **ProtonDB** & **AreWeAntiCheatYet** badges, Steam News, Achievements, 14-day activity graph, Btrfs zero-copy prefix snapshots, save backups, live Debug Log Viewer & Crash Doctor, and **Panic Kill**.
- **Linux Pro Tools**:
  - **Proton Manager**: one-click GitHub installer for `GE-Proton`, `Proton-CachyOS (SLR)`, `Proton-EM`, and `Wine-GE`.
  - **Visual MangoHud Editor**: live multi-color overlay & frametime preview.
  - **Shader Cache Cleaner**, **Storage Breakdown** (with orphaned prefix detection), and **Lutris / Heroic Importer**.
- **Clean Downloads & Catalogs**:
  - Jargon-free queue + instant catalog search, `Magnet / .torrent` right inside *Add Game*, speed limits, auto-pause during games, and one-click unpack & add-to-library.
- **Native Wayland & Audio Vibe**:
  - `ksni` StatusNotifierItem system tray (close-to-tray + quick-launch 5 recent games), single-instance window focus, compact floating Launch Splash.
  - Full-width PipeWire music visualizer wave, GPU vector seasonal particles (Snow, Sakura, Maple Leaves, Fireflies), 240 Hz DVD poster screensaver, and low-latency PipeWire UI SFX + evolving menu ambient synth.
- **Cloud & Save Backups**:
  - Automated save backups after exiting games + **Git Sync** to a private repository.

---

## 📦 Installation

### Arch Linux / CachyOS (`PKGBUILD`)

```bash
git clone https://github.com/nopoxxx/yoru.git
cd yoru
makepkg -si
```

### Local Install (`~/.local/bin/yoru`)

```bash
git clone https://github.com/nopoxxx/yoru.git
cd yoru
./install.sh
```

### Build from Source

```bash
cargo build --release --manifest-path yoru-gpui/Cargo.toml -p yoru
./yoru-gpui/target/release/yoru
```

---

## 🛠 Requirements

- **Required**: Linux (Wayland / X11), Vulkan GPU driver, `pipewire`, `sqlite`, `fontconfig`, `libxkbcommon`.
- **Optional (recommended)**: `umu-launcher`, `gamemode`, `gamescope`, `mangohud`, `aria2`, `prismlauncher`, `ludusavi`.

---

## 📄 License

MIT © [nopox](https://github.com/nopoxxx)
