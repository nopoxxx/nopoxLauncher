<p align="center">
  <img src="yoru-gpui/assets/yoru-logo.png" width="128" height="128" alt="Yoru Logo" />
</p>

<h1 align="center">Yoru</h1>

<p align="center">
  <strong>Your Night Lobby</strong> — native Rust GPU game launcher for Linux built with <code>GPUI</code> + <code>wgpu/Vulkan</code> + <code>Wayland</code>.
</p>

---

## Highlights (`v1.0.0`)

- **Native 240 Hz GPU UI (`gpui 0.3.0` + Vulkan)**: silky spring scrolling, physically sliding tab/sidebar indicators, smooth dynamic radial ambient lighting, and ~60 MB RAM footprint.
- **Unified Game Library**: Steam (local + uninstalled via Steam Web API), Windows games via `umu-run` + Proton, Linux Native binaries, and PrismLauncher Minecraft instances inside a single library.
- **Rich Game Pages**: full-bleed hero banners, height-constrained transparent logos, ProtonDB + AreWeAntiCheatYet badges, Steam News, Achievements, 14-day activity chart, Btrfs prefix snapshots, save backups, and custom art picker.
- **Linux Pro Tools**:
  - **Proton Manager**: one-click GitHub installer for `GE-Proton`, `Proton-CachyOS (SLR)`, `Proton-EM`, and `Wine-GE`.
  - **MangoHud Visual Editor** with live multi-color overlay & frametime preview.
  - **Gamescope** (`FSR`, `HDR`, resolution, FPS limit), `PROTON_ENABLE_WAYLAND`, `GameMode`, live Debug Log Viewer & Crash Doctor, and **Panic Kill**.
  - **Shader Cache Cleaner**, **Storage Breakdown**, and **Lutris / Heroic Importer**.
- **Clean Downloads & Catalogs**: jargon-free queue + instant catalog search + `Magnet / .torrent` mode directly inside *Add Game*, plus auto-extract & add-to-library.
- **Native Wayland Desktop Integration**: `ksni` StatusNotifierItem system tray (close-to-tray + recent games), single-instance window focus, compact floating launch splash, live theme palette sync (`colors.json`), PipeWire music wave, seasonal GPU particles, DVD poster screensaver, and low-latency PipeWire UI SFX + ambient menu synth.

---

## Install (Arch / CachyOS)

```bash
git clone https://github.com/nopoxxx/yoru.git
cd yoru
makepkg -si
```

Or install locally to `~/.local/bin/yoru`:

```bash
./install.sh
```

## Build from Source

```bash
cargo build --release --manifest-path yoru-gpui/Cargo.toml -p yoru
./yoru-gpui/target/release/yoru
```

## License

MIT © [nopox](https://github.com/nopoxxx)
