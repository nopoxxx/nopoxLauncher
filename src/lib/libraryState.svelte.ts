import { DEFAULT_SMART_FILTER, type SmartFilterConfig } from "./smartFilters";

function readBool(key: string, fallback: boolean): boolean {
  if (typeof localStorage === "undefined") return fallback;
  const raw = localStorage.getItem(key);
  if (raw === null) return fallback;
  return raw === "true";
}

function readSort(): "lastPlayed" | "title" | "playtime" | "size" {
  if (typeof localStorage === "undefined") return "lastPlayed";
  const raw = localStorage.getItem("nopox_sort_by");
  if (raw === "title" || raw === "playtime" || raw === "size") return raw;
  return "lastPlayed";
}

function readCardSize(): "S" | "M" | "L" {
  if (typeof localStorage === "undefined") return "M";
  const raw = localStorage.getItem("nopox_card_size");
  if (raw === "S" || raw === "L") return raw;
  return "M";
}

/**
 * Persistent reactive library filter/view state so opening a game card or switching
 * sections never resets "Installed only", search, sort order, or custom smart filters.
 */
class LibraryViewState {
  search = $state("");
  installedOnly = $state(readBool("nopox_installed_only", true));
  showHidden = $state(false);
  sortBy = $state<"lastPlayed" | "title" | "playtime" | "size">(readSort());
  cardSize = $state<"S" | "M" | "L">(readCardSize());
  smartFilter = $state<SmartFilterConfig>({ ...DEFAULT_SMART_FILTER });

  setInstalledOnly(v: boolean) {
    this.installedOnly = v;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("nopox_installed_only", String(v));
    }
  }

  setSortBy(v: "lastPlayed" | "title" | "playtime" | "size") {
    this.sortBy = v;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("nopox_sort_by", v);
    }
  }

  setCardSize(v: "S" | "M" | "L") {
    this.cardSize = v;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("nopox_card_size", v);
    }
  }

  resetSmartFilter() {
    this.smartFilter = { ...DEFAULT_SMART_FILTER };
  }
}

export const libraryState = new LibraryViewState();
