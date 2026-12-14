import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { commands } from "../bindings";
import {
  ConditionBar,
  Crest,
  ErrorBlock,
  LoadingBlock,
  Panel,
  PositionBadge,
  type Navigate,
} from "../components/ui";
import {
  commentaryFor,
  visibleEvents,
  type CommentaryMode,
  type CommentaryTone,
} from "../lib/commentary";
import { cn, formatDate, ratingClass } from "../lib/format";
import type { LiveMatch, LivePlayer, LiveTeam } from "../lib/models";

type Speed = "slow" | "normal" | "fast" | "veryFast";

const SPEEDS: Record<Speed, { label: string; interval: number; minutes: number }> = {
  slow: { label: "SLOW", interval: 820, minutes: 1 },
  normal: { label: "NORMAL", interval: 380, minutes: 1 },
  fast: { label: "FAST", interval: 200, minutes: 2 },
  veryFast: { label: "VERY FAST", interval: 90, minutes: 4 },
};

const MODES: Array<{ value: CommentaryMode; label: string; hint: string }> = [
  { value: "full", label: "FULL", hint: "Every pass, shot, and challenge" },
  { value: "highlights", label: "KEY HIGHLIGHTS", hint: "Chances, cards, and substitutions" },
  { value: "instant", label: "INSTANT RESULT", hint: "Simulate the rest immediately" },
];

const TONE_CLASS: Record<CommentaryTone, string> = {
  goal: "border-mint/50 bg-mint/[0.08]",
  chance: "border-gold/35 bg-gold/[0.045]",
  save: "border-info/35 bg-info/[0.05]",
  card: "border-warn/40 bg-warn/[0.05]",
  sub: "border-line bg-ink-850",
  whistle: "border-paper/25 bg-paper/[0.035]",
  info: "border-line-soft bg-transparent",
};

const TONE_LABEL: Record<CommentaryTone, string> = {
  goal: "border-mint/45 bg-mint/15 text-mint",
  chance: "border-gold/40 bg-gold/10 text-gold",
  save: "border-info/40 bg-info/10 text-info",
  card: "border-warn/45 bg-warn/10 text-warn",
  sub: "border-line bg-ink-800 text-muted",
  whistle: "border-paper/25 bg-paper/10 text-paper",
  info: "border-line bg-ink-800 text-faint",
};

const MENTALITIES = ["defensive", "balanced", "attacking", "overload"] as const;
const PASSING = ["short", "mixed", "direct"] as const;
const PRESSING = ["low", "normal", "high"] as const;

export function LiveMatchScreen({
  fixtureId,
  onNavigate,
  onFinished,
}: {
  fixtureId: number;
  onNavigate: Navigate;
  onFinished: () => void;
}) {
  const [live, setLive] = useState<LiveMatch | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [speed, setSpeed] = useState<Speed>("normal");
  const [mode, setMode] = useState<CommentaryMode>("highlights");
  const [selectedOff, setSelectedOff] = useState<number | null>(null);
  const [selectedOn, setSelectedOn] = useState<number | null>(null);
  const [touchlineBusy, setTouchlineBusy] = useState(false);
  const [goalFlash, setGoalFlash] = useState<{
    team: LiveTeam;
    scorer: string;
    minute: number;
    score: string;
  } | null>(null);

  const advancing = useRef(false);
  const instantTriggered = useRef(false);
  const notifiedRef = useRef(false);
  const scoreRef = useRef({ home: 0, away: 0, initialised: false });
  const requestSeq = useRef(0);
  const appliedSeq = useRef(0);

  // Commands share one monotonic sequence. A slow tick response can never
  // overwrite a newer pause, instant result, or substitution snapshot.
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
    setLive(null);
    setLoading(true);
    setError(null);
    setSelectedOff(null);
    setSelectedOn(null);
    instantTriggered.current = false;
    notifiedRef.current = false;
    scoreRef.current = { home: 0, away: 0, initialised: false };
    requestSeq.current = 0;
    appliedSeq.current = 0;
    void commands
      .startLiveMatch(fixtureId)
      .then((next) => {
        if (!cancelled) setLive(next);
      })
      .catch((cause: unknown) => {
        if (!cancelled) setError(cause instanceof Error ? cause.message : String(cause));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [fixtureId]);

  // When the backend commits the result, refresh the career shell once. This
  // clears the stale "Play Match" banner even if the manager stays on the
  // final screen.
  useEffect(() => {
    if (!live?.committed || notifiedRef.current) return;
    notifiedRef.current = true;
    onFinished();
  }, [live?.committed, onFinished]);

  // Instant Result owns the whole remaining match. Trigger it once per session
  // rather than on every render.
  useEffect(() => {
    if (!live || live.finished || live.committed || mode !== "instant") return;
    if (instantTriggered.current) return;
    instantTriggered.current = true;
    void run(() => commands.instantResultLiveMatch());
  }, [live, mode, run]);

  // The match clock. A tick never overlaps another, and a paused/finished match
  // leaves no interval behind.
  useEffect(() => {
    if (!live || live.paused || live.finished || live.committed || mode === "instant") {
      return;
    }
    const config = SPEEDS[speed];
    const timer = window.setInterval(() => {
      if (advancing.current) return;
      advancing.current = true;
      void run(() => commands.advanceLiveMatch(config.minutes)).finally(() => {
        advancing.current = false;
      });
    }, config.interval);
    return () => window.clearInterval(timer);
  }, [live?.paused, live?.finished, live?.committed, mode, speed, live !== null, run]);

  // A goal banner that flashes the scoring club's colours. This effect runs on
  // score changes only, so a ticker update cannot cancel the dismissal timer.
  useEffect(() => {
    if (!live) return;
    if (!scoreRef.current.initialised) {
      scoreRef.current = {
        home: live.home.score,
        away: live.away.score,
        initialised: true,
      };
      return;
    }
    const previous = scoreRef.current;
    if (live.home.score === previous.home && live.away.score === previous.away) {
      return;
    }
    const scoringSide = live.home.score > previous.home ? "home" : "away";
    const team = scoringSide === "home" ? live.home : live.away;
    const goal = [...live.events]
      .reverse()
      .find((event) => event.kind === "goal" && event.side === scoringSide);
    setGoalFlash({
      team,
      scorer: goal?.actorName ?? "Unknown scorer",
      minute: goal?.minute ?? live.minute,
      score: `${live.home.score}–${live.away.score}`,
    });
    scoreRef.current = { home: live.home.score, away: live.away.score, initialised: true };
  }, [live?.home.score, live?.away.score]);

  useEffect(() => {
    if (!goalFlash) return;
    const timeout = window.setTimeout(() => setGoalFlash(null), 4400);
    return () => window.clearTimeout(timeout);
  }, [goalFlash]);

  const togglePause = useCallback(() => {
    if (!live || live.finished || live.committed) return;
    if (live.paused) {
      void run(() => commands.resumeLiveMatch());
    } else {
      void run(() => commands.pauseLiveMatch());
    }
  }, [live, run]);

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

  const feed = useMemo(
    () => visibleEvents(live?.events ?? [], mode).slice(0, 260),
    [live?.events, mode],
  );

  const setLiveTactics = (change: Partial<{ mentality: string; passing: string; pressing: string }>) => {
    if (!live || !live.paused || live.finished || touchlineBusy) return;
    const next = {
      mentality: change.mentality ?? live.userTactics.mentality,
      passing: change.passing ?? live.userTactics.passing,
      pressing: change.pressing ?? live.userTactics.pressing,
    };
    setTouchlineBusy(true);
    void run(() => commands.setLiveTactics(next)).finally(() => setTouchlineBusy(false));
  };

  const makeSubstitution = () => {
    if (!live || selectedOff === null || selectedOn === null || touchlineBusy) return;
    setTouchlineBusy(true);
    void run(() => commands.substituteLive({ playerOff: selectedOff, playerOn: selectedOn }))
      .then((next) => {
        if (next) {
          setSelectedOff(null);
          setSelectedOn(null);
        }
      })
      .finally(() => setTouchlineBusy(false));
  };

  if (loading && !live) {
    return (
      <Panel title="MATCHDAY" className="h-full">
        <LoadingBlock label="BUILDING THE TEAM SHEETS" />
      </Panel>
    );
  }

  if (!live) {
    return (
      <Panel title="MATCHDAY" className="h-full">
        <div className="p-4">
          <ErrorBlock message={error ?? "The live match could not start."} />
          <div className="mt-3 flex gap-2">
            <button
              type="button"
              onClick={() => onNavigate({ kind: "fixtures" })}
              className="h-7 border border-line bg-ink-850 px-3 text-[10px] tracking-[0.1em] text-muted hover:border-mint/40 hover:text-mint"
            >
              BACK TO FIXTURES
            </button>
            <button
              type="button"
              onClick={() => window.location.reload()}
              className="h-7 border border-mint/40 bg-mint/10 px-3 text-[10px] tracking-[0.1em] text-mint hover:bg-mint/20"
            >
              RELOAD
            </button>
          </div>
        </div>
      </Panel>
    );
  }

  const userTeam = live.userSide === "home" ? live.home : live.away;
  const opponent = live.userSide === "home" ? live.away : live.home;
  const userOnPitch = userTeam.players.filter((player) => player.onPitch);
  const userBench = userTeam.players.filter(
    (player) => player.onBench && !player.sentOff,
  );
  const scoreLocked = live.finished || live.committed;

  return (
    <div className="relative flex h-full min-h-0 flex-col gap-2 overflow-y-auto pr-0.5">
      {goalFlash ? (
        <div
          className="goal-flash pointer-events-none absolute inset-x-0 top-0 z-30 flex h-[92px] flex-col items-center justify-center border-b-2 border-white/30 text-center"
          style={{
            background: `linear-gradient(100deg, ${goalFlash.team.primaryColor} 0%, ${goalFlash.team.secondaryColor} 62%, ${goalFlash.team.primaryColor} 100%)`,
          }}
        >
          <p className="text-[11px] font-bold tracking-[0.5em] text-white/80 drop-shadow">
            GOAL · {goalFlash.minute}'
          </p>
          <p className="mt-0.5 text-3xl font-black tracking-[0.08em] text-white drop-shadow-[0_2px_8px_rgba(0,0,0,0.85)]">
            {goalFlash.team.name.toUpperCase()}
          </p>
          <p className="mt-0.5 text-[11px] font-semibold tracking-[0.16em] text-white/90">
            {goalFlash.scorer} · {goalFlash.score}
          </p>
        </div>
      ) : null}

      {error ? <ErrorBlock message={error} /> : null}

      <Scoreboard live={live} />
      <ControlBar
        live={live}
        speed={speed}
        mode={mode}
        onSpeed={setSpeed}
        onMode={setMode}
        onTogglePause={togglePause}
        onInstant={() => {
          instantTriggered.current = true;
          void run(() => commands.instantResultLiveMatch());
        }}
      />

      <div className="grid min-h-0 flex-1 gap-2 xl:grid-cols-[minmax(0,1.12fr)_minmax(0,0.88fr)]">
        <Panel
          className="min-h-[320px]"
          title={`COMMENTARY · ${MODES.find((entry) => entry.value === mode)?.label ?? ""}`}
          right={
            <span className="text-[9px] tracking-[0.1em] text-faint">
              {mode === "full" ? "EVERY EVENT" : mode === "highlights" ? "KEY MOMENTS" : "RESULT ONLY"}
            </span>
          }
          bodyClassName="min-h-0 overflow-y-auto"
        >
          {feed.length === 0 ? (
            <div className="flex h-full min-h-40 items-center justify-center px-4 text-center text-[10px] tracking-[0.14em] text-faint">
              {mode === "instant"
                ? "INSTANT RESULT SELECTED — THE SIMULATION IS RUNNING."
                : "WAITING FOR THE FIRST MOMENT…"}
            </div>
          ) : (
            <div className="flex flex-col">
              {feed.map((event) => {
                const line = commentaryFor(event, live.home, live.away);
                return (
                  <div
                    key={event.id}
                    className={cn(
                      "flex items-start gap-2 border-b px-2.5 py-1.5 text-[11px] leading-snug",
                      TONE_CLASS[line.tone],
                    )}
                  >
                    <span className="w-8 shrink-0 text-right text-[9px] tabnum text-faint">
                      {event.minute}'
                    </span>
                    <span
                      className={cn(
                        "mt-[1px] inline-flex h-[15px] min-w-[48px] shrink-0 items-center justify-center border px-1 text-[8px] font-semibold tracking-[0.06em]",
                        TONE_LABEL[line.tone],
                      )}
                    >
                      {line.label ?? "PLAY"}
                    </span>
                    <span className={cn("min-w-0 text-paper/90", line.tone === "goal" && "font-semibold text-paper")}>
                      {line.text}
                    </span>
                  </div>
                );
              })}
            </div>
          )}
        </Panel>

        <div className="flex min-h-0 flex-col gap-2">
          <Panel title="PITCH ZONE" bodyClassName="p-2.5">
            <PitchZone live={live} />
          </Panel>
          <Panel title="MATCH STATS" bodyClassName="p-2.5">
            <MatchStats live={live} />
          </Panel>
          <Panel
            title={`PLAYER RATINGS · ${userTeam.shortName} v ${opponent.shortName}`}
            className="min-h-[220px]"
            bodyClassName="min-h-0 overflow-y-auto"
          >
            <div className="grid grid-cols-1 gap-1 sm:grid-cols-2">
              <RatingsColumn team={live.home} userSide={live.userSide === "home"} />
              <RatingsColumn team={live.away} userSide={live.userSide === "away"} />
            </div>
          </Panel>
        </div>
      </div>

      <Panel
        title="TOUCHLINE"
        right={
          <span className="text-[9px] tracking-[0.1em] text-faint">
            {scoreLocked
              ? "MATCH COMPLETE"
              : live.paused
                ? live.minute === 45
                  ? "HALF TIME — CHANGES ALLOWED"
                  : "PAUSED — CHANGES APPLY NEXT MINUTE"
                : "PRESS SPACE TO PAUSE"}
          </span>
        }
        bodyClassName="p-2.5"
      >
        <div className="grid gap-2 lg:grid-cols-[minmax(0,0.9fr)_minmax(0,1.1fr)]">
          <div className="flex flex-col gap-2">
            <TacticsControls live={live} busy={touchlineBusy} onChange={setLiveTactics} />
            <div className="flex items-center justify-between border-t border-line-soft pt-2 text-[10px]">
              <span className="tracking-[0.12em] text-faint">SUBSTITUTIONS</span>
              <span className="tabnum text-muted">
                {live.maxSubstitutions - live.substitutionsLeft} / {live.maxSubstitutions} used
              </span>
            </div>
          </div>
          <SubstitutionDesk
            live={live}
            disabled={
              !live.paused || scoreLocked || live.substitutionsLeft === 0 || touchlineBusy
            }
            selectedOff={selectedOff}
            selectedOn={selectedOn}
            onSelectOff={setSelectedOff}
            onSelectOn={setSelectedOn}
            onConfirm={makeSubstitution}
            onPitch={userOnPitch}
            bench={userBench}
          />
        </div>
      </Panel>

      {scoreLocked ? (
        <div className="flex flex-wrap items-center justify-between gap-2 border border-mint/30 bg-mint/[0.055] px-3 py-2">
          <div>
            <p className="text-[10px] font-semibold tracking-[0.16em] text-mint">
              FULL TIME · {live.home.name} {live.home.score}–{live.away.score} {live.away.name}
            </p>
            <p className="mt-0.5 text-[9px] text-faint">
              Result, player ratings, and match stats are committed and saved to SQLite.
            </p>
          </div>
          <div className="flex gap-2">
            <button
              type="button"
              onClick={() => onNavigate({ kind: "match", fixtureId: live.fixtureId })}
              className="h-7 border border-line bg-ink-850 px-3 text-[10px] tracking-[0.1em] text-muted hover:border-mint/40 hover:text-mint"
            >
              MATCH REPORT
            </button>
            <button
              type="button"
              onClick={() => {
                onFinished();
                onNavigate({ kind: "fixtures" });
              }}
              className="h-7 border border-mint/50 bg-mint/15 px-3 text-[10px] font-semibold tracking-[0.1em] text-mint hover:bg-mint/25"
            >
              CONTINUE CAREER
            </button>
          </div>
        </div>
      ) : null}
    </div>
  );
}

function Scoreboard({ live }: { live: LiveMatch }) {
  const status = live.finished
    ? "FULL TIME"
    : live.minute === 45
      ? "HALF TIME"
      : live.paused
        ? "PAUSED"
        : "LIVE";
  return (
    <Panel bodyClassName="p-0">
      <div className="grid grid-cols-[1fr_auto_1fr] items-center gap-2 px-4 py-3">
        <TeamHeader team={live.home} side="home" />
        <div className="flex min-w-[150px] flex-col items-center gap-1">
          <p className="text-4xl font-bold tabnum tracking-[0.04em] text-paper">
            {live.home.score}
            <span className="mx-2 text-faint">–</span>
            {live.away.score}
          </p>
          <div className="flex items-center gap-2">
            <span
              className={cn(
                "inline-flex h-[18px] items-center border px-1.5 text-[8px] font-semibold tracking-[0.12em]",
                live.finished
                  ? "border-line bg-ink-850 text-muted"
                  : live.paused
                    ? "border-gold/45 bg-gold/10 text-gold"
                    : "border-mint/45 bg-mint/10 text-mint",
              )}
            >
              {status}
            </span>
            <span className="text-[10px] tabnum text-muted">
              {live.finished ? "90'" : `${live.minute}'`}
            </span>
          </div>
        </div>
        <TeamHeader team={live.away} side="away" />
      </div>
      <div className="flex flex-wrap items-center justify-center gap-x-5 gap-y-1 border-t border-line-soft px-3 py-1.5 text-[9px] tracking-[0.1em] text-faint">
        <span>{live.leagueName.toUpperCase()}</span>
        <span>MATCHDAY {live.matchday}</span>
        <span>{formatDate(live.dateIso).toUpperCase()}</span>
        <span>{live.venue.toUpperCase()}</span>
      </div>
    </Panel>
  );
}

function TeamHeader({ team, side }: { team: LiveTeam; side: "home" | "away" }) {
  return (
    <div
      className={cn(
        "flex min-w-0 items-center gap-2",
        side === "home" ? "justify-start text-left" : "justify-end text-right",
      )}
    >
      {side === "away" ? <span className="hidden text-[9px] tabnum text-faint sm:block">{team.shortName}</span> : null}
      <div className={cn("min-w-0", side === "away" && "order-first")}>
        <p className="truncate text-sm font-semibold text-paper">{team.name}</p>
        <p className="text-[9px] tracking-[0.1em] text-faint">
          {team.isUser ? "YOUR CLUB" : "OPPOSITION"}
        </p>
      </div>
      <Crest
        primary={team.primaryColor}
        secondary={team.secondaryColor}
        size={32}
        label={team.name}
      />
      {side === "home" ? <span className="hidden text-[9px] tabnum text-faint sm:block">{team.shortName}</span> : null}
    </div>
  );
}

function ControlBar({
  live,
  speed,
  mode,
  onSpeed,
  onMode,
  onTogglePause,
  onInstant,
}: {
  live: LiveMatch;
  speed: Speed;
  mode: CommentaryMode;
  onSpeed: (value: Speed) => void;
  onMode: (value: CommentaryMode) => void;
  onTogglePause: () => void;
  onInstant: () => void;
}) {
  const locked = live.finished || live.committed;
  return (
    <div className="flex flex-wrap items-center gap-2 border border-line bg-ink-900 px-2 py-1.5">
      <button
        type="button"
        onClick={onTogglePause}
        disabled={locked}
        className={cn(
          "flex h-7 min-w-[92px] items-center justify-center gap-2 border px-3 text-[10px] font-semibold tracking-[0.12em] disabled:opacity-40",
          live.paused || locked
            ? "border-mint/45 bg-mint/10 text-mint"
            : "border-gold/45 bg-gold/10 text-gold",
        )}
      >
        {locked ? "FULL TIME" : live.paused ? "▶ PLAY" : "❚❚ PAUSE"}
        <span className="text-[8px] tracking-[0.08em] opacity-70">SPACE</span>
      </button>

      <Segmented
        label="SPEED"
        values={(["slow", "normal", "fast", "veryFast"] as const).map((value) => ({
          value,
          label: SPEEDS[value].label,
        }))}
        active={speed}
        onChange={(value) => onSpeed(value as Speed)}
      />
      <Segmented
        label="COMMENTARY"
        values={MODES.map((entry) => ({ value: entry.value, label: entry.label }))}
        active={mode}
        onChange={(value) => onMode(value as CommentaryMode)}
      />
      <button
        type="button"
        onClick={onInstant}
        disabled={locked}
        className="ml-auto h-7 border border-line bg-ink-850 px-2.5 text-[9px] tracking-[0.1em] text-muted hover:border-gold/40 hover:text-gold disabled:opacity-40"
      >
        SIMULATE TO FULL TIME
      </button>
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
      <span className="text-[8px] tracking-[0.14em] text-faint">{label}</span>
      <div className="flex items-center">
        {values.map((entry) => (
          <button
            key={entry.value}
            type="button"
            onClick={() => onChange(entry.value)}
            className={cn(
              "-ml-px h-7 border px-2 text-[9px] tracking-[0.06em] first:ml-0",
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

function PitchZone({ live }: { live: LiveMatch }) {
  const length = Math.max(0, Math.min(4, live.ball.zoneLength));
  const lane = Math.max(0, Math.min(2, live.ball.zoneLane));
  const possessionTeam = live.ball.possession === "home" ? live.home : live.away;
  const third = length <= 1 ? "HOME THIRD" : length === 2 ? "MIDDLE THIRD" : "AWAY THIRD";
  const marker = 8 + (length / 4) * 84;

  return (
    <div className="flex flex-col gap-2">
      <div className="relative h-[148px] overflow-hidden border border-[#3d5a46] bg-[#0b2215]">
        <div className="absolute inset-y-2 left-2 w-6 border border-line/70" />
        <div className="absolute inset-y-2 right-2 w-6 border border-line/70" />
        <div className="absolute left-1/2 top-0 h-full w-px bg-line/50" />
        <div className="absolute left-1/2 top-1/2 h-10 w-10 -translate-x-1/2 -translate-y-1/2 rounded-full border border-line/50" />
        <div
          className="relative grid h-full w-full"
          style={{
            gridTemplateColumns: "repeat(5, minmax(0, 1fr))",
            gridTemplateRows: "repeat(3, minmax(0, 1fr))",
          }}
        >
          {Array.from({ length: 15 }, (_, index) => (
            <div key={index} className="border border-white/[0.035]" />
          ))}
        </div>
        <div
          className="absolute z-10 flex h-4 w-4 items-center justify-center rounded-full border-2 border-white shadow-[0_0_12px_rgba(255,255,255,0.7)]"
          style={{
            left: `calc(${((length + 0.5) / 5) * 100}% - 8px)`,
            top: `calc(${((lane + 0.5) / 3) * 100}% - 8px)`,
            backgroundColor: possessionTeam.primaryColor,
          }}
          title={`Ball in zone L${length} / W${lane}`}
        />
        <span className="absolute bottom-1 left-2 text-[8px] tracking-[0.12em] text-white/35">
          HOME GOAL
        </span>
        <span className="absolute bottom-1 right-2 text-[8px] tracking-[0.12em] text-white/35">
          AWAY GOAL
        </span>
      </div>
      <div>
        <div className="flex items-center justify-between text-[8px] tracking-[0.12em] text-faint">
          <span>OWN THIRD</span>
          <span className="text-muted">{third}</span>
          <span>ATTACKING THIRD</span>
        </div>
        <div className="relative mt-1 h-[8px] bg-ink-800">
          <div className="absolute inset-y-0 left-0 w-1/3 border-r border-ink-950 bg-white/5" />
          <div className="absolute inset-y-0 left-2/3 w-1/3 border-l border-ink-950 bg-ink-700/50" />
          <div
            className="absolute top-1/2 z-10 h-[12px] w-[3px] -translate-x-1/2 -translate-y-1/2"
            style={{ left: `${marker}%`, backgroundColor: possessionTeam.primaryColor }}
          />
        </div>
      </div>
    </div>
  );
}

function MatchStats({ live }: { live: LiveMatch }) {
  return (
    <div className="flex flex-col gap-1">
      <StatRow
        label="POSSESSION"
        home={`${(live.stats.possessionHome ?? 50).toFixed(0)}%`}
        away={`${(live.stats.possessionAway ?? 50).toFixed(0)}%`}
        homeShare={(live.stats.possessionHome ?? 50) / 100}
      />
      <StatRow label="SHOTS" home={live.stats.home.shots} away={live.stats.away.shots} />
      <StatRow
        label="ON TARGET"
        home={live.stats.home.shotsOnTarget}
        away={live.stats.away.shotsOnTarget}
      />
      <StatRow label="FOULS" home={live.stats.home.fouls} away={live.stats.away.fouls} />
      <StatRow
        label="EXPECTED GOALS"
        home={(live.stats.home.xg ?? 0).toFixed(2)}
        away={(live.stats.away.xg ?? 0).toFixed(2)}
      />
      <StatRow label="SAVES" home={live.stats.home.saves} away={live.stats.away.saves} />
    </div>
  );
}

function StatRow({
  label,
  home,
  away,
  homeShare,
}: {
  label: string;
  home: number | string;
  away: number | string;
  homeShare?: number;
}) {
  const numericHome = typeof home === "number" ? home : Number.parseFloat(home) || 0;
  const numericAway = typeof away === "number" ? away : Number.parseFloat(away) || 0;
  const total = numericHome + numericAway;
  const share = homeShare ?? (total === 0 ? 0.5 : numericHome / total);
  return (
    <div>
      <div className="flex items-center justify-between text-[9px]">
        <span className="w-9 text-left tabnum text-paper">{home}</span>
        <span className="tracking-[0.1em] text-faint">{label}</span>
        <span className="w-9 text-right tabnum text-paper">{away}</span>
      </div>
      <div className="mt-0.5 flex h-[4px] gap-0.5">
        <div className="flex flex-1 justify-end bg-ink-800">
          <div className="h-full bg-mint/70" style={{ width: `${share * 100}%` }} />
        </div>
        <div className="flex flex-1 bg-ink-800">
          <div className="h-full bg-danger/60" style={{ width: `${(1 - share) * 100}%` }} />
        </div>
      </div>
    </div>
  );
}

function RatingsColumn({ team, userSide }: { team: LiveTeam; userSide: boolean }) {
  // Everyone who has appeared keeps a rating; unused substitutes stay hidden.
  const players = team.players.filter((player) => player.rating !== null);
  return (
    <div className={cn("min-w-0 border", userSide ? "border-mint/25" : "border-line")}>
      <div className="flex items-center justify-between border-b border-line-soft bg-ink-850 px-2 py-1">
        <span className="truncate text-[9px] font-semibold tracking-[0.12em] text-muted">
          {team.name.toUpperCase()}
        </span>
        <span className="text-[10px] font-semibold tabnum text-paper">{team.score}</span>
      </div>
      <div className="divide-y divide-line-soft/50">
        {players.map((player) => (
          <PlayerRatingRow key={player.id} player={player} />
        ))}
      </div>
    </div>
  );
}

function PlayerRatingRow({ player }: { player: LivePlayer }) {
  return (
    <div className="flex h-[26px] items-center gap-1.5 px-1.5 text-[10px]">
      <PositionBadge code={player.position} group={player.positionGroup} className="min-w-[26px] px-0.5" />
      <span className="min-w-0 flex-1 truncate text-paper/90">
        {player.name}
        {player.yellowCards > 0 ? <span className="ml-1 text-gold">■</span> : null}
        {player.sentOff ? <span className="ml-1 text-danger">OFF</span> : null}
        {player.injured ? <span className="ml-1 text-danger">+</span> : null}
      </span>
      <ConditionBar value={Math.round(player.stamina ?? 0)} showValue={false} className="scale-90" />
      <span className={cn("w-7 text-right tabnum", ratingClass(player.rating ?? 0))}>
        {player.rating == null ? "—" : player.rating.toFixed(1)}
      </span>
    </div>
  );
}

function TacticsControls({
  live,
  busy,
  onChange,
}: {
  live: LiveMatch;
  busy: boolean;
  onChange: (change: Partial<{ mentality: string; passing: string; pressing: string }>) => void;
}) {
  const locked = !live.paused || live.finished || live.committed || busy;
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-center justify-between">
        <span className="text-[9px] tracking-[0.12em] text-faint">IN-MATCH INSTRUCTIONS</span>
        <span className="text-[9px] tabnum text-muted">{live.userTactics.formation}</span>
      </div>
      <div className={cn("flex flex-col gap-1.5", locked && "opacity-50")}>
        {(
          [
            ["MENTALITY", "mentality", MENTALITIES, live.userTactics.mentality],
            ["PASSING", "passing", PASSING, live.userTactics.passing],
            ["PRESSING", "pressing", PRESSING, live.userTactics.pressing],
          ] as const
        ).map(([label, key, values, active]) => (
          <div key={key} className="flex items-center gap-2">
            <span className="w-[62px] shrink-0 text-[8px] tracking-[0.12em] text-faint">{label}</span>
            <div className="flex min-w-0 flex-wrap items-center">
              {values.map((value) => (
                <button
                  key={value}
                  type="button"
                  disabled={locked}
                  onClick={() => onChange({ [key]: value })}
                  className={cn(
                    "-ml-px h-6 border px-2 text-[8px] uppercase tracking-[0.06em] first:ml-0",
                    active === value ? "segmented-active relative z-10" : "segmented",
                  )}
                >
                  {value}
                </button>
              ))}
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}

function SubstitutionDesk({
  live,
  disabled,
  selectedOff,
  selectedOn,
  onSelectOff,
  onSelectOn,
  onConfirm,
  onPitch,
  bench,
}: {
  live: LiveMatch;
  disabled: boolean;
  selectedOff: number | null;
  selectedOn: number | null;
  onSelectOff: (id: number | null) => void;
  onSelectOn: (id: number | null) => void;
  onConfirm: () => void;
  onPitch: LivePlayer[];
  bench: LivePlayer[];
}) {
  return (
    <div className="grid gap-2 sm:grid-cols-[1fr_1fr_auto]">
      <SubList
        title="ON THE PITCH"
        players={onPitch}
        selected={selectedOff}
        onSelect={(id) => onSelectOff(selectedOff === id ? null : id)}
        disabled={disabled}
      />
      <SubList
        title="BENCH"
        players={bench}
        selected={selectedOn}
        onSelect={(id) => onSelectOn(selectedOn === id ? null : id)}
        disabled={disabled}
        empty="No fit substitutes left."
      />
      <div className="flex flex-col justify-end gap-1">
        <p className="text-[8px] tracking-[0.08em] text-faint">
          {disabled
            ? live.finished
              ? "MATCH COMPLETE"
              : live.substitutionsLeft === 0
                ? "ALL SUBSTITUTIONS USED"
                : "PAUSE TO CHANGE"
            : `${live.substitutionsLeft} SUBSTITUTION${live.substitutionsLeft === 1 ? "" : "S"} LEFT`}
        </p>
        <button
          type="button"
          onClick={onConfirm}
          disabled={disabled || selectedOff === null || selectedOn === null}
          className="h-7 min-w-[104px] border border-mint/45 bg-mint/10 px-2 text-[9px] font-semibold tracking-[0.1em] text-mint hover:bg-mint/20 disabled:opacity-40"
        >
          MAKE SUBSTITUTION
        </button>
      </div>
    </div>
  );
}

function SubList({
  title,
  players,
  selected,
  onSelect,
  disabled,
  empty = "Nobody available.",
}: {
  title: string;
  players: LivePlayer[];
  selected: number | null;
  onSelect: (id: number) => void;
  disabled: boolean;
  empty?: string;
}) {
  return (
    <div className="min-w-0 border border-line">
      <div className="border-b border-line-soft bg-ink-850 px-2 py-1 text-[8px] tracking-[0.12em] text-faint">
        {title} · {players.length}
      </div>
      <div className="max-h-[92px] overflow-y-auto">
        {players.length === 0 ? (
          <p className="px-2 py-2 text-[9px] text-faint">{empty}</p>
        ) : (
          players.map((player) => (
            <button
              key={player.id}
              type="button"
              disabled={disabled}
              onClick={() => onSelect(player.id)}
              className={cn(
                "flex h-[24px] w-full items-center gap-1.5 px-1.5 text-left text-[9px]",
                selected === player.id
                  ? "bg-mint/15 text-mint"
                  : "text-muted hover:bg-ink-850 hover:text-paper",
                disabled && "opacity-60",
              )}
            >
              <span className="w-7 shrink-0 text-[8px] tabnum text-faint">{player.position}</span>
              <span className="min-w-0 flex-1 truncate">{player.name}</span>
              <span className="w-8 text-right tabnum text-faint">
                {player.rating == null ? "—" : player.rating.toFixed(1)}
              </span>
            </button>
          ))
        )}
      </div>
    </div>
  );
}
