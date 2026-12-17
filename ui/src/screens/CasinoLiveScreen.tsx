import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";

import { commands } from "../bindings";
import {
  CasinoChipAmount,
  CasinoHearts,
  PerkBadge,
} from "../components/CasinoBits";
import { ErrorBlock, LoadingBlock } from "../components/ui";
import {
  calloutKindBadge,
  casinoCommentaryFor,
  casinoVisibleEvents,
  type CasinoCommentaryTone,
} from "../lib/casinoCommentary";
import type {
  CasinoCallout,
  CasinoRunView,
  LiveEvent,
  LiveMatch,
  LivePlayer,
  LiveTeam,
} from "../lib/models";
import { cn } from "../lib/format";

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

const TONE_DOT: Record<CasinoCommentaryTone, string> = {
  goal: "bg-amber-300",
  chance: "bg-sky-300",
  save: "bg-cyan-300",
  card: "bg-rose-400",
  sub: "bg-slate-400",
  whistle: "bg-paper",
  info: "bg-faint",
  chaos: "bg-fuchsia-400",
};

const TONE_LABEL: Record<CasinoCommentaryTone, string> = {
  goal: "border-amber-300/60 bg-amber-400/20 text-amber-100",
  chance: "border-sky-400/50 bg-sky-400/15 text-sky-200",
  save: "border-cyan-400/50 bg-cyan-400/15 text-cyan-200",
  card: "border-rose-400/60 bg-rose-500/15 text-rose-200",
  sub: "border-line bg-ink-800 text-muted",
  whistle: "border-paper/30 bg-paper/10 text-paper",
  info: "border-line bg-ink-800 text-faint",
  chaos: "border-fuchsia-400/60 bg-fuchsia-500/15 text-fuchsia-200",
};

type ChipPopup = { key: number; amount: number };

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
  const [tab, setTab] = useState<TouchlineTab>("team");
  const [selectedOff, setSelectedOff] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [activeCallout, setActiveCallout] = useState<CasinoCallout | null>(null);
  const [calloutNonce, setCalloutNonce] = useState(0);
  const [flashingPerkId, setFlashingPerkId] = useState<string | null>(null);
  const [comboPulse, setComboPulse] = useState(0);
  const [chipPopups, setChipPopups] = useState<ChipPopup[]>([]);
  const [chipsPulse, setChipsPulse] = useState(0);

  const advancing = useRef(false);
  const finishingRef = useRef(false);
  const seenCalloutId = useRef(0);
  const previousCombo = useRef(1);
  const previousLiveChips = useRef(0);
  const calloutTimer = useRef<number | null>(null);
  const perkTimer = useRef<number | null>(null);
  const popupKey = useRef(0);
  const requestSeq = useRef(0);
  const appliedSeq = useRef(0);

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
          setError(cause instanceof Error ? cause.message : String(cause));
        }
        return null;
      });
  }, []);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    seenCalloutId.current = 0;
    previousCombo.current = 1;
    previousLiveChips.current = 0;
    finishingRef.current = false;
    requestSeq.current = 0;
    appliedSeq.current = 0;
    void commands
      .casinoStartLiveMatch()
      .then((next) => {
        if (cancelled) return;
        setLive(next);
        const callouts = next.casino?.callouts ?? [];
        const lastId = callouts.length > 0 ? callouts[callouts.length - 1].id : 0;
        seenCalloutId.current = lastId;
        previousCombo.current = next.casino?.combo ?? 1;
        previousLiveChips.current = next.casino?.chipsEarnedLive ?? 0;
      })
      .catch((cause: unknown) => {
        if (!cancelled) setError(cause instanceof Error ? cause.message : String(cause));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
      if (calloutTimer.current !== null) window.clearTimeout(calloutTimer.current);
      if (perkTimer.current !== null) window.clearTimeout(perkTimer.current);
    };
  }, []);

  // Clock loop. Never overlaps; paused/finished leaves no interval alive.
  useEffect(() => {
    if (!live || live.paused || live.finished) return;
    const config = SPEEDS[speed];
    const timer = window.setInterval(() => {
      if (advancing.current) return;
      advancing.current = true;
      void run(() => commands.casinoStepLiveMatch(config.minutes)).finally(() => {
        advancing.current = false;
      });
    }, config.interval);
    return () => window.clearInterval(timer);
  }, [live?.paused, live?.finished, live !== null, speed, run]);

  // React to new Casino callouts: floating Chips, perk badge pulses, big splashes.
  useEffect(() => {
    const casino = live?.casino;
    if (!casino) return;
    const fresh = casino.callouts.filter((callout) => callout.id > seenCalloutId.current);
    if (fresh.length === 0) return;
    seenCalloutId.current = fresh[fresh.length - 1].id;
    for (const callout of fresh) {
      if (callout.chipsDelta > 0) {
        popupKey.current += 1;
        const key = popupKey.current;
        setChipPopups((current) => [...current.slice(-7), { key, amount: callout.chipsDelta }]);
        window.setTimeout(() => {
          setChipPopups((current) => current.filter((entry) => entry.key !== key));
        }, 1300);
      }
      if (callout.perkId) {
        setFlashingPerkId(callout.perkId);
        if (perkTimer.current !== null) window.clearTimeout(perkTimer.current);
        perkTimer.current = window.setTimeout(() => setFlashingPerkId(null), 820);
      }
      if (callout.intensity === "big" || callout.intensity === "jackpot") {
        setActiveCallout(callout);
        setCalloutNonce((value) => value + 1);
        if (calloutTimer.current !== null) window.clearTimeout(calloutTimer.current);
        calloutTimer.current = window.setTimeout(
          () => setActiveCallout(null),
          callout.intensity === "jackpot" ? 1650 : 1250,
        );
      }
    }
  }, [live?.casino?.callouts]);

  // Combo tier-up shake/scale animation.
  useEffect(() => {
    const combo = live?.casino?.combo ?? 1;
    if (combo > previousCombo.current) {
      setComboPulse((value) => value + 1);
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

  const togglePause = useCallback(() => {
    if (!live || live.finished || busy) return;
    if (live.paused && selectedOff !== null) return;
    if (live.paused) {
      void run(() => commands.casinoResumeLiveMatch());
    } else {
      void run(() => commands.casinoPauseLiveMatch());
    }
  }, [busy, live, run, selectedOff]);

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
      setError(cause instanceof Error ? cause.message : String(cause));
      setBusy(false);
    }
  }, [onFinished]);

  // Auto-finish at full time after a brief full-time celebration.
  useEffect(() => {
    if (!live?.finished || finishingRef.current) return;
    const timer = window.setTimeout(() => void finishAndGo(), 1500);
    return () => window.clearTimeout(timer);
  }, [live?.finished, finishAndGo]);

  const simulateToFullTime = async () => {
    if (!live || live.finished || busy) return;
    setBusy(true);
    setError(null);
    try {
      await commands.casinoInstantResultLiveMatch();
      const next = await commands.casinoFinishMatch();
      onFinished(next);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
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
    void run(() =>
      commands.casinoSubstituteLive({ playerOff: selectedOff, playerOn }),
    ).then((next) => {
      if (!next) return;
      setSelectedOff(null);
    });
  };

  const feed = useMemo(
    () => casinoVisibleEvents(live?.events ?? []).slice(0, 120),
    [live?.events],
  );

  if (loading && !live) {
    return (
      <div className="mx-auto w-full max-w-[1000px] p-4">
        <LoadingBlock label="Warming up the RNGezus Arena" />
      </div>
    );
  }

  if (!live) {
    return (
      <div className="mx-auto w-full max-w-[900px] p-4">
        <ErrorBlock message={error ?? "The Casino live match could not start."} />
        <button
          type="button"
          onClick={onBackToHub}
          className="mt-3 h-8 rounded border border-line bg-ink-850 px-3 text-[12px] text-muted hover:text-paper"
        >
          ← Back to Casino Hub
        </button>
      </div>
    );
  }

  const casino = live.casino;
  const feverActive = (casino?.feverMinutesLeft ?? 0) > 0;
  const userTeam = live.userSide === "home" ? live.home : live.away;
  const userOnPitch = userTeam.players.filter((player) => player.onPitch);
  const userBench = userTeam.players.filter((player) => player.onBench && !player.sentOff);
  const latestEvent = live.events[live.events.length - 1];
  const latestLine = latestEvent
    ? casinoCommentaryFor(latestEvent, live.home, live.away)
    : null;
  const liveChips = (casino?.chips ?? 0) + (casino?.chipsEarnedLive ?? 0);
  const combo = casino?.combo ?? 1;
  const clock = clockState(live);
  const substitutionsUsed = live.maxSubstitutions - live.substitutionsLeft;

  return (
    <div
      className={cn(
        "relative mx-auto flex h-full min-h-0 w-full max-w-[1380px] flex-col gap-2 overflow-y-auto rounded-xl p-2 lg:p-3",
        feverActive && "casino-fever-glow",
      )}
    >
      {error ? <ErrorBlock message={error} /> : null}

      {/* Top Casino HUD strip */}
      {casino ? (
        <section className="relative shrink-0 overflow-hidden rounded-xl border border-amber-400/35 bg-gradient-to-r from-amber-500/[0.12] via-ink-900 to-fuchsia-500/[0.12] px-3 py-2.5">
          <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
            <div className="flex items-center gap-2">
              <span className="text-[11px] font-bold uppercase tracking-[0.16em] text-amber-300">
                {casino.isEndless ? `Endless #${Math.max(1, casino.matchNumber - 15)}` : `Match ${casino.matchNumber} / 15`}
              </span>
              {casino.isBoss ? (
                <span className="rounded border border-rose-400/50 bg-rose-500/15 px-1.5 py-0.5 text-[10px] font-bold text-rose-200">
                  BOSS · {casino.bossTitle ?? "Unknown"}
                </span>
              ) : null}
            </div>
            <CasinoHearts hearts={casino.hearts} />
            <div className="relative flex items-center gap-2">
              <span
                key={chipsPulse}
                className={cn(
                  "inline-flex items-center rounded-lg border border-amber-400/35 bg-ink-950/70 px-2 py-1",
                  "casino-combo-pop",
                )}
              >
                <CasinoChipAmount value={liveChips} />
              </span>
              {casino.chipsEarnedLive > 0 ? (
                <span className="text-[11px] font-semibold text-emerald-300">
                  +{casino.chipsEarnedLive.toLocaleString()} live
                </span>
              ) : null}
              <div className="pointer-events-none absolute -top-2 left-8 flex flex-col items-start gap-0.5">
                {chipPopups.map((popup) => (
                  <span
                    key={popup.key}
                    className="casino-chip-float text-[15px] font-black text-amber-300 drop-shadow-[0_0_10px_rgba(245,158,11,0.9)]"
                  >
                    +{popup.amount.toLocaleString()}
                  </span>
                ))}
              </div>
            </div>
            <div className="flex items-center gap-2">
              <span className="text-[10px] font-semibold uppercase tracking-[0.12em] text-faint">Combo</span>
              <span
                key={comboPulse}
                className={cn(
                  "casino-combo-pop inline-flex h-7 min-w-[64px] items-center justify-center rounded-lg border px-2 text-[16px] font-black tabnum",
                  combo >= 4
                    ? "casino-combo-tier border-amber-300/70 bg-amber-400/20 text-amber-100"
                    : "border-line bg-ink-850 text-paper",
                )}
              >
                x{combo}
              </span>
              <span className="text-[10px] text-faint">peak x{casino.peakCombo}</span>
            </div>
            {feverActive ? (
              <span className="casino-fever-banner inline-flex h-8 items-center gap-1.5 rounded-lg border border-amber-300/80 px-2.5 text-[12px] font-black uppercase tracking-[0.08em] text-amber-100">
                🔥 FEVER TIME! {casino.feverMinutesLeft}&apos; · 0% drain · Cash Rain · Pace surge
              </span>
            ) : null}
            {casino.isBoss && casino.bossGimmick ? (
              <span className="ml-auto hidden max-w-[360px] truncate text-[11px] font-medium text-rose-200/90 xl:inline">
                ⚠ {casino.bossGimmick}
              </span>
            ) : null}
          </div>
          {casino.perks.length > 0 ? (
            <div className="mt-2 flex flex-wrap gap-1.5 border-t border-white/5 pt-2">
              {casino.perks.map((badge) => (
                <PerkBadge
                  key={badge.id}
                  badge={badge}
                  compact
                  active={flashingPerkId === badge.id}
                />
              ))}
            </div>
          ) : null}
        </section>
      ) : null}

      {/* Controls */}
      <section className="flex shrink-0 flex-wrap items-center gap-2 rounded-lg border border-line bg-ink-900 px-2.5 py-2">
        <button
          type="button"
          onClick={togglePause}
          disabled={live.finished || busy || (live.paused && selectedOff !== null)}
          className={cn(
            "flex h-9 min-w-[138px] items-center justify-center gap-2 rounded-md border px-4 text-[13px] font-bold tracking-[0.04em] disabled:opacity-40",
            live.finished
              ? "border-line bg-ink-850 text-muted"
              : live.paused
                ? "border-emerald-400/60 bg-emerald-400/15 text-emerald-200 hover:bg-emerald-400/25"
                : "border-amber-400/60 bg-amber-400/15 text-amber-200 hover:bg-amber-400/25",
          )}
        >
          {live.finished
            ? "Full time"
            : live.paused && live.minute === 45
              ? "▶ Start 2nd Half"
              : live.paused
                ? "▶ Resume"
                : "❚❚ Pause"}
          <span className="text-[11px] font-medium opacity-70">SPACE</span>
        </button>
        {live.paused && !live.finished && live.minute === 45 ? (
          <span className="text-[11px] font-bold uppercase tracking-[0.1em] text-amber-300">
            Half time
          </span>
        ) : null}
        <Segmented
          label="Speed"
          values={(["slow", "normal", "fast", "veryFast"] as const).map((value) => ({
            value,
            label: SPEEDS[value].label,
          }))}
          active={speed}
          onChange={(value) => setSpeed(value as Speed)}
        />
        <span className="hidden items-center gap-1 rounded border border-fuchsia-400/30 bg-fuchsia-400/10 px-2 py-1 text-[11px] font-semibold text-fuchsia-200 sm:inline-flex">
          🎙 Wild Casino Commentary
        </span>
        <button
          type="button"
          onClick={() => void simulateToFullTime()}
          disabled={live.finished || busy}
          className="ml-auto h-8 rounded-md border border-line bg-ink-850 px-3 text-[12px] font-semibold text-muted hover:border-amber-400/50 hover:text-amber-200 disabled:opacity-40"
        >
          ⚡ Simulate to full time
        </button>
      </section>

      {/* Scoreboard */}
      <section className="shrink-0 rounded-xl border border-line bg-ink-900">
        <div className="grid grid-cols-[1fr_auto_1fr] items-center gap-2 px-4 py-3">
          <TeamHeader team={live.home} align="left" />
          <div className="flex min-w-[200px] flex-col items-center gap-1">
            <p className="text-4xl font-black tabnum tracking-[0.04em] text-paper-bright">
              {live.home.score}
              <span className="mx-2 text-faint">–</span>
              {live.away.score}
            </p>
            <MatchClock live={live} clock={clock} />
          </div>
          <TeamHeader team={live.away} align="right" />
        </div>
        <div className="flex flex-wrap items-center justify-center gap-x-4 gap-y-1 border-t border-line-soft px-3 py-1.5 text-[11px] uppercase tracking-[0.1em] text-faint">
          <span>{live.leagueName}</span>
          <span>{live.venue}</span>
          {live.shootoutHome !== null && live.shootoutHome !== undefined ? (
            <span className="text-amber-300">
              Penalties {live.shootoutHome}–{live.shootoutAway ?? 0}
            </span>
          ) : null}
        </div>
      </section>

      {/* Wild commentary banner */}
      <section
        className={cn(
          "relative shrink-0 overflow-hidden rounded-lg border-2 px-4 py-3 transition-colors",
          feverActive
            ? "border-amber-300/60 bg-gradient-to-r from-amber-500/20 via-rose-500/15 to-fuchsia-500/20"
            : "border-line bg-ink-900",
        )}
      >
        <div className="flex items-center justify-between gap-2">
          <span className="text-[11px] font-bold uppercase tracking-[0.16em] text-amber-300">
            🎙 RNGezus Live Wire
          </span>
          <span className="text-[11px] font-semibold tabnum text-faint">
            {live.paused ? (live.minute === 45 ? "HALF TIME" : "PAUSED") : `LIVE · ${live.minute}'`}
          </span>
        </div>
        <p className="mt-1.5 text-[15px] font-bold leading-snug text-paper">
          {latestLine ? (
            <>
              <span
                className={cn(
                  "mr-2 inline-flex h-[21px] items-center rounded border px-1.5 text-[11px] font-bold tracking-[0.06em]",
                  TONE_LABEL[latestLine.tone],
                )}
              >
                {latestLine.label}
              </span>
              {latestLine.text}
            </>
          ) : (
            "The RNGezus Arena is buzzing. First whistle is moments away…"
          )}
        </p>
      </section>

      {/* Touchline + feed */}
      <div className="grid min-h-0 gap-2 xl:flex-1 xl:grid-cols-[minmax(0,1.55fr)_minmax(300px,1fr)]">
        <section className="flex min-h-[360px] flex-col rounded-xl border border-line bg-ink-900 xl:min-h-0">
          <div className="flex shrink-0 items-center justify-between gap-2 border-b border-line px-3 py-2">
            <div className="flex items-center gap-1">
              {(["team", "tactics"] as const).map((entry) => (
                <button
                  key={entry}
                  type="button"
                  onClick={() => setTab(entry)}
                  className={cn(
                    "h-8 rounded-md px-3 text-[12px] font-semibold",
                    tab === entry
                      ? "bg-amber-400/15 text-amber-200"
                      : "text-muted hover:bg-ink-850 hover:text-paper",
                  )}
                >
                  {entry === "team" ? "My Team" : "Tactics"}
                </button>
              ))}
            </div>
            <span className="rounded border border-line bg-ink-950 px-2 py-1 text-[11px] font-semibold tabnum text-muted">
              Subs {substitutionsUsed}/{live.maxSubstitutions} · Left {live.substitutionsLeft}
            </span>
          </div>

          {selectedOff !== null ? (
            <div className="flex shrink-0 items-center justify-between gap-2 border-b border-amber-400/40 bg-amber-400/10 px-3 py-1.5 text-[12px] font-semibold text-amber-200">
              <span>Choose a bench player to bring on (match paused)</span>
              <button
                type="button"
                onClick={() => setSelectedOff(null)}
                className="h-6 rounded border border-amber-400/50 px-2 text-[11px] font-semibold text-amber-200 hover:bg-amber-400/20"
              >
                Cancel
              </button>
            </div>
          ) : null}

          {tab === "team" ? (
            <div className="grid min-h-0 flex-1 gap-2 overflow-y-auto p-2 md:grid-cols-2">
              <div>
                <p className="mb-1.5 text-[11px] font-bold uppercase tracking-[0.12em] text-faint">
                  On Pitch ({userOnPitch.length})
                </p>
                <div className="flex flex-col gap-1">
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
                          <span className="rounded border border-amber-400/60 bg-amber-400/20 px-1.5 py-0.5 text-[10px] font-bold text-amber-100">
                            OFF?
                          </span>
                        ) : undefined
                      }
                    />
                  ))}
                </div>
              </div>
              <div>
                <p className="mb-1.5 text-[11px] font-bold uppercase tracking-[0.12em] text-faint">
                  Bench ({userBench.length})
                </p>
                <div className="flex flex-col gap-1">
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
                          <span className="rounded border border-emerald-400/50 bg-emerald-400/15 px-1.5 py-0.5 text-[10px] font-bold text-emerald-200">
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
            <div className="grid flex-1 gap-2 overflow-y-auto p-3 sm:grid-cols-2">
              <div className="flex flex-col gap-2">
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
              </div>
              <div className="flex flex-col gap-2">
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
                <p className="rounded-md border border-line bg-ink-950/70 px-2.5 py-2 text-[11px] leading-relaxed text-muted">
                  Tactics take effect from the next minute. Half-time pauses the match automatically so you can tweak before the restart.
                </p>
              </div>
            </div>
          )}
        </section>

        <aside className="flex min-h-0 flex-col gap-2">
          <div className="shrink-0 rounded-xl border border-line bg-ink-900 p-2.5">
            <p className="mb-1.5 text-[11px] font-bold uppercase tracking-[0.14em] text-faint">
              Match Stats
            </p>
            <MiniStats live={live} />
          </div>
          <div className="flex min-h-[180px] flex-col rounded-xl border border-line bg-ink-900 xl:min-h-0 xl:flex-1">
            <div className="flex items-center justify-between border-b border-line px-3 py-2">
              <span className="text-[11px] font-bold uppercase tracking-[0.14em] text-faint">
                Chaos Feed
              </span>
              <span className="text-[11px] text-faint">{feed.length} moments</span>
            </div>
            <div className="min-h-0 flex-1 overflow-y-auto">
              {feed.length === 0 ? (
                <div className="flex h-full min-h-32 items-center justify-center px-4 text-center text-[12px] text-faint">
                  WAITING FOR THE RNGezus TO WAKE UP…
                </div>
              ) : (
                feed.map((event) => (
                  <FeedRow key={event.id} event={event} live={live} />
                ))
              )}
            </div>
          </div>
        </aside>
      </div>

      {live.finished ? (
        <section className="shrink-0 rounded-xl border border-amber-400/50 bg-amber-400/10 px-4 py-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <p className="text-[13px] font-bold uppercase tracking-[0.14em] text-amber-200">
                Full Time · {live.home.name} {live.home.score}–{live.away.score} {live.away.name}
              </p>
              <p className="text-[12px] text-muted">
                {busy ? "Counting the Chips…" : "The payout desk opens automatically in a moment."}
              </p>
            </div>
            <button
              type="button"
              onClick={() => void finishAndGo()}
              disabled={busy}
              className="h-9 rounded-lg border border-amber-300/70 bg-amber-400/20 px-4 text-[13px] font-bold text-amber-100 hover:bg-amber-400/30 disabled:opacity-50"
            >
              {busy ? "Counting…" : "💰 Collect Payout"}
            </button>
          </div>
        </section>
      ) : null}

      {/* Large flashing callout overlay (non-blocking) */}
      {activeCallout ? (
        <div className="pointer-events-none fixed inset-0 z-50 flex items-center justify-center p-4">
          <div
            key={`${activeCallout.id}-${calloutNonce}`}
            className={cn(
              "max-w-[min(760px,92vw)] rounded-2xl border-4 px-7 py-5 text-center",
              activeCallout.intensity === "jackpot"
                ? "casino-callout-jackpot border-amber-300 bg-gradient-to-br from-amber-500/95 via-rose-600/90 to-fuchsia-700/90 text-white shadow-[0_0_80px_-10px_rgba(245,158,11,0.95)]"
                : "casino-callout-big border-sky-300/80 bg-gradient-to-br from-sky-600/95 via-indigo-700/90 to-fuchsia-700/90 text-white shadow-[0_0_60px_-12px_rgba(56,189,248,0.9)]",
            )}
          >
            <p className="text-[11px] font-black uppercase tracking-[0.24em] opacity-85">
              {calloutKindBadge(activeCallout)} · {activeCallout.minute}&apos;
            </p>
            <p className="mt-1 text-[30px] font-black leading-tight tracking-[-0.02em] drop-shadow-[0_4px_18px_rgba(0,0,0,0.8)] sm:text-[38px]">
              {activeCallout.title}
            </p>
            <p className="mt-1.5 text-[14px] font-bold opacity-95">{activeCallout.subtitle}</p>
            {activeCallout.chipsDelta > 0 ? (
              <p className="mt-2 inline-flex rounded-full border border-white/40 bg-black/25 px-3 py-1 text-[16px] font-black tabnum text-amber-200">
                +{activeCallout.chipsDelta.toLocaleString()} CHIPS
              </p>
            ) : null}
          </div>
        </div>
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
      tone: "border-amber-400/60 bg-amber-400/15 text-amber-200",
    };
  }
  if (live.paused && live.minute === 45) {
    return {
      label: "HT",
      sub: "45'",
      tone: "border-amber-400/60 bg-amber-400/15 text-amber-200",
    };
  }
  if (live.paused) {
    return {
      label: "PAUSED",
      sub: `${live.minute}'`,
      tone: "border-amber-400/60 bg-amber-400/15 text-amber-200",
    };
  }
  return {
    label: "LIVE",
    sub: `${live.minute}'`,
    tone: "border-emerald-400/60 bg-emerald-400/15 text-emerald-200",
  };
}

function MatchClock({ live, clock }: { live: LiveMatch; clock: ClockState }) {
  return (
    <span
      className={cn(
        "inline-flex h-8 items-center gap-2 rounded-full border px-3 text-[14px] font-bold tabnum tracking-[0.04em]",
        clock.tone,
      )}
    >
      {!live.finished && !live.paused ? (
        <span className="relative flex h-2 w-2">
          <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-emerald-400 opacity-75" />
          <span className="relative inline-flex h-2 w-2 rounded-full bg-emerald-400" />
        </span>
      ) : null}
      {clock.label}
      <span className="text-[12px] font-medium opacity-80">{clock.sub}</span>
    </span>
  );
}

function TeamHeader({ team, align }: { team: LiveTeam; align: "left" | "right" }) {
  return (
    <div className={cn("min-w-0", align === "left" ? "text-left" : "text-right")}>
      <p className="truncate text-[15px] font-bold text-paper">{team.name}</p>
      <p className="text-[11px] uppercase tracking-[0.12em] text-faint">
        {team.isUser ? "Your XI" : "Opposition"}
      </p>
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
      <span className="text-[11px] font-semibold uppercase tracking-[0.1em] text-faint">
        {label}
      </span>
      <div className="flex items-center">
        {values.map((entry) => (
          <button
            key={entry.value}
            type="button"
            onClick={() => onChange(entry.value)}
            className={cn(
              "-ml-px h-7 border px-2 text-[11px] font-semibold tracking-[0.04em] first:ml-0",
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
    <label className="flex items-center gap-2 text-[12px]">
      <span className="w-[78px] shrink-0 text-[11px] font-semibold uppercase tracking-[0.08em] text-faint">
        {label}
      </span>
      <select
        value={value}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value)}
        className="h-8 min-w-0 flex-1 rounded-md border border-line bg-ink-950 px-2 text-[12px] font-medium text-paper outline-none focus:border-amber-400/60 disabled:opacity-50"
      >
        {options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
    </label>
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
        "flex w-full items-center gap-2 rounded-md border px-2 py-1.5 text-left text-[12px] transition-colors",
        selected
          ? "border-amber-400/70 bg-amber-400/15 text-amber-100"
          : "border-line bg-ink-950/50 text-paper",
        onClick && "cursor-pointer hover:border-amber-400/30 hover:bg-ink-850",
      )}
    >
      <span className="w-[34px] shrink-0 text-[10px] font-bold uppercase text-faint">
        {player.position}
      </span>
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-1.5">
          <span className="truncate font-semibold">{player.name}</span>
          {player.sentOff ? (
            <span className="rounded bg-rose-500/25 px-1 text-[9px] font-bold text-rose-200">OFF</span>
          ) : null}
          {player.yellowCards > 0 ? (
            <span className="text-[10px] text-amber-300">{"🟨".repeat(Math.min(2, player.yellowCards))}</span>
          ) : null}
        </span>
        <span className="mt-0.5 flex items-center gap-2 text-[10px] text-faint">
          <span className="inline-flex items-center gap-1">
            <span className="h-1.5 w-14 overflow-hidden rounded-full bg-ink-800">
              <span
                className={cn(
                  "block h-full rounded-full",
                  stamina >= 65 ? "bg-emerald-400" : stamina >= 40 ? "bg-amber-400" : "bg-rose-500",
                )}
                style={{ width: `${Math.max(0, Math.min(100, stamina))}%` }}
              />
            </span>
            <span className="tabnum">{stamina}%</span>
          </span>
          {player.rating !== null && player.rating !== undefined ? (
            <span className="tabnum">{player.rating.toFixed(1)}</span>
          ) : null}
          {player.pressureState && player.pressureState !== "composed" ? (
            <span
              className={cn(
                "rounded px-1 text-[9px] font-bold uppercase",
                player.pressureState === "locked_in"
                  ? "bg-emerald-400/15 text-emerald-200"
                  : "bg-amber-400/15 text-amber-200",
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
    { label: "Possession", home: `${(live.stats.possessionHome ?? 50).toFixed(0)}%`, away: `${(live.stats.possessionAway ?? 50).toFixed(0)}%` },
    { label: "Shots", home: live.stats.home.shots, away: live.stats.away.shots },
    { label: "On target", home: live.stats.home.shotsOnTarget, away: live.stats.away.shotsOnTarget },
    { label: "Saves", home: live.stats.home.saves, away: live.stats.away.saves },
    { label: "Fouls", home: live.stats.home.fouls, away: live.stats.away.fouls },
    { label: "Cards", home: `${live.stats.home.yellowCards}Y ${live.stats.home.redCards}R`, away: `${live.stats.away.yellowCards}Y ${live.stats.away.redCards}R` },
  ];
  return (
    <div className="flex flex-col gap-1">
      {rows.map((row) => (
        <div key={row.label} className="flex items-center justify-between gap-2 text-[11px]">
          <span className="w-16 text-left tabnum font-semibold text-paper">{row.home}</span>
          <span className="tracking-[0.08em] text-faint">{row.label}</span>
          <span className="w-16 text-right tabnum font-semibold text-paper">{row.away}</span>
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
        "flex items-start gap-2 border-b border-line-soft px-2.5 py-1.5 text-[12px] leading-snug",
        line.tone === "goal" && "bg-amber-400/[0.07]",
      )}
    >
      <span className="w-7 shrink-0 pt-px text-right text-[11px] tabnum text-faint">
        {event.minute}&apos;
      </span>
      <span className={cn("mt-[5px] h-1.5 w-1.5 shrink-0 rounded-full", TONE_DOT[line.tone])} />
      <span
        className={cn(
          "mt-px inline-flex h-[19px] min-w-[52px] shrink-0 items-center justify-center border px-1.5 text-[10px] font-bold tracking-[0.04em]",
          TONE_LABEL[line.tone],
        )}
      >
        {line.label}
      </span>
      <span className={cn("min-w-0 text-paper", line.tone === "goal" && "font-semibold")}>
        {line.text}
      </span>
    </div>
  );
}
