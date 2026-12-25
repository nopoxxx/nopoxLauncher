<script lang="ts">
  import { FolderOpen, Wand2, X } from "lucide-svelte";
  import { api } from "../lib/api";
  import { uiAudio } from "../lib/audio";
  import { t, type Lang } from "../lib/i18n";
  import type { AddLocalGameInput } from "../lib/types";
  import GlassSelect from "./GlassSelect.svelte";

  let {
    lang,
    initialTitle = "",
    initialExePath = "",
    onClose,
    onOpenInstallerWizard,
    onSubmit,
  }: {
    lang: Lang;
    initialTitle?: string;
    initialExePath?: string;
    onClose: () => void;
    onOpenInstallerWizard?: () => void;
    onSubmit: (input: AddLocalGameInput) => Promise<void>;
  } = $props();

  let title = $state("");
  let runnerType = $state<"umu" | "native">("umu");
  let exePath = $state("");
  let steamAppId = $state("");
  let winePrefix = $state("");
  let useGamemode = $state(true);
  let busy = $state(false);

  $effect(() => {
    if (initialTitle && !title) title = initialTitle;
    if (initialExePath && !exePath) {
      exePath = initialExePath;
      if (initialExePath.toLowerCase().endsWith(".exe")) runnerType = "umu";
    }
  });

  const runnerOptions = [
    { value: "umu", label: "Windows (umu / Proton)" },
    { value: "native", label: "Native Linux" },
  ];

  async function browseExe() {
    const picked = await api.pickFile(t(lang, "exePath"));
    if (typeof picked === "string") {
      exePath = picked;
      if (picked.toLowerCase().endsWith(".exe")) {
        runnerType = "umu";
      }
      if (!title.trim()) {
        const parts = picked.split("/");
        const fname = parts[parts.length - 1] ?? "";
        title = fname.replace(/\.[^.]+$/, "");
      }
    }
  }

  async function handleSubmit() {
    if (!title.trim() || !exePath.trim()) return;
    busy = true;
    try {
      await onSubmit({
        title: title.trim(),
        runnerType,
        exePath: exePath.trim(),
        steamAppId: steamAppId.trim() || null,
        winePrefix: winePrefix.trim() || null,
        useGamemode,
      });
      uiAudio.playSuccess();
      onClose();
    } finally {
      busy = false;
    }
  }
</script>

<div class="modal-backdrop-enter fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4">
  <div class="modal-card-enter glass-panel-strong w-full max-w-lg rounded-3xl p-6 flex flex-col gap-5 shadow-2xl">
    <div class="flex items-center justify-between">
      <h2 class="text-lg font-bold">{t(lang, "addLocalTitle")}</h2>
      <button type="button" class="p-1.5 rounded-xl hover:bg-white/10 cursor-pointer" onclick={onClose}>
        <X class="w-4 h-4" />
      </button>
    </div>

    {#if onOpenInstallerWizard}
      <button
        type="button"
        class="glass-pill px-3.5 py-2.5 rounded-2xl text-xs flex items-center justify-between gap-2 cursor-pointer"
        onclick={() => {
          uiAudio.playClick();
          onClose();
          onOpenInstallerWizard();
        }}
      >
        <span class="flex items-center gap-2 font-medium">
          <Wand2 class="w-4 h-4 text-[var(--accent)]" />
          <span>
            {lang === "ru"
              ? "Есть установщик setup.exe / .msi? Запустить мастер установки"
              : "Have a setup.exe / .msi installer? Launch Setup Wizard"}
          </span>
        </span>
        <span class="text-[var(--accent)] font-bold">→</span>
      </button>
    {/if}

    <form
      class="flex flex-col gap-4 text-xs"
      onsubmit={(e) => {
        e.preventDefault();
        handleSubmit();
      }}
    >
      <label class="flex flex-col gap-1.5">
        <span class="text-[var(--text-secondary)]">{t(lang, "gameTitle")}</span>
        <input
          type="text"
          required
          bind:value={title}
          class="px-3.5 py-2.5 rounded-xl bg-black/35 border border-white/15 focus:outline-none focus:border-[var(--accent)]"
        />
      </label>

      <div class="flex flex-col gap-1.5">
        <span class="text-[var(--text-secondary)]">{t(lang, "exePath")}</span>
        <div class="flex gap-2">
          <input
            type="text"
            required
            bind:value={exePath}
            class="flex-1 px-3.5 py-2.5 rounded-xl bg-black/35 border border-white/15 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
          />
          <button
            type="button"
            class="glass-pill px-3.5 rounded-xl flex items-center gap-1.5 cursor-pointer"
            onclick={browseExe}
          >
            <FolderOpen class="w-3.5 h-3.5" />
            {t(lang, "browse")}
          </button>
        </div>
      </div>

      <div class="grid grid-cols-2 gap-3">
        <div class="flex flex-col gap-1.5">
          <span class="text-[var(--text-secondary)]">{t(lang, "runner")}</span>
          <GlassSelect bind:value={runnerType} options={runnerOptions} fullWidth />
        </div>

        <label class="flex flex-col gap-1.5">
          <span class="text-[var(--text-secondary)]">Steam AppID</span>
          <input
            type="text"
            bind:value={steamAppId}
            placeholder="e.g. 1422450"
            class="px-3 py-2.5 rounded-xl bg-black/35 border border-white/15 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
          />
        </label>
      </div>
      <p class="text-[11px] text-[var(--text-secondary)] -mt-2">{t(lang, "steamAppIdOpt")}</p>

      {#if runnerType === "umu"}
        <label class="flex flex-col gap-1.5">
          <span class="text-[var(--text-secondary)]">{t(lang, "winePrefixOpt")}</span>
          <input
            type="text"
            bind:value={winePrefix}
            placeholder="Auto (~/.local/share/nopox-launcher/prefixes/...)"
            class="px-3.5 py-2.5 rounded-xl bg-black/35 border border-white/15 focus:outline-none focus:border-[var(--accent)] font-mono text-[11px]"
          />
        </label>
      {/if}

      <label class="flex items-center gap-2 cursor-pointer pt-1">
        <input type="checkbox" bind:checked={useGamemode} class="accent-[var(--accent)]" />
        <span>{t(lang, "useGamemode")}</span>
      </label>

      <div class="flex justify-end gap-2.5 pt-2">
        <button
          type="button"
          class="glass-pill px-4 py-2 rounded-xl cursor-pointer"
          onclick={onClose}
        >
          {t(lang, "cancel")}
        </button>
        <button
          type="submit"
          disabled={busy}
          class="btn-primary px-5 py-2 rounded-xl cursor-pointer disabled:opacity-50"
        >
          {t(lang, "add")}
        </button>
      </div>
    </form>
  </div>
</div>
