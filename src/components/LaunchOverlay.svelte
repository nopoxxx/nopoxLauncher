<script lang="ts">
  import {
    AlertTriangle,
    CheckCircle2,
    Gamepad2,
    Loader2,
    Monitor,
    Skull,
    Sparkles,
    Terminal,
    X,
  } from "lucide-svelte";
  import { onDestroy, onMount } from "svelte";
  import { resolveMediaSrc } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import type { Lang } from "../lib/i18n";
  import type { Game, GameLaunchTarget } from "../lib/types";

  let {
    game,
    target = null,
    subtitle = null,
    status = "starting",
    errorMessage = null,
    lang,
    onDismiss,
    onOpenLogs,
    onCancelKill,
  }: {
    game: Game;
    target?: GameLaunchTarget | null;
    subtitle?: string | null;
    status: "starting" | "running" | "error";
    errorMessage?: string | null;
    lang: Lang;
    onDismiss: () => void;
    onOpenLogs?: () => void;
    onCancelKill?: () => void;
  } = $props();

  let stageIndex = $state(0);
  let stageTimer: ReturnType<typeof setInterval> | null = null;
  let coverFailed = $state(false);
  let heroFailed = $state(false);

  const isPrism = $derived(
    game.id === "prism-minecraft" || game.targets.some((t) => t.runnerType === "prism")
  );
  const runnerType = $derived(target?.runnerType ?? game.targets[0]?.runnerType ?? "native");

  const stages = $derived.by(() => {
    if (isPrism) {
      return lang === "ru"
        ? ["Подготовка сборки PrismLauncher...", "Инициализация Java и модов...", "Запуск Minecraft..."]
        : ["Preparing PrismLauncher instance...", "Initializing Java & mods...", "Launching Minecraft..."];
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
            "Запуск исполняемого файла игры...",
          ]
        : [
            "Preparing Wine prefix & Proton...",
            "Applying WINEDLLOVERRIDES & shader cache...",
            "Starting game executable...",
          ];
    }
    return lang === "ru"
      ? ["Подготовка окружения...", "Запуск нативного бинарника...", "Ожидание окна игры..."]
      : ["Preparing environment...", "Starting native binary...", "Waiting for game window..."];
  });

  const currentStageText = $derived.by(() => {
    if (status === "error") {
      return errorMessage || (lang === "ru" ? "Не удалось запустить игру" : "Failed to launch game");
    }
    if (status === "running") {
      return lang === "ru" ? "Игра запущена — приятной игры!" : "Game is running — have fun!";
    }
    return stages[Math.min(stageIndex, stages.length - 1)];
  });

  const heroSrc = $derived.by(() => {
    if (heroFailed) return null;
    if (game.heroPath) return resolveMediaSrc(game.heroPath);
    if (isPrism) return "/assets/minecraft-hero.jpg";
    if (game.steamAppId) {
      return `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${game.steamAppId}/library_hero.jpg`;
    }
    return null;
  });

  const coverSrc = $derived.by(() => {
    if (coverFailed) return null;
    if (game.coverPath) return resolveMediaSrc(game.coverPath);
    if (isPrism) return "/assets/minecraft-poster.jpg";
    if (game.steamAppId) {
      return `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${game.steamAppId}/library_600x900.jpg`;
    }
    return null;
  });

  const logoSrc = $derived.by(() => {
    if (game.logoPath) return resolveMediaSrc(game.logoPath);
    if (isPrism) return "/assets/minecraft-logo.png";
    if (game.steamAppId) {
      return `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${game.steamAppId}/logo.png`;
    }
    return null;
  });

  let logoFailed = $state(false);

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

  onMount(() => {
    stageTimer = setInterval(() => {
      if (status === "starting" && stageIndex < stages.length - 1) {
        stageIndex += 1;
      }
    }, 950);
  });

  onDestroy(() => {
    if (stageTimer) clearInterval(stageTimer);
  });
</script>

<div
  class="modal-backdrop-enter fixed inset-0 z-[85] bg-black/70 backdrop-blur-md flex items-center justify-center p-4"
  role="dialog"
  aria-modal="true"
  tabindex="-1"
  onclick={(e) => {
    if (e.target === e.currentTarget) {
      uiAudio.playBack();
      onDismiss();
    }
  }}
  onkeydown={(e) => {
    if (e.key === "Escape") {
      uiAudio.playBack();
      onDismiss();
    }
  }}
>
  <div
    class="modal-card-enter glass-panel-strong w-full max-w-lg rounded-3xl overflow-hidden shadow-2xl border transition-colors duration-300 {status ===
    'running'
      ? 'border-emerald-400/55'
      : status === 'error'
        ? 'border-red-400/55'
        : 'border-white/15'}"
  >
    <!-- Top Blurred Hero Header -->
    <div class="relative h-36 overflow-hidden">
      {#if heroSrc}
        <img
          src={heroSrc}
          alt={game.title}
          onerror={() => (heroFailed = true)}
          class="w-full h-full object-cover scale-105 opacity-75"
        />
      {:else}
        <div
          class="w-full h-full"
          style="background: radial-gradient(circle at 30% 20%, rgba(var(--rgb-primary), 0.45), rgba(var(--rgb-surface-dim), 0.96) 75%);"
        ></div>
      {/if}
      <div
        class="absolute inset-0"
        style="background: linear-gradient(180deg, rgba(10,12,18,0.22) 0%, rgba(18,20,29,0.96) 100%);"
      ></div>

      <button
        type="button"
        class="absolute top-3.5 right-3.5 p-1.5 rounded-xl bg-black/45 hover:bg-black/70 text-white/80 hover:text-white cursor-pointer"
        title={lang === "ru" ? "Свернуть окно запуска" : "Hide launch overlay"}
        onclick={() => {
          uiAudio.playBack();
          onDismiss();
        }}
      >
        <X class="w-4 h-4" />
      </button>

      <!-- Poster + Logo / Title -->
      <div class="absolute bottom-3 left-5 right-5 flex items-end gap-4">
        <div
          class="w-16 h-24 rounded-xl overflow-hidden bg-black/60 border shadow-xl shrink-0 flex items-center justify-center {status ===
          'running'
            ? 'border-emerald-400/70'
            : 'border-white/20'}"
        >
          {#if coverSrc}
            <img
              src={coverSrc}
              alt={game.title}
              onerror={() => (coverFailed = true)}
              class="w-full h-full object-cover"
            />
          {:else}
            <Gamepad2 class="w-7 h-7 text-[var(--accent)]" />
          {/if}
        </div>

        <div class="min-w-0 flex-1 pb-1">
          {#if logoSrc && !logoFailed}
            <img
              src={logoSrc}
              alt={game.title}
              onerror={() => (logoFailed = true)}
              class="max-h-11 max-w-[260px] object-contain object-left drop-shadow-[0_3px_12px_rgba(0,0,0,0.85)]"
            />
          {:else}
            <h2 class="text-xl font-extrabold truncate leading-tight">{game.title}</h2>
          {/if}

          {#if subtitle}
            <div class="text-xs text-white/80 truncate mt-0.5">{subtitle}</div>
          {/if}

          <div class="flex flex-wrap items-center gap-1.5 mt-2">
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

    <!-- Body: Animated Launch Status + Progress -->
    <div class="p-5 flex flex-col gap-4">
      <div class="flex items-center gap-3">
        {#if status === "running"}
          <div class="w-9 h-9 rounded-xl bg-emerald-500/20 border border-emerald-400/45 text-emerald-300 flex items-center justify-center shrink-0">
            <CheckCircle2 class="w-5 h-5" />
          </div>
        {:else if status === "error"}
          <div class="w-9 h-9 rounded-xl bg-red-500/20 border border-red-400/45 text-red-300 flex items-center justify-center shrink-0">
            <AlertTriangle class="w-5 h-5" />
          </div>
        {:else}
          <div
            class="w-9 h-9 rounded-xl flex items-center justify-center shrink-0 border border-white/10"
            style="background: rgba(var(--rgb-primary), 0.16); color: var(--accent);"
          >
            <Loader2 class="w-5 h-5 animate-spin" />
          </div>
        {/if}

        <div class="min-w-0 flex-1">
          <div
            class="text-xs font-bold {status === 'running'
              ? 'text-emerald-300'
              : status === 'error'
                ? 'text-red-300'
                : 'text-white'}"
          >
            {status === "running"
              ? lang === "ru"
                ? "Запущено"
                : "Running"
              : status === "error"
                ? lang === "ru"
                  ? "Ошибка запуска"
                  : "Launch Error"
                : lang === "ru"
                  ? "Запуск игры..."
                  : "Launching..."}
          </div>
          <div class="text-xs text-[var(--text-secondary)] truncate mt-0.5" title={currentStageText}>
            {currentStageText}
          </div>
        </div>
      </div>

      <!-- Progress Bar -->
      <div class="w-full h-1.5 rounded-full bg-black/45 overflow-hidden relative">
        {#if status === "running"}
          <div class="h-full w-full bg-emerald-400 transition-all duration-300"></div>
        {:else if status === "error"}
          <div class="h-full w-full bg-red-400/80"></div>
        {:else}
          <div class="launch-indeterminate-bar h-full rounded-full"></div>
        {/if}
      </div>

      <!-- Actions -->
      <div class="flex items-center justify-between gap-2 pt-1 text-xs">
        <div class="flex items-center gap-2">
          {#if onOpenLogs && runnerType !== "steam" && !isPrism}
            <button
              type="button"
              class="glass-pill px-3 py-1.5 rounded-xl flex items-center gap-1.5 cursor-pointer"
              onclick={() => {
                uiAudio.playClick();
                onOpenLogs();
              }}
            >
              <Terminal class="w-3.5 h-3.5 text-[var(--accent)]" />
              <span>{lang === "ru" ? "Логи" : "Logs"}</span>
            </button>
          {/if}

          {#if onCancelKill && status !== "error" && !isPrism}
            <button
              type="button"
              class="glass-pill px-3 py-1.5 rounded-xl text-red-300 hover:bg-red-500/20 flex items-center gap-1.5 cursor-pointer"
              onclick={() => {
                uiAudio.playClick();
                onCancelKill();
              }}
            >
              <Skull class="w-3.5 h-3.5" />
              <span>{lang === "ru" ? "Отменить" : "Cancel"}</span>
            </button>
          {/if}
        </div>

        <button
          type="button"
          class="glass-pill px-4 py-1.5 rounded-xl font-medium cursor-pointer"
          onclick={() => {
            uiAudio.playBack();
            onDismiss();
          }}
        >
          {status === "error"
            ? lang === "ru"
              ? "Закрыть"
              : "Close"
            : lang === "ru"
              ? "Свернуть"
              : "Hide"}
        </button>
      </div>
    </div>
  </div>
</div>
