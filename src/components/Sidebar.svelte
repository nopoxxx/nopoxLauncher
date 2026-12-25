<script lang="ts">
  import {
    BarChart3,
    Download,
    FolderPlus,
    Gamepad2,
    Layers,
    Settings,
    Skull,
    Sparkles,
    Terminal,
    Trash2,
    Wrench,
    Zap,
  } from "lucide-svelte";
  import { slide } from "svelte/transition";
  import { resolveMediaSrc } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import { t, type Lang } from "../lib/i18n";
  import { matchesSmartFilterConfig, parseCollectionFilter } from "../lib/smartFilters";
  import type { Collection, Game, InirPalette, NavSection } from "../lib/types";

  let {
    activeSection,
    selectedCollectionId,
    collections,
    games,
    palette,
    lang,
    gamesCount,
    runningGame = null,
    runningElapsedSec = 0,
    onSelectSection,
    onSelectCollection,
    onCreateCollection,
    onRequestDeleteCollection,
    onOpenRunningGame,
    onOpenRunningLogs,
    onPanicKillRunning,
  }: {
    activeSection: NavSection;
    selectedCollectionId: string | null;
    collections: Collection[];
    games: Game[];
    palette: InirPalette;
    lang: Lang;
    gamesCount: number;
    runningGame?: Game | null;
    runningElapsedSec?: number;
    onSelectSection: (s: NavSection) => void;
    onSelectCollection: (id: string | null) => void;
    onCreateCollection: (name: string) => void;
    onRequestDeleteCollection: (col: Collection) => void;
    onOpenRunningGame?: (gid: string) => void;
    onOpenRunningLogs?: (gid: string) => void;
    onPanicKillRunning?: (gid: string) => void;
  } = $props();

  function formatSessionClock(sec: number): string {
    const s = Math.max(0, Math.floor(sec));
    const h = Math.floor(s / 3600);
    const m = Math.floor((s % 3600) / 60);
    const r = s % 60;
    const pad = (n: number) => String(n).padStart(2, "0");
    return h > 0 ? `${h}:${pad(m)}:${pad(r)}` : `${pad(m)}:${pad(r)}`;
  }

  const runningCoverSrc = $derived.by(() => {
    if (!runningGame) return null;
    if (runningGame.coverPath) return resolveMediaSrc(runningGame.coverPath);
    if (runningGame.steamAppId) {
      return `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${runningGame.steamAppId}/library_600x900.jpg`;
    }
    return null;
  });

  function collectionMatchCount(col: Collection): number {
    const visible = games.filter((g) => !g.isHidden);
    const parsed = parseCollectionFilter(col);
    if (parsed) {
      return visible.filter((g) => matchesSmartFilterConfig(g, parsed)).length;
    }
    return visible.filter((g) => g.collections.includes(col.id)).length;
  }

  let addingCollection = $state(false);
  let newCollectionName = $state("");

  function submitCollection() {
    const trimmed = newCollectionName.trim();
    if (!trimmed) return;
    uiAudio.playClick();
    onCreateCollection(trimmed);
    newCollectionName = "";
    addingCollection = false;
  }

  const navItems = $derived([
    { id: "library" as NavSection, label: t(lang, "navLibrary"), icon: Gamepad2, count: gamesCount || null },
    { id: "stats" as NavSection, label: t(lang, "navStats"), icon: BarChart3, count: null },
    { id: "downloads" as NavSection, label: t(lang, "navDownloads"), icon: Download, count: null },
    { id: "tools" as NavSection, label: t(lang, "navTools"), icon: Wrench, count: null },
    { id: "settings" as NavSection, label: t(lang, "navSettings"), icon: Settings, count: null },
  ]);
</script>

<aside class="glass-sidebar w-64 shrink-0 h-full flex flex-col justify-between px-4 py-5 select-none">
  <div class="flex flex-col gap-6 overflow-y-auto pr-1">
    <!-- Brand -->
    <div class="flex items-center justify-between px-2" data-tauri-drag-region>
      <div class="flex items-center gap-3">
        <div
          class="w-9 h-9 rounded-xl flex items-center justify-center shadow-lg"
          style="background: linear-gradient(135deg, rgba(var(--rgb-primary), 0.9), rgba(var(--rgb-secondary), 0.7)); color: var(--accent-fg);"
        >
          <Sparkles class="w-5 h-5" />
        </div>
        <div>
          <div class="text-sm font-bold tracking-wide leading-tight">nopoxLauncher</div>
          <div class="text-[11px] flex items-center gap-1.5 text-[var(--text-secondary)]">
            <span
              class="w-1.5 h-1.5 rounded-full"
              style="background: {palette.source === 'inir' ? '#5ef2a5' : 'rgb(var(--rgb-primary))'};"
            ></span>
            {palette.source === "inir" ? "iNiR Sync" : "Dark Glass"}
          </div>
        </div>
      </div>
    </div>

    <!-- Main navigation -->
    <nav class="flex flex-col gap-1">
      {#each navItems as item (item.id)}
        <button
          type="button"
          class="group flex items-center justify-between px-3.5 py-2.5 rounded-xl text-sm font-medium transition-all duration-300 ease-out hover:translate-x-1 cursor-pointer"
          style={activeSection === item.id && (item.id !== "library" || !selectedCollectionId)
            ? "background: rgba(var(--rgb-primary), 0.18); color: var(--text-primary); border: 1px solid rgba(var(--rgb-primary), 0.35);"
            : "border: 1px solid transparent; color: var(--text-secondary);"}
          onmouseenter={() => uiAudio.playHover()}
          onclick={() => {
            uiAudio.playClick();
            if (item.id === "library") onSelectCollection(null);
            onSelectSection(item.id);
          }}
        >
          <span class="flex items-center gap-3">
            <item.icon class="w-4 h-4 transition-transform duration-300 ease-out group-hover:scale-110" />
            <span>{item.label}</span>
          </span>
          {#if item.count !== null}
            <span
              class="text-[11px] px-2 py-0.5 rounded-full"
              style="background: rgba(var(--rgb-surface-highest), 0.7); color: var(--text-secondary);"
            >
              {item.count}
            </span>
          {/if}
        </button>
      {/each}
    </nav>

    <!-- Collections -->
    <div class="flex flex-col gap-2">
      <div class="flex items-center justify-between px-3 text-[11px] font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
        <span class="flex items-center gap-1.5">
          <Layers class="w-3.5 h-3.5" />
          {t(lang, "collections")}
        </span>
        <button
          type="button"
          class="p-1 rounded-lg hover:bg-white/10 text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
          title={t(lang, "newCollection")}
          onclick={() => {
            uiAudio.playClick();
            addingCollection = !addingCollection;
          }}
        >
          <FolderPlus class="w-3.5 h-3.5" />
        </button>
      </div>

      {#if addingCollection}
        <form
          class="px-2 flex gap-1.5"
          onsubmit={(e) => {
            e.preventDefault();
            submitCollection();
          }}
        >
          <input
            type="text"
            bind:value={newCollectionName}
            placeholder={t(lang, "newCollection")}
            class="w-full px-2.5 py-1.5 text-xs rounded-lg bg-black/30 border border-white/15 focus:outline-none focus:border-[var(--accent)]"
          />
        </form>
      {/if}

      <div class="flex flex-col gap-1">
        {#each collections as col (col.id)}
          <div
            class="group flex items-center justify-between px-3 py-2 rounded-xl text-xs font-medium transition-all duration-300 ease-out hover:translate-x-1"
            style={activeSection === "library" && selectedCollectionId === col.id
              ? "background: rgba(var(--rgb-primary), 0.16); color: var(--text-primary);"
              : "color: var(--text-secondary);"}
          >
            <button
              type="button"
              class="flex-1 text-left truncate cursor-pointer flex items-center gap-1.5 min-w-0"
              onmouseenter={() => uiAudio.playHover()}
              onclick={() => {
                uiAudio.playClick();
                onSelectSection("library");
                onSelectCollection(col.id);
              }}
            >
              {#if col.filterJson}
                <Zap class="w-3 h-3 text-[var(--accent)] shrink-0" />
              {:else}
                <span class="opacity-60 shrink-0">#</span>
              {/if}
              <span class="truncate">{col.name}</span>
              <span class="text-[10px] opacity-55 ml-auto pr-1">{collectionMatchCount(col)}</span>
            </button>
            <button
              type="button"
              class="opacity-0 group-hover:opacity-100 p-1 rounded hover:bg-white/10 text-red-400 transition-opacity cursor-pointer"
              title={lang === "ru" ? "Удалить коллекцию" : "Delete collection"}
              onclick={() => {
                uiAudio.playClick();
                onRequestDeleteCollection(col);
              }}
            >
              <Trash2 class="w-3 h-3" />
            </button>
          </div>
        {/each}
      </div>
    </div>
  </div>

  <!-- Live "Now Playing" Session Capsule -->
  {#if runningGame}
    <div class="pt-3 border-t border-white/10" transition:slide={{ duration: 320 }}>
      <div class="now-playing-card rounded-2xl p-3 flex flex-col gap-2.5">
        <button
          type="button"
          class="flex items-center gap-2.5 text-left min-w-0 cursor-pointer group"
          onclick={() => {
            uiAudio.playClick();
            runningGame && onOpenRunningGame?.(runningGame.id);
          }}
        >
          <div class="w-10 h-12 rounded-lg overflow-hidden bg-black/50 border border-emerald-400/35 shrink-0 flex items-center justify-center">
            {#if runningCoverSrc}
              <img src={runningCoverSrc} alt={runningGame.title} class="w-full h-full object-cover" />
            {:else}
              <Gamepad2 class="w-4 h-4 text-emerald-300" />
            {/if}
          </div>
          <div class="min-w-0 flex-1">
            <div class="flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-wider text-emerald-300">
              <span class="inline-flex items-end gap-[2px] h-2.5">
                <span class="live-eq-bar bg-emerald-400"></span>
                <span class="live-eq-bar bg-emerald-300"></span>
                <span class="live-eq-bar bg-emerald-400"></span>
              </span>
              <span>{lang === "ru" ? "В игре" : "Now Playing"}</span>
            </div>
            <div class="text-xs font-bold text-white truncate group-hover:text-emerald-200 transition-colors mt-0.5">
              {runningGame.title}
            </div>
            <div class="text-[11px] font-mono text-emerald-200/80 mt-0.5">
              {formatSessionClock(runningElapsedSec)}
            </div>
          </div>
        </button>

        <div class="flex items-center gap-1.5 text-[11px]">
          {#if runningGame.targets.some((t) => t.runnerType !== "steam" && t.runnerType !== "prism")}
            <button
              type="button"
              class="flex-1 glass-pill py-1.5 px-2 rounded-xl flex items-center justify-center gap-1 cursor-pointer"
              title={lang === "ru" ? "Открыть логи" : "Open Logs"}
              onclick={() => {
                uiAudio.playClick();
                runningGame && onOpenRunningLogs?.(runningGame.id);
              }}
            >
              <Terminal class="w-3 h-3 text-[var(--accent)]" />
              <span>{lang === "ru" ? "Логи" : "Logs"}</span>
            </button>
          {/if}
          <button
            type="button"
            class="flex-1 glass-pill py-1.5 px-2 rounded-xl text-red-300 hover:bg-red-500/20 flex items-center justify-center gap-1 cursor-pointer"
            title="Panic Kill"
            onclick={() => {
              uiAudio.playClick();
              runningGame && onPanicKillRunning?.(runningGame.id);
            }}
          >
            <Skull class="w-3 h-3" />
            <span>Kill</span>
          </button>
        </div>
      </div>
    </div>
  {/if}
</aside>
