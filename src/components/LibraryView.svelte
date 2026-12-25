<script lang="ts">
  import {
    Check,
    Dices,
    ExternalLink,
    Eye,
    EyeOff,
    Filter,
    FolderPlus,
    Image,
    Layers,
    Pin,
    Play,
    Plus,
    RotateCcw,
    Save,
    Search,
    Sparkles,
    Trash2,
    X,
    Zap,
  } from "lucide-svelte";
  import { onDestroy } from "svelte";
  import { resolveMediaSrc } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import { t, type Lang } from "../lib/i18n";
  import { libraryState } from "../lib/libraryState.svelte";
  import {
    cloneSmartFilter,
    countActiveSmartFilters,
    getGameDiskSizeBytes,
    matchesSmartFilterConfig,
    parseCollectionFilter,
    type SmartFilterConfig,
  } from "../lib/smartFilters";
  import { smoothScroll } from "../lib/smoothScroll";
  import { resolveAmbientColorForGame, setDynamicAmbientColor } from "../lib/theme";
  import type { Collection, Game, PinnedPatchInfo } from "../lib/types";
  import GameRouletteModal from "./GameRouletteModal.svelte";
  import GlassSelect from "./GlassSelect.svelte";
  import PosterCard from "./PosterCard.svelte";

  let {
    games,
    collections,
    selectedCollectionId,
    runningGameIds,
    pinnedPatches = {},
    lang,
    dynamicAmbientEnabled = true,
    onOpenGame,
    onQuickPlay,
    onOpenAddModal,
    onSyncSteam,
    onOpenArtModal,
    onTogglePin,
    onToggleHide,
    onDeleteGame,
    onToggleGameCollection,
    onCreateManualCollection,
    onCreateSmartCollection,
    onUpdateSmartCollection,
  }: {
    games: Game[];
    collections: Collection[];
    selectedCollectionId: string | null;
    runningGameIds: Set<string>;
    pinnedPatches?: Record<string, PinnedPatchInfo>;
    lang: Lang;
    dynamicAmbientEnabled?: boolean;
    onOpenGame: (g: Game) => void;
    onQuickPlay: (g: Game) => void;
    onOpenAddModal: () => void;
    onSyncSteam: () => void;
    onOpenArtModal: (g: Game) => void;
    onTogglePin: (gid: string) => Promise<void>;
    onToggleHide: (gid: string) => Promise<void>;
    onDeleteGame: (gid: string) => Promise<void>;
    onToggleGameCollection: (gid: string, cid: string) => Promise<void>;
    onCreateManualCollection: (name: string) => Promise<string>;
    onCreateSmartCollection: (name: string, filter: SmartFilterConfig) => Promise<void>;
    onUpdateSmartCollection: (collectionId: string, filter: SmartFilterConfig) => Promise<void>;
  } = $props();

  let filterMenuOpen = $state(false);
  let filterMenuRoot: HTMLDivElement | undefined = $state();
  let autoColName = $state("");
  let savingAutoCol = $state(false);

  // Dynamic ambient hover state (with token guard for async Rust color extraction)
  let ambientTimer: number | null = null;
  let hoverToken = 0;

  // Custom Card Right-Click Context Menu
  let ctxMenu = $state<{ x: number; y: number; gameId: string } | null>(null);
  let ctxMenuEl: HTMLDivElement | undefined = $state();
  let ctxQuickColName = $state("");
  let pendingDeleteGame = $state<Game | null>(null);

  // Manual Collection Game Picker Modal & Roulette Modal
  let showPickerModal = $state(false);
  let pickerSearch = $state("");
  let showRouletteModal = $state(false);

  const activeCollection = $derived(
    selectedCollectionId ? collections.find((c) => c.id === selectedCollectionId) ?? null : null
  );
  const activeSmartCollectionFilter = $derived(parseCollectionFilter(activeCollection));
  const manualCollections = $derived(collections.filter((c) => !c.filterJson));
  const ctxGame = $derived(
    ctxMenu ? games.find((g) => g.id === ctxMenu!.gameId) ?? null : null
  );

  // When switching into an auto-collection, populate the editor draft with its filter
  let filterDraft = $state<SmartFilterConfig>(cloneSmartFilter(libraryState.smartFilter));
  $effect(() => {
    if (activeSmartCollectionFilter) {
      filterDraft = cloneSmartFilter(activeSmartCollectionFilter);
    } else {
      filterDraft = cloneSmartFilter(libraryState.smartFilter);
    }
  });

  // Effective filter: auto-collection filter takes precedence when viewing an auto-collection
  const effectiveFilter = $derived(
    activeSmartCollectionFilter ? filterDraft : libraryState.smartFilter
  );
  const activeFilterCount = $derived(countActiveSmartFilters(effectiveFilter));

  function applyDraftLive(next: SmartFilterConfig) {
    filterDraft = next;
    if (!activeSmartCollectionFilter) {
      libraryState.smartFilter = cloneSmartFilter(next);
    }
  }

  function handleResetFilters() {
    uiAudio.playClick();
    if (activeSmartCollectionFilter) {
      filterDraft = cloneSmartFilter(null);
    } else {
      libraryState.resetSmartFilter();
      filterDraft = cloneSmartFilter(null);
    }
  }

  async function handleSaveSmartCollection() {
    const trimmed = autoColName.trim();
    if (!trimmed) return;
    savingAutoCol = true;
    try {
      await onCreateSmartCollection(trimmed, cloneSmartFilter(filterDraft));
      autoColName = "";
      filterMenuOpen = false;
      uiAudio.playSuccess();
    } finally {
      savingAutoCol = false;
    }
  }

  async function handleUpdateCurrentSmartCollection() {
    if (!activeCollection) return;
    savingAutoCol = true;
    try {
      await onUpdateSmartCollection(activeCollection.id, cloneSmartFilter(filterDraft));
      filterMenuOpen = false;
      uiAudio.playSuccess();
    } finally {
      savingAutoCol = false;
    }
  }

  function handlePosterHover(g: Game, rawCoverSource: string | null, img: HTMLImageElement | null) {
    if (!dynamicAmbientEnabled) return;
    if (ambientTimer !== null) clearTimeout(ambientTimer);
    const myToken = ++hoverToken;
    ambientTimer = window.setTimeout(async () => {
      const rgb = await resolveAmbientColorForGame(g.id, rawCoverSource, img, g.title);
      if (myToken === hoverToken) {
        setDynamicAmbientColor(rgb);
      }
    }, 150);
  }

  function handlePosterLeave() {
    hoverToken++;
    if (ambientTimer !== null) {
      clearTimeout(ambientTimer);
      ambientTimer = null;
    }
    ambientTimer = window.setTimeout(() => {
      setDynamicAmbientColor(null);
    }, 420);
  }

  function openCardContextMenu(e: MouseEvent, g: Game) {
    uiAudio.playClick();
    const menuW = 264;
    const menuH = 420;
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const x = Math.max(12, Math.min(e.clientX, vw - menuW - 12));
    const y = Math.max(12, Math.min(e.clientY, vh - menuH - 12));
    ctxQuickColName = "";
    ctxMenu = { x, y, gameId: g.id };
  }

  onDestroy(() => {
    hoverToken++;
    if (ambientTimer !== null) clearTimeout(ambientTimer);
    setDynamicAmbientColor(null);
  });

  // Row-quantized Windowed Virtualization for large libraries (70–1000+ games).
  // Updates Svelte reactivity ONLY when crossing a whole ~300px row boundary (not per scroll pixel!),
  // keeping WebKitGTK's native 165Hz C++ threaded smooth scroll completely undisturbed.
  let scrollerEl: HTMLDivElement | undefined = $state();
  let gridSectionEl: HTMLElement | undefined = $state();
  let gridWidth = $state(1200);
  let viewportHeight = $state(900);
  let currentTopRow = $state(0);

  const gridMetrics = $derived.by(() => {
    const gap = 20;
    const minW = libraryState.cardSize === "S" ? 150 : libraryState.cardSize === "L" ? 220 : 180;
    const maxW = libraryState.cardSize === "S" ? 165 : libraryState.cardSize === "L" ? 245 : 200;
    const w = Math.max(320, gridWidth);
    const cols = Math.max(2, Math.floor((w + gap) / (minW + gap)));
    const cardW = Math.min(maxW, Math.floor((w - gap * (cols - 1)) / cols));
    const rowH = Math.round(cardW * 1.5) + gap;
    return { cols, cardW, rowH, gridStyle: `grid-template-columns: repeat(${cols}, ${cardW}px);` };
  });

  $effect(() => {
    const sc = scrollerEl;
    const gs = gridSectionEl;
    if (!sc) return;

    const updateDims = () => {
      viewportHeight = sc.clientHeight || 900;
      gridWidth = gs?.clientWidth || Math.max(320, sc.clientWidth - 64);
    };
    updateDims();

    const ro = new ResizeObserver(updateDims);
    ro.observe(sc);
    if (gs) ro.observe(gs);

    const onGpuScroll = (e: Event) => {
      const y = (e as CustomEvent<{ y: number }>).detail?.y ?? 0;
      const offsetTop = gs?.offsetTop ?? 0;
      const relY = Math.max(0, y - offsetTop);
      const nextRow = Math.floor(relY / Math.max(120, gridMetrics.rowH));
      if (nextRow !== currentTopRow) {
        currentTopRow = nextRow;
      }
    };

    sc.addEventListener("gpuscroll", onGpuScroll);
    return () => {
      ro.disconnect();
      sc.removeEventListener("gpuscroll", onGpuScroll);
    };
  });

  const virtualGrid = $derived.by(() => {
    const { cols, rowH, gridStyle } = gridMetrics;

    // Below 120 games, keep DOM static during scroll for uninterrupted 155+ FPS GPU glides
    if (filteredGames.length <= 120) {
      return {
        items: filteredGames,
        baseIdx: 0,
        topPad: 0,
        bottomPad: 0,
        gridStyle,
      };
    }

    const totalRows = Math.ceil(filteredGames.length / cols);
    const visibleRowCount = Math.max(3, Math.ceil(viewportHeight / rowH));
    const startRow = Math.max(0, currentTopRow - 3);
    const endRow = Math.min(totalRows - 1, currentTopRow + visibleRowCount + 3);

    const startIdx = startRow * cols;
    const endIdx = Math.min(filteredGames.length, (endRow + 1) * cols);

    return {
      items: filteredGames.slice(startIdx, endIdx),
      baseIdx: startIdx,
      topPad: startRow * rowH,
      bottomPad: Math.max(0, (totalRows - 1 - endRow) * rowH),
      gridStyle,
    };
  });

  const sortOptions = $derived([
    { value: "lastPlayed", label: t(lang, "sortLastPlayed") },
    { value: "title", label: t(lang, "sortTitle") },
    { value: "playtime", label: t(lang, "sortPlaytime") },
    { value: "size", label: t(lang, "sortSize") },
  ]);

  const sourceOptions = $derived([
    { value: "all", label: t(lang, "filterAll") },
    { value: "steam", label: t(lang, "filterSteam") },
    { value: "local", label: t(lang, "filterLocal") },
    { value: "merged", label: t(lang, "filterMerged") },
  ]);

  const playedModeOptions = $derived([
    { value: "any", label: lang === "ru" ? "Любой" : "Any" },
    { value: "unplayedDays", label: lang === "ru" ? "Не играл > N дней" : "Unplayed > N days" },
    { value: "recentDays", label: lang === "ru" ? "Играл за N дней" : "Played within N days" },
  ]);

  const achModeOptions = $derived([
    { value: "any", label: lang === "ru" ? "Любые" : "Any" },
    { value: "minPct", label: lang === "ru" ? "Открыто >= N%" : "Unlocked >= N%" },
    { value: "nearPlatinum", label: lang === "ru" ? "Почти 100% (>=80%)" : "Near 100% (>=80%)" },
    { value: "platinum", label: lang === "ru" ? "Закрыто на 100%" : "100% Completed" },
  ]);

  const filteredGames = $derived.by(() => {
    const q = libraryState.search.trim().toLowerCase();
    const list = games.filter((g) => {
      if (libraryState.showHidden ? !g.isHidden : g.isHidden) return false;
      if (libraryState.installedOnly && !g.targets.some((t) => t.isInstalled)) return false;

      if (selectedCollectionId && !activeSmartCollectionFilter) {
        if (!g.collections.includes(selectedCollectionId)) return false;
      }

      if (!matchesSmartFilterConfig(g, effectiveFilter)) return false;

      if (q) {
        const titleHit = g.title.toLowerCase().includes(q);
        const tagHit = g.tags.some((tg) => tg.toLowerCase().includes(q));
        const genreHit = (g.genres ?? []).some((gn) => gn.toLowerCase().includes(q));
        if (!titleHit && !tagHit && !genreHit) return false;
      }
      return true;
    });

    return [...list].sort((a, b) => {
      if (libraryState.sortBy === "title") return a.title.localeCompare(b.title);
      if (libraryState.sortBy === "playtime") return b.totalPlaytimeSec - a.totalPlaytimeSec;
      if (libraryState.sortBy === "size") {
        return getGameDiskSizeBytes(b) - getGameDiskSizeBytes(a);
      }
      return (b.lastPlayedAt ?? 0) - (a.lastPlayedAt ?? 0) || a.title.localeCompare(b.title);
    });
  });

  const pinnedAndRecent = $derived.by(() => {
    if (
      libraryState.search.trim() ||
      selectedCollectionId ||
      libraryState.showHidden ||
      activeFilterCount > 0
    ) {
      return [];
    }
    const pinned = filteredGames.filter((g) => g.isPinned);
    const recent = filteredGames.filter((g) => !g.isPinned && g.lastPlayedAt && g.lastPlayedAt > 0);
    return [...pinned, ...recent].slice(0, 8);
  });

  const pickerGames = $derived.by(() => {
    const q = pickerSearch.trim().toLowerCase();
    return games
      .filter((g) => !g.isHidden && (!q || g.title.toLowerCase().includes(q)))
      .sort((a, b) => a.title.localeCompare(b.title));
  });

  function setCardSize(sz: "S" | "M" | "L") {
    uiAudio.playClick();
    libraryState.setCardSize(sz);
  }

  // Konami Code Cover Gravity Easter Egg (↑ ↑ ↓ ↓ ← → ← → B A)
  const KONAMI_CODES = [
    "ArrowUp",
    "ArrowUp",
    "ArrowDown",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "ArrowLeft",
    "ArrowRight",
    "KeyB",
    "KeyA",
  ];
  let konamiIdx = 0;
  let gravityActive = $state(false);
  interface PhysCard {
    key: string;
    game: Game;
    coverSrc: string | null;
    x: number;
    y: number;
    vx: number;
    vy: number;
    angle: number;
    vAngle: number;
    w: number;
    h: number;
  }
  let physCards = $state<PhysCard[]>([]);
  let dragIdx = $state<number | null>(null);
  let dragOffsetX = 0;
  let dragOffsetY = 0;
  let lastPointerX = 0;
  let lastPointerY = 0;
  let rafId: number | null = null;
  let arenaEl: HTMLDivElement | undefined = $state();
  let libraryRootEl: HTMLDivElement | undefined = $state();

  function startGravityMode() {
    const rootRect = libraryRootEl?.getBoundingClientRect();
    if (!rootRect) return;

    const gameById = new Map(filteredGames.map((g) => [g.id, g]));
    const posterNodes = libraryRootEl?.querySelectorAll<HTMLElement>("[data-poster-game-id]") ?? [];
    const spawned: PhysCard[] = [];

    posterNodes.forEach((el, idx) => {
      const gid = el.dataset.posterGameId;
      if (!gid) return;
      const g = gameById.get(gid);
      if (!g) return;
      const r = el.getBoundingClientRect();
      if (r.bottom < rootRect.top || r.top > rootRect.bottom) return;

      const isPrism = g.id === "prism-minecraft" || g.targets.some((t) => t.runnerType === "prism");
      const img = el.querySelector("img");
      spawned.push({
        key: `${g.id}-${idx}`,
        game: g,
        coverSrc:
          img?.currentSrc ||
          resolveMediaSrc(g.coverPath) ||
          (isPrism ? "/assets/minecraft-poster.jpg" : null),
        x: r.left - rootRect.left,
        y: r.top - rootRect.top,
        vx: (Math.random() - 0.5) * 160,
        vy: -40 - Math.random() * 90,
        angle: 0,
        vAngle: (Math.random() - 0.5) * 48,
        w: r.width,
        h: r.height,
      });
    });

    if (spawned.length === 0) return;
    uiAudio.playAchievement("platinum");
    physCards = spawned;
    gravityActive = true;

    let prev = performance.now();
    const step = (now: number) => {
      if (!gravityActive) return;
      const dt = Math.min(0.032, (now - prev) / 1000);
      prev = now;
      const boundsW = libraryRootEl?.clientWidth ?? window.innerWidth - 260;
      const boundsH = libraryRootEl?.clientHeight ?? window.innerHeight;

      for (let i = 0; i < physCards.length; i++) {
        const c = physCards[i];
        if (dragIdx === i) continue;
        c.vy += 1280 * dt;
        c.x += c.vx * dt;
        c.y += c.vy * dt;
        c.angle += c.vAngle * dt;
        c.vAngle *= 0.99;

        if (c.y + c.h > boundsH - 12) {
          c.y = boundsH - 12 - c.h;
          c.vy = -c.vy * 0.56;
          c.vx *= 0.87;
          c.vAngle *= 0.86;
          if (Math.abs(c.vy) < 35) c.vy = 0;
        }
        if (c.x < 12) {
          c.x = 12;
          c.vx = Math.abs(c.vx) * 0.68;
        }
        if (c.x + c.w > boundsW - 12) {
          c.x = boundsW - 12 - c.w;
          c.vx = -Math.abs(c.vx) * 0.68;
        }
      }
      physCards = physCards;
      rafId = requestAnimationFrame(step);
    };
    rafId = requestAnimationFrame(step);
  }

  function stopGravityMode() {
    gravityActive = false;
    dragIdx = null;
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
    uiAudio.playBack();
  }

  function handleWindowClick(e: MouseEvent) {
    if (filterMenuOpen && filterMenuRoot && !filterMenuRoot.contains(e.target as Node)) {
      filterMenuOpen = false;
    }
    if (ctxMenu && ctxMenuEl && !ctxMenuEl.contains(e.target as Node)) {
      ctxMenu = null;
    }
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      if (ctxMenu) {
        ctxMenu = null;
        return;
      }
      if (pendingDeleteGame) {
        pendingDeleteGame = null;
        return;
      }
      if (showPickerModal) {
        showPickerModal = false;
        return;
      }
      if (filterMenuOpen) {
        filterMenuOpen = false;
        return;
      }
      if (gravityActive) {
        stopGravityMode();
        return;
      }
    }
    if ((e.target as HTMLElement)?.tagName === "INPUT") return;
    if (e.code === KONAMI_CODES[konamiIdx]) {
      konamiIdx++;
      if (konamiIdx === KONAMI_CODES.length) {
        konamiIdx = 0;
        if (!gravityActive) startGravityMode();
      }
    } else {
      konamiIdx = e.code === KONAMI_CODES[0] ? 1 : 0;
    }
  }
</script>

<svelte:window
  onclick={handleWindowClick}
  onkeydown={handleWindowKeydown}
  onpointermove={(e) => {
    if (!gravityActive || dragIdx === null || !arenaEl) return;
    const rect = arenaEl.getBoundingClientRect();
    const px = e.clientX - rect.left;
    const py = e.clientY - rect.top;
    const c = physCards[dragIdx];
    if (!c) return;
    c.vx = (px - lastPointerX) * 28;
    c.vy = (py - lastPointerY) * 28;
    c.vAngle = c.vx * 0.12;
    c.x = px - dragOffsetX;
    c.y = py - dragOffsetY;
    lastPointerX = px;
    lastPointerY = py;
    physCards = physCards;
  }}
  onpointerup={() => {
    dragIdx = null;
  }}
/>

<div bind:this={libraryRootEl} class="h-full flex flex-col overflow-hidden relative">
  <!-- Spacious Top Bar -->
  <header class="px-8 pt-6 pb-4 flex flex-wrap items-center justify-between gap-4 border-b border-white/10">
    <div class="flex items-center gap-3 flex-1 min-w-[240px] max-w-xl">
      <div class="relative flex-1">
        <Search class="w-4 h-4 absolute left-3.5 top-1/2 -translate-y-1/2 text-[var(--text-secondary)]" />
        <input
          type="text"
          bind:value={libraryState.search}
          placeholder={t(lang, "searchPlaceholder")}
          class="w-full pl-10 pr-4 py-2.5 rounded-xl text-sm bg-black/25 border border-white/10 focus:outline-none focus:border-[var(--accent)] transition-colors"
        />
      </div>
    </div>

    <div class="flex items-center gap-2.5 flex-wrap">
      <!-- Installed only toggle (persisted across navigation!) -->
      <button
        type="button"
        class="glass-pill px-3.5 py-2 rounded-xl text-xs font-medium cursor-pointer"
        style={libraryState.installedOnly
          ? "background: rgba(var(--rgb-primary), 0.22); border-color: rgba(var(--rgb-primary), 0.5); color: var(--text-primary);"
          : "color: var(--text-secondary);"}
        onclick={() => {
          uiAudio.playClick();
          libraryState.setInstalledOnly(!libraryState.installedOnly);
        }}
      >
        {t(lang, "installedOnly")}
      </button>

      <!-- Hidden toggle -->
      <button
        type="button"
        class="glass-pill px-3 py-2 rounded-xl text-xs font-medium flex items-center gap-1.5 cursor-pointer"
        style={libraryState.showHidden
          ? "background: rgba(var(--rgb-primary), 0.22); border-color: rgba(var(--rgb-primary), 0.5); color: var(--text-primary);"
          : "color: var(--text-secondary);"}
        onclick={() => {
          uiAudio.playClick();
          libraryState.showHidden = !libraryState.showHidden;
        }}
      >
        <EyeOff class="w-3.5 h-3.5" />
        {t(lang, "showHidden")}
      </button>

      <!-- Configurable Smart Filters Dropdown + Auto-Collection Builder -->
      <div bind:this={filterMenuRoot} class="relative">
        <button
          type="button"
          class="glass-pill px-3.5 py-2 rounded-xl text-xs font-medium flex items-center gap-1.5 cursor-pointer"
          style={filterMenuOpen || activeFilterCount > 0
            ? "background: rgba(var(--rgb-primary), 0.22); border-color: rgba(var(--rgb-primary), 0.55); color: var(--text-primary);"
            : "color: var(--text-secondary);"}
          onmouseenter={() => uiAudio.playHover()}
          onclick={() => {
            uiAudio.playClick();
            filterMenuOpen = !filterMenuOpen;
          }}
        >
          <Filter class="w-3.5 h-3.5" />
          <span>{t(lang, "smartFilters")}</span>
          {#if activeFilterCount > 0}
            <span
              class="px-1.5 py-0.2 rounded-md text-[10px] font-bold"
              style="background: rgb(var(--rgb-primary)); color: var(--accent-fg);"
            >
              {activeFilterCount}
            </span>
          {/if}
        </button>

        {#if filterMenuOpen}
          <div
            class="dropdown-enter absolute right-0 mt-2 w-[360px] z-50 rounded-2xl p-4 shadow-2xl border flex flex-col gap-3.5 text-xs"
            style="background: rgba(var(--rgb-surface-container), 0.97); border-color: rgba(var(--rgb-outline), 0.45); backdrop-filter: blur(16px);"
          >
            <div class="flex items-center justify-between">
              <div class="font-bold flex items-center gap-1.5">
                <Filter class="w-3.5 h-3.5 text-[var(--accent)]" />
                <span>
                  {activeSmartCollectionFilter && activeCollection
                    ? `${lang === "ru" ? "Фильтр автоколлекции" : "Auto-Collection Filter"}: ${activeCollection.name}`
                    : lang === "ru"
                      ? "Настройка умного фильтра"
                      : "Smart Filter Builder"}
                </span>
              </div>
              <button
                type="button"
                class="text-[11px] text-[var(--text-secondary)] hover:text-white flex items-center gap-1 cursor-pointer"
                onclick={handleResetFilters}
              >
                <X class="w-3 h-3" />
                {lang === "ru" ? "Сбросить" : "Reset"}
              </button>
            </div>

            <!-- Source / Runner -->
            <div class="flex flex-col gap-1">
              <span class="text-[11px] text-[var(--text-secondary)]">
                {lang === "ru" ? "Источник / раннер" : "Source / Runner"}
              </span>
              <GlassSelect
                value={filterDraft.source}
                options={sourceOptions}
                compact
                fullWidth
                onchange={(v) =>
                  applyDraftLive({ ...filterDraft, source: v as SmartFilterConfig["source"] })}
              />
            </div>

            <!-- Last Played -->
            <div class="grid grid-cols-3 gap-2 items-end">
              <div class="col-span-2 flex flex-col gap-1">
                <span class="text-[11px] text-[var(--text-secondary)]">
                  {lang === "ru" ? "Последний запуск" : "Last Played"}
                </span>
                <GlassSelect
                  value={filterDraft.playedMode}
                  options={playedModeOptions}
                  compact
                  fullWidth
                  onchange={(v) =>
                    applyDraftLive({
                      ...filterDraft,
                      playedMode: v as SmartFilterConfig["playedMode"],
                    })}
                />
              </div>
              <label class="flex flex-col gap-1">
                <span class="text-[11px] text-[var(--text-secondary)]">
                  {lang === "ru" ? "Дней" : "Days"}
                </span>
                <input
                  type="number"
                  min="1"
                  max="3650"
                  disabled={filterDraft.playedMode === "any"}
                  value={filterDraft.playedDays}
                  oninput={(e) =>
                    applyDraftLive({
                      ...filterDraft,
                      playedDays: Math.max(1, Number((e.currentTarget as HTMLInputElement).value) || 30),
                    })}
                  class="px-2.5 py-2 rounded-xl bg-black/35 border border-white/10 focus:outline-none focus:border-[var(--accent)] disabled:opacity-40"
                />
              </label>
            </div>

            <!-- Achievements -->
            <div class="grid grid-cols-3 gap-2 items-end">
              <div class="col-span-2 flex flex-col gap-1">
                <span class="text-[11px] text-[var(--text-secondary)]">
                  {lang === "ru" ? "Достижения" : "Achievements"}
                </span>
                <GlassSelect
                  value={filterDraft.achMode}
                  options={achModeOptions}
                  compact
                  fullWidth
                  onchange={(v) =>
                    applyDraftLive({ ...filterDraft, achMode: v as SmartFilterConfig["achMode"] })}
                />
              </div>
              <label class="flex flex-col gap-1">
                <span class="text-[11px] text-[var(--text-secondary)]">%</span>
                <input
                  type="number"
                  min="0"
                  max="100"
                  disabled={filterDraft.achMode !== "minPct"}
                  value={filterDraft.achMinPct}
                  oninput={(e) =>
                    applyDraftLive({
                      ...filterDraft,
                      achMinPct: Math.max(
                        0,
                        Math.min(100, Number((e.currentTarget as HTMLInputElement).value) || 0)
                      ),
                    })}
                  class="px-2.5 py-2 rounded-xl bg-black/35 border border-white/10 focus:outline-none focus:border-[var(--accent)] disabled:opacity-40"
                />
              </label>
            </div>

            <!-- Min Disk Size + Tag / Genre / Override Keyword -->
            <div class="grid grid-cols-3 gap-2">
              <label class="flex flex-col gap-1">
                <span class="text-[11px] text-[var(--text-secondary)]">
                  {lang === "ru" ? "Мин. ГБ" : "Min GB"}
                </span>
                <input
                  type="number"
                  min="0"
                  max="2000"
                  value={filterDraft.minSizeGb}
                  oninput={(e) =>
                    applyDraftLive({
                      ...filterDraft,
                      minSizeGb: Math.max(0, Number((e.currentTarget as HTMLInputElement).value) || 0),
                    })}
                  class="px-2.5 py-2 rounded-xl bg-black/35 border border-white/10 focus:outline-none focus:border-[var(--accent)]"
                />
              </label>
              <label class="col-span-2 flex flex-col gap-1">
                <span class="text-[11px] text-[var(--text-secondary)]">
                  {lang === "ru" ? "Тег / жанр / DLL" : "Tag / Genre / DLL"}
                </span>
                <input
                  type="text"
                  value={filterDraft.keyword}
                  placeholder="OnlineFix, RPG, Co-op..."
                  oninput={(e) =>
                    applyDraftLive({
                      ...filterDraft,
                      keyword: (e.currentTarget as HTMLInputElement).value,
                    })}
                  class="px-2.5 py-2 rounded-xl bg-black/35 border border-white/10 focus:outline-none focus:border-[var(--accent)]"
                />
              </label>
            </div>

            <!-- Save as Auto-Collection OR Update Current Auto-Collection -->
            <div class="pt-3 border-t border-white/10 flex flex-col gap-2">
              {#if activeSmartCollectionFilter && activeCollection}
                <button
                  type="button"
                  disabled={savingAutoCol}
                  class="btn-primary w-full py-2 px-3 rounded-xl flex items-center justify-center gap-1.5 cursor-pointer disabled:opacity-50"
                  onclick={handleUpdateCurrentSmartCollection}
                >
                  <Save class="w-3.5 h-3.5" />
                  <span>
                    {lang === "ru"
                      ? `Сохранить фильтр «${activeCollection.name}»`
                      : `Update "${activeCollection.name}" filter`}
                  </span>
                </button>
              {/if}

              <form
                class="flex items-center gap-2"
                onsubmit={(e) => {
                  e.preventDefault();
                  handleSaveSmartCollection();
                }}
              >
                <input
                  type="text"
                  bind:value={autoColName}
                  placeholder={lang === "ru" ? "Имя новой автоколлекции..." : "New auto-collection name..."}
                  class="flex-1 px-3 py-2 rounded-xl bg-black/35 border border-white/10 focus:outline-none focus:border-[var(--accent)] text-xs"
                />
                <button
                  type="submit"
                  disabled={savingAutoCol || !autoColName.trim()}
                  class="glass-pill px-3 py-2 rounded-xl flex items-center gap-1.5 text-[var(--accent)] font-semibold cursor-pointer disabled:opacity-45 shrink-0"
                  title={lang === "ru"
                    ? "Создать автоколлекцию с текущим фильтром"
                    : "Create auto-collection from current filter"}
                >
                  <Zap class="w-3.5 h-3.5" />
                  <span>{lang === "ru" ? "Создать" : "Create"}</span>
                </button>
              </form>
            </div>
          </div>
        {/if}
      </div>

      <!-- Custom Glass Sort Select (persisted!) -->
      <GlassSelect
        value={libraryState.sortBy}
        options={sortOptions}
        compact
        onchange={(v) => libraryState.setSortBy(v as typeof libraryState.sortBy)}
      />

      <!-- Game Roulette ("What to Play?") -->
      <button
        type="button"
        class="glass-pill px-3 py-2 rounded-xl text-xs font-medium flex items-center gap-1.5 cursor-pointer"
        title={lang === "ru" ? "Рулетка «Во что поиграть?»" : "What to Play Roulette"}
        onmouseenter={() => uiAudio.playHover()}
        onclick={() => {
          uiAudio.playClick();
          showRouletteModal = true;
        }}
      >
        <Dices class="w-3.5 h-3.5 text-[var(--accent)]" />
        <span>{lang === "ru" ? "Рулетка" : "Roulette"}</span>
      </button>

      <!-- Add local game -->
      <button
        type="button"
        class="btn-primary px-4 py-2 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer"
        onmouseenter={() => uiAudio.playHover()}
        onclick={() => {
          uiAudio.playClick();
          onOpenAddModal();
        }}
      >
        <Plus class="w-4 h-4" />
        {t(lang, "addGame")}
      </button>
    </div>
  </header>

  <!-- Compact Sub-bar: Active Collection Actions / Filter Summary + Poster Scale (S / M / L) -->
  <div class="px-8 py-2.5 flex items-center justify-between gap-4 text-xs">
    <div class="flex items-center gap-2 flex-wrap min-h-[26px]">
      {#if activeSmartCollectionFilter && activeCollection}
        <span class="glass-pill px-2.5 py-1 rounded-lg text-[11px] flex items-center gap-1.5 text-[var(--accent)] font-semibold">
          <Zap class="w-3 h-3" />
          <span>{lang === "ru" ? "Автоколлекция" : "Auto-Collection"}: {activeCollection.name}</span>
        </span>
      {:else if activeCollection}
        <button
          type="button"
          class="glass-pill px-3 py-1 rounded-lg text-[11px] font-semibold text-[var(--accent)] flex items-center gap-1.5 cursor-pointer"
          onclick={() => {
            uiAudio.playClick();
            pickerSearch = "";
            showPickerModal = true;
          }}
        >
          <FolderPlus class="w-3.5 h-3.5" />
          <span>{lang === "ru" ? "Добавить игры в коллекцию" : "Add Games to Collection"}</span>
        </button>
      {/if}

      {#if activeFilterCount > 0}
        <button
          type="button"
          class="glass-pill px-2.5 py-1 rounded-lg text-[11px] flex items-center gap-1 text-[var(--text-secondary)] hover:text-white cursor-pointer"
          onclick={() => (filterMenuOpen = true)}
        >
          <Filter class="w-3 h-3 text-[var(--accent)]" />
          <span>
            {lang === "ru"
              ? `Активно условий: ${activeFilterCount}`
              : `Active rules: ${activeFilterCount}`}
          </span>
        </button>
        {#if !activeSmartCollectionFilter}
          <button
            type="button"
            class="text-[11px] text-[var(--text-secondary)] hover:text-white flex items-center gap-1 cursor-pointer"
            onclick={handleResetFilters}
          >
            <X class="w-3 h-3" />
            {lang === "ru" ? "Сбросить" : "Clear"}
          </button>
        {/if}
      {/if}
    </div>

    <!-- Poster scale control -->
    <div class="glass-pill p-0.5 rounded-xl flex items-center gap-0.5 ml-auto">
      {#each ["S", "M", "L"] as sz}
        <button
          type="button"
          class="px-2.5 py-1 rounded-lg text-[11px] font-semibold transition-all cursor-pointer"
          style={libraryState.cardSize === sz
            ? "background: rgba(var(--rgb-primary), 0.28); color: var(--text-primary);"
            : "color: var(--text-secondary);"}
          onclick={() => setCardSize(sz as "S" | "M" | "L")}
        >
          {sz}
        </button>
      {/each}
    </div>
  </div>

  <!-- Main scrollable content -->
  <div
    bind:this={scrollerEl}
    {@attach smoothScroll}
    class="scroll-gpu flex-1 overflow-y-auto px-8 pb-10 flex flex-col gap-8"
  >
    {#if games.length === 0}
      <div class="flex-1 flex flex-col items-center justify-center text-center max-w-md mx-auto py-20 gap-4">
        <div
          class="w-16 h-16 rounded-2xl flex items-center justify-center"
          style="background: rgba(var(--rgb-primary), 0.16); color: var(--accent);"
        >
          <Sparkles class="w-8 h-8" />
        </div>
        <h2 class="text-xl font-bold">{t(lang, "emptyLibraryTitle")}</h2>
        <p class="text-sm text-[var(--text-secondary)] leading-relaxed">
          {t(lang, "emptyLibraryDesc")}
        </p>
        <div class="flex items-center gap-3 mt-2">
          <button
            type="button"
            class="btn-primary px-5 py-2.5 rounded-xl text-sm cursor-pointer"
            onclick={() => {
              uiAudio.playClick();
              onSyncSteam();
            }}
          >
            {t(lang, "syncSteam")}
          </button>
          <button
            type="button"
            class="glass-pill px-5 py-2.5 rounded-xl text-sm cursor-pointer"
            onclick={() => {
              uiAudio.playClick();
              onOpenAddModal();
            }}
          >
            {t(lang, "addGame")}
          </button>
        </div>
      </div>
    {:else if activeCollection && !activeSmartCollectionFilter && filteredGames.length === 0 && !libraryState.search.trim()}
      <div class="flex-1 flex flex-col items-center justify-center text-center max-w-md mx-auto py-20 gap-4">
        <div
          class="w-14 h-14 rounded-2xl flex items-center justify-center"
          style="background: rgba(var(--rgb-primary), 0.16); color: var(--accent);"
        >
          <Layers class="w-7 h-7" />
        </div>
        <h2 class="text-lg font-bold"># {activeCollection.name}</h2>
        <p class="text-xs text-[var(--text-secondary)] leading-relaxed">
          {lang === "ru"
            ? "В этой коллекции пока нет игр. Выбери игры через кнопку ниже или кликни ПКМ по любой карточке в библиотеке."
            : "This collection has no games yet. Pick games below or right-click any game card in your library."}
        </p>
        <button
          type="button"
          class="btn-primary px-5 py-2.5 rounded-xl text-xs flex items-center gap-2 cursor-pointer"
          onclick={() => {
            uiAudio.playClick();
            pickerSearch = "";
            showPickerModal = true;
          }}
        >
          <FolderPlus class="w-4 h-4" />
          <span>{lang === "ru" ? "Выбрать игры" : "Pick Games"}</span>
        </button>
      </div>
    {:else}
      <!-- Pinned & Recent Shelf -->
      {#if pinnedAndRecent.length > 0}
        <section class="flex flex-col gap-3.5 pt-1">
          <h2 class="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
            {t(lang, "pinnedAndRecent")}
          </h2>
          <div class="flex gap-5 overflow-x-auto pb-2 {gravityActive ? 'opacity-0 pointer-events-none' : ''}">
            {#each pinnedAndRecent as game, idx (game.id)}
              <PosterCard
                {game}
                {lang}
                compact
                staggerIndex={idx}
                isRunning={runningGameIds.has(game.id)}
                newPatchTitle={pinnedPatches[game.id]?.newsTitle ?? null}
                onOpen={onOpenGame}
                onQuickPlay={onQuickPlay}
                onHoverGame={handlePosterHover}
                onLeaveGame={handlePosterLeave}
                onContextMenu={openCardContextMenu}
              />
            {/each}
          </div>
        </section>
      {/if}

      <!-- Ultrawide-safe Virtualized Poster Grid -->
      <section bind:this={gridSectionEl} class="flex flex-col gap-4">
        <div class="flex items-center justify-between">
          <h2 class="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)] flex items-center gap-1.5">
            {#if activeCollection}
              {#if activeCollection.filterJson}
                <Zap class="w-3.5 h-3.5 text-[var(--accent)]" />
              {:else}
                <span>#</span>
              {/if}
              <span>{activeCollection.name}</span>
            {:else}
              <span>{t(lang, "allLibrary")}</span>
            {/if}
            <span class="ml-1 text-xs opacity-60">({filteredGames.length})</span>
          </h2>
        </div>

        <div
          class="grid gap-5 {gravityActive ? 'opacity-0 pointer-events-none' : ''}"
          style="{virtualGrid.gridStyle} padding-top: {virtualGrid.topPad}px; padding-bottom: {virtualGrid.bottomPad}px;"
        >
          {#each virtualGrid.items as game, idx (game.id)}
            <PosterCard
              {game}
              {lang}
              staggerIndex={virtualGrid.baseIdx + idx}
              isRunning={runningGameIds.has(game.id)}
              newPatchTitle={pinnedPatches[game.id]?.newsTitle ?? null}
              onOpen={onOpenGame}
              onQuickPlay={onQuickPlay}
              onHoverGame={handlePosterHover}
              onLeaveGame={handlePosterLeave}
              onContextMenu={openCardContextMenu}
            />
          {/each}
        </div>
      </section>
    {/if}
  </div>

  <!-- Custom Right-Click Context Menu for Game Cards -->
  {#if ctxMenu && ctxGame}
    <div
      bind:this={ctxMenuEl}
      class="dropdown-enter fixed z-[65] w-[264px] rounded-2xl p-2 shadow-2xl border flex flex-col gap-1 text-xs select-none"
      style="left: {ctxMenu.x}px; top: {ctxMenu.y}px; transform-origin: top left; background: rgba(var(--rgb-surface-container), 0.97); border-color: rgba(var(--rgb-outline), 0.45); backdrop-filter: blur(16px);"
    >
      <div class="px-2.5 py-1.5 text-[11px] font-bold text-white/90 truncate border-b border-white/10 mb-0.5">
        {ctxGame.title}
      </div>

      {#if ctxGame.targets.some((t) => t.isInstalled)}
        <button
          type="button"
          class="w-full text-left px-2.5 py-2 rounded-xl hover:bg-white/10 flex items-center gap-2.5 font-semibold text-[var(--accent)] cursor-pointer transition-colors"
          onclick={() => {
            uiAudio.playLaunch();
            const g = ctxGame;
            ctxMenu = null;
            onQuickPlay(g);
          }}
        >
          <Play class="w-3.5 h-3.5 fill-current" />
          <span>{t(lang, "play")}</span>
        </button>
      {/if}

      <button
        type="button"
        class="w-full text-left px-2.5 py-2 rounded-xl hover:bg-white/10 flex items-center gap-2.5 cursor-pointer transition-colors"
        onclick={() => {
          uiAudio.playClick();
          const g = ctxGame;
          ctxMenu = null;
          onOpenGame(g);
        }}
      >
        <ExternalLink class="w-3.5 h-3.5 text-[var(--text-secondary)]" />
        <span>{lang === "ru" ? "Открыть страницу игры" : "Open Game Page"}</span>
      </button>

      <button
        type="button"
        class="w-full text-left px-2.5 py-2 rounded-xl hover:bg-white/10 flex items-center gap-2.5 cursor-pointer transition-colors"
        onclick={async () => {
          uiAudio.playClick();
          const gid = ctxGame.id;
          ctxMenu = null;
          await onTogglePin(gid);
        }}
      >
        <Pin class="w-3.5 h-3.5 {ctxGame.isPinned ? 'text-[var(--accent)]' : 'text-[var(--text-secondary)]'}" />
        <span>{ctxGame.isPinned ? t(lang, "unpin") : t(lang, "pin")}</span>
      </button>

      <button
        type="button"
        class="w-full text-left px-2.5 py-2 rounded-xl hover:bg-white/10 flex items-center gap-2.5 cursor-pointer transition-colors"
        onclick={() => {
          uiAudio.playClick();
          const g = ctxGame;
          ctxMenu = null;
          onOpenArtModal(g);
        }}
      >
        <Image class="w-3.5 h-3.5 text-[var(--text-secondary)]" />
        <span>{t(lang, "customizeArt")}</span>
      </button>

      <!-- Manual Collections Section inside Context Menu -->
      <div class="my-1 pt-1.5 border-t border-white/10 flex flex-col gap-1">
        <div class="px-2.5 text-[10px] uppercase tracking-wider font-semibold text-[var(--text-secondary)] flex items-center gap-1.5">
          <Layers class="w-3 h-3" />
          <span>{lang === "ru" ? "Добавить в коллекцию" : "Add to Collection"}</span>
        </div>

        {#if manualCollections.length > 0}
          <div class="max-h-36 overflow-y-auto flex flex-col gap-0.5 pr-0.5">
            {#each manualCollections as col (col.id)}
              <button
                type="button"
                class="w-full text-left px-2.5 py-1.5 rounded-xl hover:bg-white/10 flex items-center justify-between gap-2 cursor-pointer transition-colors"
                style={ctxGame.collections.includes(col.id)
                  ? "color: var(--text-primary);"
                  : "color: var(--text-secondary);"}
                onclick={async () => {
                  uiAudio.playClick();
                  await onToggleGameCollection(ctxGame.id, col.id);
                }}
              >
                <span class="truncate"># {col.name}</span>
                {#if ctxGame.collections.includes(col.id)}
                  <Check class="w-3.5 h-3.5 text-[var(--accent)] shrink-0" />
                {/if}
              </button>
            {/each}
          </div>
        {/if}

        <form
          class="px-1.5 pt-1 flex items-center gap-1.5"
          onsubmit={async (e) => {
            e.preventDefault();
            const name = ctxQuickColName.trim();
            if (!name || !ctxGame) return;
            uiAudio.playSuccess();
            const newColId = await onCreateManualCollection(name);
            await onToggleGameCollection(ctxGame.id, newColId);
            ctxQuickColName = "";
          }}
        >
          <input
            type="text"
            bind:value={ctxQuickColName}
            placeholder={lang === "ru" ? "+ Новая коллекция..." : "+ New collection..."}
            class="flex-1 min-w-0 px-2.5 py-1.5 rounded-lg bg-black/35 border border-white/10 focus:outline-none focus:border-[var(--accent)] text-[11px]"
          />
          <button
            type="submit"
            disabled={!ctxQuickColName.trim()}
            class="glass-pill p-1.5 rounded-lg cursor-pointer disabled:opacity-40"
          >
            <Plus class="w-3 h-3 text-[var(--accent)]" />
          </button>
        </form>
      </div>

      <div class="pt-1 border-t border-white/10 flex flex-col gap-0.5">
        <button
          type="button"
          class="w-full text-left px-2.5 py-2 rounded-xl hover:bg-white/10 flex items-center gap-2.5 cursor-pointer transition-colors"
          onclick={async () => {
            uiAudio.playClick();
            const gid = ctxGame.id;
            ctxMenu = null;
            await onToggleHide(gid);
          }}
        >
          {#if ctxGame.isHidden}
            <Eye class="w-3.5 h-3.5 text-[var(--text-secondary)]" />
            <span>{t(lang, "unhide")}</span>
          {:else}
            <EyeOff class="w-3.5 h-3.5 text-[var(--text-secondary)]" />
            <span>{t(lang, "hide")}</span>
          {/if}
        </button>

        <button
          type="button"
          class="w-full text-left px-2.5 py-2 rounded-xl hover:bg-red-500/20 text-red-300 flex items-center gap-2.5 cursor-pointer transition-colors"
          onclick={() => {
            uiAudio.playClick();
            pendingDeleteGame = ctxGame;
            ctxMenu = null;
          }}
        >
          <Trash2 class="w-3.5 h-3.5" />
          <span>{t(lang, "deleteGame")}</span>
        </button>
      </div>
    </div>
  {/if}

  <!-- Confirm Delete Game Modal (from context menu) -->
  {#if pendingDeleteGame}
    <div
      class="modal-backdrop-enter fixed inset-0 z-[70] bg-black/70 backdrop-blur-sm flex items-center justify-center p-4"
      role="dialog"
      aria-modal="true"
    >
      <div class="modal-card-enter glass-panel-strong w-full max-w-sm rounded-3xl p-6 flex flex-col gap-4 shadow-2xl">
        <div class="flex items-center gap-2.5 text-sm font-bold text-red-300">
          <Trash2 class="w-4 h-4 shrink-0" />
          <span>{t(lang, "deleteGame")}?</span>
        </div>
        <p class="text-xs text-[var(--text-secondary)] leading-relaxed">
          {lang === "ru"
            ? `Убрать «${pendingDeleteGame.title}» из библиотеки лаунчера? Файлы игры на диске затронуты не будут.`
            : `Remove "${pendingDeleteGame.title}" from the launcher library? Game files on disk will not be deleted.`}
        </p>
        <div class="flex justify-end gap-2.5 pt-2 border-t border-white/10 text-xs">
          <button
            type="button"
            class="glass-pill px-4 py-2 rounded-xl cursor-pointer"
            onclick={() => {
              uiAudio.playBack();
              pendingDeleteGame = null;
            }}
          >
            {t(lang, "cancel")}
          </button>
          <button
            type="button"
            class="px-4 py-2 rounded-xl font-semibold bg-red-500/85 hover:bg-red-500 text-white transition-colors cursor-pointer"
            onclick={async () => {
              if (!pendingDeleteGame) return;
              uiAudio.playClick();
              const gid = pendingDeleteGame.id;
              pendingDeleteGame = null;
              await onDeleteGame(gid);
            }}
          >
            {lang === "ru" ? "Удалить" : "Remove"}
          </button>
        </div>
      </div>
    </div>
  {/if}

  <!-- Bulk Game Picker Modal for Manual Collections -->
  {#if showPickerModal && activeCollection && !activeSmartCollectionFilter}
    <div
      class="modal-backdrop-enter fixed inset-0 z-[70] bg-black/75 backdrop-blur-sm flex items-center justify-center p-4"
      role="dialog"
      aria-modal="true"
    >
      <div class="modal-card-enter glass-panel-strong w-full max-w-lg max-h-[80vh] rounded-3xl p-6 flex flex-col gap-4 shadow-2xl">
        <div class="flex items-center justify-between">
          <div class="flex items-center gap-2 text-sm font-bold">
            <FolderPlus class="w-4 h-4 text-[var(--accent)]" />
            <span># {activeCollection.name}</span>
          </div>
          <button
            type="button"
            class="p-1.5 rounded-xl hover:bg-white/10 cursor-pointer"
            onclick={() => (showPickerModal = false)}
          >
            <X class="w-4 h-4" />
          </button>
        </div>

        <div class="relative">
          <Search class="w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2 text-[var(--text-secondary)]" />
          <input
            type="text"
            bind:value={pickerSearch}
            placeholder={lang === "ru" ? "Найти игру..." : "Filter games..."}
            class="w-full pl-9 pr-3 py-2 rounded-xl text-xs bg-black/35 border border-white/10 focus:outline-none focus:border-[var(--accent)]"
          />
        </div>

        <div class="flex-1 overflow-y-auto flex flex-col gap-1 pr-1 min-h-[200px]">
          {#each pickerGames as g (g.id)}
            <button
              type="button"
              class="w-full text-left px-3 py-2.5 rounded-xl border transition-colors flex items-center justify-between gap-3 text-xs cursor-pointer"
              style={g.collections.includes(activeCollection.id)
                ? "background: rgba(var(--rgb-primary), 0.18); border-color: rgba(var(--rgb-primary), 0.45); color: var(--text-primary);"
                : "background: rgba(0, 0, 0, 0.22); border-color: rgba(255, 255, 255, 0.06); color: var(--text-secondary);"}
              onclick={async () => {
                uiAudio.playClick();
                await onToggleGameCollection(g.id, activeCollection.id);
              }}
            >
              <span class="truncate font-medium">{g.title}</span>
              <span
                class="w-5 h-5 rounded-lg flex items-center justify-center shrink-0 border"
                style={g.collections.includes(activeCollection.id)
                  ? "background: rgb(var(--rgb-primary)); border-color: rgb(var(--rgb-primary)); color: var(--accent-fg);"
                  : "border-color: rgba(255, 255, 255, 0.2);"}
              >
                {#if g.collections.includes(activeCollection.id)}
                  <Check class="w-3.5 h-3.5" />
                {/if}
              </span>
            </button>
          {/each}
        </div>

        <div class="flex justify-end pt-2 border-t border-white/10">
          <button
            type="button"
            class="btn-primary px-5 py-2 rounded-xl text-xs cursor-pointer"
            onclick={() => {
              uiAudio.playClick();
              showPickerModal = false;
            }}
          >
            {lang === "ru" ? "Готово" : "Done"}
          </button>
        </div>
      </div>
    </div>
  {/if}

  <!-- Seamless Konami Code 2D Gravity Overlay -->
  {#if gravityActive}
    <div
      bind:this={arenaEl}
      class="absolute inset-0 z-40 overflow-hidden pointer-events-none select-none"
    >
      <div class="pointer-events-auto absolute top-5 left-1/2 -translate-x-1/2 z-50 glass-panel-strong px-5 py-2.5 rounded-2xl flex items-center gap-4 text-xs shadow-2xl border border-[var(--accent)]/50">
        <span class="font-bold text-[var(--accent)]">KONAMI GRAVITY MODE</span>
        <span class="text-[var(--text-secondary)]">
          {lang === "ru" ? "Хватай и швыряй постеры мышкой!" : "Grab & fling posters with your mouse!"}
        </span>
        <button
          type="button"
          class="btn-primary px-3.5 py-1.5 rounded-xl flex items-center gap-1.5 cursor-pointer"
          onclick={stopGravityMode}
        >
          <RotateCcw class="w-3.5 h-3.5" />
          <span>{lang === "ru" ? "Сбросить (Esc)" : "Reset (Esc)"}</span>
        </button>
      </div>

      {#each physCards as card, idx (card.key)}
        <div
          role="presentation"
          class="pointer-events-auto absolute rounded-2xl overflow-hidden border border-white/25 shadow-2xl cursor-grab active:cursor-grabbing bg-black/70"
          style="width: {card.w}px; height: {card.h}px; left: 0; top: 0; transform: translate3d({card.x}px, {card.y}px, 0) rotate({card.angle}deg); will-change: transform;"
          onpointerdown={(e) => {
            if (!arenaEl) return;
            const rect = arenaEl.getBoundingClientRect();
            const px = e.clientX - rect.left;
            const py = e.clientY - rect.top;
            dragIdx = idx;
            dragOffsetX = px - card.x;
            dragOffsetY = py - card.y;
            lastPointerX = px;
            lastPointerY = py;
            card.vx = 0;
            card.vy = 0;
          }}
        >
          {#if card.coverSrc}
            <img src={card.coverSrc} alt={card.game.title} draggable="false" class="w-full h-full object-cover pointer-events-none" />
          {:else}
            <div class="w-full h-full flex items-center justify-center p-3 text-center text-xs font-bold">
              {card.game.title}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}

  {#if showRouletteModal}
    <GameRouletteModal
      {games}
      currentFilteredGames={filteredGames}
      {lang}
      onClose={() => (showRouletteModal = false)}
      onPlayGame={(g) => onQuickPlay(g)}
      onOpenGame={(g) => onOpenGame(g)}
    />
  {/if}
</div>
