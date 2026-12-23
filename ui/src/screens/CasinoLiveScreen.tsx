import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";

import { sfx } from "../audio/sfx";
import { commands } from "../bindings";
import { CasinoChipAmount, CasinoHearts, PerkBadge } from "../components/CasinoBits";
import { CasinoShootoutStage } from "../components/CasinoShootoutStage";
import {
  CasinoTacticalPitch,
  getFormationSlots,
  type TacticalPitchPlayer,
} from "../components/CasinoTacticalPitch";
import { SfxControls } from "../components/SfxControls";
import { ErrorBlock, LoadingBlock } from "../components/ui";
import {
  calloutKindBadge,
  calloutKindKey,
  casinoCommentaryFor,
  casinoVisibleEvents,
  type CasinoCommentaryTone,
} from "../lib/casinoCommentary";
import type {
  CasinoPerkBadge,
  CasinoRunView,
  LiveEvent,
  LiveMatch,
  LivePlayer,
  LiveTeam,
} from "../lib/models";
import { cn } from "../lib/format";
import { chaosError, chaosGlyph, grimCopy } from "../casino/chaosTheme";

type Speed = "slow" | "normal" | "fast" | "veryFast";
type TouchlineTab = "team" | "tactics";

const SPEEDS: Record<Speed, { label: string; interval: number; minutes: number }> = {
  slow: { label: "Slow", interval: 1200, minutes: 1 },
  normal: { label: "Normal", interval: 550, minutes: 1 },
  fast: { label: "Fast", interval: 220, minutes: 1 },
  veryFast: { label: "Very Fast", interval: 80, minutes: 1 },
};

const FORMATIONS = ["4-4-2", "4-3-3", "3-5-2", "4-2-3-1"] as const;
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

/** Multiplier tiers x2 -> x4 -> x8 -> x16 -> x32. */
function comboRank(combo: number): number {
  return combo >= 32 ? 4 : combo >= 16 ? 3 : combo >= 8 ? 2 : combo >= 4 ? 1 : combo >= 2 ? 0 : -1;
}

const TONE_DOT: Record<CasinoCommentaryTone, string> = {
  goal: "bg-[#DBA74E]",
  chance: "bg-[#7C8D99]",
  save: "bg-[#4C8074]",
  card: "bg-[#C92A35]",
  sub: "bg-[#6E675F]",
  whistle: "bg-[#E6DFCE]",
  info: "bg-[#6E675F]",
  chaos: "bg-[#9A63BD]",
};

const TONE_LABEL: Record<CasinoCommentaryTone, string> = {
  goal: "border-[#B8873D] bg-[#B8873D]/20 text-[#DBA74E]",
  chance: "border-[#7C8D99] bg-[#7C8D99]/18 text-[#B9C6CC]",
  save: "border-[#4C8074] bg-[#4C8074]/20 text-[#C6D9D2]",
  card: "border-[#C92A35] bg-[#9E1F28]/25 text-[#E6DFCE]",
  sub: "border-[#2D2930] bg-[#18161B] text-[#A0988A]",
  whistle: "border-[#4D4550] bg-[#1B191D] text-[#E6DFCE]",
  info: "border-[#2D2930] bg-[#18161B] text-[#6E675F]",
  chaos: "border-[#71428F] bg-[#71428F]/20 text-[#C9B5D8]",
};

type ChipPopup = { key: number; amount: number };

type PriorityTier = 1 | 2 | 3;

type ArcadeSplash = {
  key: number;
  badge: string;
  title: string;
  subtitle: string;
  chipsDelta?: number;
  minute?: number;
  intensity: "big" | "jackpot";
};

type BannerBoost = {
  intensity: "routine" | "action" | "wild";
  label?: string;
  nonce: number;
};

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
  const [speed, setSpeed] = useState<Speed>("normal");
  const [autoSlowMo, setAutoSlowMo] = useState(true);
  const [tab, setTab] = useState<TouchlineTab>("team");
  const [selectedOff, setSelectedOff] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [impactHold, setImpactHold] = useState(false);
  const [impactSlow, setImpactSlow] = useState(false);
  const [impactLabel, setImpactLabel] = useState<string | null>(null);
  const [tacticalSlow, setTacticalSlow] = useState<{ reason: string } | null>(null);
  const [hardPauseNotice, setHardPauseNotice] = useState<string | null>(null);
  const [splash, setSplash] = useState<ArcadeSplash | null>(null);
  const [flashingPerkId, setFlashingPerkId] = useState<string | null>(null);
  const [hoveredPerk, setHoveredPerk] = useState<CasinoPerkBadge | null>(null);
  const [comboPulse, setComboPulse] = useState(0);
  const [chipPopups, setChipPopups] = useState<ChipPopup[]>([]);
  const [chipsPulse, setChipsPulse] = useState(0);
  const [bannerBoost, setBannerBoost] = useState<BannerBoost>({
    intensity: "routine",
    nonce: 0,
  });
  const [shaking, setShaking] = useState(false);

  const advancing = useRef(false);
  const finishingRef = useRef(false);
  const autoSlowMoRef = useRef(true);
  const seenCalloutId = useRef(0);
  const seenEventId = useRef(-1);
  const sfxSeenEventIdRef = useRef<number | null>(null);
  const sfxSeenFixtureRef = useRef<number | null>(null);
  const sfxHalfTimeRef = useRef(false);
  const staminaWarned = useRef(false);
  const lateTension = useRef(false);
  const previousCombo = useRef(1);
  const previousLiveChips = useRef(0);
  const popupKey = useRef(0);
  const splashKey = useRef(0);
  const requestSeq = useRef(0);
  const appliedSeq = useRef(0);
  const splashTimer = useRef<number | null>(null);
  const perkTimer = useRef<number | null>(null);
  const impactHoldTimer = useRef<number | null>(null);
  const impactSlowTimer = useRef<number | null>(null);
  const bannerTimer = useRef<number | null>(null);
  const shakeTimer = useRef<number | null>(null);
  const priorityGuard = useRef<{ tier: PriorityTier; until: number }>({
    tier: 3,
    until: 0,
  });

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
          setError(chaosError(cause));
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

  const triggerImpactSlowMo = useCallback(
    (label: string) => {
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
        }, 2000);
      }, 900);
    },
    [],
  );

  const triggerTacticalSlow = useCallback((reason: string) => {
    if (!autoSlowMoRef.current) return;
    setTacticalSlow({ reason });
  }, []);

  const boostBanner = useCallback(
    (intensity: "routine" | "action" | "wild", label: string | undefined, tier: PriorityTier) => {
      if (intensity === "routine") return;
      const now = Date.now();
      const guard = priorityGuard.current;
      if (now < guard.until && tier > guard.tier) return;
      const duration = tier === 1 ? 2200 : tier === 2 ? 1500 : 950;
      priorityGuard.current = { tier, until: now + duration };
      setBannerBoost((current) => ({
        intensity,
        label,
        nonce: current.nonce + 1,
      }));
      if (bannerTimer.current !== null) window.clearTimeout(bannerTimer.current);
      bannerTimer.current = window.setTimeout(
        () =>
          setBannerBoost((current) => ({
            intensity: "routine",
            label: undefined,
            nonce: current.nonce,
          })),
        duration,
      );
    },
    [],
  );

  const triggerShake = useCallback(() => {
    setShaking(false);
    window.requestAnimationFrame(() => setShaking(true));
    if (shakeTimer.current !== null) window.clearTimeout(shakeTimer.current);
    shakeTimer.current = window.setTimeout(() => setShaking(false), 520);
  }, []);

  const pushSplash = useCallback(
    (candidate: Omit<ArcadeSplash, "key">, tier: PriorityTier) => {
      const now = Date.now();
      const guard = priorityGuard.current;
      if (now < guard.until && tier > guard.tier) return;
      const duration = tier === 1 ? 2200 : tier === 2 ? 1600 : 1250;
      priorityGuard.current = { tier, until: now + duration };
      splashKey.current += 1;
      setSplash({ ...candidate, key: splashKey.current });
      if (splashTimer.current !== null) window.clearTimeout(splashTimer.current);
      splashTimer.current = window.setTimeout(() => setSplash(null), duration);
    },
    [],
  );

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    seenCalloutId.current = 0;
    seenEventId.current = -1;
    sfxSeenEventIdRef.current = null;
    sfxSeenFixtureRef.current = null;
    sfxHalfTimeRef.current = false;
    staminaWarned.current = false;
    lateTension.current = false;
    previousCombo.current = 1;
    previousLiveChips.current = 0;
    finishingRef.current = false;
    requestSeq.current = 0;
    appliedSeq.current = 0;
    setImpactHold(false);
    setImpactSlow(false);
    setImpactLabel(null);
    setTacticalSlow(null);
    setHardPauseNotice(null);
    setSplash(null);
    setBannerBoost({ intensity: "routine", nonce: 0 });
    setShaking(false);
    priorityGuard.current = { tier: 3, until: 0 };
    void commands
      .casinoStartLiveMatch()
      .then((next) => {
        if (cancelled) return;
        setLive(next);
        const callouts = next.casino?.callouts ?? [];
        seenCalloutId.current = callouts.length > 0 ? callouts[callouts.length - 1].id : 0;
        const events = next.events ?? [];
        seenEventId.current = events.length > 0 ? events[events.length - 1].id : -1;
        previousCombo.current = next.casino?.combo ?? 1;
        previousLiveChips.current = next.casino?.chipsEarnedLive ?? 0;
      })
      .catch((cause: unknown) => {
        if (!cancelled) setError(chaosError(cause));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
      for (const timer of [
        splashTimer.current,
        perkTimer.current,
        impactHoldTimer.current,
        impactSlowTimer.current,
        bannerTimer.current,
        shakeTimer.current,
      ]) {
        if (timer !== null) window.clearTimeout(timer);
      }
    };
  }, []);

  useEffect(() => {
    autoSlowMoRef.current = autoSlowMo;
    if (!autoSlowMo) {
      setTacticalSlow(null);
      clearImpactSlowMo();
    }
  }, [autoSlowMo, clearImpactSlowMo]);

  const effectiveSpeed: Speed = tacticalSlow ? "slow" : impactSlow ? "slow" : speed;

  // Clock loop. Never overlaps; paused/finished/impact-hold leaves no interval alive.
  useEffect(() => {
    if (!live || live.paused || live.finished || impactHold) return;
    const config = SPEEDS[effectiveSpeed];
    const timer = window.setInterval(() => {
      if (advancing.current) return;
      advancing.current = true;
      void run(() => commands.casinoStepLiveMatch(config.minutes)).finally(() => {
        advancing.current = false;
      });
    }, config.interval);
    return () => window.clearInterval(timer);
  }, [live?.paused, live?.finished, live !== null, impactHold, effectiveSpeed, run]);

  // Combined event + callout + automatic slow-mo/tactical reaction engine.
  useEffect(() => {
    if (!live) return;
    const events = live.events ?? [];
    const callouts = live.casino?.callouts ?? [];
    const freshEvents = events.filter((event) => event.id > seenEventId.current);
    const freshCallouts = callouts.filter((callout) => callout.id > seenCalloutId.current);
    if (freshEvents.length > 0) {
      seenEventId.current = freshEvents[freshEvents.length - 1].id;
    }
    if (freshCallouts.length > 0) {
      seenCalloutId.current = freshCallouts[freshCallouts.length - 1].id;
    }

    const splashCandidates: Array<{
      candidate: Omit<ArcadeSplash, "key">;
      tier: PriorityTier;
    }> = [];
    const considerSplash = (
      candidate: Omit<ArcadeSplash, "key">,
      tier: PriorityTier,
    ) => {
      splashCandidates.push({ candidate, tier });
    };
    let impactTrigger: string | null = null;
    let impactTier: PriorityTier | null = null;
    const considerImpact = (label: string, tier: PriorityTier) => {
      if (!impactTrigger || tier < (impactTier ?? 3)) {
        impactTrigger = label;
        impactTier = tier;
      }
    };
    let shouldShake = false;
    let tacticalReason: string | null = null;
    let pauseNotice: string | null = null;
    let autoPauseRequested = false;
    const bannerCandidates: Array<{
      intensity: "action" | "wild";
      label?: string;
      tier: PriorityTier;
    }> = [];
    const considerBanner = (
      intensity: "action" | "wild",
      label: string | undefined,
      tier: PriorityTier,
    ) => {
      bannerCandidates.push({ intensity, label, tier });
    };
    const userSide = live.userSide;
    const userTeam = userSide === "home" ? live.home : live.away;

    for (const event of freshEvents) {
      const isUser = event.side === userSide;
      const tags = event.tags ?? [];
      const xg = event.xg ?? 0;
      const bigChance = tags.includes("big_chance") || xg >= 0.16;
      switch (event.kind) {
        case "goal": {
          const isConceded = event.side !== null && event.side !== undefined && !isUser;
          const title = isConceded ? "CONCEDED!" : "GOAL!!!";
          considerSplash(
            {
              badge: isConceded ? "CONCEDED" : "GOAL",
              title,
              subtitle: `${event.actorName ?? "Scorer"} · ${event.scoreHome ?? 0}–${event.scoreAway ?? 0}`,
              minute: event.minute,
              intensity: isConceded ? "big" : "jackpot",
            },
            1,
          );
          considerImpact(title, 1);
          shouldShake = true;
          considerBanner("wild", isConceded ? "CONCEDED" : "GOAL!", 1);
          if (isConceded) tacticalReason = tacticalReason ?? "Goal Conceded";
          break;
        }
        case "woodwork": {
          considerBanner("wild", "WOODWORK!", 3);
          shouldShake = true;
          break;
        }
        case "save": {
          considerBanner(
            bigChance ? "wild" : "action",
            bigChance ? "BIG SAVE!" : "SAVE",
            3,
          );
          break;
        }
        case "shot_on_target":
        case "shot_off_target": {
          considerBanner(
            "action",
            tags.includes("big_chance") ? "BIG CHANCE!" : "SHOT",
            3,
          );
          break;
        }
        case "yellow_card": {
          considerBanner(isUser ? "wild" : "action", "YELLOW CARD", 3);
          if (isUser) tacticalReason = tacticalReason ?? "Card Given";
          break;
        }
        case "red_card": {
          considerBanner("wild", "RED CARD", 3);
          if (isUser) {
            pauseNotice = `RED CARD · ${event.actorName ?? "Player"}`;
            shouldShake = true;
            autoPauseRequested = true;
          }
          break;
        }
        case "injury": {
          if (isUser) {
            pauseNotice = `INJURY · ${event.actorName ?? "Player"}`;
            considerBanner("wild", "INJURY", 3);
            autoPauseRequested = true;
          }
          break;
        }
        case "substitution": {
          considerBanner("action", "SUB", 3);
          break;
        }
        case "full_time": {
          considerBanner("wild", "FULL TIME", 3);
          break;
        }
        case "pressure_shift": {
          if (isUser && event.pressureState === "locked_in") {
            considerBanner("action", "LOCKED IN", 3);
          }
          break;
        }
        case "kick_off": {
          considerBanner("action", "KICK-OFF", 3);
          break;
        }
        default:
          break;
      }
    }

    for (const callout of freshCallouts) {
      if (callout.chipsDelta > 0) {
        sfx.casinoChipTick();
        popupKey.current += 1;
        const key = popupKey.current;
        setChipPopups((current) => [
          ...current.slice(-7),
          { key, amount: callout.chipsDelta },
        ]);
        window.setTimeout(() => {
          setChipPopups((current) => current.filter((entry) => entry.key !== key));
        }, 1350);
      }
      if (callout.perkId) {
        setFlashingPerkId(callout.perkId);
        if (perkTimer.current !== null) window.clearTimeout(perkTimer.current);
        perkTimer.current = window.setTimeout(() => setFlashingPerkId(null), 860);
      }
      const kind = calloutKindKey(callout.kind);
      if (kind === "doublegoal") sfx.casinoDoubleGoal();
      else if (kind === "bribedref") sfx.casinoBribedRef();
      else if (kind === "fevertriggered") sfx.casinoFever();
      const isBig = callout.intensity === "big" || callout.intensity === "jackpot";
      const tierOneSpecial = ["doublegoal", "woodworkmiracle", "bribedref"].includes(kind);
      const impactSpecial = [
        "doublegoal",
        "woodworkmiracle",
        "bribedref",
        "fevertriggered",
        "critgoal",
      ].includes(kind);
      let calloutTier: PriorityTier = 3;
      let comboDisplayTier = 0;
      if (tierOneSpecial) {
        calloutTier = 1;
      } else if (kind === "fevertriggered") {
        calloutTier = 2;
      } else if (kind === "combomilestone") {
        const tierMatch = /x\s*(\d+)/i.exec(callout.title);
        comboDisplayTier = tierMatch ? Number(tierMatch[1]) : live.casino?.combo ?? 1;
        calloutTier = comboDisplayTier >= 8 ? 2 : 3;
      }
      if (isBig) {
        considerSplash(
          {
            badge: calloutKindBadge(callout),
            title: grimCopy(callout.title),
            subtitle: grimCopy(callout.subtitle),
            chipsDelta: callout.chipsDelta > 0 ? callout.chipsDelta : undefined,
            minute: callout.minute,
            intensity: callout.intensity === "jackpot" ? "jackpot" : "big",
          },
          calloutTier,
        );
      }
      if (impactSpecial) {
        considerImpact(callout.title, tierOneSpecial ? 1 : 2);
        shouldShake = true;
      }
      if (kind === "combomilestone") {
        if (comboDisplayTier >= 8) {
          considerImpact(callout.title, 2);
          shouldShake = true;
        }
        considerBanner(
          comboDisplayTier >= 4 ? "wild" : "action",
          callout.title,
          calloutTier,
        );
      } else if (tierOneSpecial || kind === "fevertriggered" || kind === "critgoal") {
        considerBanner(
          tierOneSpecial || callout.intensity === "jackpot" ? "wild" : "action",
          calloutKindBadge(callout),
          calloutTier,
        );
      } else if (kind === "perkproc") {
        considerBanner(isBig ? "wild" : "action", "RELIC PROC!", calloutTier);
      } else if (kind === "jackpotchips") {
        considerBanner(isBig ? "wild" : "action", "CROWN WINDFALL!", calloutTier);
      }
    }

    // Tactical slow-down conditions that depend on live state.
    if (autoSlowMoRef.current && !live.finished) {
      if (
        !staminaWarned.current &&
        live.substitutionsLeft > 0 &&
        userTeam.players.some(
          (player) =>
            player.onPitch && !player.sentOff && (player.stamina ?? 100) < 55,
        )
      ) {
        staminaWarned.current = true;
        tacticalReason = tacticalReason ?? "Stamina Failing";
      }
      if (!lateTension.current && live.minute >= 75) {
        const diff = Math.abs(live.home.score - live.away.score);
        if (diff <= 1) {
          lateTension.current = true;
          tacticalReason = tacticalReason ?? "75'+ Tight Match";
        }
      }
    }

    const bestSplash = splashCandidates.reduce<{
      candidate: Omit<ArcadeSplash, "key">;
      tier: PriorityTier;
    } | null>(
      (best, entry) => (!best || entry.tier <= best.tier ? entry : best),
      null,
    );
    if (bestSplash) pushSplash(bestSplash.candidate, bestSplash.tier);
    const impactNow = Date.now();
    const impactGuard = priorityGuard.current;
    if (
      impactTrigger &&
      (impactNow >= impactGuard.until || (impactTier ?? 3) <= impactGuard.tier)
    ) {
      triggerImpactSlowMo(impactTrigger);
    }
    if (shouldShake) triggerShake();
    if (tacticalReason) triggerTacticalSlow(tacticalReason);
    const bestBanner = bannerCandidates.reduce<
      { intensity: "action" | "wild"; label?: string; tier: PriorityTier } | null
    >((best, entry) => {
      if (!best) return entry;
      if (entry.tier < best.tier) return entry;
      if (entry.tier > best.tier) return best;
      if (entry.intensity === "wild" && best.intensity !== "wild") return entry;
      return entry;
    }, null);
    if (bestBanner) {
      boostBanner(bestBanner.intensity, bestBanner.label, bestBanner.tier);
    }
    if (pauseNotice) setHardPauseNotice(pauseNotice);
    if (autoPauseRequested && !live.paused) {
      void run(() => commands.casinoPauseLiveMatch());
    }
  }, [
    live,
    boostBanner,
    pushSplash,
    run,
    triggerImpactSlowMo,
    triggerShake,
    triggerTacticalSlow,
  ]);

  // Strict event audio: highest-priority event per minute, never re-fired.
  useEffect(() => {
    if (!live) return;
    const events = live.events ?? [];
    const firstSnapshot =
      sfxSeenFixtureRef.current !== live.fixtureId || sfxSeenEventIdRef.current === null;
    if (firstSnapshot) {
      sfxSeenFixtureRef.current = live.fixtureId;
      sfxSeenEventIdRef.current =
        events.length > 0 ? events[events.length - 1].id : -1;
      const atHalfTime = !live.finished && live.paused && live.minute === 45;
      sfxHalfTimeRef.current = atHalfTime;
      if (live.minute === 0 && !live.finished && !live.paused) {
        sfx.whistle("kickoff");
      }
    } else {
      const lastId = sfxSeenEventIdRef.current ?? -1;
      const fresh = events.filter((event) => event.id > lastId);
      if (fresh.length > 0) {
        sfxSeenEventIdRef.current = fresh.reduce(
          (highest, event) => Math.max(highest, event.id),
          lastId,
        );
        sfx.playMatchEvents("casino", fresh, live.userSide);
      }
    }
    const atHalfTime = !live.finished && live.paused && live.minute === 45;
    if (atHalfTime && !sfxHalfTimeRef.current) {
      sfxHalfTimeRef.current = true;
      sfx.whistle("halftime");
    } else if (!atHalfTime) {
      sfxHalfTimeRef.current = false;
    }
  }, [live]);

  // Combo tier-up slam animation + chime only when the tier actually climbs.
  useEffect(() => {
    const combo = live?.casino?.combo ?? 1;
    const rank = comboRank(combo);
    const previousRank = comboRank(previousCombo.current);
    if (rank > previousRank) {
      setComboPulse((value) => value + 1);
      sfx.casinoComboUp(combo);
    } else if (rank < previousRank && previousRank >= 0) {
      sfx.casinoComboBreak();
    }
    previousCombo.current = combo;
  }, [live?.casino?.combo]);

  useEffect(() => {
    const earned = live?.casino?.chipsEarnedLive ?? 0;
    if (earned !== previousLiveChips.current) {
      previousLiveChips.current = earned;
      setChipsPulse((value) => value + 1);
    }
  }, [live?.casino?.chipsEarnedLive]);

  const selectSpeed = useCallback(
    (value: Speed) => {
      setSpeed(value);
      setTacticalSlow(null);
      clearImpactSlowMo();
    },
    [clearImpactSlowMo],
  );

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

  // Auto-finish at full time after a brief full-time celebration, unless the
  // match goes to a shootout (the shootout stage owns the finish button).
  useEffect(() => {
    if (!live?.finished || finishingRef.current) return;
    if (live.shootoutDetail && live.shootoutDetail.kicks.length > 0) return;
    const timer = window.setTimeout(() => void finishAndGo(), 1500);
    return () => window.clearTimeout(timer);
  }, [live?.finished, live?.shootoutDetail, finishAndGo]);

  const simulateToFullTime = async () => {
    if (!live || live.finished || busy) return;
    setBusy(true);
    setError(null);
    try {
      const finished = await commands.casinoInstantResultLiveMatch();
      if (finished.shootoutDetail && finished.shootoutDetail.kicks.length > 0) {
        setBusy(false);
        setLive(finished);
        return;
      }
      const next = await commands.casinoFinishMatch();
      onFinished(next);
    } catch (cause) {
      setError(chaosError(cause));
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
    const next = {
      formation: change.formation ?? live.userTactics.formation,
      mentality: change.mentality ?? live.userTactics.mentality,
      passing: change.passing ?? live.userTactics.passing,
      pressing: change.pressing ?? live.userTactics.pressing,
      marking: change.marking ?? live.userTactics.marking,
    };
    void run(() => commands.casinoSetLiveTactics(next));
  };

  const selectOff = (playerId: number) => {
    if (!live || live.finished || busy) return;
    if (live.substitutionsLeft === 0) return;
    if (selectedOff === playerId) {
      setSelectedOff(null);
      return;
    }
    setSelectedOff(playerId);
    setTab("team");
    if (!live.paused) {
      void run(() => commands.casinoPauseLiveMatch());
    }
  };

  const confirmSub = (playerOn: number) => {
    if (!live || selectedOff === null || busy) return;
    void run(() => commands.casinoSubstituteLive({ playerOff: selectedOff, playerOn })).then(
      (next) => {
        if (!next) return;
        setSelectedOff(null);
      },
    );
  };

  const feed = useMemo(
    () => casinoVisibleEvents(live?.events ?? []).slice(0, 120),
    [live?.events],
  );

  if (loading && !live) {
    return (
      <div className="chaos-grim mx-auto w-full max-w-[1520px] px-3 py-4 lg:px-6">
        <div className="arcade-panel p-5">
          <LoadingBlock label="Lighting the floodlights" />
        </div>
      </div>
    );
  }

  if (!live) {
    return (
      <div className="chaos-grim mx-auto w-full max-w-[1520px] px-3 py-4 lg:px-6">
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

  if (
    live.finished &&
    live.shootoutDetail &&
    live.shootoutDetail.kicks.length > 0
  ) {
    return (
      <div className="mx-auto flex h-full min-h-0 w-full max-w-[1520px] flex-col overflow-y-auto px-3 py-3 lg:px-6">
        <CasinoShootoutStage
          live={live}
          detail={live.shootoutDetail}
          busy={busy}
          onContinue={() => void finishAndGo()}
        />
      </div>
    );
  }

  const casino = live.casino;
  const feverActive = (casino?.feverMinutesLeft ?? 0) > 0;
  const userTeam = live.userSide === "home" ? live.home : live.away;
  const possessionTeam = live.ball.possession === "home" ? live.home : live.away;
  const userOnPitch = userTeam.players.filter((player) => player.onPitch);
  const userBench = userTeam.players.filter((player) => player.onBench && !player.sentOff);
  const liveFormationSlots = getFormationSlots(live.userTactics.formation);
  const livePitchPlayers: TacticalPitchPlayer[] = (() => {
    const used = new Set<number>();
    const list: TacticalPitchPlayer[] = [];
    for (const slot of liveFormationSlots) {
      const candidates = userOnPitch.filter(
        (player) => !used.has(player.id) && !player.sentOff,
      );
      const match =
        candidates.find(
          (player) => (player.slotPosition || player.position) === slot.code,
        ) ?? candidates[0];
      if (!match) continue;
      used.add(match.id);
      list.push({
        id: match.id,
        slotIndex: slot.index,
        name: match.name,
        overall: match.overall ?? 0,
        stamina: match.stamina ?? 0,
        maxStamina: 100,
        naturalPosition: match.position,
        slotPosition: slot.code,
        mutationLabel: match.mutationLabel,
        yellowCards: match.yellowCards,
        sentOff: match.sentOff,
      });
    }
    return list;
  })();
  const latestEvent = live.events[live.events.length - 1];
  const latestLine = latestEvent
    ? casinoCommentaryFor(latestEvent, live.home, live.away)
    : null;
  const liveChips = (casino?.chips ?? 0) + (casino?.chipsEarnedLive ?? 0);
  const combo = casino?.combo ?? 1;
  const comboClass =
    combo >= 32
      ? "arcade-combo-32"
      : combo >= 16
        ? "arcade-combo-16"
        : combo >= 8
          ? "arcade-combo-8"
          : combo >= 4
            ? "arcade-combo-4"
            : "arcade-combo-low";
  const comboSub =
    combo >= 32
      ? "BLOODLUST"
      : combo >= 16
        ? "UNHINGED"
        : combo >= 8
          ? "SEARING"
          : combo >= 4
            ? "SMOLDERING"
            : "FURY METER";
  const clock = clockState(live);
  const substitutionsUsed = live.maxSubstitutions - live.substitutionsLeft;
  const slowMoActive = impactHold || impactSlow;

  return (
    <div className="chaos-grim relative mx-auto flex h-full min-h-0 w-full max-w-[1520px] flex-col gap-2.5 overflow-y-auto rounded-md px-3 py-3 sm:px-4 lg:px-6 xl:overflow-hidden">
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
            title="Automatically slow the clock on big moments and tactical reactions"
          >
            <span className="arcade-toggle-dot" />
            AUTO SLOW-MO {autoSlowMo ? "ON" : "OFF"}
          </button>
          <span className="arcade-chip hidden shrink-0 text-[11px] sm:inline-flex">
            OMEN COMMENTARY
          </span>
          <div className="ml-auto flex shrink-0 items-center gap-2">
            <SfxControls variant="casino" />
            <button
              type="button"
              onClick={() => void simulateToFullTime()}
              disabled={live.finished || busy}
              className="arcade-btn arcade-btn-dark h-8 shrink-0 px-3 text-[12px]"
            >
              Simulate to Full Time
            </button>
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
              {" · "}SPACE pause · iron deck steady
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
          {feverActive ? (
            <div className="arcade-fever-overlay pointer-events-none absolute inset-0 z-30" />
          ) : null}
          {splash?.intensity === "jackpot" ? (
            <div
              key={`strobe-${splash.key}`}
              className="arcade-goal-strobe absolute inset-0 z-20"
            />
          ) : null}

          <div className="relative z-10 grid gap-x-4 gap-y-3 px-4 py-3 lg:grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)_minmax(230px,270px)] lg:items-center">
            <div className="min-w-0">
              <div className="mb-1.5 flex flex-wrap items-center gap-2">
                <span className="arcade-display chaos-serif text-[13px] font-black leading-none text-[#DBA74E]">
                  {casino
                    ? casino.isEndless
                      ? `ENDLESS #${Math.max(1, casino.matchNumber - 15)}`
                      : `MATCH ${casino.matchNumber} / 15`
                    : "CHAOS LIVE"}
                </span>
                {casino?.isBoss ? (
                  <span className="arcade-display chaos-serif inline-flex w-fit rounded border border-[#9E1F28] bg-[#2A0B0E] px-2 py-0.5 text-[10px] font-bold uppercase tracking-[0.05em] text-[#E6DFCE] shadow-[0_2px_0_#000]">
                    ☠ DREAD ADVERSARY · {grimCopy(casino.bossTitle) || "Unknown"}
                  </span>
                ) : null}
                <CasinoHearts hearts={casino?.hearts ?? 0} />
                <span className="relative inline-flex items-center">
                  <span
                    key={chipsPulse}
                    className="inline-flex items-center rounded border border-[#B8873D]/50 bg-[#0B0A0C] px-2 py-0.5 shadow-[0_2px_0_#000]"
                  >
                    <CasinoChipAmount value={liveChips} className="text-[13px]" />
                  </span>
                  {casino && casino.chipsEarnedLive > 0 ? (
                    <span className="ml-1.5 text-[11px] font-bold text-[#DBA74E]">
                      +{casino.chipsEarnedLive.toLocaleString()}
                    </span>
                  ) : null}
                  <span className="pointer-events-none absolute left-1/2 top-full z-40 flex -translate-x-1/2 flex-col items-center">
                    {chipPopups.map((popup) => (
                      <span
                        key={popup.key}
                        className="casino-chip-float text-[15px] font-black text-[#DBA74E] drop-shadow-[0_2px_0_#000]"
                      >
                        +{popup.amount.toLocaleString()} CROWNS
                      </span>
                    ))}
                  </span>
                </span>
              </div>
              <TeamHeader
                team={live.home}
                align="left"
                possessing={live.ball.possession === "home"}
              />
            </div>

            <div className="flex min-w-[200px] flex-col items-center gap-1">
              <p className="arcade-display text-4xl font-black leading-none tracking-[0.04em] text-[#E6DFCE]">
                {live.home.score}
                <span className="mx-2 text-[#C92A35]">–</span>
                {live.away.score}
              </p>
              <MatchClock live={live} clock={clock} slowMoActive={slowMoActive} />
            </div>

            <div className="min-w-0">
              <div className="mb-1.5 flex items-center justify-end gap-2">
                {casino?.isBoss && casino.bossGimmick ? (
                  <span className="hidden max-w-[260px] truncate text-[11px] font-bold text-[#C92A35] xl:inline">
                    ⚠ {grimCopy(casino.bossGimmick)}
                  </span>
                ) : null}
              </div>
              <TeamHeader
                team={live.away}
                align="right"
                possessing={live.ball.possession === "away"}
              />
            </div>

            {casino ? (
              <aside className="flex min-w-0 flex-col gap-1.5">
                <div className={cn("arcade-combo-box arcade-combo-box-stage", comboClass)}>
                  <span className="text-[10px] font-bold uppercase tracking-[0.16em] text-[#6E675F]">
                    FURY · {casino.comboPoints ?? 0} PTS
                  </span>
                  <div key={comboPulse} className="arcade-combo-tier-up">
                    <span className="arcade-combo-value">x{combo}</span>
                  </div>
                  <span
                    className={cn(
                      "arcade-combo-sub",
                      combo >= 16
                        ? "text-[#E6DFCE]"
                        : combo >= 8
                          ? "text-[#C92A35]"
                          : combo >= 4
                            ? "text-[#DBA74E]"
                            : "text-[#7C8D99]",
                    )}
                  >
                    {comboSub}
                  </span>
                </div>
                <div
                  className={cn(
                    "arcade-fever-strip",
                    feverActive && "arcade-fever-strip-active",
                  )}
                  title="Blood Moon: 0% drain, crown rain, pace surge"
                >
                  <div className="flex items-center justify-between gap-1.5">
                    <span
                      className={cn(
                        "arcade-fever-label",
                        feverActive && "arcade-fever-label-active",
                      )}
                    >
                      {feverActive
                        ? `BLOOD MOON · ${casino.feverMinutesLeft}'`
                        : "BLOOD MOON STANDBY"}
                    </span>
                    <span className="arcade-display text-[10px] font-bold tabnum text-[#DBA74E]">
                      PEAK x{casino.peakCombo}
                    </span>
                  </div>
                  <div className="arcade-fever-bar">
                    <div
                      style={{
                        width: feverActive
                          ? `${Math.max(0, Math.min(100, (casino.feverMinutesLeft / 10) * 100))}%`
                          : "0%",
                      }}
                    />
                  </div>
                </div>
              </aside>
            ) : null}
          </div>

          {/* THE OMEN WIRE commentary banner spanning full width */}
          <div
            key={`${bannerBoost.intensity}-${bannerBoost.nonce}`}
            className={cn(
              "arcade-chaos-banner relative z-10",
              bannerBoost.intensity === "wild"
                ? "arcade-banner-wild"
                : bannerBoost.intensity === "action"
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
                {bannerBoost.label ? (
                  <span className="arcade-chip arcade-tilt-badge border-[#DBA74E] text-[13px] font-black text-[#DBA74E]">
                    {bannerBoost.label}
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
                {latestLine ? (
                  <>
                    <span
                      className={cn(
                        "arcade-banner-tag mr-2 align-middle",
                        TONE_LABEL[latestLine.tone],
                      )}
                    >
                      {latestLine.label}
                    </span>
                    {latestLine.text}
                  </>
                ) : (
                  "The floodlights hum over the abyss. First whistle is moments away…"
                )}
              </p>
            </div>
          </div>

          {splash ? (
            <div className="pointer-events-none absolute inset-0 z-40 flex items-center justify-center overflow-hidden p-2">
              <div
                key={splash.key}
                className={cn(
                  "arcade-callout-splash max-w-[min(760px,94%)]",
                  splash.intensity === "jackpot"
                    ? "arcade-callout-jackpot bg-gradient-to-br from-[#3A0B0F]/96 via-[#9E1F28]/93 to-[#B8873D]/95 text-[#E6DFCE]"
                    : "arcade-callout-big bg-gradient-to-br from-[#0B0A0C]/96 via-[#18161B]/94 to-[#5A1218]/92 text-[#E6DFCE]",
                )}
              >
                <p
                  className={cn(
                    "arcade-display chaos-serif text-[14px] font-black tracking-[0.22em]",
                    splash.intensity === "jackpot" ? "text-[#DBA74E]" : "text-[#C92A35]",
                  )}
                >
                  {splash.badge}
                  {splash.minute !== undefined ? ` · ${splash.minute}'` : ""}
                </p>
                <p className="arcade-callout-title mt-1">{splash.title}</p>
                <p className="arcade-display chaos-serif mt-1.5 text-[16px] font-bold leading-snug text-[#E6DFCE]">
                  {splash.subtitle}
                </p>
                {splash.chipsDelta && splash.chipsDelta > 0 ? (
                  <p className="arcade-display mt-2 inline-flex rounded border-4 border-black bg-black/85 px-3 py-0.5 text-[19px] font-black tabnum text-[#DBA74E] shadow-[3px_3px_0_rgba(0,0,0,0.85)]">
                    +{splash.chipsDelta.toLocaleString()} CROWNS
                  </p>
                ) : null}
              </div>
            </div>
          ) : null}
        </div>
      </section>

      {/* Zone 3 — Steady Tactical Command Deck */}
      <div className="grid min-h-0 flex-1 gap-2.5 overflow-y-auto xl:overflow-hidden xl:grid-cols-[minmax(0,1.62fr)_minmax(360px,1fr)]">
        <section className="arcade-panel flex min-h-[420px] flex-col overflow-hidden xl:min-h-0">
          <div className="flex shrink-0 items-center justify-between gap-2 border-b border-[#2D2930] bg-gradient-to-r from-[#241013] to-[#121013] px-3 py-2 shadow-[0_2px_0_rgba(0,0,0,0.9)]">
            <div className="flex items-center gap-1.5">
              {(["team", "tactics"] as const).map((entry) => (
                <button
                  key={entry}
                  type="button"
                  onClick={() => setTab(entry)}
                  className={cn(
                    "arcade-btn h-8 px-3 text-[12px]",
                    tab === entry ? "arcade-btn-gold" : "arcade-btn-dark",
                  )}
                >
                  {entry === "team" ? "My Team" : "Tactics"}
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

          {tab === "team" ? (
            <div className="grid min-h-0 flex-1 gap-2 overflow-y-auto p-2 md:grid-cols-2">
              <div>
                <p className="arcade-display mb-1.5 text-[12px] font-black tracking-[0.1em] text-[#7C8D99]">
                  ON PITCH ({userOnPitch.length})
                </p>
                <div className="flex flex-col gap-1.5">
                  {userOnPitch.map((player) => (
                    <LivePlayerRow
                      key={player.id}
                      player={player}
                      selected={selectedOff === player.id}
                      onClick={
                        live.substitutionsLeft > 0 && !live.finished
                          ? () => selectOff(player.id)
                          : undefined
                      }
                      right={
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
                <p className="arcade-display mb-1.5 text-[12px] font-black tracking-[0.1em] text-[#C92A35]">
                  BENCH ({userBench.length})
                </p>
                <div className="flex flex-col gap-1.5">
                  {userBench.map((player) => (
                    <LivePlayerRow
                      key={player.id}
                      player={player}
                      onClick={
                        selectedOff !== null && !live.finished
                          ? () => confirmSub(player.id)
                          : undefined
                      }
                      right={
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
          ) : (
            <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-3">
              <div className="flex flex-wrap items-start gap-x-4 gap-y-2.5">
                <LiveTacticSelect
                  label="Formation"
                  value={live.userTactics.formation}
                  options={FORMATIONS.map((value) => ({ value, label: value }))}
                  disabled={live.finished || busy}
                  onChange={(value) => setLiveTactics({ formation: value })}
                />
                <LiveTacticSelect
                  label="Mentality"
                  value={live.userTactics.mentality}
                  options={MENTALITIES}
                  disabled={live.finished || busy}
                  onChange={(value) => setLiveTactics({ mentality: value })}
                />
                <LiveTacticSelect
                  label="Passing"
                  value={live.userTactics.passing}
                  options={PASSING}
                  disabled={live.finished || busy}
                  onChange={(value) => setLiveTactics({ passing: value })}
                />
                <LiveTacticSelect
                  label="Pressing"
                  value={live.userTactics.pressing}
                  options={PRESSING}
                  disabled={live.finished || busy}
                  onChange={(value) => setLiveTactics({ pressing: value })}
                />
                <LiveTacticSelect
                  label="Marking"
                  value={live.userTactics.marking}
                  options={MARKING}
                  disabled={live.finished || busy}
                  onChange={(value) => setLiveTactics({ marking: value })}
                />
              </div>
              <div className="arcade-subpanel border-[#B8873D]/45 px-3 py-2 text-[13px] font-medium leading-snug text-[#A0988A]">
                Tactics apply from the next minute and half-time pauses automatically. Tap a pitch
                node to select that starter for a substitution.
              </div>
              <div className="min-w-0">
                <div className="arcade-panel-strip arcade-panel-strip-cyan">
                  <span>TACTICAL PITCH · LIVE XI · {live.userTactics.formation}</span>
                  <span className="text-[11px]">CLICK NODE TO SUB</span>
                </div>
                <CasinoTacticalPitch
                  formation={live.userTactics.formation}
                  players={livePitchPlayers}
                  selectedPlayerId={selectedOff}
                  onSelectPlayer={(_slotIndex, playerId) => {
                    if (live.substitutionsLeft > 0 && !live.finished) {
                      selectOff(playerId);
                    }
                  }}
                />
                <p className="mt-2 text-[13px] font-medium text-[#A0988A]">
                  Slot badge = exact formation assignment ·{" "}
                  <span className="font-bold text-[#DBA74E]">OOP</span> = out of natural position ·{" "}
                  <span className="font-bold text-[#C92A35]">OUT</span> = wrong unit
                </p>
              </div>
            </div>
          )}
        </section>

        <aside className="flex min-h-[360px] flex-col gap-2 xl:min-h-0">
          {casino ? (
            <div className="arcade-panel shrink-0 p-2.5">
              <div className="arcade-panel-strip arcade-panel-strip-gold">
                <span>ACTIVE RELICS</span>
                <span className="text-[11px]">
                  PEAK FURY x{casino.peakCombo} · {casino.perks.length} BOUND
                </span>
              </div>
              <div className="grid max-h-[124px] grid-cols-2 gap-1.5 overflow-y-auto pr-1">
                {casino.perks.map((badge) => (
                  <span
                    key={badge.id}
                    tabIndex={0}
                    onMouseEnter={() => setHoveredPerk(badge)}
                    onMouseLeave={() => setHoveredPerk(null)}
                    onFocus={() => setHoveredPerk(badge)}
                    onBlur={() => setHoveredPerk(null)}
                    className="inline-flex min-w-0 rounded outline-none"
                  >
                    <PerkBadge
                      badge={badge}
                      mini
                      nativeTitle={false}
                      active={flashingPerkId === badge.id}
                      className="w-full"
                    />
                  </span>
                ))}
              </div>
              <div className="arcade-perk-rail-detail mt-2">
                {hoveredPerk ? (
                  <>
                    <span className="text-[14px] leading-none">{chaosGlyph(hoveredPerk.icon)}</span>
                    <span className="min-w-0 flex-1">
                      <b className="text-[#E6DFCE]">
                        {grimCopy(hoveredPerk.name)} Lv {hoveredPerk.level}/{hoveredPerk.maxLevel}
                      </b>{" "}
                      — {grimCopy(hoveredPerk.description)}{" "}
                      <span className="font-bold text-[#DBA74E]">
                        · {grimCopy(hoveredPerk.levelSummary)}
                      </span>
                    </span>
                  </>
                ) : (
                  <span className="text-[13px] text-[#6E675F]">
                    Hover or focus a relic to inspect its live curse.
                  </span>
                )}
              </div>
            </div>
          ) : null}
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
              <span className="text-[11px]">{feed.length} MOMENTS</span>
            </div>
            <div className="min-h-0 flex-1 overflow-y-auto">
              {feed.length === 0 ? (
                <div className="flex h-full min-h-32 items-center justify-center px-4 text-center text-[13px] text-faint">
                  THE ABYSS IS LISTENING…
                </div>
              ) : (
                feed.map((event) => <FeedRow key={event.id} event={event} live={live} />)
              )}
            </div>
          </div>
        </aside>
      </div>

      {live.finished ? (
        <section className="arcade-panel arcade-panel-gold shrink-0 px-4 py-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <p className="arcade-display text-[15px] font-black tracking-[0.08em] text-[#DBA74E]">
                FULL TIME · {grimCopy(live.home.name)} {live.home.score}–{live.away.score} {grimCopy(live.away.name)}
              </p>
              <p className="text-[13px] text-[#A0988A]">
                {busy ? "Weighing the Crowns…" : "The spoils are tallied in a moment."}
              </p>
            </div>
            <button
              type="button"
              onClick={() => void finishAndGo()}
              disabled={busy}
              className="arcade-btn arcade-btn-gold h-10 px-4 text-[13px]"
            >
              {busy ? "Weighing…" : "CLAIM THE SPOILS"}
            </button>
          </div>
        </section>
      ) : null}

    </div>
  );
}

type ClockState = {
  label: string;
  sub: string;
  tone: string;
};

function clockState(live: LiveMatch): ClockState {
  if (live.finished) {
    const pens =
      live.shootoutHome !== null && live.shootoutHome !== undefined
        ? ` · PENS ${live.shootoutHome}–${live.shootoutAway ?? 0}`
        : "";
    return {
      label: live.shootoutHome !== null && live.shootoutHome !== undefined ? "PENS" : "FT",
      sub: `${live.minute}'${pens}`,
      tone: "border-[#B8873D] bg-[#B8873D]/15 text-[#DBA74E]",
    };
  }
  if (live.paused && live.minute === 45) {
    return {
      label: "HT",
      sub: "45'",
      tone: "border-[#B8873D] bg-[#B8873D]/15 text-[#DBA74E]",
    };
  }
  if (live.paused) {
    return {
      label: "PAUSED",
      sub: `${live.minute}'`,
      tone: "border-[#B8873D] bg-[#B8873D]/15 text-[#DBA74E]",
    };
  }
  return {
    label: "LIVE",
    sub: `${live.minute}'`,
    tone: "border-[#4C8074] bg-[#4C8074]/15 text-[#B9CFC8]",
  };
}

function MatchClock({
  live,
  clock,
  slowMoActive,
}: {
  live: LiveMatch;
  clock: ClockState;
  slowMoActive: boolean;
}) {
  return (
    <span className="flex flex-wrap items-center justify-center gap-1.5">
      <span
        className={cn(
          "arcade-display inline-flex h-8 items-center gap-2 rounded border-2 px-3 text-[14px] font-black tabnum tracking-[0.04em] shadow-[2px_2px_0_#000]",
          clock.tone,
        )}
      >
        {!live.finished && !live.paused ? (
          <span className="relative flex h-2 w-2">
            <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-[#4C8074] opacity-60" />
            <span className="relative inline-flex h-2 w-2 rounded-full bg-[#7C8D99]" />
          </span>
        ) : null}
        {clock.label}
        <span className="text-[12px] font-bold opacity-85">{clock.sub}</span>
      </span>
      {slowMoActive ? <span className="arcade-slowmo-badge">SLOW-MO</span> : null}
    </span>
  );
}

function TeamHeader({
  team,
  align,
  possessing,
}: {
  team: LiveTeam;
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

function LiveTacticSelect({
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

function LivePlayerRow({
  player,
  selected = false,
  onClick,
  right,
}: {
  player: LivePlayer;
  selected?: boolean;
  onClick?: () => void;
  right?: ReactNode;
}) {
  const Wrapper = onClick ? "button" : "div";
  const stamina = Math.round(player.stamina ?? 0);
  return (
    <Wrapper
      type={onClick ? "button" : undefined}
      onClick={onClick}
      className={cn(
        "arcade-player-row flex w-full items-center gap-2 px-2 py-1.5 text-left text-[13px] transition-colors",
        selected ? "arcade-player-row-selected text-[#DBA74E]" : "text-paper",
        onClick && "cursor-pointer",
      )}
    >
      <span
        className="arcade-display arcade-on-bright inline-flex h-[22px] w-[42px] shrink-0 items-center justify-center rounded border border-[#0A0806] bg-[#B8873D] px-1 text-[11px] font-black uppercase shadow-[0_1px_0_#000]"
        title={`Slot ${player.slotPosition || player.position} · natural ${player.positionLabel}`}
      >
        {player.slotPosition || player.position}
      </span>
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-1.5">
          <span className="truncate font-bold">{player.name}</span>
          {player.mutationLabel ? (
            <span className="max-w-[96px] truncate rounded border border-[#71428F]/75 bg-[#71428F]/25 px-1 text-[10px] font-semibold uppercase text-[#D9C6E6]">
              {grimCopy(player.mutationLabel)}
            </span>
          ) : null}
          {player.sentOff ? (
            <span className="rounded border border-[#9E1F28] bg-[#9E1F28]/40 px-1 text-[10px] font-bold text-[#E6DFCE]">
              OFF
            </span>
          ) : null}
          {player.yellowCards > 0 ? (
            <span className="inline-flex items-center gap-0.5">
              {Array.from({ length: Math.min(2, player.yellowCards) }, (_, index) => (
                <span
                  key={index}
                  className="inline-block h-[11px] w-[8px] border border-[#B8873D]/80 bg-[#DBA74E]"
                />
              ))}
            </span>
          ) : null}
        </span>
        <span className="mt-0.5 flex items-center gap-2 text-[13px] text-[#6E675F]">
          <span className="inline-flex items-center gap-1">
            <span className="h-2 w-16 overflow-hidden rounded-sm border border-[#2D2930] bg-[#070709]">
              <span
                className={cn(
                  "block h-full",
                  stamina >= 65
                    ? "bg-[#4C8074]"
                    : stamina >= 40
                      ? "bg-[#B8873D]"
                      : "bg-[#C92A35]",
                )}
                style={{ width: `${Math.max(0, Math.min(100, stamina))}%` }}
              />
            </span>
            <span className="font-bold tabnum text-paper">{stamina}%</span>
          </span>
          {player.rating !== null && player.rating !== undefined ? (
            <span className="tabnum font-bold">{player.rating.toFixed(1)}</span>
          ) : null}
          {player.pressureState && player.pressureState !== "composed" ? (
            <span
              className={cn(
                "rounded border px-1 text-[10px] font-semibold uppercase",
                player.pressureState === "locked_in"
                  ? "border-[#4C8074]/70 bg-[#4C8074]/25 text-[#C6D9D2]"
                  : "border-[#B8873D]/60 bg-[#B8873D]/20 text-[#DBA74E]",
              )}
            >
              {player.pressureState === "locked_in" ? "Locked In" : "Rattled"}
            </span>
          ) : null}
        </span>
      </span>
      {right}
    </Wrapper>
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
    <div className="flex flex-col gap-1.5">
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

function FeedRow({ event, live }: { event: LiveEvent; live: LiveMatch }) {
  const line = casinoCommentaryFor(event, live.home, live.away);
  return (
    <div
      className={cn(
        "flex items-start gap-2 border-b border-[#2D2930]/70 px-2.5 py-1.5 text-[13px] leading-snug",
        line.tone === "goal" && "bg-[#9E1F28]/12",
      )}
    >
      <span className="w-7 shrink-0 pt-px text-right text-[11px] font-bold tabnum text-[#A0988A]">
        {event.minute}&apos;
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
