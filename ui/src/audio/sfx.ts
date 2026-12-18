/**
 * Hybrid sample + synth sound engine for Career and Casino Mode.
 *
 * Crowds are real audio samples fetched lazily from /sfx/ and played through
 * AudioBufferSourceNode. Everything else (whistles, goal arpeggios, clangs,
 * arcade blips) is synthesized with Web Audio oscillators. If an optional
 * sample file is missing, playback is skipped silently — there is no
 * synthesized noise fallback.
 */

export type SfxSettings = {
  muted: boolean;
  volume: number;
};

export type WhistlePattern = "kickoff" | "halftime" | "fulltime" | "yellow" | "red";
export type MatchAudioMode = "career" | "casino";
export type SfxTestCue =
  | "goal"
  | "conceded"
  | "save"
  | "woodwork"
  | "card"
  | "whistle"
  | "combo"
  | "fever";

export type MatchAudioEvent = {
  id: number;
  minute: number;
  kind: string;
  side?: string | null;
  tags?: string[] | null;
  xg?: number | null;
  scoreHome?: number | null;
  scoreAway?: number | null;
  completed?: boolean | null;
};

const STORAGE_KEY = "openfootie.sfx.v1";
const DEFAULT_SETTINGS: SfxSettings = { muted: false, volume: 0.65 };
const MASTER_SCALE = 0.8;

type Listener = () => void;
const listeners = new Set<Listener>();
let settings: SfxSettings = loadSettings();
let audioCtx: AudioContext | null = null;
let masterGain: GainNode | null = null;
const cooldowns = new Map<string, number>();

// ── Settings ─────────────────────────────────────────────────────────

function clampVolume(value: number): number {
  if (!Number.isFinite(value)) return DEFAULT_SETTINGS.volume;
  return Math.min(1, Math.max(0, value));
}

function loadSettings(): SfxSettings {
  try {
    if (typeof window === "undefined") return { ...DEFAULT_SETTINGS };
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return { ...DEFAULT_SETTINGS };
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object") return { ...DEFAULT_SETTINGS };
    const record = parsed as { muted?: unknown; volume?: unknown };
    return {
      muted: record.muted === true,
      volume:
        typeof record.volume === "number"
          ? clampVolume(record.volume)
          : DEFAULT_SETTINGS.volume,
    };
  } catch {
    return { ...DEFAULT_SETTINGS };
  }
}

function saveSettings(next: SfxSettings): void {
  try {
    if (typeof window === "undefined") return;
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  } catch {
    // Local storage can be unavailable in hardened webviews; keep the
    // in-memory setting for the session.
  }
}

function notify(): void {
  for (const listener of listeners) {
    try {
      listener();
    } catch {
      // Ignore a broken subscriber.
    }
  }
}

function commit(next: SfxSettings): void {
  settings = next;
  saveSettings(next);
  applyMasterGain();
  notify();
}

export function getSfxSettings(): SfxSettings {
  return settings;
}

export function subscribeSfx(listener: Listener): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function setSfxMuted(muted: boolean): void {
  if (settings.muted === muted) return;
  commit({ ...settings, muted });
}

export function setSfxVolume(volume: number): void {
  const nextVolume = clampVolume(volume);
  if (settings.volume === nextVolume) return;
  commit({ ...settings, volume: nextVolume });
}

export function toggleSfxMuted(): void {
  setSfxMuted(!settings.muted);
}

// ── Context & master gain ────────────────────────────────────────────

function nowMs(): number {
  return typeof performance !== "undefined" ? performance.now() : Date.now();
}

function masterTarget(): number {
  return settings.muted ? 0 : clampVolume(settings.volume) * MASTER_SCALE;
}

function applyMasterGain(): void {
  if (!audioCtx || !masterGain) return;
  try {
    const target = masterTarget();
    const now = audioCtx.currentTime;
    masterGain.gain.cancelScheduledValues(now);
    masterGain.gain.setTargetAtTime(target, now, 0.015);
  } catch {
    try {
      if (masterGain) masterGain.gain.value = masterTarget();
    } catch {
      // Ignore a broken audio graph.
    }
  }
}

function ensureContext(): AudioContext | null {
  if (typeof window === "undefined") return null;
  try {
    const Ctor =
      window.AudioContext ??
      (window as typeof window & { webkitAudioContext?: typeof AudioContext })
        .webkitAudioContext;
    if (!Ctor) return null;
    if (!audioCtx || audioCtx.state === "closed") {
      audioCtx = new Ctor();
      masterGain = audioCtx.createGain();
      masterGain.gain.value = masterTarget();
      masterGain.connect(audioCtx.destination);
    }
    if (audioCtx.state === "suspended") {
      const resumed = audioCtx.resume();
      if (resumed && typeof resumed.catch === "function") {
        void resumed.catch(() => undefined);
      }
    }
    applyMasterGain();
    return audioCtx;
  } catch {
    return null;
  }
}

function allowed(key: string, cooldownMs: number): boolean {
  const now = nowMs();
  const until = cooldowns.get(key) ?? 0;
  if (now < until) return false;
  cooldowns.set(key, now + cooldownMs);
  return true;
}

/** Re-arm audio after a user gesture. Safe to call at any time. */
export function unlockSfx(): void {
  if (settings.muted) return;
  ensureContext();
  preloadSamples();
}

// ── Crowd sample loader ──────────────────────────────────────────────

type SampleName = "crowd-goal" | "crowd-ooh" | "crowd-cheer" | "crowd-boo";

const SAMPLE_FILES: Record<SampleName, string> = {
  "crowd-goal": "/sfx/crowd-goal.mp3",
  "crowd-ooh": "/sfx/crowd-ooh.mp3",
  "crowd-cheer": "/sfx/crowd-cheer.mp3",
  "crowd-boo": "/sfx/crowd-boo.mp3",
};

const sampleCache = new Map<SampleName, AudioBuffer>();
const sampleLoading = new Map<SampleName, Promise<AudioBuffer | null>>();
const sampleMissing = new Set<SampleName>();
let preloadStarted = false;

function preloadSamples(): void {
  if (preloadStarted) return;
  preloadStarted = true;
  // Preload the primary goal roar so the first goal is instant. Optional
  // samples load on demand and silently skip if missing.
  void loadSample("crowd-goal");
}

function loadSample(name: SampleName): Promise<AudioBuffer | null> {
  const cached = sampleCache.get(name);
  if (cached) return Promise.resolve(cached);
  if (sampleMissing.has(name)) return Promise.resolve(null);
  const pending = sampleLoading.get(name);
  if (pending) return pending;
  const ctx = ensureContext();
  if (!ctx) return Promise.resolve(null);

  const task = (async (): Promise<AudioBuffer | null> => {
    try {
      if (typeof fetch !== "function") {
        sampleMissing.add(name);
        return null;
      }
      const response = await fetch(SAMPLE_FILES[name], { cache: "force-cache" });
      if (!response.ok) {
        sampleMissing.add(name);
        return null;
      }
      const bytes = await response.arrayBuffer();
      const decoded = await new Promise<AudioBuffer>((resolve, reject) => {
        try {
          const result = ctx.decodeAudioData(
            bytes,
            (buffer) => resolve(buffer),
            (error) => reject(error ?? new Error("decode failed")),
          );
          if (result && typeof (result as Promise<AudioBuffer>).then === "function") {
            (result as Promise<AudioBuffer>).then(resolve).catch(reject);
          }
        } catch (error) {
          reject(error);
        }
      });
      sampleCache.set(name, decoded);
      return decoded;
    } catch {
      sampleMissing.add(name);
      return null;
    }
  })().finally(() => {
    sampleLoading.delete(name);
  });
  sampleLoading.set(name, task);
  return task;
}

type PlaySampleOptions = {
  gain?: number;
  fadeIn?: number;
  fadeOut?: number;
  playbackRate?: number;
  jitter?: boolean;
  cooldownMs?: number;
};

function startSampleBuffer(
  ctx: AudioContext,
  buffer: AudioBuffer,
  options: PlaySampleOptions,
): void {
  try {
    if (!masterGain) return;
    const source = ctx.createBufferSource();
    source.buffer = buffer;
    const jitter =
      options.jitter === false ? 1 : 0.97 + Math.random() * 0.06;
    const rate = Math.max(
      0.25,
      Math.min(4, (options.playbackRate ?? 1) * jitter),
    );
    source.playbackRate.value = rate;
    const gainNode = ctx.createGain();
    const level = Math.max(0, options.gain ?? 1);
    const startAt = ctx.currentTime + 0.01;
    const duration = buffer.duration / rate;
    const endAt = startAt + duration;
    const fadeIn = Math.min(options.fadeIn ?? 0.02, duration * 0.15);
    const fadeOut = Math.min(
      options.fadeOut ?? Math.min(0.28, duration * 0.22),
      duration * 0.45,
    );
    gainNode.gain.setValueAtTime(0.0001, startAt);
    gainNode.gain.linearRampToValueAtTime(
      Math.max(0.0002, level),
      startAt + Math.max(0.001, fadeIn),
    );
    const fadeStart = endAt - fadeOut;
    if (fadeStart > startAt + fadeIn) {
      gainNode.gain.setValueAtTime(level, fadeStart);
      gainNode.gain.linearRampToValueAtTime(0.0001, endAt);
    } else {
      gainNode.gain.linearRampToValueAtTime(0.0001, endAt);
    }
    source.connect(gainNode);
    gainNode.connect(masterGain);
    source.start(startAt);
    source.stop(endAt + 0.03);
    source.onended = () => {
      try {
        source.disconnect();
        gainNode.disconnect();
      } catch {
        // Nodes may already be disconnected.
      }
    };
  } catch {
    // Audio is cosmetic; ignore playback errors.
  }
}

function playSample(name: SampleName, options: PlaySampleOptions = {}): void {
  try {
    if (settings.muted || settings.volume <= 0) return;
    const cooldown = options.cooldownMs ?? 0;
    if (cooldown > 0 && !allowed(`sample:${name}`, cooldown)) return;
    const cached = sampleCache.get(name);
    if (cached) {
      const ctx = ensureContext();
      if (ctx && masterGain) startSampleBuffer(ctx, cached, options);
      return;
    }
    if (sampleMissing.has(name)) return;
    void loadSample(name)
      .then((loaded) => {
        if (!loaded) return;
        if (settings.muted || settings.volume <= 0) return;
        const ctx = ensureContext();
        if (ctx && masterGain) startSampleBuffer(ctx, loaded, options);
      })
      .catch(() => undefined);
  } catch {
    // Audio is cosmetic; missing samples are skipped silently.
  }
}

// ── Synth primitives ─────────────────────────────────────────────────

type ToneOptions = {
  freq: number;
  endFreq?: number;
  type?: OscillatorType;
  start: number;
  duration: number;
  gain: number;
  attack?: number;
  detune?: number;
};

function tone(
  ctx: AudioContext,
  dest: AudioNode,
  options: ToneOptions,
): void {
  const {
    freq,
    endFreq,
    type = "sine",
    start,
    duration,
    gain,
    attack = 0.008,
    detune,
  } = options;
  if (gain <= 0 || duration <= 0) return;
  const osc = ctx.createOscillator();
  const env = ctx.createGain();
  osc.type = type;
  osc.frequency.setValueAtTime(Math.max(20, freq), start);
  if (detune) osc.detune.setValueAtTime(detune, start);
  if (endFreq !== undefined) {
    osc.frequency.exponentialRampToValueAtTime(
      Math.max(20, endFreq),
      start + Math.max(0.02, duration),
    );
  }
  env.gain.setValueAtTime(0.0001, start);
  env.gain.exponentialRampToValueAtTime(
    Math.max(0.0002, gain),
    start + Math.max(0.002, Math.min(attack, duration * 0.9)),
  );
  env.gain.exponentialRampToValueAtTime(0.0001, start + duration);
  osc.connect(env);
  env.connect(dest);
  osc.start(start);
  osc.stop(start + duration + 0.03);
  osc.onended = () => {
    try {
      osc.disconnect();
      env.disconnect();
    } catch {
      // Nodes may already be disconnected.
    }
  };
}

type FmToneOptions = {
  carrier: number;
  modulator: number;
  index: number;
  start: number;
  duration: number;
  gain: number;
  attack?: number;
};

function fmTone(
  ctx: AudioContext,
  dest: AudioNode,
  options: FmToneOptions,
): void {
  const {
    carrier,
    modulator,
    index,
    start,
    duration,
    gain,
    attack = 0.02,
  } = options;
  if (gain <= 0 || duration <= 0) return;
  const end = start + duration;
  const car = ctx.createOscillator();
  car.type = "sine";
  car.frequency.setValueAtTime(carrier, start);
  const mod = ctx.createOscillator();
  mod.type = "sine";
  mod.frequency.setValueAtTime(modulator, start);
  const modDepth = ctx.createGain();
  modDepth.gain.setValueAtTime(carrier * index, start);
  modDepth.gain.exponentialRampToValueAtTime(
    Math.max(0.5, carrier * index * 0.05),
    end,
  );
  mod.connect(modDepth);
  modDepth.connect(car.frequency);
  const env = ctx.createGain();
  env.gain.setValueAtTime(0.0001, start);
  env.gain.linearRampToValueAtTime(gain, start + attack);
  env.gain.exponentialRampToValueAtTime(0.0001, end);
  car.connect(env);
  env.connect(dest);
  mod.start(start);
  car.start(start);
  mod.stop(end + 0.03);
  car.stop(end + 0.03);
  car.onended = () => {
    try {
      car.disconnect();
      mod.disconnect();
      modDepth.disconnect();
      env.disconnect();
    } catch {
      // Nodes may already be disconnected.
    }
  };
}

function playSound(
  key: string,
  cooldownMs: number,
  build: (ctx: AudioContext, out: AudioNode, t: number) => void,
): void {
  try {
    if (settings.muted || settings.volume <= 0) return;
    if (!allowed(key, cooldownMs)) return;
    const ctx = ensureContext();
    if (!ctx || !masterGain) return;
    build(ctx, masterGain, ctx.currentTime + 0.01);
  } catch {
    // Audio is cosmetic; never surface a blocked/unsupported context.
  }
}

// ── Referee whistle ──────────────────────────────────────────────────

function whistleBlast(
  ctx: AudioContext,
  dest: AudioNode,
  start: number,
  duration: number,
  volume: number,
): void {
  const mix = ctx.createGain();
  mix.gain.value = 1;
  const oscHigh = ctx.createOscillator();
  oscHigh.type = "sine";
  oscHigh.frequency.setValueAtTime(2780, start);
  const highGain = ctx.createGain();
  highGain.gain.value = 0.55;
  const oscLow = ctx.createOscillator();
  oscLow.type = "triangle";
  oscLow.frequency.setValueAtTime(2940, start);
  const lowGain = ctx.createGain();
  lowGain.gain.value = 0.38;
  oscHigh.connect(highGain);
  highGain.connect(mix);
  oscLow.connect(lowGain);
  lowGain.connect(mix);

  // 34 Hz amplitude modulation creates the pea-trill warble.
  const trill = ctx.createGain();
  trill.gain.value = 0.55;
  const lfo = ctx.createOscillator();
  lfo.type = "sine";
  lfo.frequency.setValueAtTime(34, start);
  const lfoDepth = ctx.createGain();
  lfoDepth.gain.value = 0.45;
  lfo.connect(lfoDepth);
  lfoDepth.connect(trill.gain);

  const env = ctx.createGain();
  const end = start + duration;
  env.gain.setValueAtTime(0.0001, start);
  env.gain.linearRampToValueAtTime(volume, start + 0.012);
  env.gain.setValueAtTime(volume, Math.max(start + 0.013, end - 0.025));
  env.gain.linearRampToValueAtTime(0.0001, end);

  mix.connect(trill);
  trill.connect(env);
  env.connect(dest);
  oscHigh.start(start);
  oscLow.start(start);
  lfo.start(start);
  oscHigh.stop(end + 0.03);
  oscLow.stop(end + 0.03);
  lfo.stop(end + 0.03);
  oscHigh.onended = () => {
    try {
      oscHigh.disconnect();
      oscLow.disconnect();
      highGain.disconnect();
      lowGain.disconnect();
      mix.disconnect();
      lfo.disconnect();
      lfoDepth.disconnect();
      trill.disconnect();
      env.disconnect();
    } catch {
      // Nodes may already be disconnected.
    }
  };
}

const WHISTLE_PATTERNS: Record<
  WhistlePattern,
  Array<{ offset: number; duration: number }>
> = {
  kickoff: [{ offset: 0, duration: 0.16 }],
  halftime: [
    { offset: 0, duration: 0.16 },
    { offset: 0.23, duration: 0.16 },
  ],
  fulltime: [
    { offset: 0, duration: 0.13 },
    { offset: 0.19, duration: 0.13 },
    { offset: 0.38, duration: 0.32 },
  ],
  yellow: [{ offset: 0, duration: 0.18 }],
  red: [{ offset: 0, duration: 0.32 }],
};

function whistle(pattern: WhistlePattern): void {
  const volume = pattern === "yellow" ? 0.42 : 0.46;
  playSound("whistle", 110, (ctx, out, t) => {
    for (const blast of WHISTLE_PATTERNS[pattern]) {
      whistleBlast(ctx, out, t + blast.offset, blast.duration, volume);
    }
    if (pattern === "red") {
      // Dramatic low buzzer + minor chord under the longer whistle.
      tone(ctx, out, {
        freq: 96,
        endFreq: 58,
        type: "sawtooth",
        start: t + 0.05,
        duration: 0.48,
        gain: 0.11,
        attack: 0.01,
      });
      [110, 130.81, 164.81].forEach((freq, index) => {
        tone(ctx, out, {
          freq,
          type: "triangle",
          start: t + 0.08 + index * 0.015,
          duration: 0.46,
          gain: 0.055,
          attack: 0.012,
        });
      });
    }
  });
}

// ── Shared non-crowd cues ────────────────────────────────────────────

function substitution(): void {
  playSound("substitution", 120, (ctx, out, t) => {
    tone(ctx, out, {
      freq: 880,
      type: "triangle",
      start: t,
      duration: 0.045,
      gain: 0.065,
      attack: 0.003,
    });
    tone(ctx, out, {
      freq: 660,
      type: "triangle",
      start: t + 0.09,
      duration: 0.05,
      gain: 0.055,
      attack: 0.003,
    });
  });
}

function woodworkClang(ctx: AudioContext, out: AudioNode, t: number): void {
  // Inharmonic FM post-clang: 20ms attack, 450ms ring-out.
  fmTone(ctx, out, {
    carrier: 420,
    modulator: 420 * 1.41,
    index: 2.4,
    start: t,
    duration: 0.45,
    gain: 0.16,
    attack: 0.02,
  });
  fmTone(ctx, out, {
    carrier: 1130,
    modulator: 1130 * 1.73,
    index: 1.8,
    start: t,
    duration: 0.45,
    gain: 0.09,
    attack: 0.02,
  });
  fmTone(ctx, out, {
    carrier: 2480,
    modulator: 2480 * 1.37,
    index: 1.2,
    start: t,
    duration: 0.45,
    gain: 0.055,
    attack: 0.02,
  });
}

function woodwork(): void {
  playSound("woodwork", 140, (ctx, out, t) => {
    woodworkClang(ctx, out, t);
    playSample("crowd-ooh", { gain: 0.78, cooldownMs: 180 });
  });
}

function missedShot(): void {
  playSample("crowd-ooh", {
    gain: 0.42,
    fadeIn: 0.03,
    fadeOut: 0.28,
    cooldownMs: 140,
  });
}

function gloveThump(ctx: AudioContext, out: AudioNode, t: number): void {
  tone(ctx, out, {
    freq: 180,
    endFreq: 55,
    type: "sine",
    start: t,
    duration: 0.09,
    gain: 0.16,
    attack: 0.003,
  });
  tone(ctx, out, {
    freq: 180,
    endFreq: 55,
    type: "triangle",
    start: t,
    duration: 0.07,
    gain: 0.06,
    attack: 0.002,
  });
}

function careerGoal(): void {
  playSample("crowd-goal", { gain: 1, cooldownMs: 250 });
}

function careerConcededGoal(): void {
  playSample("crowd-boo", { gain: 0.9, cooldownMs: 250 });
}

function careerSave(): void {
  playSound("career-save", 160, (ctx, out, t) => {
    gloveThump(ctx, out, t);
    playSample("crowd-cheer", { gain: 0.78, cooldownMs: 180 });
  });
}

// ── Casino Mode ──────────────────────────────────────────────────────

function casinoGoal(): void {
  playSound("casino-goal", 220, (ctx, out, t) => {
    playSample("crowd-goal", { gain: 0.95, cooldownMs: 250 });
    const arpeggio = [523.25, 659.25, 783.99, 1046.5]; // C5 E5 G5 C6
    arpeggio.forEach((freq, index) => {
      const start = t + index * 0.09;
      tone(ctx, out, {
        freq,
        type: "sawtooth",
        start,
        duration: 0.16,
        gain: 0.085,
        attack: 0.006,
      });
      tone(ctx, out, {
        freq: freq * 2,
        type: "square",
        start,
        duration: 0.1,
        gain: 0.026,
        attack: 0.004,
      });
    });
    [523.25, 659.25, 783.99, 1046.5].forEach((freq) => {
      tone(ctx, out, {
        freq,
        type: "sawtooth",
        start: t + 0.36,
        duration: 0.32,
        gain: 0.04,
        attack: 0.01,
      });
    });
  });
}

function casinoConcededGoal(): void {
  playSound("casino-conceded", 250, (ctx, out, t) => {
    playSample("crowd-boo", { gain: 0.88, cooldownMs: 250 });
    // Low, moody descending two-note drop.
    tone(ctx, out, {
      freq: 246.94,
      type: "sawtooth",
      start: t + 0.04,
      duration: 0.28,
      gain: 0.08,
      attack: 0.012,
    });
    tone(ctx, out, {
      freq: 246.94 / 2,
      type: "triangle",
      start: t + 0.04,
      duration: 0.3,
      gain: 0.055,
      attack: 0.012,
    });
    tone(ctx, out, {
      freq: 164.81,
      type: "sawtooth",
      start: t + 0.32,
      duration: 0.46,
      gain: 0.075,
      attack: 0.015,
    });
    tone(ctx, out, {
      freq: 164.81 / 2,
      type: "triangle",
      start: t + 0.32,
      duration: 0.5,
      gain: 0.05,
      attack: 0.015,
    });
  });
}

function casinoDoubleGoal(): void {
  playSound("casino-double-goal", 200, (ctx, out, t) => {
    // Second octave-up burst: E6 -> G6 -> C7.
    const burst = [1318.51, 1567.98, 2093];
    burst.forEach((freq, index) => {
      const start = t + index * 0.07;
      tone(ctx, out, {
        freq,
        type: "sawtooth",
        start,
        duration: 0.18,
        gain: 0.075,
        attack: 0.004,
      });
      tone(ctx, out, {
        freq: freq * 2,
        type: "square",
        start,
        duration: 0.11,
        gain: 0.024,
        attack: 0.003,
      });
    });
  });
}

function casinoSave(): void {
  playSound("casino-save", 160, (ctx, out, t) => {
    gloveThump(ctx, out, t);
    // Short arcade power-block chime.
    tone(ctx, out, {
      freq: 880,
      type: "square",
      start: t + 0.02,
      duration: 0.07,
      gain: 0.05,
      attack: 0.003,
    });
    tone(ctx, out, {
      freq: 1318.51,
      type: "square",
      start: t + 0.08,
      duration: 0.09,
      gain: 0.045,
      attack: 0.003,
    });
    playSample("crowd-cheer", { gain: 0.82, cooldownMs: 180 });
  });
}

function casinoComboUp(combo: number): void {
  const freq =
    combo >= 32
      ? 1046.5 // C6
      : combo >= 16
        ? 880 // A5
        : combo >= 8
          ? 698.46 // F5
          : combo >= 4
            ? 587.33 // D5
            : 523.25; // C5
  playSound("casino-combo-up", 80, (ctx, out, t) => {
    tone(ctx, out, {
      freq,
      type: "sine",
      start: t,
      duration: 0.18,
      gain: 0.1,
      attack: 0.004,
    });
    tone(ctx, out, {
      freq: freq * 2,
      type: "triangle",
      start: t + 0.012,
      duration: 0.14,
      gain: 0.055,
      attack: 0.004,
    });
    tone(ctx, out, {
      freq: freq * 3,
      type: "square",
      start: t + 0.024,
      duration: 0.09,
      gain: 0.018,
      attack: 0.003,
    });
  });
}

function casinoComboBreak(): void {
  playSound("casino-combo-break", 150, (ctx, out, t) => {
    tone(ctx, out, {
      freq: 440,
      endFreq: 140,
      type: "sawtooth",
      start: t,
      duration: 0.22,
      gain: 0.11,
      attack: 0.008,
    });
    tone(ctx, out, {
      freq: 220,
      endFreq: 70,
      type: "square",
      start: t,
      duration: 0.2,
      gain: 0.04,
      attack: 0.008,
    });
  });
}

function casinoFever(): void {
  playSound("casino-fever", 260, (ctx, out, t) => {
    // Bright four-note upward arcade siren/fanfare (distinct from goal C-major).
    const siren = [659.25, 830.61, 987.77, 1318.51];
    siren.forEach((freq, index) => {
      const start = t + index * 0.075;
      tone(ctx, out, {
        freq,
        type: "sawtooth",
        start,
        duration: 0.16,
        gain: 0.075,
        attack: 0.006,
      });
      tone(ctx, out, {
        freq: freq * 2,
        type: "square",
        start,
        duration: 0.1,
        gain: 0.022,
        attack: 0.004,
      });
    });
    tone(ctx, out, {
      freq: 330,
      endFreq: 1320,
      type: "sawtooth",
      start: t,
      duration: 0.38,
      gain: 0.045,
      attack: 0.02,
    });
  });
}

function coinPing(
  ctx: AudioContext,
  out: AudioNode,
  t: number,
  gainScale = 1,
): void {
  // Crisp high metallic coin ping: B5 -> E6 over 70ms.
  tone(ctx, out, {
    freq: 987.77,
    endFreq: 1318.51,
    type: "triangle",
    start: t,
    duration: 0.07,
    gain: 0.09 * gainScale,
    attack: 0.002,
  });
  tone(ctx, out, {
    freq: 1975.53,
    endFreq: 2637.02,
    type: "sine",
    start: t + 0.008,
    duration: 0.055,
    gain: 0.032 * gainScale,
    attack: 0.002,
  });
}

function casinoChipTick(): void {
  playSound("casino-chip", 70, (ctx, out, t) => {
    coinPing(ctx, out, t);
  });
}

function casinoPayoutTally(): void {
  playSound("casino-payout", 900, (ctx, out, t) => {
    for (let index = 0; index < 9; index += 1) {
      coinPing(ctx, out, t + index * 0.085, 0.72 + index * 0.03);
    }
  });
}

function casinoBribedRef(): void {
  playSound("casino-bribed-ref", 150, (ctx, out, t) => {
    // Sneaky coin-clink + alarm blip.
    tone(ctx, out, {
      freq: 1175,
      endFreq: 1568,
      type: "sine",
      start: t,
      duration: 0.085,
      gain: 0.09,
      attack: 0.004,
    });
    tone(ctx, out, {
      freq: 1760,
      endFreq: 2349,
      type: "triangle",
      start: t + 0.09,
      duration: 0.1,
      gain: 0.075,
      attack: 0.004,
    });
    tone(ctx, out, {
      freq: 220,
      endFreq: 180,
      type: "square",
      start: t + 0.2,
      duration: 0.12,
      gain: 0.055,
      attack: 0.008,
    });
  });
}

function casinoPackOpen(): void {
  playSound("casino-pack-open", 130, (ctx, out, t) => {
    tone(ctx, out, {
      freq: 440,
      endFreq: 660,
      type: "triangle",
      start: t,
      duration: 0.09,
      gain: 0.075,
      attack: 0.004,
    });
    tone(ctx, out, {
      freq: 900,
      endFreq: 600,
      type: "square",
      start: t + 0.01,
      duration: 0.035,
      gain: 0.03,
      attack: 0.002,
    });
  });
}

function casinoPackReveal(): void {
  playSound("casino-pack-reveal", 170, (ctx, out, t) => {
    for (let index = 0; index < 3; index += 1) {
      const start = t + index * 0.065;
      tone(ctx, out, {
        freq: 520 + index * 150,
        endFreq: 720 + index * 180,
        type: "triangle",
        start,
        duration: 0.09,
        gain: 0.07,
        attack: 0.004,
      });
      tone(ctx, out, {
        freq: 1040 + index * 300,
        endFreq: 720 + index * 180,
        type: "square",
        start,
        duration: 0.03,
        gain: 0.02,
        attack: 0.002,
      });
    }
  });
}

function casinoWheelSpin(): void {
  playSound("casino-wheel-spin", 380, (ctx, out, t) => {
    for (let index = 0; index < 10; index += 1) {
      const start = t + (index / 10) * 0.52;
      const freq = 900 - index * 45;
      tone(ctx, out, {
        freq,
        type: "square",
        start,
        duration: 0.024,
        gain: 0.05,
        attack: 0.002,
      });
      tone(ctx, out, {
        freq: freq * 1.5,
        type: "triangle",
        start,
        duration: 0.02,
        gain: 0.03,
        attack: 0.002,
      });
    }
  });
}

function casinoWheelResult(cursed: boolean): void {
  if (cursed) {
    playSound("casino-wheel-result", 180, (ctx, out, t) => {
      // Comedic descending slide.
      const slides: Array<[number, number, number]> = [
        [329.63, 277.18, 0],
        [277.18, 233.08, 0.18],
        [233.08, 174.61, 0.36],
      ];
      for (const [from, to, offset] of slides) {
        const start = t + offset;
        tone(ctx, out, {
          freq: from,
          endFreq: to,
          type: "sawtooth",
          start,
          duration: 0.19,
          gain: 0.08,
          attack: 0.012,
        });
        tone(ctx, out, {
          freq: from * 0.5,
          endFreq: to * 0.5,
          type: "triangle",
          start,
          duration: 0.19,
          gain: 0.05,
          attack: 0.012,
        });
      }
      tone(ctx, out, {
        freq: 174.61,
        endFreq: 110,
        type: "sawtooth",
        start: t + 0.54,
        duration: 0.28,
        gain: 0.065,
        attack: 0.015,
      });
    });
    return;
  }
  playSound("casino-wheel-result", 180, (ctx, out, t) => {
    const notes = [523.25, 659.25, 783.99, 1046.5];
    notes.forEach((freq, index) => {
      const start = t + index * 0.06;
      tone(ctx, out, {
        freq,
        type: "triangle",
        start,
        duration: 0.22,
        gain: 0.075,
        attack: 0.008,
      });
      tone(ctx, out, {
        freq: freq * 2,
        type: "square",
        start,
        duration: 0.12,
        gain: 0.022,
        attack: 0.004,
      });
    });
  });
}

function casinoEvolution(): void {
  playSound("casino-evolution", 450, (ctx, out, t) => {
    // Big power-chord fanfare.
    const chord = [130.81, 196, 261.63, 392];
    chord.forEach((freq, index) => {
      const start = t + 0.04 + index * 0.025;
      tone(ctx, out, {
        freq,
        type: "sawtooth",
        start,
        duration: 0.7,
        gain: 0.08,
        attack: 0.014,
      });
      tone(ctx, out, {
        freq: freq * 2,
        type: "square",
        start,
        duration: 0.5,
        gain: 0.025,
        attack: 0.01,
      });
    });
    const sparkle = [1046.5, 1318.51, 1567.98, 2093];
    sparkle.forEach((freq, index) => {
      tone(ctx, out, {
        freq,
        type: "triangle",
        start: t + 0.44 + index * 0.06,
        duration: 0.3,
        gain: 0.05,
        attack: 0.006,
      });
    });
  });
}

function casinoShootoutRunup(): void {
  playSound("casino-shootout-runup", 500, (ctx, out, t) => {
    for (let index = 0; index < 4; index += 1) {
      const start = t + index * 0.22;
      const freq = 105 + index * 16;
      tone(ctx, out, {
        freq,
        endFreq: freq * 0.58,
        type: "sine",
        start,
        duration: 0.13,
        gain: 0.11,
        attack: 0.005,
      });
      tone(ctx, out, {
        freq: 660 + index * 110,
        type: "square",
        start,
        duration: 0.04,
        gain: 0.03,
        attack: 0.002,
      });
    }
  });
}

function casinoShootoutResult(outcome: string): void {
  if (outcome === "goal") {
    playSound("casino-shootout-goal", 240, (ctx, out, t) => {
      playSample("crowd-goal", { gain: 0.92, cooldownMs: 250 });
      const fanfare = [523.25, 659.25, 783.99, 1046.5, 1318.51];
      fanfare.forEach((freq, index) => {
        const start = t + index * 0.06;
        tone(ctx, out, {
          freq,
          type: "sawtooth",
          start,
          duration: 0.22,
          gain: 0.09,
          attack: 0.006,
        });
        tone(ctx, out, {
          freq: freq * 2,
          type: "square",
          start,
          duration: 0.15,
          gain: 0.03,
          attack: 0.004,
        });
      });
    });
    return;
  }
  if (outcome === "woodwork") {
    playSound("casino-shootout-fail", 200, (ctx, out, t) => {
      woodworkClang(ctx, out, t);
      playSample("crowd-ooh", { gain: 0.75, cooldownMs: 180 });
      tone(ctx, out, {
        freq: 150,
        endFreq: 62,
        type: "square",
        start: t + 0.03,
        duration: 0.2,
        gain: 0.075,
        attack: 0.006,
      });
    });
    return;
  }
  playSound("casino-shootout-fail", 200, (ctx, out, t) => {
    playSample("crowd-ooh", { gain: 0.42, cooldownMs: 180 });
    tone(ctx, out, {
      freq: 165,
      endFreq: 82,
      type: "sawtooth",
      start: t,
      duration: 0.24,
      gain: 0.1,
      attack: 0.006,
    });
    tone(ctx, out, {
      freq: 96,
      endFreq: 42,
      type: "sine",
      start: t,
      duration: 0.22,
      gain: 0.12,
      attack: 0.005,
    });
  });
}

// ── Strict per-event cue mapping ─────────────────────────────────────

function isBigSave(event: MatchAudioEvent): boolean {
  const tags = event.tags ?? [];
  return tags.includes("big_chance") || (event.xg ?? 0) >= 0.16;
}

function eventCuePriority(event: MatchAudioEvent): number {
  switch (event.kind) {
    case "goal":
      return 100;
    case "red_card":
      return 95;
    case "woodwork":
      return 90;
    case "full_time":
      return 85;
    case "save":
      return isBigSave(event) ? 80 : 0;
    case "yellow_card":
      return 75;
    case "shot_off_target":
      return 65;
    case "substitution":
      return 55;
    case "kick_off":
      return 50;
    default:
      // pass, dribble, highlight_start, shot_on_target, injury, pressure_shift
      // are intentionally silent.
      return 0;
  }
}

function triggerEventCue(
  mode: MatchAudioMode,
  event: MatchAudioEvent,
  userSide: string,
): void {
  const isOpponentGoal =
    event.side !== null &&
    event.side !== undefined &&
    event.side !== userSide;
  switch (event.kind) {
    case "goal":
      if (mode === "career") {
        if (isOpponentGoal) careerConcededGoal();
        else careerGoal();
      } else if (isOpponentGoal) {
        casinoConcededGoal();
      } else {
        casinoGoal();
      }
      break;
    case "woodwork":
      woodwork();
      break;
    case "save":
      if (isBigSave(event)) {
        if (mode === "career") careerSave();
        else casinoSave();
      }
      break;
    case "shot_off_target":
      missedShot();
      break;
    case "yellow_card":
      whistle("yellow");
      break;
    case "red_card":
      whistle("red");
      break;
    case "substitution":
      substitution();
      break;
    case "kick_off":
      whistle("kickoff");
      break;
    case "full_time":
      whistle("fulltime");
      break;
    default:
      break;
  }
}

/**
 * Play at most one cue per match minute, choosing the highest-priority event.
 * This ensures e.g. [ShotOnTarget, Goal] in the same minute plays only Goal.
 */
export function playMatchEvents(
  mode: MatchAudioMode,
  events: MatchAudioEvent[],
  userSide: string,
): void {
  const byMinute = new Map<number, Array<MatchAudioEvent>>();
  for (const event of events) {
    const list = byMinute.get(event.minute);
    if (list) list.push(event);
    else byMinute.set(event.minute, [event]);
  }
  const minutes = [...byMinute.keys()].sort((a, b) => a - b);
  for (const minute of minutes) {
    const list = byMinute.get(minute) ?? [];
    let best: MatchAudioEvent | null = null;
    let bestPriority = 0;
    for (const event of list) {
      const priority = eventCuePriority(event);
      if (priority > bestPriority) {
        best = event;
        bestPriority = priority;
      }
    }
    if (best) triggerEventCue(mode, best, userSide);
  }
}

export function playTestCue(cue: SfxTestCue, mode: MatchAudioMode): void {
  unlockSfx();
  switch (cue) {
    case "goal":
      if (mode === "career") careerGoal();
      else casinoGoal();
      break;
    case "conceded":
      if (mode === "career") careerConcededGoal();
      else casinoConcededGoal();
      break;
    case "save":
      if (mode === "career") careerSave();
      else casinoSave();
      break;
    case "woodwork":
      woodwork();
      break;
    case "card":
      whistle("yellow");
      break;
    case "whistle":
      whistle("fulltime");
      break;
    case "combo":
      casinoComboUp(8);
      break;
    case "fever":
      casinoFever();
      break;
  }
}

// ── Public API ───────────────────────────────────────────────────────

export const sfx = {
  unlock: unlockSfx,
  preloadSamples,
  whistle,
  substitution,
  woodwork,
  missedShot,
  playMatchEvents,
  playTestCue,
  careerGoal,
  careerConcededGoal,
  careerSave,
  casinoGoal,
  casinoConcededGoal,
  casinoDoubleGoal,
  casinoSave,
  casinoComboUp,
  casinoComboBreak,
  casinoFever,
  casinoBribedRef,
  casinoChipTick,
  casinoPayoutTally,
  casinoPackOpen,
  casinoPackReveal,
  casinoWheelSpin,
  casinoWheelResult,
  casinoEvolution,
  casinoShootoutRunup,
  casinoShootoutResult,
};

// Lazy unlock on the first user gesture. Nothing is created at module load.
if (typeof window !== "undefined") {
  const unlockOnGesture = () => {
    if (!settings.muted) {
      ensureContext();
      preloadSamples();
    }
  };
  try {
    window.addEventListener("pointerdown", unlockOnGesture, {
      capture: true,
      passive: true,
      once: true,
    });
    window.addEventListener("keydown", unlockOnGesture, {
      capture: true,
      once: true,
    });
  } catch {
    // Event registration is best-effort.
  }
}
