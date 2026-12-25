<script lang="ts">
  import { Gamepad2, Sparkles } from "lucide-svelte";
  import { onDestroy, onMount } from "svelte";
  import { resolveMediaSrc } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import type { Lang } from "../lib/i18n";
  import type { Game } from "../lib/types";

  let {
    games,
    lang,
    onDismiss,
  }: {
    games: Game[];
    lang: Lang;
    onDismiss: () => void;
  } = $props();

  const CARD_W = 152;
  const CARD_H = 228;
  const NEON_COLORS = [
    "#b497ff",
    "#8ab4f8",
    "#34d399",
    "#fb7185",
    "#fbbf24",
    "#38bdf8",
    "#e879f9",
  ];

  const pool = $derived(games.filter((g) => !g.isHidden));
  let currentGame = $state<Game | null>(null);
  let coverFallbackStage = $state(0);
  let brokenGameIds = new Set<string>();
  let x = $state(120);
  let y = $state(120);
  let colorIdx = $state(0);
  let cornerHits = $state(0);
  let cornerBanner = $state(false);
  let fxCanvas: HTMLCanvasElement | undefined = $state();
  let rafId = 0;

  interface Spark {
    x: number;
    y: number;
    vx: number;
    vy: number;
    life: number;
    maxLife: number;
    color: string;
    size: number;
  }
  const sparks: Spark[] = [];

  function pickRandomGame() {
    if (pool.length === 0) {
      currentGame = null;
      return;
    }
    const usable = pool.filter((g) => !brokenGameIds.has(g.id));
    const localCovers = usable.filter((g) => g.coverPath || g.id === "prism-minecraft");
    const steamCovers = usable.filter((g) => g.steamAppId);
    const candidates =
      localCovers.length > 0 ? localCovers : steamCovers.length > 0 ? steamCovers : pool;
    const withoutSame =
      candidates.length > 1 && currentGame
        ? candidates.filter((g) => g.id !== currentGame!.id)
        : candidates;
    currentGame = withoutSame[Math.floor(Math.random() * withoutSame.length)];
    coverFallbackStage = 0;
  }

  function coverCandidates(g: Game | null): string[] {
    if (!g) return [];
    const list: string[] = [];
    if (g.coverPath) {
      const local = resolveMediaSrc(g.coverPath);
      if (local) list.push(local);
    }
    if (g.id === "prism-minecraft") list.push("/assets/minecraft-poster.jpg");
    if (g.steamAppId) {
      list.push(
        `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${g.steamAppId}/library_600x900.jpg`,
        `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${g.steamAppId}/header.jpg`
      );
    }
    return list;
  }

  function handlePosterError() {
    const candidates = coverCandidates(currentGame);
    if (coverFallbackStage + 1 < candidates.length) {
      coverFallbackStage += 1;
    } else if (currentGame) {
      brokenGameIds.add(currentGame.id);
      const hasOther = pool.some((g) => !brokenGameIds.has(g.id));
      if (hasOther) {
        pickRandomGame();
      } else {
        coverFallbackStage = candidates.length;
      }
    }
  }

  function spawnCornerFireworks(cx: number, cy: number) {
    for (let i = 0; i < 65; i++) {
      const ang = Math.random() * Math.PI * 2;
      const spd = 90 + Math.random() * 340;
      sparks.push({
        x: cx,
        y: cy,
        vx: Math.cos(ang) * spd,
        vy: Math.sin(ang) * spd,
        life: 0,
        maxLife: 0.9 + Math.random() * 0.7,
        color: NEON_COLORS[Math.floor(Math.random() * NEON_COLORS.length)],
        size: 2.5 + Math.random() * 3.5,
      });
    }
    cornerBanner = true;
    setTimeout(() => {
      cornerBanner = false;
    }, 2400);
  }

  onMount(() => {
    pickRandomGame();
    const w0 = window.innerWidth;
    const h0 = window.innerHeight;
    x = Math.max(24, Math.random() * Math.max(40, w0 - CARD_W - 48));
    y = Math.max(24, Math.random() * Math.max(40, h0 - CARD_H - 48));

    let vx = (Math.random() < 0.5 ? 1 : -1) * 195;
    let vy = (Math.random() < 0.5 ? 1 : -1) * 155;
    let lastTs = performance.now();

    const tick = (now: number) => {
      rafId = requestAnimationFrame(tick);
      const dt = Math.min(0.05, (now - lastTs) / 1000);
      lastTs = now;

      const maxX = Math.max(10, window.innerWidth - CARD_W);
      const maxY = Math.max(10, window.innerHeight - CARD_H);

      let nx = x + vx * dt;
      let ny = y + vy * dt;
      let hitX = false;
      let hitY = false;

      if (nx <= 0) {
        nx = 0;
        vx = Math.abs(vx);
        hitX = true;
      } else if (nx >= maxX) {
        nx = maxX;
        vx = -Math.abs(vx);
        hitX = true;
      }

      if (ny <= 0) {
        ny = 0;
        vy = Math.abs(vy);
        hitY = true;
      } else if (ny >= maxY) {
        ny = maxY;
        vy = -Math.abs(vy);
        hitY = true;
      }

      x = nx;
      y = ny;

      if (hitX || hitY) {
        colorIdx = (colorIdx + 1) % NEON_COLORS.length;
        // Perfect or near-perfect corner hit!
        const nearX = nx <= 8 || nx >= maxX - 8;
        const nearY = ny <= 8 || ny >= maxY - 8;
        if (nearX && nearY) {
          cornerHits += 1;
          uiAudio.playAchievement("platinum");
          spawnCornerFireworks(nx <= 8 ? 16 : window.innerWidth - 16, ny <= 8 ? 16 : window.innerHeight - 16);
        }
      }

      // Render fireworks canvas if sparks active
      if (fxCanvas) {
        if (fxCanvas.width !== window.innerWidth || fxCanvas.height !== window.innerHeight) {
          fxCanvas.width = window.innerWidth;
          fxCanvas.height = window.innerHeight;
        }
        const ctx = fxCanvas.getContext("2d");
        if (ctx) {
          ctx.clearRect(0, 0, fxCanvas.width, fxCanvas.height);
          for (let i = sparks.length - 1; i >= 0; i--) {
            const s = sparks[i];
            s.life += dt;
            if (s.life >= s.maxLife) {
              sparks.splice(i, 1);
              continue;
            }
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            s.vy += 260 * dt;
            const alpha = 1 - s.life / s.maxLife;
            ctx.globalAlpha = alpha;
            ctx.fillStyle = s.color;
            ctx.beginPath();
            ctx.arc(s.x, s.y, s.size, 0, Math.PI * 2);
            ctx.fill();
          }
          ctx.globalAlpha = 1;
        }
      }
    };

    rafId = requestAnimationFrame(tick);
  });

  onDestroy(() => {
    cancelAnimationFrame(rafId);
  });

  const rimColor = $derived(NEON_COLORS[colorIdx]);
  const poster = $derived(coverCandidates(currentGame)[coverFallbackStage] ?? null);
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.code === "Space") {
      e.preventDefault();
      pickRandomGame();
      uiAudio.playClick();
    } else {
      onDismiss();
    }
  }}
/>

<div
  class="fixed inset-0 z-[70] bg-black/88 backdrop-blur-md overflow-hidden select-none cursor-pointer"
  role="presentation"
  onclick={onDismiss}
>
  <canvas bind:this={fxCanvas} class="absolute inset-0 pointer-events-none z-20"></canvas>

  <!-- Bouncing Poster -->
  <div
    class="absolute top-0 left-0 rounded-2xl overflow-hidden will-change-transform bg-black/70"
    style="width: {CARD_W}px; height: {CARD_H}px; transform: translate3d({x}px, {y}px, 0); border: 2px solid {rimColor}; box-shadow: 0 0 32px {rimColor}66;"
  >
    {#if poster}
      <img
        src={poster}
        alt={currentGame?.title ?? "DVD"}
        onerror={handlePosterError}
        class="w-full h-full object-cover"
      />
    {:else}
      <div class="w-full h-full flex flex-col items-center justify-center p-4 text-center">
        <Gamepad2 class="w-10 h-10 mb-2" style="color: {rimColor};" />
        <div class="text-xs font-bold">{currentGame?.title ?? "nopoxLauncher"}</div>
      </div>
    {/if}
    <div
      class="absolute inset-x-0 bottom-0 p-2.5 bg-gradient-to-t from-black/95 via-black/60 to-transparent"
    >
      <div class="text-[11px] font-bold truncate text-white">
        {currentGame?.title ?? "nopoxLauncher"}
      </div>
    </div>
  </div>

  <!-- Corner Hit Celebration Toast -->
  {#if cornerBanner}
    <div
      class="fixed top-10 left-1/2 -translate-x-1/2 z-30 glass-panel-strong px-5 py-2.5 rounded-2xl border border-amber-300/60 flex items-center gap-2 text-sm font-extrabold text-amber-200 shadow-2xl"
    >
      <Sparkles class="w-4 h-4 text-amber-300" />
      {lang === "ru" ? "ИДЕАЛЬНОЕ ПОПАДАНИЕ В УГОЛ!" : "PERFECT CORNER HIT!"}
    </div>
  {/if}

  <!-- Subtle HUD -->
  <div
    class="fixed bottom-6 left-1/2 -translate-x-1/2 z-30 glass-pill px-4 py-2 rounded-full text-xs text-white/75 flex items-center gap-4 pointer-events-none"
  >
    <span>
      {lang === "ru" ? "Попаданий в угол:" : "Corner hits:"}
      <strong class="text-white ml-1">{cornerHits}</strong>
    </span>
    <span class="opacity-40">•</span>
    <span>
      {lang === "ru" ? "Пробел — сменить постер • Клик / клавиша — выйти" : "Space — next poster • Click / key — exit"}
    </span>
  </div>
</div>
