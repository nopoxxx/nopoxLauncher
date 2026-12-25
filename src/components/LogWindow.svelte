<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import {
    AlertTriangle,
    Bot,
    Check,
    Copy,
    Search,
    Skull,
    Stethoscope,
    Terminal,
    Trash2,
    Wrench,
    X,
  } from "lucide-svelte";
  import { onMount, tick } from "svelte";
  import { api } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import { formatBytes } from "../lib/format";
  import type { Lang } from "../lib/i18n";
  import type { CrashDiagnosisItem, GameLogLine } from "../lib/types";

  let {
    gameId,
    gameTitle,
    lang,
  }: {
    gameId: string;
    gameTitle: string;
    lang: Lang;
  } = $props();

  let logs = $state<GameLogLine[]>([]);
  let diagnoses = $state<CrashDiagnosisItem[]>([]);
  let diagStatus = $state<string | null>(null);
  let diagBusyId = $state<string | null>(null);
  let showDoctor = $state(true);
  let search = $state("");
  let levelFilter = $state<"all" | "error" | "warn">("all");
  let autoScroll = $state(true);
  let copiedAi = $state(false);
  let copiedRaw = $state(false);
  let scrollEl: HTMLDivElement | undefined = $state();
  let diagTimer: ReturnType<typeof setTimeout> | null = null;

  const filteredLogs = $derived.by(() => {
    const q = search.trim().toLowerCase();
    return logs.filter((l) => {
      if (levelFilter === "error" && l.level !== "error") return false;
      if (levelFilter === "warn" && l.level !== "error" && l.level !== "warn") return false;
      if (q && !l.line.toLowerCase().includes(q)) return false;
      return true;
    });
  });

  const errorCount = $derived(logs.filter((l) => l.level === "error").length);
  const warnCount = $derived(logs.filter((l) => l.level === "warn").length);

  async function scrollToBottom() {
    if (!autoScroll || !scrollEl) return;
    await tick();
    scrollEl.scrollTop = scrollEl.scrollHeight;
  }

  async function copyForAi() {
    const prompt = await api.buildAiDebugPrompt(gameId, lang);
    await navigator.clipboard.writeText(prompt);
    uiAudio.playSuccess();
    copiedAi = true;
    setTimeout(() => (copiedAi = false), 2200);
  }

  async function copyRawLogs() {
    const raw = filteredLogs.map((l) => `[${l.stream}] ${l.line}`).join("\n");
    await navigator.clipboard.writeText(raw);
    uiAudio.playClick();
    copiedRaw = true;
    setTimeout(() => (copiedRaw = false), 1800);
  }

  async function runDiagnosis() {
    try {
      diagnoses = await api.diagnoseGameLogs(gameId, lang);
    } catch {
      // ignore transient errors
    }
  }

  function scheduleDiagnosis() {
    if (diagTimer) clearTimeout(diagTimer);
    diagTimer = setTimeout(() => {
      runDiagnosis();
    }, 450);
  }

  async function runDoctorFix(item: CrashDiagnosisItem) {
    if (!item.actionKind) return;
    diagBusyId = item.id;
    diagStatus = null;
    try {
      if (item.actionKind === "winetricks" && item.actionArg) {
        await api.installWinetricksVerb(gameId, item.actionArg);
        uiAudio.playSuccess();
        diagStatus =
          lang === "ru"
            ? `Запущена установка ${item.actionArg} через Winetricks`
            : `Started Winetricks install for ${item.actionArg}`;
      } else if (item.actionKind === "clear_shaders") {
        const freed = await api.clearShaderCache(gameId);
        uiAudio.playSuccess();
        diagStatus =
          lang === "ru"
            ? `Кэш шейдеров очищен (${formatBytes(freed, lang)})`
            : `Shader cache cleared (${formatBytes(freed, lang)})`;
      }
    } catch (e) {
      diagStatus = String(e);
    } finally {
      diagBusyId = null;
    }
  }

  onMount(() => {
    let unlisten: (() => void) | null = null;
    (async () => {
      logs = await api.getGameLogs(gameId);
      await runDiagnosis();
      await scrollToBottom();
      unlisten = await api.onGameLog((entry) => {
        if (entry.gameId !== gameId) return;
        logs = [...logs.slice(-2999), entry];
        scrollToBottom();
        scheduleDiagnosis();
      });
    })();
    return () => {
      if (diagTimer) clearTimeout(diagTimer);
      unlisten?.();
    };
  });
</script>

<div class="app-shell w-screen h-screen flex flex-col overflow-hidden select-text">
  <!-- Header -->
  <header
    class="px-5 py-3.5 border-b border-white/10 flex items-center justify-between gap-4 select-none"
    data-tauri-drag-region
  >
    <div class="flex items-center gap-2.5 min-w-0">
      <div
        class="w-8 h-8 rounded-xl flex items-center justify-center shrink-0"
        style="background: rgba(var(--rgb-primary), 0.2); color: var(--accent);"
      >
        <Terminal class="w-4 h-4" />
      </div>
      <div class="min-w-0">
        <div class="text-sm font-bold truncate">
          {lang === "ru" ? "Консоль логов" : "Debug Logs"} — {gameTitle}
        </div>
        <div class="text-[11px] text-[var(--text-secondary)] flex items-center gap-3">
          <span>{logs.length} {lang === "ru" ? "строк" : "lines"}</span>
          {#if errorCount > 0}
            <span class="text-red-400 font-semibold">{errorCount} errors</span>
          {/if}
          {#if warnCount > 0}
            <span class="text-amber-300">{warnCount} warnings</span>
          {/if}
        </div>
      </div>
    </div>

    <div class="flex items-center gap-2">
      <!-- Copy for AI button -->
      <button
        type="button"
        class="btn-primary px-3.5 py-2 rounded-xl text-xs flex items-center gap-2 cursor-pointer"
        onclick={copyForAi}
      >
        {#if copiedAi}
          <Check class="w-3.5 h-3.5" />
          <span>{lang === "ru" ? "Промпт скопирован!" : "AI Prompt Copied!"}</span>
        {:else}
          <Bot class="w-3.5 h-3.5" />
          <span>{lang === "ru" ? "Копировать для нейросети" : "Copy for AI"}</span>
        {/if}
      </button>

      <button
        type="button"
        class="glass-pill px-3 py-2 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer"
        onclick={copyRawLogs}
      >
        {#if copiedRaw}
          <Check class="w-3.5 h-3.5 text-emerald-400" />
        {:else}
          <Copy class="w-3.5 h-3.5" />
        {/if}
        <span>{lang === "ru" ? "Лог" : "Raw"}</span>
      </button>

      <button
        type="button"
        class="glass-pill px-3 py-2 rounded-xl text-xs text-red-300 hover:bg-red-500/20 flex items-center gap-1.5 cursor-pointer"
        title="Panic Kill (SIGKILL + wineserver -k)"
        onclick={() => api.panicKillGame(gameId)}
      >
        <Skull class="w-3.5 h-3.5" />
        <span>Panic Kill</span>
      </button>

      <button
        type="button"
        class="glass-pill p-2 rounded-xl cursor-pointer"
        title={lang === "ru" ? "Закрыть окно" : "Close"}
        onclick={() => getCurrentWindow().close()}
      >
        <X class="w-4 h-4" />
      </button>
    </div>
  </header>

  <!-- Filter toolbar -->
  <div class="px-5 py-2.5 border-b border-white/10 flex flex-wrap items-center justify-between gap-3 select-none">
    <div class="flex items-center gap-2 flex-1 min-w-[220px] max-w-md relative">
      <Search class="w-3.5 h-3.5 absolute left-3 text-[var(--text-secondary)]" />
      <input
        type="text"
        bind:value={search}
        placeholder={lang === "ru" ? "Фильтр по тексту (err:, dll, vulkan...)" : "Filter logs..."}
        class="w-full pl-9 pr-3 py-1.5 rounded-xl text-xs bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)]"
      />
    </div>

    <div class="flex items-center gap-2 text-xs">
      {#each [
        { id: "all", label: lang === "ru" ? "Все" : "All" },
        { id: "error", label: lang === "ru" ? "Только ошибки" : "Errors" },
        { id: "warn", label: lang === "ru" ? "Ошибки + Warn" : "Err + Warn" },
      ] as f}
        <button
          type="button"
          class="px-2.5 py-1 rounded-lg cursor-pointer transition-colors"
          style={levelFilter === f.id
            ? "background: rgba(var(--rgb-primary), 0.25); color: var(--text-primary);"
            : "color: var(--text-secondary);"}
          onclick={() => (levelFilter = f.id as typeof levelFilter)}
        >
          {f.label}
        </button>
      {/each}

      <label class="flex items-center gap-1.5 ml-2 text-[var(--text-secondary)] cursor-pointer">
        <input type="checkbox" bind:checked={autoScroll} class="accent-[var(--accent)]" />
        <span>Auto-scroll</span>
      </label>

      <button
        type="button"
        class="glass-pill p-1.5 rounded-lg text-[var(--text-secondary)] hover:text-red-300 cursor-pointer ml-1"
        title={lang === "ru" ? "Очистить логи" : "Clear logs"}
        onclick={async () => {
          await api.clearGameLogs(gameId);
          logs = [];
          diagnoses = [];
          diagStatus = null;
        }}
      >
        <Trash2 class="w-3.5 h-3.5" />
      </button>
    </div>
  </div>

  <!-- Crash Doctor Panel -->
  {#if diagnoses.length > 0}
    <section class="px-5 py-3 border-b border-white/10 bg-black/35 flex flex-col gap-2.5 select-none">
      <div class="flex items-center justify-between gap-2">
        <div class="flex items-center gap-2 text-xs font-bold text-amber-300">
          <Stethoscope class="w-4 h-4 shrink-0" />
          <span>
            {lang === "ru"
              ? `Crash Doctor: найдено проблем (${diagnoses.length})`
              : `Crash Doctor: ${diagnoses.length} issue(s) detected`}
          </span>
        </div>
        <div class="flex items-center gap-2 text-[11px]">
          {#if diagStatus}
            <span class="text-emerald-300 font-medium">{diagStatus}</span>
          {/if}
          <button
            type="button"
            class="text-[var(--text-secondary)] hover:text-white cursor-pointer"
            onclick={() => (showDoctor = !showDoctor)}
          >
            {showDoctor ? (lang === "ru" ? "Свернуть" : "Hide") : (lang === "ru" ? "Показать" : "Show")}
          </button>
        </div>
      </div>

      {#if showDoctor}
        <div class="flex flex-col gap-2 max-h-44 overflow-y-auto pr-1">
          {#each diagnoses as item (item.id)}
            <div
              class="p-2.5 rounded-xl border flex flex-wrap items-center justify-between gap-3 text-xs"
              style={item.severity === "error"
                ? "background: rgba(239, 68, 68, 0.10); border-color: rgba(248, 113, 113, 0.35);"
                : "background: rgba(245, 158, 11, 0.10); border-color: rgba(251, 191, 36, 0.32);"}
            >
              <div class="min-w-0 flex-1">
                <div class="font-semibold flex items-center gap-1.5">
                  <AlertTriangle
                    class="w-3.5 h-3.5 shrink-0 {item.severity === 'error' ? 'text-red-400' : 'text-amber-300'}"
                  />
                  <span>{item.title}</span>
                </div>
                <div class="text-[11px] text-[var(--text-secondary)] mt-0.5 leading-snug">
                  {item.detail}
                </div>
              </div>

              {#if item.actionKind && item.actionLabel}
                <button
                  type="button"
                  disabled={diagBusyId === item.id}
                  class="btn-primary px-3 py-1.5 rounded-xl text-[11px] flex items-center gap-1.5 shrink-0 cursor-pointer disabled:opacity-50"
                  onclick={() => runDoctorFix(item)}
                >
                  <Wrench class="w-3 h-3" />
                  <span>{diagBusyId === item.id ? "..." : item.actionLabel}</span>
                </button>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </section>
  {/if}

  <!-- Log Stream Body -->
  <div
    bind:this={scrollEl}
    class="flex-1 overflow-y-auto p-4 font-mono text-[12px] leading-relaxed bg-black/45"
  >
    {#if filteredLogs.length === 0}
      <div class="text-center py-16 text-[var(--text-secondary)] text-xs">
        {lang === "ru"
          ? "Логов пока нет. Запусти игру через «Дебаг» (PROTON_LOG=1) или обычный запуск."
          : "No logs yet. Launch the game in Debug mode (PROTON_LOG=1) or normal mode."}
      </div>
    {:else}
      {#each filteredLogs as entry, idx (idx)}
        <div
          class="px-2 py-0.5 rounded hover:bg-white/5 break-all whitespace-pre-wrap"
          style={entry.level === "error"
            ? "color: #ff8b94; background: rgba(255, 80, 95, 0.08);"
            : entry.level === "warn"
              ? "color: #ffd08a;"
              : entry.stream === "system"
                ? "color: var(--accent); font-weight: 600;"
                : "color: rgba(236, 238, 247, 0.85);"}
        >
          <span class="opacity-40 mr-2 select-none">[{entry.stream}]</span>{entry.line}
        </div>
      {/each}
    {/if}
  </div>
</div>
