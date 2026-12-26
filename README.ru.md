<p align="center">
  <img src="yoru-gpui/assets/yoru-logo.png" width="128" height="128" alt="Логотип Yoru" />
</p>

<h1 align="center">Yoru</h1>

<p align="center">
  <strong>Твоё ночное лобби</strong> — нативный Rust GPU-лаунчер игр для Linux на базе <code>GPUI</code> + <code>wgpu/Vulkan</code> + <code>Wayland</code>.
</p>

<p align="center">
  <a href="README.md">English</a> · <strong>Русский</strong>
</p>

---

## ✨ Возможности (`v1.0.0`)

- **Нативный GPU-интерфейс на 240 Гц (`gpui 0.3.0` + Vulkan)**:
  - Плавный пружинный скролл, физически скользящие индикаторы активных вкладок и сайдбара, единая дизайн-система и ~60 МБ RAM (без Electron и WebKitGTK).
  - Живая синхронизация палитры рабочего стола (`colors.json`) и мягкая динамическая подсветка Ambient при наведении на постеры.
- **Единая библиотека игр**:
  - **Steam**: автоматическое сканирование локальных библиотек (`libraryfolders.vdf` / `appmanifest_*.acf`) + неустановленные игры и часы через Steam Web API.
  - **Windows-игры на Linux**: запуск через `umu-run` + Proton с изолированным `WINEPREFIX` на каждую игру, `GameMode`, `PROTON_ENABLE_WAYLAND` и визуальным блоком **Gamescope** (`FSR`, `HDR`, разрешение, лимит FPS).
  - **Нативные Linux-игры** и **PrismLauncher** (все сборки Minecraft внутри одной карточки в библиотеке).
  - Коллекции и авто-коллекции по фильтрам, ПКМ-меню карточек, **Рулетка** («Во что поиграть?»), автоматический подбор обложек, баннеров и прозрачных логотипов через SteamGridDB.
- **Детальная страница игры**:
  - Полноширинный hero-баннер с плавно исчезающим при скролле логотипом, бейджи **ProtonDB** и **AreWeAntiCheatYet**, новости Steam, достижения, график активности за 14 дней, Btrfs zero-copy снапшоты префиксов, бэкапы сейвов, живое окно логов с Crash Doctor и кнопка **Panic Kill**.
- **Инструменты Linux**:
  - **Менеджер Proton**: установка в 1 клик с GitHub (`GE-Proton`, `Proton-CachyOS (SLR)`, `Proton-EM`, `Wine-GE`).
  - **Визуальный редактор MangoHud** с живым превью оверлея и графика frametime.
  - **Очистка кэша шейдеров**, **Анализ места на диске** (включая поиск осиротевших префиксов) и **Импорт из Lutris / Heroic**.
- **Чистые «Загрузки» и каталоги**:
  - Очередь загрузок и мгновенный поиск по подключённым каталогам, загрузка по `Magnet / .torrent` прямо из «+ Добавить игру», лимиты скорости, авто-пауза во время игры и перенос в библиотеку в 1 клик.
- **Нативная интеграция с Wayland и Вайб**:
  - Системный трей `ksni` (сворачивание в трей + быстрый запуск 5 недавних игр), фокус на уже открытом окне, компактный плавающий сплеш запуска.
  - Музыкальная аудио-волна PipeWire на всю ширину окна, векторные сезонные частицы (снег, сакура, осенние листья, светлячки), DVD-заставка из постеров и потоковый PipeWire-движок звуков интерфейса + фоновый эмбиент в меню.
- **Облако и бэкапы сейвов**:
  - Автоматические бэкапы сохранений после выхода из игры и **Git Sync** в приватный репозиторий.

---

## 📦 Установка

### Arch Linux / CachyOS (`PKGBUILD`)

```bash
git clone https://github.com/nopoxxx/yoru.git
cd yoru
makepkg -si
```

### Локальная установка (`~/.local/bin/yoru`)

```bash
git clone https://github.com/nopoxxx/yoru.git
cd yoru
./install.sh
```

### Сборка из исходников

```bash
cargo build --release --manifest-path yoru-gpui/Cargo.toml -p yoru
./yoru-gpui/target/release/yoru
```

---

## 🛠 Зависимости

- **Обязательные**: Linux (Wayland / X11), Vulkan-драйвер, `pipewire`, `sqlite`, `fontconfig`, `libxkbcommon`.
- **Опциональные (рекомендуются)**: `umu-launcher`, `gamemode`, `gamescope`, `mangohud`, `aria2`, `prismlauncher`, `ludusavi`.

---

## 📄 Лицензия

MIT © [nopox](https://github.com/nopoxxx)
