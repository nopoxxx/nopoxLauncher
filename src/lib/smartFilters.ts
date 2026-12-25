import type { Collection, Game } from "./types";

export interface SmartFilterConfig {
  source: "all" | "steam" | "local" | "merged";
  playedMode: "any" | "unplayedDays" | "recentDays";
  playedDays: number;
  minSizeGb: number;
  achMode: "any" | "minPct" | "nearPlatinum" | "platinum";
  achMinPct: number;
  keyword: string;
}

export const DEFAULT_SMART_FILTER: SmartFilterConfig = {
  source: "all",
  playedMode: "any",
  playedDays: 30,
  minSizeGb: 0,
  achMode: "any",
  achMinPct: 50,
  keyword: "",
};

export function cloneSmartFilter(cfg?: Partial<SmartFilterConfig> | null): SmartFilterConfig {
  return {
    source: cfg?.source ?? "all",
    playedMode: cfg?.playedMode ?? "any",
    playedDays: Number.isFinite(cfg?.playedDays) ? Math.max(1, Number(cfg?.playedDays)) : 30,
    minSizeGb: Number.isFinite(cfg?.minSizeGb) ? Math.max(0, Number(cfg?.minSizeGb)) : 0,
    achMode: cfg?.achMode ?? "any",
    achMinPct: Number.isFinite(cfg?.achMinPct)
      ? Math.max(0, Math.min(100, Number(cfg?.achMinPct)))
      : 50,
    keyword: cfg?.keyword ?? "",
  };
}

export function parseCollectionFilter(col: Collection | null | undefined): SmartFilterConfig | null {
  if (!col?.filterJson) return null;
  try {
    const parsed = JSON.parse(col.filterJson) as Partial<SmartFilterConfig>;
    return cloneSmartFilter(parsed);
  } catch {
    return null;
  }
}

export function countActiveSmartFilters(cfg: SmartFilterConfig): number {
  let n = 0;
  if (cfg.source !== "all") n++;
  if (cfg.playedMode !== "any") n++;
  if (cfg.minSizeGb > 0) n++;
  if (cfg.achMode !== "any") n++;
  if (cfg.keyword.trim().length > 0) n++;
  return n;
}

export function getGameDiskSizeBytes(g: Game): number {
  return g.targets.reduce((acc, tgt) => Math.max(acc, tgt.diskSizeBytes ?? 0), 0);
}

export function matchesSmartFilterConfig(g: Game, cfg: SmartFilterConfig): boolean {
  if (cfg.source === "steam" && !g.targets.some((t) => t.runnerType === "steam")) return false;
  if (cfg.source === "local" && !g.targets.some((t) => t.runnerType !== "steam")) return false;
  if (cfg.source === "merged" && g.targets.length < 2) return false;

  if (cfg.playedMode !== "any") {
    const days = Math.max(1, cfg.playedDays || 30);
    const cutoff = Math.floor(Date.now() / 1000) - days * 86400;
    if (cfg.playedMode === "unplayedDays") {
      if (g.lastPlayedAt && g.lastPlayedAt >= cutoff) return false;
    } else if (cfg.playedMode === "recentDays") {
      if (!g.lastPlayedAt || g.lastPlayedAt < cutoff) return false;
    }
  }

  if (cfg.minSizeGb > 0) {
    const minBytes = cfg.minSizeGb * 1024 * 1024 * 1024;
    if (getGameDiskSizeBytes(g) < minBytes) return false;
  }

  if (cfg.achMode !== "any") {
    if (g.achievementTotal <= 0) return false;
    const pct = (g.achievementUnlocked / g.achievementTotal) * 100;
    if (cfg.achMode === "platinum") {
      if (g.achievementUnlocked < g.achievementTotal) return false;
    } else if (cfg.achMode === "nearPlatinum") {
      if (g.achievementUnlocked >= g.achievementTotal || pct < 80) return false;
    } else if (cfg.achMode === "minPct") {
      if (pct < cfg.achMinPct) return false;
    }
  }

  const kw = cfg.keyword.trim().toLowerCase();
  if (kw) {
    const inTitle = g.title.toLowerCase().includes(kw);
    const inTags = g.tags.some((t) => t.toLowerCase().includes(kw));
    const inGenres = (g.genres ?? []).some((gn) => gn.toLowerCase().includes(kw));
    const inOverrides = g.targets.some((tgt) =>
      Object.keys(tgt.dllOverrides ?? {}).some((k) => k.toLowerCase().includes(kw))
    );
    const inEnv = g.targets.some((tgt) =>
      Object.entries(tgt.envVars ?? {}).some(
        ([k, v]) => k.toLowerCase().includes(kw) || v.toLowerCase().includes(kw)
      )
    );
    if (!inTitle && !inTags && !inGenres && !inOverrides && !inEnv) return false;
  }

  return true;
}
