<script lang="ts">
  import {
    Check,
    Cpu,
    Download,
    Flame,
    Gauge,
    HardDrive,
    RefreshCw,
    Save,
    Trash2,
    Wrench,
  } from "lucide-svelte";
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import { formatBytes } from "../lib/format";
  import type { Lang } from "../lib/i18n";
  import { smoothScroll } from "../lib/smoothScroll";
  import type {
    InstalledProton,
    MangoHudConfig,
    ProtonDownloadProgress,
    ProtonRelease,
    ShaderCacheEntry,
  } from "../lib/types";
  import GlassSelect from "./GlassSelect.svelte";

  let {
    lang,
    onNotify,
  }: {
    lang: Lang;
    onNotify: (msg: string) => void;
  } = $props();

  let activeTool = $state<"proton" | "mangohud" | "shaders">("proton");

  // Proton Manager state
  let installedProtons = $state<InstalledProton[]>([]);
  let protonFlavor = $state<"ge-proton" | "proton-cachyos" | "proton-em" | "wine-ge">("ge-proton");
  let releases = $state<ProtonRelease[]>([]);
  let loadingReleases = $state(false);
  let activeDownload = $state<ProtonDownloadProgress | null>(null);

  const protonFlavors = [
    { id: "ge-proton", label: "GE-Proton", repo: "GloriousEggroll/proton-ge-custom" },
    { id: "proton-cachyos", label: "Proton-CachyOS (SLR)", repo: "CachyOS/proton-cachyos" },
    { id: "proton-em", label: "Proton-EM", repo: "Etaash-mathamsetty/Proton" },
    { id: "wine-ge", label: "Wine-GE", repo: "GloriousEggroll/wine-ge-custom" },
  ] as const;

  const currentFlavorInfo = $derived(
    protonFlavors.find((f) => f.id === protonFlavor) ?? protonFlavors[0]
  );

  // Shader cache state
  let shaderCaches = $state<ShaderCacheEntry[]>([]);
  let loadingShaders = $state(false);

  // MangoHud state
  let hud = $state<MangoHudConfig>({
    fps: true,
    frametime: true,
    frameTiming: true,
    cpuStats: true,
    cpuTemp: true,
    gpuStats: true,
    gpuTemp: true,
    vram: true,
    ram: true,
    gamemode: true,
    vulkanDriver: false,
    wine: true,
    horizontal: false,
    fpsLimit: 0,
    position: "top-left",
    fontSize: 20,
    backgroundAlpha: 0.45,
    roundCorners: 10,
  });
  let hudSaved = $state(false);

  const totalShaderBytes = $derived(shaderCaches.reduce((acc, s) => acc + s.totalBytes, 0));
  const downloadPct = $derived(
    activeDownload && activeDownload.totalBytes > 0
      ? Math.round((activeDownload.downloadedBytes / activeDownload.totalBytes) * 100)
      : 0
  );

  const positionOptions = [
    { value: "top-left", label: "Top Left" },
    { value: "top-right", label: "Top Right" },
    { value: "bottom-left", label: "Bottom Left" },
    { value: "bottom-right", label: "Bottom Right" },
  ];

  const hudPreviewPositionClass = $derived.by(() => {
    if (hud.position === "top-right") return "top-4 right-4";
    if (hud.position === "bottom-left") return "bottom-4 left-4";
    if (hud.position === "bottom-right") return "bottom-4 right-4";
    return "top-4 left-4";
  });

  async function loadProtons() {
    installedProtons = await api.listInstalledProtons();
  }

  async function loadReleases() {
    loadingReleases = true;
    try {
      releases = await api.fetchProtonReleases(protonFlavor);
    } catch (e) {
      onNotify(String(e));
    } finally {
      loadingReleases = false;
    }
  }

  async function installRelease(rel: ProtonRelease) {
    uiAudio.playClick();
    activeDownload = {
      tagName: rel.tagName,
      stage: "downloading",
      downloadedBytes: 0,
      totalBytes: rel.sizeBytes,
      message: null,
    };
    try {
      await api.installGeProton(rel.tagName, rel.downloadUrl);
      uiAudio.playSuccess();
      onNotify(`${rel.tagName} ${lang === "ru" ? "установлен!" : "installed!"}`);
      await loadProtons();
      await loadReleases();
    } catch (e) {
      onNotify(String(e));
    } finally {
      activeDownload = null;
    }
  }

  async function removeProton(p: InstalledProton) {
    try {
      await api.removeInstalledProton(p.path);
      uiAudio.playClick();
      await loadProtons();
      if (releases.length > 0) await loadReleases();
    } catch (e) {
      onNotify(String(e));
    }
  }

  async function loadShaders() {
    loadingShaders = true;
    try {
      shaderCaches = await api.listShaderCaches();
    } finally {
      loadingShaders = false;
    }
  }

  async function clearOneShader(entry: ShaderCacheEntry) {
    const freed = await api.clearShaderCache(entry.gameId);
    uiAudio.playSuccess();
    onNotify(
      `${entry.gameTitle}: ${lang === "ru" ? "освобождено" : "freed"} ${formatBytes(freed, lang)}`
    );
    await loadShaders();
  }

  async function clearAllShaders() {
    let freed = 0;
    for (const s of shaderCaches) {
      freed += await api.clearShaderCache(s.gameId);
    }
    uiAudio.playSuccess();
    onNotify(`${lang === "ru" ? "Всего освобождено" : "Total freed"}: ${formatBytes(freed, lang)}`);
    await loadShaders();
  }

  async function saveMangoHud() {
    try {
      const path = await api.saveMangoHudConfig(hud);
      uiAudio.playSuccess();
      hudSaved = true;
      onNotify(`${lang === "ru" ? "Сохранено в" : "Saved to"} ${path}`);
      setTimeout(() => (hudSaved = false), 2000);
    } catch (e) {
      onNotify(String(e));
    }
  }

  onMount(() => {
    let unlisten: (() => void) | null = null;
    (async () => {
      await Promise.all([loadProtons(), loadShaders()]);
      hud = await api.getMangoHudConfig();
      unlisten = await api.onProtonDownloadProgress((p) => {
        activeDownload = p;
      });
    })();
    return () => unlisten?.();
  });
</script>

<div class="h-full flex flex-col overflow-hidden">
  <!-- Header + Tool Switcher -->
  <header
    class="px-8 pt-6 pb-4 border-b border-white/10 flex flex-wrap items-center justify-between gap-4"
  >
    <div class="flex items-center gap-2.5">
      <Wrench class="w-6 h-6 text-[var(--accent)]" />
      <h1 class="text-2xl font-bold">
        {lang === "ru" ? "Инструменты Linux" : "Linux Gaming Tools"}
      </h1>
    </div>

    <div class="glass-pill p-1 rounded-2xl flex items-center gap-1 text-xs">
      {#each [
        { id: "proton", label: lang === "ru" ? "Менеджер Proton" : "Proton Manager", icon: Cpu },
        { id: "mangohud", label: lang === "ru" ? "Конструктор MangoHud" : "MangoHud Builder", icon: Gauge },
        { id: "shaders", label: lang === "ru" ? "Кэш шейдеров" : "Shader Cache", icon: Flame },
      ] as tab}
        <button
          type="button"
          class="px-3.5 py-2 rounded-xl font-medium flex items-center gap-2 transition-all cursor-pointer"
          style={activeTool === tab.id
            ? "background: rgba(var(--rgb-primary), 0.25); color: var(--text-primary);"
            : "color: var(--text-secondary);"}
          onclick={() => {
            uiAudio.playClick();
            activeTool = tab.id as typeof activeTool;
          }}
        >
          <tab.icon class="w-3.5 h-3.5" />
          <span>{tab.label}</span>
        </button>
      {/each}
    </div>
  </header>

  <div {@attach smoothScroll} class="scroll-gpu flex-1 overflow-y-auto px-8 py-6">
    <!-- 1. PROTON MANAGER -->
    {#if activeTool === "proton"}
      <div class="max-w-5xl mx-auto flex flex-col gap-6 pb-10">
        {#if activeDownload}
          <div class="glass-panel-strong rounded-2xl p-4 flex flex-col gap-2 border border-[var(--accent)]/50">
            <div class="flex items-center justify-between text-xs font-semibold">
              <span>
                {activeDownload.tagName} —
                {activeDownload.stage === "extracting"
                  ? lang === "ru"
                    ? "Распаковка..."
                    : "Extracting..."
                  : `${downloadPct}% (${formatBytes(activeDownload.downloadedBytes, lang)} / ${formatBytes(activeDownload.totalBytes, lang)})`}
              </span>
            </div>
            <div class="w-full h-2 rounded-full bg-black/40 overflow-hidden">
              <div
                class="h-full transition-all duration-300"
                style="width: {activeDownload.stage === 'extracting' ? 100 : downloadPct}%; background: rgb(var(--rgb-primary));"
              ></div>
            </div>
          </div>
        {/if}

        <!-- Installed Protons -->
        <section class="glass-panel rounded-2xl p-5 flex flex-col gap-4">
          <div class="flex items-center justify-between">
            <h2 class="text-sm font-bold">
              {lang === "ru" ? "Установленные версии Proton" : "Installed Proton Versions"} ({installedProtons.length})
            </h2>
            <button
              type="button"
              class="glass-pill px-3 py-1.5 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer"
              onclick={() => {
                uiAudio.playClick();
                loadProtons();
              }}
            >
              <RefreshCw class="w-3.5 h-3.5" />
              {lang === "ru" ? "Обновить" : "Refresh"}
            </button>
          </div>

          {#if installedProtons.length === 0}
            <div class="text-xs text-[var(--text-secondary)]">
              {lang === "ru" ? "Установленных версий Proton не найдено." : "No installed Proton versions found."}
            </div>
          {:else}
            <div class="grid grid-cols-1 md:grid-cols-2 gap-3">
              {#each installedProtons as p (p.path)}
                <div class="p-3.5 rounded-xl bg-black/25 border border-white/10 flex items-center justify-between gap-3">
                  <div class="min-w-0">
                    <div class="text-sm font-semibold truncate">{p.name}</div>
                    <div class="text-[11px] text-[var(--text-secondary)] flex items-center gap-2 mt-0.5">
                      <span>{p.source}</span>
                      <span>•</span>
                      <span>{formatBytes(p.sizeBytes, lang)}</span>
                    </div>
                  </div>
                  {#if p.removable}
                    <button
                      type="button"
                      class="p-2 rounded-xl hover:bg-red-500/20 text-red-400 cursor-pointer shrink-0"
                      title={lang === "ru" ? "Удалить" : "Remove"}
                      onclick={() => removeProton(p)}
                    >
                      <Trash2 class="w-4 h-4" />
                    </button>
                  {/if}
                </div>
              {/each}
            </div>
          {/if}
        </section>

        <!-- Available Proton releases from GitHub (Multi-flavor) -->
        <section class="glass-panel rounded-2xl p-5 flex flex-col gap-4">
          <div class="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h2 class="text-sm font-bold">
                {currentFlavorInfo.label} ({currentFlavorInfo.repo})
              </h2>
              <p class="text-[11px] text-[var(--text-secondary)] mt-0.5">
                {lang === "ru"
                  ? "Устанавливается в ~/.local/share/Steam/compatibilitytools.d/ (доступно и в Steam, и в umu-run)"
                  : "Installs into ~/.local/share/Steam/compatibilitytools.d/ (available to both Steam and umu-run)"}
              </p>
            </div>
            <button
              type="button"
              disabled={loadingReleases}
              class="btn-primary px-4 py-2 rounded-xl text-xs flex items-center gap-2 cursor-pointer disabled:opacity-50"
              onclick={loadReleases}
            >
              <RefreshCw class="w-3.5 h-3.5 {loadingReleases ? 'animate-spin' : ''}" />
              {lang === "ru" ? "Загрузить список релизов" : "Fetch Releases"}
            </button>
          </div>

          <!-- Flavor Switcher -->
          <div class="flex flex-wrap items-center gap-2 text-xs">
            {#each protonFlavors as fl (fl.id)}
              <button
                type="button"
                class="px-3.5 py-1.5 rounded-xl font-medium border transition-all cursor-pointer"
                style={protonFlavor === fl.id
                  ? "background: rgba(var(--rgb-primary), 0.24); border-color: rgba(var(--rgb-primary), 0.5); color: var(--text-primary);"
                  : "border-color: var(--border-subtle); color: var(--text-secondary);"}
                onclick={() => {
                  uiAudio.playClick();
                  protonFlavor = fl.id;
                  releases = [];
                  loadReleases();
                }}
              >
                {fl.label}
              </button>
            {/each}
          </div>

          {#if releases.length > 0}
            <div class="flex flex-col gap-2">
              {#each releases as rel (rel.tagName)}
                <div class="p-3.5 rounded-xl bg-black/25 border border-white/10 flex items-center justify-between gap-4">
                  <div class="min-w-0">
                    <div class="text-sm font-semibold">{rel.tagName}</div>
                    <div class="text-[11px] text-[var(--text-secondary)]">
                      {rel.publishedAt.slice(0, 10)} • {formatBytes(rel.sizeBytes, lang)}
                    </div>
                  </div>
                  {#if rel.installed}
                    <span class="px-3 py-1.5 rounded-xl text-xs font-semibold bg-emerald-500/20 text-emerald-300 flex items-center gap-1.5">
                      <Check class="w-3.5 h-3.5" />
                      {lang === "ru" ? "Установлено" : "Installed"}
                    </span>
                  {:else}
                    <button
                      type="button"
                      disabled={activeDownload !== null}
                      class="glass-pill px-3.5 py-2 rounded-xl text-xs font-medium flex items-center gap-1.5 cursor-pointer disabled:opacity-40"
                      onclick={() => installRelease(rel)}
                    >
                      <Download class="w-3.5 h-3.5" />
                      {lang === "ru" ? "Установить" : "Install"}
                    </button>
                  {/if}
                </div>
              {/each}
            </div>
          {/if}
        </section>
      </div>

    <!-- 2. VISUAL MANGOHUD BUILDER -->
    {:else if activeTool === "mangohud"}
      <div class="max-w-6xl mx-auto grid grid-cols-1 lg:grid-cols-5 gap-6 pb-10">
        <!-- Controls (3 cols) -->
        <section class="lg:col-span-3 glass-panel rounded-2xl p-6 flex flex-col gap-5 text-xs">
          <div class="flex items-center justify-between">
            <h2 class="text-sm font-bold">~/.config/MangoHud/MangoHud.conf</h2>
            <button
              type="button"
              class="btn-primary px-4 py-2 rounded-xl flex items-center gap-2 cursor-pointer"
              onclick={saveMangoHud}
            >
              {#if hudSaved}
                <Check class="w-3.5 h-3.5" />
                {lang === "ru" ? "Сохранено" : "Saved"}
              {:else}
                <Save class="w-3.5 h-3.5" />
                {lang === "ru" ? "Сохранить конфиг" : "Save Config"}
              {/if}
            </button>
          </div>

          <!-- Toggles grid -->
          <div class="grid grid-cols-2 sm:grid-cols-3 gap-3">
            {#each [
              { key: "fps", label: "FPS" },
              { key: "frametime", label: "Frametime (ms)" },
              { key: "frameTiming", label: lang === "ru" ? "График frametime" : "Frametime Graph" },
              { key: "gpuStats", label: "GPU %" },
              { key: "gpuTemp", label: "GPU °C" },
              { key: "vram", label: "VRAM" },
              { key: "cpuStats", label: "CPU %" },
              { key: "cpuTemp", label: "CPU °C" },
              { key: "ram", label: "RAM" },
              { key: "gamemode", label: "GameMode" },
              { key: "wine", label: "Wine / Proton" },
              { key: "vulkanDriver", label: "Vulkan Driver" },
              { key: "horizontal", label: lang === "ru" ? "Горизонтальный HUD" : "Horizontal HUD" },
            ] as item}
              <label class="p-2.5 rounded-xl bg-black/25 border border-white/10 flex items-center gap-2 cursor-pointer hover:border-white/25">
                <input
                  type="checkbox"
                  checked={Boolean(hud[item.key as keyof MangoHudConfig])}
                  onchange={(e) => {
                    uiAudio.playClick();
                    hud = {
                      ...hud,
                      [item.key]: (e.currentTarget as HTMLInputElement).checked,
                    };
                  }}
                  class="accent-[var(--accent)]"
                />
                <span>{item.label}</span>
              </label>
            {/each}
          </div>

          <!-- Sliders & Position -->
          <div class="grid grid-cols-1 sm:grid-cols-2 gap-4 pt-2 border-t border-white/10">
            <div class="flex flex-col gap-1.5">
              <span class="text-[var(--text-secondary)]">{lang === "ru" ? "Позиция на экране" : "Position"}</span>
              <GlassSelect bind:value={hud.position} options={positionOptions} fullWidth compact />
            </div>

            <label class="flex flex-col gap-1.5">
              <span class="text-[var(--text-secondary)]">
                FPS Limit ({hud.fpsLimit === 0 ? (lang === "ru" ? "без лимита" : "unlimited") : `${hud.fpsLimit} FPS`})
              </span>
              <input type="range" min="0" max="360" step="5" bind:value={hud.fpsLimit} class="accent-[var(--accent)] mt-2" />
            </label>

            <label class="flex flex-col gap-1.5">
              <span class="text-[var(--text-secondary)]">{lang === "ru" ? "Размер шрифта" : "Font Size"} ({hud.fontSize}px)</span>
              <input type="range" min="12" max="36" step="1" bind:value={hud.fontSize} class="accent-[var(--accent)] mt-1" />
            </label>

            <label class="flex flex-col gap-1.5">
              <span class="text-[var(--text-secondary)]">
                {lang === "ru" ? "Прозрачность фона" : "Background Alpha"} ({Math.round(hud.backgroundAlpha * 100)}%)
              </span>
              <input type="range" min="0" max="1" step="0.05" bind:value={hud.backgroundAlpha} class="accent-[var(--accent)] mt-1" />
            </label>

            <label class="flex flex-col gap-1.5">
              <span class="text-[var(--text-secondary)]">{lang === "ru" ? "Скругление углов" : "Corner Radius"} ({hud.roundCorners}px)</span>
              <input type="range" min="0" max="20" step="1" bind:value={hud.roundCorners} class="accent-[var(--accent)] mt-1" />
            </label>
          </div>
        </section>

        <!-- Live HUD Preview (2 cols) -->
        <section class="lg:col-span-2 glass-panel rounded-2xl p-5 flex flex-col gap-3">
          <div class="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
            {lang === "ru" ? "Живое превью оверлея" : "Live Overlay Preview"}
          </div>

          <div
            class="relative flex-1 min-h-[340px] rounded-2xl overflow-hidden border border-white/15"
            style="background: radial-gradient(circle at 65% 40%, rgba(var(--rgb-primary), 0.35), rgba(10, 12, 20, 0.96) 72%);"
          >
            <!-- Simulated MangoHud Box -->
            <div
              class="absolute font-mono text-white shadow-xl transition-all duration-200 {hudPreviewPositionClass} {hud.horizontal
                ? 'flex flex-wrap items-center gap-3 px-3 py-1.5'
                : 'flex flex-col gap-1 px-3.5 py-2.5 min-w-[195px]'}"
              style="background: rgba(0, 0, 0, {hud.backgroundAlpha}); border-radius: {hud.roundCorners}px; font-size: {Math.max(
                10,
                Math.round(hud.fontSize * 0.62)
              )}px;"
            >
              {#if hud.gpuStats || hud.gpuTemp}
                <div class="flex justify-between gap-3">
                  <span class="text-emerald-400 font-bold">GPU</span>
                  <span>
                    {hud.gpuStats ? "78%" : ""}
                    {hud.gpuTemp ? " 64°C" : ""}
                  </span>
                </div>
              {/if}
              {#if hud.vram}
                <div class="flex justify-between gap-3">
                  <span class="text-emerald-300 font-bold">VRAM</span>
                  <span>6.4 GB</span>
                </div>
              {/if}
              {#if hud.cpuStats || hud.cpuTemp}
                <div class="flex justify-between gap-3">
                  <span class="text-sky-400 font-bold">CPU</span>
                  <span>
                    {hud.cpuStats ? "42%" : ""}
                    {hud.cpuTemp ? " 58°C" : ""}
                  </span>
                </div>
              {/if}
              {#if hud.ram}
                <div class="flex justify-between gap-3">
                  <span class="text-violet-300 font-bold">RAM</span>
                  <span>14.2 GB</span>
                </div>
              {/if}
              {#if hud.fps || hud.frametime}
                <div class="flex justify-between gap-3">
                  <span class="text-amber-300 font-bold">VULKAN</span>
                  <span>
                    {hud.fps ? "144 FPS" : ""}
                    {hud.frametime ? " 6.9ms" : ""}
                  </span>
                </div>
              {/if}
              {#if hud.gamemode}
                <div class="flex justify-between gap-3">
                  <span class="text-pink-300 font-bold">GAMEMODE</span>
                  <span class="text-emerald-300">ON</span>
                </div>
              {/if}
              {#if hud.wine}
                <div class="text-white/75 text-[0.85em]">GE-Proton10-1</div>
              {/if}
              {#if hud.vulkanDriver}
                <div class="text-white/65 text-[0.8em]">RADV / Mesa 25</div>
              {/if}
              {#if hud.frameTiming && !hud.horizontal}
                <svg viewBox="0 0 160 28" class="w-full h-6 mt-1">
                  <polyline
                    fill="none"
                    stroke="#5ef2a5"
                    stroke-width="2"
                    points="0,16 18,15 34,17 50,14 68,16 84,12 100,15 118,16 136,14 160,15"
                  />
                </svg>
              {/if}
            </div>
          </div>
        </section>
      </div>

    <!-- 3. SHADER CACHE MANAGER -->
    {:else}
      <div class="max-w-4xl mx-auto flex flex-col gap-5 pb-10">
        <div class="glass-panel rounded-2xl p-5 flex flex-wrap items-center justify-between gap-4">
          <div class="flex items-center gap-3.5">
            <div class="p-3 rounded-xl bg-white/5 text-[var(--accent)]">
              <HardDrive class="w-5 h-5" />
            </div>
            <div>
              <div class="text-xs text-[var(--text-secondary)]">
                {lang === "ru" ? "Общий объём кэша шейдеров (DXVK + VKD3D + Steam)" : "Total Shader Cache (DXVK + VKD3D + Steam)"}
              </div>
              <div class="text-xl font-bold">{formatBytes(totalShaderBytes, lang)}</div>
            </div>
          </div>

          <div class="flex items-center gap-2">
            <button
              type="button"
              class="glass-pill px-3.5 py-2 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer"
              onclick={loadShaders}
            >
              <RefreshCw class="w-3.5 h-3.5 {loadingShaders ? 'animate-spin' : ''}" />
              {lang === "ru" ? "Сканировать" : "Scan"}
            </button>
            {#if shaderCaches.length > 0}
              <button
                type="button"
                class="glass-pill px-4 py-2 rounded-xl text-xs text-red-300 hover:bg-red-500/20 flex items-center gap-1.5 cursor-pointer"
                onclick={clearAllShaders}
              >
                <Trash2 class="w-3.5 h-3.5" />
                {lang === "ru" ? "Очистить всё" : "Clear All"}
              </button>
            {/if}
          </div>
        </div>

        {#if shaderCaches.length === 0}
          <div class="glass-panel rounded-2xl p-10 text-center text-xs text-[var(--text-secondary)]">
            {lang === "ru"
              ? "Кэш шейдеров пуст (или ещё не создан запусками игр)."
              : "No shader caches found yet."}
          </div>
        {:else}
          <div class="flex flex-col gap-2.5">
            {#each shaderCaches as entry (entry.gameId)}
              <div class="glass-panel rounded-2xl p-4 flex items-center justify-between gap-4">
                <div class="min-w-0">
                  <div class="text-sm font-bold truncate">{entry.gameTitle}</div>
                  <div class="text-[11px] text-[var(--text-secondary)] flex flex-wrap gap-3 mt-1">
                    <span>DXVK: {formatBytes(entry.dxvkBytes, lang)}</span>
                    <span>VKD3D: {formatBytes(entry.vkd3dBytes, lang)}</span>
                    <span>Steam: {formatBytes(entry.steamBytes, lang)}</span>
                  </div>
                </div>
                <div class="flex items-center gap-3 shrink-0">
                  <span class="text-sm font-bold text-[var(--accent)]">
                    {formatBytes(entry.totalBytes, lang)}
                  </span>
                  <button
                    type="button"
                    class="glass-pill px-3 py-1.5 rounded-xl text-xs text-red-300 hover:bg-red-500/20 flex items-center gap-1.5 cursor-pointer"
                    onclick={() => clearOneShader(entry)}
                  >
                    <Trash2 class="w-3.5 h-3.5" />
                    {lang === "ru" ? "Очистить" : "Clear"}
                  </button>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {/if}
  </div>
</div>
