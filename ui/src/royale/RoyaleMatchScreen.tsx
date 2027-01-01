import { useEffect, useMemo, useState } from "react";

import type {
  RoyaleHighlightView_Serialize,
  RoyaleMatchView_Serialize,
  RoyaleMatchdayView_Serialize,
} from "../bindings";
import { cn } from "../lib/format";
import { HpBar } from "./components";
import { ordinal } from "./constants";

function calloutTitle(kind: string): string {
  switch (kind) {
    case "goal":
      return "GOAL!";
    case "woodwork":
      return "WOODWORK!";
    case "save":
      return "BIG SAVE!";
    case "yellow_card":
      return "YELLOW CARD";
    case "red_card":
      return "RED CARD";
    case "full_time":
      return "FULL TIME";
    default:
      return kind.toUpperCase();
  }
}

function calloutStyle(kind: string): { border: string; text: string; glow: string; chip: string } {
  switch (kind) {
    case "goal":
      return {
        border: "border-amber-300/70",
        text: "text-amber-100",
        glow: "royale-goal-flash",
        chip: "bg-amber-300/20 text-amber-100 border-amber-300/60",
      };
    case "woodwork":
      return {
        border: "border-sky-300/65",
        text: "text-sky-100",
        glow: "royale-woodwork-flash",
        chip: "bg-sky-400/15 text-sky-100 border-sky-300/55",
      };
    case "red_card":
      return {
        border: "border-rose-400/70",
        text: "text-rose-100",
        glow: "",
        chip: "bg-rose-500/20 text-rose-100 border-rose-400/60",
      };
    case "yellow_card":
      return {
        border: "border-yellow-400/65",
        text: "text-yellow-100",
        glow: "",
        chip: "bg-yellow-400/15 text-yellow-100 border-yellow-400/55",
      };
    case "save":
      return {
        border: "border-emerald-300/55",
        text: "text-emerald-100",
        glow: "",
        chip: "bg-emerald-400/15 text-emerald-100 border-emerald-300/50",
      };
    default:
      return {
        border: "border-line",
        text: "text-paper",
        glow: "",
        chip: "bg-ink-800 text-paper border-line",
      };
  }
}

function sideName(match: RoyaleMatchView_Serialize, side: string | null): string {
  if (side === "home") return match.homeName;
  if (side === "away") return match.awayName;
  return "";
}

function OtherMatches({ matchday, humanMatch }: {
  matchday: RoyaleMatchdayView_Serialize;
  humanMatch: RoyaleMatchView_Serialize | null;
}) {
  const others = matchday.result.matches.filter((match) => match !== humanMatch);
  if (others.length === 0) return null;
  return (
    <aside className="rounded-xl border border-line bg-ink-900/60 p-3">
      <p className="text-[10px] font-semibold uppercase tracking-[0.16em] text-faint">
        Other Matchdays
      </p>
      <div className="mt-2 space-y-1.5">
        {others.map((match, index) => (
          <div
            key={`${match.homeName}-${match.awayName}-${index}`}
            className="rounded-md border border-line-soft bg-ink-950/40 px-2.5 py-2"
          >
            <div className="flex items-center justify-between gap-2 text-[11px]">
              <span className="min-w-0 flex-1 truncate text-slate-200">
                {match.homeName}
              </span>
              <span className="shrink-0 rounded border border-line bg-ink-900 px-1.5 py-0.5 text-[11px] font-bold tabnum text-paper">
                {match.homeGoals}-{match.awayGoals}
              </span>
              <span className="min-w-0 flex-1 truncate text-right text-slate-200">
                {match.awayName}
              </span>
            </div>
            <div className="mt-1 flex items-center justify-between gap-2 text-[9px] text-faint">
              <span>T{match.homeTier}</span>
              <span>
                {match.homeDamage > 0
                  ? `${match.homeName} -${match.homeDamage} HP`
                  : match.awayDamage > 0
                    ? `${match.awayName} -${match.awayDamage} HP`
                    : "Draw — no damage"}
              </span>
              <span>T{match.awayTier}</span>
            </div>
          </div>
        ))}
      </div>
    </aside>
  );
}

function PostMatchCard({
  matchday,
  humanMatch,
  onContinue,
}: {
  matchday: RoyaleMatchdayView_Serialize;
  humanMatch: RoyaleMatchView_Serialize | null;
  onContinue: () => void;
}) {
  const result = matchday.result;
  const lobby = matchday.lobby;
  const humanIsHome = humanMatch?.homeIsHuman ?? true;
  const humanGoals = humanMatch
    ? humanIsHome
      ? humanMatch.homeGoals
      : humanMatch.awayGoals
    : 0;
  const opponentGoals = humanMatch
    ? humanIsHome
      ? humanMatch.awayGoals
      : humanMatch.homeGoals
    : 0;
  const outcome =
    humanGoals > opponentGoals ? "W" : humanGoals < opponentGoals ? "L" : "D";
  const outcomeLabel =
    outcome === "W" ? "Victory" : outcome === "L" ? "Defeat" : "Draw";
  const outcomeClass =
    outcome === "W"
      ? "border-emerald-300/55 bg-emerald-400/12 text-emerald-100"
      : outcome === "L"
        ? "border-rose-400/55 bg-rose-400/12 text-rose-100"
        : "border-line bg-ink-800 text-muted";

  const hpAfter = Math.max(0, result.humanHpAfter);
  const hpBefore = Math.max(0, result.humanHpBefore);

  return (
    <div className="space-y-4">
      <div
        className={cn(
          "rounded-2xl border p-5 text-center",
          outcome === "W"
            ? "border-emerald-300/40 bg-emerald-400/[0.06]"
            : outcome === "L"
              ? "border-rose-400/40 bg-rose-400/[0.06]"
              : "border-line bg-ink-900/60",
        )}
      >
        <p className="text-[10px] font-bold uppercase tracking-[0.2em] text-faint">
          Full Time · Round {result.round}
        </p>
        <div className="mt-3 flex items-center justify-center gap-4">
          <div className="min-w-0 flex-1 text-right">
            <p className="truncate text-[15px] font-semibold text-paper">
              {humanMatch?.homeName ?? "You"}
            </p>
            <p className="text-[10px] text-faint">
              {humanMatch?.homeDominantTribe ?? ""}
            </p>
          </div>
          <div className="flex shrink-0 items-center gap-2 rounded-xl border border-line bg-ink-950 px-4 py-2">
            <span className="text-[38px] font-black tabnum leading-none text-paper">
              {humanMatch?.homeGoals ?? 0}
            </span>
            <span className="text-[20px] text-faint">-</span>
            <span className="text-[38px] font-black tabnum leading-none text-paper">
              {humanMatch?.awayGoals ?? 0}
            </span>
          </div>
          <div className="min-w-0 flex-1 text-left">
            <p className="truncate text-[15px] font-semibold text-paper">
              {humanMatch?.awayName ?? "Opponent"}
            </p>
            <p className="text-[10px] text-faint">
              {humanMatch?.awayDominantTribe ?? ""}
            </p>
          </div>
        </div>
        <span
          className={cn(
            "mt-4 inline-flex items-center rounded-md border px-3 py-1 text-[12px] font-bold uppercase tracking-[0.12em]",
            outcomeClass,
          )}
        >
          {outcomeLabel}
        </span>
      </div>

      <div className="grid gap-3 md:grid-cols-3">
        <div className="rounded-xl border border-line bg-ink-900/70 p-3.5">
          <p className="text-[10px] font-semibold uppercase tracking-[0.14em] text-faint">
            Damage dealt
          </p>
          <p
            className={cn(
              "mt-1 text-[26px] font-bold tabnum leading-none",
              result.humanDamageDealt > 0 ? "text-emerald-200" : "text-faint",
            )}
          >
            {result.humanDamageDealt > 0 ? `-${result.humanDamageDealt}` : "0"}
          </p>
          <p className="mt-1 text-[10px] text-faint">
            Winner Scout Tier + goal difference
          </p>
        </div>
        <div className="rounded-xl border border-line bg-ink-900/70 p-3.5">
          <p className="text-[10px] font-semibold uppercase tracking-[0.14em] text-faint">
            Damage taken
          </p>
          <p
            className={cn(
              "mt-1 text-[26px] font-bold tabnum leading-none",
              result.humanDamageTaken > 0 ? "text-rose-300" : "text-faint",
            )}
          >
            {result.humanDamageTaken > 0 ? `-${result.humanDamageTaken}` : "0"}
          </p>
          <HpBar hp={hpAfter} maxHp={lobby.human.maxHp} className="mt-2" />
          <p className="mt-1 text-[10px] text-faint">
            HP {hpBefore} → {hpAfter} / {lobby.human.maxHp}
          </p>
        </div>
        <div className="rounded-xl border border-line bg-ink-900/70 p-3.5">
          <p className="text-[10px] font-semibold uppercase tracking-[0.14em] text-faint">
            {result.runFinished ? "Run complete" : "Next up"}
          </p>
          {result.runFinished ? (
            <p
              className={cn(
                "mt-1 text-[20px] font-bold leading-tight",
                result.humanPlacement === 1
                  ? "text-amber-200"
                  : "text-rose-200",
              )}
            >
              {result.humanPlacement === 1
                ? "1st Place — Champion!"
                : `Eliminated — ${ordinal(result.humanPlacement ?? 8)} place`}
            </p>
          ) : (
            <p className="mt-1 text-[20px] font-bold leading-tight text-paper">
              Round {lobby.round} transfer phase
            </p>
          )}
          <p className="mt-1 text-[10px] text-faint">
            {result.eliminated.length > 0
              ? `${result.eliminated.length} manager${
                  result.eliminated.length === 1 ? "" : "s"
                } eliminated this round`
              : "All managers still standing"}
          </p>
        </div>
      </div>

      {result.eliminated.length > 0 ? (
        <div className="rounded-xl border border-line bg-ink-900/55 p-3">
          <p className="text-[10px] font-semibold uppercase tracking-[0.14em] text-faint">
            Eliminated this round
          </p>
          <div className="mt-2 flex flex-wrap gap-1.5">
            {result.eliminated.map((entry) => (
              <span
                key={entry.managerId}
                className={cn(
                  "rounded border px-2 py-1 text-[10px] font-semibold",
                  entry.isHuman
                    ? "border-rose-400/55 bg-rose-400/10 text-rose-200"
                    : "border-line bg-ink-950/50 text-muted",
                )}
              >
                {entry.name} · {ordinal(entry.placement)}
              </span>
            ))}
          </div>
        </div>
      ) : null}

      <div className="flex flex-wrap items-center justify-center gap-2">
        <button
          type="button"
          onClick={onContinue}
          className="flex h-11 min-w-[260px] items-center justify-center rounded-lg border border-emerald-300/70 bg-emerald-400/20 px-5 text-[13px] font-extrabold uppercase tracking-[0.1em] text-emerald-50 shadow-[0_0_24px_rgba(16,185,129,0.25)] transition-colors hover:bg-emerald-400/30"
        >
          {result.runFinished
            ? "View Final Standings →"
            : `Continue to Round ${lobby.round} →`}
        </button>
      </div>
    </div>
  );
}

export function RoyaleMatchScreen({
  matchday,
  onContinue,
}: {
  matchday: RoyaleMatchdayView_Serialize;
  onContinue: () => void;
}) {
  const [showPost, setShowPost] = useState(false);
  const result = matchday.result;
  const humanMatch = useMemo(() => {
    if (result.humanMatchIndex !== null) {
      return result.matches[result.humanMatchIndex] ?? null;
    }
    return (
      result.matches.find((match) => match.homeIsHuman || match.awayIsHuman) ?? null
    );
  }, [result]);

  if (showPost || !humanMatch) {
    return (
      <div className="min-h-dvh bg-ink-950 px-4 py-6 text-paper lg:px-8">
        <div className="mx-auto max-w-[900px]">
          <PostMatchCard
            matchday={matchday}
            humanMatch={humanMatch}
            onContinue={onContinue}
          />
        </div>
      </div>
    );
  }

  return (
    <div className="min-h-dvh bg-ink-950 px-4 py-5 text-paper lg:px-8">
      <div className="mx-auto grid max-w-[1250px] gap-3 xl:grid-cols-[minmax(0,1fr)_260px]">
        <div>
          <HighlightReelWithPost
            matchday={matchday}
            humanMatch={humanMatch}
            onSkip={() => setShowPost(true)}
            onFinished={() => setShowPost(true)}
          />
        </div>
        <div className="space-y-3">
          <OtherMatches matchday={matchday} humanMatch={humanMatch} />
          <div className="rounded-xl border border-line bg-ink-900/55 p-3 text-[10px] leading-relaxed text-faint">
            <p className="font-semibold uppercase tracking-[0.12em] text-muted">
              Matchday rules
            </p>
            <p className="mt-1.5">
              Loser takes winner Scout Tier + goal difference damage. Draws deal
              0. Reduced to 0 HP = eliminated and all drafted cards return to
              the shared pool.
            </p>
          </div>
        </div>
      </div>
    </div>
  );
}

function HighlightReelWithPost({
  matchday,
  humanMatch,
  onSkip,
  onFinished,
}: {
  matchday: RoyaleMatchdayView_Serialize;
  humanMatch: RoyaleMatchView_Serialize;
  onSkip: () => void;
  onFinished: () => void;
}) {
  const highlights = humanMatch.highlights;
  const [eventIndex, setEventIndex] = useState(0);
  const [speed, setSpeed] = useState<1 | 2>(1);

  useEffect(() => {
    if (highlights.length === 0) {
      onFinished();
      return;
    }
    if (eventIndex >= highlights.length) {
      onFinished();
      return;
    }
    const event = highlights[eventIndex];
    const duration = Math.max(350, event.durationMs / speed);
    const timer = window.setTimeout(() => {
      setEventIndex((index) => index + 1);
    }, duration);
    return () => window.clearTimeout(timer);
  }, [eventIndex, speed, highlights, onFinished]);

  if (highlights.length === 0) {
    return null;
  }

  const current: RoyaleHighlightView_Serialize =
    highlights[Math.min(eventIndex, highlights.length - 1)];
  const style = calloutStyle(current.kind);
  const eventCount = Math.max(1, highlights.length);

  return (
    <div className="relative overflow-hidden rounded-2xl border border-line bg-[#070b10]">
      <div className="pointer-events-none absolute inset-0 opacity-60">
        <div className="absolute -left-24 top-0 h-72 w-72 rounded-full bg-emerald-500/10 blur-3xl" />
        <div className="absolute -right-20 bottom-0 h-72 w-72 rounded-full bg-amber-400/10 blur-3xl" />
      </div>

      <div className="relative flex flex-wrap items-center justify-between gap-2 border-b border-line px-4 py-2.5">
        <div>
          <p className="text-[10px] font-semibold uppercase tracking-[0.2em] text-amber-300/85">
            {matchday.gameTitle} · Matchday {matchday.result.round}
          </p>
          <p className="text-[11px] text-faint">
            Highlight {Math.min(eventIndex + 1, eventCount)} / {eventCount} ·{" "}
            {speed}x speed
          </p>
        </div>
        <div className="flex items-center gap-1.5">
          {([1, 2] as const).map((speedOption) => (
            <button
              key={speedOption}
              type="button"
              onClick={() => setSpeed(speedOption)}
              className={cn(
                "h-7 rounded border px-2.5 text-[11px] font-bold tabnum transition-colors",
                speed === speedOption
                  ? "border-amber-300/60 bg-amber-300/15 text-amber-100"
                  : "border-line bg-ink-900 text-muted hover:text-paper",
              )}
            >
              {speedOption}x
            </button>
          ))}
          <button
            type="button"
            onClick={onSkip}
            className="h-7 rounded border border-line bg-ink-900 px-2.5 text-[11px] font-semibold text-muted hover:border-amber-300/45 hover:text-amber-100"
          >
            Skip to Result
          </button>
        </div>
      </div>

      <div className="relative px-4 py-5 sm:px-8">
        <div className="mx-auto flex max-w-[860px] items-center justify-between gap-3 rounded-xl border border-line bg-ink-950/80 px-4 py-3">
          <div className="min-w-0 flex-1 text-right">
            <p className="flex items-center justify-end gap-1.5 truncate text-[13px] font-semibold text-paper sm:text-[16px]">
              {humanMatch.homeIsHuman ? (
                <span className="rounded border border-amber-300/50 bg-amber-300/10 px-1 py-0.5 text-[8px] font-bold uppercase tracking-[0.08em] text-amber-200">
                  You
                </span>
              ) : null}
              {humanMatch.homeName}
            </p>
            <p className="text-[9px] uppercase tracking-[0.1em] text-faint">
              Tier {humanMatch.homeTier}
              {humanMatch.homeDominantTribe
                ? ` · ${humanMatch.homeDominantTribe}`
                : ""}
            </p>
          </div>
          <div className="flex shrink-0 items-center gap-2 rounded-lg border border-line bg-ink-900 px-3 py-1.5">
            <span className="min-w-[22px] text-center text-[28px] font-bold tabnum leading-none text-paper">
              {current.homeScore}
            </span>
            <span className="text-[14px] text-faint">-</span>
            <span className="min-w-[22px] text-center text-[28px] font-bold tabnum leading-none text-paper">
              {current.awayScore}
            </span>
          </div>
          <div className="min-w-0 flex-1 text-left">
            <p className="flex items-center gap-1.5 truncate text-[13px] font-semibold text-paper sm:text-[16px]">
              {humanMatch.awayIsHuman ? (
                <span className="rounded border border-amber-300/50 bg-amber-300/10 px-1 py-0.5 text-[8px] font-bold uppercase tracking-[0.08em] text-amber-200">
                  You
                </span>
              ) : null}
              {humanMatch.awayName}
            </p>
            <p className="text-[9px] uppercase tracking-[0.1em] text-faint">
              Tier {humanMatch.awayTier}
              {humanMatch.awayDominantTribe
                ? ` · ${humanMatch.awayDominantTribe}`
                : ""}
            </p>
          </div>
        </div>

        <div
          key={`${eventIndex}-${current.kind}`}
          className={cn(
            "mx-auto mt-5 flex max-w-[860px] flex-col items-center justify-center rounded-2xl border bg-ink-900/70 px-5 py-10 text-center",
            style.border,
            style.glow,
          )}
          style={{ minHeight: 250 }}
        >
          <div className="flex items-center gap-2">
            <span className="rounded border border-line bg-ink-950/70 px-2 py-0.5 text-[11px] font-bold tabnum text-muted">
              {current.minute}'
            </span>
            <span
              className={cn(
                "rounded border px-2 py-0.5 text-[10px] font-bold uppercase tracking-[0.12em]",
                style.chip,
              )}
            >
              {calloutTitle(current.kind)}
            </span>
          </div>
          <h2
            className={cn(
              "mt-3 text-[34px] font-black uppercase leading-none tracking-[-0.03em] sm:text-[48px]",
              style.text,
            )}
          >
            {calloutTitle(current.kind)}
          </h2>
          {current.playerName ? (
            <p className="mt-3 text-[18px] font-semibold text-paper">
              {current.playerName}
              <span className="ml-2 text-[11px] font-medium text-faint">
                {sideName(humanMatch, current.side)}
              </span>
            </p>
          ) : null}
          {current.detail ? (
            <p className="mt-1.5 text-[12px] text-muted">{current.detail}</p>
          ) : null}
          {current.kind === "goal" ? (
            <p className="mt-3 rounded-md border border-amber-300/35 bg-amber-300/10 px-3 py-1 text-[12px] font-semibold tabnum text-amber-100">
              {humanMatch.homeName} {current.homeScore} - {current.awayScore}{" "}
              {humanMatch.awayName}
            </p>
          ) : null}
        </div>

        <div className="mx-auto mt-4 flex max-w-[860px] items-center gap-1">
          {highlights.map((highlight, index) => (
            <div
              key={`${highlight.minute}-${highlight.kind}-${index}`}
              className={cn(
                "h-1.5 flex-1 rounded-full transition-colors",
                index < eventIndex
                  ? "bg-emerald-400/60"
                  : index === eventIndex
                    ? "bg-amber-300"
                    : "bg-ink-800",
              )}
            />
          ))}
        </div>
        <p className="mt-3 text-center text-[10px] text-faint">
          1x reel ~35s · 2x halves it · Skip to Result jumps straight to the
          damage card
        </p>
      </div>
    </div>
  );
}
