export type SoundPack = "ps4" | "ps5" | "switch" | "silent";

/**
 * Multi-pack procedural UI sound engine + silky PS4-inspired ambient menu synth.
 * Supports PS4 / PS5 / Switch / Silent UI packs and smooth ambient fade-out during games.
 */
class UiAudioEngine {
  private ctx: AudioContext | null = null;
  public enabled = true;
  public volume = 0.45;
  public soundPack: SoundPack = "ps4";
  private lastHoverAt = 0;

  // Ambient menu synth state
  private ambientEnabled = false;
  private ambientVolume = 0.25;
  private ambientPausedForGame = false;
  private ambientMasterGain: GainNode | null = null;
  private ambientOscs: OscillatorNode[] = [];
  private ambientLfo: OscillatorNode | null = null;
  private ambientChordTimer: number | null = null;
  private ambientChordIdx = 0;
  private ambientGestureBound = false;

  private ensureContext(allowWhenMuted = false): AudioContext | null {
    if (!allowWhenMuted && (!this.enabled || this.soundPack === "silent" || this.volume <= 0.01)) {
      return null;
    }
    if (!this.ctx && typeof window !== "undefined") {
      const AudioCtx =
        window.AudioContext ||
        (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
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
    delaySec = 0,
    filterCutoff = 3200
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
    filter.frequency.setValueAtTime(filterCutoff, now);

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

  /** Soft focus tick adapted per sound pack */
  playHover(): void {
    const now = performance.now();
    if (now - this.lastHoverAt < 55) return;
    this.lastHoverAt = now;

    if (this.soundPack === "ps5") {
      this.playTone(1320, 1580, 0.038, 0.045, "sine", 0, 4800);
      this.playTone(2640, 2900, 0.03, 0.018, "triangle", 0.004, 5200);
    } else if (this.soundPack === "switch") {
      this.playTone(420, 620, 0.03, 0.065, "triangle", 0, 1800);
    } else {
      // PS4 warm glass tick
      this.playTone(880, 1120, 0.048, 0.052, "sine", 0, 2600);
    }
  }

  /** Confirm chime adapted per sound pack */
  playClick(): void {
    if (this.soundPack === "ps5") {
      this.playTone(740, 880, 0.075, 0.1, "sine", 0, 4800);
      this.playTone(1480, 1760, 0.095, 0.045, "sine", 0.015, 5600);
    } else if (this.soundPack === "switch") {
      this.playTone(520, 780, 0.042, 0.11, "triangle", 0, 2200);
      this.playTone(1040, 1320, 0.038, 0.06, "sine", 0.025, 2800);
    } else {
      // PS4 warm dual-harmonic chime
      this.playTone(587.33, 659.25, 0.095, 0.12, "sine", 0, 3000);
      this.playTone(1174.66, 1318.5, 0.115, 0.05, "triangle", 0.012, 3200);
    }
  }

  /** Gentle downward back tone */
  playBack(): void {
    if (this.soundPack === "ps5") {
      this.playTone(659.25, 493.88, 0.085, 0.085, "sine", 0, 4200);
    } else if (this.soundPack === "switch") {
      this.playTone(460, 290, 0.055, 0.095, "triangle", 0, 1800);
    } else {
      this.playTone(523.25, 392.0, 0.11, 0.1, "sine", 0, 2600);
    }
  }

  /** Lush harmonic launch chord */
  playLaunch(): void {
    if (this.soundPack === "ps5") {
      this.playTone(440.0, 440.0, 0.45, 0.09, "sine", 0, 4800);
      this.playTone(659.25, 659.25, 0.48, 0.08, "sine", 0.04, 5200);
      this.playTone(987.77, 987.77, 0.55, 0.065, "triangle", 0.09, 5800);
      this.playTone(1318.51, 1318.51, 0.62, 0.045, "sine", 0.14, 6400);
    } else if (this.soundPack === "switch") {
      this.playTone(523.25, 523.25, 0.12, 0.11, "triangle", 0, 2600);
      this.playTone(783.99, 783.99, 0.16, 0.11, "triangle", 0.075, 2800);
      this.playTone(1046.5, 1046.5, 0.25, 0.1, "sine", 0.14, 3400);
    } else {
      // Signature warm PS4 launch chord
      this.playTone(329.63, 329.63, 0.48, 0.11, "sine", 0, 2600);
      this.playTone(493.88, 493.88, 0.52, 0.09, "sine", 0.055, 2800);
      this.playTone(659.25, 659.25, 0.58, 0.08, "triangle", 0.11, 3000);
      this.playTone(987.77, 987.77, 0.65, 0.05, "sine", 0.165, 3200);
    }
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
      this.playTone(523.25, 523.25, 0.3, 0.13, "sine", 0);
      this.playTone(659.25, 659.25, 0.3, 0.12, "sine", 0.09);
      this.playTone(783.99, 783.99, 0.35, 0.13, "triangle", 0.18);
      this.playTone(1046.5, 1046.5, 0.65, 0.15, "sine", 0.28);
      this.playTone(1318.51, 1318.51, 0.7, 0.09, "sine", 0.32);
      this.playTone(1567.98, 1567.98, 0.8, 0.06, "triangle", 0.36);
    } else if (kind === "rare") {
      this.playTone(587.33, 587.33, 0.24, 0.11, "sine", 0);
      this.playTone(880.0, 880.0, 0.28, 0.11, "triangle", 0.09);
      this.playTone(1174.66, 1174.66, 0.45, 0.12, "sine", 0.18);
      this.playTone(1760.0, 1760.0, 0.5, 0.06, "sine", 0.22);
    } else {
      this.playTone(523.25, 523.25, 0.18, 0.11, "sine", 0);
      this.playTone(783.99, 783.99, 0.26, 0.12, "sine", 0.09);
      this.playTone(1046.5, 1046.5, 0.34, 0.08, "triangle", 0.16);
    }
  }

  /**
   * Configure the PS4-inspired warm ambient menu pad.
   * Automatically fades out smoothly when a game is running and fades back in upon return.
   */
  configureAmbient(enabled: boolean, volume: number, isGameRunning: boolean): void {
    this.ambientEnabled = enabled;
    this.ambientVolume = Math.max(0, Math.min(1, volume));
    this.ambientPausedForGame = isGameRunning;

    if (!enabled) {
      this.stopAmbient(1.2);
      return;
    }

    if (this.ambientOscs.length === 0) {
      this.bindAmbientStartGesture();
      // Try starting immediately if context already active
      if (this.ctx && this.ctx.state === "running") {
        this.startAmbientSynth();
      }
    } else {
      this.updateAmbientGain();
    }
  }

  private bindAmbientStartGesture(): void {
    if (this.ambientGestureBound || typeof window === "undefined") return;
    this.ambientGestureBound = true;
    const kick = () => {
      if (this.ambientEnabled && this.ambientOscs.length === 0) {
        this.startAmbientSynth();
      }
      window.removeEventListener("pointerdown", kick);
      window.removeEventListener("keydown", kick);
      this.ambientGestureBound = false;
    };
    window.addEventListener("pointerdown", kick, { once: true, passive: true });
    window.addEventListener("keydown", kick, { once: true, passive: true });
  }

  private startAmbientSynth(): void {
    const ctx = this.ensureContext(true);
    if (!ctx || this.ambientOscs.length > 0) return;

    // Classic warm PS4-esque evolving suspended chords (Hz)
    const chords: number[][] = [
      [130.81, 196.0, 293.66, 329.63], // Cadd9
      [110.0, 164.81, 246.94, 261.63], // Am9
      [87.31, 130.81, 196.0, 220.0], // Fmaj9
      [98.0, 146.83, 220.0, 246.94], // G6/9
    ];

    const master = ctx.createGain();
    master.gain.setValueAtTime(0.0001, ctx.currentTime);

    const filter = ctx.createBiquadFilter();
    filter.type = "lowpass";
    filter.frequency.setValueAtTime(480, ctx.currentTime);
    filter.Q.setValueAtTime(0.7, ctx.currentTime);

    // Subtle slow breathing LFO on filter cutoff
    const lfo = ctx.createOscillator();
    const lfoGain = ctx.createGain();
    lfo.type = "sine";
    lfo.frequency.setValueAtTime(0.075, ctx.currentTime);
    lfoGain.gain.setValueAtTime(140, ctx.currentTime);
    lfo.connect(lfoGain);
    lfoGain.connect(filter.frequency);
    lfo.start();

    filter.connect(master);
    master.connect(ctx.destination);

    const initial = chords[0];
    const oscs: OscillatorNode[] = [];
    initial.forEach((freq, idx) => {
      const osc = ctx.createOscillator();
      const voiceGain = ctx.createGain();
      osc.type = idx === 0 ? "sine" : idx === 3 ? "triangle" : "sine";
      osc.frequency.setValueAtTime(freq, ctx.currentTime);
      osc.detune.setValueAtTime((idx - 1.5) * 4.5, ctx.currentTime);
      voiceGain.gain.setValueAtTime(idx === 0 ? 0.34 : 0.22, ctx.currentTime);
      osc.connect(voiceGain);
      voiceGain.connect(filter);
      osc.start();
      oscs.push(osc);
    });

    this.ambientMasterGain = master;
    this.ambientOscs = oscs;
    this.ambientLfo = lfo;
    this.ambientChordIdx = 0;

    this.updateAmbientGain();

    // Gently morph chord every 9.5 seconds with a silky 4.5s glide
    this.ambientChordTimer = window.setInterval(() => {
      if (!this.ctx || this.ambientOscs.length === 0) return;
      this.ambientChordIdx = (this.ambientChordIdx + 1) % chords.length;
      const nextChord = chords[this.ambientChordIdx];
      const now = this.ctx.currentTime;
      this.ambientOscs.forEach((osc, i) => {
        const target = nextChord[i] ?? nextChord[0];
        osc.frequency.cancelScheduledValues(now);
        osc.frequency.setValueAtTime(osc.frequency.value, now);
        osc.frequency.linearRampToValueAtTime(target, now + 4.5);
      });
    }, 9500);
  }

  private updateAmbientGain(): void {
    if (!this.ctx || !this.ambientMasterGain) return;
    const now = this.ctx.currentTime;
    const target =
      !this.ambientEnabled || this.ambientPausedForGame
        ? 0.0001
        : Math.max(0.0001, this.ambientVolume * 0.14);
    const ramp = this.ambientPausedForGame ? 1.6 : 2.4;
    this.ambientMasterGain.gain.cancelScheduledValues(now);
    this.ambientMasterGain.gain.setValueAtTime(
      Math.max(0.0001, this.ambientMasterGain.gain.value),
      now
    );
    this.ambientMasterGain.gain.exponentialRampToValueAtTime(target, now + ramp);
  }

  private stopAmbient(fadeSec = 1.0): void {
    if (this.ambientChordTimer !== null) {
      clearInterval(this.ambientChordTimer);
      this.ambientChordTimer = null;
    }
    if (!this.ctx || !this.ambientMasterGain) return;
    const now = this.ctx.currentTime;
    const oscs = this.ambientOscs;
    const lfo = this.ambientLfo;
    const master = this.ambientMasterGain;
    this.ambientOscs = [];
    this.ambientLfo = null;
    this.ambientMasterGain = null;

    master.gain.cancelScheduledValues(now);
    master.gain.setValueAtTime(Math.max(0.0001, master.gain.value), now);
    master.gain.exponentialRampToValueAtTime(0.0001, now + fadeSec);
    setTimeout(() => {
      oscs.forEach((o) => {
        try {
          o.stop();
        } catch {}
      });
      try {
        lfo?.stop();
      } catch {}
    }, Math.round(fadeSec * 1000) + 120);
  }
}

export const uiAudio = new UiAudioEngine();
