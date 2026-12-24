<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import {
    Bot,
    Check,
    Copy,
    Search,
    Skull,
    Terminal,
    Trash2,
    X,
  } from "lucide-svelte";
  import { onMount, tick } from "svelte";
  import { api } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import type { Lang } from "../lib/i18n";
  import type { GameLogLine } from "../lib/types";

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
  let search = $state("");
  let levelFilter = $state<"all" | "error" | "warn">("all");
  let autoScroll = $state(true);
  let copiedAi = $state(false);
  let copiedRaw = $state(false);
  let scrollEl: HTMLDivElement | undefined = $state();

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

  onMount(() => {
    let unlisten: (() => void) | null = null;
    (async () => {
      logs = await api.getGameLogs(gameId);
      await scrollToBottom();
      unlisten = await api.onGameLog((entry) => {
        if (entry.gameId !== gameId) return;
        logs = [...logs.slice(-2999), entry];
        scrollToBottom();
      });
    })();
    return () => unlisten?.();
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
        }}
      >
        <Trash2 class="w-3.5 h-3.5" />
      </button>
    </div>
  </div>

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
