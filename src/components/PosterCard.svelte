<script lang="ts">
  import { Layers, Pin, Play, Trophy } from "lucide-svelte";
  import { resolveMediaSrc } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import { formatPlaytime } from "../lib/format";
  import type { Lang } from "../lib/i18n";
  import type { Game } from "../lib/types";

  let {
    game,
    lang,
    isRunning = false,
    newPatchTitle = null,
    compact = false,
    staggerIndex = 0,
    onOpen,
    onQuickPlay,
    onHoverGame,
    onLeaveGame,
    onContextMenu,
  }: {
    game: Game;
    lang: Lang;
    isRunning?: boolean;
    newPatchTitle?: string | null;
    compact?: boolean;
    staggerIndex?: number;
    onOpen: (g: Game) => void;
    onQuickPlay: (g: Game) => void;
    onHoverGame?: (g: Game, rawCoverSource: string | null, img: HTMLImageElement | null) => void;
    onLeaveGame?: () => void;
    onContextMenu?: (e: MouseEvent, g: Game) => void;
  } = $props();

  let imgEl: HTMLImageElement | undefined = $state();
  let coverIdx = $state(0);
  let tiltX = $state(0);
  let tiltY = $state(0);
  let foilX = $state(50);
  let foilY = $state(50);
  let hovering = $state(false);

  const isPrism = $derived(
    game.id === "prism-minecraft" || game.targets.some((t) => t.runnerType === "prism")
  );
  const isPlatinum = $derived(
    game.achievementTotal > 0 && game.achievementUnlocked >= game.achievementTotal
  );

  // Resilient cover candidate chain so classic/uninstalled Steam games never end up blank
  const coverCandidates = $derived.by(() => {
    const list: string[] = [];
    const pushUnique = (u: string | null | undefined) => {
      if (u && !list.includes(u)) list.push(u);
    };
    pushUnique(game.coverPath);
    if (isPrism) {
      pushUnique("/assets/minecraft-poster.jpg");
    }
    const appId = game.steamAppId?.trim();
    if (appId) {
      pushUnique(
        `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${appId}/library_600x900.jpg`
      );
      pushUnique(
        `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${appId}/library_capsule.jpg`
      );
      pushUnique(
        `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${appId}/header.jpg`
      );
    }
    return list;
  });

  $effect(() => {
    // Reset fallback index whenever game or custom cover changes
    void game.id;
    void game.coverPath;
    coverIdx = 0;
  });

  const activeRawCover = $derived(
    coverIdx < coverCandidates.length ? coverCandidates[coverIdx] : null
  );
  const coverSrc = $derived(resolveMediaSrc(activeRawCover));
  const isInstalled = $derived(game.targets.some((t) => t.isInstalled));
  const runnerLabel = $derived(
    game.targets.length > 1
      ? `${game.targets.length}×`
      : isPrism
        ? "Prism"
        : game.targets[0]?.runnerType === "steam"
          ? "Steam"
          : game.targets[0]?.runnerType === "umu"
            ? "Proton"
            : "Linux"
  );

  function handlePointerMove(e: MouseEvent) {
    if (!isPlatinum) return;
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const px = (e.clientX - rect.left) / rect.width;
    const py = (e.clientY - rect.top) / rect.height;
    tiltY = (px - 0.5) * 18;
    tiltX = (0.5 - py) * 18;
    foilX = Math.round(px * 100);
    foilY = Math.round(py * 100);
  }

  function resetTilt() {
    hovering = false;
    tiltX = 0;
    tiltY = 0;
    foilX = 50;
    foilY = 50;
  }
</script>

<div
  role="button"
  tabindex="0"
  data-poster-game-id={game.id}
  class="{staggerIndex < 12 ? 'card-stagger' : ''} group relative rounded-2xl overflow-hidden cursor-pointer border border-white/10 bg-black/35 {isPlatinum
    ? 'holo-card'
    : 'poster-card'} {isRunning ? 'poster-running' : ''} {compact ? 'w-40 shrink-0' : 'w-full'}"
  style="aspect-ratio: 2 / 3;{staggerIndex < 12 ? ` --card-idx: ${staggerIndex};` : ''}{isPlatinum
    ? ` transform: perspective(750px) rotateX(${tiltX}deg) rotateY(${tiltY}deg) scale(${hovering ? 1.03 : 1}); transition: transform ${hovering ? '90ms' : '520ms'} cubic-bezier(0.14, 0.88, 0.22, 1);`
    : ''}"
  onmouseenter={() => {
    hovering = true;
    uiAudio.playHover();
    onHoverGame?.(game, activeRawCover, imgEl ?? null);
  }}
  onmousemove={handlePointerMove}
  onmouseleave={() => {
    resetTilt();
    onLeaveGame?.();
  }}
  onclick={() => {
    uiAudio.playClick();
    onOpen(game);
  }}
  oncontextmenu={(e) => {
    e.preventDefault();
    e.stopPropagation();
    onContextMenu?.(e, game);
  }}
  onkeydown={(e) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      uiAudio.playClick();
      onOpen(game);
    }
  }}
>
  {#if coverSrc}
    <img
      bind:this={imgEl}
      src={coverSrc}
      alt={game.title}
      loading="lazy"
      decoding="async"
      fetchpriority={staggerIndex < 14 ? "high" : "low"}
      onerror={() => {
        if (coverIdx < coverCandidates.length) {
          coverIdx++;
        }
      }}
      class="w-full h-full object-cover {!isInstalled ? 'opacity-65' : ''}"
    />
  {:else}
    <div
      class="w-full h-full flex flex-col items-center justify-center p-4 text-center"
      style={isPrism
        ? "background: radial-gradient(circle at 30% 20%, rgba(52, 211, 153, 0.42), transparent 60%), linear-gradient(155deg, #132c22 0%, #0d161b 100%);"
        : "background: linear-gradient(155deg, rgba(var(--rgb-primary-container), 0.7), rgba(var(--rgb-surface), 0.95));"}
    >
      <span class="text-base font-extrabold tracking-wide leading-snug text-white/95 line-clamp-3">
        {game.title}
      </span>
      {#if isPrism}
        <span class="text-[10px] uppercase tracking-widest text-emerald-300/80 mt-1.5">
          PrismLauncher
        </span>
      {/if}
    </div>
  {/if}

  {#if isPlatinum}
    <!-- Iridescent Holographic Foil Sheen -->
    <div
      class="holo-foil absolute inset-0"
      style="background-position: {foilX}% {foilY}%;"
    ></div>
  {/if}

  <!-- Top badges (no backdrop-blur on cards — keeps 100+ card scrolling silky smooth!) -->
  <div class="absolute top-2.5 left-2.5 right-2.5 flex items-center justify-between pointer-events-none">
    <div class="flex items-center gap-1">
      <span
        class="text-[10px] font-semibold px-2 py-0.5 rounded-md border border-white/15 flex items-center gap-1"
        style="background: rgba(10, 12, 18, 0.82);"
      >
        {#if game.targets.length > 1}
          <Layers class="w-2.5 h-2.5 text-[var(--accent)]" />
        {/if}
        {runnerLabel}
      </span>
      {#if isPlatinum}
        <span
          class="text-[10px] font-extrabold px-2 py-0.5 rounded-md border border-cyan-200/60 text-cyan-100 flex items-center gap-1 shadow-lg"
          style="background: linear-gradient(135deg, rgba(56, 189, 248, 0.72), rgba(192, 132, 252, 0.72));"
        >
          <Trophy class="w-2.5 h-2.5" /> 100%
        </span>
      {/if}
      {#if isRunning}
        <span class="text-[10px] font-extrabold px-2 py-0.5 rounded-md bg-emerald-400/95 text-black flex items-center gap-1 shadow-lg">
          <span class="inline-flex items-end gap-[1.5px] h-2.5">
            <span class="live-eq-bar bg-black"></span>
            <span class="live-eq-bar bg-black"></span>
            <span class="live-eq-bar bg-black"></span>
          </span>
          LIVE
        </span>
      {/if}
      {#if newPatchTitle}
        <span
          class="text-[10px] font-bold px-2 py-0.5 rounded-md bg-amber-400/90 text-black shadow-md"
          title={newPatchTitle}
        >
          {lang === "ru" ? "ПАТЧ" : "PATCH"}
        </span>
      {/if}
    </div>
    {#if game.isPinned}
      <span class="p-1 rounded-md bg-black/78 text-[var(--accent)]">
        <Pin class="w-3 h-3" />
      </span>
    {/if}
  </div>

  <!-- Bottom gradient + hover play button -->
  <div
    class="absolute inset-x-0 bottom-0 p-3 pt-10 bg-gradient-to-t from-black/95 via-black/60 to-transparent flex flex-col gap-1.5"
  >
    <div class="text-xs font-semibold text-white truncate">{game.title}</div>
    <div class="flex items-center justify-between text-[11px] text-white/70">
      <span>{game.totalPlaytimeSec > 0 ? formatPlaytime(game.totalPlaytimeSec, lang) : ""}</span>
      {#if isInstalled}
        <button
          type="button"
          class="opacity-0 group-hover:opacity-100 translate-y-2 group-hover:translate-y-0 transition-all duration-400 ease-out btn-primary w-8 h-8 rounded-full flex items-center justify-center cursor-pointer"
          onclick={(e) => {
            e.stopPropagation();
            uiAudio.playLaunch();
            onQuickPlay(game);
          }}
        >
          <Play class="w-3.5 h-3.5 fill-current ml-0.5" />
        </button>
      {/if}
    </div>
  </div>
</div>
