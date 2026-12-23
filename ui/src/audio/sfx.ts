/**
 * Hybrid sample + synth sound engine for Career Mode and Chaos Mode.
 *
 * Crowds are real audio samples fetched lazily from /sfx/ and played through
 * AudioBufferSourceNode. Everything else (whistles, war drums, iron strikes,
 * low bells, clangs) is synthesized with Web Audio oscillators. Chaos Mode
 * uses dark, damped textures while Career Mode keeps its original cues. If an
 * optional sample file is missing, playback is skipped silently — there is no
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

// ── Chaos Mode (grim Web Audio textures) ─────────────────────────────
//
// Chaos Mode replaces bright arcade chimes with heavy, damped, low-register
// synth patches: forged iron, war drums, low bells, parchment thuds, stone
// ratchets, and resonant minor chords. Career Mode patches above are untouched
// and stadium crowd samples keep playing through the same AudioBuffer path.

let chaosNoiseBuffer: AudioBuffer | null = null;

function chaosNoise(ctx: AudioContext): AudioBuffer {
  if (chaosNoiseBuffer && chaosNoiseBuffer.sampleRate === ctx.sampleRate) {
    return chaosNoiseBuffer;
  }
  const length = Math.max(1, Math.floor(ctx.sampleRate * 1.2));
  const buffer = ctx.createBuffer(1, length, ctx.sampleRate);
  const data = buffer.getChannelData(0);
  for (let index = 0; index < length; index += 1) {
    data[index] = Math.random() * 2 - 1;
  }
  chaosNoiseBuffer = buffer;
  return buffer;
}

type NoiseOptions = {
  duration: number;
  gain: number;
  filterType?: BiquadFilterType;
  freq?: number;
  endFreq?: number;
  q?: number;
  attack?: number;
};

function noiseBurst(
  ctx: AudioContext,
  dest: AudioNode,
  start: number,
  options: NoiseOptions,
): void {
  const {
    duration,
    gain,
    filterType = "lowpass",
    freq = 600,
    endFreq,
    q = 0.8,
    attack = 0.004,
  } = options;
  if (gain <= 0 || duration <= 0) return;
  try {
    const source = ctx.createBufferSource();
    source.buffer = chaosNoise(ctx);
    const filter = ctx.createBiquadFilter();
    filter.type = filterType;
    filter.Q.value = q;
    filter.frequency.setValueAtTime(Math.max(40, freq), start);
    if (endFreq !== undefined) {
      filter.frequency.exponentialRampToValueAtTime(Math.max(40, endFreq), start + duration);
    }
    const env = ctx.createGain();
    env.gain.setValueAtTime(0.0001, start);
    env.gain.exponentialRampToValueAtTime(
      Math.max(0.0002, gain),
      start + Math.max(0.002, Math.min(attack, duration * 0.6)),
    );
    env.gain.exponentialRampToValueAtTime(0.0001, start + duration);
    source.connect(filter);
    filter.connect(env);
    env.connect(dest);
    source.start(start, Math.random() * 0.25);
    source.stop(start + duration + 0.03);
    source.onended = () => {
      try {
        source.disconnect();
        filter.disconnect();
        env.disconnect();
      } catch {
        // Nodes may already be disconnected.
      }
    };
  } catch {
    // Audio is cosmetic; ignore playback errors.
  }
}

function warDrum(
  ctx: AudioContext,
  out: AudioNode,
  start: number,
  scale = 1,
  pitch = 1,
): void {
  tone(ctx, out, {
    freq: 116 * pitch,
    endFreq: 39 * pitch,
    type: "sine",
    start,
    duration: 0.42,
    gain: 0.22 * scale,
    attack: 0.002,
  });
  tone(ctx, out, {
    freq: 78 * pitch,
    endFreq: 34 * pitch,
    type: "triangle",
    start,
    duration: 0.3,
    gain: 0.1 * scale,
    attack: 0.003,
  });
  noiseBurst(ctx, out, start, {
    duration: 0.16,
    gain: 0.095 * scale,
    filterType: "lowpass",
    freq: 210 * pitch,
    attack: 0.002,
  });
}

function bellToll(
  ctx: AudioContext,
  out: AudioNode,
  start: number,
  options: { carrier?: number; gain?: number; duration?: number },
): void {
  const { carrier = 98, gain = 0.13, duration = 1.4 } = options;
  fmTone(ctx, out, {
    carrier,
    modulator: carrier * 2.76,
    index: 2.1,
    start,
    duration,
    gain,
    attack: 0.008,
  });
  fmTone(ctx, out, {
    carrier: carrier * 0.5,
    modulator: carrier * 1.41,
    index: 1.4,
    start,
    duration: duration * 0.85,
    gain: gain * 0.6,
    attack: 0.012,
  });
  tone(ctx, out, {
    freq: carrier * 0.5,
    type: "sawtooth",
    start,
    duration: duration * 0.7,
    gain: gain * 0.22,
    attack: 0.03,
  });
}

function darkHorn(
  ctx: AudioContext,
  dest: AudioNode,
  start: number,
  options: { root?: number; gain?: number; duration?: number } = {},
): void {
  const { root = 55, gain = 0.12, duration = 1.5 } = options;
  try {
    const filter = ctx.createBiquadFilter();
    filter.type = "lowpass";
    filter.Q.value = 1.1;
    filter.frequency.setValueAtTime(240, start);
    filter.frequency.exponentialRampToValueAtTime(760, start + 0.2);
    filter.frequency.exponentialRampToValueAtTime(300, start + duration);
    const env = ctx.createGain();
    env.gain.setValueAtTime(0.0001, start);
    env.gain.exponentialRampToValueAtTime(
      Math.max(0.0002, gain),
      start + Math.min(0.18, duration * 0.25),
    );
    env.gain.setValueAtTime(gain, start + Math.max(0.2, duration * 0.55));
    env.gain.exponentialRampToValueAtTime(0.0001, start + duration);
    filter.connect(env);
    env.connect(dest);
    const specs: Array<{ freq: number; type: OscillatorType; detune: number; level: number }> = [
      { freq: root, type: "sawtooth", detune: 4, level: 0.8 },
      { freq: root * 1.5, type: "sawtooth", detune: -7, level: 0.45 },
      { freq: root * 2.01, type: "triangle", detune: 0, level: 0.3 },
    ];
    const oscs = specs.map((spec) => {
      const osc = ctx.createOscillator();
      osc.type = spec.type;
      osc.frequency.setValueAtTime(Math.max(20, spec.freq), start);
      osc.detune.setValueAtTime(spec.detune, start);
      const g = ctx.createGain();
      g.gain.value = spec.level;
      osc.connect(g);
      g.connect(filter);
      osc.start(start);
      osc.stop(start + duration + 0.03);
      return osc;
    });
    oscs[0].onended = () => {
      try {
        for (const osc of oscs) osc.disconnect();
        filter.disconnect();
        env.disconnect();
      } catch {
        // Nodes may already be disconnected.
      }
    };
  } catch {
    // Audio is cosmetic; ignore playback errors.
  }
}

function ironStrike(
  ctx: AudioContext,
  dest: AudioNode,
  start: number,
  options: { carrier: number; gain: number; duration?: number; index?: number },
): void {
  const { carrier, gain, duration = 0.55, index = 2.8 } = options;
  fmTone(ctx, dest, {
    carrier,
    modulator: carrier * 1.41,
    index,
    start,
    duration,
    gain,
    attack: 0.004,
  });
  fmTone(ctx, dest, {
    carrier: carrier * 1.83,
    modulator: carrier * 2.17,
    index: index * 0.65,
    start,
    duration: duration * 0.68,
    gain: gain * 0.42,
    attack: 0.003,
  });
  tone(ctx, dest, {
    freq: carrier * 0.46,
    endFreq: carrier * 0.26,
    type: "sine",
    start,
    duration: Math.min(0.24, duration * 0.5),
    gain: gain * 0.85,
    attack: 0.003,
  });
  noiseBurst(ctx, dest, start, {
    duration: 0.055,
    gain: gain * 0.45,
    filterType: "highpass",
    freq: 620,
    attack: 0.002,
  });
}

function ironClink(
  ctx: AudioContext,
  out: AudioNode,
  t: number,
  gainScale = 1,
): void {
  // Damped low-register coin/iron clink (no bright arcade ping).
  fmTone(ctx, out, {
    carrier: 410,
    modulator: 410 * 1.41,
    index: 1.7,
    start: t,
    duration: 0.16,
    gain: 0.085 * gainScale,
    attack: 0.003,
  });
  fmTone(ctx, out, {
    carrier: 585,
    modulator: 585 * 1.63,
    index: 1.05,
    start: t + 0.004,
    duration: 0.11,
    gain: 0.038 * gainScale,
    attack: 0.002,
  });
  tone(ctx, out, {
    freq: 178,
    endFreq: 132,
    type: "triangle",
    start: t,
    duration: 0.075,
    gain: 0.05 * gainScale,
    attack: 0.002,
  });
  noiseBurst(ctx, out, t, {
    duration: 0.026,
    gain: 0.028 * gainScale,
    filterType: "bandpass",
    freq: 860,
    q: 1.3,
    attack: 0.002,
  });
}

function ironRatchet(
  ctx: AudioContext,
  out: AudioNode,
  start: number,
  gain: number,
  pitch = 1,
): void {
  fmTone(ctx, out, {
    carrier: 185 * pitch,
    modulator: 185 * pitch * 1.41,
    index: 2.2,
    start,
    duration: 0.06,
    gain,
    attack: 0.002,
  });
  tone(ctx, out, {
    freq: 118 * pitch,
    endFreq: 66 * pitch,
    type: "sine",
    start,
    duration: 0.08,
    gain: gain * 0.8,
    attack: 0.002,
  });
  noiseBurst(ctx, out, start, {
    duration: 0.03,
    gain: gain * 0.6,
    filterType: "lowpass",
    freq: 460 * pitch,
    attack: 0.002,
  });
}

function casinoGoal(): void {
  playSound("casino-goal", 220, (ctx, out, t) => {
    playSample("crowd-goal", { gain: 0.95, cooldownMs: 250 });
    // Heavy war-drum thud underneath the crowd roar.
    warDrum(ctx, out, t, 1.12, 0.95);
    // Low resonant brass and iron bell toll layered together.
    darkHorn(ctx, out, t + 0.02, { root: 49, gain: 0.115, duration: 1.25 });
    bellToll(ctx, out, t + 0.015, { carrier: 87.31, gain: 0.15, duration: 1.7 });
    tone(ctx, out, {
      freq: 65.41,
      type: "sawtooth",
      start: t + 0.03,
      duration: 1.05,
      gain: 0.055,
      attack: 0.04,
    });
    tone(ctx, out, {
      freq: 98,
      type: "triangle",
      start: t + 0.05,
      duration: 0.9,
      gain: 0.05,
      attack: 0.035,
    });
  });
}

function casinoConcededGoal(): void {
  playSound("casino-conceded", 250, (ctx, out, t) => {
    playSample("crowd-boo", { gain: 0.88, cooldownMs: 250 });
    warDrum(ctx, out, t, 0.8, 0.82);
    darkHorn(ctx, out, t, { root: 55, gain: 0.1, duration: 0.95 });
    darkHorn(ctx, out, t + 0.38, { root: 41.2, gain: 0.095, duration: 1.15 });
    fmTone(ctx, out, {
      carrier: 82.41,
      modulator: 82.41 * 2.41,
      index: 1.8,
      start: t + 0.04,
      duration: 1.1,
      gain: 0.075,
      attack: 0.015,
    });
  });
}

function casinoDoubleGoal(): void {
  playSound("casino-double-goal", 200, (ctx, out, t) => {
    playSample("crowd-goal", { gain: 0.9, cooldownMs: 250 });
    // Deeper resonant double-toll: two war drums and two descending bell strikes.
    warDrum(ctx, out, t, 1.05, 1);
    warDrum(ctx, out, t + 0.46, 0.95, 0.86);
    bellToll(ctx, out, t + 0.01, { carrier: 98, gain: 0.15, duration: 1.5 });
    bellToll(ctx, out, t + 0.47, { carrier: 73.42, gain: 0.18, duration: 1.85 });
    tone(ctx, out, {
      freq: 49,
      type: "sawtooth",
      start: t + 0.02,
      duration: 1.35,
      gain: 0.06,
      attack: 0.05,
    });
  });
}

function casinoSave(): void {
  playSound("casino-save", 160, (ctx, out, t) => {
    gloveThump(ctx, out, t);
    ironStrike(ctx, out, t + 0.015, { carrier: 165, gain: 0.065, duration: 0.3, index: 1.6 });
    tone(ctx, out, {
      freq: 110,
      type: "triangle",
      start: t + 0.02,
      duration: 0.25,
      gain: 0.05,
      attack: 0.01,
    });
    playSample("crowd-cheer", { gain: 0.82, cooldownMs: 180 });
  });
}

function casinoComboUp(combo: number): void {
  const tier = combo >= 32 ? 4 : combo >= 16 ? 3 : combo >= 8 ? 2 : combo >= 4 ? 1 : 0;
  // Rising roots with a minor-second/minor-third tension cluster per tier.
  const roots = [73.42, 82.41, 92.5, 103.83, 116.54];
  const anvilCarriers = [178, 198, 222, 248, 278];
  const root = roots[tier];
  const anvilCarrier = anvilCarriers[tier];
  const gainScale = 0.76 + tier * 0.12;
  playSound("casino-combo-up", 80, (ctx, out, t) => {
    ironStrike(ctx, out, t, {
      carrier: anvilCarrier,
      gain: 0.115 * gainScale,
      duration: 0.5 + tier * 0.05,
      index: 2.6 + tier * 0.28,
    });
    const minorSecond = root * 1.0595;
    const minorThird = root * 1.1892;
    const tones: Array<{ freq: number; type: OscillatorType; gain: number; offset: number }> = [
      { freq: root, type: "triangle", gain: 0.085 * gainScale, offset: 0.012 },
      { freq: minorSecond, type: "sawtooth", gain: 0.032 * gainScale, offset: 0.03 },
      { freq: minorThird, type: "sawtooth", gain: 0.042 * gainScale, offset: 0.045 },
    ];
    if (tier >= 2) {
      tones.push({
        freq: root * 2,
        type: "triangle",
        gain: 0.026 * gainScale,
        offset: 0.06,
      });
    }
    if (tier >= 3) {
      tones.push({
        freq: root * 2 * 1.0595,
        type: "sawtooth",
        gain: 0.02 * gainScale,
        offset: 0.075,
      });
    }
    for (const entry of tones) {
      tone(ctx, out, {
        freq: entry.freq,
        type: entry.type,
        start: t + entry.offset,
        duration: 0.3 + tier * 0.085,
        gain: entry.gain,
        attack: 0.02,
      });
    }
    tone(ctx, out, {
      freq: root * 0.5,
      type: "sine",
      start: t,
      duration: 0.4 + tier * 0.06,
      gain: 0.065 * gainScale,
      attack: 0.015,
    });
  });
}

function casinoComboBreak(): void {
  playSound("casino-combo-break", 150, (ctx, out, t) => {
    // Deep ominous sub-drop and a dull iron shudder.
    tone(ctx, out, {
      freq: 132,
      endFreq: 26,
      type: "sine",
      start: t,
      duration: 0.65,
      gain: 0.2,
      attack: 0.006,
    });
    tone(ctx, out, {
      freq: 84,
      endFreq: 31,
      type: "sawtooth",
      start: t + 0.01,
      duration: 0.52,
      gain: 0.07,
      attack: 0.01,
    });
    fmTone(ctx, out, {
      carrier: 148,
      modulator: 148 * 1.41,
      index: 2,
      start: t + 0.02,
      duration: 0.34,
      gain: 0.06,
      attack: 0.008,
    });
    noiseBurst(ctx, out, t + 0.03, {
      duration: 0.42,
      gain: 0.05,
      filterType: "lowpass",
      freq: 180,
      endFreq: 70,
      attack: 0.02,
    });
  });
}

function casinoFever(): void {
  playSound("casino-fever", 260, (ctx, out, t) => {
    // Blood Moon: deep ominous horn and low resonant bell toll.
    darkHorn(ctx, out, t, { root: 49, gain: 0.14, duration: 1.75 });
    bellToll(ctx, out, t + 0.02, { carrier: 65.41, gain: 0.17, duration: 2.05 });
    warDrum(ctx, out, t, 1.1, 0.82);
  });
}

function casinoChipTick(): void {
  playSound("casino-chip", 70, (ctx, out, t) => {
    ironClink(ctx, out, t, 1);
  });
}

function casinoPayoutTally(): void {
  playSound("casino-payout", 900, (ctx, out, t) => {
    for (let index = 0; index < 6; index += 1) {
      ironClink(ctx, out, t + index * 0.09, 0.62 + index * 0.05);
    }
    const slam = t + 0.64;
    // Heavy iron seal slam on the final total.
    ironStrike(ctx, out, slam, { carrier: 148, gain: 0.16, duration: 0.85, index: 2.9 });
    warDrum(ctx, out, slam, 1.15, 0.75);
    noiseBurst(ctx, out, slam, {
      duration: 0.22,
      gain: 0.09,
      filterType: "lowpass",
      freq: 260,
      attack: 0.002,
    });
    bellToll(ctx, out, slam + 0.03, { carrier: 73.42, gain: 0.12, duration: 1.55 });
  });
}

function casinoBribedRef(): void {
  playSound("casino-bribed-ref", 150, (ctx, out, t) => {
    ironClink(ctx, out, t, 0.95);
    ironClink(ctx, out, t + 0.12, 0.78);
    tone(ctx, out, {
      freq: 155.56,
      type: "sawtooth",
      start: t + 0.22,
      duration: 0.36,
      gain: 0.05,
      attack: 0.02,
    });
    tone(ctx, out, {
      freq: 164.81,
      type: "sawtooth",
      start: t + 0.22,
      duration: 0.36,
      gain: 0.045,
      attack: 0.02,
    });
    warDrum(ctx, out, t + 0.2, 0.5, 0.8);
  });
}

function casinoPackOpen(): void {
  playSound("casino-pack-open", 130, (ctx, out, t) => {
    // Damp card/leather dossier thud with a brief parchment rustle.
    noiseBurst(ctx, out, t, {
      duration: 0.12,
      gain: 0.05,
      filterType: "bandpass",
      freq: 1350,
      q: 0.8,
      attack: 0.004,
    });
    tone(ctx, out, {
      freq: 152,
      endFreq: 62,
      type: "sine",
      start: t + 0.01,
      duration: 0.2,
      gain: 0.13,
      attack: 0.003,
    });
    noiseBurst(ctx, out, t + 0.025, {
      duration: 0.07,
      gain: 0.034,
      filterType: "highpass",
      freq: 2100,
      attack: 0.003,
    });
  });
}

function casinoPackReveal(): void {
  playSound("casino-pack-reveal", 170, (ctx, out, t) => {
    for (let index = 0; index < 3; index += 1) {
      const start = t + index * 0.085;
      noiseBurst(ctx, out, start, {
        duration: 0.1,
        gain: 0.042,
        filterType: "bandpass",
        freq: 1080 + index * 180,
        q: 0.7,
        attack: 0.004,
      });
      tone(ctx, out, {
        freq: 146 - index * 12,
        endFreq: 60,
        type: "sine",
        start: start + 0.005,
        duration: 0.18,
        gain: 0.09 - index * 0.012,
        attack: 0.003,
      });
      fmTone(ctx, out, {
        carrier: 205 + index * 24,
        modulator: 288,
        index: 1.05,
        start: start + 0.01,
        duration: 0.16,
        gain: 0.026,
        attack: 0.006,
      });
    }
  });
}

function casinoWheelSpin(): void {
  playSound("casino-wheel-spin", 380, (ctx, out, t) => {
    // Heavy stone/iron ratchet grinding through ten damped clicks.
    noiseBurst(ctx, out, t, {
      duration: 0.55,
      gain: 0.038,
      filterType: "lowpass",
      freq: 175,
      endFreq: 130,
      attack: 0.02,
    });
    for (let index = 0; index < 10; index += 1) {
      const start = t + Math.pow(index / 10, 1.15) * 0.52;
      ironRatchet(ctx, out, start, 0.07 - index * 0.0032, 1.08 - index * 0.03);
    }
  });
}

function casinoWheelResult(cursed: boolean): void {
  if (cursed) {
    playSound("casino-wheel-result", 180, (ctx, out, t) => {
      // Grim dissonant chime: clustered minor-second/tritone bells.
      const cluster = [185, 196, 277.18];
      cluster.forEach((freq, index) => {
        const start = t + index * 0.03;
        fmTone(ctx, out, {
          carrier: freq,
          modulator: freq * 2.41,
          index: 2.1,
          start,
          duration: 1.05 - index * 0.1,
          gain: 0.085,
          attack: 0.014,
        });
        tone(ctx, out, {
          freq: freq * 0.5,
          type: "sawtooth",
          start,
          duration: 0.72,
          gain: 0.034,
          attack: 0.02,
        });
      });
      warDrum(ctx, out, t + 0.04, 0.58, 0.76);
    });
    return;
  }
  playSound("casino-wheel-result", 180, (ctx, out, t) => {
    // Resonant dark minor chord.
    const chord = [73.42, 110, 146.83, 174.61];
    chord.forEach((freq, index) => {
      const start = t + 0.02 + index * 0.025;
      tone(ctx, out, {
        freq,
        type: index % 2 === 0 ? "sawtooth" : "triangle",
        start,
        duration: 1.15,
        gain: 0.052,
        attack: 0.05,
      });
      fmTone(ctx, out, {
        carrier: freq * 2,
        modulator: freq * 2 * 2.41,
        index: 1.6,
        start,
        duration: 0.95,
        gain: 0.026,
        attack: 0.02,
      });
    });
    bellToll(ctx, out, t + 0.03, { carrier: 73.42, gain: 0.085, duration: 1.45 });
  });
}

function casinoEvolution(): void {
  playSound("casino-evolution", 450, (ctx, out, t) => {
    // Resonant dark chord for Dark Ascension.
    const chord = [65.41, 98, 130.81, 155.56, 196];
    chord.forEach((freq, index) => {
      const start = t + 0.04 + index * 0.03;
      tone(ctx, out, {
        freq,
        type: index % 2 === 0 ? "sawtooth" : "triangle",
        start,
        duration: 1.9,
        gain: 0.052,
        attack: 0.07,
      });
      fmTone(ctx, out, {
        carrier: freq * 2,
        modulator: freq * 2 * 2.41,
        index: 1.8,
        start,
        duration: 1.35,
        gain: 0.028,
        attack: 0.03,
      });
    });
    bellToll(ctx, out, t + 0.06, { carrier: 65.41, gain: 0.12, duration: 2.1 });
    warDrum(ctx, out, t + 0.02, 0.78, 0.72);
  });
}

function casinoShootoutRunup(): void {
  playSound("casino-shootout-runup", 500, (ctx, out, t) => {
    for (let index = 0; index < 4; index += 1) {
      const start = t + index * 0.22;
      warDrum(ctx, out, start, 0.38 + index * 0.1, 0.8 + index * 0.04);
      ironRatchet(ctx, out, start + 0.03, 0.02, 0.88);
    }
    tone(ctx, out, {
      freq: 54,
      endFreq: 64,
      type: "sawtooth",
      start: t,
      duration: 0.86,
      gain: 0.038,
      attack: 0.2,
    });
  });
}

function casinoShootoutResult(outcome: string): void {
  if (outcome === "goal") {
    playSound("casino-shootout-goal", 240, (ctx, out, t) => {
      playSample("crowd-goal", { gain: 0.92, cooldownMs: 250 });
      warDrum(ctx, out, t, 1.05, 1);
      bellToll(ctx, out, t + 0.02, { carrier: 98, gain: 0.14, duration: 1.55 });
      darkHorn(ctx, out, t + 0.04, { root: 65.41, gain: 0.085, duration: 1.25 });
    });
    return;
  }
  if (outcome === "woodwork") {
    playSound("casino-shootout-fail", 200, (ctx, out, t) => {
      woodworkClang(ctx, out, t);
      playSample("crowd-ooh", { gain: 0.75, cooldownMs: 180 });
      tone(ctx, out, {
        freq: 126,
        endFreq: 38,
        type: "sine",
        start: t + 0.03,
        duration: 0.34,
        gain: 0.13,
        attack: 0.005,
      });
    });
    return;
  }
  playSound("casino-shootout-fail", 200, (ctx, out, t) => {
    playSample("crowd-ooh", { gain: 0.42, cooldownMs: 180 });
    tone(ctx, out, {
      freq: 112,
      endFreq: 40,
      type: "sawtooth",
      start: t,
      duration: 0.34,
      gain: 0.085,
      attack: 0.01,
    });
    tone(ctx, out, {
      freq: 86,
      endFreq: 34,
      type: "sine",
      start: t,
      duration: 0.4,
      gain: 0.13,
      attack: 0.006,
    });
    fmTone(ctx, out, {
      carrier: 148,
      modulator: 148 * 1.41,
      index: 1.7,
      start: t + 0.03,
      duration: 0.28,
      gain: 0.045,
      attack: 0.01,
    });
  });
}

function casinoVirtue(): void {
  playSound("casino-virtue", 360, (ctx, out, t) => {
    // Deep bell strike, then a minor phrase resolving into a warm major swell.
    bellToll(ctx, out, t, { carrier: 110, gain: 0.15, duration: 2.1 });
    warDrum(ctx, out, t, 0.72, 0.86);
    const minor = [110, 130.81, 164.81];
    const major = [110, 138.59, 164.81, 220];
    minor.forEach((freq, index) => {
      tone(ctx, out, {
        freq,
        type: index === 0 ? "sawtooth" : "triangle",
        start: t + 0.03 + index * 0.02,
        duration: 0.5,
        gain: 0.055,
        attack: 0.025,
      });
    });
    major.forEach((freq, index) => {
      tone(ctx, out, {
        freq,
        type: index === 0 ? "triangle" : "sawtooth",
        start: t + 0.42 + index * 0.028,
        duration: 1.45 - index * 0.08,
        gain: 0.072 - index * 0.008,
        attack: 0.12,
      });
      fmTone(ctx, out, {
        carrier: freq * 2,
        modulator: freq * 2 * 1.5,
        index: 0.7,
        start: t + 0.48 + index * 0.028,
        duration: 1.15,
        gain: 0.024,
        attack: 0.08,
      });
    });
    tone(ctx, out, {
      freq: 440,
      type: "triangle",
      start: t + 0.58,
      duration: 1.25,
      gain: 0.03,
      attack: 0.06,
    });
  });
}

function casinoAffliction(): void {
  playSound("casino-affliction", 360, (ctx, out, t) => {
    // Low dissonant bowed/metallic groan with a downward bend.
    tone(ctx, out, {
      freq: 69.3,
      endFreq: 51.91,
      type: "sawtooth",
      start: t,
      duration: 1.05,
      gain: 0.075,
      attack: 0.09,
    });
    tone(ctx, out, {
      freq: 58.27,
      endFreq: 43.65,
      type: "triangle",
      start: t + 0.02,
      duration: 1.1,
      gain: 0.065,
      attack: 0.12,
    });
    fmTone(ctx, out, {
      carrier: 92.5,
      modulator: 92.5 * 2.41,
      index: 2.4,
      start: t + 0.03,
      duration: 0.95,
      gain: 0.07,
      attack: 0.08,
    });
    noiseBurst(ctx, out, t, {
      duration: 0.85,
      gain: 0.03,
      filterType: "bandpass",
      freq: 240,
      endFreq: 110,
      q: 2.2,
      attack: 0.12,
    });
    // Sharp descending chime, ice down the spine.
    tone(ctx, out, {
      freq: 622.25,
      endFreq: 233.08,
      type: "triangle",
      start: t + 0.16,
      duration: 0.52,
      gain: 0.085,
      attack: 0.004,
    });
    tone(ctx, out, {
      freq: 932.33,
      endFreq: 349.23,
      type: "sine",
      start: t + 0.2,
      duration: 0.4,
      gain: 0.035,
      attack: 0.004,
    });
  });
}

function casinoWounded(): void {
  playSound("casino-wounded", 320, (ctx, out, t) => {
    // Low double-heartbeat thump.
    const beats = [t, t + 0.22];
    beats.forEach((start, index) => {
      tone(ctx, out, {
        freq: 86 - index * 8,
        endFreq: 36,
        type: "sine",
        start,
        duration: 0.24,
        gain: 0.2 - index * 0.03,
        attack: 0.004,
      });
      tone(ctx, out, {
        freq: 62,
        endFreq: 29,
        type: "triangle",
        start: start + 0.015,
        duration: 0.2,
        gain: 0.1,
        attack: 0.004,
      });
    });
    // Sharp iron crack of a bone giving way.
    ironStrike(ctx, out, t + 0.06, {
      carrier: 620,
      gain: 0.11,
      duration: 0.26,
      index: 2.8,
    });
    noiseBurst(ctx, out, t + 0.06, {
      duration: 0.07,
      gain: 0.075,
      filterType: "highpass",
      freq: 1500,
      attack: 0.002,
    });
  });
}

function casinoClaimed(): void {
  playSound("casino-claimed", 520, (ctx, out, t) => {
    // Solemn deep funeral bell, low and final.
    bellToll(ctx, out, t, { carrier: 55, gain: 0.2, duration: 3.1 });
    bellToll(ctx, out, t + 0.04, { carrier: 73.42, gain: 0.12, duration: 2.5 });
    darkHorn(ctx, out, t, { root: 43.65, gain: 0.12, duration: 2.4 });
    tone(ctx, out, {
      freq: 58,
      endFreq: 27.5,
      type: "sine",
      start: t,
      duration: 1.4,
      gain: 0.18,
      attack: 0.01,
    });
    noiseBurst(ctx, out, t, {
      duration: 0.48,
      gain: 0.06,
      filterType: "lowpass",
      freq: 180,
      endFreq: 65,
      attack: 0.02,
    });
  });
}

function casinoClassProc(): void {
  // Crisp, damped anvil/steel clink — tightly throttled so routine class ticks never buzz.
  playSound("casino-class-proc", 260, (ctx, out, t) => {
    ironStrike(ctx, out, t, {
      carrier: 286,
      gain: 0.075,
      duration: 0.32,
      index: 2.15,
    });
    ironClink(ctx, out, t + 0.005, 0.62);
    noiseBurst(ctx, out, t, {
      duration: 0.035,
      gain: 0.018,
      filterType: "bandpass",
      freq: 1100,
      q: 1.1,
      attack: 0.002,
    });
  });
}

function casinoBondProc(): void {
  playSound("casino-bond-proc", 420, (ctx, out, t) => {
    bellToll(ctx, out, t, { carrier: 146.83, gain: 0.075, duration: 1.05 });
    tone(ctx, out, {
      freq: 73.42,
      type: "triangle",
      start: t + 0.02,
      duration: 0.55,
      gain: 0.065,
      attack: 0.03,
    });
    tone(ctx, out, {
      freq: 110,
      type: "sawtooth",
      start: t + 0.05,
      duration: 0.45,
      gain: 0.025,
      attack: 0.04,
    });
  });
}

function casinoRecruit(): void {
  playSound("casino-recruit", 160, (ctx, out, t) => {
    // Heavy coin and parchment thud as a sellsword signs the dossier.
    ironClink(ctx, out, t, 1.05);
    ironClink(ctx, out, t + 0.07, 0.8);
    noiseBurst(ctx, out, t, {
      duration: 0.13,
      gain: 0.045,
      filterType: "bandpass",
      freq: 1250,
      q: 0.8,
      attack: 0.004,
    });
    tone(ctx, out, {
      freq: 148,
      endFreq: 58,
      type: "sine",
      start: t + 0.015,
      duration: 0.22,
      gain: 0.14,
      attack: 0.003,
    });
  });
}

function casinoFreeze(): void {
  playSound("casino-freeze", 130, (ctx, out, t) => {
    // Metallic padlock latch clink.
    ironClink(ctx, out, t, 0.85);
    fmTone(ctx, out, {
      carrier: 255,
      modulator: 255 * 1.63,
      index: 1.6,
      start: t + 0.015,
      duration: 0.13,
      gain: 0.075,
      attack: 0.002,
    });
    tone(ctx, out, {
      freq: 122,
      endFreq: 78,
      type: "triangle",
      start: t + 0.02,
      duration: 0.11,
      gain: 0.07,
      attack: 0.003,
    });
  });
}

function casinoSurgeon(): void {
  playSound("casino-surgeon", 160, (ctx, out, t) => {
    // Glass and steel tonic clink on the apothecary bench.
    fmTone(ctx, out, {
      carrier: 742,
      modulator: 742 * 2.41,
      index: 1.1,
      start: t,
      duration: 0.24,
      gain: 0.052,
      attack: 0.002,
    });
    fmTone(ctx, out, {
      carrier: 1012,
      modulator: 1012 * 1.73,
      index: 0.9,
      start: t + 0.03,
      duration: 0.18,
      gain: 0.032,
      attack: 0.002,
    });
    tone(ctx, out, {
      freq: 186,
      endFreq: 104,
      type: "sine",
      start: t + 0.01,
      duration: 0.17,
      gain: 0.075,
      attack: 0.003,
    });
    noiseBurst(ctx, out, t + 0.012, {
      duration: 0.08,
      gain: 0.02,
      filterType: "bandpass",
      freq: 1850,
      q: 1.2,
      attack: 0.003,
    });
  });
}

function casinoAltarPact(): void {
  playSound("casino-altar-pact", 650, (ctx, out, t) => {
    // Deep resonant occult gong as the blood pact seals.
    bellToll(ctx, out, t, { carrier: 43.65, gain: 0.21, duration: 3.6 });
    bellToll(ctx, out, t + 0.05, { carrier: 65.41, gain: 0.16, duration: 2.8 });
    darkHorn(ctx, out, t, { root: 43.65, gain: 0.13, duration: 2.6 });
    fmTone(ctx, out, {
      carrier: 87.31,
      modulator: 87.31 * 2.76,
      index: 2.7,
      start: t + 0.02,
      duration: 2.4,
      gain: 0.085,
      attack: 0.04,
    });
    tone(ctx, out, {
      freq: 61.74,
      endFreq: 32.7,
      type: "sine",
      start: t,
      duration: 1.8,
      gain: 0.16,
      attack: 0.01,
    });
    noiseBurst(ctx, out, t, {
      duration: 0.7,
      gain: 0.055,
      filterType: "lowpass",
      freq: 240,
      endFreq: 70,
      attack: 0.03,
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
  casinoVirtue,
  casinoAffliction,
  casinoWounded,
  casinoClaimed,
  casinoClassProc,
  casinoBondProc,
  casinoRecruit,
  casinoFreeze,
  casinoSurgeon,
  casinoAltarPact,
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
