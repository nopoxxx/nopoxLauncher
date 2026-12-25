<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import {
    AlertTriangle,
    Gamepad2,
    Loader2,
    Monitor,
    Skull,
    Sparkles,
    Terminal,
    X,
  } from "lucide-svelte";
  import { onDestroy, onMount } from "svelte";
  import { api, resolveMediaSrc } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import type { Lang } from "../lib/i18n";
  import type { Game } from "../lib/types";

  let {
    gameId,
    fallbackTitle,
    targetId = null,
    subtitle = null,
    lang,
  }: {
    gameId: string;
    fallbackTitle: string;
    targetId?: string | null;
    subtitle?: string | null;
    lang: Lang;
  } = $props();

  let game = $state<Game | null>(null);
  let status = $state<"starting" | "error">("starting");
  let errorMessage = $state<string | null>(null);
  let cancelling = $state(false);
  let stageIndex = $state(0);
  let stageTimer: ReturnType<typeof setInterval> | null = null;
  let unlistenState: (() => void) | null = null;
  let coverFailed = $state(false);
  let heroFailed = $state(false);
  let logoFailed = $state(false);

  const title = $derived(game?.title ?? fallbackTitle);
  const target = $derived.by(() => {
    if (!game) return null;
    if (targetId) {
      const exact = game.targets.find((t) => t.id === targetId);
      if (exact) return exact;
    }
    return game.targets.find((t) => t.id === game!.defaultTargetId) ?? game.targets[0] ?? null;
  });

  const isPrism = $derived(
    gameId === "prism-minecraft" || (game?.targets.some((t) => t.runnerType === "prism") ?? false)
  );
  const runnerType = $derived(target?.runnerType ?? "umu");

  const stages = $derived.by(() => {
    if (isPrism) {
      return lang === "ru"
        ? ["Подготовка сборки Prism...", "Инициализация Java и модов...", "Ожидание окна Minecraft..."]
        : ["Preparing Prism instance...", "Initializing Java & mods...", "Waiting for Minecraft window..."];
    }
    if (runnerType === "steam") {
      return lang === "ru"
        ? ["Передача запуска в Steam...", "Проверка облачных сохранений...", "Ожидание окна игры..."]
        : ["Handing off launch to Steam...", "Checking cloud saves...", "Waiting for game window..."];
    }
    if (runnerType === "umu") {
      return lang === "ru"
        ? ["Подготовка Proton и префикса...", "Загрузка кэша шейдеров...", "Ожидание окна игры..."]
        : ["Preparing Proton & prefix...", "Loading shader cache...", "Waiting for game window..."];
    }
    return lang === "ru"
      ? ["Подготовка окружения...", "Запуск процесса...", "Ожидание окна игры..."]
      : ["Preparing environment...", "Starting process...", "Waiting for game window..."];
  });

  const currentStageText = $derived.by(() => {
    if (status === "error") {
      return errorMessage || (lang === "ru" ? "Игра завершилась с ошибкой" : "Game exited with an error");
    }
    return stages[Math.min(stageIndex, stages.length - 1)];
  });

  const heroSrc = $derived.by(() => {
    if (heroFailed) return null;
    if (game?.heroPath) return resolveMediaSrc(game.heroPath);
    if (isPrism) return "/assets/minecraft-hero.jpg";
    if (game?.steamAppId) {
      return `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${game.steamAppId}/library_hero.jpg`;
    }
    return null;
  });

  const coverSrc = $derived.by(() => {
    if (coverFailed) return null;
    if (game?.coverPath) return resolveMediaSrc(game.coverPath);
    if (isPrism) return "/assets/minecraft-poster.jpg";
    if (game?.steamAppId) {
      return `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${game.steamAppId}/library_600x900.jpg`;
    }
    return null;
  });

  const logoSrc = $derived.by(() => {
    if (logoFailed) return null;
    if (game?.logoPath) return resolveMediaSrc(game.logoPath);
    if (isPrism) return "/assets/minecraft-logo.png";
    if (game?.steamAppId) {
      return `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${game.steamAppId}/logo.png`;
    }
    return null;
  });

  const techBadges = $derived.by(() => {
    const list: string[] = [];
    if (isPrism) {
      list.push("PrismLauncher");
    } else if (runnerType === "steam") {
      list.push("Steam");
    } else if (runnerType === "umu") {
      list.push("Proton");
      if (target?.useWayland) list.push("Wayland");
    } else {
      list.push("Linux");
    }
    if (target?.gamescope?.enabled) list.push("Gamescope");
    if (target?.useGamemode && runnerType !== "steam") list.push("GameMode");
    return list;
  });

  function closeWindow() {
    getCurrentWindow().close();
  }

  onMount(async () => {
    const all = await api.listGames().catch(() => []);
    game = all.find((g) => g.id === gameId) ?? null;

    stageTimer = setInterval(() => {
      if (status === "starting" && stageIndex < stages.length - 1) {
        stageIndex += 1;
      }
    }, 1050);

    unlistenState = await api.onGameState((evt) => {
      if (evt.gameId !== gameId) return;
      if (evt.state === "crashed") {
        status = "error";
        errorMessage =
          lang === "ru"
            ? "Игра завершилась с ошибкой — проверь логи"
            : "Game crashed — check logs";
      } else if (evt.state === "stopped") {
        closeWindow();
      }
    });
  });

  onDestroy(() => {
    if (stageTimer) clearInterval(stageTimer);
    unlistenState?.();
  });
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") closeWindow();
  }}
/>

<div
  class="relative w-screen h-screen overflow-hidden select-none rounded-2xl flex flex-col justify-between border {status ===
  'error'
    ? 'border-red-400/60'
    : 'border-white/15'}"
  style="background: rgb(var(--rgb-surface-dim)); box-shadow: inset 0 1px 0 rgba(255,255,255,0.12);"
>
  <!-- Full-Bleed Animated Artwork Background -->
  {#if heroSrc}
    <img
      src={heroSrc}
      alt={title}
      onerror={() => (heroFailed = true)}
      class="launch-hero-bg absolute inset-0 w-full h-full object-cover opacity-80 pointer-events-none"
    />
  {:else if coverSrc}
    <img
      src={coverSrc}
      alt={title}
      class="launch-hero-bg absolute inset-0 w-full h-full object-cover opacity-45 blur-md scale-110 pointer-events-none"
    />
  {:else}
    <div
      class="absolute inset-0 pointer-events-none"
      style="background: radial-gradient(circle at 20% 20%, rgba(var(--rgb-primary), 0.42), rgba(var(--rgb-surface-dim), 0.98) 72%);"
    ></div>
  {/if}

  <!-- Cinematic Layered Scrim + Ambient Accent Glow -->
  <div
    class="absolute inset-0 pointer-events-none"
    style="background:
      radial-gradient(ellipse 80% 70% at 15% 95%, rgba(var(--rgb-primary), 0.24), transparent 65%),
      linear-gradient(180deg, rgba(8,10,16,0.32) 0%, rgba(10,12,18,0.68) 54%, rgba(10,12,18,0.96) 100%);"
  ></div>

  <!-- Top Row: Runner Pills + Subtle Close Button (Draggable) -->
  <div
    class="relative z-10 flex items-center justify-between px-3.5 pt-3 shrink-0"
    data-tauri-drag-region
  >
    <div class="flex items-center gap-1.5 pointer-events-none">
      <span
        class="inline-flex items-center gap-1.5 text-[10px] font-semibold tracking-wide px-2 py-0.5 rounded-full bg-black/50 backdrop-blur-md border border-white/15 text-white/90"
      >
        <span
          class="w-1.5 h-1.5 rounded-full {status === 'error'
            ? 'bg-red-400'
            : 'animate-pulse'}"
          style={status === "error"
            ? ""
            : "background: rgb(var(--rgb-primary)); box-shadow: 0 0 8px rgba(var(--rgb-primary), 0.9);"}
        ></span>
        {techBadges[0] ?? "Launch"}
      </span>
      {#each techBadges.slice(1) as badge}
        <span
          class="inline-flex items-center gap-1 text-[10px] font-medium px-2 py-0.5 rounded-full bg-black/45 backdrop-blur-md border border-white/10 text-white/80"
        >
          {#if badge === "Gamescope"}
            <Monitor class="w-2.5 h-2.5 text-[var(--accent)]" />
          {:else if badge === "Wayland"}
            <Sparkles class="w-2.5 h-2.5 text-[var(--accent)]" />
          {/if}
          {badge}
        </span>
      {/each}
    </div>

    <button
      type="button"
      class="w-6 h-6 rounded-full bg-black/45 hover:bg-black/75 border border-white/10 text-white/75 hover:text-white flex items-center justify-center transition-colors cursor-pointer"
      title={lang === "ru" ? "Скрыть" : "Hide"}
      onclick={closeWindow}
    >
      <X class="w-3.5 h-3.5" />
    </button>
  </div>

  <!-- Middle Centerpiece: Poster + Logo/Title (Draggable) -->
  <div
    class="relative z-10 flex items-center gap-3.5 px-4 flex-1 min-h-0"
    data-tauri-drag-region
  >
    <div
      class="w-[56px] h-[84px] rounded-xl overflow-hidden bg-black/60 border border-white/20 shadow-[0_10px_28px_rgba(0,0,0,0.72)] shrink-0 flex items-center justify-center pointer-events-none"
    >
      {#if coverSrc}
        <img
          src={coverSrc}
          alt={title}
          onerror={() => (coverFailed = true)}
          class="w-full h-full object-cover"
        />
      {:else}
        <Gamepad2 class="w-6 h-6 text-[var(--accent)]" />
      {/if}
    </div>

    <div class="min-w-0 flex-1 pointer-events-none">
      {#if logoSrc}
        <img
          src={logoSrc}
          alt={title}
          onerror={() => (logoFailed = true)}
          class="max-h-[48px] max-w-[270px] object-contain object-left drop-shadow-[0_4px_16px_rgba(0,0,0,0.92)]"
        />
      {:else}
        <h2
          class="text-xl font-extrabold tracking-tight text-white truncate drop-shadow-[0_2px_10px_rgba(0,0,0,0.85)]"
        >
          {title}
        </h2>
      {/if}

      {#if subtitle}
        <div class="text-[11px] font-medium text-white/75 truncate mt-1">
          {subtitle}
        </div>
      {/if}
    </div>
  </div>

  <!-- Bottom Sleek Frosted Status Bar + Flush Bottom Progress Rail -->
  <div class="relative z-10 shrink-0">
    <div
      class="px-4 py-2.5 flex items-center justify-between gap-2 border-t border-white/10"
      style="background: rgba(10, 12, 18, 0.72); backdrop-filter: blur(12px);"
    >
      <div class="flex items-center gap-2.5 min-w-0 flex-1">
        {#if status === "error"}
          <AlertTriangle class="w-4 h-4 text-red-400 shrink-0" />
        {:else}
          <Loader2
            class="w-4 h-4 animate-spin shrink-0"
            style="color: rgb(var(--rgb-primary));"
          />
        {/if}

        <div class="min-w-0 flex-1 leading-tight">
          <div class="text-[11px] font-semibold {status === 'error' ? 'text-red-300' : 'text-white/95'} truncate">
            {status === "error"
              ? lang === "ru"
                ? "Ошибка запуска"
                : "Launch Error"
              : currentStageText}
          </div>
          {#if status === "error"}
            <div class="text-[10px] text-white/65 truncate mt-0.5">{currentStageText}</div>
          {/if}
        </div>
      </div>

      <div class="flex items-center gap-1.5 shrink-0">
        {#if runnerType !== "steam" && !isPrism}
          <button
            type="button"
            class="px-2 py-1 rounded-lg bg-white/8 hover:bg-white/15 border border-white/10 text-white/85 hover:text-white flex items-center gap-1 text-[11px] font-medium transition-colors cursor-pointer"
            onclick={() => {
              uiAudio.playClick();
              api.openLogWindow(gameId).catch(() => {});
            }}
          >
            <Terminal class="w-3 h-3 text-[var(--accent)]" />
            <span>{lang === "ru" ? "Логи" : "Logs"}</span>
          </button>
        {/if}

        {#if status !== "error"}
          <button
            type="button"
            disabled={cancelling}
            class="px-2 py-1 rounded-lg bg-red-500/12 hover:bg-red-500/25 border border-red-400/25 text-red-200/90 hover:text-red-100 flex items-center gap-1 text-[11px] font-medium transition-colors cursor-pointer disabled:opacity-60"
            onclick={async () => {
              if (cancelling) return;
              cancelling = true;
              uiAudio.playClick();
              await api.panicKillGame(gameId).catch(() => {});
              await api.closeLaunchSplash().catch(() => {});
              closeWindow();
            }}
          >
            <Skull class="w-3 h-3" />
            <span>{cancelling ? (lang === "ru" ? "Отмена..." : "Cancelling...") : lang === "ru" ? "Отмена" : "Cancel"}</span>
          </button>
        {/if}
      </div>
    </div>

    <!-- Flush Bottom Glowing Progress Rail -->
    <div class="w-full h-[3px] bg-white/10 overflow-hidden relative">
      {#if status === "error"}
        <div class="h-full w-full bg-red-400"></div>
      {:else}
        <div class="launch-indeterminate-bar h-full rounded-full"></div>
      {/if}
    </div>
  </div>
</div>
