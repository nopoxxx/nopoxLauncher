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
    tilt: number;
    vTilt: number;
    phase: number;
    alpha: number;
    tint: number;
  }

  /** Realistic sakura petal with delicate apical notch and soft pink-to-ivory gradient */
  function drawSakuraPetal(ctx: CanvasRenderingContext2D, p: Particle) {
    const s = p.size * 1.45;
    const flutter = 0.42 + 0.58 * Math.abs(Math.cos(p.tilt));
    ctx.save();
    ctx.translate(p.x, p.y);
    ctx.rotate(p.rot);
    ctx.scale(1, flutter);

    const grad = ctx.createLinearGradient(0, -s, 0, s);
    if (p.tint > 0.5) {
      grad.addColorStop(0, `rgba(255, 224, 238, ${p.alpha * 1.15})`);
      grad.addColorStop(0.55, `rgba(255, 174, 208, ${p.alpha * 1.05})`);
      grad.addColorStop(1, `rgba(244, 134, 178, ${p.alpha * 0.9})`);
    } else {
      grad.addColorStop(0, `rgba(255, 240, 246, ${p.alpha * 1.1})`);
      grad.addColorStop(0.6, `rgba(255, 196, 222, ${p.alpha})`);
      grad.addColorStop(1, `rgba(248, 152, 192, ${p.alpha * 0.85})`);
    }

    ctx.fillStyle = grad;
    ctx.beginPath();
    // Base tip at bottom (0, s), wide soft shoulders, signature notch at top (0, -s * 0.65)
    ctx.moveTo(0, s);
    ctx.bezierCurveTo(s * 0.95, s * 0.55, s * 0.92, -s * 0.65, s * 0.28, -s * 0.95);
    ctx.quadraticCurveTo(s * 0.08, -s * 0.72, 0, -s * 0.58);
    ctx.quadraticCurveTo(-s * 0.08, -s * 0.72, -s * 0.28, -s * 0.95);
    ctx.bezierCurveTo(-s * 0.92, -s * 0.65, -s * 0.95, s * 0.55, 0, s);
    ctx.closePath();
    ctx.fill();

    // Subtle petal highlight vein
    ctx.strokeStyle = `rgba(255, 245, 250, ${p.alpha * 0.35})`;
    ctx.lineWidth = 0.7;
    ctx.beginPath();
    ctx.moveTo(0, s * 0.85);
    ctx.lineTo(0, -s * 0.35);
    ctx.stroke();

    ctx.restore();
  }

  /** Realistic 5-lobed autumn maple leaf with petiole stem and central veins */
  function drawAutumnLeaf(ctx: CanvasRenderingContext2D, p: Particle) {
    const s = p.size * 1.65;
    const tumble = 0.45 + 0.55 * Math.abs(Math.cos(p.tilt));
    ctx.save();
    ctx.translate(p.x, p.y);
    ctx.rotate(p.rot);
    ctx.scale(1, tumble);

    const [cTop, cBot] =
      p.tint > 0.66
        ? [`rgba(251, 191, 36, ${p.alpha * 1.15})`, `rgba(217, 119, 6, ${p.alpha * 0.95})`]
        : p.tint > 0.33
          ? [`rgba(249, 115, 22, ${p.alpha * 1.15})`, `rgba(180, 62, 16, ${p.alpha * 0.95})`]
          : [`rgba(239, 68, 68, ${p.alpha * 1.1})`, `rgba(153, 27, 27, ${p.alpha * 0.9})`];

    const grad = ctx.createLinearGradient(0, -s, 0, s);
    grad.addColorStop(0, cTop);
    grad.addColorStop(1, cBot);

    ctx.fillStyle = grad;
    ctx.beginPath();
    // 5-lobed stylized maple silhouette
    ctx.moveTo(0, s * 0.55);
    ctx.lineTo(s * 0.42, s * 0.62);
    ctx.lineTo(s * 0.36, s * 0.32);
    ctx.lineTo(s * 0.98, s * 0.14);
    ctx.lineTo(s * 0.62, -s * 0.12);
    ctx.lineTo(s * 0.72, -s * 0.48);
    ctx.lineTo(s * 0.28, -s * 0.36);
    ctx.lineTo(0, -s * 1.02);
    ctx.lineTo(-s * 0.28, -s * 0.36);
    ctx.lineTo(-s * 0.72, -s * 0.48);
    ctx.lineTo(-s * 0.62, -s * 0.12);
    ctx.lineTo(-s * 0.98, s * 0.14);
    ctx.lineTo(-s * 0.36, s * 0.32);
    ctx.lineTo(-s * 0.42, s * 0.62);
    ctx.closePath();
    ctx.fill();

    // Stem & primary veins
    ctx.strokeStyle = `rgba(92, 34, 10, ${p.alpha * 0.65})`;
    ctx.lineWidth = 0.9;
    ctx.beginPath();
    ctx.moveTo(0, s * 1.05);
    ctx.lineTo(0, -s * 0.78);
    ctx.moveTo(0, s * 0.25);
    ctx.lineTo(s * 0.62, s * 0.08);
    ctx.moveTo(0, s * 0.25);
    ctx.lineTo(-s * 0.62, s * 0.08);
    ctx.stroke();

    ctx.restore();
  }

  /** Soft snowflake (mix of bokeh snow dots and delicate 6-point crystals) */
  function drawSnowflake(ctx: CanvasRenderingContext2D, p: Particle) {
    if (p.tint > 0.68) {
      const r = p.size * 1.05;
      ctx.save();
      ctx.translate(p.x, p.y);
      ctx.rotate(p.rot);
      ctx.strokeStyle = `rgba(235, 245, 255, ${p.alpha * 0.95})`;
      ctx.lineWidth = 0.9;
      for (let i = 0; i < 3; i++) {
        ctx.rotate(Math.PI / 3);
        ctx.beginPath();
        ctx.moveTo(-r, 0);
        ctx.lineTo(r, 0);
        ctx.stroke();
      }
      ctx.restore();
    } else {
      ctx.fillStyle = `rgba(235, 244, 255, ${p.alpha})`;
      ctx.beginPath();
      ctx.arc(p.x, p.y, p.size * 0.55, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  onMount(() => {
    const COUNT = 32;
    const particles: Particle[] = [];

    const makeParticle = (w: number, h: number, randomY: boolean): Particle => ({
      x: Math.random() * w,
      y: randomY ? Math.random() * h : -22,
      vx: (Math.random() - 0.35) * 20,
      vy: 16 + Math.random() * 26,
      size: 3.0 + Math.random() * 4.4,
      rot: Math.random() * Math.PI * 2,
      vRot: (Math.random() - 0.5) * 1.35,
      tilt: Math.random() * Math.PI * 2,
      vTilt: 1.2 + Math.random() * 1.6,
      phase: Math.random() * Math.PI * 2,
      alpha: 0.26 + Math.random() * 0.44,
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
        p.tilt += p.vTilt * dt;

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
          ctx.arc(p.x, p.y, p.size * 0.72, 0, Math.PI * 2);
          ctx.fill();
          continue;
        }

        const drift = season === "snow" ? 12 : 28;
        p.x += (p.vx + Math.sin(tSec * 0.9 + p.phase) * drift) * dt;
        p.y += p.vy * dt;

        if (p.y > h + 26 || p.x < -36 || p.x > w + 36) {
          Object.assign(p, makeParticle(w, h, false));
        }

        if (season === "snow") {
          drawSnowflake(ctx, p);
        } else if (season === "sakura") {
          drawSakuraPetal(ctx, p);
        } else {
          drawAutumnLeaf(ctx, p);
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
