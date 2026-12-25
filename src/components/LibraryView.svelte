<script lang="ts">
  import { EyeOff, Filter, Plus, RotateCcw, Search, Sparkles, Wand2 } from "lucide-svelte";
  import { onDestroy } from "svelte";
  import { resolveMediaSrc } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import { t, type Lang } from "../lib/i18n";
  import { smoothScroll } from "../lib/smoothScroll";
  import {
    extractDominantRgb,
    hashTitleToAmbientRgb,
    setDynamicAmbientColor,
  } from "../lib/theme";
  import type { BulkArtProgress, Collection, Game } from "../lib/types";
  import GlassSelect from "./GlassSelect.svelte";
  import PosterCard from "./PosterCard.svelte";

  let {
    games,
    collections,
    selectedCollectionId,
    runningGameIds,
    lang,
    dynamicAmbientEnabled = true,
    bulkArtBusy = false,
    bulkArtProgress = null,
    onOpenGame,
    onQuickPlay,
    onOpenAddModal,
    onSyncSteam,
    onBulkFetchArt,
  }: {
    games: Game[];
    collections: Collection[];
    selectedCollectionId: string | null;
    runningGameIds: Set<string>;
    lang: Lang;
    dynamicAmbientEnabled?: boolean;
    bulkArtBusy?: boolean;
    bulkArtProgress?: BulkArtProgress | null;
    onOpenGame: (g: Game) => void;
    onQuickPlay: (g: Game) => void;
    onOpenAddModal: () => void;
    onSyncSteam: () => void;
    onBulkFetchArt: () => void;
  } = $props();

  let search = $state("");
  let installedOnly = $state(true);
  let showHidden = $state(false);
  let smartFilter = $state<
    "all" | "steam" | "local" | "merged" | "unplayed30" | "nearPlatinum" | "heavy" | "onlineFix"
  >("all");
  let sortBy = $state<"lastPlayed" | "title" | "playtime" | "size">("lastPlayed");

  let ambientTimer: number | null = null;

  function handlePosterHover(g: Game, img: HTMLImageElement | null) {
    if (!dynamicAmbientEnabled) return;
    if (ambientTimer !== null) clearTimeout(ambientTimer);
    ambientTimer = window.setTimeout(() => {
      const rgb =
        (img ? extractDominantRgb(img, g.id) : null) ?? hashTitleToAmbientRgb(g.title);
      setDynamicAmbientColor(rgb);
    }, 360);
  }

  function handlePosterLeave() {
    if (ambientTimer !== null) {
      clearTimeout(ambientTimer);
      ambientTimer = null;
    }
    ambientTimer = window.setTimeout(() => {
      setDynamicAmbientColor(null);
    }, 450);
  }

  onDestroy(() => {
    if (ambientTimer !== null) clearTimeout(ambientTimer);
    setDynamicAmbientColor(null);
  });
  let cardSize = $state<"S" | "M" | "L">(
    (typeof localStorage !== "undefined" &&
      (localStorage.getItem("nopox_card_size") as "S" | "M" | "L" | null)) ||
      "M"
  );

  const cardWidthStyle = $derived.by(() => {
    if (cardSize === "S") return "grid-template-columns: repeat(auto-fill, minmax(145px, 165px));";
    if (cardSize === "L") return "grid-template-columns: repeat(auto-fill, minmax(215px, 245px));";
    return "grid-template-columns: repeat(auto-fill, minmax(175px, 200px));";
  });

  const sortOptions = $derived([
    { value: "lastPlayed", label: t(lang, "sortLastPlayed") },
    { value: "title", label: t(lang, "sortTitle") },
    { value: "playtime", label: t(lang, "sortPlaytime") },
    { value: "size", label: t(lang, "sortSize") },
  ]);

  const activeCollection = $derived(
    selectedCollectionId ? collections.find((c) => c.id === selectedCollectionId) ?? null : null
  );

  function getDiskSize(g: Game): number {
    return g.targets.reduce((acc, tgt) => Math.max(acc, tgt.diskSizeBytes ?? 0), 0);
  }

  function matchesSmartFilter(g: Game, filter: typeof smartFilter): boolean {
    if (filter === "all") return true;
    if (filter === "steam") return g.targets.some((t) => t.runnerType === "steam");
    if (filter === "local") return g.targets.some((t) => t.runnerType !== "steam");
    if (filter === "merged") return g.targets.length >= 2;
    if (filter === "unplayed30") {
      const cutoff = Math.floor(Date.now() / 1000) - 30 * 86400;
      return !g.lastPlayedAt || g.lastPlayedAt < cutoff;
    }
    if (filter === "nearPlatinum") {
      return (
        g.achievementTotal > 0 &&
        g.achievementUnlocked < g.achievementTotal &&
        g.achievementUnlocked / g.achievementTotal >= 0.8
      );
    }
    if (filter === "heavy") {
      return getDiskSize(g) >= 50 * 1024 * 1024 * 1024;
    }
    if (filter === "onlineFix") {
      const hasOverride = g.targets.some((tgt) =>
        Object.keys(tgt.dllOverrides ?? {}).some((k) =>
          k.toLowerCase().includes("onlinefix")
        )
      );
      const hasTagOrGenre = [...g.tags, ...(g.genres ?? [])].some((x) => {
        const low = x.toLowerCase();
        return (
          low.includes("online") ||
          low.includes("multiplayer") ||
          low.includes("co-op") ||
          low.includes("кооп") ||
          low.includes("мультиплеер") ||
          low.includes("сетев")
        );
      });
      return hasOverride || hasTagOrGenre;
    }
    return true;
  }

  const baseVisibleGames = $derived.by(() => {
    const q = search.trim().toLowerCase();
    return games.filter((g) => {
      if (showHidden ? !g.isHidden : g.isHidden) return false;
      if (selectedCollectionId && !g.collections.includes(selectedCollectionId)) return false;
      if (installedOnly && !g.targets.some((t) => t.isInstalled)) return false;
      if (q) {
        const titleHit = g.title.toLowerCase().includes(q);
        const tagHit = g.tags.some((tg) => tg.toLowerCase().includes(q));
        const genreHit = (g.genres ?? []).some((gn) => gn.toLowerCase().includes(q));
        if (!titleHit && !tagHit && !genreHit) return false;
      }
      return true;
    });
  });

  const smartFilterItems = $derived(
    [
      { id: "all" as const, label: t(lang, "filterAll") },
      { id: "steam" as const, label: t(lang, "filterSteam") },
      { id: "local" as const, label: t(lang, "filterLocal") },
      { id: "merged" as const, label: t(lang, "filterMerged") },
      {
        id: "unplayed30" as const,
        label: lang === "ru" ? "Не играл > 30д" : "Unplayed > 30d",
      },
      {
        id: "nearPlatinum" as const,
        label: lang === "ru" ? "Почти платина" : "Near Platinum",
      },
      {
        id: "heavy" as const,
        label: lang === "ru" ? "> 50 ГБ" : "> 50 GB",
      },
      {
        id: "onlineFix" as const,
        label: lang === "ru" ? "Онлайн / Online-Fix" : "Online / Co-op",
      },
    ].map((item) => ({
      ...item,
      count:
        item.id === "all"
          ? baseVisibleGames.length
          : baseVisibleGames.filter((g) => matchesSmartFilter(g, item.id)).length,
    }))
  );

  const filteredGames = $derived.by(() => {
    const list = baseVisibleGames.filter((g) => matchesSmartFilter(g, smartFilter));
    return [...list].sort((a, b) => {
      if (sortBy === "title") return a.title.localeCompare(b.title);
      if (sortBy === "playtime") return b.totalPlaytimeSec - a.totalPlaytimeSec;
      if (sortBy === "size") return getDiskSize(b) - getDiskSize(a);
      return (b.lastPlayedAt ?? 0) - (a.lastPlayedAt ?? 0) || a.title.localeCompare(b.title);
    });
  });

  const pinnedAndRecent = $derived.by(() => {
    if (search.trim() || selectedCollectionId || showHidden || smartFilter !== "all") return [];
    const pinned = filteredGames.filter((g) => g.isPinned);
    const recent = filteredGames.filter((g) => !g.isPinned && g.lastPlayedAt && g.lastPlayedAt > 0);
    return [...pinned, ...recent].slice(0, 8);
  });

  function setCardSize(sz: "S" | "M" | "L") {
    uiAudio.playClick();
    cardSize = sz;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("nopox_card_size", sz);
    }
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
  let dragIdx: number | null = null;
  let dragOffsetX = 0;
  let dragOffsetY = 0;
  let lastPointerX = 0;
  let lastPointerY = 0;
  let rafId: number | null = null;
  let libraryRootEl: HTMLDivElement | undefined = $state();
  let arenaEl: HTMLDivElement | undefined = $state();

  function startGravityMode() {
    if (!libraryRootEl) return;
    const rootRect = libraryRootEl.getBoundingClientRect();
    const nodes = Array.from(
      libraryRootEl.querySelectorAll<HTMLElement>("[data-poster-game-id]")
    );
    const byId = new Map(games.map((g) => [g.id, g]));

    const spawned: PhysCard[] = [];
    nodes.forEach((el, idx) => {
      const gid = el.dataset.posterGameId;
      if (!gid) return;
      const game = byId.get(gid);
      if (!game) return;
      const r = el.getBoundingClientRect();
      // Only detach cards that are currently visible inside the viewport
      if (r.bottom < rootRect.top || r.top > rootRect.bottom || r.width < 10) return;
      spawned.push({
        key: `${gid}-${idx}`,
        game,
        coverSrc:
          resolveMediaSrc(game.coverPath) ??
          (game.id === "prism-minecraft" ? "/assets/minecraft-poster.jpg" : null),
        x: r.left - rootRect.left,
        y: r.top - rootRect.top,
        vx: (Math.random() - 0.5) * 110,
        vy: -35 - Math.random() * 65,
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

  function handleWindowKeydown(e: KeyboardEvent) {
    if (gravityActive && e.key === "Escape") {
      stopGravityMode();
      return;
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
  <!-- Spacious GOG-style top bar (draggable for niri/Wayland) -->
  <header
    class="px-8 pt-6 pb-4 flex flex-wrap items-center justify-between gap-4 border-b border-white/10"
  >
    <div class="flex items-center gap-3 flex-1 min-w-[260px] max-w-xl">
      <div class="relative flex-1">
        <Search class="w-4 h-4 absolute left-3.5 top-1/2 -translate-y-1/2 text-[var(--text-secondary)]" />
        <input
          type="text"
          bind:value={search}
          placeholder={t(lang, "searchPlaceholder")}
          class="w-full pl-10 pr-4 py-2.5 rounded-xl text-sm bg-black/25 border border-white/10 focus:outline-none focus:border-[var(--accent)] transition-colors"
        />
      </div>
    </div>

    <div class="flex items-center gap-2.5 flex-wrap">
      <!-- Installed only toggle -->
      <button
        type="button"
        class="glass-pill px-3.5 py-2 rounded-xl text-xs font-medium cursor-pointer"
        style={installedOnly
          ? "background: rgba(var(--rgb-primary), 0.22); border-color: rgba(var(--rgb-primary), 0.5); color: var(--text-primary);"
          : "color: var(--text-secondary);"}
        onclick={() => {
          uiAudio.playClick();
          installedOnly = !installedOnly;
        }}
      >
        {t(lang, "installedOnly")}
      </button>

      <!-- Hidden toggle -->
      <button
        type="button"
        class="glass-pill px-3 py-2 rounded-xl text-xs font-medium flex items-center gap-1.5 cursor-pointer"
        style={showHidden
          ? "background: rgba(var(--rgb-primary), 0.22); border-color: rgba(var(--rgb-primary), 0.5); color: var(--text-primary);"
          : "color: var(--text-secondary);"}
        onclick={() => {
          uiAudio.playClick();
          showHidden = !showHidden;
        }}
      >
        <EyeOff class="w-3.5 h-3.5" />
        {t(lang, "showHidden")}
      </button>

      <!-- Custom Glass Sort Select -->
      <GlassSelect bind:value={sortBy} options={sortOptions} compact />

      <!-- Bulk auto-fetch missing posters, heroes, logos & metadata -->
      <button
        type="button"
        disabled={bulkArtBusy}
        class="glass-pill px-3.5 py-2 rounded-xl text-xs font-medium flex items-center gap-1.5 cursor-pointer disabled:opacity-60"
        title={lang === "ru"
          ? "Подтянуть недостающие обложки, логотипы и метаданные для всей библиотеки"
          : "Auto-fetch missing posters, heroes, logos & metadata for entire library"}
        onmouseenter={() => uiAudio.playHover()}
        onclick={() => {
          uiAudio.playClick();
          onBulkFetchArt();
        }}
      >
        <Wand2 class="w-3.5 h-3.5 text-[var(--accent)] {bulkArtBusy ? 'animate-spin' : ''}" />
        <span>
          {#if bulkArtBusy && bulkArtProgress}
            {bulkArtProgress.current}/{bulkArtProgress.total}
          {:else if bulkArtBusy}
            ...
          {:else}
            {lang === "ru" ? "Одеть библиотеку" : "Auto-Art"}
          {/if}
        </span>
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

  <!-- Smart Filter bar + Poster Size (S / M / L) -->
  <div class="px-8 py-3 flex items-center justify-between gap-4 text-xs">
    <div class="flex items-center gap-1.5 flex-wrap">
      <Filter class="w-3.5 h-3.5 text-[var(--text-secondary)] mr-1" />
      {#each smartFilterItems as f (f.id)}
        {#if f.id === "all" || f.id === "steam" || f.id === "local" || f.count > 0 || smartFilter === f.id}
          <button
            type="button"
            class="px-3 py-1 rounded-lg transition-all duration-300 flex items-center gap-1.5 cursor-pointer"
            style={smartFilter === f.id
              ? "background: rgba(var(--rgb-primary), 0.22); color: var(--text-primary);"
              : "color: var(--text-secondary);"}
            onclick={() => {
              uiAudio.playClick();
              smartFilter = f.id;
            }}
          >
            <span>{f.label}</span>
            {#if f.id !== "all"}
              <span class="text-[10px] opacity-65">{f.count}</span>
            {/if}
          </button>
        {/if}
      {/each}
    </div>

    <!-- Poster scale control -->
    <div class="glass-pill p-0.5 rounded-xl flex items-center gap-0.5">
      {#each ["S", "M", "L"] as sz}
        <button
          type="button"
          class="px-2.5 py-1 rounded-lg text-[11px] font-semibold transition-all cursor-pointer"
          style={cardSize === sz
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
  <div {@attach smoothScroll} class="scroll-gpu flex-1 overflow-y-auto px-8 pb-10 flex flex-col gap-8">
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
                onOpen={onOpenGame}
                onQuickPlay={onQuickPlay}
                onHoverGame={handlePosterHover}
                onLeaveGame={handlePosterLeave}
              />
            {/each}
          </div>
        </section>
      {/if}

      <!-- Ultrawide-safe Responsive Poster Grid -->
      <section class="flex flex-col gap-4">
        <div class="flex items-center justify-between">
          <h2 class="text-xs font-semibold uppercase tracking-wider text-[var(--text-secondary)]">
            {activeCollection ? `# ${activeCollection.name}` : t(lang, "allLibrary")}
            <span class="ml-2 text-xs opacity-60">({filteredGames.length})</span>
          </h2>
        </div>

        <div
          class="grid gap-5 {gravityActive ? 'opacity-0 pointer-events-none' : ''}"
          style={cardWidthStyle}
        >
          {#each filteredGames as game, idx (game.id)}
            <PosterCard
              {game}
              {lang}
              staggerIndex={idx}
              isRunning={runningGameIds.has(game.id)}
              onOpen={onOpenGame}
              onQuickPlay={onQuickPlay}
              onHoverGame={handlePosterHover}
              onLeaveGame={handlePosterLeave}
            />
          {/each}
        </div>
      </section>
    {/if}
  </div>

  <!-- Seamless Konami Code 2D Gravity Overlay (no dark veil, exact poster detachment!) -->
  {#if gravityActive}
    <div
      bind:this={arenaEl}
      class="absolute inset-0 z-40 overflow-hidden pointer-events-none select-none"
    >
      <div class="pointer-events-auto absolute top-5 left-1/2 -translate-x-1/2 z-50 glass-panel-strong px-5 py-2.5 rounded-2xl flex items-center gap-4 text-xs shadow-2xl border border-[var(--accent)]/50">
        <span class="font-bold text-[var(--accent)]">🎮 KONAMI GRAVITY MODE</span>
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
          style="width: {card.w}px; height: {card.h}px; transform: translate3d({card.x}px, {card.y}px, 0) rotate({card.angle}deg);"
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
            uiAudio.playClick();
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
</div>
