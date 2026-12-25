<script lang="ts">
  import { Check, ChevronDown } from "lucide-svelte";
  import { uiAudio } from "../lib/audio";

  export interface SelectOption {
    value: string;
    label: string;
  }

  let {
    value = $bindable(""),
    options,
    onchange,
    compact = false,
    fullWidth = false,
  }: {
    value: string;
    options: SelectOption[];
    onchange?: (val: string) => void;
    compact?: boolean;
    fullWidth?: boolean;
  } = $props();

  let open = $state(false);
  let rootEl: HTMLDivElement | undefined = $state();

  const selectedLabel = $derived(
    options.find((o) => o.value === value)?.label ?? options[0]?.label ?? ""
  );

  function selectOption(val: string) {
    uiAudio.playClick();
    value = val;
    open = false;
    onchange?.(val);
  }

  function handleWindowClick(e: MouseEvent) {
    if (open && rootEl && !rootEl.contains(e.target as Node)) {
      open = false;
    }
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (open && e.key === "Escape") {
      open = false;
    }
  }
</script>

<svelte:window onclick={handleWindowClick} onkeydown={handleWindowKeydown} />

<div bind:this={rootEl} class="relative {fullWidth ? 'w-full' : 'inline-block'}">
  <button
    type="button"
    class="glass-pill flex items-center justify-between gap-2.5 rounded-xl text-xs font-medium cursor-pointer text-[var(--text-primary)] {fullWidth
      ? 'w-full'
      : ''} {compact ? 'px-3 py-2' : 'px-3.5 py-2.5'}"
    style={open
      ? "border-color: rgba(var(--rgb-primary), 0.65); background: rgba(var(--rgb-surface-highest), 0.85);"
      : ""}
    onmouseenter={() => uiAudio.playHover()}
    onclick={() => {
      uiAudio.playClick();
      open = !open;
    }}
  >
    <span class="truncate">{selectedLabel}</span>
    <ChevronDown
      class="w-3.5 h-3.5 shrink-0 text-[var(--text-secondary)] transition-transform duration-300 ease-out {open
        ? 'rotate-180'
        : ''}"
    />
  </button>

  {#if open}
    <div
      class="dropdown-enter absolute right-0 mt-1.5 min-w-full w-max max-w-[260px] z-50 rounded-2xl p-1.5 shadow-2xl border flex flex-col gap-0.5"
      style="background: rgba(var(--rgb-surface-container), 0.96); border-color: rgba(var(--rgb-outline), 0.45); backdrop-filter: blur(14px);"
    >
      {#each options as opt (opt.value)}
        <button
          type="button"
          class="w-full text-left px-3 py-2 rounded-xl text-xs font-medium flex items-center justify-between gap-3 transition-colors duration-250 cursor-pointer"
          style={opt.value === value
            ? "background: rgba(var(--rgb-primary), 0.22); color: var(--text-primary);"
            : "color: var(--text-secondary);"}
          onmouseenter={(e) => {
            uiAudio.playHover();
            if (opt.value !== value) {
              (e.currentTarget as HTMLButtonElement).style.background =
                "rgba(var(--rgb-surface-highest), 0.7)";
              (e.currentTarget as HTMLButtonElement).style.color = "var(--text-primary)";
            }
          }}
          onmouseleave={(e) => {
            if (opt.value !== value) {
              (e.currentTarget as HTMLButtonElement).style.background = "transparent";
              (e.currentTarget as HTMLButtonElement).style.color = "var(--text-secondary)";
            }
          }}
          onclick={() => selectOption(opt.value)}
        >
          <span class="truncate">{opt.label}</span>
          {#if opt.value === value}
            <Check class="w-3.5 h-3.5 shrink-0 text-[var(--accent)]" />
          {/if}
        </button>
      {/each}
    </div>
  {/if}
</div>
