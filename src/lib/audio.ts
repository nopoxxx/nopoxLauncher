/**
 * PlayStation-inspired subtle procedural UI sound engine using Web Audio API.
 * Produces soft crystalline clicks, warm glass chimes, and resonant launch chords.
 */
class UiAudioEngine {
  private ctx: AudioContext | null = null;
  public enabled = true;
  public volume = 0.45;
  private lastHoverAt = 0;

  private ensureContext(): AudioContext | null {
    if (!this.enabled || this.volume <= 0.01) return null;
    if (!this.ctx && typeof window !== "undefined") {
      const AudioCtx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
      if (AudioCtx) this.ctx = new AudioCtx();
    }
    if (this.ctx && this.ctx.state === "suspended") {
      this.ctx.resume().catch(() => {});
    }
    return this.ctx;
  }

  private playTone(
    freqStart: number,
    freqEnd: number,
    durationSec: number,
    gainPeak: number,
    type: OscillatorType = "sine",
    delaySec = 0
  ): void {
    const ctx = this.ensureContext();
    if (!ctx) return;

    const now = ctx.currentTime + delaySec;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    const filter = ctx.createBiquadFilter();

    osc.type = type;
    osc.frequency.setValueAtTime(freqStart, now);
    if (freqEnd !== freqStart) {
      osc.frequency.exponentialRampToValueAtTime(Math.max(40, freqEnd), now + durationSec);
    }

    filter.type = "lowpass";
    filter.frequency.setValueAtTime(3200, now);

    const vol = gainPeak * this.volume;
    gain.gain.setValueAtTime(0.0001, now);
    gain.gain.linearRampToValueAtTime(vol, now + 0.008);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + durationSec);

    osc.connect(filter);
    filter.connect(gain);
    gain.connect(ctx.destination);

    osc.start(now);
    osc.stop(now + durationSec + 0.02);
  }

  /** Soft crystalline PS5-style focus tick */
  playHover(): void {
    const now = performance.now();
    if (now - this.lastHoverAt < 55) return;
    this.lastHoverAt = now;
    this.playTone(980, 1240, 0.045, 0.055, "sine");
  }

  /** Warm dual-harmonic confirm chime */
  playClick(): void {
    this.playTone(587.33, 659.25, 0.09, 0.12, "sine", 0);
    this.playTone(1174.66, 1318.5, 0.11, 0.05, "triangle", 0.012);
  }

  /** Gentle downward glass back tone */
  playBack(): void {
    this.playTone(523.25, 392.0, 0.1, 0.1, "sine", 0);
  }

  /** Lush harmonic PS-vibe launch chord */
  playLaunch(): void {
    this.playTone(329.63, 329.63, 0.42, 0.11, "sine", 0);
    this.playTone(493.88, 493.88, 0.44, 0.09, "sine", 0.05);
    this.playTone(659.25, 659.25, 0.5, 0.08, "triangle", 0.1);
    this.playTone(987.77, 987.77, 0.55, 0.05, "sine", 0.15);
  }

  /** Subtle success shimmer */
  playSuccess(): void {
    this.playTone(659.25, 659.25, 0.12, 0.09, "sine", 0);
    this.playTone(880.0, 880.0, 0.18, 0.09, "sine", 0.07);
  }

  /**
   * Achievement unlock sound: plays a user-selected custom .wav/.ogg/.mp3 file if provided,
   * or falls back to rich PlayStation-inspired trophy chimes (normal / rare / 100% platinum).
   */
  playAchievement(kind: "normal" | "rare" | "platinum", customSrc?: string | null): void {
    if (customSrc) {
      const audio = new Audio(customSrc);
      audio.volume = Math.max(0.05, Math.min(1, this.volume * 1.4));
      audio.play().catch(() => {
        this.playAchievementFallback(kind);
      });
      return;
    }
    this.playAchievementFallback(kind);
  }

  private playAchievementFallback(kind: "normal" | "rare" | "platinum"): void {
    if (kind === "platinum") {
      // Triumphant 100% Platinum fanfare
      this.playTone(523.25, 523.25, 0.3, 0.13, "sine", 0);
      this.playTone(659.25, 659.25, 0.3, 0.12, "sine", 0.09);
      this.playTone(783.99, 783.99, 0.35, 0.13, "triangle", 0.18);
      this.playTone(1046.5, 1046.5, 0.65, 0.15, "sine", 0.28);
      this.playTone(1318.51, 1318.51, 0.7, 0.09, "sine", 0.32);
      this.playTone(1567.98, 1567.98, 0.8, 0.06, "triangle", 0.36);
    } else if (kind === "rare") {
      // Shimmering Rare (<10%) golden chime
      this.playTone(587.33, 587.33, 0.24, 0.11, "sine", 0);
      this.playTone(880.0, 880.0, 0.28, 0.11, "triangle", 0.09);
      this.playTone(1174.66, 1174.66, 0.45, 0.12, "sine", 0.18);
      this.playTone(1760.0, 1760.0, 0.5, 0.06, "sine", 0.22);
    } else {
      // Clean PS-vibe trophy pop
      this.playTone(523.25, 523.25, 0.18, 0.11, "sine", 0);
      this.playTone(783.99, 783.99, 0.26, 0.12, "sine", 0.09);
      this.playTone(1046.5, 1046.5, 0.34, 0.08, "triangle", 0.16);
    }
  }
}

export const uiAudio = new UiAudioEngine();
