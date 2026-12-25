<script lang="ts">
  import {
    Activity,
    Bell,
    Check,
    CloudDownload,
    Database,
    Disc3,
    Download,
    ExternalLink,
    FolderOpen,
    GitBranch,
    Globe,
    HardDrive,
    MessageSquare,
    Palette,
    Plus,
    RefreshCw,
    Save,
    Snowflake,
    Trash2,
    Trophy,
    Volume2,
    Wand2,
    Zap,
  } from "lucide-svelte";
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import { formatBytes } from "../lib/format";
  import { t } from "../lib/i18n";
  import { smoothScroll } from "../lib/smoothScroll";
  import { applyMotionPreset } from "../lib/theme";
  import type {
    AppSettings,
    AppUpdateInfo,
    BulkArtProgress,
    DiskLibraryInfo,
    DownloadSource,
    GitSyncStatus,
    InirPalette,
  } from "../lib/types";
  import GlassSelect from "./GlassSelect.svelte";

  let {
    settings,
    palette,
    bulkArtBusy = false,
    bulkArtProgress = null,
    onSave,
    onPreviewOpacity,
    onBulkFetchArt,
    onTestScreensaver,
  }: {
    settings: AppSettings;
    palette: InirPalette;
    bulkArtBusy?: boolean;
    bulkArtProgress?: BulkArtProgress | null;
    onSave: (s: AppSettings) => Promise<void>;
    onPreviewOpacity: (opacity: number) => void;
    onBulkFetchArt: () => void;
    onTestScreensaver?: () => void;
  } = $props();

  let draft = $state<AppSettings>({
    language: "ru",
    uiSoundsEnabled: true,
    uiSoundsVolume: 0.45,
    glassOpacity: 0.82,
    inirColorsPath: "",
    steamApiKey: "",
    steamId: "",
    steamPath: "",
    steamgriddbApiKey: "",
    prismBinaryPath: "",
    prismDataDir: "",
    defaultUseGamemode: true,
    discordRpcEnabled: true,
    achNotificationsEnabled: true,
    achAutoScreenshot: true,
    achSoundNormal: "",
    achSoundRare: "",
    achSoundPlatinum: "",
    autoBackupSaves: true,
    saveBackupKeepCount: 5,
    autoPauseDownloadsInGame: true,
    downloadMaxDownKbps: 0,
    downloadMaxUpKbps: 0,
    defaultDownloadDir: "",
    defaultInstallDir: "",
    libraryDisks: [],
    gitSyncRepoUrl: "",
    gitSyncIncludeSecrets: true,
    gitSyncIncludeSaves: true,
    gitSyncAutoPushSaves: false,
    animationPreset: "ps4",
    showFpsOverlay: false,
    dynamicAmbientEnabled: true,
    soundPack: "ps4",
    ambientMusicEnabled: false,
    ambientMusicVolume: 0.25,
    audioWaveEnabled: false,
    seasonalEffect: "auto",
    dvdScreensaverEnabled: true,
    dvdIdleMinutes: 5,
  });
  let savedFlash = $state(false);
  let disksInfo = $state<DiskLibraryInfo[]>([]);
  let downloadSources = $state<DownloadSource[]>([]);
  let newSourceUrl = $state("");
  let busySources = $state(false);
  let sourceMessage = $state<string | null>(null);
  let gitStatus = $state<GitSyncStatus | null>(null);
  let gitBusy = $state(false);
  let gitMessage = $state<string | null>(null);
  let updateInfo = $state<AppUpdateInfo | null>(null);
  let checkingUpdate = $state(false);
  let updateError = $state<string | null>(null);

  $effect(() => {
    draft = { ...settings, libraryDisks: [...(settings.libraryDisks ?? [])] };
  });

  onMount(async () => {
    const [d, g, src] = await Promise.all([
      api.listLibraryDisks().catch(() => []),
      api.getGitSyncStatus().catch(() => null),
      api.listDownloadSources().catch(() => []),
    ]);
    disksInfo = d;
    gitStatus = g;
    downloadSources = src;
  });

  async function handleAddSource() {
    const url = newSourceUrl.trim();
    if (!url) return;
    busySources = true;
    sourceMessage = null;
    try {
      const src = await api.addDownloadSource(url);
      newSourceUrl = "";
      downloadSources = await api.listDownloadSources();
      uiAudio.playSuccess();
      sourceMessage =
        draft.language === "ru"
          ? `${src.name}: проиндексировано ${src.itemCount} записей (SQLite FTS5)`
          : `${src.name}: indexed ${src.itemCount} entries (SQLite FTS5)`;
    } catch (e) {
      sourceMessage = String(e);
    } finally {
      busySources = false;
    }
  }

  async function handleRefreshSources() {
    busySources = true;
    sourceMessage = null;
    try {
      downloadSources = await api.refreshDownloadSources();
      uiAudio.playSuccess();
      sourceMessage =
        draft.language === "ru"
          ? "Индекс всех источников обновлён!"
          : "All sources re-indexed!";
    } catch (e) {
      sourceMessage = String(e);
    } finally {
      busySources = false;
    }
  }

  async function handleDeleteSource(sourceId: string) {
    await api.deleteDownloadSource(sourceId);
    downloadSources = await api.listDownloadSources();
    uiAudio.playClick();
  }

  async function addDiskDir() {
    const p = await api.pickDirectory("Choose Game Library Folder / Disk");
    if (typeof p === "string" && !draft.libraryDisks.includes(p)) {
      draft = { ...draft, libraryDisks: [...draft.libraryDisks, p] };
      await onSave(draft);
      disksInfo = await api.listLibraryDisks();
      uiAudio.playSuccess();
    }
  }

  async function removeDiskDir(path: string) {
    draft = { ...draft, libraryDisks: draft.libraryDisks.filter((d) => d !== path) };
    await onSave(draft);
    disksInfo = await api.listLibraryDisks();
    uiAudio.playClick();
  }

  async function handleGitInit() {
    gitBusy = true;
    gitMessage = null;
    try {
      gitStatus = await api.gitSyncInit(draft.gitSyncRepoUrl);
      uiAudio.playSuccess();
      gitMessage =
        draft.language === "ru"
          ? "Репозиторий инициализирован! Нажми «Синхронизировать сейчас»."
          : "Repository initialized! Click 'Sync Now'.";
    } catch (e) {
      gitMessage = String(e);
    } finally {
      gitBusy = false;
    }
  }

  async function handleGitSyncNow() {
    gitBusy = true;
    gitMessage = null;
    try {
      await onSave(draft);
      gitStatus = await api.gitSyncNow();
      uiAudio.playSuccess();
      gitMessage =
        draft.language === "ru"
          ? "Синхронизация с приватным Git-репозиторием завершена!"
          : "Git Sync completed successfully!";
    } catch (e) {
      gitMessage = String(e);
    } finally {
      gitBusy = false;
    }
  }

  async function handleGitPullSaves() {
    gitBusy = true;
    gitMessage = null;
    try {
      await onSave(draft);
      const count = await api.gitSyncPullSaves();
      gitStatus = await api.getGitSyncStatus().catch(() => gitStatus);
      uiAudio.playSuccess();
      gitMessage =
        draft.language === "ru"
          ? count > 0
            ? `Загружено свежих бэкапов сейвов с Git: ${count}`
            : "Репозиторий обновлён — новых бэкапов сейвов пока нет."
          : count > 0
            ? `Pulled ${count} fresh save backup(s) from Git!`
            : "Repository up to date — no newer save backups.";
    } catch (e) {
      gitMessage = String(e);
    } finally {
      gitBusy = false;
    }
  }

  async function handleCheckUpdate() {
    checkingUpdate = true;
    updateError = null;
    try {
      updateInfo = await api.checkAppUpdate();
      uiAudio.playClick();
    } catch (e) {
      updateError = String(e);
    } finally {
      checkingUpdate = false;
    }
  }

  const langOptions = [
    { value: "ru", label: "Русский (RU)" },
    { value: "en", label: "English (EN)" },
  ];

  const animationOptions = $derived([
    { value: "snappy", label: draft.language === "ru" ? "Быстрый" : "Fast" },
    { value: "ps4", label: draft.language === "ru" ? "Плавный (по умолч.)" : "Smooth (Default)" },
    { value: "ultra", label: draft.language === "ru" ? "Кинематографичный" : "Cinematic" },
  ]);

  const soundPackOptions = $derived([
    { value: "ps4", label: draft.language === "ru" ? "Тёплое стекло" : "Warm Glass" },
    { value: "ps5", label: draft.language === "ru" ? "Кристалл" : "Crystal" },
    { value: "switch", label: draft.language === "ru" ? "Тактильный клик" : "Tactile Pop" },
    { value: "silent", label: draft.language === "ru" ? "Без звуков" : "Silent" },
  ]);

  async function handleSave() {
    await onSave(draft);
    uiAudio.playSuccess();
    savedFlash = true;
    setTimeout(() => (savedFlash = false), 2000);
  }
</script>

<div {@attach smoothScroll} class="scroll-gpu h-full overflow-y-auto px-8 py-6">
  <div class="max-w-3xl mx-auto flex flex-col gap-6 pb-10">
    <div class="flex items-center justify-between">
      <h1 class="text-2xl font-bold">{t(draft.language, "settingsTitle")}</h1>
      <button
        type="button"
        class="btn-primary px-5 py-2.5 rounded-xl text-xs flex items-center gap-2 cursor-pointer"
        onclick={handleSave}
      >
        {#if savedFlash}
          <Check class="w-4 h-4" />
          {t(draft.language, "saved")}
        {:else}
          <Save class="w-4 h-4" />
          {t(draft.language, "saveSettings")}
        {/if}
      </button>
    </div>

    <!-- Appearance & iNiR -->
    <section class="glass-panel rounded-2xl p-6 flex flex-col gap-4">
      <div class="flex items-center justify-between">
        <h2 class="text-sm font-bold flex items-center gap-2">
          <Palette class="w-4 h-4 text-[var(--accent)]" />
          {t(draft.language, "appearance")}
        </h2>
        <span
          class="text-[11px] px-2.5 py-1 rounded-full font-medium"
          style={palette.source === "inir"
            ? "background: rgba(94, 242, 165, 0.16); color: #5ef2a5;"
            : "background: rgba(var(--rgb-primary), 0.16); color: var(--accent);"}
        >
          {palette.source === "inir" ? t(draft.language, "inirSynced") : t(draft.language, "inirFallback")}
        </span>
      </div>

      <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
        <div class="flex flex-col gap-1.5 text-xs">
          <span class="text-[var(--text-secondary)]">{t(draft.language, "language")}</span>
          <GlassSelect bind:value={draft.language} options={langOptions} fullWidth />
        </div>

        <label class="flex flex-col gap-1.5 text-xs">
          <span class="text-[var(--text-secondary)]">
            {t(draft.language, "glassOpacity")} ({Math.round(draft.glassOpacity * 100)}%)
          </span>
          <input
            type="range"
            min="0.45"
            max="0.98"
            step="0.02"
            bind:value={draft.glassOpacity}
            oninput={() => onPreviewOpacity(draft.glassOpacity)}
            class="accent-[var(--accent)] mt-2"
          />
        </label>
      </div>

      <label class="flex flex-col gap-1.5 text-xs">
        <span class="text-[var(--text-secondary)]">{t(draft.language, "inirPath")}</span>
        <input
          type="text"
          bind:value={draft.inirColorsPath}
          class="px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
        />
      </label>

      <!-- Motion & Ambient Visuals (v0.2.1) -->
      <div class="pt-3 border-t border-white/10 grid grid-cols-1 md:grid-cols-2 gap-4 items-center">
        <div class="flex flex-col gap-1.5 text-xs">
          <span class="text-[var(--text-secondary)]">
            {draft.language === "ru" ? "Скорость анимаций и скролла" : "Animation & Scroll Feel"}
          </span>
          <GlassSelect
            bind:value={draft.animationPreset}
            options={animationOptions}
            fullWidth
            onchange={(val) => applyMotionPreset(val)}
          />
        </div>

        <div class="flex flex-col gap-2.5 text-xs pt-2">
          <label class="flex items-center gap-2.5 cursor-pointer">
            <input
              type="checkbox"
              bind:checked={draft.dynamicAmbientEnabled}
              class="accent-[var(--accent)]"
            />
            <span>
              {draft.language === "ru"
                ? "Динамическая подсветка фона при наведении"
                : "Dynamic ambient background glow on hover"}
            </span>
          </label>
          <label class="flex items-center gap-2.5 cursor-pointer">
            <input
              type="checkbox"
              bind:checked={draft.showFpsOverlay}
              class="accent-[var(--accent)]"
            />
            <span>
              {draft.language === "ru"
                ? "Показывать мини-счётчик FPS / ms"
                : "Show real-time FPS / ms indicator"}
            </span>
          </label>
        </div>
      </div>

      <!-- Audio Packs & Menu Ambient -->
      <div class="pt-3 border-t border-white/10 flex flex-col gap-3.5">
        <div class="flex flex-wrap items-center justify-between gap-4">
          <label class="flex items-center gap-2.5 text-xs cursor-pointer">
            <input type="checkbox" bind:checked={draft.uiSoundsEnabled} class="accent-[var(--accent)]" />
            <Volume2 class="w-4 h-4 text-[var(--accent)]" />
            <span>{t(draft.language, "uiSounds")}</span>
          </label>

          <div class="flex flex-wrap items-center gap-3">
            <GlassSelect
              bind:value={draft.soundPack}
              options={soundPackOptions}
              compact
              onchange={(val) => {
                uiAudio.soundPack = val as typeof draft.soundPack;
                uiAudio.playClick();
              }}
            />
            <input
              type="range"
              min="0"
              max="1"
              step="0.05"
              bind:value={draft.uiSoundsVolume}
              oninput={() => {
                uiAudio.enabled = draft.uiSoundsEnabled;
                uiAudio.volume = draft.uiSoundsVolume;
              }}
              class="w-24 accent-[var(--accent)]"
            />
            <button
              type="button"
              class="glass-pill px-3 py-1.5 rounded-lg text-[11px] cursor-pointer"
              onclick={() => {
                uiAudio.enabled = true;
                uiAudio.soundPack = draft.soundPack;
                uiAudio.volume = draft.uiSoundsVolume;
                uiAudio.playLaunch();
              }}
            >
              Test
            </button>
          </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-4">
          <label class="flex items-center gap-2.5 text-xs cursor-pointer">
            <input
              type="checkbox"
              bind:checked={draft.ambientMusicEnabled}
              onchange={() =>
                uiAudio.configureAmbient(
                  draft.ambientMusicEnabled,
                  draft.ambientMusicVolume,
                  false
                )}
              class="accent-[var(--accent)]"
            />
            <span>
              {draft.language === "ru"
                ? "Фоновый эмбиент в меню (авто-затухание в игре)"
                : "Menu ambient synth (auto fade-out in game)"}
            </span>
          </label>

          <div class="flex items-center gap-2 text-[11px] text-[var(--text-secondary)]">
            <span>{Math.round(draft.ambientMusicVolume * 100)}%</span>
            <input
              type="range"
              min="0.05"
              max="1"
              step="0.05"
              bind:value={draft.ambientMusicVolume}
              oninput={() =>
                uiAudio.configureAmbient(
                  draft.ambientMusicEnabled,
                  draft.ambientMusicVolume,
                  false
                )}
              class="w-24 accent-[var(--accent)]"
            />
          </div>
        </div>
      </div>

      <!-- Vibe & Effects (v0.2.5) -->
      <div class="pt-3 border-t border-white/10 flex flex-col gap-3.5 text-xs">
        <div class="grid grid-cols-1 md:grid-cols-2 gap-4 items-center">
          <label class="flex items-center gap-2.5 cursor-pointer">
            <input
              type="checkbox"
              bind:checked={draft.audioWaveEnabled}
              class="accent-[var(--accent)]"
            />
            <Activity class="w-4 h-4 text-[var(--accent)] shrink-0" />
            <span>
              {draft.language === "ru"
                ? "Живая аудио-волна музыки (Spotify, YT Music, Яндекс…)"
                : "Live music audio wave (Spotify, YT Music, Yandex…)"}
            </span>
          </label>

          <div class="flex items-center justify-between gap-3">
            <span class="flex items-center gap-2 text-[var(--text-secondary)]">
              <Snowflake class="w-4 h-4 text-[var(--accent)] shrink-0" />
              {draft.language === "ru" ? "Сезонный эффект" : "Seasonal Effect"}
            </span>
            <GlassSelect
              bind:value={draft.seasonalEffect}
              options={[
                { value: "auto", label: draft.language === "ru" ? "Авто (по сезону)" : "Auto (by month)" },
                { value: "snow", label: draft.language === "ru" ? "Зима (снег)" : "Winter (Snow)" },
                { value: "sakura", label: draft.language === "ru" ? "Весна (сакура)" : "Spring (Sakura)" },
                { value: "fireflies", label: draft.language === "ru" ? "Лето (светлячки)" : "Summer (Fireflies)" },
                { value: "leaves", label: draft.language === "ru" ? "Осень (листья)" : "Autumn (Leaves)" },
                { value: "off", label: draft.language === "ru" ? "Выключен" : "Off" },
              ]}
              compact
            />
          </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-3">
          <label class="flex items-center gap-2.5 cursor-pointer">
            <input
              type="checkbox"
              bind:checked={draft.dvdScreensaverEnabled}
              class="accent-[var(--accent)]"
            />
            <Disc3 class="w-4 h-4 text-[var(--accent)] shrink-0" />
            <span>
              {draft.language === "ru"
                ? "DVD-скринсейвер из постера при простое"
                : "DVD poster screensaver on idle"}
            </span>
          </label>

          <div class="flex items-center gap-2">
            <span class="text-[11px] text-[var(--text-secondary)]">
              {draft.language === "ru" ? "Через (мин):" : "After (min):"}
            </span>
            <input
              type="number"
              min="1"
              max="60"
              bind:value={draft.dvdIdleMinutes}
              class="w-16 px-2.5 py-1 rounded-lg bg-black/30 border border-white/10 text-xs text-center focus:outline-none focus:border-[var(--accent)]"
            />
            {#if onTestScreensaver}
              <button
                type="button"
                class="glass-pill px-3 py-1 rounded-lg text-[11px] cursor-pointer"
                onclick={() => {
                  uiAudio.playClick();
                  onTestScreensaver();
                }}
              >
                {draft.language === "ru" ? "Тест" : "Preview"}
              </button>
            {/if}
          </div>
        </div>
      </div>
    </section>

    <!-- Steam -->
    <section class="glass-panel rounded-2xl p-6 flex flex-col gap-4">
      <div class="flex items-center justify-between">
        <h2 class="text-sm font-bold">{t(draft.language, "steamSection")}</h2>
        <button
          type="button"
          class="text-[11px] text-[var(--accent)] flex items-center gap-1 hover:underline cursor-pointer"
          onclick={() => api.openExternalUrl("https://steamcommunity.com/dev/apikey")}
        >
          steamcommunity.com/dev/apikey <ExternalLink class="w-3 h-3" />
        </button>
      </div>

      <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
        <label class="flex flex-col gap-1.5 text-xs">
          <span class="text-[var(--text-secondary)]">{t(draft.language, "steamApiKey")}</span>
          <input
            type="password"
            bind:value={draft.steamApiKey}
            placeholder="XXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX"
            class="px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
          />
        </label>

        <label class="flex flex-col gap-1.5 text-xs">
          <span class="text-[var(--text-secondary)]">{t(draft.language, "steamId")}</span>
          <input
            type="text"
            bind:value={draft.steamId}
            placeholder="76561198XXXXXXXXX"
            class="px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
          />
        </label>
      </div>

      <label class="flex flex-col gap-1.5 text-xs">
        <span class="text-[var(--text-secondary)]">{t(draft.language, "steamCustomPath")}</span>
        <input
          type="text"
          bind:value={draft.steamPath}
          placeholder="~/.local/share/Steam"
          class="px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
        />
      </label>
    </section>

    <!-- SteamGridDB -->
    <section class="glass-panel rounded-2xl p-6 flex flex-col gap-3">
      <div class="flex items-center justify-between">
        <h2 class="text-sm font-bold">{t(draft.language, "sgdbSection")}</h2>
        <button
          type="button"
          class="text-[11px] text-[var(--accent)] flex items-center gap-1 hover:underline cursor-pointer"
          onclick={() => api.openExternalUrl("https://www.steamgriddb.com/profile/preferences/api")}
        >
          SteamGridDB API <ExternalLink class="w-3 h-3" />
        </button>
      </div>
      <label class="flex flex-col gap-1.5 text-xs">
        <span class="text-[var(--text-secondary)]">{t(draft.language, "sgdbApiKey")}</span>
        <input
          type="password"
          bind:value={draft.steamgriddbApiKey}
          class="px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
        />
      </label>

      <div class="pt-3 border-t border-white/10 flex flex-wrap items-center justify-between gap-3 text-xs">
        <div class="text-[11px] text-[var(--text-secondary)] max-w-md">
          {draft.language === "ru"
            ? "Недостающие постеры, баннеры, логотипы и метаданные подтягиваются автоматически при первом запуске, добавлении игры и сохранении ключей. Можно запустить повторно вручную:"
            : "Missing posters, banners, logos, and metadata are fetched automatically on first launch, when adding a game, or saving API keys. You can also re-run manually:"}
        </div>
        <button
          type="button"
          disabled={bulkArtBusy}
          class="glass-pill px-4 py-2 rounded-xl text-xs font-medium flex items-center gap-2 cursor-pointer disabled:opacity-55 shrink-0"
          onclick={() => {
            uiAudio.playClick();
            onBulkFetchArt();
          }}
        >
          <Wand2 class="w-3.5 h-3.5 text-[var(--accent)] {bulkArtBusy ? 'animate-spin' : ''}" />
          <span>
            {#if bulkArtBusy && bulkArtProgress}
              {bulkArtProgress.current}/{bulkArtProgress.total} — {bulkArtProgress.title}
            {:else if bulkArtBusy}
              {draft.language === "ru" ? "Обновление..." : "Updating..."}
            {:else}
              {draft.language === "ru" ? "Одеть всю библиотеку" : "Auto-Fetch All Art"}
            {/if}
          </span>
        </button>
      </div>
    </section>

    <!-- PrismLauncher -->
    <section class="glass-panel rounded-2xl p-6 flex flex-col gap-4">
      <h2 class="text-sm font-bold">{t(draft.language, "prismSection")}</h2>

      <div class="flex flex-col gap-1.5 text-xs">
        <span class="text-[var(--text-secondary)]">{t(draft.language, "prismBinPath")}</span>
        <div class="flex gap-2">
          <input
            type="text"
            bind:value={draft.prismBinaryPath}
            placeholder="/usr/bin/prismlauncher или ~/Applications/PrismLauncher.AppImage"
            class="flex-1 px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
          />
          <button
            type="button"
            class="glass-pill px-3 rounded-xl flex items-center gap-1 cursor-pointer"
            onclick={async () => {
              const p = await api.pickFile("PrismLauncher binary / AppImage");
              if (typeof p === "string") draft.prismBinaryPath = p;
            }}
          >
            <FolderOpen class="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      <div class="flex flex-col gap-1.5 text-xs">
        <span class="text-[var(--text-secondary)]">{t(draft.language, "prismDataPath")}</span>
        <div class="flex gap-2">
          <input
            type="text"
            bind:value={draft.prismDataDir}
            placeholder="~/.local/share/PrismLauncher"
            class="flex-1 px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
          />
          <button
            type="button"
            class="glass-pill px-3 rounded-xl flex items-center gap-1 cursor-pointer"
            onclick={async () => {
              const p = await api.pickDirectory("PrismLauncher data folder");
              if (typeof p === "string") draft.prismDataDir = p;
            }}
          >
            <FolderOpen class="w-3.5 h-3.5" />
          </button>
        </div>
      </div>
    </section>

    <!-- Achievements, Sounds, Discord RPC & Save Backups -->
    <section class="glass-panel rounded-2xl p-6 flex flex-col gap-4 text-xs">
      <h2 class="text-sm font-bold flex items-center gap-2">
        <Trophy class="w-4 h-4 text-[var(--accent)]" />
        <span>
          {draft.language === "ru"
            ? "Ачивки, Уведомления, Discord RPC и Бэкап сейвов"
            : "Achievements, Notifications, Discord RPC & Save Backups"}
        </span>
      </h2>

      <div class="grid grid-cols-1 md:grid-cols-2 gap-3">
        <label class="p-3 rounded-xl bg-black/25 border border-white/10 flex items-center gap-2.5 cursor-pointer">
          <input type="checkbox" bind:checked={draft.achNotificationsEnabled} class="accent-[var(--accent)]" />
          <Bell class="w-4 h-4 text-[var(--accent)] shrink-0" />
          <span>{draft.language === "ru" ? "Нативные уведомления Linux (D-Bus)" : "Native Linux notifications (D-Bus)"}</span>
        </label>

        <label class="p-3 rounded-xl bg-black/25 border border-white/10 flex items-center gap-2.5 cursor-pointer">
          <input type="checkbox" bind:checked={draft.achAutoScreenshot} class="accent-[var(--accent)]" />
          <span>{draft.language === "ru" ? "Авто-скриншот при ачивке (grim)" : "Auto-screenshot on unlock (grim)"}</span>
        </label>

        <label class="p-3 rounded-xl bg-black/25 border border-white/10 flex items-center gap-2.5 cursor-pointer">
          <input type="checkbox" bind:checked={draft.discordRpcEnabled} class="accent-[var(--accent)]" />
          <MessageSquare class="w-4 h-4 text-[var(--accent)] shrink-0" />
          <span>Discord Rich Presence</span>
        </label>

        <label class="p-3 rounded-xl bg-black/25 border border-white/10 flex items-center gap-2.5 cursor-pointer">
          <input type="checkbox" bind:checked={draft.autoBackupSaves} class="accent-[var(--accent)]" />
          <Database class="w-4 h-4 text-[var(--accent)] shrink-0" />
          <span>
            {draft.language === "ru" ? "Авто-бэкап сейвов после игры (Ludusavi)" : "Auto backup saves on exit (Ludusavi)"}
          </span>
        </label>
      </div>

      <label class="flex flex-col gap-1">
        <span class="text-[var(--text-secondary)]">
          {draft.language === "ru" ? "Хранить последних версий сейвов:" : "Keep last save backup versions:"} {draft.saveBackupKeepCount}
        </span>
        <input
          type="range"
          min="1"
          max="15"
          step="1"
          bind:value={draft.saveBackupKeepCount}
          class="w-56 accent-[var(--accent)]"
        />
      </label>

      <!-- Custom Achievement Sounds -->
      <div class="pt-3 border-t border-white/10 flex flex-col gap-3">
        <div class="font-semibold text-[var(--text-secondary)]">
          {draft.language === "ru"
            ? "Кастомные звуки ачивок (.wav / .ogg / .mp3 — оставь пустым для встроенных звуков)"
            : "Custom achievement sounds (.wav / .ogg / .mp3 — leave blank for built-in chimes)"}
        </div>

        {#each [
          { key: "achSoundNormal", kind: "normal", label: draft.language === "ru" ? "Обычная ачивка" : "Normal Achievement" },
          { key: "achSoundRare", kind: "rare", label: draft.language === "ru" ? "Редкая ачивка (< 10%)" : "Rare Achievement (< 10%)" },
          { key: "achSoundPlatinum", kind: "platinum", label: draft.language === "ru" ? "100% Платина" : "100% Platinum" },
        ] as item}
          <div class="flex items-center gap-2">
            <span class="w-36 shrink-0 text-[var(--text-secondary)]">{item.label}</span>
            <input
              type="text"
              value={String(draft[item.key as keyof AppSettings] ?? "")}
              oninput={(e) => {
                draft = { ...draft, [item.key]: (e.currentTarget as HTMLInputElement).value };
              }}
              placeholder={draft.language === "ru" ? "Встроенный звук трофея" : "Built-in Trophy SFX"}
              class="flex-1 px-3 py-1.5 rounded-xl bg-black/30 border border-white/10 font-mono text-[11px] focus:outline-none focus:border-[var(--accent)]"
            />
            <button
              type="button"
              class="glass-pill p-2 rounded-xl cursor-pointer"
              onclick={async () => {
                const p = await api.pickFile(item.label, ["wav", "ogg", "mp3", "flac"]);
                if (typeof p === "string") {
                  draft = { ...draft, [item.key]: p };
                }
              }}
            >
              <FolderOpen class="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              class="glass-pill px-3 py-1.5 rounded-xl cursor-pointer"
              onclick={() => api.testAchievementNotification(item.kind as "normal" | "rare" | "platinum")}
            >
              Test
            </button>
          </div>
        {/each}
      </div>
    </section>

    <!-- Multi-Disk Libraries & Downloads -->
    <section class="glass-panel rounded-2xl p-6 flex flex-col gap-4 text-xs">
      <div class="flex items-center justify-between">
        <h2 class="text-sm font-bold flex items-center gap-2">
          <HardDrive class="w-4 h-4 text-[var(--accent)]" />
          <span>{draft.language === "ru" ? "Диски библиотек и загрузки" : "Library Disks & Downloads"}</span>
        </h2>
        <button
          type="button"
          class="glass-pill px-3 py-1.5 rounded-xl flex items-center gap-1.5 cursor-pointer"
          onclick={addDiskDir}
        >
          <Plus class="w-3.5 h-3.5" />
          <span>{draft.language === "ru" ? "Добавить диск / папку" : "Add Disk / Folder"}</span>
        </button>
      </div>

      <label class="flex items-center gap-2.5 cursor-pointer">
        <input type="checkbox" bind:checked={draft.autoPauseDownloadsInGame} class="accent-[var(--accent)]" />
        <span>
          {draft.language === "ru"
            ? "Автопауза загрузок aria2c во время запуска любой игры"
            : "Auto-pause aria2c downloads while playing a game"}
        </span>
      </label>

      <div class="flex flex-col gap-1.5">
        <span class="text-[var(--text-secondary)]">
          {draft.language === "ru"
            ? "Папка для готовых игр по умолчанию"
            : "Default installed games folder"}
        </span>
        <div class="flex gap-2">
          <input
            type="text"
            bind:value={draft.defaultInstallDir}
            placeholder="~/Games"
            class="flex-1 px-3 py-2 rounded-xl bg-black/30 border border-white/10 font-mono text-[11px] focus:outline-none focus:border-[var(--accent)]"
          />
          <button
            type="button"
            class="glass-pill px-3 rounded-xl cursor-pointer"
            onclick={async () => {
              const p = await api.pickDirectory("Default Games Install Dir");
              if (typeof p === "string") draft.defaultInstallDir = p;
            }}
          >
            <FolderOpen class="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      <div class="flex flex-col gap-1.5">
        <span class="text-[var(--text-secondary)]">
          {draft.language === "ru"
            ? "Служебная папка временных загрузок (кэш aria2c)"
            : "Internal download staging folder (aria2c cache)"}
        </span>
        <div class="flex gap-2">
          <input
            type="text"
            bind:value={draft.defaultDownloadDir}
            class="flex-1 px-3 py-2 rounded-xl bg-black/30 border border-white/10 font-mono text-[11px] focus:outline-none focus:border-[var(--accent)]"
          />
          <button
            type="button"
            class="glass-pill px-3 rounded-xl cursor-pointer"
            onclick={async () => {
              const p = await api.pickDirectory("Internal Download Staging Dir");
              if (typeof p === "string") draft.defaultDownloadDir = p;
            }}
          >
            <FolderOpen class="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      <div class="flex flex-col gap-2">
        {#each disksInfo as disk (disk.path)}
          <div class="p-3 rounded-xl bg-black/25 border border-white/10 flex flex-col gap-1.5">
            <div class="flex items-center justify-between gap-2">
              <span class="font-mono text-[11px] truncate">{disk.path}</span>
              <div class="flex items-center gap-3 shrink-0">
                <span class="text-[11px] text-[var(--text-secondary)]">
                  {formatBytes(disk.freeBytes, draft.language)} / {formatBytes(disk.totalBytes, draft.language)}
                </span>
                <button
                  type="button"
                  class="text-red-400 hover:text-red-300 cursor-pointer"
                  onclick={() => removeDiskDir(disk.path)}
                >
                  <Trash2 class="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
            {#if disk.totalBytes > 0}
              <div class="w-full h-1.5 rounded-full bg-black/45 overflow-hidden">
                <div
                  class="h-full"
                  style="width: {Math.round(((disk.totalBytes - disk.freeBytes) / disk.totalBytes) * 100)}%; background: rgb(var(--rgb-primary));"
                ></div>
              </div>
            {/if}
          </div>
        {/each}
      </div>
    </section>

    <!-- Download JSON Sources (SQLite FTS5) -->
    <section class="glass-panel rounded-2xl p-6 flex flex-col gap-4 text-xs">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 class="text-sm font-bold flex items-center gap-2">
            <Globe class="w-4 h-4 text-[var(--accent)]" />
            <span>
              {draft.language === "ru"
                ? "Источники загрузок (JSON-каталоги)"
                : "Download Sources (JSON Feeds)"}
            </span>
            <span class="text-[10px] font-semibold px-2 py-0.5 rounded-md bg-emerald-400/15 text-emerald-300 flex items-center gap-1">
              <Zap class="w-2.5 h-2.5" />
              SQLite FTS5
            </span>
          </h2>
          <p class="text-[11px] text-[var(--text-secondary)] mt-0.5">
            {draft.language === "ru"
              ? "Встроенных списков нет — добавляй URL совместимых JSON-каталогов. Они локально индексируются в FTS5 для мгновенного поиска на вкладке «Загрузки»."
              : "No built-in lists — add compatible external JSON feed URLs. They are indexed locally in FTS5 for instant search in Downloads."}
          </p>
        </div>

        {#if downloadSources.length > 0}
          <button
            type="button"
            disabled={busySources}
            class="glass-pill px-3 py-1.5 rounded-xl flex items-center gap-1.5 cursor-pointer disabled:opacity-45"
            onclick={handleRefreshSources}
          >
            <RefreshCw class="w-3.5 h-3.5 {busySources ? 'animate-spin' : ''}" />
            <span>{draft.language === "ru" ? "Обновить индекс" : "Re-index All"}</span>
          </button>
        {/if}
      </div>

      <form
        class="flex gap-2"
        onsubmit={(e) => {
          e.preventDefault();
          handleAddSource();
        }}
      >
        <input
          type="url"
          bind:value={newSourceUrl}
          placeholder="https://example.com/source.json"
          class="flex-1 px-3.5 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
        />
        <button
          type="submit"
          disabled={busySources || !newSourceUrl.trim()}
          class="btn-primary px-4 py-2 rounded-xl flex items-center gap-1.5 cursor-pointer disabled:opacity-45"
        >
          <Plus class="w-3.5 h-3.5" />
          <span>{draft.language === "ru" ? "Добавить источник" : "Add Source"}</span>
        </button>
      </form>

      {#if downloadSources.length > 0}
        <div class="flex flex-col gap-2">
          {#each downloadSources as src (src.id)}
            <div class="p-3 rounded-xl bg-black/25 border border-white/10 flex items-center justify-between gap-3">
              <div class="min-w-0">
                <div class="font-semibold flex items-center gap-2">
                  <span class="truncate">{src.name}</span>
                  <span class="text-[10px] px-2 py-0.5 rounded-md bg-white/10 text-[var(--text-secondary)]">
                    {src.itemCount}
                  </span>
                </div>
                <div class="text-[10px] font-mono text-[var(--text-secondary)] truncate mt-0.5">
                  {src.url}
                </div>
              </div>
              <button
                type="button"
                class="p-2 rounded-xl hover:bg-red-500/20 text-red-400 cursor-pointer shrink-0"
                title={draft.language === "ru" ? "Удалить источник" : "Remove source"}
                onclick={() => handleDeleteSource(src.id)}
              >
                <Trash2 class="w-3.5 h-3.5" />
              </button>
            </div>
          {/each}
        </div>
      {/if}

      {#if sourceMessage}
        <div class="text-[11px] text-[var(--accent)]">{sourceMessage}</div>
      {/if}
    </section>

    <!-- Git Sync (Private Repo) -->
    <section class="glass-panel rounded-2xl p-6 flex flex-col gap-4 text-xs">
      <div class="flex items-center justify-between">
        <h2 class="text-sm font-bold flex items-center gap-2">
          <GitBranch class="w-4 h-4 text-[var(--accent)]" />
          <span>Git Sync ({draft.language === "ru" ? "Приватный репозиторий" : "Private Repo"})</span>
        </h2>
        {#if gitStatus?.initialized}
          <span class="text-[10px] px-2.5 py-0.5 rounded-full bg-emerald-500/20 text-emerald-300 font-semibold">
            {draft.language === "ru" ? "Подключено" : "Connected"}
          </span>
        {/if}
      </div>

      <p class="text-[11px] text-[var(--text-secondary)] leading-relaxed">
        {draft.language === "ru"
          ? "Синхронизирует настройки, пресеты WINEDLLOVERRIDES, коллекции, манифест игр, статистику, ачивки и (опционально) последние бэкапы сейвов через ~/.config/nopox-launcher/sync/."
          : "Syncs settings, presets, collections, game metadata, playtime, achievements, and (optionally) latest save backups via ~/.config/nopox-launcher/sync/."}
      </p>

      <div class="grid grid-cols-1 md:grid-cols-2 gap-3">
        <label class="p-3 rounded-xl bg-black/25 border border-white/10 flex items-center gap-2.5 cursor-pointer">
          <input type="checkbox" bind:checked={draft.gitSyncIncludeSecrets} class="accent-[var(--accent)]" />
          <span>
            {draft.language === "ru"
              ? "Включать API-ключи (Steam / SteamGridDB — только для приватного репо)"
              : "Include API keys (Steam / SteamGridDB — private repo only)"}
          </span>
        </label>

        <label class="p-3 rounded-xl bg-black/25 border border-white/10 flex items-center gap-2.5 cursor-pointer">
          <input type="checkbox" bind:checked={draft.gitSyncIncludeSaves} class="accent-[var(--accent)]" />
          <span>
            {draft.language === "ru"
              ? "Синхронизировать последние бэкапы сейвов (до 45 МБ / игра)"
              : "Sync latest save backups (up to 45 MB / game)"}
          </span>
        </label>

        <label class="md:col-span-2 p-3 rounded-xl bg-black/25 border border-white/10 flex items-center gap-2.5 cursor-pointer">
          <input type="checkbox" bind:checked={draft.gitSyncAutoPushSaves} class="accent-[var(--accent)]" />
          <span>
            {draft.language === "ru"
              ? "Авто-облако сейвов: авто-бэкап и авто-push в Git сразу после выхода из игры"
              : "Auto cloud saves: auto-backup and push to Git right after closing a game"}
          </span>
        </label>
      </div>

      <div class="flex flex-wrap gap-2">
        <input
          type="text"
          bind:value={draft.gitSyncRepoUrl}
          placeholder="git@github.com:username/nopox-launcher-sync.git"
          class="flex-1 min-w-[240px] px-3 py-2 rounded-xl bg-black/30 border border-white/10 font-mono text-[11px] focus:outline-none focus:border-[var(--accent)]"
        />
        <button
          type="button"
          disabled={gitBusy || !draft.gitSyncRepoUrl.trim()}
          class="glass-pill px-3.5 py-2 rounded-xl font-medium cursor-pointer disabled:opacity-45"
          onclick={handleGitInit}
        >
          {draft.language === "ru" ? "Инициализировать" : "Init"}
        </button>
        <button
          type="button"
          disabled={gitBusy || !draft.gitSyncRepoUrl.trim()}
          class="glass-pill px-3.5 py-2 rounded-xl font-medium flex items-center gap-1.5 cursor-pointer disabled:opacity-45"
          onclick={handleGitPullSaves}
        >
          <CloudDownload class="w-3.5 h-3.5 text-[var(--accent)]" />
          <span>{draft.language === "ru" ? "Скачать свежие сейвы с Git" : "Pull Saves from Git"}</span>
        </button>
        <button
          type="button"
          disabled={gitBusy || !draft.gitSyncRepoUrl.trim()}
          class="btn-primary px-4 py-2 rounded-xl flex items-center gap-1.5 cursor-pointer disabled:opacity-45"
          onclick={handleGitSyncNow}
        >
          <RefreshCw class="w-3.5 h-3.5 {gitBusy ? 'animate-spin' : ''}" />
          <span>{draft.language === "ru" ? "Синхронизировать" : "Sync Now"}</span>
        </button>
      </div>

      {#if gitStatus?.lastCommit}
        <div class="text-[11px] font-mono text-[var(--text-secondary)]">
          Last commit: {gitStatus.lastCommit}
        </div>
      {/if}
      {#if gitMessage}
        <div class="text-[11px] text-[var(--accent)]">{gitMessage}</div>
      {/if}
    </section>

    <!-- Built-in GitHub Release Update Checker -->
    <section class="glass-panel rounded-2xl p-6 flex flex-col gap-4 text-xs">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 class="text-sm font-bold flex items-center gap-2">
            <Download class="w-4 h-4 text-[var(--accent)]" />
            <span>
              {draft.language === "ru" ? "Обновления nopoxLauncher" : "nopoxLauncher Updates"}
            </span>
          </h2>
          <p class="text-[11px] text-[var(--text-secondary)] mt-0.5">
            {draft.language === "ru"
              ? "Проверка новых релизов и changelog напрямую с GitHub (nopoxxx/nopoxLauncher)."
              : "Check latest releases and changelog directly from GitHub (nopoxxx/nopoxLauncher)."}
          </p>
        </div>

        <button
          type="button"
          disabled={checkingUpdate}
          class="glass-pill px-4 py-2 rounded-xl font-medium flex items-center gap-2 cursor-pointer disabled:opacity-50"
          onclick={handleCheckUpdate}
        >
          <RefreshCw class="w-3.5 h-3.5 {checkingUpdate ? 'animate-spin' : ''}" />
          <span>
            {draft.language === "ru" ? "Проверить обновления" : "Check for Updates"}
          </span>
        </button>
      </div>

      {#if updateError}
        <div class="text-[11px] text-red-300">{updateError}</div>
      {/if}

      {#if updateInfo}
        <div
          class="p-4 rounded-2xl border flex flex-col gap-3 {updateInfo.hasUpdate
            ? 'bg-emerald-500/10 border-emerald-400/35'
            : 'bg-black/25 border-white/10'}"
        >
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="font-bold text-sm">
              {#if updateInfo.hasUpdate}
                <span class="text-emerald-300">
                  {draft.language === "ru"
                    ? `Доступна новая версия: ${updateInfo.latestVersion}`
                    : `New version available: ${updateInfo.latestVersion}`}
                </span>
              {:else}
                <span>
                  {draft.language === "ru"
                    ? `Установлена актуальная версия (${updateInfo.currentVersion})`
                    : `You are up to date (${updateInfo.currentVersion})`}
                </span>
              {/if}
            </div>
            <button
              type="button"
              class="btn-primary px-3.5 py-1.5 rounded-xl flex items-center gap-1.5 cursor-pointer"
              onclick={() => updateInfo && api.openExternalUrl(updateInfo.releaseUrl)}
            >
              <ExternalLink class="w-3.5 h-3.5" />
              <span>{draft.language === "ru" ? "Открыть релиз" : "Open Release"}</span>
            </button>
          </div>

          {#if updateInfo.changelog}
            <pre class="text-[11px] text-[var(--text-secondary)] whitespace-pre-wrap font-sans leading-relaxed max-h-48 overflow-y-auto pr-1">{updateInfo.changelog}</pre>
          {/if}
        </div>
      {/if}
    </section>
  </div>
</div>
