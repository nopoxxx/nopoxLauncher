<script lang="ts">
  import {
    AlertTriangle,
    Archive,
    Download,
    FolderOpen,
    Gauge,
    Globe,
    Pause,
    Play,
    Plus,
    PlusCircle,
    RefreshCw,
    Search,
    Trash2,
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

  let {
    settings,
    lang,
    onNotify,
    onOpenAddWithPrefill,
  }: {
    settings: AppSettings;
    lang: Lang;
    onNotify: (msg: string) => void;
    onOpenAddWithPrefill: (title: string, exePath: string) => void;
  } = $props();

  let status = $state<Aria2Status>({
    installed: true,
    running: false,
    autoPausedForGame: false,
    downloads: [],
  });
  let disks = $state<DiskLibraryInfo[]>([]);
  let selectedDestDir = $state("");
  let magnetOrUrl = $state("");

  // Speed limits
  let maxDownKbps = $state(0);
  let maxUpKbps = $state(0);

  // Hydra JSON user sources (zero built-in lists)
  let sources = $state<DownloadSource[]>([]);
  let newSourceUrl = $state("");
  let sourceQuery = $state("");
  let sourceResults = $state<HydraDownloadEntry[]>([]);
  let busySources = $state(false);
  let extractingGid = $state<string | null>(null);

  const diskOptions = $derived([
    {
      value: settings.defaultDownloadDir,
      label: `${settings.defaultDownloadDir} (default)`,
    },
    ...disks
      .filter((d) => d.path !== settings.defaultDownloadDir)
      .map((d) => ({
        value: d.path,
        label: `${d.path} (${formatBytes(d.freeBytes, lang)} free)`,
      })),
  ]);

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
      await api.addDownloadUri(uri, selectedDestDir || settings.defaultDownloadDir);
      magnetOrUrl = "";
      uiAudio.playSuccess();
      onNotify(lang === "ru" ? "Загрузка добавлена в очередь aria2c" : "Download added to aria2c queue");
      await pollStatus();
    } catch (e) {
      onNotify(String(e));
    }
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

  async function handleAddSource() {
    const url = newSourceUrl.trim();
    if (!url) return;
    busySources = true;
    try {
      const src = await api.addDownloadSource(url);
      newSourceUrl = "";
      sources = await api.listDownloadSources();
      sourceResults = await api.searchDownloadSources(sourceQuery);
      uiAudio.playSuccess();
      onNotify(`${src.name}: ${src.itemCount} записей загружено`);
    } catch (e) {
      onNotify(String(e));
    } finally {
      busySources = false;
    }
  }

  async function handleRefreshSources() {
    busySources = true;
    try {
      sources = await api.refreshDownloadSources();
      sourceResults = await api.searchDownloadSources(sourceQuery);
      uiAudio.playSuccess();
    } catch (e) {
      onNotify(String(e));
    } finally {
      busySources = false;
    }
  }

  async function runSourceSearch() {
    sourceResults = await api.searchDownloadSources(sourceQuery);
  }

  async function startHydraEntry(entry: HydraDownloadEntry) {
    const uri = entry.uris[0];
    if (!uri) {
      onNotify("У этой записи нет ссылки для скачивания");
      return;
    }
    try {
      await api.addDownloadUri(uri, selectedDestDir || settings.defaultDownloadDir);
      uiAudio.playSuccess();
      onNotify(`${lang === "ru" ? "Скачивание начато:" : "Started:"} ${entry.title}`);
      await pollStatus();
    } catch (e) {
      onNotify(String(e));
    }
  }

  async function handleExtract(gid: string, dir: string) {
    extractingGid = gid;
    try {
      const count = await api.extractDownloadArchive(dir);
      uiAudio.playSuccess();
      onNotify(`${lang === "ru" ? "Распаковано архивов:" : "Extracted archives:"} ${count}`);
    } catch (e) {
      onNotify(String(e));
    } finally {
      extractingGid = null;
    }
  }

  async function handleAddCompletedToLibrary(name: string, dir: string) {
    const exes = await api.scanDownloadExecutables(dir);
    uiAudio.playClick();
    onOpenAddWithPrefill(name, exes[0] ?? dir);
  }

  onMount(() => {
    selectedDestDir = settings.defaultDownloadDir;
    maxDownKbps = settings.downloadMaxDownKbps;
    maxUpKbps = settings.downloadMaxUpKbps;

    (async () => {
      await pollStatus();
      const [d, s] = await Promise.all([api.listLibraryDisks(), api.listDownloadSources()]);
      disks = d;
      sources = s;
      if (s.length > 0) {
        sourceResults = await api.searchDownloadSources("");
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

    <div class="flex items-center gap-2 text-xs">
      <span class="text-[var(--text-secondary)]">{lang === "ru" ? "Папка:" : "Dest:"}</span>
      <GlassSelect bind:value={selectedDestDir} options={diskOptions} compact />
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

      <!-- Direct Magnet / URL + Speed Limits -->
      <div class="grid grid-cols-1 lg:grid-cols-3 gap-4">
        <form
          class="lg:col-span-2 glass-panel rounded-2xl p-4 flex items-center gap-2.5 text-xs"
          onsubmit={(e) => {
            e.preventDefault();
            handleAddDirectUri();
          }}
        >
          <input
            type="text"
            bind:value={magnetOrUrl}
            placeholder={lang === "ru"
              ? "Вставь magnet:?xt=... или прямую HTTP/HTTPS ссылку..."
              : "Paste magnet:?xt=... or direct HTTP/HTTPS URL..."}
            class="flex-1 px-3.5 py-2.5 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
          />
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
              ? "Очередь пуста. Вставь magnet/URL выше или подключи свой JSON-источник ниже."
              : "Queue is empty. Paste a magnet/URL above or add a custom JSON source below."}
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

                  <div class="flex items-center gap-1.5 text-xs shrink-0">
                    {#if dl.status === "active"}
                      <button
                        type="button"
                        class="glass-pill p-2 rounded-xl cursor-pointer"
                        onclick={() => api.pauseDownload(dl.gid).then(pollStatus)}
                      >
                        <Pause class="w-3.5 h-3.5" />
                      </button>
                    {:else if dl.status === "paused" || dl.status === "waiting"}
                      <button
                        type="button"
                        class="glass-pill p-2 rounded-xl cursor-pointer"
                        onclick={() => api.resumeDownload(dl.gid).then(pollStatus)}
                      >
                        <Play class="w-3.5 h-3.5" />
                      </button>
                    {/if}

                    {#if dl.status === "complete"}
                      <button
                        type="button"
                        disabled={extractingGid === dl.gid}
                        class="glass-pill px-3 py-1.5 rounded-xl flex items-center gap-1.5 cursor-pointer disabled:opacity-45"
                        onclick={() => handleExtract(dl.gid, dl.dir)}
                      >
                        <Archive class="w-3.5 h-3.5 text-[var(--accent)]" />
                        <span>{lang === "ru" ? "Распаковать" : "Extract"}</span>
                      </button>
                      <button
                        type="button"
                        class="btn-primary px-3 py-1.5 rounded-xl flex items-center gap-1.5 cursor-pointer"
                        onclick={() => handleAddCompletedToLibrary(dl.name, dl.dir)}
                      >
                        <PlusCircle class="w-3.5 h-3.5" />
                        <span>{lang === "ru" ? "В библиотеку" : "Add to Library"}</span>
                      </button>
                    {/if}

                    <button
                      type="button"
                      class="glass-pill p-2 rounded-xl cursor-pointer"
                      title={dl.dir}
                      onclick={() => api.openLocalPath(dl.dir)}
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

      <!-- User-Added Hydra-Compatible JSON Sources (Zero built-in lists) -->
      <section class="glass-panel rounded-2xl p-5 flex flex-col gap-4">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 class="text-sm font-bold flex items-center gap-2">
              <Globe class="w-4 h-4 text-[var(--accent)]" />
              <span>
                {lang === "ru"
                  ? "Пользовательские источники загрузок (Hydra JSON)"
                  : "Custom Download Sources (Hydra JSON)"}
              </span>
            </h2>
            <p class="text-[11px] text-[var(--text-secondary)] mt-0.5">
              {lang === "ru"
                ? "Встроенных списков нет — ты сам добавляешь URL любых совместимых JSON-фидов."
                : "No built-in lists — add any compatible external JSON source URLs yourself."}
            </p>
          </div>
          {#if sources.length > 0}
            <button
              type="button"
              disabled={busySources}
              class="glass-pill px-3 py-1.5 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer"
              onclick={handleRefreshSources}
            >
              <RefreshCw class="w-3.5 h-3.5 {busySources ? 'animate-spin' : ''}" />
              <span>{lang === "ru" ? "Обновить все" : "Refresh All"}</span>
            </button>
          {/if}
        </div>

        <form
          class="flex gap-2 text-xs"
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
            class="glass-pill px-4 py-2 rounded-xl font-medium cursor-pointer disabled:opacity-45"
          >
            + {lang === "ru" ? "Добавить источник" : "Add Source"}
          </button>
        </form>

        {#if sources.length > 0}
          <div class="flex flex-wrap gap-2">
            {#each sources as src (src.id)}
              <div class="glass-pill px-3 py-1.5 rounded-xl text-xs flex items-center gap-2">
                <span class="font-semibold">{src.name}</span>
                <span class="text-[10px] text-[var(--text-secondary)]">({src.itemCount})</span>
                <button
                  type="button"
                  class="text-red-400 hover:text-red-300 cursor-pointer"
                  onclick={async () => {
                    await api.deleteDownloadSource(src.id);
                    sources = await api.listDownloadSources();
                    await runSourceSearch();
                  }}
                >
                  <Trash2 class="w-3 h-3" />
                </button>
              </div>
            {/each}
          </div>

          <!-- Search across user JSON sources -->
          <div class="relative">
            <Search class="w-4 h-4 absolute left-3.5 top-1/2 -translate-y-1/2 text-[var(--text-secondary)]" />
            <input
              type="text"
              bind:value={sourceQuery}
              oninput={runSourceSearch}
              placeholder={lang === "ru" ? "Поиск по подключённым источникам..." : "Search connected sources..."}
              class="w-full pl-10 pr-4 py-2 rounded-xl text-xs bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)]"
            />
          </div>

          {#if sourceResults.length > 0}
            <div class="flex flex-col gap-2 max-h-80 overflow-y-auto pr-1">
              {#each sourceResults as entry, idx (idx)}
                <div class="p-3 rounded-xl bg-black/25 border border-white/10 flex items-center justify-between gap-3">
                  <div class="min-w-0">
                    <div class="text-xs font-bold truncate">{entry.title}</div>
                    <div class="text-[10px] text-[var(--text-secondary)] flex gap-2.5 mt-0.5">
                      <span>{entry.sourceName}</span>
                      {#if entry.fileSize}
                        <span>• {entry.fileSize}</span>
                      {/if}
                      {#if entry.uploadDate}
                        <span>• {entry.uploadDate.slice(0, 10)}</span>
                      {/if}
                    </div>
                  </div>
                  <button
                    type="button"
                    disabled={!status.installed}
                    class="btn-primary px-3.5 py-1.5 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer shrink-0 disabled:opacity-45"
                    onclick={() => startHydraEntry(entry)}
                  >
                    <Download class="w-3.5 h-3.5" />
                    <span>{lang === "ru" ? "Скачать" : "Get"}</span>
                  </button>
                </div>
              {/each}
            </div>
          {/if}
        {/if}
      </section>
    </div>
  </div>
</div>
