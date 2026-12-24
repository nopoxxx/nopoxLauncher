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
