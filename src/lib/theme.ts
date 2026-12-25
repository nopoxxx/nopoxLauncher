import { api } from "./api";
import { setScrollMotionPreset } from "./smoothScroll";
import type { InirPalette } from "./types";

function hexToRgbTriplet(hex: string): string {
  const clean = hex.replace("#", "").trim();
  const full =
    clean.length === 3
      ? clean
          .split("")
          .map((c) => c + c)
          .join("")
      : clean.slice(0, 6);
  const num = Number.parseInt(full, 16);
  if (Number.isNaN(num)) return "180, 151, 255";
  const r = (num >> 16) & 255;
  const g = (num >> 8) & 255;
  const b = num & 255;
  return `${r}, ${g}, ${b}`;
}

export function applyInirPalette(palette: InirPalette, glassOpacity = 0.82): void {
  const root = document.documentElement;
  const map: Record<string, string> = {
    "--rgb-primary": hexToRgbTriplet(palette.primary),
    "--rgb-on-primary": hexToRgbTriplet(palette.onPrimary),
    "--rgb-primary-container": hexToRgbTriplet(palette.primaryContainer),
    "--rgb-secondary": hexToRgbTriplet(palette.secondary),
    "--rgb-tertiary": hexToRgbTriplet(palette.tertiary),
    "--rgb-surface": hexToRgbTriplet(palette.surface),
    "--rgb-surface-dim": hexToRgbTriplet(palette.surfaceDim),
    "--rgb-surface-low": hexToRgbTriplet(palette.surfaceContainerLow),
    "--rgb-surface-container": hexToRgbTriplet(palette.surfaceContainer),
    "--rgb-surface-high": hexToRgbTriplet(palette.surfaceContainerHigh),
    "--rgb-surface-highest": hexToRgbTriplet(palette.surfaceContainerHighest),
    "--rgb-on-surface": hexToRgbTriplet(palette.onSurface),
    "--rgb-on-surface-variant": hexToRgbTriplet(palette.onSurfaceVariant),
    "--rgb-outline": hexToRgbTriplet(palette.outline),
    "--rgb-outline-variant": hexToRgbTriplet(palette.outlineVariant),
    "--rgb-error": hexToRgbTriplet(palette.error),
    "--glass-opacity": String(Math.max(0.35, Math.min(1, glassOpacity))),
  };
  for (const [k, v] of Object.entries(map)) {
    root.style.setProperty(k, v);
  }
}

export function applyMotionPreset(preset: "snappy" | "ps4" | "ultra" | string): void {
  const normalized: "snappy" | "ps4" | "ultra" =
    preset === "snappy" || preset === "ultra" ? preset : "ps4";
  const scale = normalized === "snappy" ? 0.55 : normalized === "ultra" ? 1.38 : 1.0;
  document.documentElement.style.setProperty("--motion-scale", String(scale));
  setScrollMotionPreset(normalized);
}

const ambientColorCache = new Map<string, string>();
let offscreenCanvas: HTMLCanvasElement | null = null;

/**
 * Samples a cached dominant vivid RGB triplet ("r, g, b") from a loaded poster image
 * on a tiny 16x16 canvas (<0.2ms once per game, zero GPU blur overhead).
 */
export function extractDominantRgb(img: HTMLImageElement, cacheKey: string): string | null {
  const cached = ambientColorCache.get(cacheKey);
  if (cached) return cached;
  if (!img.complete || img.naturalWidth === 0) return null;

  try {
    if (!offscreenCanvas) {
      offscreenCanvas = document.createElement("canvas");
      offscreenCanvas.width = 16;
      offscreenCanvas.height = 16;
    }
    const ctx = offscreenCanvas.getContext("2d", { willReadFrequently: true });
    if (!ctx) return null;
    ctx.drawImage(img, 0, 0, 16, 16);
    const data = ctx.getImageData(0, 0, 16, 16).data;

    let bestScore = -1;
    let bestR = 140;
    let bestG = 115;
    let bestB = 220;

    for (let i = 0; i < data.length; i += 4) {
      const a = data[i + 3];
      if (a < 180) continue;
      const r = data[i];
      const g = data[i + 1];
      const b = data[i + 2];
      const max = Math.max(r, g, b);
      const min = Math.min(r, g, b);
      const luma = (r * 0.299 + g * 0.587 + b * 0.114) / 255;
      if (luma < 0.12 || luma > 0.88) continue;
      const sat = max > 0 ? (max - min) / max : 0;
      const score = sat * 1.6 + (0.5 - Math.abs(luma - 0.52));
      if (score > bestScore) {
        bestScore = score;
        bestR = r;
        bestG = g;
        bestB = b;
      }
    }

    const rgb = `${bestR}, ${bestG}, ${bestB}`;
    ambientColorCache.set(cacheKey, rgb);
    return rgb;
  } catch {
    // Cross-origin image without CORS header — gracefully fall back to deterministic vibrant accent
    return null;
  }
}

export function hashTitleToAmbientRgb(title: string): string {
  let h = 2166136261;
  for (let i = 0; i < title.length; i++) {
    h ^= title.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  const hue = Math.abs(h) % 360;
  // Convert HSL(hue, 72%, 58%) -> RGB
  const s = 0.72;
  const l = 0.58;
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const x = c * (1 - Math.abs(((hue / 60) % 2) - 1));
  const m = l - c / 2;
  let r = 0,
    g = 0,
    b = 0;
  if (hue < 60) [r, g, b] = [c, x, 0];
  else if (hue < 120) [r, g, b] = [x, c, 0];
  else if (hue < 180) [r, g, b] = [0, c, x];
  else if (hue < 240) [r, g, b] = [0, x, c];
  else if (hue < 300) [r, g, b] = [x, 0, c];
  else [r, g, b] = [c, 0, x];
  return `${Math.round((r + m) * 255)}, ${Math.round((g + m) * 255)}, ${Math.round((b + m) * 255)}`;
}

export async function resolveAmbientColorForGame(
  cacheKey: string,
  rawSource: string | null,
  imgEl: HTMLImageElement | null,
  fallbackTitle: string
): Promise<string> {
  const cached = ambientColorCache.get(cacheKey);
  if (cached) return cached;

  // 1. For same-origin bundled assets (/assets/...), instant local canvas extraction
  if (rawSource?.startsWith("/assets/") && imgEl) {
    const localRgb = extractDominantRgb(imgEl, cacheKey);
    if (localRgb) return localRgb;
  }

  // 2. For remote Steam/SGDB URLs & local filesystem paths, decode true pixels in Rust (immune to CORS)
  if (rawSource && !rawSource.startsWith("/assets/")) {
    try {
      const rgb = await api.extractCoverColor(rawSource);
      if (rgb) {
        ambientColorCache.set(cacheKey, rgb);
        return rgb;
      }
    } catch {
      // fall through
    }
  }

  // 3. Fallback: try canvas if image loaded, otherwise neutral title hue
  if (imgEl) {
    const localRgb = extractDominantRgb(imgEl, cacheKey);
    if (localRgb) return localRgb;
  }
  const fb = hashTitleToAmbientRgb(fallbackTitle);
  ambientColorCache.set(cacheKey, fb);
  return fb;
}

let activeAmbientSlot: "a" | "b" = "a";
let currentAmbientRgb: string | null = null;

/**
 * True dual-layer GPU crossfade for dynamic ambient background glow.
 * Alternates between two fixed gradient layers so moving from card A to card B
 * smoothly crossfades colors over 850ms instead of snapping abruptly.
 */
export function setDynamicAmbientColor(rgb: string | null): void {
  const root = document.documentElement;
  if (!rgb) {
    currentAmbientRgb = null;
    root.style.setProperty("--ambient-op-a", "0");
    root.style.setProperty("--ambient-op-b", "0");
    return;
  }

  if (rgb === currentAmbientRgb) return;
  currentAmbientRgb = rgb;

  const nextSlot: "a" | "b" = activeAmbientSlot === "a" ? "b" : "a";
  activeAmbientSlot = nextSlot;

  if (nextSlot === "a") {
    root.style.setProperty("--ambient-rgb-a", rgb);
    root.style.setProperty("--ambient-op-a", "1");
    root.style.setProperty("--ambient-op-b", "0");
  } else {
    root.style.setProperty("--ambient-rgb-b", rgb);
    root.style.setProperty("--ambient-op-b", "1");
    root.style.setProperty("--ambient-op-a", "0");
  }
}
