<script lang="ts">
  import { Trash2 } from "lucide-svelte";
  import { onMount } from "svelte";
  import AddGameModal from "./components/AddGameModal.svelte";
  import ArtModal from "./components/ArtModal.svelte";
  import DownloadsView from "./components/DownloadsView.svelte";
  import FpsOverlay from "./components/FpsOverlay.svelte";
  import GameDetailView from "./components/GameDetailView.svelte";
  import InstallerWizardModal from "./components/InstallerWizardModal.svelte";
  import LaunchOverlay from "./components/LaunchOverlay.svelte";
  import LibraryView from "./components/LibraryView.svelte";
  import LogWindow from "./components/LogWindow.svelte";
  import SettingsView from "./components/SettingsView.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import StatsView from "./components/StatsView.svelte";
  import ToolsView from "./components/ToolsView.svelte";
  import { api, resolveMediaSrc } from "./lib/api";
  import { uiAudio } from "./lib/audio";
  import { t } from "./lib/i18n";
  import type { SmartFilterConfig } from "./lib/smartFilters";
  import {
    applyInirPalette,
    applyMotionPreset,
    resolveAmbientColorForGame,
    setDynamicAmbientColor,
  } from "./lib/theme";
  import type {
    AddLocalGameInput,
    AppSettings,
    BulkArtProgress,
    Collection,
    Game,
    InirPalette,
    NavSection,
    PinnedPatchInfo,
    PrismInstance,
  } from "./lib/types";

  // Check if this WebviewWindow was spawned as a dedicated Debug Log Window
  const urlParams =
    typeof window !== "undefined" ? new URLSearchParams(window.location.search) : null;
  const isLogWindow = urlParams?.get("window") === "logs";
  const logWindowGameId = urlParams?.get("gameId") ?? "";
  const logWindowTitle = urlParams?.get("title") ?? logWindowGameId;

  let activeSection = $state<NavSection>("library");
  let selectedCollectionId = $state<string | null>(null);
  let selectedGameId = $state<string | null>(null);

  let games = $state<Game[]>([]);
  let collections = $state<Collection[]>([]);
  let prismInstances = $state<PrismInstance[]>([]);
  let runningGameIds = $state<Set<string>>(new Set());
  let runningStartedAt = $state<Record<string, number>>({});
  let liveNowMs = $state(Date.now());
  let pinnedPatches = $state<Record<string, PinnedPatchInfo>>({});
  let syncing = $state(false);

  const activeRunningGame = $derived.by(() => {
    for (const id of runningGameIds) {
      const found = games.find((g) => g.id === id);
      if (found) return found;
    }
    return null;
  });

  const runningElapsedSec = $derived.by(() => {
    if (!activeRunningGame) return 0;
    const started = runningStartedAt[activeRunningGame.id];
    if (!started) return 0;
    return Math.max(0, Math.floor((liveNowMs - started) / 1000));
  });
  let bulkArtBusy = $state(false);
  let bulkArtProgress = $state<BulkArtProgress | null>(null);
  let showAddModal = $state(false);
  let showManualInstallerWizard = $state(false);
  let addPrefillTitle = $state("");
  let addPrefillExe = $state("");
  let artModalGame = $state<Game | null>(null);
  let pendingDeleteCol = $state<Collection | null>(null);
  let launchOverlay = $state<{
    gameId: string;
    targetId: string | null;
    subtitle: string | null;
    status: "starting" | "running" | "error";
    errorMessage: string | null;
  } | null>(null);
  let launchHideTimer: ReturnType<typeof setTimeout> | null = null;
  let toast = $state<string | null>(null);

  const launchOverlayGame = $derived(
    launchOverlay ? games.find((g) => g.id === launchOverlay!.gameId) ?? null : null
  );
  const launchOverlayTarget = $derived.by(() => {
    if (!launchOverlay || !launchOverlayGame) return null;
    return (
      launchOverlayGame.targets.find((t) => t.id === launchOverlay!.targetId) ??
      launchOverlayGame.targets[0] ??
      null
    );
  });

  function scheduleLaunchOverlayHide(delayMs: number) {
    if (launchHideTimer) clearTimeout(launchHideTimer);
    launchHideTimer = setTimeout(() => {
      launchOverlay = null;
      launchHideTimer = null;
    }, delayMs);
  }

  let palette = $state<InirPalette>({
    source: "default",
    sourcePath: null,
    primary: "#b497ff",
    onPrimary: "#1a112e",
    primaryContainer: "#3c2b6b",
    secondary: "#8ab4f8",
    tertiary: "#f28b82",
    surface: "#0d0e14",
    surfaceDim: "#090a0f",
    surfaceContainerLow: "#12141d",
    surfaceContainer: "#181b26",
    surfaceContainerHigh: "#202433",
    surfaceContainerHighest: "#2a2f42",
    onSurface: "#eceef7",
    onSurfaceVariant: "#9ea5bd",
    outline: "#49506a",
    outlineVariant: "#2b3044",
    error: "#ff6b7a",
  });

  let settings = $state<AppSettings>({
    language: "ru",
    uiSoundsEnabled: true,
    uiSoundsVolume: 0.45,
    glassOpacity: 0.82,
    inirColorsPath: "",
    steamApiKey: "",
    steamId: "",
    steamPath: "",
    steamgriddbApiKey: "",
    prismBinaryPath: "",
    prismDataDir: "",
    defaultUseGamemode: true,
    discordRpcEnabled: true,
    achNotificationsEnabled: true,
    achAutoScreenshot: true,
    achSoundNormal: "",
    achSoundRare: "",
    achSoundPlatinum: "",
    autoBackupSaves: true,
    saveBackupKeepCount: 5,
    autoPauseDownloadsInGame: true,
    downloadMaxDownKbps: 0,
    downloadMaxUpKbps: 0,
    defaultDownloadDir: "",
    defaultInstallDir: "",
    libraryDisks: [],
    gitSyncRepoUrl: "",
    gitSyncIncludeSecrets: true,
    gitSyncIncludeSaves: true,
    gitSyncAutoPushSaves: false,
    animationPreset: "ps4",
    showFpsOverlay: false,
    dynamicAmbientEnabled: true,
    soundPack: "ps4",
    ambientMusicEnabled: false,
    ambientMusicVolume: 0.25,
  });

  const selectedGame = $derived(
    selectedGameId ? games.find((g) => g.id === selectedGameId) ?? null : null
  );
  const viewTransitionKey = $derived(
    activeSection === "library" && selectedGame
      ? `game:${selectedGame.id}`
      : `section:${activeSection}:${selectedCollectionId ?? "all"}`
  );

  function showToast(msg: string) {
    toast = msg;
    setTimeout(() => {
      if (toast === msg) toast = null;
    }, 3600);
  }

  async function refreshAll() {
    // Sync Prism instances first so the Minecraft Library card is always up-to-date
    const p = await api.listPrismInstances();
    const [g, c, r] = await Promise.all([
      api.listGames(),
      api.listCollections(),
      api.listRunningGames(),
    ]);
    prismInstances = p;
    games = g;
    collections = c;
    runningGameIds = new Set(r);
    const now = Date.now();
    const nextStarted = { ...runningStartedAt };
    for (const rid of r) {
      if (!nextStarted[rid]) nextStarted[rid] = now;
    }
    for (const k of Object.keys(nextStarted)) {
      if (!runningGameIds.has(k)) delete nextStarted[k];
    }
    runningStartedAt = nextStarted;
  }

  async function handleSyncSteam() {
    syncing = true;
    try {
      const res = await api.syncSteam();
      await refreshAll();
      uiAudio.playSuccess();
      showToast(
        settings.language === "ru"
          ? `Steam: +${res.imported} новых, ${res.updated} обновлено (всего ${res.totalSteamGames})`
          : `Steam: +${res.imported} imported, ${res.updated} updated (${res.totalSteamGames} total)`
      );
    } catch (e) {
      showToast(String(e));
    } finally {
      syncing = false;
    }
  }

  async function handleLaunchGame(gameId: string, targetId?: string | null, debugMode = false) {
    if (launchHideTimer) {
      clearTimeout(launchHideTimer);
      launchHideTimer = null;
    }
    const g = games.find((x) => x.id === gameId);
    const chosenTarget =
      g?.targets.find((t) => t.id === targetId) ??
      g?.targets.find((t) => t.id === g.defaultTargetId) ??
      g?.targets[0] ??
      null;

    launchOverlay = {
      gameId,
      targetId: chosenTarget?.id ?? targetId ?? null,
      subtitle: debugMode ? (settings.language === "ru" ? "Режим дебага (PROTON_LOG=1)" : "Debug mode") : null,
      status: "starting",
      errorMessage: null,
    };

    try {
      await api.launchGame(gameId, targetId, debugMode);
      await refreshAll();
      if (launchOverlay && launchOverlay.gameId === gameId) {
        if (chosenTarget?.runnerType === "steam") {
          launchOverlay = { ...launchOverlay, status: "running" };
          scheduleLaunchOverlayHide(1800);
        } else if (runningGameIds.has(gameId)) {
          launchOverlay = { ...launchOverlay, status: "running" };
          scheduleLaunchOverlayHide(1300);
        }
      }
    } catch (e) {
      const msg = String(e);
      if (launchOverlay && launchOverlay.gameId === gameId) {
        launchOverlay = { ...launchOverlay, status: "error", errorMessage: msg };
      }
      showToast(msg);
    }
  }

  async function handlePanicKill(gameId: string) {
    try {
      const count = await api.panicKillGame(gameId);
      await refreshAll();
      showToast(
        settings.language === "ru"
          ? `Panic Kill: завершено процессов ${count} + wineserver -k`
          : `Panic Kill: terminated ${count} processes + wineserver -k`
      );
    } catch (e) {
      showToast(String(e));
    }
  }

  async function handleAddLocal(input: AddLocalGameInput) {
    const id = await api.addLocalGame(input);
    await refreshAll();
    selectedGameId = id;
    activeSection = "library";
    // Auto-dress ONLY this newly added game (cover, hero, logo, description, genres, year)
    api
      .autoFetchGameArt(id)
      .then((changed) => {
        if (changed) refreshAll();
      })
      .catch(() => {});
  }

  async function handleBulkFetchArt(silent = false) {
    if (bulkArtBusy) return;
    bulkArtBusy = true;
    bulkArtProgress = null;
    try {
      const res = await api.autoFetchAllArt();
      await refreshAll();
      if (!silent) {
        uiAudio.playSuccess();
        showToast(
          settings.language === "ru"
            ? `Библиотека оформлена: обновлено ${res.updated} из ${res.scanned} игр`
            : `Library art updated: ${res.updated} of ${res.scanned} games`
        );
      }
    } catch (e) {
      if (!silent) showToast(String(e));
    } finally {
      bulkArtBusy = false;
      bulkArtProgress = null;
    }
  }

  function syncAudioAndMotion(s: AppSettings, runningCount: number) {
    uiAudio.enabled = s.uiSoundsEnabled;
    uiAudio.volume = s.uiSoundsVolume;
    uiAudio.soundPack = s.soundPack ?? "ps4";
    uiAudio.configureAmbient(
      Boolean(s.ambientMusicEnabled),
      s.ambientMusicVolume ?? 0.25,
      runningCount > 0
    );
    applyMotionPreset(s.animationPreset ?? "ps4");
    if (!s.dynamicAmbientEnabled) {
      setDynamicAmbientColor(null);
    }
  }

  async function handleSaveSettings(next: AppSettings) {
    const prevSteamKey = settings.steamApiKey.trim();
    const prevSgdbKey = settings.steamgriddbApiKey.trim();
    const newPalette = await api.saveSettings(next);
    settings = next;
    palette = newPalette;
    syncAudioAndMotion(next, runningGameIds.size);
    applyInirPalette(palette, settings.glassOpacity);
    await refreshAll();

    const steamKeyAddedOrChanged =
      next.steamApiKey.trim().length > 0 && next.steamApiKey.trim() !== prevSteamKey;
    const sgdbKeyAddedOrChanged =
      next.steamgriddbApiKey.trim().length > 0 && next.steamgriddbApiKey.trim() !== prevSgdbKey;

    if (steamKeyAddedOrChanged && next.steamId.trim().length > 0) {
      await handleSyncSteam();
    }
    if (steamKeyAddedOrChanged || sgdbKeyAddedOrChanged) {
      handleBulkFetchArt(false);
    }
  }

  // 1-second session timer tick (runs ONLY while at least one game is active)
  $effect(() => {
    if (runningGameIds.size === 0) return;
    liveNowMs = Date.now();
    const id = setInterval(() => {
      liveNowMs = Date.now();
    }, 1000);
    return () => clearInterval(id);
  });

  // Soft "In-Game Aura": tint the app background with the running game's dominant cover color
  $effect(() => {
    if (!settings.dynamicAmbientEnabled) {
      setDynamicAmbientColor(null);
      return;
    }
    if (activeRunningGame) {
      const rawCover =
        activeRunningGame.coverPath ||
        (activeRunningGame.steamAppId
          ? `https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/${activeRunningGame.steamAppId}/library_600x900.jpg`
          : null);
      resolveAmbientColorForGame(activeRunningGame.id, rawCover, null, activeRunningGame.title)
        .then((rgb) => {
          if (activeRunningGame) setDynamicAmbientColor(rgb);
        })
        .catch(() => {});
    } else if (activeSection !== "library" || selectedGameId !== null) {
      setDynamicAmbientColor(null);
    }
  });

  $effect(() => {
    uiAudio.configureAmbient(
      Boolean(settings.ambientMusicEnabled),
      settings.ambientMusicVolume ?? 0.25,
      runningGameIds.size > 0
    );
  });

  onMount(() => {
    let unlistenTheme: (() => void) | null = null;
    let unlistenState: (() => void) | null = null;
    let unlistenAch: (() => void) | null = null;
    let unlistenBulkArt: (() => void) | null = null;

    (async () => {
      try {
        const [s, pal] = await Promise.all([api.getSettings(), api.getInirPalette()]);
        settings = s;
        palette = pal;
        syncAudioAndMotion(s, 0);
        applyInirPalette(pal, s.glassOpacity);

        unlistenTheme = await api.onInirThemeUpdated((updated) => {
          palette = updated;
          applyInirPalette(updated, settings.glassOpacity);
        });

        if (isLogWindow) return;

        unlistenBulkArt = await api.onBulkArtProgress((p) => {
          bulkArtProgress = p;
        });

        await refreshAll();
        if (games.length === 0) {
          await handleSyncSteam();
        }
        // Background check for new patches on pinned Steam games
        api
          .checkPinnedGamePatches()
          .then((list) => {
            const map: Record<string, PinnedPatchInfo> = {};
            for (const p of list) map[p.gameId] = p;
            pinnedPatches = map;
          })
          .catch(() => {});
        if (
          games.length > 0 &&
          typeof localStorage !== "undefined" &&
          localStorage.getItem("nopox_initial_art_dressed") !== "1"
        ) {
          localStorage.setItem("nopox_initial_art_dressed", "1");
          handleBulkFetchArt(true);
        }

        unlistenState = await api.onGameState((evt) => {
          const next = new Set(runningGameIds);
          const nextStarted = { ...runningStartedAt };
          if (evt.state === "running") {
            next.add(evt.gameId);
            if (!nextStarted[evt.gameId]) nextStarted[evt.gameId] = Date.now();
          }
          if (evt.state === "stopped" || evt.state === "crashed") {
            next.delete(evt.gameId);
            delete nextStarted[evt.gameId];
          }
          runningGameIds = next;
          runningStartedAt = nextStarted;
          if (launchOverlay && launchOverlay.gameId === evt.gameId) {
            if (evt.state === "running") {
              launchOverlay = { ...launchOverlay, status: "running" };
              scheduleLaunchOverlayHide(1300);
            } else if (evt.state === "crashed") {
              launchOverlay = {
                ...launchOverlay,
                status: "error",
                errorMessage:
                  settings.language === "ru"
                    ? "Игра завершилась с ошибкой — открыто окно логов"
                    : "Game exited with an error — Log Window opened",
              };
            }
          }
          if (evt.state === "crashed") {
            showToast(
              settings.language === "ru"
                ? "Игра быстро вылетела — открыто окно логов!"
                : "Game crashed quickly — Log Window opened!"
            );
          }
          if (evt.state === "stopped" || evt.state === "crashed") {
            refreshAll();
          }
        });

        unlistenAch = await api.onAchievementUnlocked((evt) => {
          const kind = evt.isPlatinum ? "platinum" : evt.isRare ? "rare" : "normal";
          const customPath =
            kind === "platinum"
              ? settings.achSoundPlatinum
              : kind === "rare"
                ? settings.achSoundRare
                : settings.achSoundNormal;
          uiAudio.playAchievement(kind, customPath ? resolveMediaSrc(customPath) : null);
          showToast(
            `${evt.isPlatinum ? "🏆 100% " : evt.isRare ? "✨ " : "🏅 "}${evt.displayName}`
          );
          if (evt.gameId !== "test") {
            refreshAll();
          }
        });
      } catch (e) {
        showToast(String(e));
      }
    })();

    return () => {
      unlistenTheme?.();
      unlistenState?.();
      unlistenAch?.();
      unlistenBulkArt?.();
    };
  });
</script>

<svelte:window
  oncontextmenu={(e) => {
    e.preventDefault();
  }}
  onkeydown={(e) => {
    if (e.key === "Escape" && pendingDeleteCol) {
      uiAudio.playBack();
      pendingDeleteCol = null;
    }
  }}
/>

{#if isLogWindow}
  <LogWindow gameId={logWindowGameId} gameTitle={logWindowTitle} lang={settings.language} />
{:else}
  <div class="app-shell w-screen h-screen flex overflow-hidden">
    <!-- Dual-layer GPU ambient crossfade -->
    <div class="ambient-layer ambient-layer-a"></div>
    <div class="ambient-layer ambient-layer-b"></div>

    <Sidebar
      {activeSection}
      {selectedCollectionId}
      {collections}
      {games}
      {palette}
      lang={settings.language}
      gamesCount={games.filter((g) => !g.isHidden).length}
      runningGame={activeRunningGame}
      {runningElapsedSec}
      onSelectSection={(sec) => {
        activeSection = sec;
        selectedGameId = null;
      }}
      onSelectCollection={(cid) => {
        selectedCollectionId = cid;
        selectedGameId = null;
      }}
      onCreateCollection={async (name) => {
        await api.createCollection(name);
        await refreshAll();
      }}
      onRequestDeleteCollection={(col) => {
        pendingDeleteCol = col;
      }}
      onOpenRunningGame={(gid) => {
        selectedGameId = gid;
        activeSection = "library";
      }}
      onOpenRunningLogs={(gid) => api.openLogWindow(gid).catch((e) => showToast(String(e)))}
      onPanicKillRunning={handlePanicKill}
    />

    <main class="flex-1 h-full overflow-hidden relative">
      {#key viewTransitionKey}
        <div
          class="{activeSection === 'library' && selectedGame
            ? 'game-open-enter'
            : 'page-enter'} h-full w-full overflow-hidden"
        >
          {#if activeSection === "library"}
            {#if selectedGame}
              <GameDetailView
                game={selectedGame}
                {collections}
                {prismInstances}
                isRunning={runningGameIds.has(selectedGame.id)}
                runningElapsedSec={runningGameIds.has(selectedGame.id) ? runningElapsedSec : 0}
                lang={settings.language}
                onBack={() => (selectedGameId = null)}
                onLaunch={(gid, tid) => handleLaunchGame(gid, tid, false)}
                onDebugLaunch={(gid, tid) => handleLaunchGame(gid, tid, true)}
                onPanicKill={handlePanicKill}
                onOpenLogs={(gid) => api.openLogWindow(gid).catch((e) => showToast(String(e)))}
                onLaunchPrism={async (id) => {
                  const inst = prismInstances.find((x) => x.id === id);
                  if (launchHideTimer) clearTimeout(launchHideTimer);
                  launchOverlay = {
                    gameId: selectedGame.id,
                    targetId: null,
                    subtitle: inst ? inst.name : null,
                    status: "starting",
                    errorMessage: null,
                  };
                  try {
                    await api.launchPrismInstance(id);
                    await refreshAll();
                    if (launchOverlay && launchOverlay.gameId === selectedGame.id) {
                      launchOverlay = { ...launchOverlay, status: "running" };
                      scheduleLaunchOverlayHide(1700);
                    }
                  } catch (e) {
                    const msg = String(e);
                    if (launchOverlay) {
                      launchOverlay = { ...launchOverlay, status: "error", errorMessage: msg };
                    }
                    showToast(msg);
                  }
                }}
                onOpenPrismSettings={async (id) => {
                  try {
                    await api.openPrismSettings(id);
                  } catch (e) {
                    showToast(String(e));
                  }
                }}
                onGoToSettings={() => {
                  selectedGameId = null;
                  activeSection = "settings";
                }}
                onRefresh={refreshAll}
                onOpenArtModal={(g) => (artModalGame = g)}
                onNotify={showToast}
              />
            {:else}
              <LibraryView
                {games}
                {collections}
                {selectedCollectionId}
                {runningGameIds}
                {pinnedPatches}
                lang={settings.language}
                dynamicAmbientEnabled={settings.dynamicAmbientEnabled}
                onOpenGame={(g) => {
                  selectedGameId = g.id;
                  const patch = pinnedPatches[g.id];
                  if (patch) {
                    api.markPatchSeen(g.id, patch.newsGid).catch(() => {});
                    const next = { ...pinnedPatches };
                    delete next[g.id];
                    pinnedPatches = next;
                  }
                }}
                onQuickPlay={(g) => handleLaunchGame(g.id, g.defaultTargetId, false)}
                onOpenAddModal={() => (showAddModal = true)}
                onSyncSteam={handleSyncSteam}
                onOpenArtModal={(g) => (artModalGame = g)}
                onTogglePin={async (gid) => {
                  await api.togglePinGame(gid);
                  await refreshAll();
                }}
                onToggleHide={async (gid) => {
                  await api.toggleHideGame(gid);
                  await refreshAll();
                }}
                onDeleteGame={async (gid) => {
                  await api.deleteGame(gid);
                  await refreshAll();
                }}
                onToggleGameCollection={async (gid, cid) => {
                  await api.toggleGameCollection(gid, cid);
                  await refreshAll();
                }}
                onCreateManualCollection={async (name) => {
                  const created = await api.createCollection(name, null, null);
                  await refreshAll();
                  return created.id;
                }}
                onCreateSmartCollection={async (name, filter: SmartFilterConfig) => {
                  const created = await api.createCollection(name, "smart", JSON.stringify(filter));
                  await refreshAll();
                  selectedCollectionId = created.id;
                  activeSection = "library";
                }}
                onUpdateSmartCollection={async (collectionId, filter: SmartFilterConfig) => {
                  await api.updateCollectionFilter(collectionId, JSON.stringify(filter));
                  await refreshAll();
                }}
              />
            {/if}
          {:else if activeSection === "stats"}
            <StatsView
              {games}
              {prismInstances}
              lang={settings.language}
              onOpenGame={(gid) => {
                selectedGameId = gid;
                activeSection = "library";
              }}
            />
          {:else if activeSection === "downloads"}
            <DownloadsView
              {settings}
              lang={settings.language}
              onNotify={showToast}
              onRefresh={refreshAll}
              onOpenSettings={() => {
                uiAudio.playClick();
                activeSection = "settings";
              }}
              onOpenGame={(gid) => {
                selectedGameId = gid;
                activeSection = "library";
              }}
              onOpenAddWithPrefill={(title, exePath) => {
                addPrefillTitle = title;
                addPrefillExe = exePath;
                showAddModal = true;
              }}
            />
          {:else if activeSection === "tools"}
            <ToolsView
              lang={settings.language}
              {syncing}
              onSyncSteam={handleSyncSteam}
              onNotify={showToast}
              onRefresh={refreshAll}
            />
          {:else}
            <SettingsView
              {settings}
              {palette}
              {bulkArtBusy}
              {bulkArtProgress}
              onSave={handleSaveSettings}
              onPreviewOpacity={(op) => applyInirPalette(palette, op)}
              onBulkFetchArt={() => handleBulkFetchArt(false)}
            />
          {/if}
        </div>
      {/key}

      {#if settings.showFpsOverlay}
        <FpsOverlay />
      {/if}

      {#if toast}
        <div
          class="modal-card-enter fixed bottom-6 right-6 z-50 glass-panel-strong px-4 py-3 rounded-2xl text-xs font-medium shadow-2xl border border-[var(--accent)]/40 max-w-md"
        >
          {toast}
        </div>
      {/if}
    </main>
  </div>

  {#if launchOverlay && launchOverlayGame}
    <LaunchOverlay
      game={launchOverlayGame}
      target={launchOverlayTarget}
      subtitle={launchOverlay.subtitle}
      status={launchOverlay.status}
      errorMessage={launchOverlay.errorMessage}
      lang={settings.language}
      onDismiss={() => {
        if (launchHideTimer) clearTimeout(launchHideTimer);
        launchOverlay = null;
      }}
      onOpenLogs={() =>
        launchOverlay && api.openLogWindow(launchOverlay.gameId).catch((e) => showToast(String(e)))}
      onCancelKill={() => {
        if (!launchOverlay) return;
        const gid = launchOverlay.gameId;
        if (launchHideTimer) clearTimeout(launchHideTimer);
        launchOverlay = null;
        handlePanicKill(gid);
      }}
    />
  {/if}

  {#if showAddModal}
    <AddGameModal
      lang={settings.language}
      initialTitle={addPrefillTitle}
      initialExePath={addPrefillExe}
      onClose={() => {
        showAddModal = false;
        addPrefillTitle = "";
        addPrefillExe = "";
      }}
      onOpenInstallerWizard={() => {
        showManualInstallerWizard = true;
      }}
      onSubmit={handleAddLocal}
    />
  {/if}

  {#if showManualInstallerWizard}
    <InstallerWizardModal
      initialInstallDestDir={settings.defaultInstallDir || settings.libraryDisks?.[0] || ""}
      lang={settings.language}
      onClose={() => (showManualInstallerWizard = false)}
      onAdded={refreshAll}
      onNotify={showToast}
    />
  {/if}

  {#if artModalGame}
    <ArtModal
      game={artModalGame}
      lang={settings.language}
      onClose={() => (artModalGame = null)}
      onUpdated={refreshAll}
    />
  {/if}

  {#if pendingDeleteCol}
    <div
      class="modal-backdrop-enter fixed inset-0 z-[90] bg-black/65 backdrop-blur-sm flex items-center justify-center p-4"
      role="dialog"
      aria-modal="true"
      tabindex="-1"
      onclick={(e) => {
        if (e.target === e.currentTarget) {
          uiAudio.playBack();
          pendingDeleteCol = null;
        }
      }}
      onkeydown={(e) => {
        if (e.key === "Escape") {
          uiAudio.playBack();
          pendingDeleteCol = null;
        }
      }}
    >
      <div class="modal-card-enter glass-panel-strong w-full max-w-sm rounded-3xl p-6 flex flex-col gap-4 shadow-2xl">
        <div class="flex items-center gap-2.5 text-sm font-bold text-red-300">
          <Trash2 class="w-4 h-4 shrink-0" />
          <span>{settings.language === "ru" ? "Удалить коллекцию?" : "Delete collection?"}</span>
        </div>
        <p class="text-xs text-[var(--text-secondary)] leading-relaxed">
          {settings.language === "ru"
            ? `Коллекция «${pendingDeleteCol.name}» будет удалена. Сами игры останутся в библиотеке.`
            : `Collection "${pendingDeleteCol.name}" will be removed. Your games will remain in the library.`}
        </p>
        <div class="flex justify-end gap-2.5 pt-2 border-t border-white/10 text-xs">
          <button
            type="button"
            class="glass-pill px-4 py-2 rounded-xl cursor-pointer"
            onclick={() => {
              uiAudio.playBack();
              pendingDeleteCol = null;
            }}
          >
            {t(settings.language, "cancel")}
          </button>
          <button
            type="button"
            class="px-4 py-2 rounded-xl font-semibold bg-red-500/85 hover:bg-red-500 text-white transition-colors cursor-pointer"
            onclick={async () => {
              if (!pendingDeleteCol) return;
              const cid = pendingDeleteCol.id;
              pendingDeleteCol = null;
              uiAudio.playClick();
              await api.deleteCollection(cid);
              if (selectedCollectionId === cid) selectedCollectionId = null;
              await refreshAll();
            }}
          >
            {settings.language === "ru" ? "Удалить" : "Delete"}
          </button>
        </div>
      </div>
    </div>
  {/if}
{/if}
