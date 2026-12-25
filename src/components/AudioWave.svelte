<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { api } from "../lib/api";

  let { paused = false }: { paused?: boolean } = $props();

  let canvas: HTMLCanvasElement | undefined = $state();
  let targetBands = new Float32Array(24);
  let displayBands = new Float32Array(24);
  let unlisten: (() => void) | null = null;
  let rafId = 0;

  function readCssRgb(name: string, fallback: string): string {
    const val = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
    return val || fallback;
  }

  onMount(async () => {
    unlisten = await api.onAudioSpectrum((bands) => {
      for (let i = 0; i < 24 && i < bands.length; i++) {
        targetBands[i] = bands[i];
      }
    });

    let phase = 0;
    let lastTs = performance.now();

    const drawRibbon = (
      ctx: CanvasRenderingContext2D,
      w: number,
      h: number,
      rgb: string,
      alpha: number,
      baseY: number,
      ampScale: number,
      phaseOffset: number,
      bandShift: number
    ) => {
      const pts: { x: number; y: number }[] = [];
      const count = 24;
      for (let i = 0; i <= count; i++) {
        const u = i / count;
        const x = u * w;
        const bi = Math.min(23, Math.max(0, (i + bandShift) % 24));
        const spec = displayBands[bi];
        // Subtle calm idle breathing wave + strong live audio reactivity
        const idle = Math.sin(u * Math.PI * 2.4 + phase + phaseOffset) * 5.5;
        const edgeFade = Math.sin(u * Math.PI);
        const reactive = spec * ampScale * (0.45 + 0.55 * edgeFade);
        const y = baseY - reactive + idle * (0.4 + 0.6 * edgeFade);
        pts.push({ x, y });
      }

      ctx.beginPath();
      ctx.moveTo(0, h);
      ctx.lineTo(pts[0].x, pts[0].y);
      for (let i = 0; i < pts.length - 1; i++) {
        const xc = (pts[i].x + pts[i + 1].x) * 0.5;
        const yc = (pts[i].y + pts[i + 1].y) * 0.5;
        ctx.quadraticCurveTo(pts[i].x, pts[i].y, xc, yc);
      }
      ctx.lineTo(w, pts[pts.length - 1].y);
      ctx.lineTo(w, h);
      ctx.closePath();

      const grad = ctx.createLinearGradient(0, baseY - ampScale, 0, h);
      grad.addColorStop(0, `rgba(${rgb}, ${alpha})`);
      grad.addColorStop(1, `rgba(${rgb}, 0.0)`);
      ctx.fillStyle = grad;
      ctx.fill();

      // Crisp luminous crest stroke
      ctx.beginPath();
      ctx.moveTo(pts[0].x, pts[0].y);
      for (let i = 0; i < pts.length - 1; i++) {
        const xc = (pts[i].x + pts[i + 1].x) * 0.5;
        const yc = (pts[i].y + pts[i + 1].y) * 0.5;
        ctx.quadraticCurveTo(pts[i].x, pts[i].y, xc, yc);
      }
      ctx.strokeStyle = `rgba(${rgb}, ${Math.min(0.65, alpha * 2.1)})`;
      ctx.lineWidth = 1.5;
      ctx.stroke();
    };

    const tick = (now: number) => {
      rafId = requestAnimationFrame(tick);
      if (paused || !canvas || document.hidden) return;

      const dt = Math.min(0.05, (now - lastTs) / 1000);
      lastTs = now;
      phase += dt * 1.15;

      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const w = canvas.clientWidth;
      const h = canvas.clientHeight;
      if (w === 0 || h === 0) return;
      if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
        canvas.width = Math.round(w * dpr);
        canvas.height = Math.round(h * dpr);
      }

      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, w, h);

      // Frame-rate-independent smoothing
      const lerp = 1 - Math.exp(-dt * 14);
      for (let i = 0; i < 24; i++) {
        displayBands[i] += (targetBands[i] - displayBands[i]) * lerp;
      }

      const rgb1 = readCssRgb("--rgb-primary", "180, 151, 255");
      const rgb2 = readCssRgb("--rgb-secondary", "138, 180, 248");
      const rgb3 = readCssRgb("--rgb-tertiary", "242, 139, 130");

      drawRibbon(ctx, w, h, rgb3, 0.14, h * 0.78, h * 0.58, 2.2, 6);
      drawRibbon(ctx, w, h, rgb2, 0.2, h * 0.82, h * 0.64, 1.1, 3);
      drawRibbon(ctx, w, h, rgb1, 0.26, h * 0.86, h * 0.7, 0.0, 0);
    };

    rafId = requestAnimationFrame(tick);
  });

  onDestroy(() => {
    cancelAnimationFrame(rafId);
    unlisten?.();
  });
</script>

<canvas
  bind:this={canvas}
  class="fixed inset-x-0 bottom-0 h-[112px] w-full pointer-events-none z-[5]"
  aria-hidden="true"
></canvas>
