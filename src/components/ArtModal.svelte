<script lang="ts">
  import { FolderOpen, Search, Trash2, X } from "lucide-svelte";
  import { api } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import { t, type Lang } from "../lib/i18n";
  import type { Game, SteamGridAsset } from "../lib/types";

  let {
    game,
    lang,
    onClose,
    onUpdated,
  }: {
    game: Game;
    lang: Lang;
    onClose: () => void;
    onUpdated: () => Promise<void>;
  } = $props();

  let kind = $state<"grids" | "heroes" | "logos">("grids");
  let results = $state<SteamGridAsset[]>([]);
  let loading = $state(false);
  let errorMsg = $state<string | null>(null);

  async function searchSgdb() {
    loading = true;
    errorMsg = null;
    try {
      results = await api.searchSteamGridDb(game.title, game.steamAppId, kind);
    } catch (e) {
      errorMsg = String(e);
      results = [];
    } finally {
      loading = false;
    }
  }

  async function applyArt(value: string) {
    if (kind === "grids") await api.updateGameArt(game.id, value, null, null);
    if (kind === "heroes") await api.updateGameArt(game.id, null, value, null);
    if (kind === "logos") await api.updateGameArt(game.id, null, null, value);
    uiAudio.playSuccess();
    await onUpdated();
    onClose();
  }

  async function pickLocal() {
    const picked = await api.pickFile(t(lang, "chooseLocalFile"), [
      "png",
      "jpg",
      "jpeg",
      "webp",
      "apng",
      "gif",
    ]);
    if (typeof picked === "string") {
      await applyArt(picked);
    }
  }
</script>

<div class="modal-backdrop-enter fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4">
  <div class="modal-card-enter glass-panel-strong w-full max-w-2xl max-h-[85vh] rounded-3xl p-6 flex flex-col gap-5 shadow-2xl">
    <div class="flex items-center justify-between">
      <h2 class="text-lg font-bold">{t(lang, "artModalTitle")} — {game.title}</h2>
      <button type="button" class="p-1.5 rounded-xl hover:bg-white/10 cursor-pointer" onclick={onClose}>
        <X class="w-4 h-4" />
      </button>
    </div>

    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="flex gap-2 text-xs">
        {#each [
          { id: "grids", key: "artCover" },
          { id: "heroes", key: "artHero" },
          { id: "logos", key: "artLogo" },
        ] as tab}
          <button
            type="button"
            class="px-3.5 py-2 rounded-xl font-medium cursor-pointer"
            style={kind === tab.id
              ? "background: rgba(var(--rgb-primary), 0.25); color: var(--text-primary);"
              : "background: rgba(255,255,255,0.06); color: var(--text-secondary);"}
            onclick={() => {
              uiAudio.playClick();
              kind = tab.id as typeof kind;
              results = [];
            }}
          >
            {t(lang, tab.key as Parameters<typeof t>[1])}
          </button>
        {/each}
      </div>

      <div class="flex gap-2 text-xs">
        {#if kind === "logos" && game.logoPath}
          <button
            type="button"
            class="glass-pill px-3 py-2 rounded-xl text-red-300 flex items-center gap-1.5 cursor-pointer"
            title={lang === "ru" ? "Убрать логотип (показывать текст)" : "Clear logo (use title text)"}
            onclick={() => applyArt("")}
          >
            <Trash2 class="w-3.5 h-3.5" />
          </button>
        {/if}
        <button
          type="button"
          class="glass-pill px-3.5 py-2 rounded-xl flex items-center gap-1.5 cursor-pointer"
          onclick={pickLocal}
        >
          <FolderOpen class="w-3.5 h-3.5" />
          {t(lang, "browse")}
        </button>
        <button
          type="button"
          disabled={loading}
          class="btn-primary px-4 py-2 rounded-xl flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
          onclick={searchSgdb}
        >
          <Search class="w-3.5 h-3.5" />
          {t(lang, "searchSgdb")}
        </button>
      </div>
    </div>

    {#if errorMsg}
      <div class="text-xs text-red-300 bg-red-500/15 border border-red-400/30 rounded-xl p-3">
        {errorMsg}
      </div>
    {/if}

    <div class="flex-1 overflow-y-auto grid {kind === 'logos' ? 'grid-cols-2 sm:grid-cols-3' : 'grid-cols-3 sm:grid-cols-4'} gap-3 min-h-[160px]">
      {#each results as asset (asset.id)}
        <button
          type="button"
          class="rounded-xl overflow-hidden border border-white/10 hover:border-[var(--accent)] transition-all cursor-pointer bg-black/45 {kind === 'logos' ? 'p-3 h-28 flex items-center justify-center' : ''}"
          onclick={() => applyArt(asset.url)}
        >
          <img
            src={asset.thumb || asset.url}
            alt=""
            loading="lazy"
            class="w-full h-full {kind === 'logos' ? 'object-contain' : 'object-cover'}"
          />
        </button>
      {/each}
    </div>
  </div>
</div>
