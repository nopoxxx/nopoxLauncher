<script lang="ts">
  import {
    Award,
    BarChart3,
    ChevronLeft,
    ChevronRight,
    Clock,
    Flame,
    Gamepad2,
    Moon,
    Sparkles,
    Trophy,
    X,
  } from "lucide-svelte";
  import { onMount } from "svelte";
  import { api, resolveMediaSrc } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import { formatPlaytime, formatRelativeDate } from "../lib/format";
  import type { Lang } from "../lib/i18n";
  import { smoothScroll } from "../lib/smoothScroll";
  import type { Game, GlobalStats, PrismInstance } from "../lib/types";

  let {
    games,
    prismInstances,
    lang,
    onOpenGame,
  }: {
    games: Game[];
    prismInstances: PrismInstance[];
    lang: Lang;
    onOpenGame: (gameId: string) => void;
  } = $props();

  let stats = $state<GlobalStats | null>(null);
  let showWrapped = $state(false);
  let wrappedPeriod = $state<"month" | "year">("month");
  let wrappedSlide = $state(0);

  onMount(async () => {
    stats = await api.getGlobalStats();
  });

  const topGames = $derived(
    [...games]
      .filter((g) => !g.isHidden && g.totalPlaytimeSec > 0)
      .sort((a, b) => b.totalPlaytimeSec - a.totalPlaytimeSec)
      .slice(0, 8)
  );
  const maxGamePlaytime = $derived(Math.max(3600, topGames[0]?.totalPlaytimeSec ?? 3600));

  // Build 26-week (182-day) GitHub-style heatmap grid from play sessions
  const heatmapWeeks = $derived.by(() => {
    const dayTotals = new Map<string, number>();
    for (const s of stats?.sessions ?? []) {
      const key = new Date(s.startedAt * 1000).toISOString().slice(0, 10);
      dayTotals.set(key, (dayTotals.get(key) ?? 0) + Math.max(0, s.endedAt - s.startedAt));
    }

    const totalDays = 26 * 7;
    const now = new Date();
    const cells: { key: string; label: string; mins: number; level: number }[] = [];

    for (let i = totalDays - 1; i >= 0; i--) {
      const d = new Date(now.getTime() - i * 86400 * 1000);
      const key = d.toISOString().slice(0, 10);
      const mins = Math.round((dayTotals.get(key) ?? 0) / 60);
      const level = mins === 0 ? 0 : mins < 30 ? 1 : mins < 90 ? 2 : mins < 180 ? 3 : 4;
      cells.push({
        key,
        label: d.toLocaleDateString(lang === "ru" ? "ru-RU" : "en-US", {
          day: "numeric",
          month: "short",
          year: "numeric",
        }),
        mins,
        level,
      });
    }

    const weeks: (typeof cells)[] = [];
    for (let w = 0; w < 26; w++) {
      weeks.push(cells.slice(w * 7, w * 7 + 7));
    }
    return weeks;
  });

  function heatColor(level: number): string {
    if (level === 0) return "rgba(255, 255, 255, 0.06)";
    if (level === 1) return "rgba(var(--rgb-primary), 0.25)";
    if (level === 2) return "rgba(var(--rgb-primary), 0.48)";
    if (level === 3) return "rgba(var(--rgb-primary), 0.74)";
    return "rgb(var(--rgb-primary))";
  }

  // Launcher Wrapped computed insights
  const wrappedData = $derived.by(() => {
    const nowSec = Math.floor(Date.now() / 1000);
    const windowSec = wrappedPeriod === "month" ? 30 * 86400 : 365 * 86400;
    const cutoff = nowSec - windowSec;
    const periodSessions = (stats?.sessions ?? []).filter((s) => s.startedAt >= cutoff);

    const periodSeconds = periodSessions.reduce(
      (acc, s) => acc + Math.max(0, s.endedAt - s.startedAt),
      0
    );

    const byGame = new Map<string, number>();
    const hourBuckets = new Array<number>(24).fill(0);
    for (const s of periodSessions) {
      const dur = Math.max(0, s.endedAt - s.startedAt);
      byGame.set(s.gameId, (byGame.get(s.gameId) ?? 0) + dur);
      const hr = new Date(s.startedAt * 1000).getHours();
      hourBuckets[hr] += dur;
    }

    let topGameId: string | null = null;
    let topGameSec = 0;
    for (const [gid, sec] of byGame.entries()) {
      if (sec > topGameSec) {
        topGameSec = sec;
        topGameId = gid;
      }
    }
    const topGameObj =
      (topGameId ? games.find((g) => g.id === topGameId) : null) ?? topGames[0] ?? null;
    const topGameDisplaySec = topGameSec > 0 ? topGameSec : topGameObj?.totalPlaytimeSec ?? 0;

    let peakHour = 21;
    let peakVal = -1;
    hourBuckets.forEach((v, h) => {
      if (v > peakVal) {
        peakVal = v;
        peakHour = h;
      }
    });

    const isNightOwl = peakHour >= 23 || peakHour <= 4;
    const topPrism = [...prismInstances].sort(
      (a, b) => b.totalTimePlayedSec - a.totalTimePlayedSec
    )[0];

    return {
      periodSeconds: periodSeconds > 0 ? periodSeconds : stats?.totalPlaytimeSec ?? 0,
      sessionsCount: periodSessions.length,
      topGameObj,
      topGameDisplaySec,
      peakHour,
      isNightOwl,
      topPrism,
      achievementsUnlocked: stats?.totalAchievementsUnlocked ?? 0,
      platinumGames: stats?.platinumGames ?? 0,
    };
  });
</script>

<div class="h-full flex flex-col overflow-hidden">
  <header
    class="px-8 pt-6 pb-5 border-b border-white/10 flex flex-wrap items-center justify-between gap-4"
  >
    <div class="flex items-center gap-2.5">
      <BarChart3 class="w-6 h-6 text-[var(--accent)]" />
      <h1 class="text-2xl font-bold">
        {lang === "ru" ? "Статистика и активность" : "Statistics & Activity"}
      </h1>
    </div>

    <button
      type="button"
      class="btn-primary px-5 py-2.5 rounded-2xl text-xs flex items-center gap-2 cursor-pointer"
      onclick={() => {
        uiAudio.playLaunch();
        wrappedSlide = 0;
        showWrapped = true;
      }}
    >
      <Sparkles class="w-4 h-4" />
      <span>Launcher Wrapped</span>
    </button>
  </header>

  <div {@attach smoothScroll} class="scroll-gpu flex-1 overflow-y-auto px-8 py-6">
    <div class="max-w-6xl mx-auto flex flex-col gap-6 pb-10">
      <!-- KPI Row -->
      <div class="grid grid-cols-2 lg:grid-cols-4 gap-4">
        <div class="glass-panel rounded-2xl p-5 flex items-center gap-4">
          <div class="p-3 rounded-xl bg-white/5 text-[var(--accent)]">
            <Clock class="w-5 h-5" />
          </div>
          <div>
            <div class="text-[11px] uppercase tracking-wider text-[var(--text-secondary)]">
              {lang === "ru" ? "Всего наиграно" : "Total Playtime"}
            </div>
            <div class="text-xl font-extrabold">
              {formatPlaytime(stats?.totalPlaytimeSec ?? 0, lang)}
            </div>
          </div>
        </div>

        <div class="glass-panel rounded-2xl p-5 flex items-center gap-4">
          <div class="p-3 rounded-xl bg-white/5 text-[var(--accent)]">
            <Gamepad2 class="w-5 h-5" />
          </div>
          <div>
            <div class="text-[11px] uppercase tracking-wider text-[var(--text-secondary)]">
              {lang === "ru" ? "Игр / Сессий" : "Games / Sessions"}
            </div>
            <div class="text-xl font-extrabold">
              {stats?.totalGames ?? games.length} / {stats?.totalSessions ?? 0}
            </div>
          </div>
        </div>

        <div class="glass-panel rounded-2xl p-5 flex items-center gap-4">
          <div class="p-3 rounded-xl bg-white/5 text-[var(--accent)]">
            <Trophy class="w-5 h-5" />
          </div>
          <div>
            <div class="text-[11px] uppercase tracking-wider text-[var(--text-secondary)]">
              {lang === "ru" ? "Открыто ачивок" : "Achievements"}
            </div>
            <div class="text-xl font-extrabold">
              {stats?.totalAchievementsUnlocked ?? 0}
              {#if (stats?.totalAchievementsPossible ?? 0) > 0}
                <span class="text-xs font-medium text-[var(--text-secondary)]">
                  / {stats?.totalAchievementsPossible}
                </span>
              {/if}
            </div>
          </div>
        </div>

        <div class="glass-panel rounded-2xl p-5 flex items-center gap-4">
          <div class="p-3 rounded-xl bg-cyan-400/15 text-cyan-300">
            <Award class="w-5 h-5" />
          </div>
          <div>
            <div class="text-[11px] uppercase tracking-wider text-[var(--text-secondary)]">
              {lang === "ru" ? "Игр на 100%" : "100% Platinums"}
            </div>
            <div class="text-xl font-extrabold text-cyan-200">{stats?.platinumGames ?? 0}</div>
          </div>
        </div>
      </div>

      <!-- GitHub-style Activity Heatmap -->
      <section class="glass-panel rounded-2xl p-6 flex flex-col gap-4">
        <div class="flex items-center justify-between">
          <h2 class="text-sm font-bold flex items-center gap-2">
            <Flame class="w-4 h-4 text-[var(--accent)]" />
            <span>
              {lang === "ru"
                ? "Календарь игровой активности (последние 6 месяцев)"
                : "Gaming Activity Heatmap (Last 6 Months)"}
            </span>
          </h2>
          <div class="flex items-center gap-1.5 text-[10px] text-[var(--text-secondary)]">
            <span>{lang === "ru" ? "Меньше" : "Less"}</span>
            {#each [0, 1, 2, 3, 4] as lv}
              <span class="w-3 h-3 rounded-[3px]" style="background: {heatColor(lv)};"></span>
            {/each}
            <span>{lang === "ru" ? "Больше" : "More"}</span>
          </div>
        </div>

        <div class="overflow-x-auto pb-1">
          <div class="flex gap-1.5 min-w-max">
            {#each heatmapWeeks as week, wIdx (wIdx)}
              <div class="flex flex-col gap-1.5">
                {#each week as day (day.key)}
                  <div
                    class="w-3.5 h-3.5 rounded-[4px] transition-transform hover:scale-125"
                    style="background: {heatColor(day.level)};"
                    title="{day.label}: {day.mins} {lang === 'ru' ? 'мин' : 'min'}"
                  ></div>
                {/each}
              </div>
            {/each}
          </div>
        </div>
      </section>

      <!-- Top Games + Recent Achievements -->
      <div class="grid grid-cols-1 lg:grid-cols-2 gap-6">
        <!-- Top Games -->
        <section class="glass-panel rounded-2xl p-6 flex flex-col gap-4">
          <h2 class="text-sm font-bold">
            {lang === "ru" ? "Топ игр по времени" : "Top Games by Playtime"}
          </h2>

          {#if topGames.length === 0}
            <div class="text-xs text-[var(--text-secondary)] py-6 text-center">
              {lang === "ru" ? "Пока нет данных о времени игры." : "No playtime data yet."}
            </div>
          {:else}
            <div class="flex flex-col gap-3">
              {#each topGames as g (g.id)}
                <button
                  type="button"
                  class="text-left group flex flex-col gap-1.5 cursor-pointer"
                  onclick={() => {
                    uiAudio.playClick();
                    onOpenGame(g.id);
                  }}
                >
                  <div class="flex items-center justify-between text-xs">
                    <span class="font-semibold group-hover:text-[var(--accent)] transition-colors truncate pr-3">
                      {g.title}
                    </span>
                    <span class="text-[var(--text-secondary)] shrink-0">
                      {formatPlaytime(g.totalPlaytimeSec, lang)}
                    </span>
                  </div>
                  <div class="w-full h-2 rounded-full bg-black/35 overflow-hidden">
                    <div
                      class="h-full rounded-full transition-all duration-500"
                      style="width: {Math.max(4, Math.round((g.totalPlaytimeSec / maxGamePlaytime) * 100))}%; background: linear-gradient(90deg, rgb(var(--rgb-primary)), rgb(var(--rgb-secondary)));"
                    ></div>
                  </div>
                </button>
              {/each}
            </div>
          {/if}
        </section>

        <!-- Recent Achievements Feed -->
        <section class="glass-panel rounded-2xl p-6 flex flex-col gap-4">
          <h2 class="text-sm font-bold flex items-center gap-2">
            <Trophy class="w-4 h-4 text-[var(--accent)]" />
            <span>{lang === "ru" ? "Последние достижения" : "Recent Achievements"}</span>
          </h2>

          {#if !stats || stats.recentAchievements.length === 0}
            <div class="text-xs text-[var(--text-secondary)] py-6 text-center">
              {lang === "ru"
                ? "Открытых достижений пока нет — синхронизируй Steam или открой игру!"
                : "No unlocked achievements yet."}
            </div>
          {:else}
            <div class="flex flex-col gap-2.5 max-h-80 overflow-y-auto pr-1">
              {#each stats.recentAchievements as item (item.gameId + item.apiName)}
                <button
                  type="button"
                  class="text-left p-2.5 rounded-xl bg-black/25 hover:bg-black/40 border border-white/5 flex items-center gap-3 cursor-pointer"
                  onclick={() => {
                    uiAudio.playClick();
                    onOpenGame(item.gameId);
                  }}
                >
                  <div class="w-10 h-10 rounded-xl bg-black/40 overflow-hidden shrink-0 flex items-center justify-center">
                    {#if item.iconUrl}
                      <img src={item.iconUrl} alt={item.displayName} class="w-full h-full object-cover" />
                    {:else}
                      <Trophy class="w-4 h-4 text-[var(--accent)]" />
                    {/if}
                  </div>
                  <div class="min-w-0 flex-1">
                    <div class="text-xs font-bold truncate">{item.displayName}</div>
                    <div class="text-[11px] text-[var(--text-secondary)] truncate">
                      {item.gameTitle} • {formatRelativeDate(item.unlockedAt, lang)}
                    </div>
                  </div>
                  {#if item.globalPercent !== null}
                    <span class="text-[10px] px-2 py-0.5 rounded bg-white/10 text-[var(--text-secondary)]">
                      {item.globalPercent.toFixed(1)}%
                    </span>
                  {/if}
                </button>
              {/each}
            </div>
          {/if}
        </section>
      </div>
    </div>
  </div>
</div>

<!-- LAUNCHER WRAPPED INTERACTIVE SLIDE MODAL -->
{#if showWrapped}
  <div
    class="modal-backdrop-enter fixed inset-0 z-50 bg-black/80 backdrop-blur-md flex items-center justify-center p-6"
    role="dialog"
    aria-modal="true"
  >
    <div
      class="modal-card-enter glass-panel-strong w-full max-w-xl rounded-3xl p-7 flex flex-col justify-between min-h-[430px] shadow-2xl relative overflow-hidden"
      style="background: radial-gradient(circle at 80% 10%, rgba(var(--rgb-primary), 0.3), transparent 55%), radial-gradient(circle at 15% 90%, rgba(var(--rgb-secondary), 0.25), transparent 55%), rgba(var(--rgb-surface-container), 0.96);"
    >
      <!-- Top bar -->
      <div class="flex items-center justify-between">
        <div class="flex items-center gap-2 text-xs">
          <Sparkles class="w-4 h-4 text-[var(--accent)]" />
          <span class="font-bold tracking-wide">Launcher Wrapped</span>
          <div class="glass-pill p-0.5 rounded-lg flex gap-0.5 ml-2">
            <button
              type="button"
              class="px-2 py-0.5 rounded text-[10px] font-semibold cursor-pointer"
              style={wrappedPeriod === "month"
                ? "background: rgba(var(--rgb-primary), 0.35); color: white;"
                : "color: var(--text-secondary);"}
              onclick={() => (wrappedPeriod = "month")}
            >
              {lang === "ru" ? "Месяц" : "Month"}
            </button>
            <button
              type="button"
              class="px-2 py-0.5 rounded text-[10px] font-semibold cursor-pointer"
              style={wrappedPeriod === "year"
                ? "background: rgba(var(--rgb-primary), 0.35); color: white;"
                : "color: var(--text-secondary);"}
              onclick={() => (wrappedPeriod = "year")}
            >
              {lang === "ru" ? "Год" : "Year"}
            </button>
          </div>
        </div>
        <button
          type="button"
          class="p-1.5 rounded-xl hover:bg-white/10 cursor-pointer"
          onclick={() => {
            uiAudio.playBack();
            showWrapped = false;
          }}
        >
          <X class="w-4 h-4" />
        </button>
      </div>

      <!-- Slide Body -->
      <div class="py-8 text-center flex flex-col items-center gap-4">
        {#if wrappedSlide === 0}
          <span class="text-xs uppercase tracking-widest text-[var(--accent)] font-semibold">
            {wrappedPeriod === "month"
              ? lang === "ru"
                ? "Твой игровой месяц"
                : "Your Gaming Month"
              : lang === "ru"
                ? "Твой игровой год"
                : "Your Gaming Year"}
          </span>
          <div class="text-5xl font-black tracking-tight">
            {formatPlaytime(wrappedData.periodSeconds, lang)}
          </div>
          <p class="text-sm text-[var(--text-secondary)] max-w-sm">
            {lang === "ru"
              ? `Записано игровых сессий: ${wrappedData.sessionsCount}. И это только начало!`
              : `Recorded ${wrappedData.sessionsCount} gaming sessions across your Linux library.`}
          </p>
        {:else if wrappedSlide === 1}
          <span class="text-xs uppercase tracking-widest text-[var(--accent)] font-semibold">
            {lang === "ru" ? "Главная игра" : "Most Played Game"}
          </span>
          {#if wrappedData.topGameObj}
            {#if resolveMediaSrc(wrappedData.topGameObj.coverPath)}
              <img
                src={resolveMediaSrc(wrappedData.topGameObj.coverPath)}
                alt={wrappedData.topGameObj.title}
                class="w-28 h-40 object-cover rounded-2xl shadow-2xl border border-white/20"
              />
            {/if}
            <div class="text-2xl font-black">{wrappedData.topGameObj.title}</div>
            <div class="text-sm text-[var(--text-secondary)]">
              {formatPlaytime(wrappedData.topGameDisplaySec, lang)}
            </div>
          {:else}
            <div class="text-lg font-bold text-[var(--text-secondary)]">—</div>
          {/if}
        {:else if wrappedSlide === 2}
          <Moon class="w-12 h-12 text-[var(--accent)]" />
          <span class="text-xs uppercase tracking-widest text-[var(--accent)] font-semibold">
            {lang === "ru" ? "Твой любимый час игры" : "Your Peak Gaming Hour"}
          </span>
          <div class="text-5xl font-black">{String(wrappedData.peakHour).padStart(2, "0")}:00</div>
          <p class="text-sm text-[var(--text-secondary)] max-w-sm">
            {wrappedData.isNightOwl
              ? lang === "ru"
                ? "Настоящая ночная сова — лучшие катки всегда после полуночи."
                : "Certified Night Owl — peak focus after midnight."
              : lang === "ru"
                ? "Идеальный баланс между днём и вечерним отдыхом."
                : "Balanced evening gamer rhythm."}
          </p>
        {:else}
          <Trophy class="w-12 h-12 text-cyan-300" />
          <span class="text-xs uppercase tracking-widest text-cyan-300 font-semibold">
            {lang === "ru" ? "Охотник за ачивками и Minecraft" : "Trophies & Modpacks"}
          </span>
          <div class="text-4xl font-black">
            {wrappedData.achievementsUnlocked} {lang === "ru" ? "ачивок" : "trophies"}
          </div>
          <p class="text-sm text-[var(--text-secondary)]">
            {lang === "ru"
              ? `Игр на 100% Платину: ${wrappedData.platinumGames}`
              : `100% Platinum games: ${wrappedData.platinumGames}`}
            {#if wrappedData.topPrism}
              <br />
              {lang === "ru" ? "Любимая сборка Prism:" : "Top Prism modpack:"}
              <strong class="text-white"> {wrappedData.topPrism.name}</strong>
            {/if}
          </p>
        {/if}
      </div>

      <!-- Slide Controls -->
      <div class="flex items-center justify-between pt-3 border-t border-white/10">
        <button
          type="button"
          disabled={wrappedSlide === 0}
          class="glass-pill px-3.5 py-2 rounded-xl text-xs flex items-center gap-1 cursor-pointer disabled:opacity-35"
          onclick={() => {
            uiAudio.playClick();
            wrappedSlide = Math.max(0, wrappedSlide - 1);
          }}
        >
          <ChevronLeft class="w-4 h-4" />
          {lang === "ru" ? "Назад" : "Prev"}
        </button>

        <div class="flex gap-1.5">
          {#each [0, 1, 2, 3] as idx}
            <button
              type="button"
              aria-label="Slide {idx + 1}"
              class="h-1.5 rounded-full transition-all cursor-pointer"
              style="width: {wrappedSlide === idx ? '22px' : '8px'}; background: {wrappedSlide === idx
                ? 'rgb(var(--rgb-primary))'
                : 'rgba(255,255,255,0.2)'};"
              onclick={() => (wrappedSlide = idx)}
            ></button>
          {/each}
        </div>

        <button
          type="button"
          disabled={wrappedSlide === 3}
          class="btn-primary px-3.5 py-2 rounded-xl text-xs flex items-center gap-1 cursor-pointer disabled:opacity-35"
          onclick={() => {
            uiAudio.playClick();
            wrappedSlide = Math.min(3, wrappedSlide + 1);
          }}
        >
          {lang === "ru" ? "Далее" : "Next"}
          <ChevronRight class="w-4 h-4" />
        </button>
      </div>
    </div>
  </div>
{/if}
