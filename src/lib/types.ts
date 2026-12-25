export interface GamescopeConfig {
  enabled: boolean;
  width: number | null;
  height: number | null;
  outWidth: number | null;
  outHeight: number | null;
  fpsLimit: number | null;
  fsr: boolean;
  hdr: boolean;
  adaptiveSync: boolean;
  fullscreen: boolean;
}

export interface GameLaunchTarget {
  id: string;
  gameId: string;
  label: string;
  runnerType: "steam" | "umu" | "native" | string;
  exePath: string | null;
  installDir: string | null;
  diskSizeBytes: number | null;
  winePrefix: string | null;
  protonVersion: string | null;
  envVars: Record<string, string>;
  dllOverrides: Record<string, string>;
  useGamemode: boolean;
  useWayland: boolean;
  gamescope: GamescopeConfig;
  isInstalled: boolean;
  customAchPath: string | null;
}

export interface UpdateTargetInput {
  targetId: string;
  label: string;
  exePath: string | null;
  winePrefix: string | null;
  protonVersion: string | null;
  envVars: Record<string, string>;
  dllOverrides: Record<string, string>;
  useGamemode: boolean;
  useWayland: boolean;
  gamescope: GamescopeConfig;
  customAchPath: string | null;
}

export interface LaunchPreset {
  id: string;
  name: string;
  envVars: Record<string, string>;
  dllOverrides: Record<string, string>;
  useGamemode: boolean;
  protonVersion: string | null;
}

export interface SavePresetInput {
  id?: string | null;
  name: string;
  envVars: Record<string, string>;
  dllOverrides: Record<string, string>;
  useGamemode: boolean;
  protonVersion: string | null;
}

export interface Game {
  id: string;
  title: string;
  steamAppId: string | null;
  coverPath: string | null;
  heroPath: string | null;
  logoPath: string | null;
  description: string | null;
  genres: string[];
  releaseYear: number | null;
  hltbMainMin: number | null;
  hltbExtraMin: number | null;
  protondbTier: string | null;
  isPinned: boolean;
  isHidden: boolean;
  totalPlaytimeSec: number;
  lastPlayedAt: number | null;
  defaultTargetId: string | null;
  targets: GameLaunchTarget[];
  collections: string[];
  tags: string[];
  achievementTotal: number;
  achievementUnlocked: number;
}

export interface PlaySession {
  id: string;
  gameId: string;
  targetId: string | null;
  startedAt: number;
  endedAt: number;
  exitCode: number | null;
}

export interface Collection {
  id: string;
  name: string;
  icon: string | null;
  filterJson: string | null;
}

export interface PrismInstance {
  id: string;
  name: string;
  path: string;
  iconPath: string | null;
  iconKey: string | null;
  mcVersion: string | null;
  loaderName: string | null;
  loaderVersion: string | null;
  modCount: number;
  totalTimePlayedSec: number;
  lastLaunchTime: number | null;
  diskSizeBytes: number;
}

export interface InirPalette {
  source: "inir" | "default" | string;
  sourcePath: string | null;
  primary: string;
  onPrimary: string;
  primaryContainer: string;
  secondary: string;
  tertiary: string;
  surface: string;
  surfaceDim: string;
  surfaceContainerLow: string;
  surfaceContainer: string;
  surfaceContainerHigh: string;
  surfaceContainerHighest: string;
  onSurface: string;
  onSurfaceVariant: string;
  outline: string;
  outlineVariant: string;
  error: string;
}

export interface AppSettings {
  language: "ru" | "en";
  uiSoundsEnabled: boolean;
  uiSoundsVolume: number;
  glassOpacity: number;
  inirColorsPath: string;
  steamApiKey: string;
  steamId: string;
  steamPath: string;
  steamgriddbApiKey: string;
  prismBinaryPath: string;
  prismDataDir: string;
  defaultUseGamemode: boolean;
  discordRpcEnabled: boolean;
  achNotificationsEnabled: boolean;
  achAutoScreenshot: boolean;
  achSoundNormal: string;
  achSoundRare: string;
  achSoundPlatinum: string;
  autoBackupSaves: boolean;
  saveBackupKeepCount: number;
  autoPauseDownloadsInGame: boolean;
  downloadMaxDownKbps: number;
  downloadMaxUpKbps: number;
  defaultDownloadDir: string;
  defaultInstallDir: string;
  libraryDisks: string[];
  gitSyncRepoUrl: string;
  gitSyncIncludeSecrets: boolean;
  gitSyncIncludeSaves: boolean;
  gitSyncAutoPushSaves: boolean;
  animationPreset: "snappy" | "ps4" | "ultra";
  showFpsOverlay: boolean;
  dynamicAmbientEnabled: boolean;
  soundPack: "ps4" | "ps5" | "switch" | "silent";
  ambientMusicEnabled: boolean;
  ambientMusicVolume: number;
  audioWaveEnabled: boolean;
  seasonalEffect: "off" | "auto" | "snow" | "sakura" | "leaves" | "fireflies";
  dvdScreensaverEnabled: boolean;
  dvdIdleMinutes: number;
}

export interface GameMetadataResult {
  description: string | null;
  genres: string[];
  releaseYear: number | null;
  steamAppId: string | null;
  hltbMainMin: number | null;
  hltbExtraMin: number | null;
}

export interface BulkArtProgress {
  current: number;
  total: number;
  title: string;
  updated: number;
}

export interface BulkArtResult {
  scanned: number;
  updated: number;
  skipped: number;
}

export interface AntiCheatInfo {
  status: "Supported" | "Running" | "Planned" | "Broken" | "Denied" | string;
  anticheats: string[];
  reference: string | null;
}

export interface CrashDiagnosisItem {
  id: string;
  severity: "error" | "warn" | "tip" | string;
  title: string;
  detail: string;
  actionKind: "winetricks" | "clear_shaders" | string | null;
  actionArg: string | null;
  actionLabel: string | null;
}

export interface GameConfigExport {
  schemaVersion: number;
  gameTitle: string;
  runnerType: string;
  protonVersion: string | null;
  useGamemode: boolean;
  useWayland: boolean;
  gamescope: GamescopeConfig;
  envVars: Record<string, string>;
  dllOverrides: Record<string, string>;
  customAchPath: string | null;
}

export interface OrphanedPrefix {
  name: string;
  path: string;
  sizeBytes: number;
}

export interface GameStorageItem {
  gameId: string;
  title: string;
  gameBytes: number;
  prefixBytes: number;
  shaderBytes: number;
}

export interface StorageBreakdown {
  gamesBytes: number;
  prefixesBytes: number;
  shadersBytes: number;
  backupsBytes: number;
  totalBytes: number;
  orphanedPrefixes: OrphanedPrefix[];
  topGames: GameStorageItem[];
}

export interface ExternalLauncherGame {
  source: "lutris" | "heroic" | string;
  title: string;
  runnerType: "umu" | "native" | string;
  exePath: string;
  installDir: string | null;
  winePrefix: string | null;
  alreadyInLibrary: boolean;
}

export interface SteamNewsItem {
  gid: string;
  title: string;
  url: string;
  author: string;
  contents: string;
  date: number;
  feedLabel: string;
}

export interface ProtonDbSummary {
  tier: string;
  bestReportedTier: string | null;
  confidence: string | null;
  score: number | null;
  total: number | null;
}

export interface SteamGridAsset {
  id: number;
  url: string;
  thumb: string;
  width: number;
  height: number;
  mime: string;
}

export interface AddLocalGameInput {
  title: string;
  steamAppId?: string | null;
  runnerType: "umu" | "native";
  exePath: string;
  installDir?: string | null;
  winePrefix?: string | null;
  protonVersion?: string | null;
  useGamemode: boolean;
  label?: string | null;
  coverPath?: string | null;
  heroPath?: string | null;
}

export interface GameStateEvent {
  gameId: string;
  targetId: string | null;
  state: "starting" | "running" | "crashed" | "stopped";
  pid: number | null;
  exitCode: number | null;
}

export interface GameLogLine {
  gameId: string;
  stream: "stdout" | "stderr" | "system" | string;
  level: "info" | "warn" | "error" | string;
  line: string;
  ts: number;
}

export interface SyncSteamResult {
  imported: number;
  updated: number;
  totalSteamGames: number;
}

export interface InstalledProton {
  name: string;
  path: string;
  source: "compatibilitytools" | "steam" | "custom" | string;
  removable: boolean;
  sizeBytes: number;
}

export interface ProtonRelease {
  tagName: string;
  name: string;
  publishedAt: string;
  downloadUrl: string;
  sizeBytes: number;
  installed: boolean;
}

export interface ProtonDownloadProgress {
  tagName: string;
  stage: "downloading" | "extracting" | "done" | "error" | string;
  downloadedBytes: number;
  totalBytes: number;
  message: string | null;
}

export interface PrefixSnapshot {
  id: string;
  label: string;
  createdAt: number;
  path: string;
}

export interface PrefixStatus {
  exists: boolean;
  isBtrfs: boolean;
  fsType: string;
  snapshots: PrefixSnapshot[];
}

export interface ShaderCacheEntry {
  gameId: string;
  gameTitle: string;
  dxvkBytes: number;
  vkd3dBytes: number;
  steamBytes: number;
  totalBytes: number;
}

export interface MangoHudConfig {
  fps: boolean;
  frametime: boolean;
  frameTiming: boolean;
  cpuStats: boolean;
  cpuTemp: boolean;
  gpuStats: boolean;
  gpuTemp: boolean;
  vram: boolean;
  ram: boolean;
  gamemode: boolean;
  vulkanDriver: boolean;
  wine: boolean;
  horizontal: boolean;
  fpsLimit: number;
  position: "top-left" | "top-right" | "bottom-left" | "bottom-right" | string;
  fontSize: number;
  backgroundAlpha: number;
  roundCorners: number;
}

export interface AchievementItem {
  gameId: string;
  apiName: string;
  displayName: string;
  description: string;
  iconUrl: string | null;
  iconGrayUrl: string | null;
  globalPercent: number | null;
  hidden: boolean;
  unlocked: boolean;
  unlockedAt: number | null;
  source: string | null;
  screenshotPath: string | null;
}

export interface AchievementUnlockedEvent {
  gameId: string;
  gameTitle: string;
  apiName: string;
  displayName: string;
  description: string;
  iconUrl: string | null;
  globalPercent: number | null;
  isRare: boolean;
  isPlatinum: boolean;
  screenshotPath: string | null;
}

export interface SaveBackupEntry {
  id: string;
  gameId: string;
  createdAt: number;
  method: "ludusavi" | "prefix_tar" | string;
  sizeBytes: number;
  path: string;
}

export interface RecentAchievementFeedItem {
  gameId: string;
  gameTitle: string;
  apiName: string;
  displayName: string;
  iconUrl: string | null;
  globalPercent: number | null;
  unlockedAt: number;
  screenshotPath: string | null;
}

export interface GlobalStats {
  totalPlaytimeSec: number;
  totalGames: number;
  totalSessions: number;
  totalAchievementsUnlocked: number;
  totalAchievementsPossible: number;
  platinumGames: number;
  recentAchievements: RecentAchievementFeedItem[];
  sessions: PlaySession[];
}

export interface DownloadSource {
  id: string;
  name: string;
  url: string;
  itemCount: number;
  updatedAt: number;
}

export interface HydraDownloadEntry {
  sourceId: string;
  sourceName: string;
  title: string;
  uris: string[];
  fileSize: string | null;
  sizeBytes: number;
  uploadDate: string | null;
  uploadTs: number;
}

export interface SourceSearchResult {
  items: HydraDownloadEntry[];
  totalMatches: number;
  elapsedMs: number;
}

export interface TorrentFileItem {
  index: number;
  path: string;
  sizeBytes: number;
  completedBytes: number;
  selected: boolean;
}

export interface TorrentFilesResult {
  ready: boolean;
  sourceKind: "torrent" | "gid" | string;
  title: string;
  gid: string | null;
  torrentPath: string | null;
  totalBytes: number;
  files: TorrentFileItem[];
}

export interface DownloadScanResult {
  installers: string[];
  executables: string[];
}

export interface FinalizedGameInstall {
  installDir: string;
  exePath: string;
}

export interface InstalledExeCandidate {
  path: string;
  displayName: string;
  sizeBytes: number;
}

export interface InstallerStateEvent {
  sessionId: string;
  state: "running" | "finished" | "failed" | string;
  pid: number | null;
  exitCode: number | null;
  message: string | null;
}

export interface DownloadTask {
  gid: string;
  name: string;
  status: "active" | "waiting" | "paused" | "complete" | "error" | "removed" | string;
  totalLength: number;
  completedLength: number;
  downloadSpeed: number;
  uploadSpeed: number;
  dir: string;
  errorMessage: string | null;
}

export interface Aria2Status {
  installed: boolean;
  running: boolean;
  autoPausedForGame: boolean;
  downloads: DownloadTask[];
}

export interface DiskLibraryInfo {
  path: string;
  exists: boolean;
  totalBytes: number;
  freeBytes: number;
}

export interface GitSyncStatus {
  initialized: boolean;
  syncDir: string;
  remoteUrl: string;
  lastCommit: string | null;
  dirty: boolean;
}

export interface ScreenshotItem {
  path: string;
  source: "steam" | "achievement" | "minecraft" | string;
  createdAt: number;
  caption: string;
}

export interface PinnedPatchInfo {
  gameId: string;
  title: string;
  newsGid: string;
  newsTitle: string;
  newsDate: number;
  newsUrl: string;
}

export interface AppUpdateInfo {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  releaseUrl: string;
  changelog: string;
  publishedAt: string;
}

export type NavSection = "library" | "stats" | "downloads" | "tools" | "settings";
