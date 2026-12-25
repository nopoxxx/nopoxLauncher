<script lang="ts">
  import {
    BarChart3,
    Download,
    FolderPlus,
    Gamepad2,
    Layers,
    RefreshCw,
    Settings,
    Sparkles,
    Trash2,
    Wrench,
    Zap,
  } from "lucide-svelte";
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
    syncing,
    onSelectSection,
    onSelectCollection,
    onCreateCollection,
    onDeleteCollection,
    onSyncSteam,
  }: {
    activeSection: NavSection;
    selectedCollectionId: string | null;
    collections: Collection[];
    games: Game[];
    palette: InirPalette;
    lang: Lang;
    gamesCount: number;
    syncing: boolean;
    onSelectSection: (s: NavSection) => void;
    onSelectCollection: (id: string | null) => void;
    onCreateCollection: (name: string) => void;
    onDeleteCollection: (id: string) => void;
    onSyncSteam: () => void;
  } = $props();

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
  let pendingDeleteCol = $state<Collection | null>(null);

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
                pendingDeleteCol = col;
              }}
            >
              <Trash2 class="w-3 h-3" />
            </button>
          </div>
        {/each}
      </div>
    </div>
  </div>

  <!-- Bottom quick sync -->
  <div class="pt-4 border-t border-white/10">
    <button
      type="button"
      disabled={syncing}
      class="w-full glass-pill flex items-center justify-center gap-2 py-2.5 px-3 rounded-xl text-xs font-medium cursor-pointer disabled:opacity-50"
      onmouseenter={() => uiAudio.playHover()}
      onclick={() => {
        uiAudio.playClick();
        onSyncSteam();
      }}
    >
      <RefreshCw class="w-3.5 h-3.5 {syncing ? 'animate-spin' : ''}" />
      <span>{syncing ? t(lang, "syncing") : t(lang, "syncSteam")}</span>
    </button>
  </div>
</aside>

<!-- Confirm Collection Delete Modal -->
{#if pendingDeleteCol}
  <div
    class="modal-backdrop-enter fixed inset-0 z-[70] bg-black/70 backdrop-blur-sm flex items-center justify-center p-4"
    role="dialog"
    aria-modal="true"
  >
    <div class="modal-card-enter glass-panel-strong w-full max-w-sm rounded-3xl p-6 flex flex-col gap-4 shadow-2xl">
      <div class="flex items-center gap-2.5 text-sm font-bold text-red-300">
        <Trash2 class="w-4 h-4 shrink-0" />
        <span>{lang === "ru" ? "Удалить коллекцию?" : "Delete collection?"}</span>
      </div>
      <p class="text-xs text-[var(--text-secondary)] leading-relaxed">
        {lang === "ru"
          ? `Коллекция «${pendingDeleteCol.name}» будет удалена. Сами игры останутся в библиотеке.`
          : `Collection "${pendingDeleteCol.name}" will be removed. Your games will remain in the library.`}
      </p>
      <div class="flex justify-end gap-2.5 pt-2 border-t border-white/10 text-xs">
        <button
          type="button"
          class="glass-pill px-4 py-2 rounded-xl cursor-pointer"
          onclick={() => {
            uiAudio.playBack();
            pendingDeleteCol = null;
          }}
        >
          {t(lang, "cancel")}
        </button>
        <button
          type="button"
          class="px-4 py-2 rounded-xl font-semibold bg-red-500/85 hover:bg-red-500 text-white transition-colors cursor-pointer"
          onclick={() => {
            if (!pendingDeleteCol) return;
            uiAudio.playClick();
            onDeleteCollection(pendingDeleteCol.id);
            pendingDeleteCol = null;
          }}
        >
          {lang === "ru" ? "Удалить" : "Delete"}
        </button>
      </div>
    </div>
  </div>
{/if}
