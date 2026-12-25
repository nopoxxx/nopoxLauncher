<script lang="ts">
  import { onMount } from "svelte";

  let fps = $state(0);
  let frameMs = $state(0);

  onMount(() => {
    let rafId = 0;
    let frames = 0;
    let windowStart = performance.now();

    const tick = (now: number) => {
      frames++;
      const elapsed = now - windowStart;
      if (elapsed >= 500) {
        fps = Math.round((frames * 1000) / elapsed);
        frameMs = Number((elapsed / frames).toFixed(1));
        frames = 0;
        windowStart = now;
      }
      rafId = requestAnimationFrame(tick);
    };
    rafId = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(rafId);
  });

  const badgeColor = $derived(
    fps >= 110
      ? "#5ef2a5"
      : fps >= 58
        ? "#8ab4f8"
        : fps >= 35
          ? "#fbbf24"
          : "#ff6b7a"
  );
</script>

<div
  class="fixed top-3 right-3 z-[60] pointer-events-none select-none px-2.5 py-1 rounded-xl border border-white/15 bg-black/70 font-mono text-[11px] font-bold flex items-center gap-2 shadow-lg"
>
  <span class="w-1.5 h-1.5 rounded-full" style="background: {badgeColor};"></span>
  <span style="color: {badgeColor};">{fps || "--"} FPS</span>
  <span class="text-white/45 text-[10px]">{frameMs ? `${frameMs}ms` : ""}</span>
</div>
