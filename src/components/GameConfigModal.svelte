<script lang="ts">
  import {
    BookmarkPlus,
    Download,
    FolderOpen,
    Monitor,
    Plus,
    Save,
    Sparkles,
    Trash2,
    Upload,
    Wand2,
    X,
  } from "lucide-svelte";
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import type { Lang } from "../lib/i18n";
  import type {
    GameConfigExport,
    GameLaunchTarget,
    GamescopeConfig,
    InstalledProton,
    LaunchPreset,
  } from "../lib/types";
  import GlassSelect from "./GlassSelect.svelte";

  let {
    target,
    gameTitle,
    lang,
    onClose,
    onSaved,
    onNotify,
  }: {
    target: GameLaunchTarget;
    gameTitle: string;
    lang: Lang;
    onClose: () => void;
    onSaved: () => Promise<void>;
    onNotify?: (msg: string) => void;
  } = $props();

  let label = $state("");
  let exePath = $state("");
  let winePrefix = $state("");
  let protonVersion = $state("");
  let customAchPath = $state("");
  let useGamemode = $state(true);
  let useWayland = $state(false);
  let gsEnabled = $state(false);
  let gsWidth = $state("");
  let gsHeight = $state("");
  let gsOutWidth = $state("");
  let gsOutHeight = $state("");
  let gsFpsLimit = $state("");
  let gsFsr = $state(false);
  let gsHdr = $state(false);
  let gsAdaptiveSync = $state(false);
  let gsFullscreen = $state(true);
  let dllRows = $state<{ name: string; mode: string }[]>([]);
  let envRows = $state<{ key: string; value: string }[]>([]);
  let rawDllPaste = $state("");

  let protons = $state<InstalledProton[]>([]);
  let presets = $state<LaunchPreset[]>([]);
  let selectedPresetId = $state("");
  let newPresetName = $state("");
  let saving = $state(false);
  let ioStatus = $state<string | null>(null);

  const dllModeOptions = [
    { value: "n,b", label: "native, builtin (n,b)" },
    { value: "n", label: "native only (n)" },
    { value: "b,n", label: "builtin, native (b,n)" },
    { value: "b", label: "builtin only (b)" },
    { value: "", label: "disabled" },
  ];

  const protonOptions = $derived([
    { value: "", label: lang === "ru" ? "По умолчанию (umu-run auto)" : "Default (umu-run auto)" },
    ...protons.map((p) => ({ value: p.path, label: `${p.name} (${p.source})` })),
  ]);

  const presetOptions = $derived([
    { value: "", label: lang === "ru" ? "— Выбрать пресет —" : "— Select preset —" },
    ...presets.map((p) => ({ value: p.id, label: p.name })),
  ]);

  function applyGamescopeFields(gs?: GamescopeConfig | null) {
    gsEnabled = gs?.enabled ?? false;
    gsWidth = gs?.width ? String(gs.width) : "";
    gsHeight = gs?.height ? String(gs.height) : "";
    gsOutWidth = gs?.outWidth ? String(gs.outWidth) : "";
    gsOutHeight = gs?.outHeight ? String(gs.outHeight) : "";
    gsFpsLimit = gs?.fpsLimit ? String(gs.fpsLimit) : "";
    gsFsr = gs?.fsr ?? false;
    gsHdr = gs?.hdr ?? false;
    gsAdaptiveSync = gs?.adaptiveSync ?? false;
    gsFullscreen = gs?.fullscreen ?? true;
  }

  function parseOptionalInt(raw: string): number | null {
    const n = Number.parseInt(raw.trim(), 10);
    return Number.isFinite(n) && n > 0 ? n : null;
  }

  function buildGamescopeConfig(): GamescopeConfig {
    return {
      enabled: gsEnabled,
      width: parseOptionalInt(gsWidth),
      height: parseOptionalInt(gsHeight),
      outWidth: parseOptionalInt(gsOutWidth),
      outHeight: parseOptionalInt(gsOutHeight),
      fpsLimit: parseOptionalInt(gsFpsLimit),
      fsr: gsFsr,
      hdr: gsHdr,
      adaptiveSync: gsAdaptiveSync,
      fullscreen: gsFullscreen,
    };
  }

  function showIoNotice(msg: string) {
    ioStatus = msg;
    onNotify?.(msg);
    setTimeout(() => {
      if (ioStatus === msg) ioStatus = null;
    }, 3200);
  }

  onMount(async () => {
    label = target.label;
    exePath = target.exePath ?? "";
    winePrefix = target.winePrefix ?? "";
    protonVersion = target.protonVersion ?? "";
    customAchPath = target.customAchPath ?? "";
    useGamemode = target.useGamemode;
    useWayland = target.useWayland ?? false;
    applyGamescopeFields(target.gamescope);
    dllRows = Object.entries(target.dllOverrides ?? {}).map(([name, mode]) => ({ name, mode }));
    envRows = Object.entries(target.envVars ?? {}).map(([key, value]) => ({ key, value }));

    const [p, pr] = await Promise.all([api.listInstalledProtons(), api.listPresets()]);
    protons = p;
    presets = pr;
  });

  async function handleExportConfig() {
    const safeSlug =
      gameTitle
        .toLowerCase()
        .replace(/[^a-z0-9]+/gi, "-")
        .replace(/^-|-$/g, "") || "game";
    const filePath = await api.saveFile(
      lang === "ru" ? "Экспорт конфига .nopox.json" : "Export .nopox.json",
      `${safeSlug}.nopox.json`,
      ["json"]
    );
    if (typeof filePath !== "string") return;
    const payload: GameConfigExport = {
      schemaVersion: 1,
      gameTitle,
      runnerType: target.runnerType,
      protonVersion: protonVersion || null,
      useGamemode,
      useWayland,
      gamescope: buildGamescopeConfig(),
      envVars: buildEnvMap(),
      dllOverrides: buildDllMap(),
      customAchPath: customAchPath.trim() || null,
    };
    try {
      await api.exportGameConfig(filePath, payload);
      uiAudio.playSuccess();
      showIoNotice(
        lang === "ru" ? "Конфиг экспортирован в .nopox.json" : "Exported to .nopox.json"
      );
    } catch (e) {
      showIoNotice(String(e));
    }
  }

  async function handleImportConfig() {
    const filePath = await api.pickFile(
      lang === "ru" ? "Импорт конфига .nopox.json" : "Import .nopox.json",
      ["json"]
    );
    if (typeof filePath !== "string") return;
    try {
      const cfg = await api.importGameConfig(filePath);
      if (cfg.protonVersion !== undefined) protonVersion = cfg.protonVersion ?? "";
      useGamemode = cfg.useGamemode;
      useWayland = cfg.useWayland;
      applyGamescopeFields(cfg.gamescope);
      dllRows = Object.entries(cfg.dllOverrides ?? {}).map(([name, mode]) => ({ name, mode }));
      envRows = Object.entries(cfg.envVars ?? {}).map(([key, value]) => ({ key, value }));
      if (cfg.customAchPath !== undefined) customAchPath = cfg.customAchPath ?? "";
      uiAudio.playSuccess();
      showIoNotice(
        lang === "ru"
          ? `Импортировано из «${cfg.gameTitle}» — нажми «Сохранить»`
          : `Imported from "${cfg.gameTitle}" — click Save`
      );
    } catch (e) {
      showIoNotice(String(e));
    }
  }

  function applyPreset() {
    const preset = presets.find((p) => p.id === selectedPresetId);
    if (!preset) return;
    uiAudio.playSuccess();
    useGamemode = preset.useGamemode;
    if (preset.protonVersion) protonVersion = preset.protonVersion;
    // Merge preset DLL overrides and env vars cleanly
    const dllMap = new Map(dllRows.filter((r) => r.name.trim()).map((r) => [r.name.trim(), r.mode]));
    for (const [k, v] of Object.entries(preset.dllOverrides)) dllMap.set(k, v);
    dllRows = Array.from(dllMap.entries()).map(([name, mode]) => ({ name, mode }));

    const envMap = new Map(envRows.filter((r) => r.key.trim()).map((r) => [r.key.trim(), r.value]));
    for (const [k, v] of Object.entries(preset.envVars)) envMap.set(k, v);
    envRows = Array.from(envMap.entries()).map(([key, value]) => ({ key, value }));
  }

  async function saveAsPreset() {
    const name = newPresetName.trim();
    if (!name) return;
    const saved = await api.savePreset({
      name,
      envVars: buildEnvMap(),
      dllOverrides: buildDllMap(),
      useGamemode,
      protonVersion: protonVersion || null,
    });
    presets = await api.listPresets();
    selectedPresetId = saved.id;
    newPresetName = "";
    uiAudio.playSuccess();
  }

  async function removeSelectedPreset() {
    if (!selectedPresetId) return;
    await api.deletePreset(selectedPresetId);
    presets = await api.listPresets();
    selectedPresetId = "";
    uiAudio.playClick();
  }

  function parseRawDllString() {
    const raw = rawDllPaste.trim().replace(/^WINEDLLOVERRIDES=/i, "").replace(/^["']|["']$/g, "");
    if (!raw) return;
    const map = new Map(dllRows.filter((r) => r.name.trim()).map((r) => [r.name.trim(), r.mode]));
    for (const part of raw.split(";")) {
      const trimmed = part.trim();
      if (!trimmed) continue;
      const [names, mode] = trimmed.split("=");
      if (!names) continue;
      for (const n of names.split(",")) {
        if (n.trim()) map.set(n.trim(), (mode ?? "n,b").trim());
      }
    }
    dllRows = Array.from(map.entries()).map(([name, mode]) => ({ name, mode }));
    rawDllPaste = "";
    uiAudio.playSuccess();
  }

  function buildDllMap(): Record<string, string> {
    const out: Record<string, string> = {};
    for (const r of dllRows) {
      if (r.name.trim()) out[r.name.trim()] = r.mode;
    }
    return out;
  }

  function buildEnvMap(): Record<string, string> {
    const out: Record<string, string> = {};
    for (const r of envRows) {
      if (r.key.trim()) out[r.key.trim()] = r.value;
    }
    return out;
  }

  async function handleSave() {
    saving = true;
    try {
      await api.updateLaunchTarget({
        targetId: target.id,
        label: label.trim() || target.label,
        exePath: exePath.trim() || null,
        winePrefix: winePrefix.trim() || null,
        protonVersion: protonVersion || null,
        envVars: buildEnvMap(),
        dllOverrides: buildDllMap(),
        useGamemode,
        useWayland,
        gamescope: buildGamescopeConfig(),
        customAchPath: customAchPath.trim() || null,
      });
      uiAudio.playSuccess();
      await onSaved();
      onClose();
    } finally {
      saving = false;
    }
  }
</script>

<div class="modal-backdrop-enter fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4">
  <div class="modal-card-enter glass-panel-strong w-full max-w-3xl max-h-[88vh] rounded-3xl p-6 flex flex-col gap-5 shadow-2xl">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h2 class="text-lg font-bold">
          {lang === "ru" ? "Настройки запуска и пресеты" : "Launch Configuration & Presets"}
        </h2>
        <div class="text-[11px] text-[var(--text-secondary)]">
          {gameTitle} • Runner: {target.runnerType}
        </div>
      </div>
      <div class="flex items-center gap-2 text-xs">
        <button
          type="button"
          class="glass-pill px-3 py-1.5 rounded-xl flex items-center gap-1.5 cursor-pointer"
          title={lang === "ru" ? "Импортировать .nopox.json" : "Import .nopox.json"}
          onclick={handleImportConfig}
        >
          <Upload class="w-3.5 h-3.5" />
          <span>{lang === "ru" ? "Импорт" : "Import"}</span>
        </button>
        <button
          type="button"
          class="glass-pill px-3 py-1.5 rounded-xl flex items-center gap-1.5 cursor-pointer"
          title={lang === "ru" ? "Экспортировать .nopox.json" : "Export .nopox.json"}
          onclick={handleExportConfig}
        >
          <Download class="w-3.5 h-3.5" />
          <span>{lang === "ru" ? "Экспорт .nopox.json" : "Export"}</span>
        </button>
        <button type="button" class="p-1.5 rounded-xl hover:bg-white/10 cursor-pointer" onclick={onClose}>
          <X class="w-4 h-4" />
        </button>
      </div>
    </div>

    {#if ioStatus}
      <div
        class="px-3.5 py-2 rounded-xl text-xs font-medium border border-[var(--accent)]/40"
        style="background: rgba(var(--rgb-primary), 0.14);"
      >
        {ioStatus}
      </div>
    {/if}

    <div class="flex-1 overflow-y-auto pr-1 flex flex-col gap-5 text-xs">
      <!-- Presets bar -->
      <section class="glass-panel rounded-2xl p-4 flex flex-col gap-3">
        <div class="font-semibold flex items-center gap-2 text-[var(--accent)]">
          <Wand2 class="w-4 h-4" />
          <span>{lang === "ru" ? "Пресеты окружения и WINEDLLOVERRIDES" : "Environment & DLL Override Presets"}</span>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <div class="flex-1 min-w-[200px]">
            <GlassSelect bind:value={selectedPresetId} options={presetOptions} fullWidth compact />
          </div>
          <button
            type="button"
            disabled={!selectedPresetId}
            class="btn-primary px-3.5 py-2 rounded-xl cursor-pointer disabled:opacity-40"
            onclick={applyPreset}
          >
            {lang === "ru" ? "Применить в 1 клик" : "Apply"}
          </button>
          {#if selectedPresetId}
            <button
              type="button"
              class="glass-pill p-2 rounded-xl text-red-400 hover:bg-red-500/20 cursor-pointer"
              onclick={removeSelectedPreset}
            >
              <Trash2 class="w-3.5 h-3.5" />
            </button>
          {/if}
        </div>

        <form
          class="flex gap-2"
          onsubmit={(e) => {
            e.preventDefault();
            saveAsPreset();
          }}
        >
          <input
            type="text"
            bind:value={newPresetName}
            placeholder={lang === "ru" ? "Имя нового пресета (сохранит текущие DLL + env)..." : "Save current DLLs + env as preset..."}
            class="flex-1 px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)]"
          />
          <button
            type="submit"
            disabled={!newPresetName.trim()}
            class="glass-pill px-3.5 py-2 rounded-xl flex items-center gap-1.5 cursor-pointer disabled:opacity-40"
          >
            <BookmarkPlus class="w-3.5 h-3.5" />
            <span>{lang === "ru" ? "Сохранить пресет" : "Save Preset"}</span>
          </button>
        </form>
      </section>

      <!-- General Launch Paths -->
      <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
        <label class="flex flex-col gap-1.5">
          <span class="text-[var(--text-secondary)]">{lang === "ru" ? "Название цели" : "Target Label"}</span>
          <input
            type="text"
            bind:value={label}
            class="px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)]"
          />
        </label>

        {#if target.runnerType === "umu"}
          <div class="flex flex-col gap-1.5">
            <span class="text-[var(--text-secondary)]">Proton / GE-Proton</span>
            <GlassSelect bind:value={protonVersion} options={protonOptions} fullWidth compact />
          </div>
        {/if}
      </div>

      {#if target.runnerType !== "steam"}
        <div class="flex flex-col gap-1.5">
          <span class="text-[var(--text-secondary)]">{lang === "ru" ? "Исполняемый файл" : "Executable"}</span>
          <div class="flex gap-2">
            <input
              type="text"
              bind:value={exePath}
              class="flex-1 px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
            />
            <button
              type="button"
              class="glass-pill px-3 rounded-xl cursor-pointer"
              onclick={async () => {
                const p = await api.pickFile("Executable");
                if (typeof p === "string") exePath = p;
              }}
            >
              <FolderOpen class="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      {/if}

      {#if target.runnerType === "umu"}
        <div class="flex flex-col gap-1.5">
          <span class="text-[var(--text-secondary)]">WINEPREFIX ({lang === "ru" ? "отдельный префикс" : "per-game prefix"})</span>
          <div class="flex gap-2">
            <input
              type="text"
              bind:value={winePrefix}
              class="flex-1 px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
            />
            <button
              type="button"
              class="glass-pill px-3 rounded-xl cursor-pointer"
              onclick={async () => {
                const p = await api.pickDirectory("WINEPREFIX");
                if (typeof p === "string") winePrefix = p;
              }}
            >
              <FolderOpen class="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        <!-- WINEDLLOVERRIDES Editor -->
        <section class="glass-panel rounded-2xl p-4 flex flex-col gap-3">
          <div class="flex items-center justify-between">
            <span class="font-semibold">WINEDLLOVERRIDES</span>
            <button
              type="button"
              class="glass-pill px-2.5 py-1 rounded-lg flex items-center gap-1 cursor-pointer"
              onclick={() => (dllRows = [...dllRows, { name: "", mode: "n,b" }])}
            >
              <Plus class="w-3.5 h-3.5" /> DLL
            </button>
          </div>

          <!-- Quick paste raw override string -->
          <form
            class="flex gap-2"
            onsubmit={(e) => {
              e.preventDefault();
              parseRawDllString();
            }}
          >
            <input
              type="text"
              bind:value={rawDllPaste}
              placeholder={lang === "ru" ? "Быстрая вставка строки: winmm=n,b;dinput8=n,b" : "Quick paste: winmm=n,b;dinput8=n,b"}
              class="flex-1 px-3 py-1.5 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
            />
            <button
              type="submit"
              disabled={!rawDllPaste.trim()}
              class="glass-pill px-3 py-1.5 rounded-xl cursor-pointer disabled:opacity-40"
            >
              {lang === "ru" ? "Разобрать" : "Parse"}
            </button>
          </form>

          {#each dllRows as row, idx (idx)}
            <div class="flex items-center gap-2">
              <input
                type="text"
                bind:value={row.name}
                placeholder="dll_name (без .dll)"
                class="flex-1 px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
              />
              <div class="w-48">
                <GlassSelect bind:value={row.mode} options={dllModeOptions} fullWidth compact />
              </div>
              <button
                type="button"
                class="p-2 rounded-xl hover:bg-red-500/20 text-red-400 cursor-pointer"
                onclick={() => (dllRows = dllRows.filter((_, i) => i !== idx))}
              >
                <Trash2 class="w-3.5 h-3.5" />
              </button>
            </div>
          {/each}
        </section>
      {/if}

      <!-- Environment Variables -->
      <section class="glass-panel rounded-2xl p-4 flex flex-col gap-3">
        <div class="flex items-center justify-between">
          <span class="font-semibold">{lang === "ru" ? "Переменные окружения (ENV)" : "Environment Variables"}</span>
          <button
            type="button"
            class="glass-pill px-2.5 py-1 rounded-lg flex items-center gap-1 cursor-pointer"
            onclick={() => (envRows = [...envRows, { key: "", value: "" }])}
          >
            <Plus class="w-3.5 h-3.5" /> ENV
          </button>
        </div>

        {#each envRows as row, idx (idx)}
          <div class="flex items-center gap-2">
            <input
              type="text"
              bind:value={row.key}
              placeholder="PROTON_ENABLE_NVAPI"
              class="flex-1 px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
            />
            <input
              type="text"
              bind:value={row.value}
              placeholder="1"
              class="flex-1 px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
            />
            <button
              type="button"
              class="p-2 rounded-xl hover:bg-red-500/20 text-red-400 cursor-pointer"
              onclick={() => (envRows = envRows.filter((_, i) => i !== idx))}
            >
              <Trash2 class="w-3.5 h-3.5" />
            </button>
          </div>
        {/each}
      </section>

      <!-- Linux Pro Runner: GameMode, Native Wayland & Gamescope -->
      <section class="glass-panel rounded-2xl p-4 flex flex-col gap-3.5">
        <div class="font-semibold flex items-center gap-2 text-[var(--accent)]">
          <Monitor class="w-4 h-4" />
          <span>{lang === "ru" ? "Производительность, Wayland и Gamescope" : "Performance, Wayland & Gamescope"}</span>
        </div>

        <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
          <label class="p-2.5 rounded-xl bg-black/25 border border-white/10 flex items-center gap-2.5 cursor-pointer hover:border-white/25">
            <input type="checkbox" bind:checked={useGamemode} class="accent-[var(--accent)]" />
            <div>
              <div class="font-medium">GameMode (gamemoderun)</div>
              <div class="text-[10px] text-[var(--text-secondary)]">
                {lang === "ru" ? "CPU governor performance" : "CPU performance governor"}
              </div>
            </div>
          </label>

          {#if target.runnerType === "umu"}
            <label class="p-2.5 rounded-xl bg-black/25 border border-white/10 flex items-center gap-2.5 cursor-pointer hover:border-white/25">
              <input type="checkbox" bind:checked={useWayland} class="accent-[var(--accent)]" />
              <div>
                <div class="font-medium flex items-center gap-1.5">
                  <Sparkles class="w-3 h-3 text-[var(--accent)]" />
                  <span>PROTON_ENABLE_WAYLAND=1</span>
                </div>
                <div class="text-[10px] text-[var(--text-secondary)]">
                  {lang === "ru"
                    ? "Нативный Wayland без XWayland (Proton-CachyOS / GE 10+)"
                    : "Native Wayland driver (Proton-CachyOS / GE 10+)"}
                </div>
              </div>
            </label>
          {/if}
        </div>

        {#if target.runnerType !== "steam"}
          <div class="pt-2 border-t border-white/10 flex flex-col gap-3">
            <label class="flex items-center justify-between cursor-pointer">
              <div>
                <div class="font-semibold">
                  {lang === "ru" ? "Запускать через Gamescope (микрокомпозитор)" : "Wrap with Gamescope Microcompositor"}
                </div>
                <div class="text-[10px] text-[var(--text-secondary)]">
                  {lang === "ru"
                    ? "Изолирует разрешение, FSR-апскейл, HDR, VRR и лимит FPS"
                    : "Controls internal/output resolution, FSR upscale, HDR, VRR & FPS cap"}
                </div>
              </div>
              <input type="checkbox" bind:checked={gsEnabled} class="accent-[var(--accent)] w-4 h-4" />
            </label>

            {#if gsEnabled}
              <div class="grid grid-cols-2 sm:grid-cols-5 gap-2.5">
                <label class="flex flex-col gap-1">
                  <span class="text-[10px] text-[var(--text-secondary)]">{lang === "ru" ? "Игра W (-w)" : "Game W (-w)"}</span>
                  <input
                    type="number"
                    min="320"
                    placeholder="2560"
                    bind:value={gsWidth}
                    class="px-2.5 py-1.5 rounded-xl bg-black/35 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
                  />
                </label>
                <label class="flex flex-col gap-1">
                  <span class="text-[10px] text-[var(--text-secondary)]">{lang === "ru" ? "Игра H (-h)" : "Game H (-h)"}</span>
                  <input
                    type="number"
                    min="240"
                    placeholder="1080"
                    bind:value={gsHeight}
                    class="px-2.5 py-1.5 rounded-xl bg-black/35 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
                  />
                </label>
                <label class="flex flex-col gap-1">
                  <span class="text-[10px] text-[var(--text-secondary)]">{lang === "ru" ? "Экран W (-W)" : "Out W (-W)"}</span>
                  <input
                    type="number"
                    min="320"
                    placeholder="3440"
                    bind:value={gsOutWidth}
                    class="px-2.5 py-1.5 rounded-xl bg-black/35 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
                  />
                </label>
                <label class="flex flex-col gap-1">
                  <span class="text-[10px] text-[var(--text-secondary)]">{lang === "ru" ? "Экран H (-H)" : "Out H (-H)"}</span>
                  <input
                    type="number"
                    min="240"
                    placeholder="1440"
                    bind:value={gsOutHeight}
                    class="px-2.5 py-1.5 rounded-xl bg-black/35 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
                  />
                </label>
                <label class="flex flex-col gap-1">
                  <span class="text-[10px] text-[var(--text-secondary)]">FPS (-r)</span>
                  <input
                    type="number"
                    min="15"
                    max="500"
                    placeholder="165"
                    bind:value={gsFpsLimit}
                    class="px-2.5 py-1.5 rounded-xl bg-black/35 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
                  />
                </label>
              </div>

              <div class="flex flex-wrap items-center gap-3 text-[11px]">
                <label class="flex items-center gap-1.5 cursor-pointer px-2.5 py-1.5 rounded-lg bg-black/25 border border-white/10">
                  <input type="checkbox" bind:checked={gsFullscreen} class="accent-[var(--accent)]" />
                  <span>Fullscreen (-f)</span>
                </label>
                <label class="flex items-center gap-1.5 cursor-pointer px-2.5 py-1.5 rounded-lg bg-black/25 border border-white/10">
                  <input type="checkbox" bind:checked={gsFsr} class="accent-[var(--accent)]" />
                  <span>AMD FSR (-F fsr)</span>
                </label>
                <label class="flex items-center gap-1.5 cursor-pointer px-2.5 py-1.5 rounded-lg bg-black/25 border border-white/10">
                  <input type="checkbox" bind:checked={gsHdr} class="accent-[var(--accent)]" />
                  <span>HDR (--hdr-enabled)</span>
                </label>
                <label class="flex items-center gap-1.5 cursor-pointer px-2.5 py-1.5 rounded-lg bg-black/25 border border-white/10">
                  <input type="checkbox" bind:checked={gsAdaptiveSync} class="accent-[var(--accent)]" />
                  <span>VRR (--adaptive-sync)</span>
                </label>
              </div>
            {/if}
          </div>
        {/if}
      </section>

      {#if target.runnerType !== "steam"}
        <div class="flex flex-col gap-1.5">
          <span class="text-[var(--text-secondary)]">
            {lang === "ru" ? "Кастомный путь к файлу/папке ачивок (опционально)" : "Custom local achievements file/folder (optional)"}
          </span>
          <div class="flex gap-2">
            <input
              type="text"
              bind:value={customAchPath}
              placeholder="Auto (Goldberg / GSE / OnlineFix / CODEX / RUNE)"
              class="flex-1 px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
            />
            <button
              type="button"
              class="glass-pill px-3 rounded-xl cursor-pointer"
              onclick={async () => {
                const p = await api.pickFile("achievements.json / achievements.ini", ["json", "ini"]);
                if (typeof p === "string") customAchPath = p;
              }}
            >
              <FolderOpen class="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      {/if}
    </div>

    <div class="flex justify-end gap-2.5 pt-3 border-t border-white/10 text-xs">
      <button type="button" class="glass-pill px-4 py-2 rounded-xl cursor-pointer" onclick={onClose}>
        {lang === "ru" ? "Отмена" : "Cancel"}
      </button>
      <button
        type="button"
        disabled={saving}
        class="btn-primary px-5 py-2 rounded-xl flex items-center gap-2 cursor-pointer disabled:opacity-50"
        onclick={handleSave}
      >
        <Save class="w-3.5 h-3.5" />
        <span>{lang === "ru" ? "Сохранить" : "Save"}</span>
      </button>
    </div>
  </div>
</div>
