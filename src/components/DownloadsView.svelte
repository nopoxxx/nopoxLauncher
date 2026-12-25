<script lang="ts">
  import {
    AlertTriangle,
    ArrowUpDown,
    Download,
    ExternalLink,
    FileUp,
    FolderOpen,
    FolderTree,
    Gauge,
    Globe,
    Loader2,
    Pause,
    Play,
    Plus,
    PlusCircle,
    RefreshCw,
    Search,
    Settings,
    Trash2,
    Wand2,
    Zap,
  } from "lucide-svelte";
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import { formatBytes } from "../lib/format";
  import type { Lang } from "../lib/i18n";
  import { smoothScroll } from "../lib/smoothScroll";
  import type {
    AppSettings,
    Aria2Status,
    DiskLibraryInfo,
    DownloadSource,
    HydraDownloadEntry,
  } from "../lib/types";
  import GlassSelect from "./GlassSelect.svelte";
  import InstallerWizardModal from "./InstallerWizardModal.svelte";
  import TorrentFilesModal from "./TorrentFilesModal.svelte";

  let {
    settings,
    lang,
    onNotify,
    onRefresh,
    onOpenSettings,
    onOpenGame,
    onOpenAddWithPrefill,
  }: {
    settings: AppSettings;
    lang: Lang;
    onNotify: (msg: string) => void;
    onRefresh: () => Promise<void>;
    onOpenSettings: () => void;
    onOpenGame: (gameId: string) => void;
    onOpenAddWithPrefill: (title: string, exePath: string) => void;
  } = $props();

  let status = $state<Aria2Status>({
    installed: true,
    running: false,
    autoPausedForGame: false,
    downloads: [],
  });
  let disks = $state<DiskLibraryInfo[]>([]);
  let selectedInstallDir = $state("");
  let magnetOrUrl = $state("");

  // Speed limits
  let maxDownKbps = $state(0);
  let maxUpKbps = $state(0);

  // User JSON download sources (managed in Settings, searched here via SQLite FTS5)
  let sources = $state<DownloadSource[]>([]);
  let sourceQuery = $state("");
  let sourceSort = $state("relevance");
  let activeSourceFilter = $state<string | null>(null);
  let sourceResults = $state<HydraDownloadEntry[]>([]);
  let totalSourceMatches = $state(0);
  let searchElapsedMs = $state(0);
  let busyAddGid = $state<string | null>(null);
  let busyAddStage = $state("");

  // Torrent File Tree Picker modal state
  let filePickerModal = $state<{
    mode: "torrent" | "magnet" | "existing";
    torrentPath?: string;
    magnetUri?: string;
    existingGid?: string;
    subdirName?: string;
  } | null>(null);

  // Setup.exe Installer Wizard modal state
  let installerWizard = $state<{
    title: string;
    installerExe: string;
    sourceDir: string;
  } | null>(null);

  const diskOptions = $derived.by(() => {
    const defDir = settings.defaultInstallDir || disks[0]?.path || "";
    const list: { value: string; label: string }[] = [];
    if (defDir) {
      const match = disks.find((d) => d.path === defDir);
      list.push({
        value: defDir,
        label: match
          ? `${defDir} (${formatBytes(match.freeBytes, lang)} ${lang === "ru" ? "свободно" : "free"})`
          : `${defDir} (default)`,
      });
    }
    for (const d of disks) {
      if (d.path !== defDir) {
        list.push({
          value: d.path,
          label: `${d.path} (${formatBytes(d.freeBytes, lang)} ${lang === "ru" ? "свободно" : "free"})`,
        });
      }
    }
    return list;
  });

  const sortOptions = $derived([
    { value: "relevance", label: lang === "ru" ? "По релевантности" : "Relevance" },
    { value: "date_desc", label: lang === "ru" ? "По дате (сначала новые)" : "Date (Newest)" },
    { value: "date_asc", label: lang === "ru" ? "По дате (сначала старые)" : "Date (Oldest)" },
    { value: "size_desc", label: lang === "ru" ? "По размеру (большие)" : "Size (Largest)" },
    { value: "size_asc", label: lang === "ru" ? "По размеру (маленькие)" : "Size (Smallest)" },
    { value: "title_asc", label: lang === "ru" ? "По алфавиту (А–Я)" : "Title (A–Z)" },
  ]);

  const isMagnetInput = $derived(magnetOrUrl.trim().toLowerCase().startsWith("magnet:"));

  async function pollStatus() {
    try {
      status = await api.getAria2Status();
    } catch {
      // ignore transient RPC start error
    }
  }

  async function handleAddDirectUri() {
    const uri = magnetOrUrl.trim();
    if (!uri) return;
    try {
      await api.addDownloadUri(uri, settings.defaultDownloadDir);
      magnetOrUrl = "";
      uiAudio.playSuccess();
      onNotify(
        lang === "ru" ? "Загрузка добавлена в очередь aria2c" : "Download added to aria2c queue"
      );
      await pollStatus();
    } catch (e) {
      onNotify(String(e));
    }
  }

  function handleSelectMagnetFiles() {
    const uri = magnetOrUrl.trim();
    if (!uri) return;
    uiAudio.playClick();
    filePickerModal = { mode: "magnet", magnetUri: uri };
    magnetOrUrl = "";
  }

  async function handlePickTorrentFile() {
    const path = await api.pickFile(
      lang === "ru" ? "Выбери .torrent файл" : "Select .torrent file",
      ["torrent"]
    );
    if (typeof path !== "string") return;
    uiAudio.playClick();
    filePickerModal = { mode: "torrent", torrentPath: path };
  }

  async function handleSaveSpeedLimits() {
    try {
      await api.setDownloadSpeedLimits(maxDownKbps, maxUpKbps);
      uiAudio.playSuccess();
      onNotify(lang === "ru" ? "Лимиты скорости обновлены" : "Speed limits updated");
    } catch (e) {
      onNotify(String(e));
    }
  }

  async function runSourceSearch() {
    try {
      const res = await api.searchDownloadSources(sourceQuery, sourceSort, activeSourceFilter);
      sourceResults = res.items;
      totalSourceMatches = res.totalMatches;
      searchElapsedMs = res.elapsedMs;
    } catch {
      // ignore transient error
    }
  }

  function isDirectAria2Uri(uri: string): boolean {
    const lower = uri.trim().toLowerCase();
    if (lower.startsWith("magnet:")) return true;
    const cleanPath = lower.split("?")[0].split("#")[0];
    const directExts = [
      ".torrent",
      ".zip",
      ".rar",
      ".7z",
      ".tar.gz",
      ".tar.xz",
      ".tar.zst",
      ".iso",
      ".exe",
      ".msi",
      ".bin",
      ".appimage",
    ];
    return directExts.some((ext) => cleanPath.endsWith(ext));
  }

  function uriHostLabel(uri: string): string {
    try {
      return new URL(uri).hostname.replace(/^www\./, "");
    } catch {
      return "Link";
    }
  }

  function getEntryDownloadKind(entry: HydraDownloadEntry): {
    directUri: string | null;
    isMagnet: boolean;
    hosterUris: string[];
  } {
    const magnet = entry.uris.find((u) => u.trim().toLowerCase().startsWith("magnet:")) ?? null;
    if (magnet) {
      return {
        directUri: magnet,
        isMagnet: true,
        hosterUris: entry.uris.filter((u) => !isDirectAria2Uri(u)),
      };
    }
    const direct = entry.uris.find((u) => isDirectAria2Uri(u)) ?? null;
    return {
      directUri: direct,
      isMagnet: false,
      hosterUris: entry.uris.filter((u) => !isDirectAria2Uri(u)),
    };
  }

  async function startCatalogEntry(entry: HydraDownloadEntry, selectFilesFirst = false) {
    const { directUri, isMagnet, hosterUris } = getEntryDownloadKind(entry);
    if (!directUri) {
      if (hosterUris.length > 0) {
        uiAudio.playClick();
        await api.openExternalUrl(hosterUris[0]);
        onNotify(
          lang === "ru"
            ? `Открыта страница файлообменника (${uriHostLabel(hosterUris[0])}) в браузере`
            : `Opened file hoster (${uriHostLabel(hosterUris[0])}) in browser`
        );
      } else {
        onNotify(
          lang === "ru" ? "У этой записи нет ссылки для скачивания" : "No download URI available"
        );
      }
      return;
    }
    if (selectFilesFirst && isMagnet) {
      uiAudio.playClick();
      filePickerModal = { mode: "magnet", magnetUri: directUri, subdirName: entry.title };
      return;
    }
    try {
      await api.addDownloadUri(directUri, settings.defaultDownloadDir, entry.title);
      uiAudio.playSuccess();
      onNotify(`${lang === "ru" ? "Скачивание начато:" : "Started:"} ${entry.title}`);
      await pollStatus();
    } catch (e) {
      onNotify(String(e));
    }
  }

  function cleanDownloadedTitle(raw: string): string {
    const cleaned = raw
      .replace(/\[[^\]]*\]/g, " ")
      .replace(/\([^)]*\)/g, " ")
      .replace(/\b(v\.?\d[\w.-]*|build\s*\d+|free\s+download|repack|portable|by\s+xatab|fitgirl|dodi|steamrip|online-?fix|архив)\b/gi, " ")
      .replace(/[_]+/g, " ")
      .replace(/\s+/g, " ")
      .trim()
      .replace(/^[-|:]+|[-|:]+$/g, "")
      .trim();
    return cleaned || raw.trim();
  }

  async function handleAutoAddToLibrary(gid: string, name: string, dir: string) {
    uiAudio.playClick();
    busyAddGid = gid;
    const cleanTitle = cleanDownloadedTitle(name);
    try {
      // Step 1: Check existing files; auto-extract archives if present
      let scan = await api.scanDownloadDir(dir);
      if (scan.executables.length === 0 && scan.installers.length === 0) {
        busyAddStage = lang === "ru" ? "Распаковка..." : "Extracting...";
        const extracted = await api.extractDownloadArchive(dir).catch(() => 0);
        if (extracted > 0) {
          onNotify(
            lang === "ru"
              ? `Распаковано архивов: ${extracted}`
              : `Extracted ${extracted} archive(s)`
          );
        }
        scan = await api.scanDownloadDir(dir);
      }

      // Step 2: Portable game executable found -> move cleanly into Games folder + auto-dress art & metadata
      if (scan.executables.length > 0) {
        const rawExe = scan.executables[0];
        const lower = rawExe.toLowerCase();
        const isWindows = lower.endsWith(".exe");

        busyAddStage = lang === "ru" ? "Перенос в папку игр..." : "Installing to games dir...";
        const finalized = await api.finalizeDownloadedGame(
          dir,
          rawExe,
          cleanTitle,
          selectedInstallDir || settings.defaultInstallDir
        );

        busyAddStage = lang === "ru" ? "Добавление..." : "Adding...";
        const gameId = await api.addLocalGame({
          title: cleanTitle,
          runnerType: isWindows ? "umu" : "native",
          exePath: finalized.exePath,
          installDir: finalized.installDir,
          useGamemode: true,
          label: isWindows ? "Proton" : "Native",
        });

        // Clean finished staging entry from aria2 queue
        await api.removeDownload(gid).catch(() => {});

        busyAddStage = lang === "ru" ? "Подбор артов..." : "Fetching art...";
        await api.autoFetchGameArt(gameId).catch(() => false);
        await onRefresh();
        await pollStatus();
        uiAudio.playSuccess();
        onNotify(
          lang === "ru"
            ? `«${cleanTitle}» установлена в ${finalized.installDir} и оформлена!`
            : `"${cleanTitle}" installed to ${finalized.installDir}!`
        );
        onOpenGame(gameId);
        return;
      }

      // Step 3: Setup installer found -> launch setup.exe wizard automatically
      if (scan.installers.length > 0) {
        installerWizard = {
          title: cleanTitle,
          installerExe: scan.installers[0],
          sourceDir: dir,
        };
        return;
      }

      // Step 4: Fallback to manual picker pre-filled with clean title
      onOpenAddWithPrefill(cleanTitle, dir);
    } catch (e) {
      onNotify(String(e));
    } finally {
      busyAddGid = null;
      busyAddStage = "";
    }
  }

  onMount(() => {
    selectedInstallDir = settings.defaultInstallDir || settings.libraryDisks?.[0] || "";
    maxDownKbps = settings.downloadMaxDownKbps;
    maxUpKbps = settings.downloadMaxUpKbps;

    (async () => {
      await pollStatus();
      const [d, s] = await Promise.all([api.listLibraryDisks(), api.listDownloadSources()]);
      disks = d;
      sources = s;
      if (s.length > 0) {
        await runSourceSearch();
      }
    })();

    const timer = setInterval(pollStatus, 2000);
    return () => clearInterval(timer);
  });
</script>

<div class="h-full flex flex-col overflow-hidden">
  <header
    class="px-8 pt-6 pb-4 border-b border-white/10 flex flex-wrap items-center justify-between gap-4"
  >
    <div class="flex items-center gap-2.5">
      <Download class="w-6 h-6 text-[var(--accent)]" />
      <h1 class="text-2xl font-bold">{lang === "ru" ? "Загрузки (aria2c)" : "Downloads (aria2c)"}</h1>
      {#if status.autoPausedForGame}
        <span class="text-xs px-3 py-1 rounded-full bg-amber-400/20 text-amber-200 border border-amber-400/40 font-semibold">
          {lang === "ru" ? "Автопауза (запущена игра)" : "Auto-paused (game running)"}
        </span>
      {/if}
    </div>

    <div class="flex flex-wrap items-center gap-2.5 text-xs">
      <button
        type="button"
        class="glass-pill px-3.5 py-2 rounded-xl font-medium flex items-center gap-1.5 cursor-pointer"
        onclick={() => {
          uiAudio.playClick();
          installerWizard = { title: "", installerExe: "", sourceDir: "" };
        }}
      >
        <Wand2 class="w-3.5 h-3.5 text-[var(--accent)]" />
        <span>{lang === "ru" ? "Установить setup.exe" : "Install setup.exe"}</span>
      </button>

      <div class="flex items-center gap-2">
        <span class="text-[var(--text-secondary)]">
          {lang === "ru" ? "Папка для игр:" : "Install to:"}
        </span>
        <GlassSelect bind:value={selectedInstallDir} options={diskOptions} compact />
      </div>
    </div>
  </header>

  <div {@attach smoothScroll} class="scroll-gpu flex-1 overflow-y-auto px-8 py-6">
    <div class="max-w-6xl mx-auto flex flex-col gap-6 pb-10">
      {#if !status.installed}
        <div class="glass-panel rounded-2xl p-5 border border-amber-400/40 bg-amber-500/10 flex items-center gap-3 text-xs">
          <AlertTriangle class="w-5 h-5 text-amber-300 shrink-0" />
          <div>
            <div class="font-bold text-amber-200">
              {lang === "ru" ? "Движок aria2c не установлен в системе" : "aria2c is not installed"}
            </div>
            <div class="text-[var(--text-secondary)] mt-0.5">
              {lang === "ru" ? "Установи пакет одной командой:" : "Install with:"}
              <code class="px-1.5 py-0.5 rounded bg-black/40 text-white ml-1">sudo pacman -S aria2</code>
            </div>
          </div>
        </div>
      {/if}

      <!-- Direct Magnet / .torrent / URL + Speed Limits -->
      <div class="grid grid-cols-1 lg:grid-cols-3 gap-4">
        <form
          class="lg:col-span-2 glass-panel rounded-2xl p-4 flex flex-wrap items-center gap-2 text-xs"
          onsubmit={(e) => {
            e.preventDefault();
            handleAddDirectUri();
          }}
        >
          <input
            type="text"
            bind:value={magnetOrUrl}
            placeholder={lang === "ru"
              ? "Вставь magnet:?xt=..., URL или выбери .torrent файл..."
              : "Paste magnet:?xt=..., URL or open a .torrent file..."}
            class="flex-1 min-w-[200px] px-3.5 py-2.5 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
          />

          <button
            type="button"
            disabled={!status.installed}
            class="glass-pill px-3 py-2.5 rounded-xl flex items-center gap-1.5 cursor-pointer disabled:opacity-45"
            title={lang === "ru" ? "Открыть .torrent с выбором файлов" : "Open .torrent & select files"}
            onclick={handlePickTorrentFile}
          >
            <FileUp class="w-3.5 h-3.5 text-[var(--accent)]" />
            <span>.torrent</span>
          </button>

          {#if isMagnetInput}
            <button
              type="button"
              disabled={!status.installed}
              class="glass-pill px-3 py-2.5 rounded-xl flex items-center gap-1.5 cursor-pointer disabled:opacity-45"
              title={lang === "ru" ? "Выбрать файлы торрента перед загрузкой" : "Select files before downloading"}
              onclick={handleSelectMagnetFiles}
            >
              <FolderTree class="w-3.5 h-3.5 text-[var(--accent)]" />
              <span>{lang === "ru" ? "Файлы" : "Files"}</span>
            </button>
          {/if}

          <button
            type="submit"
            disabled={!magnetOrUrl.trim() || !status.installed}
            class="btn-primary px-4 py-2.5 rounded-xl flex items-center gap-1.5 cursor-pointer disabled:opacity-45"
          >
            <Plus class="w-4 h-4" />
            <span>{lang === "ru" ? "Скачать" : "Download"}</span>
          </button>
        </form>

        <!-- Speed Limits -->
        <div class="glass-panel rounded-2xl p-4 flex flex-col gap-2 text-xs">
          <div class="flex items-center justify-between">
            <span class="font-semibold flex items-center gap-1.5">
              <Gauge class="w-3.5 h-3.5 text-[var(--accent)]" />
              {lang === "ru" ? "Лимиты (КБ/с, 0=∞)" : "Limits (KB/s, 0=∞)"}
            </span>
            <button
              type="button"
              class="text-[11px] text-[var(--accent)] font-semibold hover:underline cursor-pointer"
              onclick={handleSaveSpeedLimits}
            >
              {lang === "ru" ? "Применить" : "Apply"}
            </button>
          </div>
          <div class="grid grid-cols-2 gap-2">
            <label class="flex flex-col gap-0.5 text-[10px] text-[var(--text-secondary)]">
              <span>↓ Down</span>
              <input
                type="number"
                min="0"
                step="500"
                bind:value={maxDownKbps}
                class="px-2.5 py-1 rounded-lg bg-black/30 border border-white/10 text-xs text-white"
              />
            </label>
            <label class="flex flex-col gap-0.5 text-[10px] text-[var(--text-secondary)]">
              <span>↑ Up</span>
              <input
                type="number"
                min="0"
                step="250"
                bind:value={maxUpKbps}
                class="px-2.5 py-1 rounded-lg bg-black/30 border border-white/10 text-xs text-white"
              />
            </label>
          </div>
        </div>
      </div>

      <!-- Download Queue -->
      <section class="glass-panel rounded-2xl p-5 flex flex-col gap-4">
        <div class="flex items-center justify-between">
          <h2 class="text-sm font-bold">
            {lang === "ru" ? "Очередь и завершённые" : "Queue & Completed"} ({status.downloads.length})
          </h2>
          <button
            type="button"
            class="glass-pill px-3 py-1.5 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer"
            onclick={pollStatus}
          >
            <RefreshCw class="w-3.5 h-3.5" />
          </button>
        </div>

        {#if status.downloads.length === 0}
          <div class="text-xs text-[var(--text-secondary)] py-6 text-center">
            {lang === "ru"
              ? "Очередь пуста. Вставь magnet/URL, открой .torrent файл выше или подключи свой JSON-источник ниже."
              : "Queue is empty. Paste a magnet/URL, pick a .torrent file above, or add a JSON source below."}
          </div>
        {:else}
          <div class="flex flex-col gap-3">
            {#each status.downloads as dl (dl.gid)}
              <div class="p-4 rounded-2xl bg-black/25 border border-white/10 flex flex-col gap-2.5">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <div class="min-w-0 flex-1">
                    <div class="text-sm font-bold truncate">{dl.name}</div>
                    <div class="text-[11px] text-[var(--text-secondary)] flex flex-wrap items-center gap-3 mt-0.5">
                      <span class="uppercase font-semibold text-[var(--accent)]">{dl.status}</span>
                      <span>
                        {formatBytes(dl.completedLength, lang)} / {formatBytes(dl.totalLength, lang)}
                      </span>
                      {#if dl.downloadSpeed > 0}
                        <span class="text-emerald-300">↓ {formatBytes(dl.downloadSpeed, lang)}/s</span>
                      {/if}
                      {#if dl.uploadSpeed > 0}
                        <span class="text-sky-300">↑ {formatBytes(dl.uploadSpeed, lang)}/s</span>
                      {/if}
                    </div>
                  </div>

                  <div class="flex flex-wrap items-center gap-1.5 text-xs shrink-0">
                    {#if dl.status === "active"}
                      <button
                        type="button"
                        class="glass-pill p-2 rounded-xl cursor-pointer"
                        title={lang === "ru" ? "Пауза" : "Pause"}
                        onclick={() => api.pauseDownload(dl.gid).then(pollStatus)}
                      >
                        <Pause class="w-3.5 h-3.5" />
                      </button>
                    {:else if dl.status === "paused" || dl.status === "waiting"}
                      <button
                        type="button"
                        class="glass-pill p-2 rounded-xl cursor-pointer"
                        title={lang === "ru" ? "Продолжить" : "Resume"}
                        onclick={() => api.resumeDownload(dl.gid).then(pollStatus)}
                      >
                        <Play class="w-3.5 h-3.5" />
                      </button>
                    {/if}

                    {#if dl.status !== "complete" && dl.status !== "removed"}
                      <button
                        type="button"
                        class="glass-pill px-2.5 py-1.5 rounded-xl flex items-center gap-1 cursor-pointer"
                        title={lang === "ru" ? "Выбор файлов торрента" : "Select torrent files"}
                        onclick={() => {
                          uiAudio.playClick();
                          filePickerModal = { mode: "existing", existingGid: dl.gid };
                        }}
                      >
                        <FolderTree class="w-3.5 h-3.5 text-[var(--accent)]" />
                        <span>{lang === "ru" ? "Файлы" : "Files"}</span>
                      </button>
                    {/if}

                    {#if dl.status === "complete"}
                      <button
                        type="button"
                        disabled={busyAddGid === dl.gid}
                        class="btn-primary px-3.5 py-1.5 rounded-xl flex items-center gap-1.5 cursor-pointer disabled:opacity-60"
                        title={lang === "ru"
                          ? "Автоматически распакует архив, запустит setup.exe (если нужно) или сразу добавит игру с обложкой и логотипом"
                          : "Automatically extracts archives, launches setup wizard if needed, or adds game with art & metadata"}
                        onclick={() => handleAutoAddToLibrary(dl.gid, dl.name, dl.dir)}
                      >
                        {#if busyAddGid === dl.gid}
                          <Loader2 class="w-3.5 h-3.5 animate-spin" />
                          <span>{busyAddStage || "..."}</span>
                        {:else}
                          <PlusCircle class="w-3.5 h-3.5" />
                          <span>{lang === "ru" ? "В библиотеку" : "Add to Library"}</span>
                        {/if}
                      </button>
                    {/if}

                    <button
                      type="button"
                      class="glass-pill p-2 rounded-xl cursor-pointer"
                      title={dl.dir}
                      onclick={() => {
                        uiAudio.playClick();
                        api
                          .openLocalPath(dl.dir || settings.defaultDownloadDir)
                          .catch((e) => onNotify(String(e)));
                      }}
                    >
                      <FolderOpen class="w-3.5 h-3.5" />
                    </button>

                    <button
                      type="button"
                      class="glass-pill p-2 rounded-xl text-red-400 hover:bg-red-500/20 cursor-pointer"
                      onclick={() => api.removeDownload(dl.gid).then(pollStatus)}
                    >
                      <Trash2 class="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>

                <!-- Progress bar -->
                <div class="w-full h-1.5 rounded-full bg-black/45 overflow-hidden">
                  <div
                    class="h-full transition-all duration-300"
                    style="width: {dl.totalLength > 0
                      ? Math.min(100, Math.round((dl.completedLength / dl.totalLength) * 100))
                      : dl.status === 'complete'
                        ? 100
                        : 0}%; background: {dl.status === 'complete'
                      ? '#5ef2a5'
                      : 'rgb(var(--rgb-primary))'};"
                  ></div>
                </div>
                {#if dl.errorMessage}
                  <div class="text-[11px] text-red-300">{dl.errorMessage}</div>
                {/if}
              </div>
            {/each}
          </div>
        {/if}
      </section>

      <!-- Catalog Search (sources are managed in Settings) -->
      <section class="glass-panel rounded-2xl p-5 flex flex-col gap-4">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <h2 class="text-sm font-bold flex items-center gap-2">
            <Globe class="w-4 h-4 text-[var(--accent)]" />
            <span>
              {lang === "ru" ? "Поиск по подключённым каталогам" : "Search Connected Catalogs"}
            </span>
            {#if sources.length > 0}
              <span class="text-[10px] font-semibold px-2 py-0.5 rounded-md bg-emerald-400/15 text-emerald-300 flex items-center gap-1">
                <Zap class="w-2.5 h-2.5" />
                SQLite FTS5
              </span>
            {/if}
          </h2>

          <button
            type="button"
            class="glass-pill px-3 py-1.5 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer"
            onclick={onOpenSettings}
          >
            <Settings class="w-3.5 h-3.5 text-[var(--accent)]" />
            <span>{lang === "ru" ? "Источники в Настройках" : "Manage Sources"}</span>
          </button>
        </div>

        {#if sources.length === 0}
          <div class="text-xs text-[var(--text-secondary)] py-3 flex items-center justify-between gap-3">
            <span>
              {lang === "ru"
                ? "Источники загрузок ещё не подключены — добавь JSON-каталоги в Настройках."
                : "No download sources connected yet — add JSON feeds in Settings."}
            </span>
          </div>
        {:else}
          <!-- Filter pills per source (read-only selection) -->
          <div class="flex flex-wrap items-center gap-2">
            <button
              type="button"
              class="px-3 py-1.5 rounded-xl text-xs font-medium border transition-colors cursor-pointer"
              style={activeSourceFilter === null
                ? "background: rgba(var(--rgb-primary), 0.24); border-color: rgba(var(--rgb-primary), 0.5); color: var(--text-primary);"
                : "border-color: var(--border-subtle); color: var(--text-secondary);"}
              onclick={() => {
                uiAudio.playClick();
                activeSourceFilter = null;
                runSourceSearch();
              }}
            >
              {lang === "ru" ? "Все источники" : "All Sources"}
            </button>

            {#each sources as src (src.id)}
              <button
                type="button"
                class="px-3 py-1.5 rounded-xl text-xs flex items-center gap-2 border transition-colors cursor-pointer"
                style={activeSourceFilter === src.id
                  ? "background: rgba(var(--rgb-primary), 0.24); border-color: rgba(var(--rgb-primary), 0.5); color: var(--text-primary);"
                  : "background: rgba(var(--rgb-surface-highest), 0.5); border-color: var(--border-subtle); color: var(--text-secondary);"}
                onclick={() => {
                  uiAudio.playClick();
                  activeSourceFilter = activeSourceFilter === src.id ? null : src.id;
                  runSourceSearch();
                }}
              >
                <span class="font-semibold">{src.name}</span>
                <span class="text-[10px] opacity-70">({src.itemCount})</span>
              </button>
            {/each}
          </div>

          <!-- Instant FTS5 Search + Sort bar -->
          <div class="flex flex-wrap items-center gap-2.5">
            <div class="relative flex-1 min-w-[240px]">
              <Search class="w-4 h-4 absolute left-3.5 top-1/2 -translate-y-1/2 text-[var(--text-secondary)]" />
              <input
                type="text"
                bind:value={sourceQuery}
                oninput={runSourceSearch}
                placeholder={lang === "ru"
                  ? "Мгновенный поиск по FTS5-индексу..."
                  : "Instant FTS5 catalog search..."}
                class="w-full pl-10 pr-4 py-2 rounded-xl text-xs bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)]"
              />
            </div>

            <div class="flex items-center gap-1.5 text-xs">
              <ArrowUpDown class="w-3.5 h-3.5 text-[var(--text-secondary)]" />
              <div class="w-48">
                <GlassSelect
                  bind:value={sourceSort}
                  options={sortOptions}
                  fullWidth
                  compact
                  onchange={() => runSourceSearch()}
                />
              </div>
            </div>
          </div>

          <!-- Match count + query speed -->
          <div class="flex items-center justify-between text-[11px] text-[var(--text-secondary)] px-1">
            <span>
              {lang === "ru"
                ? `Найдено: ${totalSourceMatches} (показано ${sourceResults.length})`
                : `Found: ${totalSourceMatches} (showing ${sourceResults.length})`}
            </span>
            <span class="font-mono text-emerald-300/85">FTS5: {searchElapsedMs.toFixed(1)} ms</span>
          </div>

          {#if sourceResults.length > 0}
            <div class="flex flex-col gap-2 max-h-96 overflow-y-auto pr-1">
              {#each sourceResults as entry, idx (`${entry.sourceId}-${idx}-${entry.title}`)}
                <div class="p-3 rounded-xl bg-black/25 border border-white/10 flex flex-wrap items-center justify-between gap-3">
                  <div class="min-w-0 flex-1">
                    <div class="text-xs font-bold truncate">{entry.title}</div>
                    <div class="text-[10px] text-[var(--text-secondary)] flex flex-wrap items-center gap-2 mt-0.5">
                      <span>{entry.sourceName}</span>
                      {#if entry.fileSize}
                        <span>• {entry.fileSize}</span>
                      {/if}
                      {#if entry.uploadDate}
                        <span>• {entry.uploadDate.slice(0, 10)}</span>
                      {/if}
                      {#if getEntryDownloadKind(entry).directUri}
                        <span class="px-1.5 py-0.5 rounded bg-emerald-400/15 text-emerald-300 font-semibold">
                          {getEntryDownloadKind(entry).isMagnet ? "Magnet / Torrent" : "Direct"}
                        </span>
                      {:else if getEntryDownloadKind(entry).hosterUris.length > 0}
                        <span class="px-1.5 py-0.5 rounded bg-amber-400/15 text-amber-200 font-semibold">
                          {lang === "ru" ? "Файлообменник" : "Web Hoster"}
                        </span>
                      {/if}
                    </div>
                  </div>
                  <div class="flex flex-wrap items-center gap-1.5 shrink-0">
                    {#if getEntryDownloadKind(entry).directUri}
                      {#if getEntryDownloadKind(entry).isMagnet}
                        <button
                          type="button"
                          disabled={!status.installed}
                          class="glass-pill px-2.5 py-1.5 rounded-xl text-xs flex items-center gap-1 cursor-pointer disabled:opacity-45"
                          title={lang === "ru" ? "Выбрать файлы перед скачиванием" : "Select files before downloading"}
                          onclick={() => startCatalogEntry(entry, true)}
                        >
                          <FolderTree class="w-3.5 h-3.5 text-[var(--accent)]" />
                          <span>{lang === "ru" ? "Файлы" : "Files"}</span>
                        </button>
                      {/if}
                      <button
                        type="button"
                        disabled={!status.installed}
                        class="btn-primary px-3.5 py-1.5 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer disabled:opacity-45"
                        onclick={() => startCatalogEntry(entry, false)}
                      >
                        <Download class="w-3.5 h-3.5" />
                        <span>{lang === "ru" ? "Скачать" : "Get"}</span>
                      </button>
                    {:else}
                      {#each getEntryDownloadKind(entry).hosterUris.slice(0, 3) as hUri (hUri)}
                        <button
                          type="button"
                          class="glass-pill px-3 py-1.5 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer"
                          title={hUri}
                          onclick={() => {
                            uiAudio.playClick();
                            api.openExternalUrl(hUri).catch((e) => onNotify(String(e)));
                          }}
                        >
                          <ExternalLink class="w-3 h-3 text-[var(--accent)]" />
                          <span>{uriHostLabel(hUri)}</span>
                        </button>
                      {/each}
                    {/if}
                  </div>
                </div>
              {/each}
            </div>
          {:else if sourceQuery.trim()}
            <div class="text-center py-6 text-xs text-[var(--text-secondary)]">
              {lang === "ru" ? "Ничего не найдено по запросу." : "No matching entries found."}
            </div>
          {/if}
        {/if}
      </section>
    </div>
  </div>
</div>

{#if filePickerModal}
  <TorrentFilesModal
    mode={filePickerModal.mode}
    torrentPath={filePickerModal.torrentPath ?? null}
    magnetUri={filePickerModal.magnetUri ?? null}
    existingGid={filePickerModal.existingGid ?? null}
    subdirName={filePickerModal.subdirName ?? null}
    destDir={settings.defaultDownloadDir}
    {lang}
    onClose={() => (filePickerModal = null)}
    onApplied={pollStatus}
    {onNotify}
  />
{/if}

{#if installerWizard}
  <InstallerWizardModal
    initialTitle={installerWizard.title}
    initialInstallerExe={installerWizard.installerExe}
    installerSourceDir={installerWizard.sourceDir}
    initialInstallDestDir={selectedInstallDir || settings.defaultInstallDir}
    {lang}
    onClose={() => (installerWizard = null)}
    onAdded={onRefresh}
    {onNotify}
  />
{/if}
