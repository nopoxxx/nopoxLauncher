<script lang="ts">
  import {
    CheckCircle2,
    FolderOpen,
    HardDrive,
    Loader2,
    Package,
    Play,
    RefreshCw,
    Skull,
    Sparkles,
    Trash2,
    Wand2,
    X,
  } from "lucide-svelte";
  import { onDestroy, onMount } from "svelte";
  import { api } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import { formatBytes } from "../lib/format";
  import type { Lang } from "../lib/i18n";
  import type {
    DiskLibraryInfo,
    InstalledExeCandidate,
    InstalledProton,
  } from "../lib/types";
  import GlassSelect from "./GlassSelect.svelte";

  let {
    initialTitle = "",
    initialInstallerExe = "",
    installerSourceDir = "",
    initialInstallDestDir = "",
    lang,
    onClose,
    onAdded,
    onNotify,
  }: {
    initialTitle?: string;
    initialInstallerExe?: string;
    installerSourceDir?: string;
    initialInstallDestDir?: string;
    lang: Lang;
    onClose: () => void;
    onAdded: () => Promise<void>;
    onNotify: (msg: string) => void;
  } = $props();

  let step = $state<1 | 2 | 3>(1);

  // Step 1 fields
  let gameTitle = $state("");
  let installerExe = $state("");
  let protonVersion = $state("");
  let winePrefix = $state("");
  let installDestDir = $state("");
  let protons = $state<InstalledProton[]>([]);
  let disks = $state<DiskLibraryInfo[]>([]);

  // Step 2 state
  let sessionId = $state<string | null>(null);
  let installerPid = $state<number | null>(null);
  let installerStatus = $state<"running" | "finished" | "failed">("running");
  let installerExitCode = $state<number | null>(null);

  // Step 3 state
  let scanningExes = $state(false);
  let candidates = $state<InstalledExeCandidate[]>([]);
  let chosenExe = $state("");
  let addingGame = $state(false);
  let addedGameId = $state<string | null>(null);
  let cleaningUp = $state(false);
  let cleanedBytes = $state<number | null>(null);

  let unlistenInstaller: (() => void) | null = null;

  const protonOptions = $derived([
    { value: "", label: lang === "ru" ? "По умолчанию (umu-run auto)" : "Default (umu-run auto)" },
    ...protons.map((p) => ({ value: p.path, label: `${p.name} (${p.source})` })),
  ]);

  const diskOptions = $derived([
    {
      value: "",
      label: lang === "ru" ? "Внутри Wine-префикса (C:\\Games)" : "Inside Wine prefix (C:\\Games)",
    },
    ...disks.map((d) => ({
      value: d.path,
      label: `${d.path} (${formatBytes(d.freeBytes, lang)} ${lang === "ru" ? "свободно" : "free"})`,
    })),
  ]);

  function slugify(name: string): string {
    const clean = name
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-|-$/g, "");
    return clean || `game-${Date.now()}`;
  }

  function refreshDefaultPrefix() {
    if (!winePrefix || winePrefix.includes("/nopox-launcher/prefixes/")) {
      const homeGuess = installerExe.startsWith("/home/")
        ? installerExe.split("/").slice(0, 3).join("/")
        : "";
      const base = homeGuess
        ? `${homeGuess}/.local/share/nopox-launcher/prefixes`
        : "~/.local/share/nopox-launcher/prefixes";
      winePrefix = `${base}/${slugify(gameTitle)}`;
    }
  }

  async function startInstaller() {
    if (!installerExe.trim()) {
      onNotify(lang === "ru" ? "Укажи файл установщика (setup.exe)" : "Select setup.exe first");
      return;
    }
    const cleanTitle = gameTitle.trim() || "New Game";
    const resolvedPrefix = winePrefix.trim().startsWith("~/")
      ? winePrefix.trim().replace(/^~\//, `${installerExe.split("/").slice(0, 3).join("/")}/`)
      : winePrefix.trim();
    winePrefix = resolvedPrefix;

    const targetSubdir = installDestDir
      ? `${installDestDir.replace(/\/$/, "")}/${slugify(cleanTitle)}`
      : null;

    try {
      installerStatus = "running";
      installerExitCode = null;
      const sid = await api.runSetupInstaller(
        installerExe.trim(),
        cleanTitle,
        resolvedPrefix,
        protonVersion || null,
        targetSubdir
      );
      sessionId = sid;
      step = 2;
      uiAudio.playLaunch();
    } catch (e) {
      onNotify(String(e));
    }
  }

  async function stopInstaller() {
    if (sessionId) {
      await api.cancelSetupInstaller(sessionId).catch(() => {});
    }
    uiAudio.playClick();
    await proceedToScan();
  }

  async function proceedToScan() {
    step = 3;
    scanningExes = true;
    try {
      const extraDir = installDestDir
        ? `${installDestDir.replace(/\/$/, "")}/${slugify(gameTitle.trim() || "game")}`
        : null;
      const list = await api.scanInstalledGameExes(winePrefix, extraDir);
      candidates = list;
      if (list.length > 0 && !chosenExe) {
        chosenExe = list[0].path;
      }
    } finally {
      scanningExes = false;
    }
  }

  async function handleAddGame() {
    if (!chosenExe.trim()) {
      onNotify(lang === "ru" ? "Выбери итоговый .exe игры" : "Choose the installed game .exe");
      return;
    }
    addingGame = true;
    try {
      const exe = chosenExe.trim();
      const parentDir = exe.split("/").slice(0, -1).join("/") || null;
      const gid = await api.addLocalGame({
        title: gameTitle.trim() || "New Game",
        runnerType: "umu",
        exePath: exe,
        installDir: parentDir,
        winePrefix: winePrefix.trim() || null,
        protonVersion: protonVersion || null,
        useGamemode: true,
        label: "Proton",
      });
      addedGameId = gid;
      uiAudio.playSuccess();
      onNotify(
        lang === "ru"
          ? `Игра «${gameTitle.trim()}» добавлена в библиотеку!`
          : `Added "${gameTitle.trim()}" to library!`
      );
      // Kick off automatic art lookup in background
      api.autoFetchGameArt(gid).then(() => onAdded()).catch(() => {});
      await onAdded();
    } catch (e) {
      onNotify(String(e));
    } finally {
      addingGame = false;
    }
  }

  async function handleCleanupInstaller() {
    const dirToDelete =
      installerSourceDir.trim() ||
      installerExe.trim().split("/").slice(0, -1).join("/");
    if (!dirToDelete) return;
    cleaningUp = true;
    try {
      const freed = await api.cleanupInstallerDir(dirToDelete);
      cleanedBytes = freed;
      uiAudio.playSuccess();
      onNotify(
        `${lang === "ru" ? "Временные файлы установщика удалены:" : "Cleaned installer files:"} ${formatBytes(freed, lang)}`
      );
    } catch (e) {
      onNotify(String(e));
    } finally {
      cleaningUp = false;
    }
  }

  onMount(async () => {
    gameTitle = initialTitle;
    installerExe = initialInstallerExe;
    installDestDir = initialInstallDestDir;

    const [p, d] = await Promise.all([api.listInstalledProtons(), api.listLibraryDisks()]);
    protons = p;
    disks = d;
    refreshDefaultPrefix();

    unlistenInstaller = await api.onInstallerState((evt) => {
      if (!sessionId || evt.sessionId !== sessionId) return;
      if (evt.pid) installerPid = evt.pid;
      if (evt.state === "finished" || evt.state === "failed") {
        installerStatus = evt.state as "finished" | "failed";
        installerExitCode = evt.exitCode;
        if (step === 2) {
          proceedToScan();
        }
      }
    });
  });

  onDestroy(() => {
    unlistenInstaller?.();
  });
</script>

<div
  class="modal-backdrop-enter fixed inset-0 z-[80] bg-black/75 backdrop-blur-sm flex items-center justify-center p-4"
  role="dialog"
  aria-modal="true"
>
  <div class="modal-card-enter glass-panel-strong w-full max-w-2xl max-h-[88vh] rounded-3xl p-6 flex flex-col gap-5 shadow-2xl text-xs">
    <!-- Header -->
    <div class="flex items-center justify-between gap-3">
      <div>
        <h2 class="text-base font-bold flex items-center gap-2">
          <Wand2 class="w-4 h-4 text-[var(--accent)]" />
          <span>{lang === "ru" ? "Мастер установки (setup.exe → готовая игра)" : "Setup Installer Wizard"}</span>
        </h2>
        <div class="flex items-center gap-2 mt-1.5 text-[11px]">
          {#each [
            { n: 1, label: lang === "ru" ? "1. Подготовка" : "1. Setup" },
            { n: 2, label: lang === "ru" ? "2. Установка" : "2. Installing" },
            { n: 3, label: lang === "ru" ? "3. Выбор .exe и уборка" : "3. Finalize" },
          ] as s}
            <span
              class="px-2.5 py-0.5 rounded-lg font-semibold"
              style={step === s.n
                ? "background: rgba(var(--rgb-primary), 0.25); color: var(--text-primary);"
                : step > s.n
                  ? "background: rgba(52, 211, 153, 0.2); color: #6ee7b7;"
                  : "color: var(--text-secondary);"}
            >
              {s.label}
            </span>
          {/each}
        </div>
      </div>
      <button type="button" class="p-1.5 rounded-xl hover:bg-white/10 cursor-pointer" onclick={onClose}>
        <X class="w-4 h-4" />
      </button>
    </div>

    <!-- STEP 1: Configure prefix & installer -->
    {#if step === 1}
      <div class="flex flex-col gap-4 overflow-y-auto pr-1">
        <label class="flex flex-col gap-1.5">
          <span class="text-[var(--text-secondary)]">{lang === "ru" ? "Название игры" : "Game Title"}</span>
          <input
            type="text"
            bind:value={gameTitle}
            oninput={refreshDefaultPrefix}
            placeholder="Cyberpunk 2077"
            class="px-3.5 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)]"
          />
        </label>

        <div class="flex flex-col gap-1.5">
          <span class="text-[var(--text-secondary)]">{lang === "ru" ? "Файл установщика (setup.exe / .msi)" : "Installer Executable"}</span>
          <div class="flex gap-2">
            <input
              type="text"
              bind:value={installerExe}
              placeholder="/path/to/setup.exe"
              class="flex-1 px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
            />
            <button
              type="button"
              class="glass-pill px-3 rounded-xl cursor-pointer"
              onclick={async () => {
                const p = await api.pickFile("setup.exe", ["exe", "msi"]);
                if (typeof p === "string") {
                  installerExe = p;
                  if (!gameTitle) {
                    const folder = p.split("/").slice(-2, -1)[0] ?? "";
                    if (folder) gameTitle = folder;
                  }
                  refreshDefaultPrefix();
                }
              }}
            >
              <FolderOpen class="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        <div class="grid grid-cols-1 md:grid-cols-2 gap-3.5">
          <div class="flex flex-col gap-1.5">
            <span class="text-[var(--text-secondary)]">Proton / GE-Proton</span>
            <GlassSelect bind:value={protonVersion} options={protonOptions} fullWidth compact />
          </div>

          <div class="flex flex-col gap-1.5">
            <span class="text-[var(--text-secondary)] flex items-center gap-1">
              <HardDrive class="w-3 h-3" />
              {lang === "ru" ? "Диск для установки" : "Target Library Disk"}
            </span>
            <GlassSelect bind:value={installDestDir} options={diskOptions} fullWidth compact />
          </div>
        </div>

        <div class="flex flex-col gap-1.5">
          <span class="text-[var(--text-secondary)]">
            {lang === "ru" ? "Изолированный Wine-префикс" : "Isolated Wine Prefix"}
          </span>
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
                const p = await api.pickDirectory("Wine Prefix");
                if (typeof p === "string") winePrefix = p;
              }}
            >
              <FolderOpen class="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        <div class="p-3 rounded-2xl bg-black/25 border border-white/10 text-[11px] text-[var(--text-secondary)] leading-relaxed">
          {lang === "ru"
            ? "Совет: в окне установщика можно оставлять путь C:\\Games\\... — если выбран отдельный диск выше, мы автоматически создадим симлинк, чтобы игра сразу установилась на нужный диск."
            : "Tip: you can keep C:\\Games\\... inside the installer — if a disk is selected above, we automatically symlink it onto that disk."}
        </div>
      </div>

      <div class="flex justify-end gap-2 pt-3 border-t border-white/10">
        <button type="button" class="glass-pill px-4 py-2 rounded-xl cursor-pointer" onclick={onClose}>
          {lang === "ru" ? "Отмена" : "Cancel"}
        </button>
        <button
          type="button"
          disabled={!installerExe.trim()}
          class="btn-primary px-5 py-2 rounded-xl flex items-center gap-2 cursor-pointer disabled:opacity-45"
          onclick={startInstaller}
        >
          <Play class="w-3.5 h-3.5 fill-current" />
          <span>{lang === "ru" ? "Запустить установщик" : "Launch Installer"}</span>
        </button>
      </div>

    <!-- STEP 2: Running Installer -->
    {:else if step === 2}
      <div class="py-10 flex flex-col items-center justify-center gap-4 text-center">
        <div
          class="w-14 h-14 rounded-2xl flex items-center justify-center"
          style="background: rgba(var(--rgb-primary), 0.18); color: var(--accent);"
        >
          <Loader2 class="w-7 h-7 animate-spin" />
        </div>
        <div>
          <div class="text-sm font-bold">
            {lang === "ru" ? "Установщик запущен..." : "Installer is running..."}
          </div>
          <div class="text-[11px] text-[var(--text-secondary)] mt-1 max-w-md leading-relaxed">
            {lang === "ru"
              ? "Пройди шаги установки в окне setup.exe. Когда оно закроется, мы автоматически просканируем префикс и найдём итоговый .exe игры."
              : "Complete the setup wizard window. Once it closes, we will automatically scan the prefix for the installed game executable."}
          </div>
          {#if installerPid}
            <div class="text-[10px] font-mono text-white/45 mt-2">PID: {installerPid}</div>
          {/if}
        </div>

        <div class="flex flex-wrap items-center justify-center gap-2.5 pt-2">
          <button
            type="button"
            class="btn-primary px-4 py-2 rounded-xl flex items-center gap-1.5 cursor-pointer"
            onclick={proceedToScan}
          >
            <Sparkles class="w-3.5 h-3.5" />
            <span>{lang === "ru" ? "Установка завершена → Найти .exe" : "Done Installing → Scan .exe"}</span>
          </button>
          <button
            type="button"
            class="glass-pill px-3.5 py-2 rounded-xl text-red-300 hover:bg-red-500/20 flex items-center gap-1.5 cursor-pointer"
            onclick={stopInstaller}
          >
            <Skull class="w-3.5 h-3.5" />
            <span>{lang === "ru" ? "Прервать установщик" : "Kill Installer"}</span>
          </button>
        </div>
      </div>

    <!-- STEP 3: Pick installed .exe & optional cleanup -->
    {:else}
      <div class="flex flex-col gap-4 overflow-y-auto pr-1">
        <div class="flex items-center justify-between gap-2">
          <div class="font-semibold flex items-center gap-2">
            <Package class="w-4 h-4 text-[var(--accent)]" />
            <span>
              {lang === "ru" ? "Найденные исполняемые файлы игры" : "Detected Game Executables"}
              {#if installerStatus === "failed" && installerExitCode !== null}
                <span class="text-amber-300 font-normal ml-1">(exit {installerExitCode})</span>
              {/if}
            </span>
          </div>
          <button
            type="button"
            disabled={scanningExes}
            class="glass-pill px-3 py-1.5 rounded-xl flex items-center gap-1.5 cursor-pointer"
            onclick={proceedToScan}
          >
            <RefreshCw class="w-3.5 h-3.5 {scanningExes ? 'animate-spin' : ''}" />
            <span>{lang === "ru" ? "Пересканировать" : "Rescan"}</span>
          </button>
        </div>

        {#if scanningExes}
          <div class="py-8 text-center text-[var(--text-secondary)]">
            {lang === "ru" ? "Ищем .exe внутри префикса..." : "Scanning prefix for .exe files..."}
          </div>
        {:else if candidates.length === 0}
          <div class="p-4 rounded-2xl bg-black/25 border border-white/10 text-[var(--text-secondary)]">
            {lang === "ru"
              ? "Автоматически .exe не найден — укажи файл вручную ниже."
              : "No game executable detected automatically — pick one manually below."}
          </div>
        {:else}
          <div class="flex flex-col gap-1.5 max-h-48 overflow-y-auto pr-1">
            {#each candidates as c (c.path)}
              <label
                class="p-3 rounded-xl border flex items-center justify-between gap-3 cursor-pointer transition-colors {chosenExe ===
                c.path
                  ? 'bg-black/35 border-[var(--accent)]/60'
                  : 'bg-black/20 border-white/10 hover:border-white/25'}"
              >
                <div class="flex items-center gap-2.5 min-w-0">
                  <input
                    type="radio"
                    name="chosenExe"
                    value={c.path}
                    checked={chosenExe === c.path}
                    onchange={() => (chosenExe = c.path)}
                    class="accent-[var(--accent)] shrink-0"
                  />
                  <div class="min-w-0">
                    <div class="font-semibold truncate">{c.displayName}</div>
                    <div class="text-[10px] font-mono text-[var(--text-secondary)] truncate">{c.path}</div>
                  </div>
                </div>
                <span class="text-[11px] text-[var(--text-secondary)] shrink-0">
                  {formatBytes(c.sizeBytes, lang)}
                </span>
              </label>
            {/each}
          </div>
        {/if}

        <div class="flex gap-2">
          <input
            type="text"
            bind:value={chosenExe}
            placeholder={lang === "ru" ? "Или выбери .exe вручную..." : "Or pick .exe manually..."}
            class="flex-1 px-3 py-2 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
          />
          <button
            type="button"
            class="glass-pill px-3 rounded-xl cursor-pointer"
            onclick={async () => {
              const p = await api.pickFile("Game Executable", ["exe"]);
              if (typeof p === "string") chosenExe = p;
            }}
          >
            <FolderOpen class="w-3.5 h-3.5" />
          </button>
        </div>

        <!-- Post-install cleanup card -->
        {#if addedGameId}
          <div class="p-4 rounded-2xl bg-emerald-500/10 border border-emerald-400/35 flex flex-col gap-3">
            <div class="flex items-center gap-2 text-emerald-300 font-bold">
              <CheckCircle2 class="w-4 h-4 shrink-0" />
              <span>
                {lang === "ru"
                  ? "Игра добавлена в библиотеку! Подтягиваем обложки и баннер..."
                  : "Game added to library! Fetching cover art in background..."}
              </span>
            </div>

            {#if cleanedBytes !== null}
              <div class="text-[11px] text-emerald-200">
                {lang === "ru" ? "Временные файлы удалены, освобождено:" : "Installer files removed, freed:"}
                <strong>{formatBytes(cleanedBytes, lang)}</strong>
              </div>
            {:else}
              <div class="flex flex-wrap items-center justify-between gap-2 pt-1">
                <div class="text-[11px] text-[var(--text-secondary)]">
                  {lang === "ru"
                    ? "Хочешь удалить скачанную папку установщика, чтобы не занимала место?"
                    : "Delete temporary installer files to free up disk space?"}
                </div>
                <button
                  type="button"
                  disabled={cleaningUp}
                  class="glass-pill px-3.5 py-1.5 rounded-xl text-red-300 hover:bg-red-500/20 flex items-center gap-1.5 cursor-pointer disabled:opacity-45"
                  onclick={handleCleanupInstaller}
                >
                  <Trash2 class="w-3.5 h-3.5" />
                  <span>{cleaningUp ? "..." : lang === "ru" ? "Удалить установщик" : "Delete Installer Files"}</span>
                </button>
              </div>
            {/if}
          </div>
        {/if}
      </div>

      <div class="flex justify-end gap-2 pt-3 border-t border-white/10">
        <button type="button" class="glass-pill px-4 py-2 rounded-xl cursor-pointer" onclick={onClose}>
          {addedGameId ? (lang === "ru" ? "Готово" : "Done") : lang === "ru" ? "Закрыть" : "Close"}
        </button>
        {#if !addedGameId}
          <button
            type="button"
            disabled={addingGame || !chosenExe.trim()}
            class="btn-primary px-5 py-2 rounded-xl flex items-center gap-2 cursor-pointer disabled:opacity-45"
            onclick={handleAddGame}
          >
            <CheckCircle2 class="w-3.5 h-3.5" />
            <span>{addingGame ? "..." : lang === "ru" ? "Добавить в библиотеку" : "Add to Library"}</span>
          </button>
        {/if}
      </div>
    {/if}
  </div>
</div>
