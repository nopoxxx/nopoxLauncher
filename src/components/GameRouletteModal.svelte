<script lang="ts">
  import { Dices, ExternalLink, Gamepad2, Play, RotateCw, Sparkles, X } from "lucide-svelte";
  import { onDestroy } from "svelte";
  import { resolveMediaSrc } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import { formatPlaytime } from "../lib/format";
  import type { Lang } from "../lib/i18n";
  import type { Game } from "../lib/types";

  let {
    games,
    currentFilteredGames,
    lang,
    onClose,
    onPlayGame,
    onOpenGame,
  }: {
    games: Game[];
    currentFilteredGames: Game[];
    lang: Lang;
    onClose: () => void;
    onPlayGame: (g: Game) => void;
    onOpenGame: (g: Game) => void;
  } = $props();

  type PoolMode = "installed" | "all" | "neglected" | "current";
  let poolMode = $state<PoolMode>("installed");

  const pool = $derived.by(() => {
    const visible = games.filter((g) => !g.isHidden);
    if (poolMode === "current") return currentFilteredGames;
    if (poolMode === "installed") {
      return visible.filter((g) => g.targets.some((t) => t.isInstalled));
    }
    if (poolMode === "neglected") {
      const cutoff = Math.floor(Date.now() / 1000) - 30 * 86400;
      return visible.filter(
        (g) => g.targets.some((t) => t.isInstalled) && (!g.lastPlayedAt || g.lastPlayedAt < cutoff)
      );
    }
    return visible;
  });

  const CARD_W = 148;
  const CARD_GAP = 14;
  const STEP = CARD_W + CARD_GAP;
  const REEL_LEN = 46;
  const WINNER_IDX = 38;

  let reel = $state<Game[]>([]);
  let spinning = $state(false);
  let winner = $state<Game | null>(null);
  let translateX = $state(0);
  let activeCenterIdx = $state(-1);
  let viewportEl: HTMLDivElement | undefined = $state();
  let coverFallbackStage = $state<Record<string, number>>({});
  let rafId = 0;

  function coverCandidates(g: Game): string[] {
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

  function coverFor(g: Game): string | null {
    const stage = coverFallbackStage[g.id] ?? 0;
    return coverCandidates(g)[stage] ?? null;
  }

  function handleCoverError(g: Game) {
    const cur = coverFallbackStage[g.id] ?? 0;
    coverFallbackStage = { ...coverFallbackStage, [g.id]: cur + 1 };
  }

  function buildPreviewReel(source: Game[]): Game[] {
    if (source.length === 0) return [];
    const out: Game[] = [];
    for (let i = 0; i < REEL_LEN; i++) {
      out.push(source[Math.floor(Math.random() * source.length)]);
    }
    return out;
  }

  $effect(() => {
    if (!spinning && !winner) {
      reel = buildPreviewReel(pool);
      translateX = 0;
      activeCenterIdx = -1;
    }
  });

  function easeOutQuint(t: number): number {
    return 1 - Math.pow(1 - t, 5);
  }

  function startSpin() {
    if (spinning || pool.length === 0) return;
    cancelAnimationFrame(rafId);

    const items = buildPreviewReel(pool);
    const chosen = pool[Math.floor(Math.random() * pool.length)];
    items[WINNER_IDX] = chosen;
    reel = items;
    winner = null;
    spinning = true;

    const viewW = viewportEl?.clientWidth ?? 720;
    const startOffset = 0;
    // Slight natural random jitter inside the winning card (+/- 34% of card width)
    const jitter = (Math.random() - 0.5) * (CARD_W * 0.68);
    const targetOffset = WINNER_IDX * STEP + CARD_W / 2 - viewW / 2 + jitter;

    const durationMs = 4700;
    const t0 = performance.now();
    let lastTickIdx = -1;

    uiAudio.playClick();

    const frame = (now: number) => {
      const elapsed = now - t0;
      const p = Math.min(1, elapsed / durationMs);
      const eased = easeOutQuint(p);
      const cur = startOffset + (targetOffset - startOffset) * eased;
      translateX = cur;

      const centerWorld = cur + viewW / 2;
      const idx = Math.max(0, Math.min(REEL_LEN - 1, Math.floor(centerWorld / STEP)));
      if (idx !== lastTickIdx) {
        lastTickIdx = idx;
        activeCenterIdx = idx;
        if (p < 0.995) {
          uiAudio.playHover();
        }
      }

      if (p < 1) {
        rafId = requestAnimationFrame(frame);
      } else {
        spinning = false;
        winner = chosen;
        activeCenterIdx = WINNER_IDX;
        uiAudio.playSuccess();
      }
    };

    rafId = requestAnimationFrame(frame);
  }

  onDestroy(() => {
    cancelAnimationFrame(rafId);
  });
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape" && !spinning) {
      uiAudio.playBack();
      onClose();
    }
  }}
/>

<div
  class="modal-backdrop-enter fixed inset-0 z-50 bg-black/75 backdrop-blur-md flex items-center justify-center p-6"
  role="dialog"
  aria-modal="true"
  tabindex="-1"
  onclick={(e) => {
    if (e.target === e.currentTarget && !spinning) {
      uiAudio.playBack();
      onClose();
    }
  }}
  onkeydown={(e) => {
    if (e.key === "Escape" && !spinning) onClose();
  }}
>
  <div
    class="modal-card-enter glass-panel-strong w-full max-w-4xl rounded-3xl border border-white/15 shadow-2xl overflow-hidden flex flex-col"
  >
    <!-- Header -->
    <div class="px-6 py-4 border-b border-white/10 flex items-center justify-between gap-4">
      <div class="flex items-center gap-3">
        <div
          class="w-10 h-10 rounded-2xl flex items-center justify-center border border-white/15"
          style="background: rgba(var(--rgb-primary), 0.18); color: var(--accent);"
        >
          <Dices class="w-5 h-5" />
        </div>
        <div>
          <h2 class="text-base font-extrabold tracking-tight">
            {lang === "ru" ? "Рулетка «Во что поиграть?»" : "What to Play Roulette"}
          </h2>
          <p class="text-xs text-[var(--text-secondary)]">
            {lang === "ru"
              ? `В пуле: ${pool.length} игр — крути и доверься судьбе`
              : `Pool: ${pool.length} games — spin and let fate decide`}
          </p>
        </div>
      </div>

      <button
        type="button"
        disabled={spinning}
        class="p-2 rounded-xl hover:bg-white/10 text-[var(--text-secondary)] hover:text-white cursor-pointer disabled:opacity-40"
        onclick={() => {
          uiAudio.playBack();
          onClose();
        }}
      >
        <X class="w-4 h-4" />
      </button>
    </div>

    <!-- Pool Selector Pills -->
    <div class="px-6 pt-4 pb-2 flex flex-wrap items-center gap-2">
      {#each [
        { id: "installed", label: lang === "ru" ? "Установленные" : "Installed" },
        { id: "neglected", label: lang === "ru" ? "Не играл > 30 дн." : "Unplayed > 30d" },
        { id: "current", label: lang === "ru" ? "Текущий фильтр" : "Current filter" },
        { id: "all", label: lang === "ru" ? "Вся библиотека" : "All games" },
      ] as opt}
        <button
          type="button"
          disabled={spinning}
          class="glass-pill px-3.5 py-1.5 rounded-xl text-xs font-medium cursor-pointer disabled:opacity-45"
          style={poolMode === opt.id
            ? "background: rgba(var(--rgb-primary), 0.24); border-color: rgba(var(--rgb-primary), 0.55); color: var(--text-primary);"
            : "color: var(--text-secondary);"}
          onclick={() => {
            uiAudio.playClick();
            poolMode = opt.id as PoolMode;
            winner = null;
          }}
        >
          {opt.label}
        </button>
      {/each}
    </div>

    <!-- Reel Window -->
    <div class="px-6 py-4">
      {#if pool.length === 0}
        <div
          class="h-[260px] rounded-2xl border border-white/10 bg-black/30 flex flex-col items-center justify-center gap-2 text-sm text-[var(--text-secondary)]"
        >
          <Gamepad2 class="w-8 h-8 opacity-50" />
          <span>
            {lang === "ru"
              ? "В этом фильтре нет игр — выбери другой пул выше"
              : "No games in this pool — pick another filter above"}
          </span>
        </div>
      {:else}
        <div
          bind:this={viewportEl}
          class="relative h-[268px] rounded-2xl border border-white/15 bg-black/45 overflow-hidden select-none"
          style="box-shadow: inset 0 0 40px rgba(0,0,0,0.65);"
        >
          <!-- Side fade vignettes -->
          <div
            class="absolute inset-y-0 left-0 w-24 z-20 pointer-events-none"
            style="background: linear-gradient(90deg, rgba(10,12,18,0.95) 0%, transparent 100%);"
          ></div>
          <div
            class="absolute inset-y-0 right-0 w-24 z-20 pointer-events-none"
            style="background: linear-gradient(270deg, rgba(10,12,18,0.95) 0%, transparent 100%);"
          ></div>

          <!-- Glowing Center Selector Needle -->
          <div
            class="absolute inset-y-0 left-1/2 -translate-x-1/2 z-30 pointer-events-none flex flex-col items-center justify-between"
          >
            <div
              class="w-0 h-0 border-l-[8px] border-r-[8px] border-t-[10px] border-l-transparent border-r-transparent"
              style="border-top-color: rgb(var(--rgb-primary)); filter: drop-shadow(0 0 8px rgba(var(--rgb-primary), 0.9));"
            ></div>
            <div
              class="w-[2px] flex-1"
              style="background: linear-gradient(180deg, rgba(var(--rgb-primary), 0.95), rgba(var(--rgb-secondary), 0.35), rgba(var(--rgb-primary), 0.95)); box-shadow: 0 0 12px rgba(var(--rgb-primary), 0.8);"
            ></div>
            <div
              class="w-0 h-0 border-l-[8px] border-r-[8px] border-b-[10px] border-l-transparent border-r-transparent"
              style="border-bottom-color: rgb(var(--rgb-primary)); filter: drop-shadow(0 0 8px rgba(var(--rgb-primary), 0.9));"
            ></div>
          </div>

          <!-- GPU-accelerated Horizontal Strip -->
          <div
            class="absolute top-1/2 left-0 flex items-center will-change-transform"
            style="gap: {CARD_GAP}px; transform: translate3d({-translateX}px, -50%, 0);"
          >
            {#each reel as item, idx}
              <div
                class="shrink-0 rounded-2xl overflow-hidden border transition-all duration-150 relative bg-black/50"
                style="width: {CARD_W}px; height: 222px; border-color: {!spinning &&
                winner &&
                idx === WINNER_IDX
                  ? 'rgba(var(--rgb-primary), 0.95)'
                  : idx === activeCenterIdx
                    ? 'rgba(255,255,255,0.45)'
                    : 'rgba(255,255,255,0.12)'}; transform: scale({!spinning &&
                winner &&
                idx === WINNER_IDX
                  ? 1.05
                  : 1}); box-shadow: {!spinning && winner && idx === WINNER_IDX
                  ? '0 0 28px rgba(var(--rgb-primary), 0.65)'
                  : 'none'};"
              >
                {#if coverFor(item)}
                  <img
                    src={coverFor(item)}
                    alt={item.title}
                    loading="eager"
                    decoding="async"
                    onerror={() => handleCoverError(item)}
                    class="w-full h-full object-cover"
                  />
                {:else}
                  <div
                    class="w-full h-full flex flex-col items-center justify-center p-3 text-center"
                    style="background: linear-gradient(145deg, rgba(var(--rgb-primary), 0.25), rgba(var(--rgb-surface-dim), 0.95));"
                  >
                    <Gamepad2 class="w-8 h-8 text-[var(--accent)] mb-2 opacity-70" />
                    <span class="text-xs font-bold line-clamp-3">{item.title}</span>
                  </div>
                {/if}
                <div
                  class="absolute inset-x-0 bottom-0 p-2 bg-gradient-to-t from-black/95 via-black/65 to-transparent"
                >
                  <div class="text-[11px] font-bold truncate text-white">{item.title}</div>
                </div>
              </div>
            {/each}
          </div>
        </div>
      {/if}
    </div>

    <!-- Result & Controls -->
    <div class="px-6 pb-6 pt-1 flex flex-wrap items-center justify-between gap-4">
      {#if winner && !spinning}
        <div class="flex items-center gap-3 min-w-0 flex-1">
          <Sparkles class="w-5 h-5 text-[var(--accent)] shrink-0" />
          <div class="min-w-0">
            <div class="text-[11px] uppercase tracking-wider text-[var(--accent)] font-bold">
              {lang === "ru" ? "Выбор сделан!" : "Selected Game!"}
            </div>
            <div class="text-base font-extrabold truncate">{winner.title}</div>
            <div class="text-xs text-[var(--text-secondary)]">
              {winner.totalPlaytimeSec > 0
                ? `${lang === "ru" ? "Наиграно" : "Played"}: ${formatPlaytime(winner.totalPlaytimeSec, lang)}`
                : lang === "ru"
                  ? "Ещё не запускалась — отличный повод начать!"
                  : "Never played yet — great time to start!"}
            </div>
          </div>
        </div>

        <div class="flex items-center gap-2 shrink-0">
          <button
            type="button"
            class="glass-pill px-3.5 py-2.5 rounded-xl text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
            onclick={startSpin}
          >
            <RotateCw class="w-3.5 h-3.5" />
            {lang === "ru" ? "Ещё раз" : "Spin Again"}
          </button>

          <button
            type="button"
            class="glass-pill px-3.5 py-2.5 rounded-xl text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
            onclick={() => {
              const g = winner!;
              uiAudio.playClick();
              onClose();
              onOpenGame(g);
            }}
          >
            <ExternalLink class="w-3.5 h-3.5" />
            {lang === "ru" ? "Страница" : "Details"}
          </button>

          <button
            type="button"
            class="btn-primary px-5 py-2.5 rounded-xl text-xs font-bold flex items-center gap-1.5 cursor-pointer"
            onclick={() => {
              const g = winner!;
              uiAudio.playClick();
              onClose();
              onPlayGame(g);
            }}
          >
            <Play class="w-3.5 h-3.5 fill-current" />
            {lang === "ru" ? "Играть!" : "Play Now!"}
          </button>
        </div>
      {:else}
        <div class="text-xs text-[var(--text-secondary)]">
          {spinning
            ? lang === "ru"
              ? "Крутим барабан..."
              : "Spinning the reel..."
            : lang === "ru"
              ? "Нажми «Крутить», чтобы выбрать случайную игру из пула"
              : "Press Spin to pick a random game from the pool"}
        </div>

        <button
          type="button"
          disabled={spinning || pool.length === 0}
          class="btn-primary px-6 py-2.5 rounded-xl text-sm font-bold flex items-center gap-2 cursor-pointer disabled:opacity-50"
          onclick={startSpin}
        >
          <Dices class="w-4 h-4 {spinning ? 'animate-spin' : ''}" />
          {spinning
            ? lang === "ru"
              ? "Выбираем..."
              : "Spinning..."
            : lang === "ru"
              ? "Крутить рулетку!"
              : "Spin Roulette!"}
        </button>
      {/if}
    </div>
  </div>
</div>
