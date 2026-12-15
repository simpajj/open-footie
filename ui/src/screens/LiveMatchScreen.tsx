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
import type { LiveEvent, LiveMatch, LivePlayer, LiveTeam } from "../lib/models";

type Speed = "slow" | "normal" | "fast" | "veryFast";
type TouchlineTab = "team" | "opposition" | "tactics";

const SPEEDS: Record<Speed, { label: string; interval: number; minutes: number }> = {
  slow: { label: "Slow", interval: 820, minutes: 1 },
  normal: { label: "Normal", interval: 380, minutes: 1 },
  fast: { label: "Fast", interval: 200, minutes: 2 },
  veryFast: { label: "Very fast", interval: 90, minutes: 4 },
};

const MODES: Array<{ value: CommentaryMode; label: string }> = [
  { value: "full", label: "Full" },
  { value: "highlights", label: "Key Highlights" },
];

const FORMATIONS = ["4-4-2", "4-3-3", "3-5-2", "4-2-3-1"] as const;
const MENTALITIES = ["defensive", "balanced", "attacking", "overload"] as const;
const PASSING = ["short", "mixed", "direct"] as const;
const PRESSING = ["low", "normal", "high"] as const;

const TONE_DOT: Record<CommentaryTone, string> = {
  goal: "bg-mint",
  chance: "bg-gold",
  save: "bg-info",
  card: "bg-warn",
  sub: "bg-muted",
  whistle: "bg-paper",
  info: "bg-faint",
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

type GoalFlash = {
  team: LiveTeam;
  scorer: string;
  minute: number;
  score: string;
};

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
  const [tab, setTab] = useState<TouchlineTab>("team");
  const [selectedOff, setSelectedOff] = useState<number | null>(null);
  const [selectedOn, setSelectedOn] = useState<number | null>(null);
  const [touchlineBusy, setTouchlineBusy] = useState(false);
  const [clockHold, setClockHold] = useState(false);
  const [confirmFullTime, setConfirmFullTime] = useState(false);
  const [goalFlash, setGoalFlash] = useState<GoalFlash | null>(null);

  const advancing = useRef(false);
  const notifiedRef = useRef(false);
  const autoPausedForSub = useRef(false);
  const scoreRef = useRef({ home: 0, away: 0, initialised: false });
  const requestSeq = useRef(0);
  const appliedSeq = useRef(0);

  // Commands share one monotonic sequence. A slow tick response can never
  // overwrite a newer pause, substitution, tactics, or full-time snapshot.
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
    setGoalFlash(null);
    setConfirmFullTime(false);
    notifiedRef.current = false;
    autoPausedForSub.current = false;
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
  // clears the stale Matchday banner even if the manager stays on the final screen.
  useEffect(() => {
    if (!live?.committed || notifiedRef.current) return;
    notifiedRef.current = true;
    onFinished();
  }, [live?.committed, onFinished]);

  // The match clock. A tick never overlaps another, and a paused/finished match
  // leaves no interval behind. `clockHold` closes the gap between a substitution
  // click and the backend confirming the pause.
  useEffect(() => {
    if (!live || live.paused || live.finished || live.committed || clockHold) {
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
  }, [live?.paused, live?.finished, live?.committed, clockHold, speed, live !== null, run]);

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
    // Keep the clock frozen while the manager is choosing a substitution.
    // Cancel clears the selection and resumes if the pause was automatic.
    if (live.paused && selectedOff !== null) return;
    if (live.paused) {
      void run(() => commands.resumeLiveMatch());
    } else {
      void run(() => commands.pauseLiveMatch());
    }
  }, [live, run, selectedOff]);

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

  const setLiveTactics = (
    change: Partial<{ formation: string; mentality: string; passing: string; pressing: string }>,
  ) => {
    if (!live || live.finished || live.committed || touchlineBusy) return;
    const next = {
      formation: change.formation ?? live.userTactics.formation,
      mentality: change.mentality ?? live.userTactics.mentality,
      passing: change.passing ?? live.userTactics.passing,
      pressing: change.pressing ?? live.userTactics.pressing,
    };
    setTouchlineBusy(true);
    void run(() => commands.setLiveTactics(next)).finally(() => setTouchlineBusy(false));
  };

  const selectSubstitutionOff = (playerId: number) => {
    if (!live || live.finished || live.committed || touchlineBusy) return;
    if (live.substitutionsLeft === 0) return;
    if (selectedOff === playerId) {
      cancelSubstitution();
      return;
    }
    setSelectedOff(playerId);
    setSelectedOn(null);
    if (!live.paused) {
      autoPausedForSub.current = true;
      setClockHold(true);
      setTouchlineBusy(true);
      void run(() => commands.pauseLiveMatch()).finally(() => {
        setClockHold(false);
        setTouchlineBusy(false);
      });
    }
  };

  const cancelSubstitution = () => {
    setSelectedOff(null);
    setSelectedOn(null);
    if (autoPausedForSub.current && live && !live.finished && !live.committed && live.minute !== 45) {
      autoPausedForSub.current = false;
      void run(() => commands.resumeLiveMatch());
    } else {
      autoPausedForSub.current = false;
    }
  };

  const confirmSubstitution = () => {
    if (!live || selectedOff === null || selectedOn === null || touchlineBusy) return;
    const shouldResume =
      autoPausedForSub.current && !live.finished && !live.committed && live.minute !== 45;
    autoPausedForSub.current = false;
    setTouchlineBusy(true);
    void run(() =>
      commands.substituteLive({ playerOff: selectedOff, playerOn: selectedOn }),
    )
      .then((next) => {
        if (!next) return;
        setSelectedOff(null);
        setSelectedOn(null);
        if (shouldResume && !next.finished && !next.committed) {
          void run(() => commands.resumeLiveMatch());
        }
      })
      .finally(() => setTouchlineBusy(false));
  };

  const simulateToFullTime = () => {
    if (!live || live.finished || live.committed) return;
    setConfirmFullTime(false);
    setClockHold(true);
    setTouchlineBusy(true);
    void run(() => commands.instantResultLiveMatch()).finally(() => {
      setClockHold(false);
      setTouchlineBusy(false);
    });
  };

  if (loading && !live) {
    return (
      <Panel title="Matchday" className="h-full">
        <LoadingBlock label="Building the team sheets" />
      </Panel>
    );
  }

  if (!live) {
    return (
      <Panel title="Matchday" className="h-full">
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
  const userBench = userTeam.players.filter((player) => player.onBench && !player.sentOff);
  const scoreLocked = live.finished || live.committed;
  const substitutionsUsed = live.maxSubstitutions - live.substitutionsLeft;

  return (
    <div className="relative flex h-full min-h-0 flex-col gap-2 overflow-y-auto pr-0.5 xl:overflow-hidden">
      {error ? <ErrorBlock message={error} /> : null}

      <Scoreboard live={live} />

      <LiveCommentaryBanner live={live} goalFlash={goalFlash} />

      <ControlBar
        live={live}
        speed={speed}
        mode={mode}
        onSpeed={setSpeed}
        onMode={setMode}
        onTogglePause={togglePause}
        onSimulate={() => setConfirmFullTime(true)}
        subSelectionActive={selectedOff !== null}
      />

      <div className="grid min-h-0 gap-2 xl:flex-1 xl:grid-cols-[minmax(0,1.12fr)_minmax(0,0.88fr)]">
        <div className="flex min-h-0 flex-col gap-2">
          <PitchZoneStrip live={live} />
          <Panel
            title="Match events"
            className="min-h-[240px] xl:min-h-0 xl:flex-1"
            right={
              <span className="text-[9px] tracking-[0.1em] text-faint">
                {mode === "full" ? "Shots & key moments" : "Key moments only"}
              </span>
            }
            bodyClassName="min-h-0 overflow-y-auto"
          >
            {feed.length === 0 ? (
              <div className="flex h-full min-h-40 items-center justify-center px-4 text-center text-[10px] tracking-[0.14em] text-faint">
                WAITING FOR THE FIRST KEY MOMENT…
              </div>
            ) : (
              <EventsFeed live={live} feed={feed} />
            )}
          </Panel>
        </div>

        <div className="flex min-h-0 flex-col gap-2">
          <Panel title="Match stats" bodyClassName="p-2.5">
            <MatchStats live={live} />
          </Panel>
          <TouchlinePanel
            live={live}
            tab={tab}
            onTab={setTab}
            opponent={opponent}
            userOnPitch={userOnPitch}
            userBench={userBench}
            substitutionsUsed={substitutionsUsed}
            selectedOff={selectedOff}
            selectedOn={selectedOn}
            busy={touchlineBusy}
            onSelectOff={selectSubstitutionOff}
            onSelectOn={(id) => setSelectedOn(selectedOn === id ? null : id)}
            onConfirm={confirmSubstitution}
            onCancel={cancelSubstitution}
            onTactics={setLiveTactics}
          />
        </div>
      </div>

      {scoreLocked ? (
        <div className="flex flex-wrap items-center justify-between gap-2 border border-mint/30 bg-mint/[0.055] px-3 py-2">
          <div>
            <p className="text-[10px] font-semibold tracking-[0.16em] text-mint">
              FULL TIME · {live.home.name} {live.home.score}–{live.away.score} {live.away.name}
            </p>
            <p className="mt-0.5 text-[9px] text-faint">
              Result, player ratings, and match stats are final.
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

      {confirmFullTime ? (
        <ConfirmDialog
          title="Simulate to full time?"
          body="The rest of the match will be played instantly. Goals, cards, ratings, and the final result will be committed to your career."
          confirmLabel="Simulate match"
          onCancel={() => setConfirmFullTime(false)}
          onConfirm={simulateToFullTime}
        />
      ) : null}
    </div>
  );
}

function Scoreboard({ live }: { live: LiveMatch }) {
  const status = live.finished
    ? "Full time"
    : live.minute === 45
      ? "Half time"
      : live.paused
        ? "Paused"
        : "Live";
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
      {live.home.score + live.away.score > 0 ? <GoalScorers live={live} /> : null}
      <div className="flex flex-wrap items-center justify-center gap-x-5 gap-y-1 border-t border-line-soft px-3 py-1.5 text-[9px] tracking-[0.1em] text-faint">
        <span className="text-muted">{live.home.shortName} v {live.away.shortName}</span>
        <span>{live.leagueName.toUpperCase()}</span>
        <span>MATCHDAY {live.matchday}</span>
        <span className="tabnum">{formatDate(live.dateIso)}</span>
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
      {side === "home" ? (
        <Crest
          primary={team.primaryColor}
          secondary={team.secondaryColor}
          size={32}
          label={team.name}
        />
      ) : null}
      <div className="min-w-0">
        <p className="truncate text-sm font-semibold text-paper">{team.name}</p>
        <p className="text-[9px] tracking-[0.1em] text-faint">
          {team.isUser ? "Your club" : side === "home" ? "Home" : "Away"}
        </p>
      </div>
      {side === "away" ? (
        <Crest
          primary={team.primaryColor}
          secondary={team.secondaryColor}
          size={32}
          label={team.name}
        />
      ) : null}
    </div>
  );
}

function GoalScorers({ live }: { live: LiveMatch }) {
  const homeGoals = goalsFor(live, "home");
  const awayGoals = goalsFor(live, "away");
  return (
    <div className="grid grid-cols-2 gap-3 border-t border-line-soft px-4 py-1.5 text-[9px] leading-relaxed">
      <GoalList goals={homeGoals} align="left" />
      <GoalList goals={awayGoals} align="right" />
    </div>
  );
}

function goalsFor(live: LiveMatch, side: "home" | "away"): LiveEvent[] {
  return live.events.filter((event) => event.kind === "goal" && event.side === side);
}

function GoalList({ goals, align }: { goals: LiveEvent[]; align: "left" | "right" }) {
  return (
    <div className={cn("min-w-0", align === "right" ? "text-right" : "text-left")}>
      {goals.map((goal) => (
        <span key={goal.id} className="mr-2 inline-block whitespace-nowrap text-muted">
          <span className="text-paper">{goal.actorName ?? "Goal"}</span>{" "}
          <span className="tabnum text-faint">{goal.minute}'</span>
        </span>
      ))}
    </div>
  );
}

function LiveCommentaryBanner({
  live,
  goalFlash,
}: {
  live: LiveMatch;
  goalFlash: GoalFlash | null;
}) {
  const possessionTeam = live.ball.possession === "home" ? live.home : live.away;
  const activeTeam = goalFlash?.team ?? possessionTeam;
  const textColor = readableText(activeTeam.primaryColor);
  const latest = live.events[live.events.length - 1];
  const line = latest ? commentaryFor(latest, live.home, live.away) : null;

  return (
    <section
      className={cn(
        "relative shrink-0 overflow-hidden rounded-md border border-white/10 px-3.5 py-2.5",
        goalFlash && "goal-celebration",
      )}
      style={{
        color: textColor,
        backgroundColor: activeTeam.primaryColor,
        backgroundImage: `linear-gradient(0deg, ${activeTeam.secondaryColor} 0 3px, transparent 3px), linear-gradient(90deg, rgba(7, 10, 14, 0.2), rgba(7, 10, 14, 0))`,
      }}
      aria-live="polite"
    >
      <div className="flex items-center justify-between gap-3">
        <div className="flex min-w-0 items-center gap-2">
          <Crest
            primary={activeTeam.primaryColor}
            secondary={activeTeam.secondaryColor}
            size={20}
            label={activeTeam.name}
          />
          <span className="truncate text-[9px] font-semibold tracking-[0.16em] opacity-80">
            {goalFlash ? "GOAL" : possessionTeam.name.toUpperCase()}
          </span>
        </div>
        <span className="shrink-0 text-[9px] tabnum opacity-80">
          {goalFlash ? `${goalFlash.minute}' · ${goalFlash.score}` : `${live.minute}'`}
        </span>
      </div>

      {goalFlash ? (
        <div className="mt-1 flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
          <span className="text-[18px] font-black tracking-[0.08em]">
            {goalFlash.team.name.toUpperCase()}
          </span>
          <span className="text-[11px] font-semibold opacity-90">
            {goalFlash.scorer} · {goalFlash.minute}'
          </span>
        </div>
      ) : (
        <div className="mt-1 flex min-w-0 items-start gap-2">
          <span className="shrink-0 border border-current/25 bg-black/10 px-1.5 py-[1px] text-[8px] font-semibold tracking-[0.08em] opacity-90">
            {line?.label ?? (live.paused ? "PAUSED" : "LIVE")}
          </span>
          <p className="min-w-0 text-[12px] font-medium leading-snug opacity-95">
            {line?.text ?? "Waiting for the first passage of play…"}
          </p>
        </div>
      )}
    </section>
  );
}

function ControlBar({
  live,
  speed,
  mode,
  onSpeed,
  onMode,
  onTogglePause,
  onSimulate,
  subSelectionActive,
}: {
  live: LiveMatch;
  speed: Speed;
  mode: CommentaryMode;
  onSpeed: (value: Speed) => void;
  onMode: (value: CommentaryMode) => void;
  onTogglePause: () => void;
  onSimulate: () => void;
  subSelectionActive: boolean;
}) {
  const locked = live.finished || live.committed;
  const playBlocked = live.paused && subSelectionActive;
  return (
    <div className="flex shrink-0 flex-wrap items-center gap-2 border border-line bg-ink-900 px-2 py-1.5">
      <button
        type="button"
        onClick={onTogglePause}
        disabled={locked || playBlocked}
        title={playBlocked ? "Finish or cancel the substitution first" : undefined}
        className={cn(
          "flex h-7 min-w-[92px] items-center justify-center gap-2 border px-3 text-[10px] font-semibold tracking-[0.12em] disabled:opacity-40",
          live.paused || locked
            ? "border-mint/45 bg-mint/10 text-mint"
            : "border-gold/45 bg-gold/10 text-gold",
        )}
      >
        {locked ? "Full time" : live.paused ? "▶ Play" : "❚❚ Pause"}
        <span className="text-[8px] tracking-[0.08em] opacity-70">SPACE</span>
      </button>

      <Segmented
        label="Speed"
        values={(["slow", "normal", "fast", "veryFast"] as const).map((value) => ({
          value,
          label: SPEEDS[value].label,
        }))}
        active={speed}
        onChange={(value) => onSpeed(value as Speed)}
      />
      <Segmented
        label="Commentary"
        values={MODES.map((entry) => ({ value: entry.value, label: entry.label }))}
        active={mode}
        onChange={(value) => onMode(value as CommentaryMode)}
      />
      <button
        type="button"
        onClick={onSimulate}
        disabled={locked}
        className="ml-auto h-7 border border-line bg-ink-850 px-2.5 text-[9px] tracking-[0.1em] text-muted hover:border-gold/40 hover:text-gold disabled:opacity-40"
      >
        Simulate to full time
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

function PitchZoneStrip({ live }: { live: LiveMatch }) {
  const length = Math.max(0, Math.min(4, live.ball.zoneLength));
  const lane = Math.max(0, Math.min(2, live.ball.zoneLane));
  const possessionTeam = live.ball.possession === "home" ? live.home : live.away;
  const activeThird = length <= 1 ? 0 : length === 2 ? 1 : 2;
  const lanes = ["Left", "Centre", "Right"];
  const accent = visibleKitColor(possessionTeam.primaryColor);
  const textColor = readableText(accent);

  return (
    <div className="shrink-0 border border-line bg-ink-900 px-2.5 py-2">
      <div className="flex items-center justify-between gap-2 text-[9px] tracking-[0.1em]">
        <span className="text-faint">PITCH ZONE · MOMENTUM</span>
        <span className="truncate text-muted">
          {possessionTeam.shortName} · {lanes[lane]} · {["Home third", "Midfield", "Away third"][activeThird]}
        </span>
      </div>
      <div className="relative mt-1 grid h-[26px] grid-cols-3 gap-px overflow-hidden border border-line-soft">
        {["Home Third", "Midfield", "Away Third"].map((label, index) => (
          <div
            key={label}
            className={cn(
              "flex items-center justify-center border-r border-line-soft text-[8px] font-semibold tracking-[0.12em] last:border-r-0",
              index === activeThird ? "opacity-100" : "bg-white/[0.025] text-faint",
            )}
            style={
              index === activeThird
                ? {
                    backgroundColor: accent,
                    color: textColor,
                  }
                : undefined
            }
          >
            {label}
          </div>
        ))}
        <div
          className="pointer-events-none absolute inset-y-0 w-px bg-paper/80 shadow-[0_0_8px_rgba(255,255,255,0.7)]"
          style={{ left: `${(length / 4) * 100}%` }}
        />
      </div>
    </div>
  );
}

function MatchStats({ live }: { live: LiveMatch }) {
  const homeColor = visibleKitColor(live.home.primaryColor);
  const awayColor = visibleKitColor(live.away.primaryColor);
  return (
    <div className="flex flex-col gap-1.5">
      <StatRow
        label="Possession"
        home={`${(live.stats.possessionHome ?? 50).toFixed(0)}%`}
        away={`${(live.stats.possessionAway ?? 50).toFixed(0)}%`}
        homeShare={(live.stats.possessionHome ?? 50) / 100}
        homeColor={homeColor}
        awayColor={awayColor}
      />
      <StatRow
        label="Shots"
        home={live.stats.home.shots}
        away={live.stats.away.shots}
        homeColor={homeColor}
        awayColor={awayColor}
      />
      <StatRow
        label="On target"
        home={live.stats.home.shotsOnTarget}
        away={live.stats.away.shotsOnTarget}
        homeColor={homeColor}
        awayColor={awayColor}
      />
      <StatRow
        label="Expected goals"
        home={(live.stats.home.xg ?? 0).toFixed(2)}
        away={(live.stats.away.xg ?? 0).toFixed(2)}
        homeColor={homeColor}
        awayColor={awayColor}
      />
      <StatRow
        label="Fouls"
        home={live.stats.home.fouls}
        away={live.stats.away.fouls}
        homeColor={homeColor}
        awayColor={awayColor}
      />
      <StatRow
        label="Saves"
        home={live.stats.home.saves}
        away={live.stats.away.saves}
        homeColor={homeColor}
        awayColor={awayColor}
      />
    </div>
  );
}

function StatRow({
  label,
  home,
  away,
  homeShare,
  homeColor,
  awayColor,
}: {
  label: string;
  home: number | string;
  away: number | string;
  homeShare?: number;
  homeColor: string;
  awayColor: string;
}) {
  const numericHome = typeof home === "number" ? home : Number.parseFloat(home) || 0;
  const numericAway = typeof away === "number" ? away : Number.parseFloat(away) || 0;
  const total = numericHome + numericAway;
  const share = homeShare ?? (total === 0 ? 0.5 : numericHome / total);
  return (
    <div>
      <div className="flex items-center justify-between text-[10px]">
        <span className="w-10 text-left tabnum text-paper">{home}</span>
        <span className="tracking-[0.1em] text-faint">{label}</span>
        <span className="w-10 text-right tabnum text-paper">{away}</span>
      </div>
      <div className="mt-1 flex h-[5px] gap-[2px]">
        <div className="flex flex-1 justify-end rounded-l-full bg-ink-800">
          <div
            className="h-full rounded-l-full opacity-85"
            style={{ width: `${share * 100}%`, backgroundColor: homeColor }}
          />
        </div>
        <div className="flex flex-1 rounded-r-full bg-ink-800">
          <div
            className="h-full rounded-r-full opacity-85"
            style={{ width: `${(1 - share) * 100}%`, backgroundColor: awayColor }}
          />
        </div>
      </div>
    </div>
  );
}

function EventsFeed({ live, feed }: { live: LiveMatch; feed: LiveEvent[] }) {
  return (
    <div className="flex flex-col">
      {feed.map((event) => {
        const line = commentaryFor(event, live.home, live.away);
        return (
          <div
            key={event.id}
            className={cn(
              "flex items-start gap-2 border-b border-line-soft px-2.5 py-1.5 text-[11px] leading-snug",
              line.tone === "goal" && "bg-mint/[0.06]",
            )}
          >
            <span className="w-7 shrink-0 pt-[1px] text-right text-[9px] tabnum text-faint">
              {event.minute}'
            </span>
            <span className={cn("mt-[5px] h-1.5 w-1.5 shrink-0 rounded-full", TONE_DOT[line.tone])} />
            <span
              className={cn(
                "mt-[1px] inline-flex h-[15px] min-w-[48px] shrink-0 items-center justify-center border px-1 text-[8px] font-semibold tracking-[0.06em]",
                TONE_LABEL[line.tone],
              )}
            >
              {line.label ?? "PLAY"}
            </span>
            <span
              className={cn(
                "min-w-0 text-paper/90",
                line.tone === "goal" && "font-semibold text-paper",
              )}
            >
              {line.text}
            </span>
          </div>
        );
      })}
    </div>
  );
}

function TouchlinePanel({
  live,
  tab,
  onTab,
  opponent,
  userOnPitch,
  userBench,
  substitutionsUsed,
  selectedOff,
  selectedOn,
  busy,
  onSelectOff,
  onSelectOn,
  onConfirm,
  onCancel,
  onTactics,
}: {
  live: LiveMatch;
  tab: TouchlineTab;
  onTab: (tab: TouchlineTab) => void;
  opponent: LiveTeam;
  userOnPitch: LivePlayer[];
  userBench: LivePlayer[];
  substitutionsUsed: number;
  selectedOff: number | null;
  selectedOn: number | null;
  busy: boolean;
  onSelectOff: (id: number) => void;
  onSelectOn: (id: number) => void;
  onConfirm: () => void;
  onCancel: () => void;
  onTactics: (
    change: Partial<{ formation: string; mentality: string; passing: string; pressing: string }>,
  ) => void;
}) {
  const userTeam = live.userSide === "home" ? live.home : live.away;
  const locked = live.finished || live.committed;
  const canSub = !locked && live.substitutionsLeft > 0 && !busy;
  const offPlayer = userOnPitch.find((player) => player.id === selectedOff) ?? null;
  const onPlayer = userBench.find((player) => player.id === selectedOn) ?? null;
  const tabs: Array<{ value: TouchlineTab; label: string }> = [
    { value: "team", label: "My Team" },
    { value: "opposition", label: "Opposition" },
    { value: "tactics", label: "Tactics" },
  ];

  return (
    <Panel
      title="Touchline"
      className="min-h-[320px] xl:min-h-0 xl:flex-1"
      right={
        <span className="text-[9px] tracking-[0.1em] text-faint">
          {locked
            ? "Match complete"
            : `${substitutionsUsed}/${live.maxSubstitutions} subs used`}
        </span>
      }
      bodyClassName="flex min-h-0 flex-1 flex-col"
    >
      <div className="flex shrink-0 border-b border-line bg-ink-900/60">
        {tabs.map((entry) => (
          <button
            key={entry.value}
            type="button"
            onClick={() => onTab(entry.value)}
            className={cn(
              "h-8 flex-1 border-b-2 px-2 text-[10px] font-semibold tracking-[0.08em]",
              tab === entry.value
                ? "border-mint text-mint"
                : "border-transparent text-faint hover:text-paper",
            )}
          >
            {entry.label}
          </button>
        ))}
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto">
        {tab === "team" ? (
          <MyTeamTab
            live={live}
            userTeam={userTeam}
            bench={userBench}
            onPitch={userOnPitch}
            selectedOff={selectedOff}
            selectedOn={selectedOn}
            canSub={canSub}
            busy={busy}
            offPlayer={offPlayer}
            onPlayer={onPlayer}
            substitutionsUsed={substitutionsUsed}
            onSelectOff={onSelectOff}
            onSelectOn={onSelectOn}
            onConfirm={onConfirm}
            onCancel={onCancel}
          />
        ) : null}
        {tab === "opposition" ? <OppositionTab live={live} team={opponent} /> : null}
        {tab === "tactics" ? (
          <TacticsTab live={live} busy={busy} onChange={onTactics} />
        ) : null}
      </div>
    </Panel>
  );
}

function MyTeamTab({
  live,
  userTeam,
  bench,
  onPitch,
  selectedOff,
  selectedOn,
  canSub,
  busy,
  offPlayer,
  onPlayer,
  substitutionsUsed,
  onSelectOff,
  onSelectOn,
  onConfirm,
  onCancel,
}: {
  live: LiveMatch;
  userTeam: LiveTeam;
  bench: LivePlayer[];
  onPitch: LivePlayer[];
  selectedOff: number | null;
  selectedOn: number | null;
  canSub: boolean;
  busy: boolean;
  offPlayer: LivePlayer | null;
  onPlayer: LivePlayer | null;
  substitutionsUsed: number;
  onSelectOff: (id: number) => void;
  onSelectOn: (id: number) => void;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  return (
    <div className="pb-2">
      <div className="flex items-center justify-between border-b border-line-soft bg-ink-900/40 px-2.5 py-1 text-[9px] tracking-[0.1em] text-faint">
        <span>
          {userTeam.name.toUpperCase()} · {live.userTactics.formation}
        </span>
        <span>{substitutionsUsed}/{live.maxSubstitutions} used</span>
      </div>
      <div className="flex items-center gap-1.5 border-b border-line-soft px-2 py-1 text-[8px] tracking-[0.1em] text-faint">
        <span className="w-[30px] shrink-0">POS</span>
        <span className="min-w-0 flex-1">NAME</span>
        <span className="w-[58px] shrink-0 text-center">COND</span>
        <span className="w-7 shrink-0 text-right">RAT</span>
        <span className="w-[34px] shrink-0 text-right">SUB</span>
      </div>
      {onPitch.map((player) => (
        <PitchPlayerRow
          key={player.id}
          player={player}
          selected={selectedOff === player.id}
          canSub={canSub}
          onSub={() => onSelectOff(player.id)}
        />
      ))}

      <div className="flex items-center justify-between border-y border-line-soft bg-ink-900/40 px-2.5 py-1 text-[9px] tracking-[0.1em] text-faint">
        <span>BENCH · {bench.length}</span>
        <span>
          {selectedOff !== null
            ? "Pick the replacement"
            : live.substitutionsLeft === 0
              ? "All substitutions used"
              : "Pick a player to replace"}
        </span>
      </div>
      {bench.length === 0 ? (
        <p className="px-2.5 py-2 text-[9px] text-faint">No fit substitutes left.</p>
      ) : (
        bench.map((player) => (
          <BenchPlayerRow
            key={player.id}
            player={player}
            selected={selectedOn === player.id}
            disabled={selectedOff === null || busy || live.finished || live.committed}
            onSelect={() => onSelectOn(player.id)}
          />
        ))
      )}

      {selectedOff !== null ? (
        <div className="m-2 border border-mint/30 bg-mint/[0.06] p-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <p className="min-w-0 text-[10px] text-muted">
              <span className="text-paper">{offPlayer?.name ?? "Player off"}</span>
              <span className="mx-1 text-faint">→</span>
              <span className="text-paper">{onPlayer?.name ?? "select a bench player"}</span>
            </p>
            <div className="flex gap-1.5">
              <button
                type="button"
                onClick={onCancel}
                className="h-6 border border-line bg-ink-850 px-2 text-[9px] tracking-[0.08em] text-muted hover:text-paper"
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={onConfirm}
                disabled={selectedOn === null || busy || live.substitutionsLeft === 0}
                className="h-6 border border-mint/45 bg-mint/15 px-2 text-[9px] font-semibold tracking-[0.08em] text-mint hover:bg-mint/25 disabled:opacity-40"
              >
                Confirm sub
              </button>
            </div>
          </div>
          <p className="mt-1 text-[8px] text-faint">
            {live.paused
              ? live.minute === 45
                ? "Half time. Confirm, then press Play for the second half."
                : "Match paused. Confirm to make the change."
              : "Paused automatically. Play resumes after the change."}
          </p>
        </div>
      ) : null}
    </div>
  );
}

function PitchPlayerRow({
  player,
  selected,
  canSub,
  onSub,
}: {
  player: LivePlayer;
  selected: boolean;
  canSub: boolean;
  onSub: () => void;
}) {
  return (
    <div
      onClick={canSub ? onSub : undefined}
      className={cn(
        "flex h-[30px] items-center gap-1.5 border-b border-line-soft px-2 text-[10px]",
        canSub && "cursor-pointer hover:bg-ink-900/60",
        selected && "bg-mint/10",
      )}
    >
      <PositionBadge
        code={player.position}
        group={player.positionGroup}
        className="min-w-[28px] shrink-0 px-0.5"
      />
      <span className="min-w-0 flex-1 truncate text-paper/90">
        {player.name}
        <PlayerFlags player={player} />
      </span>
      <ConditionBar
        value={Math.round(player.stamina ?? 0)}
        showValue={false}
        className="w-[58px] shrink-0 scale-90 justify-center"
      />
      <span className={cn("w-7 shrink-0 text-right tabnum", ratingClass(player.rating ?? 0))}>
        {player.rating == null ? "—" : player.rating.toFixed(1)}
      </span>
      <button
        type="button"
        onClick={(event) => {
          event.stopPropagation();
          onSub();
        }}
        disabled={!canSub}
        className={cn(
          "h-[18px] w-[34px] shrink-0 border text-[8px] tracking-[0.06em]",
          selected
            ? "border-mint/50 bg-mint/15 text-mint"
            : "border-line bg-ink-850 text-faint hover:border-mint/40 hover:text-mint disabled:opacity-30",
        )}
      >
        SUB
      </button>
    </div>
  );
}

function BenchPlayerRow({
  player,
  selected,
  disabled,
  onSelect,
}: {
  player: LivePlayer;
  selected: boolean;
  disabled: boolean;
  onSelect: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onSelect}
      disabled={disabled}
      className={cn(
        "flex h-[28px] w-full items-center gap-1.5 border-b border-line-soft px-2 text-left text-[10px]",
        selected
          ? "bg-mint/15 text-mint"
          : "text-muted hover:bg-ink-900/60 hover:text-paper disabled:opacity-50",
      )}
    >
      <span className="w-[28px] shrink-0 text-[8px] tabnum text-faint">{player.position}</span>
      <span className="min-w-0 flex-1 truncate">{player.name}</span>
      <PlayerFlags player={player} />
      <ConditionBar
        value={Math.round(player.stamina ?? 0)}
        showValue={false}
        className="w-[58px] shrink-0 scale-90 justify-center"
      />
      <span className="w-7 shrink-0 text-right tabnum text-faint">
        {player.rating == null ? "—" : player.rating.toFixed(1)}
      </span>
    </button>
  );
}

function OppositionTab({ live, team }: { live: LiveMatch; team: LiveTeam }) {
  const onPitch = team.players.filter((player) => player.onPitch);
  return (
    <div className="pb-2">
      <div className="flex items-center justify-between border-b border-line-soft bg-ink-900/40 px-2.5 py-1 text-[9px] tracking-[0.1em] text-faint">
        <span>
          {team.name.toUpperCase()} · {live.home.shortName} v {live.away.shortName}
        </span>
        <span className="text-[10px] font-semibold tabnum text-paper">{team.score}</span>
      </div>
      <div className="flex items-center gap-1.5 border-b border-line-soft px-2 py-1 text-[8px] tracking-[0.1em] text-faint">
        <span className="w-[28px] shrink-0">POS</span>
        <span className="min-w-0 flex-1">NAME</span>
        <span className="w-[58px] shrink-0 text-center">COND</span>
        <span className="w-7 shrink-0 text-right">RAT</span>
      </div>
      {onPitch.map((player) => (
        <div
          key={player.id}
          className="flex h-[30px] items-center gap-1.5 border-b border-line-soft px-2 text-[10px]"
        >
          <PositionBadge
            code={player.position}
            group={player.positionGroup}
            className="min-w-[28px] shrink-0 px-0.5"
          />
          <span className="min-w-0 flex-1 truncate text-paper/90">
            {player.name}
            <PlayerFlags player={player} />
          </span>
          <ConditionBar
            value={Math.round(player.stamina ?? 0)}
            showValue={false}
            className="w-[58px] shrink-0 scale-90 justify-center"
          />
          <span className={cn("w-7 shrink-0 text-right tabnum", ratingClass(player.rating ?? 0))}>
            {player.rating == null ? "—" : player.rating.toFixed(1)}
          </span>
        </div>
      ))}
    </div>
  );
}

function PlayerFlags({ player }: { player: LivePlayer }) {
  return (
    <>
      {player.yellowCards > 0 ? (
        <span className="ml-1 inline-flex items-center gap-0.5 text-gold" title="Booked">
          {Array.from({ length: player.yellowCards }, (_, index) => (
            <span key={index}>■</span>
          ))}
        </span>
      ) : null}
      {player.sentOff ? <span className="ml-1 text-danger">OFF</span> : null}
      {player.injured ? <span className="ml-1 text-danger">INJ</span> : null}
    </>
  );
}

function TacticsTab({
  live,
  busy,
  onChange,
}: {
  live: LiveMatch;
  busy: boolean;
  onChange: (
    change: Partial<{ formation: string; mentality: string; passing: string; pressing: string }>,
  ) => void;
}) {
  const locked = live.finished || live.committed || busy;
  return (
    <div className="flex flex-col gap-3 p-2.5">
      <div>
        <p className="text-[10px] font-semibold text-paper">In-match instructions</p>
        <p className="mt-0.5 text-[9px] text-faint">
          Changes apply from the next simulated minute. The match does not need to be paused.
        </p>
      </div>
      <TacticsRow
        label="Formation"
        values={FORMATIONS}
        active={live.userTactics.formation}
        disabled={locked}
        onChange={(value) => onChange({ formation: value })}
      />
      <TacticsRow
        label="Mentality"
        values={MENTALITIES}
        active={live.userTactics.mentality}
        disabled={locked}
        onChange={(value) => onChange({ mentality: value })}
      />
      <TacticsRow
        label="Passing"
        values={PASSING}
        active={live.userTactics.passing}
        disabled={locked}
        onChange={(value) => onChange({ passing: value })}
      />
      <TacticsRow
        label="Pressing"
        values={PRESSING}
        active={live.userTactics.pressing}
        disabled={locked}
        onChange={(value) => onChange({ pressing: value })}
      />
      <p className="text-[8px] tracking-[0.08em] text-faint">
        {busy ? "Applying instructions…" : "Live tactics — no pause required"}
      </p>
    </div>
  );
}

function TacticsRow({
  label,
  values,
  active,
  disabled,
  onChange,
}: {
  label: string;
  values: readonly string[];
  active: string;
  disabled: boolean;
  onChange: (value: string) => void;
}) {
  return (
    <div>
      <p className="mb-1 text-[9px] tracking-[0.1em] text-faint">{label.toUpperCase()}</p>
      <div className="flex flex-wrap items-center">
        {values.map((value) => (
          <button
            key={value}
            type="button"
            disabled={disabled}
            onClick={() => onChange(value)}
            className={cn(
              "-ml-px h-6 border px-2 text-[10px] capitalize first:ml-0",
              active === value ? "segmented-active relative z-10" : "segmented",
              disabled && "opacity-45",
            )}
          >
            {value}
          </button>
        ))}
      </div>
    </div>
  );
}

function ConfirmDialog({
  title,
  body,
  confirmLabel,
  onConfirm,
  onCancel,
}: {
  title: string;
  body: string;
  confirmLabel: string;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4">
      <div
        role="dialog"
        aria-modal="true"
        aria-label={title}
        className="w-full max-w-sm border border-line bg-ink-850 p-4 shadow-xl"
      >
        <p className="text-[12px] font-semibold text-paper">{title}</p>
        <p className="mt-1 text-[10px] leading-relaxed text-muted">{body}</p>
        <div className="mt-3 flex justify-end gap-2">
          <button
            type="button"
            onClick={onCancel}
            className="h-7 border border-line bg-ink-850 px-3 text-[10px] tracking-[0.08em] text-muted hover:text-paper"
          >
            Cancel
          </button>
          <button
            type="button"
            onClick={onConfirm}
            className="h-7 border border-gold/45 bg-gold/15 px-3 text-[10px] font-semibold tracking-[0.08em] text-gold hover:bg-gold/25"
          >
            {confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}

function visibleKitColor(hex: string): string {
  // A pure black kit is fine on the banner, but an invisible 5px stat bar is
  // useless. Fall back to the neutral slate only for near-black colours.
  return relativeLuminance(hex) < 0.02 ? "#64748b" : hex;
}

function readableText(hex: string): string {
  // Pick whichever text colour has the stronger WCAG contrast ratio against the
  // dominant kit colour. The secondary colour is a decorative bottom stripe, so
  // it never sits under body copy.
  const luminance = relativeLuminance(hex);
  const inkLuminance = 0.004;
  const darkContrast = (luminance + 0.05) / (inkLuminance + 0.05);
  const lightContrast = 1.05 / (luminance + 0.05);
  return darkContrast >= lightContrast ? "#0b0f14" : "#f8fafc";
}

function relativeLuminance(hex: string): number {
  const value = hex.replace("#", "");
  const full =
    value.length === 3
      ? value
          .split("")
          .map((part) => `${part}${part}`)
          .join("")
      : value.padEnd(6, "0").slice(0, 6);
  const channels = [0, 2, 4].map((offset) => Number.parseInt(full.slice(offset, offset + 2), 16));
  const linear = channels.map((channel) => {
    const normalized = (Number.isFinite(channel) ? channel : 0) / 255;
    return normalized <= 0.03928
      ? normalized / 12.92
      : ((normalized + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2];
}
