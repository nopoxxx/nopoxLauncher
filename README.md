# nopoxLauncher

Modern dark-glass game launcher for Linux (**Wayland / `niri` + `snowarch/iNiR`**) built with **Tauri v2 (Rust)** + **Svelte 5** + **Tailwind CSS v4**.

Combines the spacious dark aesthetic of **GOG Galaxy**, the Proton/Wine debugging power of **Lutris** & **ProtonPlus**, unified achievements & downloads inspired by **Hydra**, and native **Steam** & **PrismLauncher** integration.

## Features

- **Dark Glassmorphism & Live `snowarch/iNiR` Theme Sync:** watches `~/.local/state/quickshell/user/generated/colors.json` via `inotify` and smoothly re-themes the entire UI in real time when your wallpaper changes.
- **Unified Library & Duplicate Merging:**
  - Steam auto-scanner (`libraryfolders.vdf`, `appmanifest_*.acf`, optional Steam Web API for uninstalled games & playtime).
  - Local Native Linux & Windows (`umu-run` / Proton) games with automatic duplicate merging into a single card with a launch target switcher.
  - **Minecraft (PrismLauncher)** integrated directly as a Library game containing all modpacks with native icons, `MC Version • Loader • Mod count` badges, direct launch (`--launch`), and instance settings (`--show`).
  - Spacious `2:3` poster grid (`S / M / L` scaling for ultrawide monitors), collections, tags, smart filters, hidden games, HLTB, ProtonDB badge, Steam news reader, and SteamGridDB art picker (incl. animated WebP/APNG).
- **Single-Screen Game Page (No Tabs):** hero `16:9` banner, playtime, activity chart, ProtonDB/PCGamingWiki/SteamDB quick links, news, achievements, and prefix tools on one clean scrollable screen.
- **Lutris-Grade Wine/Proton & Debug Toolkit:**
  - Separate `WINEPREFIX` per game, reusable `WINEDLLOVERRIDES` + env presets in 1 click, `gamemode`.
  - Dedicated frameless **Debug Log Window** (`PROTON_LOG=1`, auto-opens on quick crash `< 15s`) with **Copy for AI** diagnostic prompt generator and **Panic Kill** (`SIGKILL` tree + `wineserver -k`).
  - Prefix tools: `kitty` terminal in prefix, `winecfg`, `winetricks`, `regedit`, `taskmgr`, game/saves/prefix folders, and instant **Btrfs zero-copy reflink snapshots**.
  - **Tools tab:** built-in **ProtonPlus** (GE-Proton, Proton-CachyOS SLR, Proton-EM, Wine-GE + system `/usr/share/steam/compatibilitytools.d` detection), **Visual MangoHud Builder** with live overlay preview, and **Shader Cache Manager** (DXVK + VKD3D + Steam).
- **Unified Achievements, Discord RPC, Backups & Stats:**
  - Steam Web API + live `inotify` watcher for local emulator files inside Wine prefixes (`achievements.json` / `achievements.ini` / `stats.json`).
  - Native Linux D-Bus notifications (`notify-send`), custom `.wav`/`.ogg`/`.mp3` or built-in PlayStation-style trophy chimes, silent auto-screenshot via `grim`, and **3D holographic foil cards** for 100% Platinum games.
  - Native Rust **Discord Rich Presence** IPC client and versioned **Ludusavi / Prefix save backups**.
  - **Statistics Dashboard:** 6-month GitHub-style activity heatmap, top games, recent achievements, and **Launcher Wrapped** (Month / Year slides).
- **Downloads (`aria2c`), Multi-Disk & Git Sync:**
  - Managed `aria2c` JSON-RPC queue (magnet/torrent + HTTP/HTTPS), live speed limits, **auto-pause during games**, user-added Hydra-compatible JSON sources (zero built-in lists), archive extraction (`7z` / `unrar` / `tar`), and **Move Game to Another Disk**.
  - **Git Sync** via private repository (settings, presets, collections, stats, achievements, optional API keys & latest save backups up to 45 MB).
  - **UI polish:** RU/EN i18n, subtle PlayStation-vibe procedural UI audio, system tray with last 5 games, and a seamless Konami Code (`↑ ↑ ↓ ↓ ← → ← → B A`) cover gravity Easter egg.

## Quick Install (Release Tarball)

Download the latest `nopoxLauncher-v*-linux-x86_64.tar.gz` from Releases, extract, and run:

```bash
./install.sh
```

Installs the binary to `~/.local/bin/nopox-launcher`, icon to `~/.local/share/icons/hicolor/256x256/apps/nopox-launcher.png`, and desktop entry to `~/.local/share/applications/nopox-launcher.desktop`.

## Optional System Dependencies (Arch / CachyOS)

```bash
sudo pacman -S umu-launcher gamemode mangohud aria2 kitty grim p7zip unrar libnotify
```

## Build from Source

Requires Rust, Node.js, `pnpm`, and Tauri v2 Linux deps (`webkit2gtk-4.1`, `gtk3`, `libayatana-appindicator`).

```bash
pnpm install
pnpm tauri dev          # development
pnpm tauri build --no-bundle   # release binary
```

## License

MIT
