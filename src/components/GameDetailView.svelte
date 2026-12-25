<script lang="ts">
  import {
    ArrowLeft,
    Box,
    Bug,
    Calendar,
    Camera,
    Check,
    Clock,
    Copy,
    Database,
    ExternalLink,
    Eye,
    EyeOff,
    FolderOpen,
    HardDrive,
    Hourglass,
    Image,
    Lock,
    Newspaper,
    Pin,
    Play,
    Plus,
    RefreshCw,
    RotateCcw,
    Settings,
    Settings2,
    ShieldAlert,
    ShieldCheck,
    Skull,
    Sparkles,
    Tag,
    Terminal,
    Trash2,
    Trophy,
    Wrench,
    X,
  } from "lucide-svelte";
  import { cubicOut } from "svelte/easing";
  import { fade, slide } from "svelte/transition";
  import { api, resolveMediaSrc } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import { formatBytes, formatHltb, formatPlaytime, formatRelativeDate } from "../lib/format";
  import { t, type Lang } from "../lib/i18n";
  import { smoothScroll } from "../lib/smoothScroll";
  import type {
    AchievementItem,
    AntiCheatInfo,
    Collection,
    DiskLibraryInfo,
    Game,
    PlaySession,
    PrefixStatus,
    PrismInstance,
    ProtonDbSummary,
    SaveBackupEntry,
    ScreenshotItem,
    SteamNewsItem,
  } from "../lib/types";
  import GameConfigModal from "./GameConfigModal.svelte";
  import GlassSelect from "./GlassSelect.svelte";

  let {
    game,
    collections,
    prismInstances,
    isRunning,
    runningElapsedSec = 0,
    lang,
    onBack,
    onLaunch,
    onDebugLaunch,
    onPanicKill,
    onOpenLogs,
    onLaunchPrism,
    onOpenPrismSettings,
    onGoToSettings,
    onRefresh,
    onOpenArtModal,
    onNotify,
  }: {
    game: Game;
    collections: Collection[];
    prismInstances: PrismInstance[];
    isRunning: boolean;
    runningElapsedSec?: number;
    lang: Lang;
    onBack: () => void;
    onLaunch: (gameId: string, targetId: string) => void;
    onDebugLaunch: (gameId: string, targetId: string) => void;
    onPanicKill: (gameId: string) => void;
    onOpenLogs: (gameId: string) => void;
    onLaunchPrism: (instanceId: string) => void;
    onOpenPrismSettings: (instanceId: string) => void;
    onGoToSettings: () => void;
    onRefresh: () => Promise<void>;
    onOpenArtModal: (g: Game) => void;
    onNotify: (msg: string) => void;
  } = $props();

  let selectedTargetId = $state("");
  let selectedPrismId = $state("");
  let news = $state<SteamNewsItem[]>([]);
  let newsLoading = $state(false);
  let newsReqSeq = 0;
  let activeNewsModal = $state<SteamNewsItem | null>(null);
  let showConfigModal = $state(false);
  let protonDb = $state<ProtonDbSummary | null>(null);
  let antiCheat = $state<AntiCheatInfo | null>(null);
  let sessions = $state<PlaySession[]>([]);
  let achievements = $state<AchievementItem[]>([]);
  let syncingAch = $state(false);
  let fetchingMeta = $state(false);
  let revealedHidden = $state<Set<string>>(new Set());
  let shotLightbox = $state<{ title: string; src: string; rawPath?: string } | null>(null);
  let screenshots = $state<ScreenshotItem[]>([]);
  let saveBackups = $state<SaveBackupEntry[]>([]);
  let backupBusy = $state(false);
  let showMoveDiskModal = $state(false);
  let libraryDisks = $state<DiskLibraryInfo[]>([]);
  let movingDisk = $state(false);
  let prefixStatus = $state<PrefixStatus | null>(null);
  let snapLabel = $state("");
  let snapBusy = $state(false);
  let newTag = $state("");
  let editingHltb = $state(false);
  let hltbInputHours = $state("");
  let heroIdx = $state(0);
  let logoIdx = $state(0);

  const isPrismGame = $derived(
    game.id === "prism-minecraft" || game.targets.some((t) => t.runnerType === "prism")
  );
  const prismSelectOptions = $derived(
    prismInstances.map((i) => ({
      value: i.id,
      label: `${i.name}${i.mcVersion ? ` (${i.mcVersion})` : ""}`,
    }))
  );
  const activeTarget = $derived(
    game.targets.find((t) => t.id === selectedTargetId) ?? game.targets[0] ?? null
  );
  const targetOptions = $derived(
    game.targets.map((tgt) => ({ value: tgt.id, label: `${tgt.label} (${tgt.runnerType})` }))
  );

  const heroCandidates = $derived.by(() => {
    const list: string[] = [];
    const push = (u: string | null | undefined) => {
      if (u && !list.includes(u)) list.push(u);
    };
    push(game.heroPath);
    if (isPrismGame) push("/assets/minecraft-hero.jpg");
    const appId = game.steamAppId?.trim();
    if (appId) {
      push(`https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${appId}/library_hero.jpg`);
      push(`https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${appId}/header.jpg`);
    }
    push(game.coverPath);
    return list;
  });

  const logoCandidates = $derived.by(() => {
    const list: string[] = [];
    const push = (u: string | null | undefined) => {
      if (u && !list.includes(u)) list.push(u);
    };
    push(game.logoPath);
    if (isPrismGame) push("/assets/minecraft-logo.png");
    const appId = game.steamAppId?.trim();
    if (appId) {
      push(`https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${appId}/logo.png`);
      push(`https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${appId}/logo_2x.png`);
    }
    return list;
  });

  const heroSrc = $derived(
    heroIdx < heroCandidates.length ? resolveMediaSrc(heroCandidates[heroIdx]) : null
  );
  const logoSrc = $derived(
    logoIdx < logoCandidates.length ? resolveMediaSrc(logoCandidates[logoIdx]) : null
  );
  const tier = $derived((protonDb?.tier ?? game.protondbTier ?? "").toLowerCase());
  const achUnlockedCount = $derived(achievements.filter((a) => a.unlocked).length);
  const achProgressPct = $derived(
    achievements.length > 0 ? Math.round((achUnlockedCount / achievements.length) * 100) : 0
  );
  const isPlatinumGame = $derived(
    achievements.length > 0 && achUnlockedCount >= achievements.length
  );

  const tierStyle = $derived.by(() => {
    if (tier === "platinum") return "bg-cyan-300/20 text-cyan-200 border-cyan-300/40";
    if (tier === "gold") return "bg-amber-400/20 text-amber-200 border-amber-400/40";
    if (tier === "silver") return "bg-slate-300/20 text-slate-200 border-slate-300/40";
    if (tier === "bronze") return "bg-orange-500/20 text-orange-200 border-orange-500/40";
    if (tier === "borked") return "bg-red-500/20 text-red-200 border-red-500/40";
    return "bg-white/10 text-white/70 border-white/15";
  });

  const acStyle = $derived.by(() => {
    const st = (antiCheat?.status ?? "").toLowerCase();
    if (st === "supported") return "bg-emerald-400/20 text-emerald-200 border-emerald-400/40";
    if (st === "running") return "bg-cyan-400/20 text-cyan-200 border-cyan-400/40";
    if (st === "planned") return "bg-amber-400/20 text-amber-200 border-amber-400/40";
    if (st === "broken" || st === "denied") return "bg-red-500/20 text-red-200 border-red-500/45";
    return "bg-white/10 text-white/70 border-white/15";
  });

  const acStatusLabel = $derived.by(() => {
    const st = (antiCheat?.status ?? "").toLowerCase();
    if (lang !== "ru") return antiCheat?.status ?? "";
    if (st === "supported") return "Поддерживается";
    if (st === "running") return "Работает";
    if (st === "planned") return "Планируется";
    if (st === "broken") return "Сломан";
    if (st === "denied") return "Заблокирован";
    return antiCheat?.status ?? "";
  });

  async function refreshPrefixStatus() {
    if (activeTarget?.winePrefix) {
      prefixStatus = await api.getPrefixStatus(game.id, activeTarget.winePrefix);
    } else {
      prefixStatus = null;
    }
  }

  $effect(() => {
    const def =
      game.defaultTargetId && game.targets.some((t) => t.id === game.defaultTargetId)
        ? game.defaultTargetId
        : game.targets[0]?.id ?? "";
    selectedTargetId = def;
    heroIdx = 0;
    logoIdx = 0;
    news = [];
    newsLoading = Boolean(game.steamAppId);
    const reqId = ++newsReqSeq;
    protonDb = null;
    antiCheat = null;

    api.listPlaySessions(game.id).then((s) => (sessions = s)).catch(() => {});
    api.listGameAchievements(game.id).then((a) => (achievements = a)).catch(() => {});
    api.listSaveBackups(game.id).then((b) => (saveBackups = b)).catch(() => {});
    api.listGameScreenshots(game.id).then((sc) => (screenshots = sc)).catch(() => {
      screenshots = [];
    });

    if (game.steamAppId) {
      api
        .fetchSteamNews(game.steamAppId)
        .then((items) => {
          if (reqId !== newsReqSeq) return;
          news = items;
        })
        .catch(() => {})
        .finally(() => {
          if (reqId === newsReqSeq) newsLoading = false;
        });
      api
        .fetchProtonDb(game.id, game.steamAppId)
        .then((p) => {
          if (reqId === newsReqSeq) protonDb = p;
        })
        .catch(() => {});
    }

    if (game.id !== "prism-minecraft") {
      api
        .fetchAntiCheatInfo(game.title, game.steamAppId)
        .then((ac) => {
          if (reqId === newsReqSeq) antiCheat = ac;
        })
        .catch(() => {});
    }
  });

  async function handleSyncAchievements() {
    syncingAch = true;
    try {
      achievements = await api.syncGameAchievements(game.id);
      uiAudio.playSuccess();
      await onRefresh();
    } catch (e) {
      onNotify(String(e));
    } finally {
      syncingAch = false;
    }
  }

  async function handleFetchMetadata() {
    fetchingMeta = true;
    try {
      const [meta, artUpdated] = await Promise.all([
        api.fetchGameMetadata(game.id),
        api.autoFetchGameArt(game.id).catch(() => false),
      ]);
      await onRefresh();
      uiAudio.playSuccess();
      onNotify(
        artUpdated || meta.description || meta.genres.length > 0
          ? lang === "ru"
            ? "Обложки и метаданные игры обновлены!"
            : "Game art & metadata updated!"
          : lang === "ru"
            ? "Не удалось найти данные в Steam / SteamGridDB"
            : "No metadata found on Steam / SteamGridDB"
      );
    } catch (e) {
      onNotify(String(e));
    } finally {
      fetchingMeta = false;
    }
  }

  async function toggleAchManual(ach: AchievementItem) {
    uiAudio.playClick();
    await api.setAchievementManual(game.id, ach.apiName, !ach.unlocked);
    achievements = await api.listGameAchievements(game.id);
    await onRefresh();
  }

  function revealSpoiler(apiName: string) {
    uiAudio.playClick();
    const next = new Set(revealedHidden);
    next.add(apiName);
    revealedHidden = next;
  }

  async function handleBackupSaves() {
    backupBusy = true;
    try {
      const entry = await api.backupGameSaves(game.id);
      uiAudio.playSuccess();
      onNotify(
        `${lang === "ru" ? "Бэкап сейвов создан" : "Save backup created"} (${entry.method}, ${formatBytes(entry.sizeBytes, lang)})`
      );
      saveBackups = await api.listSaveBackups(game.id);
    } catch (e) {
      onNotify(String(e));
    } finally {
      backupBusy = false;
    }
  }

  async function handleRestoreBackup(id: string) {
    backupBusy = true;
    try {
      await api.restoreSaveBackup(game.id, id);
      uiAudio.playSuccess();
      onNotify(lang === "ru" ? "Сейвы восстановлены из бэкапа!" : "Saves restored from backup!");
    } catch (e) {
      onNotify(String(e));
    } finally {
      backupBusy = false;
    }
  }

  $effect(() => {
    if (isPrismGame && prismInstances.length > 0 && !prismInstances.some((i) => i.id === selectedPrismId)) {
      selectedPrismId = prismInstances[0].id;
    }
  });

  $effect(() => {
    if (activeTarget?.winePrefix) {
      api
        .getPrefixStatus(game.id, activeTarget.winePrefix)
        .then((st) => (prefixStatus = st))
        .catch(() => (prefixStatus = null));
    } else {
      prefixStatus = null;
    }
  });

  // 14-day activity bars from sessions
  const activityBars = $derived.by(() => {
    const now = Math.floor(Date.now() / 1000);
    const days: { label: string; mins: number }[] = [];
    for (let i = 13; i >= 0; i--) {
      const dayStart = now - i * 86400;
      const d = new Date(dayStart * 1000);
      const dayKey = d.toISOString().slice(0, 10);
      let secs = 0;
      for (const s of sessions) {
        if (new Date(s.startedAt * 1000).toISOString().slice(0, 10) === dayKey) {
          secs += Math.max(0, s.endedAt - s.startedAt);
        }
      }
      days.push({
        label: d.toLocaleDateString(lang === "ru" ? "ru-RU" : "en-US", {
          day: "2-digit",
          month: "2-digit",
        }),
        mins: Math.round(secs / 60),
      });
    }
    const maxMins = Math.max(10, ...days.map((d) => d.mins));
    return days.map((d) => ({ ...d, pct: Math.round((d.mins / maxMins) * 100) }));
  });

  async function handleAddTag() {
    const clean = newTag.trim();
    if (!clean) return;
    await api.addGameTag(game.id, clean);
    newTag = "";
    uiAudio.playClick();
    await onRefresh();
  }

  async function saveHltb() {
    const num = Number.parseFloat(hltbInputHours.replace(",", "."));
    const mins = Number.isFinite(num) && num > 0 ? Math.round(num * 60) : null;
    await api.updateHltb(game.id, mins, null);
    editingHltb = false;
    uiAudio.playSuccess();
    await onRefresh();
  }

  async function invokePrefixTool(tool: string) {
    if (!activeTarget) return;
    uiAudio.playClick();
    try {
      await api.runPrefixTool(game.id, activeTarget.id, tool);
      if (tool === "wineserver_kill") {
        onNotify("wineserver -k выполнен");
      }
    } catch (e) {
      onNotify(String(e));
    }
  }

  async function handleCreateSnapshot() {
    if (!activeTarget?.winePrefix) return;
    snapBusy = true;
    try {
      const snap = await api.createPrefixSnapshot(
        game.id,
        activeTarget.winePrefix,
        snapLabel.trim() || "backup"
      );
      snapLabel = "";
      uiAudio.playSuccess();
      onNotify(`Btrfs snapshot "${snap.label}" создан мгновенно!`);
      await refreshPrefixStatus();
    } catch (e) {
      onNotify(String(e));
    } finally {
      snapBusy = false;
    }
  }

  async function handleRestoreSnapshot(snapshotId: string) {
    if (!activeTarget?.winePrefix) return;
    snapBusy = true;
    try {
      await api.restorePrefixSnapshot(game.id, activeTarget.winePrefix, snapshotId);
      uiAudio.playSuccess();
      onNotify(lang === "ru" ? "Префикс откачен к снапшоту!" : "Prefix restored from snapshot!");
      await refreshPrefixStatus();
    } catch (e) {
      onNotify(String(e));
    } finally {
      snapBusy = false;
    }
  }

  async function handleCopyScreenshot(path: string) {
    try {
      await api.copyImageToClipboard(path);
      uiAudio.playSuccess();
      onNotify(
        lang === "ru"
          ? "Скриншот скопирован в буфер обмена (wl-copy)!"
          : "Screenshot copied to clipboard!"
      );
    } catch (e) {
      onNotify(String(e));
    }
  }

  function formatSessionClock(sec: number): string {
    const s = Math.max(0, Math.floor(sec));
    const h = Math.floor(s / 3600);
    const m = Math.floor((s % 3600) / 60);
    const r = s % 60;
    const pad = (n: number) => String(n).padStart(2, "0");
    return h > 0 ? `${h}:${pad(m)}:${pad(r)}` : `${pad(m)}:${pad(r)}`;
  }

  function encodedTitle() {
    return encodeURIComponent(game.title);
  }
</script>

<!-- Single-screen scrollable Game Detail (ZERO TABS) -->
<div {@attach smoothScroll} class="scroll-gpu h-full overflow-y-auto relative">
  <!-- Hero Banner 16:9 -->
  <div
    class="detail-hero-enter paint-contain relative w-full h-[340px] overflow-hidden transition-shadow duration-500"
    style={isRunning
      ? "box-shadow: inset 0 -3px 0 0 rgba(52, 211, 153, 0.72), 0 12px 44px -18px rgba(16, 185, 129, 0.5);"
      : ""}
  >
    {#if heroSrc}
      <img
        src={heroSrc}
        alt={game.title}
        decoding="async"
        onerror={() => {
          if (heroIdx < heroCandidates.length) heroIdx++;
        }}
        class="w-full h-full object-cover object-center"
      />
    {:else}
      <div
        class="w-full h-full"
        style={isPrismGame
          ? "background: radial-gradient(circle at 25% 25%, rgba(52, 211, 153, 0.35), transparent 55%), linear-gradient(135deg, #102a21 0%, rgba(var(--rgb-surface-dim), 0.96) 100%);"
          : "background: linear-gradient(135deg, rgba(var(--rgb-primary-container), 0.75), rgba(var(--rgb-surface-dim), 0.95));"}
      ></div>
    {/if}

    <div
      class="absolute inset-0"
      style="background: linear-gradient(180deg, rgba(var(--rgb-surface-dim), 0.25) 0%, rgba(var(--rgb-surface-dim), 0.55) 55%, rgba(var(--rgb-surface-dim), 0.96) 100%);"
    ></div>

    <!-- Top bar inside hero -->
    <div class="absolute top-5 left-8 right-8 flex items-center justify-between">
      <button
        type="button"
        class="glass-pill px-4 py-2 rounded-xl text-xs font-medium flex items-center gap-2 cursor-pointer"
        onclick={() => {
          uiAudio.playBack();
          onBack();
        }}
      >
        <ArrowLeft class="w-4 h-4" />
        {t(lang, "back")}
      </button>

      <div class="flex items-center gap-2">
        {#if activeTarget}
          <button
            type="button"
            class="glass-pill px-3 py-2 rounded-xl text-xs font-medium flex items-center gap-1.5 cursor-pointer"
            onclick={() => {
              uiAudio.playClick();
              showConfigModal = true;
            }}
          >
            <Settings class="w-3.5 h-3.5" />
            <span>{lang === "ru" ? "Настройки" : "Config"}</span>
          </button>
        {/if}

        <button
          type="button"
          class="glass-pill p-2.5 rounded-xl cursor-pointer"
          title={game.isPinned ? t(lang, "unpin") : t(lang, "pin")}
          onclick={async () => {
            uiAudio.playClick();
            await api.togglePinGame(game.id);
            await onRefresh();
          }}
        >
          <Pin class="w-4 h-4 {game.isPinned ? 'text-[var(--accent)]' : ''}" />
        </button>

        <button
          type="button"
          class="glass-pill p-2.5 rounded-xl cursor-pointer"
          title={t(lang, "customizeArt")}
          onclick={() => {
            uiAudio.playClick();
            onOpenArtModal(game);
          }}
        >
          <Image class="w-4 h-4" />
        </button>

        <button
          type="button"
          class="glass-pill p-2.5 rounded-xl cursor-pointer"
          title={game.isHidden ? t(lang, "unhide") : t(lang, "hide")}
          onclick={async () => {
            uiAudio.playClick();
            await api.toggleHideGame(game.id);
            await onRefresh();
          }}
        >
          {#if game.isHidden}
            <Eye class="w-4 h-4" />
          {:else}
            <EyeOff class="w-4 h-4" />
          {/if}
        </button>

        <button
          type="button"
          class="glass-pill p-2.5 rounded-xl text-red-400 hover:bg-red-500/20 cursor-pointer"
          title={t(lang, "deleteGame")}
          onclick={async () => {
            uiAudio.playClick();
            await api.deleteGame(game.id);
            await onRefresh();
            onBack();
          }}
        >
          <Trash2 class="w-4 h-4" />
        </button>
      </div>
    </div>

    <!-- Bottom Hero Title + Play / Debug / Logs / Panic Kill Row -->
    <div class="absolute bottom-6 left-8 right-8 flex flex-wrap items-end justify-between gap-6">
      <div class="flex flex-col gap-2.5 max-w-2xl">
        {#if isRunning}
          <div class="badge-pop-enter inline-flex items-center gap-2 self-start px-3 py-1 rounded-full bg-emerald-500/20 border border-emerald-400/50 text-emerald-200 text-[11px] font-bold tracking-wide shadow-lg">
            <span class="inline-flex items-end gap-[2px] h-3">
              <span class="live-eq-bar bg-emerald-300"></span>
              <span class="live-eq-bar bg-emerald-200"></span>
              <span class="live-eq-bar bg-emerald-300"></span>
            </span>
            <span>{lang === "ru" ? "СЕЙЧАС В ИГРЕ" : "NOW PLAYING"}</span>
            <span class="font-mono text-emerald-100">• {formatSessionClock(runningElapsedSec)}</span>
          </div>
        {/if}

        {#if logoSrc}
          <img
            src={logoSrc}
            alt={game.title}
            decoding="async"
            onerror={() => {
              if (logoIdx < logoCandidates.length) logoIdx++;
            }}
            class="max-h-24 max-w-md object-contain object-left drop-shadow-[0_6px_22px_rgba(0,0,0,0.85)]"
          />
        {:else}
          <h1 class="text-4xl font-extrabold tracking-tight">{game.title}</h1>
        {/if}

        {#if game.releaseYear || (game.genres && game.genres.length > 0)}
          <div class="flex flex-wrap items-center gap-1.5">
            {#if game.releaseYear}
              <span class="text-[11px] font-bold px-2.5 py-0.5 rounded-lg bg-black/55 border border-white/15 text-white/90">
                {game.releaseYear}
              </span>
            {/if}
            {#each (game.genres ?? []).slice(0, 5) as genre}
              <span class="text-[11px] font-medium px-2.5 py-0.5 rounded-lg bg-black/45 border border-white/10 text-white/80">
                {genre}
              </span>
            {/each}
          </div>
        {/if}
      </div>

      <div class="flex flex-wrap items-center gap-2.5">
        {#if isPrismGame}
          {#if prismInstances.length > 0}
            <GlassSelect bind:value={selectedPrismId} options={prismSelectOptions} />
            <button
              type="button"
              class="btn-primary px-7 py-3 rounded-2xl text-sm flex items-center gap-2 cursor-pointer"
              onclick={() => {
                if (!selectedPrismId) return;
                uiAudio.playLaunch();
                onLaunchPrism(selectedPrismId);
              }}
            >
              <Play class="w-4 h-4 fill-current" />
              <span>{t(lang, "play")}</span>
            </button>
            <button
              type="button"
              class="glass-pill px-4 py-3 rounded-2xl text-xs font-medium flex items-center gap-1.5 cursor-pointer"
              onclick={() => {
                if (!selectedPrismId) return;
                uiAudio.playClick();
                onOpenPrismSettings(selectedPrismId);
              }}
            >
              <Settings2 class="w-4 h-4" />
              <span>{t(lang, "prismEditSettings")}</span>
            </button>
          {/if}
        {:else}
          {#if game.targets.length > 1}
            <div class="flex items-center gap-2 text-xs">
              <span class="text-[var(--text-secondary)]">{t(lang, "launchVia")}:</span>
              <GlassSelect
                bind:value={selectedTargetId}
                options={targetOptions}
                onchange={async (val) => {
                  await api.setDefaultTarget(game.id, val);
                  await onRefresh();
                }}
              />
            </div>
          {/if}

          <button
            type="button"
            disabled={!activeTarget || !activeTarget.isInstalled}
            class="{isRunning
              ? 'btn-live-running'
              : 'btn-primary'} px-7 py-3 rounded-2xl text-sm flex items-center gap-2.5 cursor-pointer disabled:opacity-45"
            onclick={() => {
              if (!activeTarget) return;
              uiAudio.playLaunch();
              onLaunch(game.id, activeTarget.id);
            }}
          >
            {#if isRunning}
              <span class="inline-flex items-end gap-[2px] h-3.5">
                <span class="live-eq-bar bg-black"></span>
                <span class="live-eq-bar bg-black"></span>
                <span class="live-eq-bar bg-black"></span>
              </span>
              <span>{t(lang, "running")}</span>
              <span class="font-mono text-xs opacity-85">{formatSessionClock(runningElapsedSec)}</span>
            {:else}
              <Play class="w-4 h-4 fill-current" />
              <span>{t(lang, "play")}</span>
            {/if}
          </button>

          {#if activeTarget && activeTarget.runnerType !== "steam"}
            <button
              type="button"
              class="glass-pill px-4 py-3 rounded-2xl text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
              title="PROTON_LOG=1 + live log window"
              onclick={() => {
                uiAudio.playLaunch();
                onDebugLaunch(game.id, activeTarget.id);
              }}
            >
              <Bug class="w-4 h-4 text-[var(--accent)]" />
              <span>{lang === "ru" ? "Дебаг" : "Debug"}</span>
            </button>

            <button
              type="button"
              class="glass-pill px-3.5 py-3 rounded-2xl text-xs font-medium flex items-center gap-1.5 cursor-pointer"
              onclick={() => {
                uiAudio.playClick();
                onOpenLogs(game.id);
              }}
            >
              <Terminal class="w-4 h-4" />
              <span>{lang === "ru" ? "Логи" : "Logs"}</span>
            </button>
          {/if}

          <button
            type="button"
            class="glass-pill px-3.5 py-3 rounded-2xl text-xs font-semibold text-red-300 hover:bg-red-500/25 border-red-400/25 flex items-center gap-1.5 cursor-pointer"
            title="Panic Kill (SIGKILL tree + wineserver -k)"
            onclick={() => {
              uiAudio.playClick();
              onPanicKill(game.id);
            }}
          >
            <Skull class="w-4 h-4" />
            <span>Panic Kill</span>
          </button>
        {/if}
      </div>
    </div>
  </div>

  <!-- Main Single-Screen Content Body -->
  <div class="detail-body-enter px-8 py-6 flex flex-col gap-6 max-w-7xl mx-auto">
    <!-- Meta Strip -->
    <div class="grid grid-cols-2 lg:grid-cols-4 gap-4">
      <div class="glass-panel rounded-2xl p-4 flex items-center gap-3.5">
        <div class="p-2.5 rounded-xl bg-white/5 text-[var(--accent)]">
          <Clock class="w-5 h-5" />
        </div>
        <div>
          <div class="text-[11px] uppercase tracking-wider text-[var(--text-secondary)]">{t(lang, "playtime")}</div>
          <div class="text-base font-bold">{formatPlaytime(game.totalPlaytimeSec, lang)}</div>
        </div>
      </div>

      <div class="glass-panel rounded-2xl p-4 flex items-center gap-3.5">
        <div class="p-2.5 rounded-xl bg-white/5 text-[var(--accent)]">
          <Calendar class="w-5 h-5" />
        </div>
        <div>
          <div class="text-[11px] uppercase tracking-wider text-[var(--text-secondary)]">{t(lang, "lastPlayed")}</div>
          <div class="text-base font-bold">{formatRelativeDate(game.lastPlayedAt, lang)}</div>
        </div>
      </div>

      <div class="glass-panel rounded-2xl p-4 flex items-center gap-3.5">
        <div class="p-2.5 rounded-xl bg-white/5 text-[var(--accent)]">
          <HardDrive class="w-5 h-5" />
        </div>
        <div>
          <div class="text-[11px] uppercase tracking-wider text-[var(--text-secondary)]">{t(lang, "diskSize")}</div>
          <div class="text-base font-bold">{formatBytes(activeTarget?.diskSizeBytes, lang)}</div>
        </div>
      </div>

      <div class="glass-panel rounded-2xl p-4 flex items-center justify-between gap-3">
        <div class="flex items-center gap-3.5">
          <div class="p-2.5 rounded-xl bg-white/5 text-[var(--accent)]">
            <Hourglass class="w-5 h-5" />
          </div>
          <div>
            <div class="text-[11px] uppercase tracking-wider text-[var(--text-secondary)]">{t(lang, "hltb")}</div>
            {#if editingHltb}
              <form
                class="flex items-center gap-1 mt-0.5"
                onsubmit={(e) => {
                  e.preventDefault();
                  saveHltb();
                }}
              >
                <input
                  type="text"
                  bind:value={hltbInputHours}
                  placeholder="12.5"
                  class="w-16 px-2 py-0.5 text-xs rounded bg-black/40 border border-white/20 focus:outline-none"
                />
                <button type="submit" class="text-[11px] text-[var(--accent)] font-semibold cursor-pointer">OK</button>
              </form>
            {:else}
              <button
                type="button"
                class="text-base font-bold hover:text-[var(--accent)] transition-colors cursor-pointer"
                onclick={() => {
                  hltbInputHours = game.hltbMainMin ? String(Math.round((game.hltbMainMin / 60) * 10) / 10) : "";
                  editingHltb = true;
                }}
              >
                {formatHltb(game.hltbMainMin, lang)}
              </button>
            {/if}
          </div>
        </div>
      </div>
    </div>

    <!-- External Quick Links + ProtonDB Badge + Collections -->
    <div class="glass-panel rounded-2xl p-4 flex flex-wrap items-center justify-between gap-4">
      <div class="flex flex-wrap items-center gap-2">
        {#if tier && tier !== "unknown"}
          <span class="badge-pop-enter px-3 py-1.5 rounded-xl text-xs font-bold uppercase tracking-wide border flex items-center gap-1.5 {tierStyle}">
            <ShieldCheck class="w-3.5 h-3.5" />
            ProtonDB: {tier}
          </span>
        {/if}

        {#if antiCheat}
          <button
            type="button"
            class="badge-pop-enter px-3 py-1.5 rounded-xl text-xs font-bold border flex items-center gap-1.5 cursor-pointer hover:brightness-110 transition-all {acStyle}"
            title={`AreWeAntiCheatYet: ${antiCheat.anticheats.join(", ") || "Anti-Cheat"} (${antiCheat.status})`}
            onclick={() =>
              api.openExternalUrl(antiCheat?.reference || "https://areweanticheatyet.com/")}
          >
            {#if antiCheat.status === "Broken" || antiCheat.status === "Denied"}
              <ShieldAlert class="w-3.5 h-3.5" />
            {:else}
              <ShieldCheck class="w-3.5 h-3.5" />
            {/if}
            <span>
              {antiCheat.anticheats.length > 0 ? antiCheat.anticheats[0] : "Anti-Cheat"}: {acStatusLabel}
            </span>
          </button>
        {/if}

        <button
          type="button"
          class="glass-pill px-3 py-1.5 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer"
          onclick={() =>
            api.openExternalUrl(
              game.steamAppId
                ? `https://www.protondb.com/app/${game.steamAppId}`
                : `https://www.protondb.com/search?q=${encodedTitle()}`
            )}
        >
          ProtonDB <ExternalLink class="w-3 h-3 opacity-60" />
        </button>

        <button
          type="button"
          class="glass-pill px-3 py-1.5 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer"
          onclick={() =>
            api.openExternalUrl(`https://www.pcgamingwiki.com/w/index.php?search=${encodedTitle()}`)}
        >
          PCGamingWiki <ExternalLink class="w-3 h-3 opacity-60" />
        </button>

        {#if game.steamAppId}
          <button
            type="button"
            class="glass-pill px-3 py-1.5 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer"
            onclick={() => api.openExternalUrl(`https://steamdb.info/app/${game.steamAppId}/`)}
          >
            SteamDB <ExternalLink class="w-3 h-3 opacity-60" />
          </button>
        {/if}

        <button
          type="button"
          class="glass-pill px-3 py-1.5 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer"
          onclick={() =>
            api.openExternalUrl(`https://www.steamgriddb.com/search/grids?term=${encodedTitle()}`)}
        >
          SteamGridDB <ExternalLink class="w-3 h-3 opacity-60" />
        </button>

        <button
          type="button"
          class="glass-pill px-3 py-1.5 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer"
          onclick={() => api.openExternalUrl(`https://howlongtobeat.com/?q=${encodedTitle()}`)}
        >
          HLTB <ExternalLink class="w-3 h-3 opacity-60" />
        </button>

        {#if !isPrismGame}
          <button
            type="button"
            disabled={fetchingMeta}
            class="glass-pill px-3 py-1.5 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
            title={lang === "ru"
              ? "Подтянуть описание, жанры и год выхода из Steam Store"
              : "Fetch description, genres & release year from Steam Store"}
            onclick={() => {
              uiAudio.playClick();
              handleFetchMetadata();
            }}
          >
            <Sparkles class="w-3.5 h-3.5 text-[var(--accent)] {fetchingMeta ? 'animate-spin' : ''}" />
            <span>{lang === "ru" ? "Метаданные" : "Metadata"}</span>
          </button>
        {/if}
      </div>

      <div class="flex flex-wrap items-center gap-2">
        {#each collections.filter((c) => !c.filterJson) as col}
          <button
            type="button"
            class="px-2.5 py-1 rounded-lg text-[11px] font-medium border transition-all cursor-pointer"
            style={game.collections.includes(col.id)
              ? "background: rgba(var(--rgb-primary), 0.22); border-color: rgba(var(--rgb-primary), 0.5); color: var(--text-primary);"
              : "border-color: var(--border-subtle); color: var(--text-secondary);"}
            onclick={async () => {
              uiAudio.playClick();
              await api.toggleGameCollection(game.id, col.id);
              await onRefresh();
            }}
          >
            # {col.name}
          </button>
        {/each}
      </div>
    </div>

    <!-- Optional Auto-Fetched Game Description -->
    {#if game.description}
      <p class="glass-panel rounded-2xl px-5 py-3.5 text-xs text-white/80 leading-relaxed">
        {game.description}
      </p>
    {/if}

    <!-- Tags Row -->
    <div class="flex flex-wrap items-center gap-2">
      <span class="text-xs text-[var(--text-secondary)] flex items-center gap-1.5 mr-1">
        <Tag class="w-3.5 h-3.5" /> {t(lang, "tags")}:
      </span>
      {#each game.tags as tg}
        <span class="glass-pill px-2.5 py-1 rounded-lg text-xs flex items-center gap-1.5">
          {tg}
          <button
            type="button"
            class="opacity-60 hover:opacity-100 cursor-pointer"
            onclick={async () => {
              await api.removeGameTag(game.id, tg);
              await onRefresh();
            }}
          >
            <X class="w-3 h-3" />
          </button>
        </span>
      {/each}
      <form
        class="flex items-center"
        onsubmit={(e) => {
          e.preventDefault();
          handleAddTag();
        }}
      >
        <input
          type="text"
          bind:value={newTag}
          placeholder={t(lang, "addTag")}
          class="px-2.5 py-1 text-xs rounded-lg bg-black/25 border border-white/10 focus:outline-none focus:border-[var(--accent)] w-32"
        />
        <button type="submit" class="ml-1 p-1 rounded-lg hover:bg-white/10 cursor-pointer">
          <Plus class="w-3.5 h-3.5" />
        </button>
      </form>
    </div>

    <!-- 2-Column Main Content (All on one screen) -->
    <div class="grid grid-cols-1 lg:grid-cols-3 gap-6">
      <!-- Left 2/3: Prism Modpacks (for Minecraft) OR Steam News & Achievements -->
      <div class="lg:col-span-2 flex flex-col gap-6">
        {#if isPrismGame}
          <section class="glass-panel rounded-2xl p-5 flex flex-col gap-4">
            <div class="flex items-center justify-between gap-3">
              <div class="flex items-center gap-2 text-sm font-semibold">
                <Box class="w-4 h-4 text-[var(--accent)]" />
                <span>{t(lang, "prismTitle")} ({prismInstances.length})</span>
              </div>
              <button
                type="button"
                class="glass-pill px-3 py-1.5 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer"
                onclick={() => {
                  uiAudio.playClick();
                  onRefresh();
                }}
              >
                <RefreshCw class="w-3.5 h-3.5" />
                {t(lang, "prismRefresh")}
              </button>
            </div>

            {#if prismInstances.length === 0}
              <div class="py-8 text-center flex flex-col items-center gap-3">
                <p class="text-xs text-[var(--text-secondary)] max-w-md leading-relaxed">
                  {t(lang, "prismEmptyDesc")}
                </p>
                <button
                  type="button"
                  class="glass-pill px-4 py-2 rounded-xl text-xs font-medium cursor-pointer"
                  onclick={() => {
                    uiAudio.playClick();
                    onGoToSettings();
                  }}
                >
                  {t(lang, "navSettings")}
                </button>
              </div>
            {:else}
              <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
                {#each prismInstances as inst (inst.id)}
                  <article
                    class="p-4 rounded-2xl bg-black/25 border border-white/10 hover:border-[var(--accent)]/50 transition-all flex flex-col justify-between gap-3.5"
                    onmouseenter={() => uiAudio.playHover()}
                  >
                    <div class="flex items-start gap-3.5">
                      <div class="w-12 h-12 rounded-xl bg-black/40 border border-white/10 flex items-center justify-center overflow-hidden shrink-0">
                        {#if resolveMediaSrc(inst.iconPath)}
                          <img src={resolveMediaSrc(inst.iconPath)} alt={inst.name} class="w-full h-full object-cover" />
                        {:else}
                          <Box class="w-6 h-6 text-emerald-400" />
                        {/if}
                      </div>
                      <div class="min-w-0 flex-1">
                        <h3 class="text-sm font-bold truncate">{inst.name}</h3>
                        <div class="flex flex-wrap items-center gap-1.5 mt-1.5">
                          {#if inst.mcVersion}
                            <span class="text-[10px] px-2 py-0.5 rounded-md bg-emerald-500/20 text-emerald-200 border border-emerald-400/30 font-medium">
                              {inst.mcVersion}
                            </span>
                          {/if}
                          {#if inst.loaderName}
                            <span class="text-[10px] px-2 py-0.5 rounded-md bg-violet-500/20 text-violet-200 border border-violet-400/30 font-medium">
                              {inst.loaderName}
                            </span>
                          {/if}
                          <span class="text-[10px] px-2 py-0.5 rounded-md bg-white/10 text-white/80 font-medium">
                            {inst.modCount} {t(lang, "prismMods")}
                          </span>
                        </div>
                      </div>
                    </div>

                    <div class="flex items-center justify-between text-[11px] text-[var(--text-secondary)] pt-2 border-t border-white/10">
                      <span>{formatPlaytime(inst.totalTimePlayedSec, lang)}</span>
                      <span>{formatRelativeDate(inst.lastLaunchTime, lang)}</span>
                      <span>{formatBytes(inst.diskSizeBytes, lang)}</span>
                    </div>

                    <div class="flex items-center gap-2">
                      <button
                        type="button"
                        class="btn-primary flex-1 py-2 px-3 rounded-xl text-xs flex items-center justify-center gap-1.5 cursor-pointer"
                        onclick={() => {
                          uiAudio.playLaunch();
                          onLaunchPrism(inst.id);
                        }}
                      >
                        <Play class="w-3.5 h-3.5 fill-current" />
                        {t(lang, "play")}
                      </button>
                      <button
                        type="button"
                        class="glass-pill py-2 px-3 rounded-xl text-xs font-medium flex items-center gap-1.5 cursor-pointer"
                        title={t(lang, "prismEditSettings")}
                        onclick={() => {
                          uiAudio.playClick();
                          onOpenPrismSettings(inst.id);
                        }}
                      >
                        <Settings2 class="w-3.5 h-3.5" />
                        <span>{lang === "ru" ? "Настройки" : "Edit"}</span>
                      </button>
                    </div>
                  </article>
                {/each}
              </div>
            {/if}
          </section>
        {:else}
          <section class="glass-panel rounded-2xl p-5 flex flex-col gap-4">
            <div class="flex items-center gap-2 text-sm font-semibold">
              <Newspaper class="w-4 h-4 text-[var(--accent)]" />
              <span>{t(lang, "steamNews")}</span>
            </div>

            {#if newsLoading}
              <div class="news-skeleton flex items-center gap-2.5 text-xs text-[var(--text-secondary)] py-2">
                <span class="w-2 h-2 rounded-full bg-[var(--accent)]"></span>
                <span>{lang === "ru" ? "Загрузка новостей..." : "Loading news..."}</span>
              </div>
            {:else if news.length === 0}
              <div class="text-xs text-[var(--text-secondary)] py-2" in:fade={{ duration: 280 }}>
                {t(lang, "noNews")}
              </div>
            {:else}
              <div
                class="flex flex-col gap-3"
                in:slide={{ duration: 480, easing: cubicOut }}
              >
                {#each news as item, idx (item.gid)}
                  <div
                    class="news-item-enter p-3.5 rounded-xl bg-black/20 hover:bg-black/35 border border-white/5 hover:border-white/15 transition-all flex flex-col gap-1.5"
                    style="--news-idx: {idx};"
                  >
                    <div class="flex items-center justify-between gap-2">
                      <button
                        type="button"
                        class="text-left text-sm font-semibold text-white/95 hover:text-[var(--accent)] transition-colors line-clamp-1 cursor-pointer flex-1"
                        onclick={() => {
                          uiAudio.playClick();
                          activeNewsModal = item;
                        }}
                      >
                        {item.title}
                      </button>
                      <div class="flex items-center gap-2 shrink-0">
                        <span class="text-[11px] text-[var(--text-secondary)]">
                          {formatRelativeDate(item.date, lang)}
                        </span>
                        <button
                          type="button"
                          class="p-1.5 rounded-lg hover:bg-white/10 text-[var(--text-secondary)] hover:text-[var(--accent)] cursor-pointer"
                          title={lang === "ru" ? "Открыть в браузере" : "Open in browser"}
                          onclick={() => {
                            uiAudio.playClick();
                            api.openExternalUrl(item.url);
                          }}
                        >
                          <ExternalLink class="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </div>
                    {#if item.contents}
                      <button
                        type="button"
                        class="text-left text-xs text-[var(--text-secondary)] line-clamp-2 leading-relaxed cursor-pointer"
                        onclick={() => {
                          uiAudio.playClick();
                          activeNewsModal = item;
                        }}
                      >
                        {item.contents}
                      </button>
                    {/if}
                  </div>
                {/each}
              </div>
            {/if}
          </section>

          <section class="glass-panel rounded-2xl p-5 flex flex-col gap-4">
            <div class="flex flex-wrap items-center justify-between gap-3">
              <div class="flex items-center gap-2.5 text-sm font-semibold">
                <Trophy class="w-4 h-4 {isPlatinumGame ? 'text-cyan-300' : 'text-[var(--accent)]'}" />
                <span>{lang === "ru" ? "Достижения" : "Achievements"}</span>
                {#if achievements.length > 0}
                  <span
                    class="text-xs px-2.5 py-0.5 rounded-full font-bold"
                    style={isPlatinumGame
                      ? "background: linear-gradient(135deg, rgba(56, 189, 248, 0.35), rgba(192, 132, 252, 0.35)); color: #bae6fd;"
                      : "background: rgba(var(--rgb-surface-highest), 0.7); color: var(--text-secondary);"}
                  >
                    {achUnlockedCount} / {achievements.length} ({achProgressPct}%)
                  </span>
                {/if}
              </div>

              <button
                type="button"
                disabled={syncingAch}
                class="glass-pill px-3 py-1.5 rounded-xl text-xs flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
                onclick={handleSyncAchievements}
              >
                <RefreshCw class="w-3.5 h-3.5 {syncingAch ? 'animate-spin' : ''}" />
                <span>{lang === "ru" ? "Синхр. ачивки" : "Sync Achievements"}</span>
              </button>
            </div>

            {#if achievements.length > 0}
              <!-- Progress bar -->
              <div class="w-full h-2 rounded-full bg-black/40 overflow-hidden">
                <div
                  class="h-full transition-all duration-500"
                  style="width: {achProgressPct}%; background: {isPlatinumGame
                    ? 'linear-gradient(90deg, #38bdf8, #c084fc, #f472b6)'
                    : 'rgb(var(--rgb-primary))'};"
                ></div>
              </div>

              <div class="grid grid-cols-1 md:grid-cols-2 gap-3 max-h-[520px] overflow-y-auto pr-1">
                {#each achievements as ach (ach.apiName)}
                  <div
                    class="p-3 rounded-xl border transition-all flex items-start gap-3 {ach.unlocked
                      ? 'bg-black/30 border-white/15'
                      : 'bg-black/15 border-white/5 opacity-75'}"
                  >
                    <!-- Icon -->
                    <div class="w-11 h-11 rounded-xl overflow-hidden bg-black/40 border border-white/10 shrink-0 flex items-center justify-center">
                      {#if ach.unlocked && ach.iconUrl}
                        <img src={ach.iconUrl} alt={ach.displayName} loading="lazy" class="w-full h-full object-cover" />
                      {:else if !ach.unlocked && (ach.iconGrayUrl || ach.iconUrl)}
                        <img
                          src={ach.iconGrayUrl || ach.iconUrl}
                          alt={ach.displayName}
                          loading="lazy"
                          class="w-full h-full object-cover grayscale opacity-55"
                        />
                      {:else}
                        <Trophy class="w-5 h-5 {ach.unlocked ? 'text-[var(--accent)]' : 'opacity-35'}" />
                      {/if}
                    </div>

                    <div class="min-w-0 flex-1 flex flex-col gap-1">
                      <div class="flex items-start justify-between gap-2">
                        <span class="text-xs font-bold leading-snug line-clamp-1">{ach.displayName}</span>
                        <div class="flex items-center gap-1 shrink-0">
                          {#if ach.globalPercent !== null}
                            <span
                              class="text-[10px] px-1.5 py-0.5 rounded font-semibold flex items-center gap-0.5"
                              style={ach.globalPercent < 10
                                ? "background: rgba(251, 191, 36, 0.2); color: #fde68a;"
                                : "background: rgba(255,255,255,0.08); color: var(--text-secondary);"}
                            >
                              {#if ach.globalPercent < 10}
                                <Sparkles class="w-2.5 h-2.5" />
                              {/if}
                              {ach.globalPercent.toFixed(1)}%
                            </span>
                          {/if}
                          <!-- Manual toggle -->
                          <button
                            type="button"
                            class="p-1 rounded-lg hover:bg-white/10 cursor-pointer"
                            title={lang === "ru" ? "Отметить / сбросить вручную" : "Toggle manually"}
                            onclick={() => toggleAchManual(ach)}
                          >
                            <Check class="w-3.5 h-3.5 {ach.unlocked ? 'text-emerald-400' : 'opacity-30'}" />
                          </button>
                        </div>
                      </div>

                      <!-- Description with hidden spoiler protection -->
                      {#if ach.hidden && !ach.unlocked && !revealedHidden.has(ach.apiName)}
                        <button
                          type="button"
                          class="text-left text-[11px] text-[var(--accent)] hover:underline flex items-center gap-1 cursor-pointer"
                          onclick={() => revealSpoiler(ach.apiName)}
                        >
                          <Lock class="w-3 h-3" />
                          <span>{lang === "ru" ? "Скрытая ачивка — показать спойлер" : "Hidden achievement — reveal spoiler"}</span>
                        </button>
                      {:else if ach.description}
                        <p class="text-[11px] text-[var(--text-secondary)] leading-snug line-clamp-2">
                          {ach.description}
                        </p>
                      {/if}

                      <div class="flex items-center justify-between gap-2 mt-0.5">
                        {#if ach.unlocked && ach.unlockedAt}
                          <span class="text-[10px] text-emerald-300/80">
                            {formatRelativeDate(ach.unlockedAt, lang)}
                          </span>
                        {:else}
                          <span></span>
                        {/if}

                        {#if ach.screenshotPath}
                          <button
                            type="button"
                            class="text-[10px] text-[var(--accent)] hover:underline flex items-center gap-1 cursor-pointer"
                            onclick={() => {
                              const src = resolveMediaSrc(ach.screenshotPath);
                              if (src)
                                shotLightbox = {
                                  title: ach.displayName,
                                  src,
                                  rawPath: ach.screenshotPath ?? undefined,
                                };
                            }}
                          >
                            <Camera class="w-3 h-3" />
                            <span>{lang === "ru" ? "Скриншот" : "Screenshot"}</span>
                          </button>
                        {/if}
                      </div>
                    </div>
                  </div>
                {/each}
              </div>
            {:else}
              <div class="text-xs text-[var(--text-secondary)] leading-relaxed">
                {lang === "ru"
                  ? "Нажми «Синхр. ачивки» — подтянем схему и редкость из Steam API (если указан Steam API Key) и проверим локальные файлы ачивок в префиксе."
                  : "Click 'Sync Achievements' to fetch schema & rarity from Steam API and scan local emulator achievement files in the prefix."}
              </div>
            {/if}
          </section>
        {/if}

        <!-- Unified Screenshots Hub (Steam + Achievement grim + Minecraft) -->
        {#if screenshots.length > 0}
          <section class="glass-panel rounded-2xl p-5 flex flex-col gap-4">
            <div class="flex items-center justify-between gap-2">
              <div class="flex items-center gap-2 text-sm font-semibold">
                <Camera class="w-4 h-4 text-[var(--accent)]" />
                <span>{lang === "ru" ? "Скриншоты" : "Screenshots"} ({screenshots.length})</span>
              </div>
              <button
                type="button"
                class="glass-pill px-2.5 py-1 rounded-xl text-[11px] flex items-center gap-1 cursor-pointer"
                onclick={() => {
                  const first = screenshots[0];
                  if (first) api.openLocalPath(first.path).catch((e) => onNotify(String(e)));
                }}
              >
                <FolderOpen class="w-3 h-3 text-[var(--accent)]" />
                <span>{lang === "ru" ? "Папка" : "Folder"}</span>
              </button>
            </div>

            <div class="grid grid-cols-2 sm:grid-cols-3 gap-3 max-h-[340px] overflow-y-auto pr-1">
              {#each screenshots.slice(0, 24) as shot (shot.path)}
                <div
                  class="group relative aspect-video rounded-xl overflow-hidden bg-black/40 border border-white/10 hover:border-[var(--accent)]/60 transition-colors"
                >
                  <button
                    type="button"
                    class="w-full h-full cursor-pointer block"
                    onclick={() => {
                      const src = resolveMediaSrc(shot.path);
                      if (src)
                        shotLightbox = {
                          title: shot.caption,
                          src,
                          rawPath: shot.path,
                        };
                    }}
                  >
                    <img
                      src={resolveMediaSrc(shot.path)}
                      alt={shot.caption}
                      loading="lazy"
                      decoding="async"
                      class="w-full h-full object-cover"
                    />
                  </button>

                  <span
                    class="absolute top-1.5 left-1.5 text-[9px] font-bold uppercase px-1.5 py-0.5 rounded bg-black/75 text-white/85 pointer-events-none"
                  >
                    {shot.source === "achievement"
                      ? lang === "ru"
                        ? "Ачивка"
                        : "Ach"
                      : shot.source}
                  </span>

                  <button
                    type="button"
                    class="opacity-0 group-hover:opacity-100 transition-opacity absolute top-1.5 right-1.5 p-1.5 rounded-lg bg-black/80 hover:bg-[var(--accent)] hover:text-black text-white cursor-pointer"
                    title={lang === "ru" ? "Копировать в буфер (wl-copy)" : "Copy to clipboard"}
                    onclick={(e) => {
                      e.stopPropagation();
                      handleCopyScreenshot(shot.path);
                    }}
                  >
                    <Copy class="w-3 h-3" />
                  </button>
                </div>
              {/each}
            </div>
          </section>
        {/if}
      </div>

      <!-- Right 1/3: Activity Chart + Prefix Tools & Btrfs Snapshots -->
      <div class="flex flex-col gap-6">
        <section class="glass-panel rounded-2xl p-5 flex flex-col gap-4">
          <div class="flex items-center gap-2 text-sm font-semibold">
            <Clock class="w-4 h-4 text-[var(--accent)]" />
            <span>{t(lang, "activityHistory")}</span>
          </div>

          <div class="h-28 flex items-end gap-1.5 pt-2">
            {#each activityBars as bar}
              <div class="flex-1 flex flex-col items-center gap-1 h-full justify-end">
                <div
                  class="w-full rounded-t-md transition-all"
                  title="{bar.label}: {bar.mins} min"
                  style="height: {Math.max(6, bar.pct)}%; background: {bar.mins > 0
                    ? 'rgb(var(--rgb-primary))'
                    : 'rgba(var(--rgb-outline), 0.22)'};"
                ></div>
              </div>
            {/each}
          </div>

          {#if sessions.length === 0}
            <div class="text-xs text-[var(--text-secondary)]">{t(lang, "noSessions")}</div>
          {:else}
            <div class="flex flex-col gap-1.5 max-h-36 overflow-y-auto">
              {#each sessions.slice(0, 6) as s}
                <div class="flex items-center justify-between text-xs text-[var(--text-secondary)] py-1 border-b border-white/5">
                  <span>{formatRelativeDate(s.startedAt, lang)}</span>
                  <span class="font-medium text-white/85">
                    {formatPlaytime(Math.max(0, s.endedAt - s.startedAt), lang)}
                  </span>
                </div>
              {/each}
            </div>
          {/if}
        </section>

        {#if activeTarget}
          <section class="glass-panel rounded-2xl p-5 flex flex-col gap-4">
            <div class="flex items-center justify-between">
              <div class="flex items-center gap-2 text-sm font-semibold">
                <Wrench class="w-4 h-4 text-[var(--accent)]" />
                <span>{activeTarget.label} ({activeTarget.runnerType})</span>
              </div>
              <button
                type="button"
                class="text-[11px] text-[var(--accent)] hover:underline cursor-pointer"
                onclick={() => (showConfigModal = true)}
              >
                {lang === "ru" ? "Настроить" : "Configure"}
              </button>
            </div>

            {#if activeTarget.installDir}
              <div class="flex items-center gap-2">
                <button
                  type="button"
                  class="flex-1 min-w-0 glass-pill px-3 py-2 rounded-xl text-xs flex items-center gap-2 truncate cursor-pointer"
                  onclick={() => activeTarget.installDir && api.openLocalPath(activeTarget.installDir)}
                >
                  <FolderOpen class="w-3.5 h-3.5 shrink-0 text-[var(--accent)]" />
                  <span class="truncate">{activeTarget.installDir}</span>
                </button>
                {#if activeTarget.runnerType !== "steam" && activeTarget.runnerType !== "prism"}
                  <button
                    type="button"
                    class="glass-pill px-2.5 py-2 rounded-xl text-[11px] flex items-center gap-1 shrink-0 cursor-pointer"
                    title={lang === "ru" ? "Переместить игру на другой диск" : "Move game to another disk"}
                    onclick={async () => {
                      uiAudio.playClick();
                      libraryDisks = await api.listLibraryDisks();
                      showMoveDiskModal = true;
                    }}
                  >
                    <HardDrive class="w-3.5 h-3.5 text-[var(--accent)]" />
                    <span>{lang === "ru" ? "Диск" : "Move"}</span>
                  </button>
                {/if}
              </div>
            {/if}

            {#if activeTarget.runnerType === "umu" && activeTarget.winePrefix}
              <!-- Prefix Utilities -->
              <div class="grid grid-cols-2 gap-2 text-[11px]">
                <button type="button" class="glass-pill py-2 px-2.5 rounded-xl flex items-center gap-1.5 cursor-pointer" onclick={() => invokePrefixTool("kitty")}>
                  <Terminal class="w-3.5 h-3.5 text-[var(--accent)]" /> kitty
                </button>
                <button type="button" class="glass-pill py-2 px-2.5 rounded-xl flex items-center gap-1.5 cursor-pointer" onclick={() => invokePrefixTool("winecfg")}>
                  <Settings class="w-3.5 h-3.5 text-[var(--accent)]" /> winecfg
                </button>
                <button type="button" class="glass-pill py-2 px-2.5 rounded-xl flex items-center gap-1.5 cursor-pointer" onclick={() => invokePrefixTool("winetricks")}>
                  <Wrench class="w-3.5 h-3.5 text-[var(--accent)]" /> winetricks
                </button>
                <button type="button" class="glass-pill py-2 px-2.5 rounded-xl flex items-center gap-1.5 cursor-pointer" onclick={() => invokePrefixTool("regedit")}>
                  regedit
                </button>
                <button type="button" class="glass-pill py-2 px-2.5 rounded-xl flex items-center gap-1.5 cursor-pointer" onclick={() => invokePrefixTool("taskmgr")}>
                  taskmgr
                </button>
                <button type="button" class="glass-pill py-2 px-2.5 rounded-xl flex items-center gap-1.5 cursor-pointer" onclick={() => invokePrefixTool("saves_dir")}>
                  <FolderOpen class="w-3.5 h-3.5" /> {lang === "ru" ? "Сейвы" : "Saves"}
                </button>
                <button type="button" class="glass-pill py-2 px-2.5 rounded-xl flex items-center gap-1.5 cursor-pointer" onclick={() => invokePrefixTool("prefix_dir")}>
                  <FolderOpen class="w-3.5 h-3.5" /> {lang === "ru" ? "Префикс" : "Prefix"}
                </button>
                <button type="button" class="glass-pill py-2 px-2.5 rounded-xl text-red-300 hover:bg-red-500/20 flex items-center gap-1.5 cursor-pointer" onclick={() => invokePrefixTool("wineserver_kill")}>
                  <Skull class="w-3.5 h-3.5" /> wineserver -k
                </button>
              </div>

              <!-- Btrfs Zero-Copy Snapshots -->
              {#if prefixStatus}
                <div class="pt-3 border-t border-white/10 flex flex-col gap-2.5 text-xs">
                  <div class="flex items-center justify-between">
                    <span class="font-semibold flex items-center gap-1.5">
                      <Camera class="w-3.5 h-3.5 text-[var(--accent)]" />
                      {lang === "ru" ? "Снапшоты префикса" : "Prefix Snapshots"}
                    </span>
                    <span
                      class="text-[10px] px-2 py-0.5 rounded-full font-semibold"
                      style={prefixStatus.isBtrfs
                        ? "background: rgba(94, 242, 165, 0.16); color: #5ef2a5;"
                        : "background: rgba(255,255,255,0.08); color: var(--text-secondary);"}
                    >
                      {prefixStatus.isBtrfs ? "Btrfs ⚡ zero-copy" : prefixStatus.fsType}
                    </span>
                  </div>

                  {#if prefixStatus.isBtrfs}
                    <form
                      class="flex gap-1.5"
                      onsubmit={(e) => {
                        e.preventDefault();
                        handleCreateSnapshot();
                      }}
                    >
                      <input
                        type="text"
                        bind:value={snapLabel}
                        placeholder={lang === "ru" ? "Метка (до модов)..." : "Label..."}
                        class="flex-1 px-2.5 py-1.5 rounded-lg bg-black/30 border border-white/10 text-[11px] focus:outline-none focus:border-[var(--accent)]"
                      />
                      <button
                        type="submit"
                        disabled={snapBusy || !prefixStatus.exists}
                        class="glass-pill px-3 py-1.5 rounded-lg text-[11px] font-medium cursor-pointer disabled:opacity-40"
                      >
                        + Snap
                      </button>
                    </form>

                    {#if prefixStatus.snapshots.length > 0}
                      <div class="flex flex-col gap-1.5 max-h-32 overflow-y-auto">
                        {#each prefixStatus.snapshots as snap (snap.id)}
                          <div class="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-black/25 text-[11px]">
                            <span class="truncate">{snap.label}</span>
                            <div class="flex items-center gap-1 shrink-0">
                              <button
                                type="button"
                                disabled={snapBusy}
                                class="p-1 rounded hover:bg-white/10 text-[var(--accent)] cursor-pointer"
                                title={lang === "ru" ? "Откатить к снапшоту" : "Restore snapshot"}
                                onclick={() => handleRestoreSnapshot(snap.id)}
                              >
                                <RotateCcw class="w-3.5 h-3.5" />
                              </button>
                              <button
                                type="button"
                                class="p-1 rounded hover:bg-red-500/20 text-red-400 cursor-pointer"
                                onclick={async () => {
                                  await api.deletePrefixSnapshot(game.id, snap.id);
                                  await refreshPrefixStatus();
                                }}
                              >
                                <Trash2 class="w-3.5 h-3.5" />
                              </button>
                            </div>
                          </div>
                        {/each}
                      </div>
                    {/if}
                  {/if}
                </div>
              {/if}
            {/if}
          </section>
        {/if}

        <!-- Save Backups Card (Ludusavi / Prefix tar.gz) -->
        {#if !isPrismGame}
          <section class="glass-panel rounded-2xl p-5 flex flex-col gap-3 text-xs">
            <div class="flex items-center justify-between gap-2">
              <div class="flex items-center gap-2 text-sm font-semibold">
                <Database class="w-4 h-4 text-[var(--accent)]" />
                <span>{lang === "ru" ? "Бэкап сейвов" : "Save Backups"}</span>
              </div>
              <button
                type="button"
                disabled={backupBusy}
                class="glass-pill px-3 py-1.5 rounded-xl text-[11px] font-medium cursor-pointer disabled:opacity-45"
                onclick={handleBackupSaves}
              >
                + {lang === "ru" ? "Бэкап сейчас" : "Backup Now"}
              </button>
            </div>

            {#if saveBackups.length === 0}
              <div class="text-[11px] text-[var(--text-secondary)]">
                {lang === "ru"
                  ? "Нет сохранённых копий (использует Ludusavi или авто-архив сейвов префикса)."
                  : "No save backups yet (uses Ludusavi CLI or automatic prefix save archive)."}
              </div>
            {:else}
              <div class="flex flex-col gap-1.5 max-h-36 overflow-y-auto">
                {#each saveBackups as bk (bk.id)}
                  <div class="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-black/25 text-[11px]">
                    <div class="min-w-0">
                      <div class="font-medium truncate">
                        {formatRelativeDate(bk.createdAt, lang)} • {formatBytes(bk.sizeBytes, lang)}
                      </div>
                      <div class="text-[10px] text-[var(--text-secondary)]">{bk.method}</div>
                    </div>
                    <div class="flex items-center gap-1 shrink-0">
                      <button
                        type="button"
                        disabled={backupBusy}
                        class="p-1 rounded hover:bg-white/10 text-[var(--accent)] cursor-pointer"
                        title={lang === "ru" ? "Восстановить сейвы" : "Restore saves"}
                        onclick={() => handleRestoreBackup(bk.id)}
                      >
                        <RotateCcw class="w-3.5 h-3.5" />
                      </button>
                      <button
                        type="button"
                        class="p-1 rounded hover:bg-red-500/20 text-red-400 cursor-pointer"
                        onclick={async () => {
                          await api.deleteSaveBackup(game.id, bk.id);
                          saveBackups = await api.listSaveBackups(game.id);
                        }}
                      >
                        <Trash2 class="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>
                {/each}
              </div>
            {/if}
          </section>
        {/if}
      </div>
    </div>
  </div>
</div>

<!-- Achievement Auto-Screenshot Lightbox -->
{#if shotLightbox}
  <div
    class="modal-backdrop-enter fixed inset-0 z-50 bg-black/85 backdrop-blur-md flex items-center justify-center p-8"
    role="dialog"
    aria-modal="true"
  >
    <div class="modal-card-enter glass-panel-strong max-w-4xl w-full rounded-3xl p-5 flex flex-col gap-3 shadow-2xl">
      <div class="flex items-center justify-between gap-3">
        <div class="text-sm font-bold flex items-center gap-2 min-w-0">
          <Camera class="w-4 h-4 text-[var(--accent)] shrink-0" />
          <span class="truncate">{shotLightbox.title}</span>
        </div>
        <div class="flex items-center gap-2 shrink-0 text-xs">
          {#if shotLightbox.rawPath}
            <button
              type="button"
              class="glass-pill px-3 py-1.5 rounded-xl flex items-center gap-1.5 cursor-pointer"
              onclick={() => shotLightbox?.rawPath && handleCopyScreenshot(shotLightbox.rawPath)}
            >
              <Copy class="w-3.5 h-3.5 text-[var(--accent)]" />
              <span>{lang === "ru" ? "Копировать" : "Copy"}</span>
            </button>
            <button
              type="button"
              class="glass-pill px-3 py-1.5 rounded-xl flex items-center gap-1.5 cursor-pointer"
              onclick={() =>
                shotLightbox?.rawPath &&
                api.openLocalPath(shotLightbox.rawPath).catch((e) => onNotify(String(e)))}
            >
              <FolderOpen class="w-3.5 h-3.5" />
              <span>{lang === "ru" ? "Папка" : "Folder"}</span>
            </button>
          {/if}
          <button
            type="button"
            class="p-1.5 rounded-xl hover:bg-white/10 cursor-pointer"
            onclick={() => (shotLightbox = null)}
          >
            <X class="w-4 h-4" />
          </button>
        </div>
      </div>
      <img
        src={shotLightbox.src}
        alt={shotLightbox.title}
        class="w-full max-h-[75vh] object-contain rounded-2xl border border-white/10"
      />
    </div>
  </div>
{/if}

<!-- In-app News Reader Modal -->
{#if activeNewsModal}
  <div
    class="modal-backdrop-enter fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-6"
    role="dialog"
    aria-modal="true"
  >
    <div class="modal-card-enter glass-panel-strong w-full max-w-2xl max-h-[82vh] rounded-3xl p-6 flex flex-col gap-4 shadow-2xl">
      <div class="flex items-start justify-between gap-4">
        <div class="flex flex-col gap-1">
          <span class="text-[11px] uppercase tracking-wider text-[var(--accent)] font-semibold">
            {activeNewsModal.feedLabel || "Steam News"} • {formatRelativeDate(activeNewsModal.date, lang)}
          </span>
          <h2 class="text-lg font-bold leading-snug">{activeNewsModal.title}</h2>
        </div>
        <button
          type="button"
          class="p-1.5 rounded-xl hover:bg-white/10 cursor-pointer shrink-0"
          onclick={() => {
            uiAudio.playBack();
            activeNewsModal = null;
          }}
        >
          <X class="w-4 h-4" />
        </button>
      </div>

      <div class="flex-1 overflow-y-auto text-sm text-white/85 leading-relaxed whitespace-pre-line pr-2">
        {activeNewsModal.contents}
      </div>

      <div class="flex justify-end gap-2.5 pt-3 border-t border-white/10">
        <button
          type="button"
          class="glass-pill px-4 py-2 rounded-xl text-xs cursor-pointer"
          onclick={() => {
            uiAudio.playBack();
            activeNewsModal = null;
          }}
        >
          {t(lang, "cancel")}
        </button>
        <button
          type="button"
          class="btn-primary px-5 py-2 rounded-xl text-xs flex items-center gap-2 cursor-pointer"
          onclick={() => {
            if (!activeNewsModal) return;
            uiAudio.playClick();
            api.openExternalUrl(activeNewsModal.url);
          }}
        >
          <ExternalLink class="w-3.5 h-3.5" />
          {lang === "ru" ? "Открыть в браузере" : "Open in Browser"}
        </button>
      </div>
    </div>
  </div>
{/if}

<!-- Launch Configuration & Presets Modal -->
{#if showConfigModal && activeTarget}
  <GameConfigModal
    target={activeTarget}
    gameTitle={game.title}
    {lang}
    {onNotify}
    onClose={() => (showConfigModal = false)}
    onSaved={async () => {
      await onRefresh();
      await refreshPrefixStatus();
    }}
  />
{/if}

<!-- Move Game to Another Disk Modal -->
{#if showMoveDiskModal && activeTarget}
  <div
    class="modal-backdrop-enter fixed inset-0 z-50 bg-black/75 backdrop-blur-sm flex items-center justify-center p-4"
    role="dialog"
    aria-modal="true"
  >
    <div class="modal-card-enter glass-panel-strong w-full max-w-lg rounded-3xl p-6 flex flex-col gap-4 shadow-2xl text-xs">
      <div class="flex items-center justify-between">
        <h2 class="text-base font-bold flex items-center gap-2">
          <HardDrive class="w-4 h-4 text-[var(--accent)]" />
          <span>{lang === "ru" ? "Переместить игру на другой диск" : "Move Game to Another Disk"}</span>
        </h2>
        <button type="button" class="p-1.5 rounded-xl hover:bg-white/10 cursor-pointer" onclick={() => (showMoveDiskModal = false)}>
          <X class="w-4 h-4" />
        </button>
      </div>

      <p class="text-[11px] text-[var(--text-secondary)]">
        {lang === "ru"
          ? "Выбери целевой диск/папку из Настроек (или укажи любую папку). Файлы будут скопированы с сохранением прав, пути в базе обновятся, а старая копия удалится."
          : "Pick a destination disk/folder. Files will be copied safely, database paths updated, and old copy removed."}
      </p>

      <div class="flex flex-col gap-2">
        {#each libraryDisks as disk (disk.path)}
          <button
            type="button"
            disabled={movingDisk}
            class="text-left p-3.5 rounded-2xl bg-black/30 hover:bg-black/50 border border-white/10 hover:border-[var(--accent)]/60 transition-all flex items-center justify-between gap-3 cursor-pointer disabled:opacity-50"
            onclick={async () => {
              movingDisk = true;
              try {
                const newPath = await api.moveGameToDisk(game.id, activeTarget.id, disk.path);
                uiAudio.playSuccess();
                onNotify(`${lang === "ru" ? "Перемещено в" : "Moved to"} ${newPath}`);
                await onRefresh();
                showMoveDiskModal = false;
              } catch (e) {
                onNotify(String(e));
              } finally {
                movingDisk = false;
              }
            }}
          >
            <div class="min-w-0">
              <div class="font-mono text-[11px] font-semibold truncate">{disk.path}</div>
              <div class="text-[10px] text-[var(--text-secondary)] mt-0.5">
                {lang === "ru" ? "Свободно:" : "Free:"} {formatBytes(disk.freeBytes, lang)} / {formatBytes(disk.totalBytes, lang)}
              </div>
            </div>
            <span class="text-[var(--accent)] font-semibold shrink-0">
              {movingDisk ? "..." : lang === "ru" ? "Перенести →" : "Move →"}
            </span>
          </button>
        {/each}
      </div>

      <div class="flex justify-between items-center pt-2 border-t border-white/10">
        <button
          type="button"
          disabled={movingDisk}
          class="glass-pill px-3.5 py-2 rounded-xl flex items-center gap-1.5 cursor-pointer"
          onclick={async () => {
            const p = await api.pickDirectory("Choose destination folder");
            if (typeof p !== "string") return;
            movingDisk = true;
            try {
              const newPath = await api.moveGameToDisk(game.id, activeTarget.id, p);
              uiAudio.playSuccess();
              onNotify(`${lang === "ru" ? "Перемещено в" : "Moved to"} ${newPath}`);
              await onRefresh();
              showMoveDiskModal = false;
            } catch (e) {
              onNotify(String(e));
            } finally {
              movingDisk = false;
            }
          }}
        >
          <FolderOpen class="w-3.5 h-3.5" />
          <span>{lang === "ru" ? "Другая папка..." : "Custom folder..."}</span>
        </button>

        <button
          type="button"
          class="glass-pill px-4 py-2 rounded-xl cursor-pointer"
          onclick={() => (showMoveDiskModal = false)}
        >
          {t(lang, "cancel")}
        </button>
      </div>
    </div>
  </div>
{/if}
