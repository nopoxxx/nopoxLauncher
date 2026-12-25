<script lang="ts">
  import {
    CheckSquare,
    Download,
    FileCode2,
    Filter,
    FolderTree,
    Loader2,
    Search,
    Square,
    X,
  } from "lucide-svelte";
  import { onDestroy, onMount } from "svelte";
  import { api } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import { formatBytes } from "../lib/format";
  import type { Lang } from "../lib/i18n";
  import type { TorrentFileItem, TorrentFilesResult } from "../lib/types";

  let {
    mode,
    torrentPath = null,
    magnetUri = null,
    existingGid = null,
    subdirName = null,
    destDir,
    lang,
    onClose,
    onApplied,
    onNotify,
  }: {
    mode: "torrent" | "magnet" | "existing";
    torrentPath?: string | null;
    magnetUri?: string | null;
    existingGid?: string | null;
    subdirName?: string | null;
    destDir: string;
    lang: Lang;
    onClose: () => void;
    onApplied: () => Promise<void>;
    onNotify: (msg: string) => void;
  } = $props();

  let loading = $state(true);
  let applying = $state(false);
  let errorMsg = $state<string | null>(null);
  let preview = $state<TorrentFilesResult | null>(null);
  let activeGid = $state<string | null>(null);
  let selectedSet = $state<Set<number>>(new Set());
  let filterQuery = $state("");
  let pollTimer: ReturnType<typeof setInterval> | null = null;
  let committed = false;

  const filteredFiles = $derived.by(() => {
    const files = preview?.files ?? [];
    const q = filterQuery.trim().toLowerCase();
    if (!q) return files;
    return files.filter((f) => f.path.toLowerCase().includes(q));
  });

  const selectedStats = $derived.by(() => {
    const files = preview?.files ?? [];
    let count = 0;
    let bytes = 0;
    for (const f of files) {
      if (selectedSet.has(f.index)) {
        count += 1;
        bytes += f.sizeBytes;
      }
    }
    return { count, bytes, totalCount: files.length, totalBytes: preview?.totalBytes ?? 0 };
  });

  function initSelection(files: TorrentFileItem[]) {
    const next = new Set<number>();
    for (const f of files) {
      if (f.selected) next.add(f.index);
    }
    if (next.size === 0) {
      for (const f of files) next.add(f.index);
    }
    selectedSet = next;
  }

  function toggleIndex(idx: number) {
    const next = new Set(selectedSet);
    if (next.has(idx)) next.delete(idx);
    else next.add(idx);
    selectedSet = next;
  }

  function selectAll() {
    uiAudio.playClick();
    selectedSet = new Set((preview?.files ?? []).map((f) => f.index));
  }

  function clearAll() {
    uiAudio.playClick();
    selectedSet = new Set();
  }

  function uncheckOptionalExtras() {
    uiAudio.playClick();
    const skipPatterns = [
      "selective-french",
      "selective-german",
      "selective-italian",
      "selective-spanish",
      "selective-polish",
      "selective-portuguese",
      "selective-brazilian",
      "selective-japanese",
      "selective-chinese",
      "selective-korean",
      "selective-mexican",
      "selective-arabic",
      "selective-turkish",
      "optional-bonus",
      "optional-credits",
      "optional-soundtrack",
      "optional-ost",
      "optional-artbook",
      "optional-4k",
      "optional-videos",
      "bonus-content",
      "soundtrack",
      "ost/",
      "artbook",
      "wallpaper",
    ];
    const next = new Set<number>();
    for (const f of preview?.files ?? []) {
      const lower = f.path.toLowerCase();
      const isOptionalSkip = skipPatterns.some((pat) => lower.includes(pat));
      if (!isOptionalSkip) next.add(f.index);
    }
    selectedSet = next;
  }

  async function cancelAndClose() {
    if (pollTimer) {
      clearInterval(pollTimer);
      pollTimer = null;
    }
    // If we created a temporary paused magnet metadata download and user cancelled, clean it up
    if (mode === "magnet" && activeGid && !committed) {
      await api.removeDownload(activeGid).catch(() => {});
    }
    onClose();
  }

  async function handleConfirm() {
    const indices = Array.from(selectedSet).sort((a, b) => a - b);
    if (indices.length === 0) {
      onNotify(lang === "ru" ? "Выбери хотя бы один файл" : "Select at least one file");
      return;
    }
    applying = true;
    try {
      if (mode === "torrent" && torrentPath) {
        await api.addTorrentFileSelected(torrentPath, destDir, indices);
        committed = true;
        uiAudio.playSuccess();
        onNotify(
          lang === "ru"
            ? `Торрент добавлен (${indices.length} файлов)`
            : `Torrent added (${indices.length} files)`
        );
      } else if (activeGid) {
        await api.applyTorrentFileSelection(activeGid, indices, mode === "magnet");
        committed = true;
        uiAudio.playSuccess();
        onNotify(
          mode === "magnet"
            ? lang === "ru"
              ? `Скачивание запущено (${indices.length} файлов)`
              : `Download started (${indices.length} files)`
            : lang === "ru"
              ? `Выбор файлов обновлён (${indices.length})`
              : `File selection updated (${indices.length})`
        );
      }
      await onApplied();
      onClose();
    } catch (e) {
      onNotify(String(e));
    } finally {
      applying = false;
    }
  }

  async function pollOnce(gid: string) {
    try {
      const res = await api.pollTorrentFiles(gid);
      if (res.gid) activeGid = res.gid;
      if (res.ready && res.files.length > 0) {
        preview = res;
        initSelection(res.files);
        loading = false;
        if (pollTimer) {
          clearInterval(pollTimer);
          pollTimer = null;
        }
      }
    } catch (e) {
      errorMsg = String(e);
      loading = false;
      if (pollTimer) {
        clearInterval(pollTimer);
        pollTimer = null;
      }
    }
  }

  onMount(async () => {
    try {
      if (mode === "torrent" && torrentPath) {
        const res = await api.parseTorrentFile(torrentPath);
        preview = res;
        initSelection(res.files);
        loading = false;
      } else if (mode === "magnet" && magnetUri) {
        const gid = await api.prepareMagnetFiles(magnetUri, destDir, subdirName);
        activeGid = gid;
        await pollOnce(gid);
        if (loading) {
          pollTimer = setInterval(() => {
            if (activeGid) pollOnce(activeGid);
          }, 1200);
        }
      } else if (mode === "existing" && existingGid) {
        activeGid = existingGid;
        await pollOnce(existingGid);
        if (loading && !errorMsg) {
          loading = false;
          errorMsg =
            lang === "ru"
              ? "Список файлов для этой загрузки пока недоступен (возможно, ещё грузятся метаданные или это одиночный HTTP-файл)."
              : "File list is not available for this download yet.";
        }
      }
    } catch (e) {
      errorMsg = String(e);
      loading = false;
    }
  });

  onDestroy(() => {
    if (pollTimer) clearInterval(pollTimer);
  });
</script>

<div
  class="modal-backdrop-enter fixed inset-0 z-[80] bg-black/75 backdrop-blur-sm flex items-center justify-center p-4"
  role="dialog"
  aria-modal="true"
>
  <div class="modal-card-enter glass-panel-strong w-full max-w-3xl max-h-[86vh] rounded-3xl p-6 flex flex-col gap-4 shadow-2xl">
    <!-- Header -->
    <div class="flex items-center justify-between gap-3">
      <div class="min-w-0">
        <h2 class="text-base font-bold flex items-center gap-2">
          <FolderTree class="w-4 h-4 text-[var(--accent)] shrink-0" />
          <span class="truncate">
            {preview?.title || (lang === "ru" ? "Выбор файлов торрента" : "Select Torrent Files")}
          </span>
        </h2>
        <div class="text-[11px] text-[var(--text-secondary)] mt-0.5">
          {lang === "ru"
            ? "Сними галочки с лишних озвучек, бонусов или 4K-роликов перед скачиванием"
            : "Uncheck unwanted language packs, bonus content, or optional files"}
        </div>
      </div>
      <button type="button" class="p-1.5 rounded-xl hover:bg-white/10 cursor-pointer" onclick={cancelAndClose}>
        <X class="w-4 h-4" />
      </button>
    </div>

    {#if loading}
      <div class="py-16 flex flex-col items-center justify-center gap-3 text-center">
        <Loader2 class="w-7 h-7 text-[var(--accent)] animate-spin" />
        <div class="text-sm font-semibold">
          {mode === "magnet"
            ? lang === "ru"
              ? "Получаем дерево файлов из magnet-метаданных (DHT / пиры)..."
              : "Fetching file tree from magnet metadata..."
            : lang === "ru"
              ? "Читаем список файлов..."
              : "Reading file list..."}
        </div>
        <div class="text-[11px] text-[var(--text-secondary)] max-w-md">
          {lang === "ru"
            ? "Загрузка поставлена на паузу до твоего подтверждения — лишние гигабайты не скачаются."
            : "Transfer is paused until you confirm your file selection."}
        </div>
      </div>
    {:else if errorMsg}
      <div class="p-4 rounded-2xl bg-red-500/10 border border-red-400/30 text-xs text-red-200">
        {errorMsg}
      </div>
    {:else if preview}
      <!-- Toolbar -->
      <div class="flex flex-wrap items-center justify-between gap-2.5 text-xs">
        <div class="relative flex-1 min-w-[200px]">
          <Search class="w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2 text-[var(--text-secondary)]" />
          <input
            type="text"
            bind:value={filterQuery}
            placeholder={lang === "ru" ? "Фильтр по имени файла..." : "Filter files..."}
            class="w-full pl-9 pr-3 py-1.5 rounded-xl bg-black/30 border border-white/10 focus:outline-none focus:border-[var(--accent)]"
          />
        </div>

        <div class="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            class="glass-pill px-2.5 py-1.5 rounded-xl flex items-center gap-1 cursor-pointer"
            onclick={selectAll}
          >
            <CheckSquare class="w-3.5 h-3.5" />
            <span>{lang === "ru" ? "Все" : "All"}</span>
          </button>
          <button
            type="button"
            class="glass-pill px-2.5 py-1.5 rounded-xl flex items-center gap-1 cursor-pointer"
            onclick={clearAll}
          >
            <Square class="w-3.5 h-3.5" />
            <span>{lang === "ru" ? "Ничего" : "None"}</span>
          </button>
          <button
            type="button"
            class="glass-pill px-3 py-1.5 rounded-xl flex items-center gap-1.5 text-[var(--accent)] cursor-pointer"
            onclick={uncheckOptionalExtras}
          >
            <Filter class="w-3.5 h-3.5" />
            <span>{lang === "ru" ? "Убрать лишние озвучки / бонусы" : "Skip Optional Languages/Bonus"}</span>
          </button>
        </div>
      </div>

      <!-- File List -->
      <div class="flex-1 min-h-[220px] max-h-[420px] overflow-y-auto pr-1 flex flex-col gap-1.5">
        {#each filteredFiles as f (f.index)}
          <label
            class="px-3 py-2 rounded-xl border flex items-center justify-between gap-3 cursor-pointer transition-colors text-xs {selectedSet.has(
              f.index
            )
              ? 'bg-black/30 border-white/15'
              : 'bg-black/15 border-white/5 opacity-55'}"
          >
            <div class="flex items-center gap-2.5 min-w-0">
              <input
                type="checkbox"
                checked={selectedSet.has(f.index)}
                onchange={() => toggleIndex(f.index)}
                class="accent-[var(--accent)] shrink-0"
              />
              <FileCode2 class="w-3.5 h-3.5 text-[var(--text-secondary)] shrink-0" />
              <span class="font-mono text-[11px] truncate" title={f.path}>{f.path}</span>
            </div>
            <span class="text-[11px] font-semibold text-[var(--text-secondary)] shrink-0">
              {formatBytes(f.sizeBytes, lang)}
            </span>
          </label>
        {/each}
      </div>

      <!-- Summary footer -->
      <div class="flex flex-wrap items-center justify-between gap-3 pt-3 border-t border-white/10 text-xs">
        <div class="text-[var(--text-secondary)]">
          {lang === "ru" ? "Выбрано:" : "Selected:"}
          <span class="text-white font-bold ml-1">
            {selectedStats.count} / {selectedStats.totalCount}
          </span>
          <span class="mx-1.5">•</span>
          <span class="text-[var(--accent)] font-bold">
            {formatBytes(selectedStats.bytes, lang)}
          </span>
          <span class="text-[var(--text-secondary)]">
            / {formatBytes(selectedStats.totalBytes, lang)}
          </span>
        </div>

        <div class="flex items-center gap-2">
          <button type="button" class="glass-pill px-4 py-2 rounded-xl cursor-pointer" onclick={cancelAndClose}>
            {lang === "ru" ? "Отмена" : "Cancel"}
          </button>
          <button
            type="button"
            disabled={applying || selectedStats.count === 0}
            class="btn-primary px-5 py-2 rounded-xl flex items-center gap-2 cursor-pointer disabled:opacity-45"
            onclick={handleConfirm}
          >
            <Download class="w-3.5 h-3.5" />
            <span>
              {applying
                ? "..."
                : mode === "existing"
                  ? lang === "ru"
                    ? "Применить выбор"
                    : "Apply Selection"
                  : lang === "ru"
                    ? "Скачать выбранные"
                    : "Download Selected"}
            </span>
          </button>
        </div>
      </div>
    {/if}
  </div>
</div>
