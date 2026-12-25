import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import type {
  AchievementItem,
  AchievementUnlockedEvent,
  AddLocalGameInput,
  AntiCheatInfo,
  AppSettings,
  AppUpdateInfo,
  Aria2Status,
  BulkArtProgress,
  BulkArtResult,
  Collection,
  CrashDiagnosisItem,
  DiskLibraryInfo,
  DownloadScanResult,
  DownloadSource,
  ExternalLauncherGame,
  FinalizedGameInstall,
  Game,
  GameConfigExport,
  GameLogLine,
  GameMetadataResult,
  GameStateEvent,
  GitSyncStatus,
  GlobalStats,
  InirPalette,
  InstalledExeCandidate,
  InstalledProton,
  InstallerStateEvent,
  LaunchPreset,
  MangoHudConfig,
  PinnedPatchInfo,
  PlaySession,
  PrefixSnapshot,
  PrefixStatus,
  PrismInstance,
  ProtonDbSummary,
  ProtonDownloadProgress,
  ProtonRelease,
  SaveBackupEntry,
  SavePresetInput,
  ScreenshotItem,
  ShaderCacheEntry,
  SourceSearchResult,
  SteamGridAsset,
  SteamNewsItem,
  StorageBreakdown,
  SyncSteamResult,
  TorrentFilesResult,
  UpdateTargetInput,
} from "./types";

export function resolveMediaSrc(pathOrUrl: string | null | undefined): string | null {
  if (!pathOrUrl) return null;
  if (
    pathOrUrl.startsWith("http://") ||
    pathOrUrl.startsWith("https://") ||
    pathOrUrl.startsWith("data:") ||
    pathOrUrl.startsWith("/assets/")
  ) {
    return pathOrUrl;
  }
  return convertFileSrc(pathOrUrl);
}

export const api = {
  getInirPalette: () => invoke<InirPalette>("get_inir_palette"),
  getSettings: () => invoke<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) => invoke<InirPalette>("save_settings", { settings }),

  listGames: () => invoke<Game[]>("list_games"),
  syncSteam: () => invoke<SyncSteamResult>("sync_steam"),
  addLocalGame: (input: AddLocalGameInput) => invoke<string>("add_local_game", { input }),
  launchGame: (gameId: string, targetId?: string | null, debugMode = false) =>
    invoke<number>("launch_game", { gameId, targetId: targetId ?? null, debugMode }),
  panicKillGame: (gameId: string) => invoke<number>("panic_kill_game", { gameId }),
  openLogWindow: (gameId: string) => invoke<void>("open_log_window", { gameId }),
  openLaunchSplash: (gameId: string, targetId?: string | null, subtitle?: string | null) =>
    invoke<void>("open_launch_splash", {
      gameId,
      targetId: targetId ?? null,
      subtitle: subtitle ?? null,
    }),
  closeLaunchSplash: () => invoke<void>("close_launch_splash"),
  getGameLogs: (gameId: string) => invoke<GameLogLine[]>("get_game_logs", { gameId }),
  clearGameLogs: (gameId: string) => invoke<void>("clear_game_logs", { gameId }),
  buildAiDebugPrompt: (gameId: string, lang: string) =>
    invoke<string>("build_ai_debug_prompt", { gameId, lang }),

  updateLaunchTarget: (input: UpdateTargetInput) => invoke<void>("update_launch_target", { input }),
  listPresets: () => invoke<LaunchPreset[]>("list_presets"),
  savePreset: (input: SavePresetInput) => invoke<LaunchPreset>("save_preset", { input }),
  deletePreset: (presetId: string) => invoke<void>("delete_preset", { presetId }),

  runPrefixTool: (gameId: string, targetId: string, tool: string) =>
    invoke<void>("run_prefix_tool", { gameId, targetId, tool }),
  getPrefixStatus: (gameId: string, prefixPath: string) =>
    invoke<PrefixStatus>("get_prefix_status", { gameId, prefixPath }),
  createPrefixSnapshot: (gameId: string, prefixPath: string, label: string) =>
    invoke<PrefixSnapshot>("create_prefix_snapshot", { gameId, prefixPath, label }),
  restorePrefixSnapshot: (gameId: string, prefixPath: string, snapshotId: string) =>
    invoke<void>("restore_prefix_snapshot", { gameId, prefixPath, snapshotId }),
  deletePrefixSnapshot: (gameId: string, snapshotId: string) =>
    invoke<void>("delete_prefix_snapshot", { gameId, snapshotId }),

  listShaderCaches: () => invoke<ShaderCacheEntry[]>("list_shader_caches"),
  clearShaderCache: (gameId: string) => invoke<number>("clear_shader_cache", { gameId }),

  listInstalledProtons: () => invoke<InstalledProton[]>("list_installed_protons"),
  fetchProtonReleases: (flavor: string) =>
    invoke<ProtonRelease[]>("fetch_proton_releases", { flavor }),
  installGeProton: (tagName: string, downloadUrl: string) =>
    invoke<string>("install_ge_proton", { tagName, downloadUrl }),
  removeInstalledProton: (path: string) => invoke<void>("remove_installed_proton", { path }),

  getMangoHudConfig: () => invoke<MangoHudConfig>("get_mangohud_config"),
  saveMangoHudConfig: (config: MangoHudConfig) =>
    invoke<string>("save_mangohud_config", { config }),

  setDefaultTarget: (gameId: string, targetId: string) =>
    invoke<void>("set_default_target", { gameId, targetId }),
  togglePinGame: (gameId: string) => invoke<boolean>("toggle_pin_game", { gameId }),
  toggleHideGame: (gameId: string) => invoke<boolean>("toggle_hide_game", { gameId }),
  deleteGame: (gameId: string) => invoke<void>("delete_game", { gameId }),
  updateGameArt: (
    gameId: string,
    coverPath?: string | null,
    heroPath?: string | null,
    logoPath?: string | null
  ) =>
    invoke<void>("update_game_art", {
      gameId,
      coverPath: coverPath ?? null,
      heroPath: heroPath ?? null,
      logoPath: logoPath ?? null,
    }),
  updateHltb: (gameId: string, mainMin: number | null, extraMin: number | null) =>
    invoke<void>("update_hltb", { gameId, mainMin, extraMin }),

  listCollections: () => invoke<Collection[]>("list_collections"),
  createCollection: (name: string, icon?: string | null, filterJson?: string | null) =>
    invoke<Collection>("create_collection", {
      name,
      icon: icon ?? null,
      filterJson: filterJson ?? null,
    }),
  updateCollectionFilter: (collectionId: string, filterJson: string | null) =>
    invoke<void>("update_collection_filter", { collectionId, filterJson }),
  deleteCollection: (collectionId: string) =>
    invoke<void>("delete_collection", { collectionId }),
  toggleGameCollection: (gameId: string, collectionId: string) =>
    invoke<boolean>("toggle_game_collection", { gameId, collectionId }),
  addGameTag: (gameId: string, tag: string) => invoke<void>("add_game_tag", { gameId, tag }),
  removeGameTag: (gameId: string, tag: string) => invoke<void>("remove_game_tag", { gameId, tag }),

  listPlaySessions: (gameId?: string | null) =>
    invoke<PlaySession[]>("list_play_sessions", { gameId: gameId ?? null }),
  listRunningGames: () => invoke<string[]>("list_running_games"),

  listPrismInstances: () => invoke<PrismInstance[]>("list_prism_instances"),
  launchPrismInstance: (instanceId: string) =>
    invoke<number>("launch_prism_instance", { instanceId }),
  openPrismSettings: (instanceId: string) => invoke<void>("open_prism_settings", { instanceId }),

  listGameAchievements: (gameId: string) =>
    invoke<AchievementItem[]>("list_game_achievements", { gameId }),
  syncGameAchievements: (gameId: string) =>
    invoke<AchievementItem[]>("sync_game_achievements", { gameId }),
  setAchievementManual: (gameId: string, apiName: string, unlocked: boolean) =>
    invoke<void>("set_achievement_manual", { gameId, apiName, unlocked }),
  testAchievementNotification: (kind: "normal" | "rare" | "platinum") =>
    invoke<void>("test_achievement_notification", { kind }),

  listSaveBackups: (gameId: string) => invoke<SaveBackupEntry[]>("list_save_backups", { gameId }),
  backupGameSaves: (gameId: string) => invoke<SaveBackupEntry>("backup_game_saves", { gameId }),
  restoreSaveBackup: (gameId: string, backupId: string) =>
    invoke<void>("restore_save_backup", { gameId, backupId }),
  deleteSaveBackup: (gameId: string, backupId: string) =>
    invoke<void>("delete_save_backup", { gameId, backupId }),

  getGlobalStats: () => invoke<GlobalStats>("get_global_stats"),

  getAria2Status: () => invoke<Aria2Status>("get_aria2_status"),
  addDownloadUri: (uri: string, destDir?: string | null, subdirName?: string | null) =>
    invoke<string>("add_download_uri", {
      uri,
      destDir: destDir ?? null,
      subdirName: subdirName ?? null,
    }),
  pauseDownload: (gid: string) => invoke<void>("pause_download", { gid }),
  resumeDownload: (gid: string) => invoke<void>("resume_download", { gid }),
  removeDownload: (gid: string) => invoke<void>("remove_download", { gid }),
  setDownloadSpeedLimits: (maxDownKbps: number, maxUpKbps: number) =>
    invoke<void>("set_download_speed_limits", { maxDownKbps, maxUpKbps }),

  listDownloadSources: () => invoke<DownloadSource[]>("list_download_sources"),
  addDownloadSource: (url: string) => invoke<DownloadSource>("add_download_source", { url }),
  refreshDownloadSources: () => invoke<DownloadSource[]>("refresh_download_sources"),
  deleteDownloadSource: (sourceId: string) =>
    invoke<void>("delete_download_source", { sourceId }),
  searchDownloadSources: (
    query: string,
    sortBy = "relevance",
    sourceId?: string | null
  ) =>
    invoke<SourceSearchResult>("search_download_sources", {
      query,
      sortBy,
      sourceId: sourceId ?? null,
    }),
  parseTorrentFile: (path: string) =>
    invoke<TorrentFilesResult>("parse_torrent_file", { path }),
  addTorrentFileSelected: (
    torrentPath: string,
    destDir: string | null,
    selectedIndices: number[]
  ) =>
    invoke<string>("add_torrent_file_selected", {
      torrentPath,
      destDir,
      selectedIndices,
    }),
  prepareMagnetFiles: (uri: string, destDir?: string | null, subdirName?: string | null) =>
    invoke<string>("prepare_magnet_files", {
      uri,
      destDir: destDir ?? null,
      subdirName: subdirName ?? null,
    }),
  pollTorrentFiles: (gid: string) =>
    invoke<TorrentFilesResult>("poll_torrent_files", { gid }),
  applyTorrentFileSelection: (gid: string, selectedIndices: number[], resume: boolean) =>
    invoke<void>("apply_torrent_file_selection", { gid, selectedIndices, resume }),
  scanDownloadDir: (dir: string) =>
    invoke<DownloadScanResult>("scan_download_dir", { dir }),
  runSetupInstaller: (
    installerExe: string,
    gameTitle: string,
    winePrefix: string,
    protonVersion?: string | null,
    installDestDir?: string | null
  ) =>
    invoke<string>("run_setup_installer", {
      installerExe,
      gameTitle,
      winePrefix,
      protonVersion: protonVersion ?? null,
      installDestDir: installDestDir ?? null,
    }),
  cancelSetupInstaller: (sessionId: string) =>
    invoke<void>("cancel_setup_installer", { sessionId }),
  scanInstalledGameExes: (winePrefix: string, extraDir?: string | null) =>
    invoke<InstalledExeCandidate[]>("scan_installed_game_exes", {
      winePrefix,
      extraDir: extraDir ?? null,
    }),
  cleanupInstallerDir: (path: string) =>
    invoke<number>("cleanup_installer_dir", { path }),
  finalizeDownloadedGame: (
    stagingDir: string,
    exePath: string,
    cleanTitle: string,
    destGamesRoot?: string | null
  ) =>
    invoke<FinalizedGameInstall>("finalize_downloaded_game", {
      stagingDir,
      exePath,
      cleanTitle,
      destGamesRoot: destGamesRoot ?? null,
    }),
  extractDownloadArchive: (dir: string) => invoke<number>("extract_download_archive", { dir }),
  scanDownloadExecutables: (dir: string) => invoke<string[]>("scan_download_executables", { dir }),

  listLibraryDisks: () => invoke<DiskLibraryInfo[]>("list_library_disks"),
  moveGameToDisk: (gameId: string, targetId: string, destRoot: string) =>
    invoke<string>("move_game_to_disk", { gameId, targetId, destRoot }),

  getGitSyncStatus: () => invoke<GitSyncStatus>("get_git_sync_status"),
  gitSyncInit: (repoUrl: string) => invoke<GitSyncStatus>("git_sync_init", { repoUrl }),
  gitSyncNow: () => invoke<GitSyncStatus>("git_sync_now"),
  gitSyncPullSaves: () => invoke<number>("git_sync_pull_saves"),
  listGameScreenshots: (gameId: string) =>
    invoke<ScreenshotItem[]>("list_game_screenshots", { gameId }),
  copyImageToClipboard: (path: string) =>
    invoke<void>("copy_image_to_clipboard", { path }),
  checkPinnedGamePatches: () => invoke<PinnedPatchInfo[]>("check_pinned_game_patches"),
  markPatchSeen: (gameId: string, newsGid: string) =>
    invoke<void>("mark_patch_seen", { gameId, newsGid }),
  checkAppUpdate: () => invoke<AppUpdateInfo>("check_app_update"),

  fetchSteamNews: (appId: string) => invoke<SteamNewsItem[]>("fetch_steam_news", { appId }),
  fetchProtonDb: (gameId: string, appId: string) =>
    invoke<ProtonDbSummary>("fetch_protondb", { gameId, appId }),
  searchSteamGridDb: (
    query: string,
    steamAppId: string | null,
    kind: "grids" | "heroes" | "logos"
  ) => invoke<SteamGridAsset[]>("search_steamgriddb", { query, steamAppId, kind }),
  fetchGameMetadata: (gameId: string) =>
    invoke<GameMetadataResult>("fetch_game_metadata", { gameId }),
  extractCoverColor: (source: string) => invoke<string>("extract_cover_color", { source }),
  fetchAntiCheatInfo: (title: string, steamAppId?: string | null) =>
    invoke<AntiCheatInfo | null>("fetch_anticheat_info", {
      title,
      steamAppId: steamAppId ?? null,
    }),
  diagnoseGameLogs: (gameId: string, lang: string) =>
    invoke<CrashDiagnosisItem[]>("diagnose_game_logs", { gameId, lang }),
  installWinetricksVerb: (gameId: string, verb: string) =>
    invoke<void>("install_winetricks_verb", { gameId, verb }),
  exportGameConfig: (filePath: string, config: GameConfigExport) =>
    invoke<void>("export_game_config", { filePath, config }),
  importGameConfig: (filePath: string) =>
    invoke<GameConfigExport>("import_game_config", { filePath }),
  analyzeStorage: () => invoke<StorageBreakdown>("analyze_storage"),
  deleteOrphanedPrefix: (path: string) => invoke<number>("delete_orphaned_prefix", { path }),
  scanExternalLaunchers: () => invoke<ExternalLauncherGame[]>("scan_external_launchers"),
  importExternalGames: (items: ExternalLauncherGame[]) =>
    invoke<number>("import_external_games", { items }),
  autoFetchGameArt: (gameId: string) => invoke<boolean>("auto_fetch_game_art", { gameId }),
  autoFetchAllArt: () => invoke<BulkArtResult>("auto_fetch_all_art"),

  onBulkArtProgress: (cb: (p: BulkArtProgress) => void): Promise<UnlistenFn> =>
    listen<BulkArtProgress>("art:bulk-progress", (e) => cb(e.payload)),
  onInirThemeUpdated: (cb: (palette: InirPalette) => void): Promise<UnlistenFn> =>
    listen<InirPalette>("theme:inir-updated", (e) => cb(e.payload)),
  onGameState: (cb: (evt: GameStateEvent) => void): Promise<UnlistenFn> =>
    listen<GameStateEvent>("game:state", (e) => cb(e.payload)),
  onGameLog: (cb: (entry: GameLogLine) => void): Promise<UnlistenFn> =>
    listen<GameLogLine>("game:log", (e) => cb(e.payload)),
  onProtonDownloadProgress: (cb: (p: ProtonDownloadProgress) => void): Promise<UnlistenFn> =>
    listen<ProtonDownloadProgress>("proton:download-progress", (e) => cb(e.payload)),
  onAchievementUnlocked: (cb: (e: AchievementUnlockedEvent) => void): Promise<UnlistenFn> =>
    listen<AchievementUnlockedEvent>("achievement:unlocked", (e) => cb(e.payload)),
  onInstallerState: (cb: (e: InstallerStateEvent) => void): Promise<UnlistenFn> =>
    listen<InstallerStateEvent>("installer:state", (e) => cb(e.payload)),

  pickFile: (title: string, extensions?: string[]) =>
    openDialog({
      title,
      multiple: false,
      directory: false,
      filters: extensions ? [{ name: title, extensions }] : undefined,
    }),
  saveFile: (title: string, defaultPath: string, extensions?: string[]) =>
    saveDialog({
      title,
      defaultPath,
      filters: extensions ? [{ name: title, extensions }] : undefined,
    }),
  pickDirectory: (title: string) =>
    openDialog({
      title,
      multiple: false,
      directory: true,
    }),
  openExternalUrl: (url: string) => invoke<void>("open_external", { target: url }),
  openLocalPath: (path: string) => invoke<void>("open_external", { target: path }),
  setAudioVizEnabled: (enabled: boolean) => invoke<void>("set_audio_viz_enabled", { enabled }),
  onAudioSpectrum: (cb: (bands: number[]) => void) =>
    listen<number[]>("audio:spectrum", (e) => cb(e.payload)),
};
