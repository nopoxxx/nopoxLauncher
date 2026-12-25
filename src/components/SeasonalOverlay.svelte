<script lang="ts">
  import { onDestroy, onMount } from "svelte";

  type SeasonMode = "auto" | "snow" | "sakura" | "leaves" | "fireflies";

  let {
    mode = "auto",
    paused = false,
  }: {
    mode?: SeasonMode;
    paused?: boolean;
  } = $props();

  let canvas: HTMLCanvasElement | undefined = $state();
  let rafId = 0;

  const resolvedSeason = $derived.by((): Exclude<SeasonMode, "auto"> => {
    if (mode !== "auto") return mode;
    const month = new Date().getMonth(); // 0=Jan..11=Dec
    if (month === 11 || month === 0 || month === 1) return "snow";
    if (month >= 2 && month <= 4) return "sakura";
    if (month >= 5 && month <= 7) return "fireflies";
    return "leaves";
  });

  interface Particle {
    x: number;
    y: number;
    vx: number;
    vy: number;
    size: number;
    rot: number;
    vRot: number;
    phase: number;
    alpha: number;
    tint: number;
  }

  onMount(() => {
    const COUNT = 32;
    const particles: Particle[] = [];

    const makeParticle = (w: number, h: number, randomY: boolean): Particle => ({
      x: Math.random() * w,
      y: randomY ? Math.random() * h : -16,
      vx: (Math.random() - 0.5) * 18,
      vy: 16 + Math.random() * 28,
      size: 2.2 + Math.random() * 4.2,
      rot: Math.random() * Math.PI * 2,
      vRot: (Math.random() - 0.5) * 1.4,
      phase: Math.random() * Math.PI * 2,
      alpha: 0.22 + Math.random() * 0.42,
      tint: Math.random(),
    });

    let lastTs = performance.now();

    const tick = (now: number) => {
      rafId = requestAnimationFrame(tick);
      if (paused || !canvas || document.hidden) return;

      const dt = Math.min(0.05, (now - lastTs) / 1000);
      lastTs = now;

      const w = canvas.clientWidth;
      const h = canvas.clientHeight;
      if (w === 0 || h === 0) return;
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
      }

      if (particles.length === 0) {
        for (let i = 0; i < COUNT; i++) {
          particles.push(makeParticle(w, h, true));
        }
      }

      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      ctx.clearRect(0, 0, w, h);

      const season = resolvedSeason;
      const tSec = now / 1000;

      for (const p of particles) {
        p.rot += p.vRot * dt;

        if (season === "fireflies") {
          p.x += Math.sin(tSec * 0.8 + p.phase) * 16 * dt;
          p.y += Math.cos(tSec * 0.65 + p.phase * 1.3) * 12 * dt;
          if (p.x < -10) p.x = w + 10;
          if (p.x > w + 10) p.x = -10;
          if (p.y < -10) p.y = h + 10;
          if (p.y > h + 10) p.y = -10;

          const glow = 0.25 + 0.55 * (0.5 + 0.5 * Math.sin(tSec * 2.2 + p.phase));
          ctx.fillStyle = `rgba(255, 232, 150, ${glow * p.alpha})`;
          ctx.beginPath();
          ctx.arc(p.x, p.y, p.size * 0.85, 0, Math.PI * 2);
          ctx.fill();
          continue;
        }

        const drift = season === "snow" ? 12 : 26;
        p.x += (p.vx + Math.sin(tSec * 0.9 + p.phase) * drift) * dt;
        p.y += p.vy * dt;

        if (p.y > h + 20 || p.x < -30 || p.x > w + 30) {
          Object.assign(p, makeParticle(w, h, false));
        }

        if (season === "snow") {
          ctx.fillStyle = `rgba(235, 244, 255, ${p.alpha})`;
          ctx.beginPath();
          ctx.arc(p.x, p.y, p.size * 0.55, 0, Math.PI * 2);
          ctx.fill();
        } else if (season === "sakura") {
          ctx.save();
          ctx.translate(p.x, p.y);
          ctx.rotate(p.rot);
          ctx.fillStyle =
            p.tint > 0.5
              ? `rgba(255, 188, 217, ${p.alpha})`
              : `rgba(255, 218, 235, ${p.alpha})`;
          ctx.beginPath();
          ctx.ellipse(0, 0, p.size * 1.15, p.size * 0.62, 0, 0, Math.PI * 2);
          ctx.fill();
          ctx.restore();
        } else {
          // Autumn leaves
          ctx.save();
          ctx.translate(p.x, p.y);
          ctx.rotate(p.rot);
          ctx.fillStyle =
            p.tint > 0.66
              ? `rgba(245, 158, 11, ${p.alpha})`
              : p.tint > 0.33
                ? `rgba(234, 88, 12, ${p.alpha})`
                : `rgba(220, 38, 38, ${p.alpha * 0.85})`;
          ctx.beginPath();
          ctx.ellipse(0, 0, p.size * 1.35, p.size * 0.68, 0, 0, Math.PI * 2);
          ctx.fill();
          ctx.restore();
        }
      }
    };

    rafId = requestAnimationFrame(tick);
  });

  onDestroy(() => {
    cancelAnimationFrame(rafId);
  });
</script>

<canvas
  bind:this={canvas}
  class="fixed inset-0 w-full h-full pointer-events-none z-[4]"
  aria-hidden="true"
></canvas>
