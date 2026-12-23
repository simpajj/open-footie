import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { sfx } from "../audio/sfx";
import { commands } from "../bindings";
import { CasinoChipAmount, CasinoHearts } from "../components/CasinoBits";
import {
  CasinoTacticalPitch,
  getFormationSlots,
  type TacticalPitchPlayer,
} from "../components/CasinoTacticalPitch";
import { SfxControls } from "../components/SfxControls";
import { ErrorBlock, LoadingBlock } from "../components/ui";
import type {
  CasinoCallout,
  CasinoRunView,
  LiveEvent,
  LiveMatch,
} from "../lib/models";
import { cn } from "../lib/format";
import { chaosError, grimCopy } from "../casino/chaosTheme";
import {
  chaosCommentaryFor,
  chaosVisibleEvents,
  type OmenLine,
  type OmenTone,
} from "../casino/chaosCommentary";
import { ChaosPlayerCard } from "../casino/ChaosPlayerCard";
import { ChaosPortrait } from "../casino/ChaosPortrait";
import { ChaosClassCrest, SkullGlyph } from "../casino/ChaosIcons";
import {
  bondBonus,
  classMeta,
  livePlayerToCardPlayer,
  normalizeClassId,
  portraitSubjectFromLive,
  trinketIdFromName,
  type PortraitSubjectLike,
} from "../casino/chaosData";

type Speed = "slow" | "normal" | "fast" | "veryFast";
type DeckTab = "pitch" | "squad" | "tactics";

const SPEEDS: Record<Speed, { label: string; interval: number; minutes: number }> = {
  slow: { label: "Slow", interval: 1200, minutes: 1 },
  normal: { label: "Normal", interval: 550, minutes: 1 },
  fast: { label: "Fast", interval: 220, minutes: 1 },
  veryFast: { label: "Very Fast", interval: 80, minutes: 1 },
};

const FORMATIONS = ["4-4-2", "4-3-3", "3-5-2", "4-2-3-1"];
const MENTALITIES = [
  { value: "defensive", label: "Defensive" },
  { value: "balanced", label: "Balanced" },
  { value: "attacking", label: "Attacking" },
  { value: "overload", label: "Overload" },
];
const PASSING = [
  { value: "short", label: "Short" },
  { value: "mixed", label: "Mixed" },
  { value: "direct", label: "Direct" },
];
const PRESSING = [
  { value: "low", label: "Low" },
  { value: "normal", label: "Normal" },
  { value: "high", label: "High" },
];
const MARKING = [
  { value: "zonal", label: "Zonal" },
  { value: "mixed", label: "Mixed" },
  { value: "man_marking", label: "Man-Marking" },
];

const TONE_DOT: Record<OmenTone, string> = {
  goal: "bg-[#C92A35]",
  chance: "bg-[#7C8D99]",
  save: "bg-[#4C8074]",
  card: "bg-[#C92A35]",
  sub: "bg-[#6E675F]",
  whistle: "bg-[#E6DFCE]",
  info: "bg-[#6E675F]",
  chaos: "bg-[#9A63BD]",
};

const TONE_LABEL: Record<OmenTone, string> = {
  goal: "border-[#B8873D] bg-[#9E1F28]/25 text-[#F1D08D]",
  chance: "border-[#7C8D99] bg-[#7C8D99]/15 text-[#C6D0D5]",
  save: "border-[#4C8074] bg-[#4C8074]/18 text-[#C6D9D2]",
  card: "border-[#C92A35] bg-[#9E1F28]/25 text-[#F4D8D0]",
  sub: "border-[#2D2930] bg-[#18161B] text-[#A0988A]",
  whistle: "border-[#4D4550] bg-[#1B191D] text-[#E6DFCE]",
  info: "border-[#2D2930] bg-[#18161B] text-[#9E9689]",
  chaos: "border-[#71428F] bg-[#71428F]/20 text-[#C9B5D8]",
};

const ROUTINE_CLASS_IDS = new Set(["flagellant"]);
const SIGNATURE_CLASS_IDS = new Set([
  "executioner",
  "butcher",
  "hex_keeper",
  "puppeteer",
  "highwayman",
  "juggernaut",
  "sentinel",
  "ironclad",
]);

type Spotlight = {
  key: number;
  kind:
    | "virtue"
    | "affliction"
    | "wounded"
    | "claimed"
    | "goal"
    | "conceded"
    | "red_card"
    | "class"
    | "bond";
  tier: 1 | 2;
  duration: number;
  minute: number;
  label: string;
  title: string;
  subtitle: string;
  player: PortraitSubjectLike;
  memorial?: boolean;
  classId?: string | null;
  className?: string | null;
  bondName?: string | null;
  bondBonusText?: string | null;
  score?: string | null;
};

type SpotlightCandidate = Omit<Spotlight, "key">;

type WireBoost = {
  intensity: "routine" | "action" | "wild";
  label?: string;
  nonce: number;
};

type FeedRow = { key: string; minute: number; order: number } & (
  | { type: "event"; event: LiveEvent }
  | { type: "callout"; callout: CasinoCallout }
);

function calloutToneClass(kind: string): string {
  switch (kind) {
    case "resolve_virtue":
      return "border-[#DBA74E] bg-[#241B0C] text-[#F1D08D]";
    case "resolve_affliction":
      return "border-[#71428F] bg-[#1B1226] text-[#D4BEE6]";
    case "claimed":
      return "border-[#C92A35] bg-[#1B080A] text-[#F4D8D0]";
    case "wound":
      return "border-[#C92A35]/70 bg-[#201014] text-[#EAD3CD]";
    case "blood_bond":
      return "border-[#4C8074] bg-[#0E1A18] text-[#C6D9D2]";
    case "class_proc":
      return "border-[#3A3540] bg-[#121015] text-[#C6D0D5]";
    default:
      return "border-[#2D2930] bg-[#111014] text-[#A0988A]";
  }
}

function calloutLabel(callout: CasinoCallout): string {
  switch (callout.kind) {
    case "resolve_virtue":
      return "VIRTUE";
    case "resolve_affliction":
      return "AFFLICTION";
    case "claimed":
      return "CLAIMED";
    case "wound":
      return /death's door|wounded/i.test(`${callout.title} ${callout.subtitle}`)
        ? "DEATH'S DOOR"
        : "BATTERED";
    case "blood_bond":
      return "BLOOD BOND";
    case "class_proc":
      return (callout.className ?? "CLASS").toUpperCase();
    default:
      return "OMEN";
  }
}

function extractKind(title: string, fallback: string): string {
  const tail = grimCopy(title).split("·").pop()?.trim();
  if (!tail) return fallback;
  return tail.replace(/^VIRTUE\s*/i, "").replace(/^AFFLICTION\s*/i, "").trim() || fallback;
}

export function CasinoLiveScreen({
  onBackToHub,
  onFinished,
}: {
  onBackToHub: () => void;
  onFinished: (view: CasinoRunView) => void;
}) {
  const [live, setLive] = useState<LiveMatch | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [speed, setSpeed] = useState<Speed>("normal");
  const [autoSlowMo, setAutoSlowMo] = useState(true);
  const [deckTab, setDeckTab] = useState<DeckTab>("pitch");
  const [selectedOff, setSelectedOff] = useState<number | null>(null);
  const [impactHold, setImpactHold] = useState(false);
  const [impactSlow, setImpactSlow] = useState(false);
  const [impactLabel, setImpactLabel] = useState<string | null>(null);
  const [tacticalSlow, setTacticalSlow] = useState<{ reason: string } | null>(null);
  const [hardPauseNotice, setHardPauseNotice] = useState<string | null>(null);
  const [spotlight, setSpotlight] = useState<Spotlight | null>(null);
  const [wireBoost, setWireBoost] = useState<WireBoost>({ intensity: "routine", nonce: 0 });
  const [shaking, setShaking] = useState(false);
  const [pulsingPlayerId, setPulsingPlayerId] = useState<number | null>(null);

  const requestSeq = useRef(0);
  const appliedSeq = useRef(0);
  const advancingRef = useRef(false);
  const finishingRef = useRef(false);
  const autoSlowMoRef = useRef(true);
  const seenCalloutId = useRef(0);
  const seenEventId = useRef(0);
  const halfTimeSeenRef = useRef(false);
  const staminaWarnedRef = useRef(false);
  const lateTensionRef = useRef(false);
  const lastRoutineSplashRef = useRef(0);
  const spotlightKeyRef = useRef(0);
  const priorityGuardRef = useRef<{ tier: 1 | 2 | 3; until: number }>({ tier: 3, until: 0 });
  const spotlightTimer = useRef<number | null>(null);
  const pulseTimer = useRef<number | null>(null);
  const impactHoldTimer = useRef<number | null>(null);
  const impactSlowTimer = useRef<number | null>(null);
  const wireTimer = useRef<number | null>(null);
  const shakeTimer = useRef<number | null>(null);

  const run = useCallback((operation: () => Promise<LiveMatch>) => {
    const seq = ++requestSeq.current;
    setError(null);
    return operation()
      .then((next) => {
        if (seq < appliedSeq.current) return null;
        appliedSeq.current = seq;
        setLive(next);
        return next;
      })
      .catch((cause: unknown) => {
        if (seq >= appliedSeq.current) {
          const message = chaosError(cause);
          if (!message.toLowerCase().includes("paused")) setError(message);
        }
        return null;
      });
  }, []);

  const clearImpactSlowMo = useCallback(() => {
    if (impactHoldTimer.current !== null) {
      window.clearTimeout(impactHoldTimer.current);
      impactHoldTimer.current = null;
    }
    if (impactSlowTimer.current !== null) {
      window.clearTimeout(impactSlowTimer.current);
      impactSlowTimer.current = null;
    }
    setImpactHold(false);
    setImpactSlow(false);
    setImpactLabel(null);
  }, []);

  const triggerImpactSlowMo = useCallback((label: string) => {
    if (!autoSlowMoRef.current) return;
    if (impactHoldTimer.current !== null) {
      window.clearTimeout(impactHoldTimer.current);
      impactHoldTimer.current = null;
    }
    if (impactSlowTimer.current !== null) {
      window.clearTimeout(impactSlowTimer.current);
      impactSlowTimer.current = null;
    }
    setImpactLabel(label);
    setImpactHold(true);
    setImpactSlow(false);
    impactHoldTimer.current = window.setTimeout(() => {
      impactHoldTimer.current = null;
      setImpactHold(false);
      setImpactSlow(true);
      impactSlowTimer.current = window.setTimeout(() => {
        impactSlowTimer.current = null;
        setImpactSlow(false);
        setImpactLabel(null);
      }, 1800);
    }, 850);
  }, []);

  const triggerTacticalSlow = useCallback((reason: string) => {
    if (!autoSlowMoRef.current) return;
    setTacticalSlow({ reason });
  }, []);

  const boostWire = useCallback(
    (intensity: "action" | "wild", label: string | undefined, tier: 1 | 2 | 3) => {
      const now = Date.now();
      const guard = priorityGuardRef.current;
      if (now < guard.until && tier > guard.tier) return;
      const duration = tier === 1 ? 2300 : tier === 2 ? 1600 : 1050;
      priorityGuardRef.current = { tier, until: now + duration };
      setWireBoost((current) => ({ intensity, label, nonce: current.nonce + 1 }));
      if (wireTimer.current !== null) window.clearTimeout(wireTimer.current);
      wireTimer.current = window.setTimeout(() => {
        setWireBoost((current) => ({ intensity: "routine", label: undefined, nonce: current.nonce }));
      }, duration);
    },
    [],
  );

  const triggerShake = useCallback(() => {
    setShaking(false);
    window.requestAnimationFrame(() => setShaking(true));
    if (shakeTimer.current !== null) window.clearTimeout(shakeTimer.current);
    shakeTimer.current = window.setTimeout(() => setShaking(false), 520);
  }, []);

  const pulsePlayer = useCallback((playerId: number | null | undefined) => {
    if (playerId === null || playerId === undefined) return;
    setPulsingPlayerId(playerId);
    if (pulseTimer.current !== null) window.clearTimeout(pulseTimer.current);
    pulseTimer.current = window.setTimeout(() => setPulsingPlayerId(null), 1050);
  }, []);

  const pushSpotlight = useCallback((candidate: SpotlightCandidate) => {
    const now = Date.now();
    const guard = priorityGuardRef.current;
    if (now < guard.until && candidate.tier > guard.tier) return;
    priorityGuardRef.current = { tier: candidate.tier, until: now + candidate.duration };
    spotlightKeyRef.current += 1;
    setSpotlight({ ...candidate, key: spotlightKeyRef.current });
    if (spotlightTimer.current !== null) window.clearTimeout(spotlightTimer.current);
    spotlightTimer.current = window.setTimeout(() => setSpotlight(null), candidate.duration);
  }, []);

  const resetTransient = useCallback(() => {
    setImpactHold(false);
    setImpactSlow(false);
    setImpactLabel(null);
    setTacticalSlow(null);
    setHardPauseNotice(null);
    setSpotlight(null);
    setShaking(false);
    setPulsingPlayerId(null);
    setWireBoost({ intensity: "routine", nonce: 0 });
    priorityGuardRef.current = { tier: 3, until: 0 };
    seenCalloutId.current = 0;
    seenEventId.current = 0;
    halfTimeSeenRef.current = false;
    staminaWarnedRef.current = false;
    lateTensionRef.current = false;
    lastRoutineSplashRef.current = 0;
    finishingRef.current = false;
    requestSeq.current = 0;
    appliedSeq.current = 0;
  }, []);

  useEffect(() => {
    let cancelled = false;
    resetTransient();
    setLoading(true);
    setError(null);
    void (async () => {
      try {
        const existing = await commands.casinoGetLiveMatchState();
        const next = existing ?? (await commands.casinoStartLiveMatch());
        if (cancelled) return;
        const callouts = next.casino?.callouts ?? [];
        const events = next.events ?? [];
        seenCalloutId.current = callouts.length > 0 ? callouts[callouts.length - 1]!.id : 0;
        seenEventId.current = events.length > 0 ? events[events.length - 1]!.id : 0;
        setLive(next);
        if (next.minute === 0 && !next.paused && !next.finished) {
          sfx.whistle("kickoff");
        }
      } catch (cause) {
        if (!cancelled) setError(chaosError(cause));
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
      for (const timer of [
        spotlightTimer.current,
        pulseTimer.current,
        impactHoldTimer.current,
        impactSlowTimer.current,
        wireTimer.current,
        shakeTimer.current,
      ]) {
        if (timer !== null) window.clearTimeout(timer);
      }
    };
  }, [resetTransient]);

  useEffect(() => {
    autoSlowMoRef.current = autoSlowMo;
    if (!autoSlowMo) {
      setTacticalSlow(null);
      clearImpactSlowMo();
    }
  }, [autoSlowMo, clearImpactSlowMo]);

  const effectiveSpeed: Speed = tacticalSlow ? "slow" : impactSlow ? "slow" : speed;
  const slowMoActive = impactHold || impactSlow;

  // Clock loop. Never overlaps; paused/finished/impact-hold leaves no interval alive.
  useEffect(() => {
    if (!live || live.paused || live.finished || impactHold) return;
    const config = SPEEDS[effectiveSpeed];
    const timer = window.setInterval(() => {
      if (advancingRef.current) return;
      advancingRef.current = true;
      void run(() => commands.casinoStepLiveMatch(config.minutes)).finally(() => {
        advancingRef.current = false;
      });
    }, config.interval);
    return () => window.clearInterval(timer);
  }, [live?.paused, live?.finished, live !== null, impactHold, effectiveSpeed, run]);

  useEffect(() => {
    if (!live) return;
    const atHalfTime = !live.finished && live.paused && live.minute === 45;
    if (atHalfTime && !halfTimeSeenRef.current) {
      halfTimeSeenRef.current = true;
      sfx.whistle("halftime");
    } else if (!atHalfTime) {
      halfTimeSeenRef.current = false;
    }
  }, [live?.finished, live?.minute, live?.paused, live]);

  // Tactical slow-down triggers independent of fresh events.
  useEffect(() => {
    if (!live || live.finished || live.paused || !autoSlowMoRef.current) return;
    const userTeam = live.userSide === "away" ? live.away : live.home;
    if (
      !staminaWarnedRef.current &&
      live.substitutionsLeft > 0 &&
      userTeam.players.some(
        (player) => player.onPitch && !player.sentOff && (player.stamina ?? 100) < 55,
      )
    ) {
      staminaWarnedRef.current = true;
      triggerTacticalSlow("Stamina Failing");
    }
    if (!lateTensionRef.current && live.minute >= 75) {
      const diff = Math.abs(live.home.score - live.away.score);
      if (diff <= 1) {
        lateTensionRef.current = true;
        triggerTacticalSlow("75'+ Tight Match");
      }
    }
  }, [live, triggerTacticalSlow]);

  // Fresh event/callout processing: spotlights, throttling, SFX, auto slow-mo.
  useEffect(() => {
    if (!live) return;
    const events = live.events ?? [];
    const callouts = live.casino?.callouts ?? [];
    const freshEvents = events
      .filter((event) => event.id > seenEventId.current)
      .sort((first, second) => first.id - second.id);
    const freshCallouts = callouts
      .filter((callout) => callout.id > seenCalloutId.current)
      .sort((first, second) => first.id - second.id);
    if (freshEvents.length > 0) {
      seenEventId.current = freshEvents[freshEvents.length - 1]!.id;
    }
    if (freshCallouts.length > 0) {
      seenCalloutId.current = freshCallouts[freshCallouts.length - 1]!.id;
    }
    if (freshEvents.length === 0 && freshCallouts.length === 0) return;

    const userSide = live.userSide;
    const findPlayer = (id?: number | null, name?: string | null) => {
      for (const team of [live.home, live.away]) {
        const player = team.players.find(
          (entry) => (id !== null && id !== undefined && entry.id === id) || (name && entry.name === name),
        );
        if (player) return { player, team };
      }
      return { player: null, team: null };
    };
    const subjectFor = (
      id?: number | null,
      name?: string | null,
      className?: string | null,
    ): PortraitSubjectLike => {
      const found = findPlayer(id, name);
      if (found.player) {
        const subject = portraitSubjectFromLive(found.player);
        const classId = normalizeClassId(className, className) ?? subject.classId;
        return { ...subject, className: className ?? subject.className, classId };
      }
      const classId = normalizeClassId(className, className);
      return {
        id: id ?? 0,
        name: name ?? "A nameless soul",
        nation: "Abyss",
        age: 27,
        classId,
        className: className ?? null,
        isDreg: !classId,
        scars: 0,
        wound: "healthy",
        resolveState: null,
      };
    };

    const candidates: SpotlightCandidate[] = [];
    const consider = (candidate: SpotlightCandidate) => {
      candidates.push(candidate);
    };
    let impactTrigger: string | null = null;
    let impactTier: 1 | 2 | 3 | null = null;
    const considerImpact = (label: string, tier: 1 | 2 | 3) => {
      if (!impactTrigger || tier < (impactTier ?? 3)) {
        impactTrigger = label;
        impactTier = tier;
      }
    };
    let shouldShake = false;
    let pauseNotice: string | null = null;
    let autoPauseRequested = false;
    const bannerCandidates: Array<{ intensity: "action" | "wild"; label?: string; tier: 1 | 2 | 3 }> = [];
    const considerBanner = (intensity: "action" | "wild", label: string | undefined, tier: 1 | 2 | 3) => {
      bannerCandidates.push({ intensity, label, tier });
    };

    if (freshEvents.length > 0) {
      sfx.playMatchEvents("casino", freshEvents, live.userSide);
    }

    for (const event of freshEvents) {
      const isUser = event.side === userSide;
      const tags = event.tags ?? [];
      const xg = event.xg ?? 0;
      const bigChance = tags.includes("big_chance") || xg >= 0.16;
      switch (event.kind) {
        case "goal": {
          const conceded = event.side !== null && !isUser;
          const subject = subjectFor(event.actorId, event.actorName, null);
          const score = `${event.scoreHome ?? 0}–${event.scoreAway ?? 0}`;
          consider({
            kind: conceded ? "conceded" : "goal",
            tier: 1,
            duration: 2500,
            minute: event.minute,
            label: conceded ? "CONCEDED" : "GOAL",
            title: conceded ? "THEY DRAW BLOOD" : "THE NET TREMBLES",
            subtitle: `${grimCopy(event.actorName) || "A nameless soul"} · ${score}`,
            player: subject,
            classId: subject.classId ?? null,
            className: subject.className ?? null,
            score,
          });
          considerImpact(conceded ? "Conceded" : "Goal", 1);
          shouldShake = true;
          considerBanner("wild", conceded ? "CONCEDED" : "GOAL", 1);
          pulsePlayer(event.actorId);
          break;
        }
        case "red_card": {
          const subject = subjectFor(event.actorId, event.actorName, null);
          consider({
            kind: "red_card",
            tier: 1,
            duration: 2300,
            minute: event.minute,
            label: "RED CARD",
            title: "SENT INTO THE DARK",
            subtitle: `${grimCopy(event.actorName) || "A condemned soul"} · ${grimCopy(event.reason) || "serious foul"}`,
            player: subject,
            classId: subject.classId ?? null,
            className: subject.className ?? null,
          });
          considerImpact("Red Card", 1);
          shouldShake = true;
          considerBanner("wild", "RED CARD", 1);
          pulsePlayer(event.actorId);
          if (isUser) {
            pauseNotice = `RED CARD · ${grimCopy(event.actorName) || "Player"}`;
            autoPauseRequested = true;
          }
          break;
        }
        case "yellow_card": {
          considerBanner("action", "YELLOW CARD", 3);
          pulsePlayer(event.actorId);
          break;
        }
        case "woodwork": {
          considerBanner("wild", "IRON WORK", 2);
          shouldShake = true;
          pulsePlayer(event.actorId);
          break;
        }
        case "save": {
          considerBanner(bigChance ? "wild" : "action", bigChance ? "BIG SAVE" : "SAVE", 3);
          if (bigChance) pulsePlayer(event.actorId);
          break;
        }
        case "shot_on_target":
        case "shot_off_target": {
          considerBanner("action", tags.includes("big_chance") ? "BIG CHANCE" : "SHOT", 3);
          break;
        }
        case "injury": {
          considerBanner("wild", "INJURY", 2);
          pulsePlayer(event.actorId);
          if (isUser) {
            pauseNotice = `INJURY · ${grimCopy(event.actorName) || "Player"}`;
            autoPauseRequested = true;
          }
          break;
        }
        case "pressure_shift": {
          if (isUser && event.pressureState === "locked_in") {
            considerBanner("action", "LOCKED IN", 3);
          }
          break;
        }
        case "substitution": {
          considerBanner("action", "SUB", 3);
          break;
        }
        case "kick_off": {
          considerBanner("action", event.minute === 0 ? "KICK-OFF" : "SECOND HALF", 2);
          break;
        }
        case "full_time": {
          considerBanner("wild", "FULL TIME", 1);
          break;
        }
        default:
          break;
      }
    }

    for (const callout of freshCallouts) {
      const classId = normalizeClassId(callout.classId, callout.className);
      const meta = classId ? classMeta(classId) : null;
      const baseSubject = subjectFor(callout.playerId, callout.playerName, callout.className);
      const minute = callout.minute;
      switch (callout.kind) {
        case "resolve_virtue": {
          const kind = extractKind(callout.title, "UNBREAKABLE");
          sfx.casinoVirtue();
          consider({
            kind: "virtue",
            tier: 1,
            duration: 2700,
            minute,
            label: "RESOLVE TEST · 100 STRESS",
            title: `VIRTUOUS: ${kind}!`,
            subtitle: grimCopy(callout.subtitle),
            player: { ...baseSubject, resolveState: "virtuous" },
          });
          considerImpact("Resolve Test — Virtuous", 1);
          shouldShake = true;
          considerBanner("wild", "VIRTUE", 1);
          pulsePlayer(callout.playerId);
          break;
        }
        case "resolve_affliction": {
          const kind = extractKind(callout.title, "RECKLESS");
          sfx.casinoAffliction();
          consider({
            kind: "affliction",
            tier: 1,
            duration: 2700,
            minute,
            label: "RESOLVE TEST · 100 STRESS",
            title: `AFFLICTED: ${kind}!`,
            subtitle: grimCopy(callout.subtitle),
            player: { ...baseSubject, resolveState: "afflicted" },
          });
          considerImpact("Resolve Test — Afflicted", 1);
          shouldShake = true;
          considerBanner("wild", "AFFLICTION", 1);
          pulsePlayer(callout.playerId);
          break;
        }
        case "claimed": {
          sfx.casinoClaimed();
          consider({
            kind: "claimed",
            tier: 1,
            duration: 3100,
            minute,
            label: "MORTALITY · CLAIMED",
            title: "CLAIMED BY THE PITCH",
            subtitle: grimCopy(callout.subtitle) || `${grimCopy(callout.playerName) || "A soul"} will not walk off this field`,
            player: {
              ...baseSubject,
              wound: "wounded",
              scars: Math.max(1, baseSubject.scars ?? 0),
            },
            memorial: true,
          });
          considerImpact("Claimed by the Pitch", 1);
          shouldShake = true;
          considerBanner("wild", "CLAIMED", 1);
          pulsePlayer(callout.playerId);
          break;
        }
        case "wound": {
          const isWounded = /death's door|wounded/i.test(`${callout.title} ${callout.subtitle}`);
          if (isWounded) {
            sfx.casinoWounded();
            consider({
              kind: "wounded",
              tier: 1,
              duration: 2500,
              minute,
              label: "MORTALITY · DEATH'S DOOR",
              title: "DEATH'S DOOR (WOUNDED)",
              subtitle: `${grimCopy(callout.playerName) || "A starter"} · one more severe blow claims them`,
              player: { ...baseSubject, wound: "wounded" },
            });
            considerImpact("Death's Door", 1);
            shouldShake = true;
            considerBanner("wild", "DEATH'S DOOR", 1);
          } else {
            considerBanner("action", "BATTERED", 3);
          }
          pulsePlayer(callout.playerId);
          break;
        }
        case "blood_bond": {
          const bonus = bondBonus(callout.bondId ?? "");
          sfx.casinoBondProc();
          consider({
            kind: "bond",
            tier: 2,
            duration: 2100,
            minute,
            label: "BLOOD BOND SWORN",
            title: grimCopy(callout.bondName) || "SWORN BLOOD",
            subtitle: bonus.exact,
            player: baseSubject,
            bondName: callout.bondName,
            bondBonusText: bonus.exact,
          });
          considerBanner("action", grimCopy(callout.bondName) || "BLOOD BOND", 2);
          pulsePlayer(callout.playerId);
          break;
        }
        case "class_proc": {
          sfx.casinoClassProc();
          pulsePlayer(callout.playerId);
          const routineClass = ROUTINE_CLASS_IDS.has(classId ?? "");
          const bigMoment = callout.intensity === "big";
          const signatureClass = SIGNATURE_CLASS_IDS.has(classId ?? "");
          const routineAllowed =
            !routineClass &&
            signatureClass &&
            callout.intensity === "normal" &&
            Date.now() - lastRoutineSplashRef.current > 9000;
          if (bigMoment || routineAllowed) {
            lastRoutineSplashRef.current = Date.now();
            const classTitle = meta?.name.toUpperCase() ?? grimCopy(callout.title) ?? "CLASS PLAY";
            consider({
              kind: "class",
              tier: 2,
              duration: bigMoment ? 2100 : 1750,
              minute,
              label: bigMoment ? "SIGNATURE CLASS PLAY" : "CLASS PLAY",
              title: classTitle,
              subtitle: grimCopy(callout.subtitle),
              player: baseSubject,
              classId,
              className: meta?.name ?? callout.className ?? null,
            });
            if (bigMoment) considerImpact(`${meta?.name ?? "Class"} Play`, 2);
            considerBanner(bigMoment ? "wild" : "action", classTitle, 2);
          }
          break;
        }
        default:
          break;
      }
    }

    if (candidates.length > 0) {
      const best = candidates.reduce<SpotlightCandidate | null>(
        (current, entry) => (!current || entry.tier < current.tier ? entry : current),
        null,
      );
      if (best) pushSpotlight(best);
    }
    if (impactTrigger) triggerImpactSlowMo(impactTrigger);
    if (shouldShake) triggerShake();
    const bestBanner = bannerCandidates.reduce<{
      intensity: "action" | "wild";
      label?: string;
      tier: 1 | 2 | 3;
    } | null>((bestEntry, entry) => {
      if (!bestEntry) return entry;
      if (entry.tier < bestEntry.tier) return entry;
      if (entry.tier > bestEntry.tier) return bestEntry;
      if (entry.intensity === "wild" && bestEntry.intensity !== "wild") return entry;
      return bestEntry;
    }, null);
    if (bestBanner) boostWire(bestBanner.intensity, bestBanner.label, bestBanner.tier);
    if (pauseNotice) {
      setHardPauseNotice(pauseNotice);
    }
    if (autoPauseRequested && !live.paused) {
      void run(() => commands.casinoPauseLiveMatch());
    }
  }, [
    live,
    boostWire,
    pulsePlayer,
    pushSpotlight,
    run,
    triggerImpactSlowMo,
    triggerShake,
  ]);

  const togglePause = useCallback(() => {
    if (!live || live.finished || busy) return;
    if (live.paused && selectedOff !== null) return;
    if (live.paused) {
      setHardPauseNotice(null);
      setTacticalSlow(null);
      clearImpactSlowMo();
      void run(() => commands.casinoResumeLiveMatch());
    } else {
      void run(() => commands.casinoPauseLiveMatch());
    }
  }, [busy, clearImpactSlowMo, live, run, selectedOff]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.code !== "Space" || event.repeat) return;
      const target = event.target as HTMLElement | null;
      const typing =
        target instanceof HTMLInputElement ||
        target instanceof HTMLTextAreaElement ||
        target instanceof HTMLSelectElement ||
        target?.isContentEditable === true;
      if (typing) return;
      event.preventDefault();
      togglePause();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [togglePause]);

  const selectSpeed = (value: Speed) => {
    setSpeed(value);
    setTacticalSlow(null);
    clearImpactSlowMo();
  };

  const toggleAutoSlowMo = () => {
    const next = !autoSlowMo;
    setAutoSlowMo(next);
    autoSlowMoRef.current = next;
    if (!next) {
      setTacticalSlow(null);
      clearImpactSlowMo();
    }
  };

  const resumeFromTactical = () => {
    setTacticalSlow(null);
    clearImpactSlowMo();
  };

  const finishAndGo = useCallback(async () => {
    if (finishingRef.current) return;
    finishingRef.current = true;
    setBusy(true);
    setError(null);
    try {
      const next = await commands.casinoFinishMatch();
      onFinished(next);
    } catch (cause) {
      finishingRef.current = false;
      setError(chaosError(cause));
      setBusy(false);
    }
  }, [onFinished]);

  const simulateToFullTime = async () => {
    if (!live || live.finished || busy) return;
    setBusy(true);
    setError(null);
    try {
      const finished = await commands.casinoInstantResultLiveMatch();
      const callouts = finished.casino?.callouts ?? [];
      const events = finished.events ?? [];
      seenCalloutId.current = callouts.length > 0 ? callouts[callouts.length - 1]!.id : 0;
      seenEventId.current = events.length > 0 ? events[events.length - 1]!.id : 0;
      setSelectedOff(null);
      setLive(finished);
      setTacticalSlow(null);
      clearImpactSlowMo();
      setHardPauseNotice(null);
      setWireBoost({ intensity: "wild", label: "FULL TIME", nonce: Date.now() });
    } catch (cause) {
      setError(chaosError(cause));
    } finally {
      setBusy(false);
    }
  };

  const setLiveTactics = (
    change: Partial<{
      formation: string;
      mentality: string;
      passing: string;
      pressing: string;
      marking: string;
    }>,
  ) => {
    if (!live || live.finished || busy) return;
    const request = {
      formation: change.formation ?? live.userTactics.formation,
      mentality: change.mentality ?? live.userTactics.mentality,
      passing: change.passing ?? live.userTactics.passing,
      pressing: change.pressing ?? live.userTactics.pressing,
      marking: change.marking ?? live.userTactics.marking,
    };
    void run(() => commands.casinoSetLiveTactics(request));
  };

  const selectOff = (playerId: number) => {
    if (!live || live.finished || busy) return;
    if (live.substitutionsLeft === 0) return;
    if (selectedOff === playerId) {
      setSelectedOff(null);
      return;
    }
    setSelectedOff(playerId);
    if (!live.paused) {
      void run(() => commands.casinoPauseLiveMatch());
    }
  };

  const confirmSub = (playerOn: number) => {
    if (!live || selectedOff === null || busy) return;
    void run(() => commands.casinoSubstituteLive({ playerOff: selectedOff, playerOn })).then(
      (next) => {
        if (next) setSelectedOff(null);
      },
    );
  };

  const userTeam = useMemo(
    () => (live ? (live.userSide === "away" ? live.away : live.home) : null),
    [live],
  );
  const opponentTeam = useMemo(
    () => (live ? (live.userSide === "away" ? live.home : live.away) : null),
    [live],
  );
  const overlay = live?.casino ?? null;
  const callouts = overlay?.callouts ?? [];

  const livePitchPlayers = useMemo<TacticalPitchPlayer[]>(() => {
    if (!live || !userTeam) return [];
    const userOnPitch = userTeam.players.filter((player) => player.onPitch && !player.sentOff);
    const slots = getFormationSlots(live.userTactics.formation);
    const used = new Set<number>();
    const result: TacticalPitchPlayer[] = [];
    for (const slot of slots) {
      const candidates = userOnPitch.filter((player) => !used.has(player.id));
      const match =
        candidates.find((player) => (player.slotPosition || player.position) === slot.code) ??
        candidates[0];
      if (!match) continue;
      used.add(match.id);
      const classId = normalizeClassId(match.chaosClass, match.chaosClass);
      const trinketId = trinketIdFromName(match.chaosTrinket);
      result.push({
        id: match.id,
        slotIndex: slot.index,
        name: match.name,
        overall: match.overall ?? 0,
        stamina: match.stamina ?? 0,
        maxStamina: 100,
        naturalPosition: match.position,
        slotPosition: slot.code,
        age: 27,
        nation: "Abyss",
        classId,
        classIcon: classMeta(classId)?.glyph ?? null,
        classLabel: match.chaosClass ?? null,
        isDreg: !classId,
        wound: match.chaosWound ?? "healthy",
        stress: match.chaosStress ?? 0,
        scars: 0,
        resolveState: null,
        trinketId,
        trinketIcon: trinketId ? null : "◈",
        trinketName: match.chaosTrinket ?? null,
        trinketRarity: trinketId ? "rare" : null,
        quirks: [],
        attributes: undefined,
        yellowCards: match.yellowCards,
        sentOff: match.sentOff,
        pulse: pulsingPlayerId === match.id,
      });
    }
    return result;
  }, [live, pulsingPlayerId, userTeam]);

  const userOnPitch = useMemo(
    () => userTeam?.players.filter((player) => player.onPitch) ?? [],
    [userTeam],
  );
  const userBench = useMemo(
    () => userTeam?.players.filter((player) => player.onBench && !player.sentOff) ?? [],
    [userTeam],
  );

  const feedRows = useMemo<FeedRow[]>(() => {
    if (!live) return [];
    const rows: FeedRow[] = [];
    chaosVisibleEvents(live.events ?? []).forEach((event, index) => {
      rows.push({ key: `event-${event.id}`, minute: event.minute, order: index, type: "event", event });
    });
    const allCallouts = [...(live.casino?.callouts ?? [])].reverse();
    let routineCount = 0;
    allCallouts.forEach((callout, index) => {
      const routine =
        callout.kind === "class_proc" &&
        (callout.classId === "flagellant" || callout.intensity === "normal");
      if (routine) {
        routineCount += 1;
        if (routineCount > 16) return;
      }
      rows.push({ key: `callout-${callout.id}`, minute: callout.minute, order: index, type: "callout", callout });
    });
    return rows
      .sort((first, second) => second.minute - first.minute || first.order - second.order)
      .slice(0, 130);
  }, [live]);

  const latestEvent = live && live.events.length > 0 ? live.events[live.events.length - 1] : null;
  const wireLine: OmenLine | null =
    live && latestEvent ? chaosCommentaryFor(latestEvent, live.home, live.away) : null;
  const latestCallout = callouts.length > 0 ? callouts[callouts.length - 1] : null;

  if (loading && !live) {
    return (
      <div className="mx-auto w-full max-w-[1520px] px-3 py-4 lg:px-6">
        <div className="arcade-panel p-5">
          <LoadingBlock label="Lighting the floodlights" />
        </div>
      </div>
    );
  }
  if (!live || !userTeam || !opponentTeam) {
    return (
      <div className="mx-auto w-full max-w-[1520px] px-3 py-4 lg:px-6">
        <div className="arcade-panel p-4">
          <ErrorBlock message={error ?? "The Chaos live match could not start."} />
          <button
            type="button"
            onClick={onBackToHub}
            className="arcade-btn arcade-btn-dark mt-3 h-9 px-3 text-[12px]"
          >
            ← Back to Chaos Hub
          </button>
        </div>
      </div>
    );
  }

  const clockLabel = live.finished
    ? "FT"
    : live.paused && live.minute === 45
      ? "HT"
      : live.paused
        ? "PAUSED"
        : "LIVE";
  const possessionTeam = live.ball.possession === "home" ? live.home : live.away;
  const substitutionsUsed = live.maxSubstitutions - live.substitutionsLeft;

  return (
    <div className="relative mx-auto flex h-full min-h-0 w-full max-w-[1520px] flex-col gap-2.5 overflow-y-auto rounded-md px-3 py-3 sm:px-4 lg:px-6 xl:overflow-hidden">
      {error ? <ErrorBlock message={error} /> : null}

      {/* Zone 1 — Rock-Steady Control Bar */}
      <section className="arcade-panel shrink-0 overflow-hidden">
        <div className="flex h-[52px] items-center gap-2 overflow-hidden border-b-2 border-black bg-[#18161B] px-3">
          <button
            type="button"
            onClick={togglePause}
            disabled={live.finished || busy || (live.paused && selectedOff !== null)}
            className={cn(
              "arcade-btn flex h-8 min-w-[132px] shrink-0 items-center justify-center gap-2 px-3 text-[12px]",
              live.finished
                ? "arcade-btn-dark"
                : live.paused
                  ? "arcade-btn-cyan"
                  : "arcade-btn-gold",
            )}
          >
            {live.finished
              ? "Full time"
              : live.paused && live.minute === 45
                ? "Start 2nd Half"
                : live.paused
                  ? "Resume"
                  : "Pause"}
            <span className="text-[10px] font-bold opacity-75">SPACE</span>
          </button>
          <Segmented
            label="Speed"
            values={(["slow", "normal", "fast", "veryFast"] as const).map((value) => ({
              value,
              label: SPEEDS[value].label,
            }))}
            active={speed}
            onChange={(value) => selectSpeed(value as Speed)}
          />
          <button
            type="button"
            onClick={toggleAutoSlowMo}
            aria-pressed={autoSlowMo}
            className={cn("arcade-toggle shrink-0", autoSlowMo && "arcade-toggle-on")}
            title="Automatically slow the clock for goals, Resolve Tests, Wounds, Claims, red cards, and high-impact Class plays"
          >
            <span className="arcade-toggle-dot" />
            AUTO SLOW-MO {autoSlowMo ? "ON" : "OFF"}
          </button>
          <span className="arcade-chip hidden shrink-0 text-[11px] sm:inline-flex">
            {overlay?.isBoss ? `${grimCopy(overlay.bossTitle) || "DREAD ADVERSARY"}` : "THE OMEN WIRE"}
          </span>
          <div className="ml-auto flex shrink-0 items-center gap-2">
            <SfxControls variant="casino" />
            {live.finished ? (
              <button
                type="button"
                onClick={() => void finishAndGo()}
                disabled={busy}
                className="arcade-btn arcade-btn-gold h-8 shrink-0 px-3 text-[12px]"
              >
                {busy ? "Weighing…" : "Continue to Spoils"}
              </button>
            ) : (
              <button
                type="button"
                onClick={() => void simulateToFullTime()}
                disabled={busy}
                className="arcade-btn arcade-btn-dark h-8 shrink-0 px-3 text-[12px]"
              >
                Simulate to Full Time
              </button>
            )}
          </div>
        </div>
        <div className="flex h-[32px] items-center gap-2 overflow-hidden whitespace-nowrap bg-[#0E0D10] px-3 text-[11px] font-bold uppercase tracking-[0.08em] text-[#6E675F]">
          {hardPauseNotice ? (
            <span className="arcade-chip h-6 shrink-0 border-[#C92A35] text-[11px] text-[#E6DFCE]">
              ⚠ {hardPauseNotice} — MATCH PAUSED
            </span>
          ) : tacticalSlow ? (
            <span className="inline-flex shrink-0 items-center gap-2 text-[#7C8D99]">
              ⏱ TACTICAL SLOW-DOWN · {tacticalSlow.reason}
              <button
                type="button"
                onClick={resumeFromTactical}
                className="arcade-btn arcade-btn-cyan h-7 px-2 text-[11px]"
              >
                Resume {SPEEDS[speed].label}
              </button>
            </span>
          ) : slowMoActive && impactLabel ? (
            <span className="arcade-chip h-6 shrink-0 border-[#7C8D99] text-[11px] text-[#7C8D99]">
              SLOW-MO · {impactLabel}
            </span>
          ) : (
            <span className="min-w-0 truncate">
              {grimCopy(live.leagueName)} · {grimCopy(live.venue)}
              {live.shootoutHome !== null && live.shootoutHome !== undefined
                ? ` · PENALTIES ${live.shootoutHome}–${live.shootoutAway ?? 0}`
                : ""}
              {" · "}SPACE pause · portrait nodes live
            </span>
          )}
        </div>
      </section>

      {/* Zone 2 — The Contained Chaos Stage */}
      <section className="arcade-chaos-frame relative shrink-0 overflow-hidden rounded-md">
        <div
          className={cn(
            "arcade-chaos-stage relative overflow-hidden",
            shaking && "arcade-screen-shake",
          )}
        >
          {spotlight?.kind === "wounded" ? (
            <div key={`flash-${spotlight.key}`} className="chaos-wound-flash pointer-events-none absolute inset-0 z-20" />
          ) : null}

          <div className="relative z-10 grid gap-x-4 gap-y-3 px-4 py-3 lg:grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)_minmax(210px,260px)] lg:items-center">
            <div className="min-w-0">
              <div className="mb-1.5 flex flex-wrap items-center gap-2">
                <span className="arcade-display chaos-serif text-[13px] font-black leading-none text-[#DBA74E]">
                  {overlay
                    ? overlay.isEndless
                      ? `ENDLESS #${Math.max(1, overlay.matchNumber - 15)}`
                      : `MATCH ${overlay.matchNumber} / 15`
                    : "CHAOS LIVE"}
                </span>
                {overlay?.isBoss ? (
                  <span className="chaos-serif inline-flex w-fit rounded border border-[#9E1F28] bg-[#2A0B0E] px-2 py-0.5 text-[10px] font-bold uppercase tracking-[0.05em] text-[#E6DFCE] shadow-[0_2px_0_#000]">
                    ☠ {grimCopy(overlay.bossTitle) || "DREAD ADVERSARY"}
                  </span>
                ) : null}
                <CasinoHearts hearts={overlay?.hearts ?? 0} />
                <span className="inline-flex items-center rounded border border-[#B8873D]/50 bg-[#0B0A0C] px-2 py-0.5 shadow-[0_2px_0_#000]">
                  <CasinoChipAmount value={overlay?.chips ?? 0} className="text-[13px]" />
                </span>
              </div>
              <TeamHeader team={live.home} align="left" possessing={live.ball.possession === "home"} />
            </div>

            <div className="flex min-w-[200px] flex-col items-center gap-1">
              <p className="arcade-display text-4xl font-black leading-none tracking-[0.04em] text-[#E6DFCE]">
                {live.home.score}
                <span className="mx-2 text-[#C92A35]">–</span>
                {live.away.score}
              </p>
              <span className="flex flex-wrap items-center justify-center gap-1.5">
                <span
                  className={cn(
                    "arcade-display inline-flex h-8 items-center gap-2 rounded border-2 px-3 text-[14px] font-black tabnum tracking-[0.04em] shadow-[2px_2px_0_#000]",
                    live.finished || live.paused
                      ? "border-[#B8873D] bg-[#B8873D]/15 text-[#DBA74E]"
                      : "border-[#4C8074] bg-[#4C8074]/15 text-[#B9CFC8]",
                  )}
                >
                  {!live.finished && !live.paused ? (
                    <span className="relative flex h-2 w-2">
                      <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-[#4C8074] opacity-60" />
                      <span className="relative inline-flex h-2 w-2 rounded-full bg-[#7C8D99]" />
                    </span>
                  ) : null}
                  {clockLabel}
                  <span className="text-[12px] font-bold opacity-85">{live.minute}'</span>
                </span>
                {slowMoActive ? <span className="arcade-slowmo-badge">SLOW-MO</span> : null}
              </span>
            </div>

            <div className="min-w-0">
              <div className="mb-1.5 flex items-center justify-end gap-2">
                {overlay?.isBoss && overlay.bossGimmick ? (
                  <span className="hidden max-w-[260px] truncate text-[11px] font-bold text-[#C92A35] xl:inline">
                    ⚠ {grimCopy(overlay.bossGimmick)}
                  </span>
                ) : null}
              </div>
              <TeamHeader team={live.away} align="right" possessing={live.ball.possession === "away"} />
            </div>

            <aside className="flex min-w-0 flex-col gap-1.5">
              <div className="flex flex-wrap items-center gap-1.5">
                <span className="arcade-chip text-[11px]">
                  Resolve <b className="text-[#DBA74E]">{overlay?.resolveTests ?? 0}</b>
                </span>
                <span className="arcade-chip text-[11px]">
                  Virtues <b className="text-[#4C8074]">{overlay?.virtues ?? 0}</b>
                </span>
                <span className="arcade-chip text-[11px]">
                  Afflictions <b className="text-[#C92A35]">{overlay?.afflictions ?? 0}</b>
                </span>
                <span className="arcade-chip text-[11px]">
                  Claimed <b className="text-[#C92A35]">{overlay?.claims ?? 0}</b>
                </span>
              </div>
              <div className="chaos-bond-pitch-strip flex flex-wrap gap-1">
                {(overlay?.bloodBonds ?? []).length === 0 ? (
                  <span className="text-[11px] text-[#6E675F]">
                    No Blood Bonds active — seek adjacent classes or countrymen.
                  </span>
                ) : (
                  (overlay?.bloodBonds ?? []).map((bond) => (
                    <span
                      key={bond.kind}
                      className="inline-flex items-center gap-1 rounded border border-[#4C8074]/55 bg-[#0E1A18] px-1.5 py-0.5 text-[10px] font-bold uppercase tracking-[0.04em] text-[#C6D9D2]"
                      title={`${bond.name}: ${bond.description}`}
                    >
                      ⛓ {bond.name}
                    </span>
                  ))
                )}
              </div>
            </aside>
          </div>

          {/* THE OMEN WIRE commentary banner spanning full width */}
          <div
            key={`${wireBoost.intensity}-${wireBoost.nonce}`}
            className={cn(
              "arcade-chaos-banner relative z-10",
              wireBoost.intensity === "wild"
                ? "arcade-banner-wild"
                : wireBoost.intensity === "action"
                  ? "arcade-banner-action"
                  : "",
            )}
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex min-w-0 flex-wrap items-center gap-2">
                <span className="arcade-display chaos-serif text-[16px] font-black tracking-[0.1em] text-[#DBA74E]">
                  THE OMEN WIRE
                </span>
                <span
                  className="inline-flex max-w-full items-center gap-1.5 rounded border border-[#2D2930] bg-[#0B0A0C] px-2 py-0.5 shadow-[0_2px_0_#000]"
                  title={`${grimCopy(possessionTeam.name)} currently has possession`}
                >
                  <span
                    className="h-2.5 w-2.5 shrink-0 rounded-full border border-white/40"
                    style={{ backgroundColor: possessionTeam.primaryColor }}
                  />
                  <span className="shrink-0 text-[11px] font-bold uppercase tracking-[0.08em] text-[#7C8D99]">
                    IN POSSESSION
                  </span>
                  <span className="truncate text-[13px] font-semibold uppercase text-[#E6DFCE]">
                    {grimCopy(possessionTeam.name)}
                  </span>
                </span>
              </div>
              <div className="flex items-center gap-2">
                {wireBoost.label ? (
                  <span className="arcade-chip arcade-tilt-badge border-[#DBA74E] text-[13px] font-black text-[#DBA74E]">
                    {wireBoost.label}
                  </span>
                ) : null}
                <span className="arcade-display text-[13px] font-black tabnum text-[#A0988A]">
                  {live.paused
                    ? live.minute === 45
                      ? "HALF TIME"
                      : "PAUSED"
                    : `LIVE · ${live.minute}'`}
                </span>
              </div>
            </div>
            <div className="mt-1.5 flex min-w-0 items-start">
              <p className="arcade-chaos-banner-body min-w-0 flex-1">
                {wireLine ? (
                  <>
                    <span
                      className={cn(
                        "arcade-banner-tag mr-2 align-middle",
                        TONE_LABEL[wireLine.tone],
                      )}
                    >
                      {wireLine.label}
                    </span>
                    {wireLine.text}
                  </>
                ) : latestCallout ? (
                  <>
                    <span className="arcade-banner-tag mr-2 align-middle border-[#B8873D] bg-[#B8873D]/15 text-[#DBA74E]">
                      {calloutLabel(latestCallout)}
                    </span>
                    {grimCopy(latestCallout.title)} — {grimCopy(latestCallout.subtitle)}
                  </>
                ) : (
                  "The floodlights hum over the abyss. First whistle is moments away…"
                )}
              </p>
            </div>
          </div>

          {live.shootoutDetail && live.shootoutDetail.kicks.length > 0 ? (
            <div className="relative z-10 border-t border-[#2D2930] bg-[#0B0A0C]/90 px-3 py-2">
              <div className="flex flex-wrap items-center justify-between gap-2 text-[12px]">
                <span className="chaos-serif font-black tracking-[0.1em] text-[#DBA74E]">
                  PENALTY SHOOTOUT · {live.shootoutDetail.homePenalties}–{live.shootoutDetail.awayPenalties}
                </span>
                <span className="text-[11px] text-[#A0988A]">
                  {live.shootoutDetail.winner.toUpperCase()} survive the dark
                  {live.shootoutDetail.suddenDeath ? " · SUDDEN DEATH" : ""}
                </span>
              </div>
              <div className="mt-1.5 grid max-h-[92px] gap-1 overflow-y-auto text-[12px] sm:grid-cols-2">
                {live.shootoutDetail.kicks.map((kick, index) => (
                  <div
                    key={index}
                    className="flex items-center justify-between rounded border border-[#242128] bg-[#111014] px-2 py-1"
                  >
                    <span className="truncate text-[#A0988A]">
                      R{kick.round} · {kick.kickerName} vs {kick.keeperName}
                    </span>
                    <span
                      className={cn(
                        "ml-2 shrink-0 font-bold",
                        kick.outcome === "goal" ? "text-[#DBA74E]" : "text-[#C92A35]",
                      )}
                    >
                      {kick.outcome.toUpperCase()}
                      {kick.perkProc ? ` · ${grimCopy(kick.perkProc)}` : ""}
                    </span>
                  </div>
                ))}
              </div>
            </div>
          ) : null}

          {spotlight ? <SpotlightOverlay spotlight={spotlight} /> : null}
        </div>
      </section>

      {/* Zone 3 — Steady Tactical Command Deck */}
      <div className="grid min-h-0 flex-1 gap-2.5 overflow-y-auto xl:overflow-hidden xl:grid-cols-[minmax(0,1.62fr)_minmax(360px,1fr)]">
        <section className="arcade-panel flex min-h-[420px] flex-col overflow-hidden xl:min-h-0">
          <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-[#2D2930] bg-gradient-to-r from-[#241013] to-[#121013] px-3 py-2 shadow-[0_2px_0_rgba(0,0,0,0.9)]">
            <div className="flex items-center gap-1.5">
              {(
                [
                  ["pitch", "Tactical Pitch"],
                  ["squad", "Squad & Subs"],
                  ["tactics", "Tactics"],
                ] as const
              ).map(([entry, label]) => (
                <button
                  key={entry}
                  type="button"
                  onClick={() => setDeckTab(entry)}
                  className={cn(
                    "arcade-btn h-8 px-3 text-[12px]",
                    deckTab === entry ? "arcade-btn-gold" : "arcade-btn-dark",
                  )}
                >
                  {label}
                </button>
              ))}
            </div>
            <span className="arcade-chip shrink-0 text-[12px]">
              SUBS {substitutionsUsed}/{live.maxSubstitutions} · LEFT {live.substitutionsLeft}
            </span>
          </div>

          {selectedOff !== null ? (
            <div className="flex shrink-0 items-center justify-between gap-2 border-b border-[#2D2930] bg-[#1A1410] px-3 py-1.5 text-[13px] font-bold text-[#DBA74E]">
              <span>Choose a bench player to bring on (match paused)</span>
              <button
                type="button"
                onClick={() => setSelectedOff(null)}
                className="arcade-btn arcade-btn-gold h-7 px-2 text-[11px]"
              >
                Cancel
              </button>
            </div>
          ) : null}

          {deckTab === "pitch" ? (
            <div className="flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto p-2">
              <CasinoTacticalPitch
                formation={live.userTactics.formation}
                players={livePitchPlayers}
                bonds={overlay?.bloodBonds ?? []}
                selectedPlayerId={selectedOff}
                onSelectPlayer={(_slotIndex, playerId) => {
                  if (live.substitutionsLeft > 0 && !live.finished) {
                    selectOff(playerId);
                  }
                }}
                compact
              />
              {selectedOff !== null ? (
                <div className="chaos-sub-bench shrink-0 border border-[#B8873D]/60 bg-[#15110A] p-2">
                  <p className="mb-1 text-[11px] font-bold uppercase tracking-[0.1em] text-[#DBA74E]">
                    Choose a bench player to replace {userOnPitch.find((p) => p.id === selectedOff)?.name ?? "starter"}
                  </p>
                  <div className="grid max-h-[150px] gap-1.5 overflow-y-auto pr-1 sm:grid-cols-2">
                    {userBench.length === 0 ? (
                      <p className="text-[12px] text-faint">The bench is empty.</p>
                    ) : (
                      userBench.map((player) => (
                        <ChaosPlayerCard
                          key={player.id}
                          variant="compact"
                          player={livePlayerToCardPlayer(player)}
                          onClick={() => confirmSub(player.id)}
                          headerRight={
                            <span className="rounded border border-[#0A0806] bg-[#4C8074] px-1.5 py-0.5 text-[10px] font-black text-[#08100E]">
                              BRING ON
                            </span>
                          }
                        />
                      ))
                    )}
                  </div>
                </div>
              ) : (
                <p className="shrink-0 text-[12px] leading-snug text-[#A0988A]">
                  Portrait nodes carry Condition, Stress, Relics and a pulsing crimson ring at
                  Death's Door. Glowing forged lines are active Blood Bonds; click a node to pause and
                  substitute, or switch to Tactics to change shape.
                </p>
              )}
            </div>
          ) : null}

          {deckTab === "squad" ? (
            <div className="grid min-h-0 flex-1 gap-2 overflow-y-auto p-2 md:grid-cols-2">
              <div>
                <p className="chaos-serif mb-1.5 text-[12px] font-black tracking-[0.1em] text-[#7C8D99]">
                  ON PITCH ({userOnPitch.length})
                </p>
                <div className="flex flex-col gap-1.5">
                  {userOnPitch.map((player) => (
                    <ChaosPlayerCard
                      key={player.id}
                      variant="compact"
                      player={livePlayerToCardPlayer(player)}
                      selected={selectedOff === player.id}
                      onClick={
                        live.substitutionsLeft > 0 && !live.finished
                          ? () => selectOff(player.id)
                          : undefined
                      }
                      headerRight={
                        selectedOff === player.id ? (
                          <span className="rounded border border-[#0A0806] bg-[#B8873D] px-1.5 py-0.5 text-[10px] font-black text-[#100D08]">
                            OFF?
                          </span>
                        ) : undefined
                      }
                    />
                  ))}
                </div>
              </div>
              <div>
                <p className="chaos-serif mb-1.5 text-[12px] font-black tracking-[0.1em] text-[#C92A35]">
                  BENCH ({userBench.length})
                </p>
                <div className="flex flex-col gap-1.5">
                  {userBench.map((player) => (
                    <ChaosPlayerCard
                      key={player.id}
                      variant="compact"
                      player={livePlayerToCardPlayer(player)}
                      onClick={selectedOff !== null && !live.finished ? () => confirmSub(player.id) : undefined}
                      headerRight={
                        selectedOff !== null ? (
                          <span className="rounded border border-[#0A0806] bg-[#4C8074] px-1.5 py-0.5 text-[10px] font-black text-[#08100E]">
                            ON
                          </span>
                        ) : undefined
                      }
                    />
                  ))}
                </div>
              </div>
            </div>
          ) : null}

          {deckTab === "tactics" ? (
            <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-3">
              <TacticGroup
                label="Formation"
                value={live.userTactics.formation}
                options={FORMATIONS.map((value) => ({ value, label: value }))}
                disabled={live.finished || busy}
                onChange={(value) => setLiveTactics({ formation: value })}
              />
              <TacticGroup
                label="Mentality"
                value={live.userTactics.mentality}
                options={MENTALITIES}
                disabled={live.finished || busy}
                onChange={(value) => setLiveTactics({ mentality: value })}
              />
              <TacticGroup
                label="Passing"
                value={live.userTactics.passing}
                options={PASSING}
                disabled={live.finished || busy}
                onChange={(value) => setLiveTactics({ passing: value })}
              />
              <TacticGroup
                label="Pressing"
                value={live.userTactics.pressing}
                options={PRESSING}
                disabled={live.finished || busy}
                onChange={(value) => setLiveTactics({ pressing: value })}
              />
              <TacticGroup
                label="Marking"
                value={live.userTactics.marking}
                options={MARKING}
                disabled={live.finished || busy}
                onChange={(value) => setLiveTactics({ marking: value })}
              />
              <div className="arcade-subpanel border-[#B8873D]/45 px-3 py-2 text-[13px] font-medium leading-snug text-[#A0988A]">
                Tactics apply from the next minute. The clock pauses automatically at half-time and
                on major mortality moments. Tap a pitch node or squad row to select that starter for
                a substitution.
              </div>
              <div className="min-w-0">
                <div className="arcade-panel-strip arcade-panel-strip-cyan">
                  <span>ACTIVE BLOOD BONDS · {overlay?.bloodBonds.length ?? 0}</span>
                  <span className="text-[11px]">NAMED MATCH BONUSES</span>
                </div>
                <div className="mt-1.5 flex flex-col gap-1.5">
                  {(overlay?.bloodBonds ?? []).length === 0 ? (
                    <p className="text-[12px] text-faint">No bonds currently sworn in this XI.</p>
                  ) : (
                    (overlay?.bloodBonds ?? []).map((bond) => {
                      const bonus = bondBonus(bond.kind);
                      return (
                        <div
                          key={bond.kind}
                          className="rounded border border-[#4C8074]/55 bg-[#0E1A18] px-2.5 py-1.5"
                        >
                          <p className="text-[12px] font-bold text-[#C6D9D2]">
                            {bond.name}{" "}
                            <span className="ml-1 text-[11px] font-semibold text-[#DBA74E]">
                              · {bonus.exact}
                            </span>
                          </p>
                          <p className="text-[11px] text-[#A0988A]">{grimCopy(bond.description)}</p>
                        </div>
                      );
                    })
                  )}
                </div>
              </div>
            </div>
          ) : null}
        </section>

        <aside className="flex min-h-[360px] flex-col gap-2 xl:min-h-0">
          <div className="arcade-panel shrink-0 p-2.5">
            <div className="arcade-panel-strip arcade-panel-strip-cyan">
              <span>MATCH STATS</span>
              <span className="text-[11px]">LIVE DATA</span>
            </div>
            <MiniStats live={live} />
          </div>
          <div className="arcade-panel flex min-h-0 flex-1 flex-col overflow-hidden">
            <div className="arcade-panel-strip arcade-panel-strip-magenta arcade-panel-strip-flush shrink-0">
              <span>OMEN FEED</span>
              <span className="text-[11px]">{feedRows.length} MOMENTS</span>
            </div>
            <div className="min-h-0 flex-1 overflow-y-auto">
              {feedRows.length === 0 ? (
                <div className="flex h-full min-h-32 items-center justify-center px-4 text-center text-[13px] text-faint">
                  THE ABYSS IS LISTENING…
                </div>
              ) : (
                feedRows.map((row) =>
                  row.type === "event" ? (
                    <FeedEventRow key={row.key} event={row.event} live={live} />
                  ) : (
                    <FeedCalloutRow key={row.key} callout={row.callout} />
                  ),
                )
              )}
            </div>
          </div>
        </aside>
      </div>
    </div>
  );
}

function SpotlightOverlay({ spotlight }: { spotlight: Spotlight }) {
  const virtuous = spotlight.kind === "virtue";
  const afflicted = spotlight.kind === "affliction";
  const claimed = spotlight.kind === "claimed";
  const wounded = spotlight.kind === "wounded";
  return (
    <div
      className={cn(
        "chaos-spotlight pointer-events-none absolute inset-0 z-40 flex items-center justify-center overflow-hidden p-2",
        `chaos-spotlight-${spotlight.kind}`,
      )}
    >
      {virtuous ? <div className="chaos-spotlight-virtue-rays pointer-events-none absolute inset-0" /> : null}
      {afflicted ? <div className="chaos-spotlight-affliction-vignette pointer-events-none absolute inset-0" /> : null}
      {wounded ? <div className="chaos-spotlight-wound-vignette pointer-events-none absolute inset-0" /> : null}
      {claimed ? <div className="chaos-spotlight-claimed-vignette pointer-events-none absolute inset-0" /> : null}
      <div
        key={spotlight.key}
        className={cn(
          "chaos-spotlight-card relative flex max-w-[min(760px,95%)] items-center gap-3 border-2 px-4 py-2.5",
          claimed
            ? "border-[#C92A35] bg-[#0B0607]/96"
            : wounded
              ? "border-[#C92A35] bg-[#1B0609]/95"
              : virtuous
                ? "border-[#DBA74E] bg-[#1B1409]/94"
                : afflicted
                  ? "border-[#71428F] bg-[#100A16]/95"
                  : spotlight.kind === "goal"
                    ? "border-[#B8873D] bg-[#120D09]/95"
                    : spotlight.kind === "class"
                      ? "border-[#B8873D] bg-[#111015]/95"
                      : "border-[#2D2930] bg-[#0D0C0F]/96",
        )}
      >
        <span className="relative block h-[112px] w-[96px] shrink-0 overflow-hidden border-2 border-[#0A0806] bg-black shadow-[0_4px_0_rgba(0,0,0,0.92)]">
          <ChaosPortrait
            subject={spotlight.player}
            memorial={spotlight.memorial}
            className="h-full w-full"
          />
          {wounded ? (
            <span className="chaos-wounded-ring pointer-events-none absolute inset-0 border-2 border-[#C92A35]" />
          ) : null}
          {spotlight.kind === "goal" || spotlight.kind === "conceded" ? (
            <span className="absolute bottom-1 right-1 inline-flex h-6 w-6 items-center justify-center rounded-full border border-[#B8873D] bg-[#17120A] text-[#DBA74E]">
              <SkullGlyph size={14} />
            </span>
          ) : null}
        </span>
        <div className="min-w-0 flex-1">
          <p className="chaos-serif text-[11px] font-black uppercase tracking-[0.2em] text-[#DBA74E]">
            {spotlight.label} · {spotlight.minute}'
          </p>
          <p
            className={cn(
              "arcade-callout-title chaos-serif mt-0.5 text-[clamp(22px,3.2vw,36px)] font-black leading-[1.02] tracking-[0.03em]",
              claimed || wounded
                ? "text-[#F4D8D0]"
                : virtuous
                  ? "text-[#F1D08D]"
                  : afflicted
                    ? "text-[#D4BEE6]"
                    : "text-[#E6DFCE]",
            )}
          >
            {spotlight.title}
          </p>
          <p className="mt-1 text-[13px] font-semibold leading-snug text-[#E6DFCE]">
            {spotlight.subtitle}
          </p>
          <div className="mt-1.5 flex flex-wrap items-center gap-2">
            {spotlight.classId || spotlight.className ? (
              <span className="chaos-class-crest inline-flex items-center gap-1 border border-[#B8873D]/55 bg-[#0B0A0C] px-2 py-0.5 text-[11px] font-bold uppercase tracking-[0.08em] text-[#DBA74E]">
                <ChaosClassCrest
                  classId={spotlight.classId ?? spotlight.className}
                  size={15}
                />
                {spotlight.className ?? classMeta(spotlight.classId)?.name ?? "Class"}
              </span>
            ) : null}
            {spotlight.bondName ? (
              <span className="inline-flex items-center gap-1 border border-[#4C8074]/60 bg-[#0E1A18] px-2 py-0.5 text-[11px] font-bold uppercase tracking-[0.06em] text-[#C6D9D2]">
                ⛓ {spotlight.bondName}
                {spotlight.bondBonusText ? ` · ${spotlight.bondBonusText}` : ""}
              </span>
            ) : null}
            {spotlight.score ? (
              <span className="inline-flex items-center border border-[#B8873D]/60 bg-[#0B0A0C] px-2 py-0.5 text-[13px] font-black tabnum text-[#DBA74E]">
                {spotlight.score}
              </span>
            ) : null}
          </div>
        </div>
      </div>
    </div>
  );
}

function TeamHeader({
  team,
  align,
  possessing,
}: {
  team: LiveMatch["home"];
  align: "left" | "right";
  possessing: boolean;
}) {
  return (
    <div className={cn("min-w-0", align === "left" ? "text-left" : "text-right")}>
      <p
        className={cn(
          "arcade-display chaos-serif truncate text-[18px] font-black leading-tight",
          team.isUser ? "text-[#DBA74E]" : "text-[#7C8D99]",
        )}
      >
        {grimCopy(team.name)}
      </p>
      <div
        className={cn(
          "mt-0.5 flex flex-wrap items-center gap-1.5",
          align === "right" && "justify-end",
        )}
      >
        <p className="text-[11px] font-black uppercase tracking-[0.12em] text-[#6E675F]">
          {team.isUser ? "YOUR XI" : "OPPOSITION"}
        </p>
        {possessing ? (
          <span className="inline-flex items-center gap-1 rounded border border-[#B8873D]/70 bg-[#2D2110] px-1.5 py-0.5 text-[10px] font-bold uppercase tracking-[0.05em] text-[#DBA74E] shadow-[0_1px_0_#000]">
            <span className="h-1.5 w-1.5 rounded-full bg-[#DBA74E]" />
            IN POSSESSION
          </span>
        ) : null}
      </div>
    </div>
  );
}

function Segmented({
  label,
  values,
  active,
  onChange,
}: {
  label: string;
  values: Array<{ value: string; label: string }>;
  active: string;
  onChange: (value: string) => void;
}) {
  return (
    <div className="flex items-center gap-1.5">
      <span className="arcade-display text-[11px] font-black uppercase tracking-[0.08em] text-[#6E675F]">
        {label}
      </span>
      <div className="flex items-center">
        {values.map((entry) => (
          <button
            key={entry.value}
            type="button"
            onClick={() => onChange(entry.value)}
            className={cn(
              "-ml-px h-8 border px-2.5 text-[11px] font-black uppercase tracking-[0.03em] first:ml-0",
              active === entry.value ? "segmented-active relative z-10" : "segmented",
            )}
          >
            {entry.label}
          </button>
        ))}
      </div>
    </div>
  );
}

function TacticGroup({
  label,
  value,
  options,
  disabled,
  onChange,
}: {
  label: string;
  value: string;
  options: Array<{ value: string; label: string }>;
  disabled: boolean;
  onChange: (value: string) => void;
}) {
  return (
    <div className={cn("flex flex-col gap-1.5", disabled && "opacity-60")}>
      <span className="arcade-display text-[11px] font-black uppercase tracking-[0.08em] text-[#6E675F]">
        {label}
      </span>
      <div className="flex flex-wrap gap-1.5">
        {options.map((option) => (
          <button
            key={option.value}
            type="button"
            disabled={disabled}
            onClick={() => onChange(option.value)}
            className={cn("arcade-pill", value === option.value && "arcade-pill-active")}
          >
            {option.label}
          </button>
        ))}
      </div>
    </div>
  );
}

function MiniStats({ live }: { live: LiveMatch }) {
  const rows: Array<{ label: string; home: number | string; away: number | string }> = [
    {
      label: "Possession",
      home: `${(live.stats.possessionHome ?? 50).toFixed(0)}%`,
      away: `${(live.stats.possessionAway ?? 50).toFixed(0)}%`,
    },
    { label: "Shots", home: live.stats.home.shots, away: live.stats.away.shots },
    {
      label: "On target",
      home: live.stats.home.shotsOnTarget,
      away: live.stats.away.shotsOnTarget,
    },
    { label: "Saves", home: live.stats.home.saves, away: live.stats.away.saves },
    { label: "Fouls", home: live.stats.home.fouls, away: live.stats.away.fouls },
    {
      label: "Cards",
      home: `${live.stats.home.yellowCards}Y ${live.stats.home.redCards}R`,
      away: `${live.stats.away.yellowCards}Y ${live.stats.away.redCards}R`,
    },
  ];
  return (
    <div className="mt-1.5 flex flex-col gap-1.5">
      {rows.map((row) => (
        <div key={row.label} className="flex items-center justify-between gap-2 text-[13px]">
          <span className="w-16 text-left font-black tabnum text-paper">{row.home}</span>
          <span className="text-[11px] font-bold uppercase tracking-[0.08em] text-[#A0988A]">
            {row.label}
          </span>
          <span className="w-16 text-right font-black tabnum text-paper">{row.away}</span>
        </div>
      ))}
    </div>
  );
}

function FeedEventRow({ event, live }: { event: LiveEvent; live: LiveMatch }) {
  const line = chaosCommentaryFor(event, live.home, live.away);
  return (
    <div
      className={cn(
        "flex items-start gap-2 border-b border-[#2D2930]/70 px-2.5 py-1.5 text-[13px] leading-snug",
        line.tone === "goal" && "bg-[#9E1F28]/12",
      )}
    >
      <span className="w-7 shrink-0 pt-px text-right text-[11px] font-bold tabnum text-[#A0988A]">
        {event.minute}'
      </span>
      <span className={cn("mt-[6px] h-2 w-2 shrink-0 rounded-sm", TONE_DOT[line.tone])} />
      <span
        className={cn(
          "arcade-banner-tag mt-px inline-flex h-[22px] min-w-[58px] shrink-0 items-center justify-center px-1.5 text-[10px]",
          TONE_LABEL[line.tone],
        )}
      >
        {line.label}
      </span>
      <span className={cn("min-w-0 text-paper", line.tone === "goal" && "font-bold")}>
        {line.text}
      </span>
    </div>
  );
}

function FeedCalloutRow({ callout }: { callout: CasinoCallout }) {
  const classId = normalizeClassId(callout.classId, callout.className);
  const routine =
    callout.kind === "class_proc" &&
    (callout.classId === "flagellant" || callout.intensity === "normal");
  return (
    <div
      className={cn(
        "flex items-start gap-2 border-b border-[#2D2930]/70 px-2.5 py-1.5 text-[13px] leading-snug",
        routine && "chaos-feed-routine opacity-80",
      )}
    >
      <span className="w-7 shrink-0 pt-px text-right text-[11px] font-bold tabnum text-[#A0988A]">
        {callout.minute}'
      </span>
      <span className="mt-[3px] flex h-5 w-5 shrink-0 items-center justify-center text-[#DBA74E]">
        {callout.kind === "blood_bond" ? (
          <span className="h-2 w-2 rounded-full bg-[#4C8074]" />
        ) : callout.kind === "class_proc" && classId ? (
          <ChaosClassCrest classId={classId} size={14} />
        ) : callout.kind === "claimed" || callout.kind === "wound" ? (
          <SkullGlyph size={14} className="text-[#C92A35]" />
        ) : (
          <span className="h-2 w-2 rounded-full bg-[#71428F]" />
        )}
      </span>
      <span
        className={cn(
          "mt-px inline-flex h-[22px] min-w-[64px] shrink-0 items-center justify-center border px-1.5 text-[10px] font-bold uppercase tracking-[0.05em]",
          calloutToneClass(callout.kind),
        )}
      >
        {calloutLabel(callout)}
      </span>
      <span className="min-w-0 text-paper">
        <span className={routine ? "font-medium text-[#C6D0D5]" : "font-bold"}>
          {grimCopy(callout.title)}
        </span>
        <span className="block text-[12px] text-[#A0988A]">{grimCopy(callout.subtitle)}</span>
        {callout.playerName ? (
          <span className="block text-[11px] text-[#6E675F]">
            {grimCopy(callout.playerName)}
            {callout.className ? ` · ${grimCopy(callout.className)}` : ""}
            {callout.bondName ? ` · ${grimCopy(callout.bondName)}` : ""}
            {callout.stressDelta !== 0
              ? ` · ${callout.stressDelta > 0 ? "+" : ""}${callout.stressDelta} Stress`
              : ""}
          </span>
        ) : null}
      </span>
    </div>
  );
}

