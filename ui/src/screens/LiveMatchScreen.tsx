import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";

import { sfx } from "../audio/sfx";
import { BallIcon } from "../components/icons";
import { commands } from "../bindings";
import { ClubBadge } from "../components/ClubBadge";
import { SfxControls } from "../components/SfxControls";
import {
  Badge,
  ConditionBar,
  EntityLink,
  ErrorBlock,
  LinkifiedText,
  LoadingBlock,
  Panel,
  PositionBadge,
  type LinkEntity,
  type Navigate,
} from "../components/ui";
import {
  commentaryFor,
  visibleEvents,
  type CommentaryMode,
  type CommentaryTone,
} from "../lib/commentary";
import {
  assignPlayersToFormation,
  sortPlayersByPosition,
} from "../lib/formation";
import { cn, conditionClass, formatDate, ratingClass } from "../lib/format";
import { familiarity } from "../lib/player";
import type { LiveEvent, LiveMatch, LivePlayer, LiveTeam } from "../lib/models";

type Speed = "slow" | "normal" | "fast" | "veryFast";
type TouchlineTab = "team" | "opposition" | "tactics";

const SPEEDS: Record<Speed, { label: string; interval: number; minutes: number }> = {
  slow: { label: "Slow", interval: 1200, minutes: 1 },
  normal: { label: "Normal", interval: 550, minutes: 1 },
  fast: { label: "Fast", interval: 220, minutes: 1 },
  veryFast: { label: "Very Fast", interval: 80, minutes: 1 },
};

const MODES: Array<{ value: CommentaryMode; label: string }> = [
  { value: "full", label: "Full" },
  { value: "highlights", label: "Key Highlights" },
];

const FORMATIONS = ["4-4-2", "4-3-3", "3-5-2", "4-2-3-1"] as const;
const MENTALITIES = ["defensive", "balanced", "attacking", "overload"] as const;
const PASSING = ["short", "mixed", "direct"] as const;
const PRESSING = ["low", "normal", "high"] as const;
const MARKING_OPTIONS = [
  { value: "zonal", label: "Zonal" },
  { value: "mixed", label: "Mixed" },
  { value: "man_marking", label: "Man-Marking" },
];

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
  side: "home" | "away";
  scorer: string;
  scorerId: number | null;
  minute: number;
  score: string;
  sequence: number;
};

function liveLinkEntities(live: LiveMatch): LinkEntity[] {
  const clubs: LinkEntity[] = [live.home, live.away].map((team) => ({
    kind: "club",
    id: team.clubId,
    label: team.name,
    aliases: [team.shortName],
  }));
  const players: LinkEntity[] = [...live.home.players, ...live.away.players].map((player) => ({
    kind: "player",
    id: player.id,
    label: player.name,
  }));
  return [...clubs, ...players];
}

type MatchAttention = {
  id: number;
  name: string;
  kind: "injury" | "red_card";
  minute: number;
};

const PRESSURE_COPY: Record<string, { label: string; tone: string; title: string }> = {
  rattled: {
    label: "RATTLED",
    tone: "border-amber-400/50 bg-amber-400/12 text-amber-200",
    title:
      "Rattled: 5% lower composure, decisions and finishing, with a higher foul risk until they settle.",
  },
  locked_in: {
    label: "LOCKED IN",
    tone: "border-emerald-400/50 bg-emerald-400/12 text-emerald-200",
    title:
      "Locked In: 5% higher composure, decisions and finishing (and keeper saves) while the run lasts.",
  },
};

function PressurePill({
  state,
  compact = false,
  className,
}: {
  state: string | null | undefined;
  compact?: boolean;
  className?: string;
}) {
  if (!state || state === "composed") return null;
  const copy = PRESSURE_COPY[state];
  if (!copy) return null;
  return (
    <span
      title={copy.title}
      className={cn(
        "inline-flex shrink-0 items-center whitespace-nowrap rounded border font-semibold uppercase tracking-[0.05em]",
        compact ? "h-[14px] px-1 text-[9px]" : "h-[17px] px-1.5 text-[10px]",
        copy.tone,
        className,
      )}
    >
      {copy.label}
    </span>
  );
}

export function LiveMatchScreen({
  fixtureId,
  onNavigate,
  onFinished,
  onMatchState,
}: {
  fixtureId: number;
  onNavigate: Navigate;
  onFinished: () => void;
  onMatchState?: (match: LiveMatch) => void;
}) {
  const [live, setLive] = useState<LiveMatch | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [speed, setSpeed] = useState<Speed>("normal");
  const [mode, setMode] = useState<CommentaryMode>("highlights");
  const [tab, setTab] = useState<TouchlineTab>("team");
  const [selectedOff, setSelectedOff] = useState<number | null>(null);
  const [touchlineBusy, setTouchlineBusy] = useState(false);
  const [clockHold, setClockHold] = useState(false);
  const [goalHold, setGoalHold] = useState(false);
  const [confirmFullTime, setConfirmFullTime] = useState(false);
  const [goalFlash, setGoalFlash] = useState<GoalFlash | null>(null);
  const [attention, setAttention] = useState<MatchAttention | null>(null);

  const advancing = useRef(false);
  const notifiedRef = useRef(false);
  const autoPausedForSub = useRef(false);
  const goalHoldRef = useRef(false);
  const goalSequenceRef = useRef(0);
  const seenEventIdRef = useRef<number | null>(null);
  const seenFixtureRef = useRef<number | null>(null);
  const scoreRef = useRef({ home: 0, away: 0, initialised: false });
  const sfxSeenEventIdRef = useRef<number | null>(null);
  const sfxSeenFixtureRef = useRef<number | null>(null);
  const sfxHalfTimeRef = useRef(false);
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
    setGoalFlash(null);
    setGoalHold(false);
    setAttention(null);
    setConfirmFullTime(false);
    notifiedRef.current = false;
    autoPausedForSub.current = false;
    goalHoldRef.current = false;
    seenEventIdRef.current = null;
    seenFixtureRef.current = null;
    sfxSeenEventIdRef.current = null;
    sfxSeenFixtureRef.current = null;
    sfxHalfTimeRef.current = false;
    scoreRef.current = { home: 0, away: 0, initialised: false };
    requestSeq.current = 0;
    appliedSeq.current = 0;
    void commands
      .startLiveMatch({ fixtureId: fixtureId })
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

  // Keep the app shell's active-match indicator in sync with the live session.
  useEffect(() => {
    if (live) onMatchState?.(live);
  }, [live, onMatchState]);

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
    if (!live || live.paused || live.finished || live.committed || clockHold || goalHold) {
      return;
    }
    const config = SPEEDS[speed];
    const timer = window.setInterval(() => {
      if (advancing.current || goalHoldRef.current) return;
      advancing.current = true;
      void run(() => commands.advanceLiveMatch(config.minutes)).finally(() => {
        advancing.current = false;
      });
    }, config.interval);
    return () => window.clearInterval(timer);
  }, [live?.paused, live?.finished, live?.committed, clockHold, goalHold, speed, live !== null, run]);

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
    goalSequenceRef.current += 1;
    setGoalFlash({
      team,
      side: scoringSide,
      scorer: goal?.actorName ?? "Unknown scorer",
      scorerId: goal?.actorId ?? null,
      minute: goal?.minute ?? live.minute,
      score: `${live.home.score}–${live.away.score}`,
      sequence: goalSequenceRef.current,
    });
    goalHoldRef.current = true;
    setGoalHold(true);
    scoreRef.current = { home: live.home.score, away: live.away.score, initialised: true };
  }, [live?.home.score, live?.away.score]);

  useEffect(() => {
    if (!goalFlash) return;
    const timeout = window.setTimeout(() => {
      goalHoldRef.current = false;
      setGoalFlash(null);
      setGoalHold(false);
    }, 2500);
    return () => window.clearTimeout(timeout);
  }, [goalFlash]);

  // Pause the clock for user injuries and red cards, then point the manager
  // straight at the affected player in the Touchline panel.
  useEffect(() => {
    if (!live) return;
    const events = live.events;
    if (seenFixtureRef.current !== live.fixtureId || seenEventIdRef.current === null) {
      seenFixtureRef.current = live.fixtureId;
      seenEventIdRef.current = events.length > 0 ? events[events.length - 1].id : -1;
      return;
    }
    const lastId = seenEventIdRef.current;
    const fresh = events.filter((event) => event.id > lastId);
    if (fresh.length === 0) return;
    seenEventIdRef.current = fresh[fresh.length - 1].id;
    const incident = fresh.find(
      (event) =>
        event.side === live.userSide &&
        (event.kind === "injury" || event.kind === "red_card"),
    );
    if (!incident) return;
    const name =
      incident.actorName ?? (incident.kind === "injury" ? "Injured player" : "Sent-off player");
    setAttention({
      id: incident.actorId ?? -1,
      name,
      kind: incident.kind === "injury" ? "injury" : "red_card",
      minute: incident.minute,
    });
    setTab("team");
    if (!live.paused && !live.finished && !live.committed) {
      setClockHold(true);
      void run(() => commands.pauseLiveMatch()).finally(() => setClockHold(false));
    }
  }, [live, run]);

  // Career audio: strict per-event mapping with per-minute priority dedupe.
  useEffect(() => {
    if (!live) return;
    const events = live.events ?? [];
    const firstSnapshot =
      sfxSeenFixtureRef.current !== live.fixtureId || sfxSeenEventIdRef.current === null;
    if (firstSnapshot) {
      sfxSeenFixtureRef.current = live.fixtureId;
      sfxSeenEventIdRef.current =
        events.length > 0 ? events[events.length - 1].id : -1;
      const atHalfTime =
        !live.finished && !live.committed && live.paused && live.minute === 45;
      sfxHalfTimeRef.current = atHalfTime;
      if (live.minute === 0 && !live.finished && !live.committed && !live.paused) {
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
        sfx.playMatchEvents("career", fresh, live.userSide);
      }
    }
    const atHalfTime =
      !live.finished && !live.committed && live.paused && live.minute === 45;
    if (atHalfTime && !sfxHalfTimeRef.current) {
      sfxHalfTimeRef.current = true;
      sfx.whistle("halftime");
    } else if (!atHalfTime) {
      sfxHalfTimeRef.current = false;
    }
  }, [live]);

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

  const continueCareer = useCallback(() => {
    onFinished();
    onNavigate({ kind: "fixtures" });
  }, [onFinished, onNavigate]);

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
      if (live?.finished || live?.committed) {
        continueCareer();
        return;
      }
      togglePause();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [continueCareer, live?.committed, live?.finished, togglePause]);

  const feed = useMemo(
    () => visibleEvents(live?.events ?? [], mode).slice(0, 260),
    [live?.events, mode],
  );

  const setLiveTactics = (
    change: Partial<{ formation: string; mentality: string; passing: string; pressing: string; marking: string }>,
  ) => {
    if (!live || live.finished || live.committed || touchlineBusy) return;
    const next = {
      formation: change.formation ?? live.userTactics.formation,
      mentality: change.mentality ?? live.userTactics.mentality,
      passing: change.passing ?? live.userTactics.passing,
      pressing: change.pressing ?? live.userTactics.pressing,
      marking: change.marking ?? live.userTactics.marking,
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
    setTab("team");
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
    if (autoPausedForSub.current && live && !live.finished && !live.committed && live.minute !== 45) {
      autoPausedForSub.current = false;
      void run(() => commands.resumeLiveMatch());
    } else {
      autoPausedForSub.current = false;
    }
  };

  const confirmSubstitution = (playerOn: number) => {
    if (!live || selectedOff === null || touchlineBusy) return;
    autoPausedForSub.current = false;
    setTouchlineBusy(true);
    void run(() => commands.substituteLive({ playerOff: selectedOff, playerOn }))
      .then((next) => {
        if (!next) return;
        if (attention?.id === selectedOff) setAttention(null);
        setSelectedOff(null);
        // Keep the match paused after a substitution so the manager stays in
        // control and can review the change before pressing Resume.
        if (!next.paused && !next.finished && !next.committed) {
          void run(() => commands.pauseLiveMatch());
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
              className="h-7 border border-line bg-ink-850 px-3 text-[12px] tracking-[0.1em] text-muted hover:border-mint/40 hover:text-mint"
            >
              BACK TO FIXTURES
            </button>
            <button
              type="button"
              onClick={() => window.location.reload()}
              className="h-7 border border-mint/40 bg-mint/10 px-3 text-[12px] tracking-[0.1em] text-mint hover:bg-mint/20"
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

      <Scoreboard live={live} goalFlash={goalFlash} onNavigate={onNavigate} />

      <LiveCommentaryBanner live={live} goalFlash={goalFlash} onNavigate={onNavigate} />

      <LiveMilestoneStrip live={live} onNavigate={onNavigate} />

      <PitchZoneStrip live={live} onNavigate={onNavigate} />

      <div className="grid min-h-0 gap-2 xl:flex-1 xl:grid-cols-[minmax(0,1.95fr)_minmax(300px,1fr)]">
        <TouchlinePanel
          live={live}
          tab={tab}
          onTab={setTab}
          opponent={opponent}
          userOnPitch={userOnPitch}
          userBench={userBench}
          substitutionsUsed={substitutionsUsed}
          selectedOff={selectedOff}
          busy={touchlineBusy}
          attention={attention}
          onSelectOff={selectSubstitutionOff}
          onConfirmSub={confirmSubstitution}
          onCancel={cancelSubstitution}
          onDismissAttention={() => setAttention(null)}
          onTactics={setLiveTactics}
          onNavigate={onNavigate}
        />

        <div className="flex min-h-0 flex-col gap-2">
          <Panel title="Match stats" bodyClassName="px-2.5 py-2" className="shrink-0">
            <MatchStats live={live} />
          </Panel>
          <Panel
            title="Match events"
            className="min-h-[160px] xl:min-h-0 xl:flex-1"
            right={
              <span className="text-[12px] tracking-[0.1em] text-faint">
                {mode === "full" ? "Shots & key moments" : "Key moments only"}
              </span>
            }
            bodyClassName="min-h-0 overflow-y-auto"
          >
            {feed.length === 0 ? (
              <div className="flex h-full min-h-40 items-center justify-center px-4 text-center text-[12px] tracking-[0.14em] text-faint">
                WAITING FOR THE FIRST KEY MOMENT…
              </div>
            ) : (
              <EventsFeed live={live} feed={feed} onNavigate={onNavigate} />
            )}
          </Panel>
        </div>
      </div>

      {scoreLocked ? (
        <div className="flex flex-wrap items-center justify-between gap-2 border border-mint/30 bg-mint/[0.055] px-3 py-2">
          <div>
            <p className="text-[12px] font-semibold tracking-[0.16em] text-mint">
              FULL TIME ·{" "}
              <LinkifiedText
                text={`${live.home.name} ${live.home.score}–${live.away.score} ${live.away.name}`}
                entities={liveLinkEntities(live)}
                onNavigate={onNavigate}
              />
            </p>
            <p className="mt-0.5 text-[12px] text-faint">
              Result, player ratings, and match stats are final.
            </p>
          </div>
          <div className="flex gap-2">
            <button
              type="button"
              onClick={() => onNavigate({ kind: "match", fixtureId: live.fixtureId })}
              className="h-7 border border-line bg-ink-850 px-3 text-[12px] tracking-[0.1em] text-muted hover:border-mint/40 hover:text-mint"
            >
              MATCH REPORT
            </button>
            <button
              type="button"
              onClick={continueCareer}
              className="h-7 border border-mint/50 bg-mint/15 px-3 text-[12px] font-semibold tracking-[0.1em] text-mint hover:bg-mint/25"
            >
              CONTINUE CAREER
              <span className="ml-1.5 text-[10px] font-medium tracking-[0.08em] opacity-70">SPACE</span>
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

function LiveMilestoneStrip({ live, onNavigate }: { live: LiveMatch; onNavigate: Navigate }) {
  const notes = live.milestoneNotes ?? [];
  const latest = notes[notes.length - 1];
  if (!latest) return null;
  return (
    <div className="flex shrink-0 items-center gap-2 rounded-md border border-gold/35 bg-gold/[0.08] px-3 py-1.5 text-[13px]">
      <span className="inline-flex h-[20px] shrink-0 items-center rounded border border-gold/40 bg-gold/15 px-1.5 text-[11px] font-semibold tracking-[0.08em] text-gold">
        MILESTONE · {latest.minute}&apos;
      </span>
      <span className="min-w-0 truncate text-paper">
        <LinkifiedText
          text={latest.text}
          entities={liveLinkEntities(live)}
          onNavigate={onNavigate}
        />
      </span>
    </div>
  );
}

function Scoreboard({
  live,
  goalFlash,
  onNavigate,
}: {
  live: LiveMatch;
  goalFlash: GoalFlash | null;
  onNavigate: Navigate;
}) {
  const active = !live.finished && !live.committed;
  const homePossession = live.ball.possession === "home";
  const homeScore = Math.max(0, Math.trunc(Number(live.home.score) || 0));
  const awayScore = Math.max(0, Math.trunc(Number(live.away.score) || 0));
  return (
    <Panel bodyClassName="p-0">
      <div className="grid grid-cols-[1fr_auto_1fr] items-center gap-2 px-4 py-3">
        <TeamHeader
          team={live.home}
          side="home"
          possessing={active && homePossession}
          onNavigate={onNavigate}
        />
        <div className="flex min-w-[190px] flex-col items-center gap-1.5">
          <p
            className="text-4xl font-semibold tabnum tracking-[0.04em] text-paper-bright"
            aria-label={`${homeScore} to ${awayScore}`}
          >
            <span className={cn("inline-block", goalFlash?.side === "home" && "score-pop")}>
              {homeScore}
            </span>
            <span className="mx-2 text-faint">–</span>
            <span className={cn("inline-block", goalFlash?.side === "away" && "score-pop")}>
              {awayScore}
            </span>
          </p>
          <MatchClock live={live} />
        </div>
        <TeamHeader
          team={live.away}
          side="away"
          possessing={active && !homePossession}
          onNavigate={onNavigate}
        />
      </div>
      {live.home.score + live.away.score > 0 ? (
        <GoalScorers live={live} onNavigate={onNavigate} />
      ) : null}
      <div className="flex flex-wrap items-center justify-center gap-x-5 gap-y-1 border-t border-line-soft px-3 py-1.5 text-[12px] tracking-[0.1em] text-faint">
        <span className="inline-flex items-center gap-1.5 text-muted">
          <EntityLink
            kind="club"
            id={live.home.clubId}
            label={live.home.shortName}
            onNavigate={onNavigate}
            className="font-normal text-muted"
          />
          v
          <EntityLink
            kind="club"
            id={live.away.clubId}
            label={live.away.shortName}
            onNavigate={onNavigate}
            className="font-normal text-muted"
          />
        </span>
        {live.rivalryKind ? (
          <Badge
            tone={live.rivalryKind === "derby" ? "amber" : "orange"}
            className="h-[18px] px-1.5 text-[11px] uppercase tracking-[0.06em]"
          >
            {live.rivalryKind === "derby" ? "Derby" : "Rivalry"}
          </Badge>
        ) : null}
        <span>{live.leagueName.toUpperCase()}</span>
        <span>MATCHDAY {live.matchday}</span>
        <span className="tabnum">{formatDate(live.dateIso)}</span>
        <span>{live.venue.toUpperCase()}</span>
      </div>
    </Panel>
  );
}

function MatchClock({ live }: { live: LiveMatch }) {
  const finished = live.finished || live.committed;
  const halfTime = !finished && live.paused && live.minute === 45;
  if (finished) {
    return (
      <span className="inline-flex h-8 items-center gap-2 rounded-full border border-line bg-ink-850 px-3 text-[15px] font-semibold tabnum tracking-[0.06em] text-paper">
        {live.shootoutHome !== null && live.shootoutHome !== undefined ? "PENS" : "FT"}
        <span className="text-[12px] font-medium text-faint">
          {live.minute}'
          {live.shootoutHome !== null && live.shootoutHome !== undefined
            ? ` · ${live.shootoutHome}–${live.shootoutAway ?? 0}`
            : ""}
        </span>
      </span>
    );
  }
  if (halfTime) {
    return (
      <span className="inline-flex h-8 items-center gap-2 rounded-full border border-amber-400/60 bg-amber-400/15 px-3 text-[15px] font-semibold tabnum tracking-[0.06em] text-amber-200">
        HT
        <span className="text-[12px] font-medium text-amber-200/80">45'</span>
      </span>
    );
  }
  if (live.paused) {
    return (
      <span
        aria-label={`Match paused at ${live.minute} minutes`}
        className="inline-flex h-8 items-center gap-2 rounded-full border border-amber-400/60 bg-amber-400/15 px-3 text-[15px] font-semibold tabnum tracking-[0.04em] text-amber-200"
      >
        <span className="h-2.5 w-2.5 rounded-full bg-amber-400" />
        PAUSED
        <span className="text-[12px] font-medium text-amber-200/80">{live.minute}'</span>
      </span>
    );
  }
  return (
    <span
      aria-label={`Live at ${live.minute} minutes`}
      className="inline-flex h-8 items-center gap-2 rounded-full border border-emerald-400/60 bg-emerald-400/15 px-3.5 text-[16px] font-semibold tabnum tracking-[0.04em] text-emerald-200"
    >
      <span className="relative flex h-2.5 w-2.5">
        <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-emerald-400 opacity-75" />
        <span className="relative inline-flex h-2.5 w-2.5 rounded-full bg-emerald-400" />
      </span>
      {live.minute}'
    </span>
  );
}

function TeamHeader({
  team,
  side,
  possessing,
  onNavigate,
}: {
  team: LiveTeam;
  side: "home" | "away";
  possessing: boolean;
  onNavigate: Navigate;
}) {
  const accent = visibleKitColor(team.primaryColor);
  const accentText = readableText(accent);
  return (
    <div
      className={cn(
        "relative flex min-w-0 flex-col gap-1.5 pb-1.5",
        side === "home" ? "items-start text-left" : "items-end text-right",
      )}
    >
      <div
        className={cn(
          "flex min-w-0 items-center gap-2.5",
          side === "home" ? "justify-start text-left" : "justify-end text-right",
        )}
      >
        {side === "home" ? (
          <ClubBadge
            shortName={team.shortName}
            primaryColor={team.primaryColor}
            secondaryColor={team.secondaryColor}
            badgeShape={team.badgeShape}
            badgePattern={team.badgePattern}
            badgeMotif={team.badgeMotif}
            badgeEstablished={team.badgeEstablished}
            badgeText={team.badgeText}
            size="md"
            title={team.name}
          />
        ) : null}
        <div className="min-w-0">
          <EntityLink
            kind="club"
            id={team.clubId}
            label={team.name}
            onNavigate={onNavigate}
            className="block max-w-full truncate text-[15px] font-medium text-paper"
          />
          <div
            className={cn(
              "mt-0.5 flex min-h-[22px] items-center gap-2",
              side === "away" && "justify-end",
            )}
          >
            <span className="text-[12px] tracking-[0.08em] text-faint">
              {team.isUser ? "Your club" : side === "home" ? "Home" : "Away"}
            </span>
            {possessing ? (
              <span
                className="inline-flex h-[22px] shrink-0 items-center gap-1 whitespace-nowrap rounded-full px-2 text-[12px] font-semibold tracking-[0.04em]"
                style={{ backgroundColor: accent, color: accentText }}
              >
                <BallIcon size={12} />
                IN POSSESSION
              </span>
            ) : null}
          </div>
        </div>
        {side === "away" ? (
          <ClubBadge
            shortName={team.shortName}
            primaryColor={team.primaryColor}
            secondaryColor={team.secondaryColor}
            badgeShape={team.badgeShape}
            badgePattern={team.badgePattern}
            badgeMotif={team.badgeMotif}
            badgeEstablished={team.badgeEstablished}
            badgeText={team.badgeText}
            size="md"
            title={team.name}
          />
        ) : null}
      </div>
      {possessing ? (
        <span
          className="absolute inset-x-0 bottom-0 h-[3px] rounded-full"
          style={{ backgroundColor: accent }}
        />
      ) : null}
    </div>
  );
}

type GroupedLiveGoal = {
  key: string;
  actorId: number | null;
  actorName: string;
  minutes: number[];
};

function groupedGoalsFor(live: LiveMatch, side: "home" | "away"): GroupedLiveGoal[] {
  const groups = new Map<string, GroupedLiveGoal>();
  for (const event of live.events) {
    if (event.kind !== "goal" || event.side !== side) continue;
    const key =
      event.actorId !== null && event.actorId !== undefined
        ? `id:${event.actorId}`
        : `name:${event.actorName ?? "Goal"}`;
    const existing = groups.get(key);
    if (existing) {
      existing.minutes.push(event.minute);
      existing.minutes.sort((first, second) => first - second);
    } else {
      groups.set(key, {
        key,
        actorId: event.actorId ?? null,
        actorName: event.actorName ?? "Goal",
        minutes: [event.minute],
      });
    }
  }
  return [...groups.values()].sort(
    (first, second) =>
      (first.minutes[0] ?? 0) - (second.minutes[0] ?? 0) ||
      first.actorName.localeCompare(second.actorName),
  );
}

function GoalScorers({ live, onNavigate }: { live: LiveMatch; onNavigate: Navigate }) {
  const homeGoals = groupedGoalsFor(live, "home");
  const awayGoals = groupedGoalsFor(live, "away");
  return (
    <div className="grid grid-cols-2 gap-3 border-t border-line-soft px-4 py-1.5 text-[12px] leading-relaxed">
      <GoalList goals={homeGoals} align="left" onNavigate={onNavigate} />
      <GoalList goals={awayGoals} align="right" onNavigate={onNavigate} />
    </div>
  );
}

function GoalList({
  goals,
  align,
  onNavigate,
}: {
  goals: GroupedLiveGoal[];
  align: "left" | "right";
  onNavigate: Navigate;
}) {
  return (
    <div className={cn("min-w-0", align === "right" ? "text-right" : "text-left")}>
      {goals.map((goal) => (
        <span key={goal.key} className="mr-2 inline-block whitespace-nowrap text-muted">
          {goal.actorId !== null ? (
            <EntityLink
              kind="player"
              id={goal.actorId}
              label={goal.actorName}
              onNavigate={onNavigate}
              className="font-medium text-paper"
            />
          ) : (
            <span className="font-medium text-paper">{goal.actorName}</span>
          )}{" "}
          <span className="tabnum text-faint">
            {goal.minutes.map((minute) => `${minute}'`).join(", ")}
          </span>
        </span>
      ))}
    </div>
  );
}

function LiveCommentaryBanner({
  live,
  goalFlash,
  onNavigate,
}: {
  live: LiveMatch;
  goalFlash: GoalFlash | null;
  onNavigate: Navigate;
}) {
  const possessionTeam = live.ball.possession === "home" ? live.home : live.away;
  const activeTeam = goalFlash?.team ?? possessionTeam;
  const textColor = readableText(activeTeam.primaryColor);
  const latest = live.events[live.events.length - 1];
  const line = latest
    ? commentaryFor(latest, live.home, live.away, live.rivalryKind)
    : null;

  return (
    <section
      className={cn(
        "relative shrink-0 overflow-hidden rounded-md border-2 border-white/15 px-4 py-3.5 shadow-[inset_0_1px_0_rgba(255,255,255,0.14),0_10px_28px_-18px_rgba(0,0,0,0.95)] transition-colors duration-200",
        goalFlash && "goal-flash-pulse border-white/45",
      )}
      style={
        {
          color: goalFlash ? "#f8fafc" : textColor,
          backgroundColor: activeTeam.primaryColor,
          backgroundImage: goalFlash
            ? undefined
            : `linear-gradient(0deg, ${activeTeam.secondaryColor} 0 5px, transparent 5px), linear-gradient(90deg, rgba(7, 10, 14, 0.24), rgba(7, 10, 14, 0.02))`,
          ...(goalFlash
            ? {
                "--goal-primary": activeTeam.primaryColor,
                "--goal-secondary": activeTeam.secondaryColor,
              }
            : {}),
        } as CSSProperties
      }
      aria-live="polite"
    >
      <div className={cn("flex items-center justify-between gap-3", goalFlash && "goal-flash-text")}>
        <div className="flex min-w-0 items-center gap-2">
          <ClubBadge
            shortName={activeTeam.shortName}
            primaryColor={activeTeam.primaryColor}
            secondaryColor={activeTeam.secondaryColor}
            badgeShape={activeTeam.badgeShape}
            badgePattern={activeTeam.badgePattern}
            badgeMotif={activeTeam.badgeMotif}
            badgeEstablished={activeTeam.badgeEstablished}
            badgeText={activeTeam.badgeText}
            size="sm"
            title={activeTeam.name}
          />
          <span
            className={cn(
              "truncate text-[12px] font-semibold tracking-[0.16em]",
              goalFlash ? "opacity-100" : "opacity-90",
            )}
          >
            {goalFlash ? "GOAL" : `${possessionTeam.name.toUpperCase()} · POSSESSION`}
          </span>
        </div>
        <span
          className={cn(
            "shrink-0 text-[12px] font-semibold tabnum",
            goalFlash ? "opacity-100" : "opacity-85",
          )}
        >
          {goalFlash
            ? goalFlash.score
            : live.paused
              ? live.minute === 45
                ? "HALF TIME"
                : "PAUSED"
              : `LIVE · ${live.minute}'`}
        </span>
      </div>

      {goalFlash ? (
        <div className="goal-flash-text mt-1.5 flex flex-wrap items-baseline gap-x-3 gap-y-1">
          <span className="text-[22px] font-bold leading-tight tracking-[0.02em]">
            GOAL! {goalFlash.minute}' —{" "}
            {goalFlash.scorerId !== null ? (
              <EntityLink
                kind="player"
                id={goalFlash.scorerId}
                label={goalFlash.scorer}
                onNavigate={onNavigate}
                className="font-bold text-inherit"
              />
            ) : (
              goalFlash.scorer
            )}
          </span>
          <span className="text-[13px] font-semibold opacity-95">
            <EntityLink
              kind="club"
              id={goalFlash.team.clubId}
              label={goalFlash.team.name}
              onNavigate={onNavigate}
              className="font-semibold text-inherit"
            />{" "}
            · {goalFlash.score}
          </span>
        </div>
      ) : (
        <div className="mt-1.5 flex min-w-0 items-start gap-2.5">
          <span className="shrink-0 rounded border border-current/30 bg-black/20 px-2 py-0.5 text-[12px] font-semibold tracking-[0.08em]">
            {line?.label ?? (live.paused ? "PAUSED" : "LIVE")}
          </span>
          <p className="min-w-0 text-[14px] font-medium leading-snug opacity-95">
            {line ? (
              <LinkifiedText
                text={line.text}
                entities={liveLinkEntities(live)}
                onNavigate={onNavigate}
              />
            ) : (
              "Waiting for the first passage of play…"
            )}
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
  const halfTime = !locked && live.paused && live.minute === 45;
  const playBlocked = live.paused && subSelectionActive;
  const playLabel = locked
    ? "Full time"
    : halfTime
      ? "▶ Start 2nd Half"
      : live.paused
        ? "▶ Resume"
        : "❚❚ Pause";
  return (
    <div className="flex shrink-0 flex-wrap items-center gap-2 border border-line bg-ink-900 px-2.5 py-2">
      <button
        type="button"
        onClick={onTogglePause}
        disabled={locked || playBlocked}
        title={playBlocked ? "Finish or cancel the substitution first" : undefined}
        className={cn(
          "flex h-9 min-w-[132px] items-center justify-center gap-2 border px-4 text-[13px] font-semibold tracking-[0.06em] disabled:opacity-40",
          locked
            ? "border-line bg-ink-850 text-muted"
            : halfTime
              ? "border-mint/70 bg-mint/25 text-mint shadow-[0_0_18px_-8px_var(--color-mint)] hover:bg-mint/35"
              : live.paused
                ? "border-mint/60 bg-mint/15 text-mint hover:bg-mint/25"
                : "border-gold/55 bg-gold/12 text-gold hover:bg-gold/20",
        )}
      >
        {playLabel}
        <span className="text-[12px] font-medium tracking-[0.08em] opacity-70">SPACE</span>
      </button>
      {halfTime ? (
        <span className="text-[12px] font-semibold uppercase tracking-[0.08em] text-amber-300">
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
        onChange={(value) => onSpeed(value as Speed)}
      />
      <Segmented
        label="Commentary"
        values={MODES.map((entry) => ({ value: entry.value, label: entry.label }))}
        active={mode}
        onChange={(value) => onMode(value as CommentaryMode)}
      />
      <div className="ml-auto flex items-center gap-2">
        <SfxControls variant="career" />
        <button
          type="button"
          onClick={onSimulate}
          disabled={locked}
          className="h-7 border border-line bg-ink-850 px-2.5 text-[12px] tracking-[0.1em] text-muted hover:border-gold/40 hover:text-gold disabled:opacity-40"
        >
          Simulate to full time
        </button>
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
      <span className="text-[12px] tracking-[0.14em] text-faint">{label}</span>
      <div className="flex items-center">
        {values.map((entry) => (
          <button
            key={entry.value}
            type="button"
            onClick={() => onChange(entry.value)}
            className={cn(
              "-ml-px h-7 border px-2 text-[12px] tracking-[0.06em] first:ml-0",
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

function PitchZoneStrip({ live, onNavigate }: { live: LiveMatch; onNavigate: Navigate }) {
  const length = Math.max(0, Math.min(4, live.ball.zoneLength));
  const lane = Math.max(0, Math.min(2, live.ball.zoneLane));
  const possessionTeam = live.ball.possession === "home" ? live.home : live.away;
  const activeThird = length <= 1 ? 0 : length === 2 ? 1 : 2;
  const lanes = ["Left", "Centre", "Right"];
  const accent = visibleKitColor(possessionTeam.primaryColor);
  const textColor = readableText(accent);

  return (
    <div className="shrink-0 border border-line bg-ink-900 px-2.5 py-1.5">
      <div className="flex items-center justify-between gap-2 text-[12px] tracking-[0.08em]">
        <span className="text-faint">PITCH ZONE · MOMENTUM</span>
        <span className="inline-flex truncate items-center gap-1 text-muted">
          <EntityLink
            kind="club"
            id={possessionTeam.clubId}
            label={possessionTeam.shortName}
            onNavigate={onNavigate}
            className="font-normal text-muted"
          />{" "}
          · {lanes[lane]} · {["Home third", "Midfield", "Away third"][activeThird]}
        </span>
      </div>
      <div className="relative mt-1 grid h-[22px] grid-cols-3 gap-px overflow-hidden border border-line-soft">
        {["Home Third", "Midfield", "Away Third"].map((label, index) => (
          <div
            key={label}
            className={cn(
              "flex items-center justify-center border-r border-line-soft text-[12px] font-semibold tracking-[0.12em] last:border-r-0",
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
    <div className="flex flex-col gap-1">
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
      <div className="flex items-center justify-between text-[12px]">
        <span className="w-10 text-left tabnum text-paper">{home}</span>
        <span className="tracking-[0.08em] text-faint">{label}</span>
        <span className="w-10 text-right tabnum text-paper">{away}</span>
      </div>
      <div className="mt-0.5 flex h-[4px] gap-[2px]">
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

function EventsFeed({
  live,
  feed,
  onNavigate,
}: {
  live: LiveMatch;
  feed: LiveEvent[];
  onNavigate: Navigate;
}) {
  const entities = liveLinkEntities(live);
  return (
    <div className="flex flex-col">
      {feed.map((event) => {
        const line = commentaryFor(event, live.home, live.away, live.rivalryKind);
        return (
          <div
            key={event.id}
            className={cn(
              "flex items-start gap-2 border-b border-line-soft px-2.5 py-1.5 text-[13px] leading-snug",
              line.tone === "goal" && "bg-mint/[0.06]",
            )}
          >
            <span className="w-7 shrink-0 pt-[1px] text-right text-[12px] tabnum text-faint">
              {event.minute}'
            </span>
            <span className={cn("mt-[5px] h-1.5 w-1.5 shrink-0 rounded-full", TONE_DOT[line.tone])} />
            <span
              className={cn(
                "mt-[1px] inline-flex h-[20px] min-w-[58px] shrink-0 items-center justify-center border px-1.5 text-[12px] font-semibold tracking-[0.06em]",
                TONE_LABEL[line.tone],
              )}
            >
              {line.label ?? "PLAY"}
            </span>
            <span
              className={cn(
                "min-w-0 text-paper",
                line.tone === "goal" && "font-semibold text-paper",
              )}
            >
              <LinkifiedText
                text={line.text}
                entities={entities}
                onNavigate={onNavigate}
              />
            </span>
          </div>
        );
      })}
    </div>
  );
}

function PitchAlertsStrip({ problems }: { problems: LiveMatch["pitchProblems"] }) {
  const [collapsed, setCollapsed] = useState(false);
  if (!problems || problems.length === 0) return null;
  const critical = problems.some((problem) => problem.severity === "critical");
  return (
    <div
      className={cn(
        "shrink-0 border-b px-2.5 py-2",
        critical ? "border-red-400/45 bg-red-400/[0.08]" : "border-amber-400/45 bg-amber-400/[0.08]",
      )}
    >
      <div className="flex items-center justify-between gap-2">
        <span
          className={cn(
            "text-[11px] font-semibold tracking-[0.14em]",
            critical ? "text-red-200" : "text-amber-200",
          )}
        >
          PITCH ALERT{problems.length > 1 ? "S" : ""} · {problems.length}
        </span>
        <button
          type="button"
          onClick={() => setCollapsed((value) => !value)}
          className="h-5 border border-current/25 px-1.5 text-[10px] font-semibold tracking-[0.08em] text-muted hover:text-paper"
        >
          {collapsed ? "SHOW" : "HIDE"}
        </button>
      </div>
      {!collapsed ? (
        <div className="mt-1.5 flex flex-col gap-1">
          {problems.map((problem, index) => (
            <div
              key={`${problem.kind}-${index}`}
              className="flex min-w-0 items-center gap-1.5 text-[12px] leading-snug"
            >
              <span
                className={cn(
                  "shrink-0 rounded border px-1 py-px text-[10px] font-semibold tracking-[0.08em]",
                  problem.severity === "critical"
                    ? "border-red-400/50 bg-red-400/15 text-red-200"
                    : "border-amber-400/50 bg-amber-400/15 text-amber-200",
                )}
              >
                {problem.severity === "critical" ? "CRITICAL" : "WARNING"}
              </span>
              <span
                className="min-w-0 flex-1 truncate text-paper"
                title={`${problem.headline}: ${problem.detail}`}
              >
                <span className="font-semibold">{problem.headline}</span>
                <span className="text-muted"> — {problem.detail}</span>
              </span>
              <span
                className="max-w-[46%] shrink-0 truncate text-[11px] font-medium text-mint"
                title={problem.suggestedLever}
              >
                {problem.suggestedLever}
              </span>
            </div>
          ))}
        </div>
      ) : null}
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
  busy,
  attention,
  onSelectOff,
  onConfirmSub,
  onCancel,
  onDismissAttention,
  onTactics,
  onNavigate,
}: {
  live: LiveMatch;
  tab: TouchlineTab;
  onTab: (tab: TouchlineTab) => void;
  opponent: LiveTeam;
  userOnPitch: LivePlayer[];
  userBench: LivePlayer[];
  substitutionsUsed: number;
  selectedOff: number | null;
  busy: boolean;
  attention: MatchAttention | null;
  onSelectOff: (id: number) => void;
  onConfirmSub: (playerOn: number) => void;
  onCancel: () => void;
  onDismissAttention: () => void;
  onTactics: (
    change: Partial<{ formation: string; mentality: string; passing: string; pressing: string; marking: string }>,
  ) => void;
  onNavigate: Navigate;
}) {
  const userTeam = live.userSide === "home" ? live.home : live.away;
  const locked = live.finished || live.committed;
  const canSub = !locked && live.substitutionsLeft > 0;
  const offPlayer = userOnPitch.find((player) => player.id === selectedOff) ?? null;
  const tabs: Array<{ value: TouchlineTab; label: string }> = [
    { value: "team", label: "My Team" },
    { value: "opposition", label: "Opposition" },
    { value: "tactics", label: "Tactics" },
  ];

  return (
    <Panel
      title="Touchline"
      className="min-h-[420px] xl:min-h-0 xl:flex-1"
      right={
        <span
          className={cn(
            "inline-flex h-6 items-center rounded border px-2 text-[12px] font-semibold tabnum tracking-[0.04em]",
            live.substitutionsLeft === 0
              ? "border-amber-400/45 bg-amber-400/10 text-amber-300"
              : "border-line bg-ink-900 text-paper",
          )}
        >
          Subs: {substitutionsUsed}/{live.maxSubstitutions}
        </span>
      }
      bodyClassName="flex min-h-0 flex-1 flex-col"
    >
      <PitchAlertsStrip problems={live.pitchProblems ?? []} />
      <div className="flex shrink-0 border-b border-line bg-ink-900/60">
        {tabs.map((entry) => (
          <button
            key={entry.value}
            type="button"
            onClick={() => onTab(entry.value)}
            className={cn(
              "h-9 flex-1 border-b-2 px-2 text-[13px] font-semibold tracking-[0.04em]",
              tab === entry.value
                ? "border-mint text-mint"
                : "border-transparent text-muted hover:text-paper",
            )}
          >
            {entry.label}
          </button>
        ))}
      </div>

      {attention ? (
        <div
          className={cn(
            "flex shrink-0 flex-wrap items-center justify-between gap-2 border-b px-3 py-2 text-[13px] font-medium",
            attention.kind === "red_card"
              ? "border-red-400/40 bg-red-400/12 text-red-200"
              : "border-amber-400/45 bg-amber-400/12 text-amber-200",
          )}
        >
          <span className="min-w-0 truncate">
            {attention.kind === "injury" ? "INJURY" : "RED CARD"} ·{" "}
            {attention.id >= 0 ? (
              <EntityLink
                kind="player"
                id={attention.id}
                label={attention.name}
                onNavigate={onNavigate}
                className="font-medium text-inherit"
              />
            ) : (
              attention.name
            )}{" "}
            · {attention.minute}' — match paused
          </span>
          <button
            type="button"
            onClick={onDismissAttention}
            className="h-6 shrink-0 border border-current/30 px-2 text-[12px] font-semibold hover:bg-white/10"
          >
            Dismiss
          </button>
        </div>
      ) : null}

      {offPlayer ? (
        <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-amber-400/45 bg-amber-400/12 px-3 py-2">
          <p className="min-w-0 truncate text-[13px] font-semibold text-amber-200">
            Subbing off:{" "}
            <EntityLink
              kind="player"
              id={offPlayer.id}
              label={offPlayer.name}
              onNavigate={onNavigate}
              className="font-semibold text-amber-100"
            />
          </p>
          <button
            type="button"
            onClick={onCancel}
            className="h-7 shrink-0 border border-amber-400/55 bg-ink-900/60 px-2.5 text-[12px] font-semibold tracking-[0.04em] text-amber-200 hover:bg-amber-400/20"
          >
            Cancel
          </button>
        </div>
      ) : null}

      <div
        className={cn(
          "flex min-h-0 flex-1 flex-col",
          tab === "team" ? "overflow-hidden" : "overflow-y-auto",
        )}
      >
        {tab === "team" ? (
          <MyTeamTab
            live={live}
            userTeam={userTeam}
            bench={userBench}
            onPitch={userOnPitch}
            selectedOff={selectedOff}
            canSub={canSub}
            busy={busy}
            attentionId={attention?.id ?? null}
            substitutionsUsed={substitutionsUsed}
            onSelectOff={onSelectOff}
            onConfirmSub={onConfirmSub}
            onTactics={onTactics}
            onNavigate={onNavigate}
          />
        ) : null}
        {tab === "opposition" ? (
          <OppositionTab live={live} team={opponent} onNavigate={onNavigate} />
        ) : null}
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
  canSub,
  busy,
  attentionId,
  substitutionsUsed,
  onSelectOff,
  onConfirmSub,
  onTactics,
  onNavigate,
}: {
  live: LiveMatch;
  userTeam: LiveTeam;
  bench: LivePlayer[];
  onPitch: LivePlayer[];
  selectedOff: number | null;
  canSub: boolean;
  busy: boolean;
  attentionId: number | null;
  substitutionsUsed: number;
  onSelectOff: (id: number) => void;
  onConfirmSub: (playerOn: number) => void;
  onTactics: (
    change: Partial<{ formation: string; mentality: string; passing: string; pressing: string; marking: string }>,
  ) => void;
  onNavigate: Navigate;
}) {
  const locked = live.finished || live.committed;
  const sortedOnPitch = sortPlayersByPosition(onPitch);
  const sortedBench = sortPlayersByPosition(bench);
  const sentOff = sortPlayersByPosition(userTeam.players.filter((player) => player.sentOff));
  const outPlayer =
    [...onPitch, ...sentOff].find((player) => player.id === selectedOff) ?? null;

  return (
    <div className="grid min-h-0 flex-1 grid-cols-1 overflow-hidden min-[960px]:grid-cols-[minmax(0,0.94fr)_minmax(0,1.06fr)]">
      <div className="flex min-h-0 flex-col gap-2 overflow-y-auto border-b border-line-soft p-2.5 min-[960px]:border-b-0 min-[960px]:border-r">
        <InlineTactics live={live} busy={busy} onChange={onTactics} />
        <TacticalPitch
          live={live}
          players={onPitch}
          selectedOff={selectedOff}
          attentionId={attentionId}
          onSelect={onSelectOff}
          onNavigate={onNavigate}
        />
      </div>

      <div className="min-h-0 overflow-y-auto">
        <div className="flex items-center justify-between border-b border-line-soft bg-ink-900/40 px-2.5 py-1.5 text-[12px] tracking-[0.08em] text-faint">
          <span className="inline-flex items-center gap-1">
            <EntityLink
              kind="club"
              id={userTeam.clubId}
              label={userTeam.name}
              onNavigate={onNavigate}
              className="font-normal uppercase text-faint"
            />{" "}
            · {live.userTactics.formation}
          </span>
          <span className="font-semibold tabnum text-paper">
            Subs: {substitutionsUsed}/{live.maxSubstitutions}
          </span>
        </div>
        <div className="flex items-center gap-1.5 border-b border-line-soft px-2 py-1 text-[12px] font-semibold tracking-[0.08em] text-faint">
          <span className="w-[30px] shrink-0">POS</span>
          <span className="min-w-0 flex-1">NAME</span>
          <span className="w-[96px] shrink-0 text-center">COND</span>
          <span className="w-7 shrink-0 text-right">RAT</span>
          <span className="w-[52px] shrink-0 text-right">SUB</span>
        </div>
        {sortedOnPitch.map((player) => (
          <PitchPlayerRow
            key={player.id}
            player={player}
            selected={selectedOff === player.id}
            flagged={attentionId === player.id}
            canSub={canSub}
            onSub={() => onSelectOff(player.id)}
            onNavigate={onNavigate}
          />
        ))}

        {sentOff.length > 0 ? (
          <div className="border-b border-line-soft">
            <div className="bg-red-400/10 px-2.5 py-1 text-[12px] font-semibold uppercase tracking-[0.1em] text-red-300">
              Sent off · {sentOff.length}
            </div>
            {sentOff.map((player) => (
              <div
                key={player.id}
                className={cn(
                  "flex h-[34px] items-center gap-1.5 border-b border-line-soft px-2 text-[13px]",
                  attentionId === player.id
                    ? "bg-red-400/20 shadow-[inset_2px_0_0_#f87171]"
                    : "bg-red-400/[0.06]",
                )}
              >
                <PositionBadge
                  code={player.position}
                  group={player.positionGroup}
                  className="min-w-[28px] shrink-0 px-0.5"
                />
                <EntityLink
                  kind="player"
                  id={player.id}
                  label={player.name}
                  onNavigate={onNavigate}
                  className="min-w-0 flex-1 truncate font-medium text-red-200"
                />
                <span className="shrink-0 text-[12px] font-semibold tracking-[0.06em] text-red-300">
                  RED CARD
                </span>
              </div>
            ))}
          </div>
        ) : null}

        <div
          className={cn(
            "flex items-center justify-between border-y border-line-soft px-2.5 py-1.5 text-[12px] font-semibold tracking-[0.06em]",
            selectedOff !== null ? "bg-mint/10 text-mint" : "bg-ink-900/40 text-faint",
          )}
        >
          <span>BENCH · {sortedBench.length}</span>
          <span>
            {selectedOff !== null
              ? "Pick a replacement and click Bring On"
              : live.substitutionsLeft === 0
                ? "All substitutions used"
                : "Click Sub or a player on the pitch"}
          </span>
        </div>
        {sortedBench.length === 0 ? (
          <p className="px-2.5 py-2 text-[13px] text-muted">No fit substitutes left.</p>
        ) : (
          sortedBench.map((player) => {
            const fit = outPlayer
              ? familiarity(outPlayer.position, player.position) !== "out"
              : true;
            return (
              <BenchPlayerRow
                key={player.id}
                player={player}
                highlighted={selectedOff !== null}
                fits={fit}
                disabled={selectedOff === null || busy || locked || live.substitutionsLeft === 0}
                onBringOn={() => onConfirmSub(player.id)}
                onNavigate={onNavigate}
              />
            );
          })
        )}
      </div>
    </div>
  );
}

function InlineTactics({
  live,
  busy,
  onChange,
}: {
  live: LiveMatch;
  busy: boolean;
  onChange: (
    change: Partial<{ formation: string; mentality: string; passing: string; pressing: string; marking: string }>,
  ) => void;
}) {
  const locked = live.finished || live.committed || busy;
  return (
    <div className="grid shrink-0 grid-cols-2 gap-1.5">
      <CompactSelect
        label="Formation"
        value={live.userTactics.formation}
        options={FORMATIONS.map((value) => ({ value, label: value }))}
        disabled={locked}
        onChange={(value) => onChange({ formation: value })}
      />
      <CompactSelect
        label="Mentality"
        value={live.userTactics.mentality}
        options={MENTALITIES.map((value) => ({
          value,
          label: value.charAt(0).toUpperCase() + value.slice(1),
        }))}
        disabled={locked}
        onChange={(value) => onChange({ mentality: value })}
      />
      <CompactSelect
        label="Passing"
        value={live.userTactics.passing}
        options={PASSING.map((value) => ({
          value,
          label: value.charAt(0).toUpperCase() + value.slice(1),
        }))}
        disabled={locked}
        onChange={(value) => onChange({ passing: value })}
      />
      <CompactSelect
        label="Pressing"
        value={live.userTactics.pressing}
        options={PRESSING.map((value) => ({
          value,
          label: value.charAt(0).toUpperCase() + value.slice(1),
        }))}
        disabled={locked}
        onChange={(value) => onChange({ pressing: value })}
      />
      <CompactSelect
        label="Marking"
        title="Zonal: holds shape vs. Short passing · Mixed: balanced zonal base with key-runner tracking · Man-Marking: disrupts Direct play & runners, higher stamina & card risk"
        value={live.userTactics.marking}
        options={MARKING_OPTIONS}
        disabled={locked}
        onChange={(value) => onChange({ marking: value })}
      />
    </div>
  );
}

function CompactSelect({
  label,
  title,
  value,
  options,
  disabled,
  onChange,
}: {
  label: string;
  title?: string;
  value: string;
  options: Array<{ value: string; label: string }>;
  disabled: boolean;
  onChange: (value: string) => void;
}) {
  return (
    <label title={title} className="flex min-w-0 flex-col gap-0.5 text-[12px] text-faint">
      <span className="uppercase tracking-[0.06em]">{label}</span>
      <select
        value={value}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value)}
        className="h-7 min-w-0 rounded border border-line bg-ink-950 px-1.5 text-[12px] text-paper outline-none focus:border-mint/50 disabled:opacity-45"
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

function TacticalPitch({
  live,
  players,
  selectedOff,
  attentionId,
  onSelect,
  onNavigate,
}: {
  live: LiveMatch;
  players: LivePlayer[];
  selectedOff: number | null;
  attentionId: number | null;
  onSelect: (id: number) => void;
  onNavigate: Navigate;
}) {
  const assigned = assignPlayersToFormation(
    sortPlayersByPosition(players),
    live.userTactics.formation,
  );
  return (
    <div className="flex min-h-[440px] flex-1 shrink-0 flex-col gap-1.5">
      <div className="flex shrink-0 items-center justify-between text-[12px] uppercase tracking-[0.08em] text-faint">
        <span>Live shape · {live.userTactics.formation}</span>
        <span>{players.length} on pitch</span>
      </div>
      <div className="@container pitch-live-shell relative min-h-[420px] w-full flex-1 shrink-0 overflow-hidden rounded-lg border border-emerald-400/15 bg-ink-950">
        <div className="absolute inset-x-2 inset-y-2 rounded border border-emerald-400/14" />
        <div className="absolute left-1/2 top-1/2 h-16 w-16 -translate-x-1/2 -translate-y-1/2 rounded-full border border-emerald-400/12" />
        <div className="absolute left-1/2 top-1/2 h-px w-full -translate-y-1/2 bg-emerald-400/[0.08]" />
        <div className="absolute left-1/2 top-0 h-[15%] w-[34%] -translate-x-1/2 border-x border-b border-emerald-400/12" />
        <div className="absolute bottom-0 left-1/2 h-[15%] w-[48%] -translate-x-1/2 border-x border-t border-emerald-400/12" />
        <div className="absolute inset-x-[3%] inset-y-[6%]">
        {assigned.map(({ slot, player }) => {
          if (!player) return null;
          const selected = selectedOff === player.id;
          const flagged = attentionId === player.id;
          const fit = familiarity(slot.position, player.position);
          const surname = player.name.split(" ").slice(-1)[0] ?? player.name;
          const condition = Math.round(player.stamina ?? 0);
          return (
            <div
              key={slot.index}
              role="button"
              tabIndex={0}
              onClick={() => onSelect(player.id)}
              onKeyDown={(event) => {
                if (event.key === "Enter" || event.key === " ") {
                  event.preventDefault();
                  onSelect(player.id);
                }
              }}
              title={`${player.name} · ${player.position} · ${slot.position} · condition ${condition}`}
              className={cn(
                "pitch-live-slot absolute z-10 flex w-[74px] -translate-x-1/2 -translate-y-1/2 flex-col gap-0.5 rounded-md border px-1.5 py-1 text-left transition-colors",
                selected
                  ? "border-amber-300/80 bg-amber-400/20 shadow-[0_0_14px_-4px_rgba(251,191,36,0.9)]"
                  : flagged
                    ? "border-red-400/70 bg-red-400/18"
                    : fit === "out"
                      ? "border-amber-400/30 bg-ink-900/95 hover:border-amber-300/60"
                      : "border-white/10 bg-ink-900/95 hover:border-emerald-400/45",
              )}
              style={{ left: `${slot.x}%`, top: `${slot.y}%` }}
            >
              <span className="flex w-full items-center justify-between gap-1">
                <EntityLink
                  kind="player"
                  id={player.id}
                  label={surname}
                  onNavigate={onNavigate}
                  className={cn(
                    "pitch-live-name min-w-0 truncate text-[12px] font-semibold",
                    selected ? "text-amber-100" : flagged ? "text-red-200" : "text-paper",
                  )}
                />
                <span
                  className={cn(
                    "shrink-0 text-[12px] font-semibold tabnum",
                    ratingClass(player.rating ?? 0),
                  )}
                >
                  {player.rating == null ? "—" : player.rating.toFixed(1)}
                </span>
              </span>
              <span className="flex w-full items-center gap-1">
                <PositionBadge
                  code={slot.position}
                  className="pitch-live-pos h-[18px] min-w-[24px] rounded-sm px-0.5 text-[12px]"
                />
                <span className="truncate text-[12px] text-muted">{player.position}</span>
              </span>
              {player.pressureState && player.pressureState !== "composed" ? (
                <PressurePill state={player.pressureState} compact />
              ) : null}
              <span className="flex h-[4px] w-full overflow-hidden rounded-full bg-ink-700">
                <span
                  className={cn("block h-full rounded-full", conditionClass(condition))}
                  style={{ width: `${Math.max(3, Math.min(100, condition))}%` }}
                />
              </span>
            </div>
          );
        })}
        </div>
      </div>
    </div>
  );
}

function PitchPlayerRow({
  player,
  selected,
  flagged,
  canSub,
  onSub,
  onNavigate,
}: {
  player: LivePlayer;
  selected: boolean;
  flagged: boolean;
  canSub: boolean;
  onSub: () => void;
  onNavigate: Navigate;
}) {
  return (
    <div
      className={cn(
        "flex h-[34px] items-center gap-1.5 border-b border-line-soft px-2 text-[13px] transition-colors",
        selected
          ? "bg-amber-400/15 shadow-[inset_2px_0_0_#fbbf24]"
          : flagged
            ? "bg-red-400/15 shadow-[inset_2px_0_0_#f87171]"
            : "",
      )}
    >
      <PositionBadge
        code={player.position}
        group={player.positionGroup}
        className="min-w-[28px] shrink-0 px-0.5"
      />
      <span
        className={cn(
          "min-w-0 flex-1 truncate font-medium",
          selected ? "text-amber-100" : flagged ? "text-red-200" : "text-paper",
        )}
      >
        <EntityLink
          kind="player"
          id={player.id}
          label={player.name}
          onNavigate={onNavigate}
          className={cn(
            "font-medium",
            selected ? "text-amber-100" : flagged ? "text-red-200" : "text-paper",
          )}
        />
        <PlayerFlags player={player} />
      </span>
      <ConditionBar
        value={Math.round(player.stamina ?? 0)}
        showValue
        className="w-[96px] shrink-0 justify-center"
      />
      <span className={cn("w-7 shrink-0 text-right tabnum", ratingClass(player.rating ?? 0))}>
        {player.rating == null ? "—" : player.rating.toFixed(1)}
      </span>
      <button
        type="button"
        onClick={onSub}
        disabled={!canSub}
        className={cn(
          "h-7 min-w-[52px] shrink-0 border px-2 text-[12px] font-semibold tracking-[0.03em]",
          selected
            ? "border-amber-400/70 bg-amber-400/20 text-amber-200 hover:bg-amber-400/30"
            : canSub
              ? "border-mint/50 bg-mint/10 text-mint hover:bg-mint/20"
              : "border-line bg-ink-850 text-faint opacity-45",
        )}
      >
        Sub
      </button>
    </div>
  );
}

function BenchPlayerRow({
  player,
  highlighted,
  fits,
  disabled,
  onBringOn,
  onNavigate,
}: {
  player: LivePlayer;
  highlighted: boolean;
  fits: boolean;
  disabled: boolean;
  onBringOn: () => void;
  onNavigate: Navigate;
}) {
  return (
    <div
      className={cn(
        "flex h-[38px] items-center gap-1.5 border-b border-line-soft px-2 text-[13px]",
        disabled ? "text-muted" : "text-paper",
        highlighted && fits && "bg-mint/[0.06] shadow-[inset_2px_0_0_#34d399]",
        highlighted && !fits && "bg-amber-400/[0.05] shadow-[inset_2px_0_0_#fbbf24]",
      )}
    >
      <span className="w-[30px] shrink-0 text-[12px] tabnum text-faint">{player.position}</span>
      <span className="min-w-0 flex-1 truncate font-medium">
        <EntityLink
          kind="player"
          id={player.id}
          label={player.name}
          onNavigate={onNavigate}
          className={cn("font-medium", disabled ? "text-muted" : "text-paper")}
        />
        <PlayerFlags player={player} />
      </span>
      <ConditionBar
        value={Math.round(player.stamina ?? 0)}
        showValue={false}
        className="w-[58px] shrink-0 scale-90 justify-center"
      />
      <span className="w-7 shrink-0 text-right text-[12px] tabnum text-faint">
        {player.rating == null ? "—" : player.rating.toFixed(1)}
      </span>
      <button
        type="button"
        onClick={onBringOn}
        disabled={disabled}
        className={cn(
          "h-7 min-w-[78px] shrink-0 border px-2 text-[12px] font-semibold tracking-[0.03em]",
          disabled
            ? "border-line bg-ink-850 text-faint opacity-45"
            : "border-mint/70 bg-mint/20 text-mint shadow-[0_0_14px_-6px_var(--color-mint)] hover:bg-mint/30",
        )}
      >
        Bring On
      </button>
    </div>
  );
}

function OppositionTab({
  live,
  team,
  onNavigate,
}: {
  live: LiveMatch;
  team: LiveTeam;
  onNavigate: Navigate;
}) {
  const onPitch = sortPlayersByPosition(
    team.players.filter((player) => player.onPitch || player.sentOff),
  );
  return (
    <div className="pb-2">
      <div className="flex items-center justify-between border-b border-line-soft bg-ink-900/40 px-2.5 py-1.5 text-[12px] tracking-[0.1em] text-faint">
        <span className="inline-flex items-center gap-1">
          <EntityLink
            kind="club"
            id={team.clubId}
            label={team.name}
            onNavigate={onNavigate}
            className="font-normal uppercase text-faint"
          />{" "}
          ·{" "}
          <EntityLink
            kind="club"
            id={live.home.clubId}
            label={live.home.shortName}
            onNavigate={onNavigate}
            className="font-normal text-faint"
          />
          v{" "}
          <EntityLink
            kind="club"
            id={live.away.clubId}
            label={live.away.shortName}
            onNavigate={onNavigate}
            className="font-normal text-faint"
          />
        </span>
        <span className="text-[13px] font-semibold tabnum text-paper">{team.score}</span>
      </div>
      <div className="flex items-center gap-1.5 border-b border-line-soft px-2 py-1 text-[12px] font-semibold tracking-[0.08em] text-faint">
        <span className="w-[30px] shrink-0">POS</span>
        <span className="min-w-0 flex-1">NAME</span>
        <span className="w-[96px] shrink-0 text-center">COND</span>
        <span className="w-8 shrink-0 text-right">RAT</span>
      </div>
      {onPitch.map((player) => (
        <div
          key={player.id}
          className="flex h-[34px] items-center gap-1.5 border-b border-line-soft px-2 text-[13px]"
        >
          <PositionBadge
            code={player.position}
            group={player.positionGroup}
            className="min-w-[28px] shrink-0 px-0.5"
          />
          <span className="min-w-0 flex-1 truncate font-medium text-paper">
            <EntityLink
              kind="player"
              id={player.id}
              label={player.name}
              onNavigate={onNavigate}
              className="font-medium text-paper"
            />
            <PlayerFlags player={player} />
          </span>
          <ConditionBar
            value={Math.round(player.stamina ?? 0)}
            showValue
            className="w-[96px] shrink-0 justify-center"
          />
          <span className={cn("w-8 shrink-0 text-right tabnum", ratingClass(player.rating ?? 0))}>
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
      <PressurePill state={player.pressureState} className="ml-1 align-middle" />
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
    change: Partial<{ formation: string; mentality: string; passing: string; pressing: string; marking: string }>,
  ) => void;
}) {
  const locked = live.finished || live.committed || busy;
  return (
    <div className="flex flex-col gap-3 p-2.5">
      <div>
        <p className="text-[13px] font-semibold text-paper">In-match instructions</p>
        <p className="mt-0.5 text-[12px] text-faint">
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
      <TacticsRow
        label="Marking"
        title="Zonal: holds shape vs. Short passing · Mixed: balanced zonal base with key-runner tracking · Man-Marking: disrupts Direct play & runners, higher stamina & card risk"
        values={MARKING_OPTIONS}
        active={live.userTactics.marking}
        disabled={locked}
        onChange={(value) => onChange({ marking: value })}
      />
      <p className="text-[12px] tracking-[0.08em] text-faint">
        {busy ? "Applying instructions…" : "Live tactics — no pause required"}
      </p>
    </div>
  );
}

function TacticsRow({
  label,
  title,
  values,
  active,
  disabled,
  onChange,
}: {
  label: string;
  title?: string;
  values: readonly (string | { value: string; label: string })[];
  active: string;
  disabled: boolean;
  onChange: (value: string) => void;
}) {
  const options = values.map((entry) =>
    typeof entry === "string" ? { value: entry, label: entry } : entry,
  );
  return (
    <div title={title}>
      <p className="mb-1 text-[12px] tracking-[0.1em] text-faint">{label.toUpperCase()}</p>
      <div className="flex flex-wrap items-center">
        {options.map((option) => (
          <button
            key={option.value}
            type="button"
            disabled={disabled}
            onClick={() => onChange(option.value)}
            className={cn(
              "-ml-px h-6 border px-2 text-[13px] capitalize first:ml-0",
              active === option.value ? "segmented-active relative z-10" : "segmented",
              disabled && "opacity-45",
            )}
          >
            {option.label}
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
        <p className="mt-1 text-[13px] leading-relaxed text-muted">{body}</p>
        <div className="mt-3 flex justify-end gap-2">
          <button
            type="button"
            onClick={onCancel}
            className="h-7 border border-line bg-ink-850 px-3 text-[12px] tracking-[0.08em] text-muted hover:text-paper"
          >
            Cancel
          </button>
          <button
            type="button"
            onClick={onConfirm}
            className="h-7 border border-gold/45 bg-gold/15 px-3 text-[12px] font-semibold tracking-[0.08em] text-gold hover:bg-gold/25"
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
  return relativeLuminance(hex) < 0.02 ? "#8a99ad" : hex;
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
