import type { Lang } from "./i18n";

export function formatPlaytime(sec: number, lang: Lang): string {
  if (!sec || sec < 60) {
    return lang === "ru" ? "< 1 мин" : "< 1m";
  }
  const hours = Math.floor(sec / 3600);
  const mins = Math.floor((sec % 3600) / 60);
  if (hours === 0) {
    return lang === "ru" ? `${mins} мин` : `${mins}m`;
  }
  if (mins === 0) {
    return lang === "ru" ? `${hours} ч` : `${hours}h`;
  }
  return lang === "ru" ? `${hours} ч ${mins} м` : `${hours}h ${mins}m`;
}

export function formatBytes(bytes: number | null | undefined, lang: Lang): string {
  if (!bytes || bytes <= 0) return "—";
  const units = lang === "ru" ? ["Б", "КБ", "МБ", "ГБ", "ТБ"] : ["B", "KB", "MB", "GB", "TB"];
  let val = bytes;
  let idx = 0;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx++;
  }
  return `${val.toFixed(idx >= 3 ? 1 : 0)} ${units[idx]}`;
}

export function formatRelativeDate(unixSec: number | null | undefined, lang: Lang): string {
  if (!unixSec || unixSec <= 0) {
    return lang === "ru" ? "Не запускалась" : "Never played";
  }
  const now = Math.floor(Date.now() / 1000);
  const diff = Math.max(0, now - unixSec);
  const days = Math.floor(diff / 86400);
  if (days === 0) {
    const hours = Math.floor(diff / 3600);
    if (hours === 0) return lang === "ru" ? "Только что" : "Just now";
    return lang === "ru" ? `${hours} ч назад` : `${hours}h ago`;
  }
  if (days === 1) return lang === "ru" ? "Вчера" : "Yesterday";
  if (days < 7) return lang === "ru" ? `${days} дн. назад` : `${days}d ago`;
  return new Date(unixSec * 1000).toLocaleDateString(lang === "ru" ? "ru-RU" : "en-US", {
    day: "numeric",
    month: "short",
    year: "numeric",
  });
}

export function formatHltb(mainMin: number | null | undefined, lang: Lang): string {
  if (!mainMin || mainMin <= 0) return "—";
  const hours = Math.round((mainMin / 60) * 10) / 10;
  return lang === "ru" ? `~${hours} ч` : `~${hours}h`;
}
