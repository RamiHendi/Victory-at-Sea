/**
 * Procedural Web Audio synthesizer for Battleship: Victory at Sea.
 * Zero external audio files required — synthesizes:
 * - Seamless looping epic ocean background ambience (swelling waves, deep sea wind, naval hull drone)
 * - Clean fade-in on round start & fade-out on match end
 * - Tactile peg insertion click & peg undo pop
 * - Confirmed Miss: sea splash SFX
 * - Confirmed Hit: naval impact explosion SFX
 * - Ship Sunk: deep resonant blast + horn
 * - Victory / Defeat chords
 */

class NavalAudioEngine {
  private ctx: AudioContext | null = null;
  private masterGain: GainNode | null = null;
  private limiter: DynamicsCompressorNode | null = null;
  private driveCurve: Float32Array<ArrayBuffer> | null = null;
  private oceanGain: GainNode | null = null;
  private oceanNodes: AudioNode[] = [];
  private oceanRunning = false;
  private muted = false;
  private volume = 0.65;

  private getSaturationCurve(): Float32Array<ArrayBuffer> {
    if (this.driveCurve) return this.driveCurve;
    const samples = 2048;
    const curve = new Float32Array(new ArrayBuffer(samples * 4));
    const k = 18;
    for (let i = 0; i < samples; i++) {
      const x = (i * 2) / samples - 1;
      curve[i] = ((3 + k) * x * 20 * (Math.PI / 180)) / (Math.PI + k * Math.abs(x));
    }
    this.driveCurve = curve;
    return curve;
  }

  private ensureContext(): AudioContext | null {
    if (typeof window === 'undefined') return null;
    if (!this.ctx) {
      const AudioCtx =
        window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
      if (!AudioCtx) return null;
      this.ctx = new AudioCtx();

      // Master dynamics limiter so intense explosions & bomb splashes stay punchy without harsh clipping
      this.limiter = this.ctx.createDynamicsCompressor();
      this.limiter.threshold.value = -6;
      this.limiter.knee.value = 10;
      this.limiter.ratio.value = 10;
      this.limiter.attack.value = 0.002;
      this.limiter.release.value = 0.14;

      this.masterGain = this.ctx.createGain();
      this.masterGain.gain.value = this.muted ? 0 : this.volume;
      this.masterGain.connect(this.limiter);
      this.limiter.connect(this.ctx.destination);
    }
    if (this.ctx.state === 'suspended') {
      void this.ctx.resume();
    }
    return this.ctx;
  }

  public unlock(): void {
    this.ensureContext();
  }

  public setMuted(muted: boolean): void {
    this.muted = muted;
    if (this.ctx && this.masterGain) {
      const now = this.ctx.currentTime;
      this.masterGain.gain.cancelScheduledValues(now);
      this.masterGain.gain.setTargetAtTime(muted ? 0 : this.volume, now, 0.08);
    }
  }

  public isMuted(): boolean {
    return this.muted;
  }

  public setVolume(vol: number): void {
    this.volume = Math.max(0, Math.min(1, vol));
    if (this.ctx && this.masterGain && !this.muted) {
      const now = this.ctx.currentTime;
      this.masterGain.gain.cancelScheduledValues(now);
      this.masterGain.gain.setTargetAtTime(this.volume, now, 0.06);
    }
  }

  public getVolume(): number {
    return this.volume;
  }

  private createNoiseBuffer(ctx: AudioContext, seconds: number, kind: 'white' | 'pink' | 'brown'): AudioBuffer {
    const sampleRate = ctx.sampleRate;
    const length = Math.floor(sampleRate * seconds);
    const buffer = ctx.createBuffer(2, length, sampleRate);

    for (let ch = 0; ch < 2; ch++) {
      const out = buffer.getChannelData(ch);
      if (kind === 'white') {
        for (let i = 0; i < length; i++) {
          out[i] = Math.random() * 2 - 1;
        }
      } else if (kind === 'pink') {
        let b0 = 0, b1 = 0, b2 = 0, b3 = 0, b4 = 0, b5 = 0, b6 = 0;
        for (let i = 0; i < length; i++) {
          const white = Math.random() * 2 - 1;
          b0 = 0.99886 * b0 + white * 0.0555179;
          b1 = 0.99332 * b1 + white * 0.0750759;
          b2 = 0.96900 * b2 + white * 0.1538520;
          b3 = 0.86650 * b3 + white * 0.3104856;
          b4 = 0.55000 * b4 + white * 0.5329522;
          b5 = -0.7616 * b5 - white * 0.0168980;
          out[i] = (b0 + b1 + b2 + b3 + b4 + b5 + b6 + white * 0.5362) * 0.09;
          b6 = white * 0.115926;
        }
      } else {
        let last = 0;
        for (let i = 0; i < length; i++) {
          const white = Math.random() * 2 - 1;
          last = (last + 0.022 * white) / 1.022;
          out[i] = last * 3.2;
        }
      }
      // Seamless loop crossfade over last 0.4s
      const fadeSamples = Math.min(Math.floor(sampleRate * 0.4), Math.floor(length / 4));
      for (let i = 0; i < fadeSamples; i++) {
        const t = i / fadeSamples;
        out[length - fadeSamples + i] =
          out[length - fadeSamples + i] * (1 - t) + out[i] * t;
      }
    }
    return buffer;
  }

  /** Starts looping epic ocean waves, deep sea wind, and subtle naval atmosphere */
  public startOceanAmbience(): void {
    const ctx = this.ensureContext();
    if (!ctx || !this.masterGain) return;
    if (this.oceanRunning) {
      if (this.oceanGain) {
        const now = ctx.currentTime;
        this.oceanGain.gain.cancelScheduledValues(now);
        this.oceanGain.gain.setTargetAtTime(0.42, now, 0.9);
      }
      return;
    }

    this.oceanRunning = true;
    const oceanBus = ctx.createGain();
    oceanBus.gain.setValueAtTime(0.001, ctx.currentTime);
    oceanBus.gain.linearRampToValueAtTime(0.42, ctx.currentTime + 2.2);
    oceanBus.connect(this.masterGain);
    this.oceanGain = oceanBus;

    // Layer 1: Deep swelling brown-noise ocean surf
    const surfSrc = ctx.createBufferSource();
    surfSrc.buffer = this.createNoiseBuffer(ctx, 8, 'brown');
    surfSrc.loop = true;

    const surfFilter = ctx.createBiquadFilter();
    surfFilter.type = 'lowpass';
    surfFilter.frequency.value = 340;
    surfFilter.Q.value = 0.9;

    const surfLfo = ctx.createOscillator();
    surfLfo.type = 'sine';
    surfLfo.frequency.value = 0.13; // ~7.7s wave period
    const surfLfoGain = ctx.createGain();
    surfLfoGain.gain.value = 180;
    surfLfo.connect(surfLfoGain);
    surfLfoGain.connect(surfFilter.frequency);

    const surfGain = ctx.createGain();
    surfGain.gain.value = 0.65;
    surfSrc.connect(surfFilter);
    surfFilter.connect(surfGain);
    surfGain.connect(oceanBus);

    // Layer 2: Sea wind & crest spray (pink noise bandpass)
    const windSrc = ctx.createBufferSource();
    windSrc.buffer = this.createNoiseBuffer(ctx, 6, 'pink');
    windSrc.loop = true;

    const windFilter = ctx.createBiquadFilter();
    windFilter.type = 'bandpass';
    windFilter.frequency.value = 680;
    windFilter.Q.value = 1.6;

    const windLfo = ctx.createOscillator();
    windLfo.type = 'sine';
    windLfo.frequency.value = 0.085;
    const windLfoGain = ctx.createGain();
    windLfoGain.gain.value = 260;
    windLfo.connect(windLfoGain);
    windLfoGain.connect(windFilter.frequency);

    const windGain = ctx.createGain();
    windGain.gain.value = 0.22;
    windSrc.connect(windFilter);
    windFilter.connect(windGain);
    windGain.connect(oceanBus);

    // Layer 3: Subtle epic naval brass/sub-bass swell drone
    const droneOsc1 = ctx.createOscillator();
    droneOsc1.type = 'triangle';
    droneOsc1.frequency.value = 55; // A1 deep hull tone
    const droneOsc2 = ctx.createOscillator();
    droneOsc2.type = 'sine';
    droneOsc2.frequency.value = 82.41; // E2 fifth harmonic
    const droneFilter = ctx.createBiquadFilter();
    droneFilter.type = 'lowpass';
    droneFilter.frequency.value = 140;
    const droneGain = ctx.createGain();
    droneGain.gain.value = 0.08;

    droneOsc1.connect(droneFilter);
    droneOsc2.connect(droneFilter);
    droneFilter.connect(droneGain);
    droneGain.connect(oceanBus);

    surfSrc.start();
    surfLfo.start();
    windSrc.start();
    windLfo.start();
    droneOsc1.start();
    droneOsc2.start();

    this.oceanNodes = [
      surfSrc, surfFilter, surfLfo, surfLfoGain, surfGain,
      windSrc, windFilter, windLfo, windLfoGain, windGain,
      droneOsc1, droneOsc2, droneFilter, droneGain, oceanBus,
    ];
  }

  /** Cleanly fades out and stops ocean ambience when match ends or exits */
  public stopOceanAmbience(fadeSeconds = 1.6): void {
    if (!this.oceanRunning || !this.ctx || !this.oceanGain) return;
    const now = this.ctx.currentTime;
    this.oceanGain.gain.cancelScheduledValues(now);
    this.oceanGain.gain.setValueAtTime(Math.max(0.001, this.oceanGain.gain.value), now);
    this.oceanGain.gain.exponentialRampToValueAtTime(0.0001, now + fadeSeconds);

    const nodesToStop = [...this.oceanNodes];
    this.oceanRunning = false;
    this.oceanNodes = [];
    this.oceanGain = null;

    window.setTimeout(() => {
      for (const n of nodesToStop) {
        try {
          if ('stop' in n && typeof (n as OscillatorNode).stop === 'function') {
            (n as OscillatorNode).stop();
          }
          n.disconnect();
        } catch {
          // already stopped
        }
      }
    }, Math.ceil((fadeSeconds + 0.15) * 1000));
  }

  /** Tactile plastic peg click when placing ghosty-grey peg */
  public playPegPlace(): void {
    const ctx = this.ensureContext();
    if (!ctx || !this.masterGain) return;
    const now = ctx.currentTime;

    const osc = ctx.createOscillator();
    osc.type = 'triangle';
    osc.frequency.setValueAtTime(520, now);
    osc.frequency.exponentialRampToValueAtTime(240, now + 0.055);

    const gain = ctx.createGain();
    gain.gain.setValueAtTime(0.24, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.065);

    osc.connect(gain);
    gain.connect(this.masterGain);
    osc.start(now);
    osc.stop(now + 0.07);
  }

  /** Soft pop when undoing a ghosty-grey peg */
  public playPegUndo(): void {
    const ctx = this.ensureContext();
    if (!ctx || !this.masterGain) return;
    const now = ctx.currentTime;

    const osc = ctx.createOscillator();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(260, now);
    osc.frequency.exponentialRampToValueAtTime(480, now + 0.055);

    const gain = ctx.createGain();
    gain.gain.setValueAtTime(0.18, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.06);

    osc.connect(gain);
    gain.connect(this.masterGain);
    osc.start(now);
    osc.stop(now + 0.065);
  }

  /**
   * Intense naval bomb water-plunge & towering ocean geyser splash SFX
   * Triggered ONLY upon turn confirmation for Miss shots.
   */
  public playSplash(delaySec = 0): void {
    const ctx = this.ensureContext();
    if (!ctx || !this.masterGain) return;
    const t = ctx.currentTime + delaySec;

    // 1. Heavy bomb-into-sea deep cavitation thump ("THWOOMP!")
    const thump = ctx.createOscillator();
    thump.type = 'sine';
    thump.frequency.setValueAtTime(145, t);
    thump.frequency.exponentialRampToValueAtTime(38, t + 0.22);
    const thumpGain = ctx.createGain();
    thumpGain.gain.setValueAtTime(0.001, t);
    thumpGain.gain.linearRampToValueAtTime(0.68, t + 0.014);
    thumpGain.gain.exponentialRampToValueAtTime(0.001, t + 0.34);
    thump.connect(thumpGain);
    thumpGain.connect(this.masterGain);
    thump.start(t);
    thump.stop(t + 0.36);

    // 2. Crisp high-pressure surface slap transient (shell breaching water)
    const slap = ctx.createBufferSource();
    slap.buffer = this.createNoiseBuffer(ctx, 0.22, 'white');
    const slapBp = ctx.createBiquadFilter();
    slapBp.type = 'bandpass';
    slapBp.frequency.setValueAtTime(2400, t);
    slapBp.frequency.exponentialRampToValueAtTime(520, t + 0.16);
    slapBp.Q.value = 1.1;
    const slapGain = ctx.createGain();
    slapGain.gain.setValueAtTime(0.001, t);
    slapGain.gain.linearRampToValueAtTime(0.75, t + 0.008);
    slapGain.gain.exponentialRampToValueAtTime(0.001, t + 0.19);
    slap.connect(slapBp);
    slapBp.connect(slapGain);
    slapGain.connect(this.masterGain);
    slap.start(t);
    slap.stop(t + 0.21);

    // 3. Massive surging water column plume roar (dense pink noise sweep)
    const plume = ctx.createBufferSource();
    plume.buffer = this.createNoiseBuffer(ctx, 1.05, 'pink');
    const plumeFilter = ctx.createBiquadFilter();
    plumeFilter.type = 'bandpass';
    plumeFilter.frequency.setValueAtTime(1650, t + 0.015);
    plumeFilter.frequency.exponentialRampToValueAtTime(420, t + 0.85);
    plumeFilter.Q.value = 0.65;
    const plumeGain = ctx.createGain();
    plumeGain.gain.setValueAtTime(0.001, t);
    plumeGain.gain.linearRampToValueAtTime(0.82, t + 0.045);
    plumeGain.gain.exponentialRampToValueAtTime(0.18, t + 0.48);
    plumeGain.gain.exponentialRampToValueAtTime(0.001, t + 0.98);
    plume.connect(plumeFilter);
    plumeFilter.connect(plumeGain);
    plumeGain.connect(this.masterGain);
    plume.start(t);
    plume.stop(t + 1.02);

    // 4. Secondary delayed crashing rain-back & churning whitewater hiss
    const spray = ctx.createBufferSource();
    spray.buffer = this.createNoiseBuffer(ctx, 1.1, 'white');
    const sprayHp = ctx.createBiquadFilter();
    sprayHp.type = 'bandpass';
    sprayHp.frequency.setValueAtTime(3200, t + 0.16);
    sprayHp.frequency.exponentialRampToValueAtTime(880, t + 1.05);
    sprayHp.Q.value = 0.9;
    const sprayGain = ctx.createGain();
    sprayGain.gain.setValueAtTime(0.001, t + 0.14);
    sprayGain.gain.linearRampToValueAtTime(0.42, t + 0.28);
    sprayGain.gain.exponentialRampToValueAtTime(0.001, t + 1.12);
    spray.connect(sprayHp);
    sprayHp.connect(sprayGain);
    sprayGain.connect(this.masterGain);
    spray.start(t + 0.14);
    spray.stop(t + 1.15);

    // 5. Deep underwater bubble/turbulence rumble tail
    const churn = ctx.createBufferSource();
    churn.buffer = this.createNoiseBuffer(ctx, 0.95, 'brown');
    const churnLp = ctx.createBiquadFilter();
    churnLp.type = 'lowpass';
    churnLp.frequency.setValueAtTime(320, t + 0.02);
    churnLp.frequency.exponentialRampToValueAtTime(110, t + 0.9);
    const churnGain = ctx.createGain();
    churnGain.gain.setValueAtTime(0.001, t);
    churnGain.gain.linearRampToValueAtTime(0.55, t + 0.06);
    churnGain.gain.exponentialRampToValueAtTime(0.001, t + 0.92);
    churn.connect(churnLp);
    churnLp.connect(churnGain);
    churnGain.connect(this.masterGain);
    churn.start(t);
    churn.stop(t + 0.95);
  }

  /**
   * Intense multi-layered naval ordnance explosion SFX (detonation crack, sub-bass shockwave,
   * saturated fireball roar, armor-plate shrapnel, and secondary hull-breach blast on Sunk).
   * Triggered ONLY upon turn confirmation for Hit shots.
   */
  public playExplosion(delaySec = 0, isSunk = false): void {
    const ctx = this.ensureContext();
    if (!ctx || !this.masterGain) return;
    const t = ctx.currentTime + delaySec;
    const dur = isSunk ? 2.15 : 1.38;

    // Shared soft-saturation shaper for fiery explosive punch
    const shaper = ctx.createWaveShaper();
    shaper.curve = this.getSaturationCurve();
    shaper.oversample = '2x';
    shaper.connect(this.masterGain);

    // 1. Supersonic initial detonation snap/crack (0–90ms)
    const crack = ctx.createBufferSource();
    crack.buffer = this.createNoiseBuffer(ctx, 0.25, 'white');
    const crackFilter = ctx.createBiquadFilter();
    crackFilter.type = 'bandpass';
    crackFilter.frequency.setValueAtTime(2800, t);
    crackFilter.frequency.exponentialRampToValueAtTime(480, t + 0.14);
    crackFilter.Q.value = 0.6;
    const crackGain = ctx.createGain();
    crackGain.gain.setValueAtTime(0.001, t);
    crackGain.gain.linearRampToValueAtTime(isSunk ? 1.15 : 0.95, t + 0.004);
    crackGain.gain.exponentialRampToValueAtTime(0.001, t + 0.18);
    crack.connect(crackFilter);
    crackFilter.connect(crackGain);
    crackGain.connect(shaper);
    crack.start(t);
    crack.stop(t + 0.22);

    // 2. Chest-rattling sub-bass pressure wave (dual harmonic punch)
    const sub1 = ctx.createOscillator();
    sub1.type = 'sine';
    sub1.frequency.setValueAtTime(isSunk ? 150 : 165, t);
    sub1.frequency.exponentialRampToValueAtTime(24, t + (isSunk ? 0.85 : 0.48));
    const sub1Gain = ctx.createGain();
    sub1Gain.gain.setValueAtTime(0.001, t);
    sub1Gain.gain.linearRampToValueAtTime(isSunk ? 1.05 : 0.88, t + 0.01);
    sub1Gain.gain.exponentialRampToValueAtTime(0.001, t + dur * 0.65);
    sub1.connect(sub1Gain);
    sub1Gain.connect(shaper);
    sub1.start(t);
    sub1.stop(t + dur * 0.7);

    const sub2 = ctx.createOscillator();
    sub2.type = 'triangle';
    sub2.frequency.setValueAtTime(86, t);
    sub2.frequency.exponentialRampToValueAtTime(20, t + 0.55);
    const sub2Gain = ctx.createGain();
    sub2Gain.gain.setValueAtTime(0.001, t);
    sub2Gain.gain.linearRampToValueAtTime(0.55, t + 0.016);
    sub2Gain.gain.exponentialRampToValueAtTime(0.001, t + 0.62);
    sub2.connect(sub2Gain);
    sub2Gain.connect(shaper);
    sub2.start(t);
    sub2.stop(t + 0.65);

    // 3. Rolling thunderous fireball & combustion roar (saturated brown noise)
    const fireball = ctx.createBufferSource();
    fireball.buffer = this.createNoiseBuffer(ctx, dur, 'brown');
    const fireLp = ctx.createBiquadFilter();
    fireLp.type = 'lowpass';
    fireLp.frequency.setValueAtTime(isSunk ? 3800 : 3000, t);
    fireLp.frequency.exponentialRampToValueAtTime(340, t + dur * 0.45);
    fireLp.frequency.exponentialRampToValueAtTime(110, t + dur);
    const fireGain = ctx.createGain();
    fireGain.gain.setValueAtTime(0.001, t);
    fireGain.gain.linearRampToValueAtTime(isSunk ? 1.05 : 0.88, t + 0.018);
    fireGain.gain.exponentialRampToValueAtTime(0.28, t + dur * 0.36);
    fireGain.gain.exponentialRampToValueAtTime(0.001, t + dur);
    fireball.connect(fireLp);
    fireLp.connect(fireGain);
    fireGain.connect(shaper);
    fireball.start(t);
    fireball.stop(t + dur + 0.05);

    // 4. Searing mid-high fiery turbulence & metallic shrapnel debris
    const debris = ctx.createBufferSource();
    debris.buffer = this.createNoiseBuffer(ctx, dur * 0.75, 'pink');
    const debrisBp = ctx.createBiquadFilter();
    debrisBp.type = 'bandpass';
    debrisBp.frequency.setValueAtTime(1850, t + 0.01);
    debrisBp.frequency.exponentialRampToValueAtTime(380, t + dur * 0.7);
    debrisBp.Q.value = 0.85;
    const debrisGain = ctx.createGain();
    debrisGain.gain.setValueAtTime(0.001, t);
    debrisGain.gain.linearRampToValueAtTime(0.62, t + 0.025);
    debrisGain.gain.exponentialRampToValueAtTime(0.001, t + dur * 0.72);
    debris.connect(debrisBp);
    debrisBp.connect(debrisGain);
    debrisGain.connect(this.masterGain);
    debris.start(t);
    debris.stop(t + dur * 0.75);

    // Metallic steel-plate strike ring (brief inharmonic clang)
    for (const [freq, decay] of [
      [540, 0.24],
      [815, 0.17],
    ]) {
      const metal = ctx.createOscillator();
      metal.type = 'square';
      metal.frequency.setValueAtTime(freq, t);
      metal.frequency.exponentialRampToValueAtTime(freq * 0.72, t + decay);
      const mBp = ctx.createBiquadFilter();
      mBp.type = 'bandpass';
      mBp.frequency.value = freq * 1.4;
      mBp.Q.value = 4.5;
      const mGain = ctx.createGain();
      mGain.gain.setValueAtTime(0.22, t);
      mGain.gain.exponentialRampToValueAtTime(0.001, t + decay);
      metal.connect(mBp);
      mBp.connect(mGain);
      mGain.connect(this.masterGain);
      metal.start(t);
      metal.stop(t + decay + 0.02);
    }

    // 5. Secondary catastrophic magazine detonation & groaning steel hull collapse on SUNK
    if (isSunk) {
      const t2 = t + 0.28;
      const boom2 = ctx.createOscillator();
      boom2.type = 'sine';
      boom2.frequency.setValueAtTime(118, t2);
      boom2.frequency.exponentialRampToValueAtTime(22, t2 + 0.95);
      const boom2Gain = ctx.createGain();
      boom2Gain.gain.setValueAtTime(0.001, t2);
      boom2Gain.gain.linearRampToValueAtTime(0.95, t2 + 0.02);
      boom2Gain.gain.exponentialRampToValueAtTime(0.001, t2 + 1.2);
      boom2.connect(boom2Gain);
      boom2Gain.connect(shaper);
      boom2.start(t2);
      boom2.stop(t2 + 1.25);

      const groan = ctx.createOscillator();
      groan.type = 'sawtooth';
      groan.frequency.setValueAtTime(102, t2 + 0.06);
      groan.frequency.exponentialRampToValueAtTime(58, t2 + 1.45);
      const gFilter = ctx.createBiquadFilter();
      gFilter.type = 'lowpass';
      gFilter.frequency.value = 340;
      const gGain = ctx.createGain();
      gGain.gain.setValueAtTime(0.001, t2 + 0.06);
      gGain.gain.linearRampToValueAtTime(0.28, t2 + 0.22);
      gGain.gain.exponentialRampToValueAtTime(0.001, t2 + 1.55);
      groan.connect(gFilter);
      gFilter.connect(gGain);
      gGain.connect(this.masterGain);
      groan.start(t2 + 0.06);
      groan.stop(t2 + 1.6);
    }
  }

  public playVictoryFanfare(): void {
    const ctx = this.ensureContext();
    if (!ctx || !this.masterGain) return;
    const notes = [261.63, 329.63, 392.0, 523.25];
    notes.forEach((freq, idx) => {
      const t = ctx.currentTime + idx * 0.14;
      const osc = ctx.createOscillator();
      osc.type = 'triangle';
      osc.frequency.value = freq;
      const gain = ctx.createGain();
      gain.gain.setValueAtTime(0.001, t);
      gain.gain.linearRampToValueAtTime(0.22, t + 0.03);
      gain.gain.exponentialRampToValueAtTime(0.001, t + 0.75);
      osc.connect(gain);
      gain.connect(this.masterGain!);
      osc.start(t);
      osc.stop(t + 0.8);
    });
  }
}

export const navalAudio = new NavalAudioEngine();
