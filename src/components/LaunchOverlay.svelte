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
        ? ["Подготовка сборки PrismLauncher...", "Инициализация Java и модов...", "Ожидание окна Minecraft..."]
        : ["Preparing PrismLauncher instance...", "Initializing Java & mods...", "Waiting for Minecraft window..."];
    }
    if (runnerType === "steam") {
      return lang === "ru"
        ? ["Передача запуска в Steam...", "Проверка облачных сохранений...", "Ожидание окна игры..."]
        : ["Handing off launch to Steam...", "Checking cloud saves...", "Waiting for game window..."];
    }
    if (runnerType === "umu") {
      return lang === "ru"
        ? [
            "Подготовка Wine-префикса и Proton...",
            "Применение WINEDLLOVERRIDES и кэша шейдеров...",
            "Ожидание окна игры...",
          ]
        : [
            "Preparing Wine prefix & Proton...",
            "Applying WINEDLLOVERRIDES & shader cache...",
            "Waiting for game window...",
          ];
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
      list.push("Proton / umu");
      if (target?.useWayland) list.push("Wayland");
    } else {
      list.push("Native Linux");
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
    }, 1100);

    unlistenState = await api.onGameState((evt) => {
      if (evt.gameId !== gameId) return;
      if (evt.state === "crashed") {
        status = "error";
        errorMessage =
          lang === "ru"
            ? "Игра завершилась с ошибкой — проверь окно логов"
            : "Game crashed — check the Log Window";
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
  class="w-screen h-screen flex flex-col overflow-hidden select-none rounded-2xl border shadow-2xl {status ===
  'error'
    ? 'border-red-400/55'
    : 'border-white/15'}"
  style="background: rgba(var(--rgb-surface-container), 0.95);"
>
  <!-- Draggable Top Hero Header -->
  <div class="relative h-[132px] overflow-hidden shrink-0" data-tauri-drag-region>
    {#if heroSrc}
      <img
        src={heroSrc}
        alt={title}
        onerror={() => (heroFailed = true)}
        class="w-full h-full object-cover scale-105 opacity-75 pointer-events-none"
      />
    {:else}
      <div
        class="w-full h-full pointer-events-none"
        style="background: radial-gradient(circle at 30% 20%, rgba(var(--rgb-primary), 0.45), rgba(var(--rgb-surface-dim), 0.96) 75%);"
      ></div>
    {/if}
    <div
      class="absolute inset-0 pointer-events-none"
      style="background: linear-gradient(180deg, rgba(10,12,18,0.22) 0%, rgba(16,18,26,0.97) 100%);"
    ></div>

    <button
      type="button"
      class="absolute top-3 right-3 p-1.5 rounded-xl bg-black/45 hover:bg-black/75 text-white/80 hover:text-white cursor-pointer z-10"
      title={lang === "ru" ? "Скрыть" : "Hide"}
      onclick={closeWindow}
    >
      <X class="w-4 h-4" />
    </button>

    <!-- Poster + Logo / Title -->
    <div class="absolute bottom-3 left-4 right-4 flex items-end gap-3.5 pointer-events-none">
      <div
        class="w-16 h-24 rounded-xl overflow-hidden bg-black/60 border border-white/20 shadow-xl shrink-0 flex items-center justify-center"
      >
        {#if coverSrc}
          <img
            src={coverSrc}
            alt={title}
            onerror={() => (coverFailed = true)}
            class="w-full h-full object-cover"
          />
        {:else}
          <Gamepad2 class="w-7 h-7 text-[var(--accent)]" />
        {/if}
      </div>

      <div class="min-w-0 flex-1 pb-0.5">
        {#if logoSrc}
          <img
            src={logoSrc}
            alt={title}
            onerror={() => (logoFailed = true)}
            class="max-h-10 max-w-[260px] object-contain object-left drop-shadow-[0_3px_12px_rgba(0,0,0,0.85)]"
          />
        {:else}
          <h2 class="text-lg font-extrabold truncate leading-tight">{title}</h2>
        {/if}

        {#if subtitle}
          <div class="text-[11px] text-white/80 truncate mt-0.5">{subtitle}</div>
        {/if}

        <div class="flex flex-wrap items-center gap-1.5 mt-1.5">
          {#each techBadges as badge}
            <span
              class="text-[10px] font-semibold px-2 py-0.5 rounded-md bg-black/55 border border-white/15 text-white/85 flex items-center gap-1"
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
      </div>
    </div>
  </div>

  <!-- Body: Status + Progress + Actions -->
  <div class="flex-1 px-4 py-3.5 flex flex-col justify-between gap-2.5">
    <div class="flex items-center gap-3">
      {#if status === "error"}
        <div class="w-8 h-8 rounded-xl bg-red-500/20 border border-red-400/45 text-red-300 flex items-center justify-center shrink-0">
          <AlertTriangle class="w-4 h-4" />
        </div>
      {:else}
        <div
          class="w-8 h-8 rounded-xl flex items-center justify-center shrink-0 border border-white/10"
          style="background: rgba(var(--rgb-primary), 0.16); color: var(--accent);"
        >
          <Loader2 class="w-4 h-4 animate-spin" />
        </div>
      {/if}

      <div class="min-w-0 flex-1">
        <div class="text-xs font-bold {status === 'error' ? 'text-red-300' : 'text-white'}">
          {status === "error"
            ? lang === "ru"
              ? "Ошибка запуска"
              : "Launch Error"
            : lang === "ru"
              ? "Запуск игры..."
              : "Launching..."}
        </div>
        <div class="text-[11px] text-[var(--text-secondary)] truncate mt-0.5">
          {currentStageText}
        </div>
      </div>
    </div>

    <!-- Indeterminate GPU Bar -->
    <div class="w-full h-1.5 rounded-full bg-black/45 overflow-hidden relative">
      {#if status === "error"}
        <div class="h-full w-full bg-red-400/80"></div>
      {:else}
        <div class="launch-indeterminate-bar h-full rounded-full"></div>
      {/if}
    </div>

    <!-- Footer Controls -->
    <div class="flex items-center justify-between gap-2 text-xs">
      <div class="flex items-center gap-1.5">
        {#if runnerType !== "steam" && !isPrism}
          <button
            type="button"
            class="glass-pill px-2.5 py-1 rounded-lg flex items-center gap-1 cursor-pointer text-[11px]"
            onclick={() => {
              uiAudio.playClick();
              api.openLogWindow(gameId).catch(() => {});
            }}
          >
            <Terminal class="w-3 h-3 text-[var(--accent)]" />
            <span>{lang === "ru" ? "Логи" : "Logs"}</span>
          </button>
        {/if}

        {#if status !== "error" && !isPrism}
          <button
            type="button"
            class="glass-pill px-2.5 py-1 rounded-lg text-red-300 hover:bg-red-500/20 flex items-center gap-1 cursor-pointer text-[11px]"
            onclick={() => {
              uiAudio.playClick();
              api.panicKillGame(gameId).catch(() => {});
              closeWindow();
            }}
          >
            <Skull class="w-3 h-3" />
            <span>{lang === "ru" ? "Отменить" : "Cancel"}</span>
          </button>
        {/if}
      </div>

      <button
        type="button"
        class="glass-pill px-3 py-1 rounded-lg font-medium cursor-pointer text-[11px]"
        onclick={closeWindow}
      >
        {status === "error"
          ? lang === "ru"
            ? "Закрыть"
            : "Close"
          : lang === "ru"
            ? "Скрыть"
            : "Hide"}
      </button>
    </div>
  </div>
</div>
