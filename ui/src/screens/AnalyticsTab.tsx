import { useEffect, useState } from "react";

import { commands } from "../bindings";
import {
  Badge,
  EmptyState,
  EntityLink,
  ErrorBlock,
  LoadingBlock,
  Metric,
  Panel,
  PositionBadge,
  SectionLabel,
  type Navigate,
} from "../components/ui";
import { cn } from "../lib/format";
import type {
  ClubAnalytics,
  IdentityMatchLogEntry,
  IdentityVerdict,
  PlayerIdentityAudit,
  RecruitmentPriority,
  UnitReadiness,
} from "../lib/models";

function scoreTone(score: number): string {
  if (score >= 75) return "text-emerald-300";
  if (score >= 62) return "text-sky-300";
  if (score >= 50) return "text-amber-300";
  return "text-red-300";
}

function verdictTone(
  verdict: IdentityVerdict,
): "emerald" | "amber" | "red" | "sky" | "neutral" {
  switch (verdict) {
    case "executed_to_plan":
      return "emerald";
    case "right_intent_off_day":
      return "amber";
    case "tactical_mismatch":
      return "red";
    case "outperformed_intent":
      return "sky";
    case "legacy":
      return "neutral";
  }
}

function tierDisplay(tier: PlayerIdentityAudit["tier"], fallback: string): string {
  return tier === "neutral" ? "Misaligned" : fallback;
}

function tierTone(tier: PlayerIdentityAudit["tier"]): "emerald" | "sky" | "neutral" {
  if (tier === "strong_fit") return "emerald";
  if (tier === "good_fit") return "sky";
  return "neutral";
}

export function AnalyticsTab({
  clubId,
  onNavigate,
}: {
  clubId: number;
  onNavigate: Navigate;
}) {
  const [analytics, setAnalytics] = useState<ClubAnalytics | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setAnalytics(null);
    void commands
      .getClubAnalytics(clubId)
      .then((next) => {
        if (!cancelled) setAnalytics(next);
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
  }, [clubId]);

  if (loading) {
    return (
      <Panel title="Club analytics" className="min-h-[280px]">
        <LoadingBlock label="Building identity analytics" />
      </Panel>
    );
  }

  if (error || !analytics) {
    return (
      <Panel title="Club analytics" className="min-h-[280px]">
        <div className="p-3">
          <ErrorBlock message={error ?? "No analytics available for this club."} />
        </div>
      </Panel>
    );
  }

  const gap = analytics.gapSummary;

  return (
    <div className="flex flex-col gap-3">
      <div className="grid grid-cols-2 overflow-hidden rounded-lg border border-line bg-ink-850 md:grid-cols-3 xl:grid-cols-6">
        <Metric
          label="Squad identity fit"
          value={`${analytics.overallFitRating}%`}
          hint="First-team average"
          tone={scoreTone(analytics.overallFitRating)}
          className="border-b border-r border-line"
        />
        <Metric
          label="Squad ethos"
          value={`${analytics.ethosAlignment}%`}
          hint={analytics.squadEthosLabel}
          tone={scoreTone(analytics.ethosAlignment)}
          className="border-b border-r border-line"
        />
        <Metric
          label="Starting XI age"
          value={(analytics.startingXiAverageAge ?? 0).toFixed(1)}
          hint="Active starting eleven"
          className="border-b border-r border-line"
        />
        <Metric
          label="U23 starters"
          value={`${(analytics.u23StarterPercent ?? 0).toFixed(0)}%`}
          hint="Share of starting XI"
          className="border-b border-r border-line"
        />
        <Metric
          label="Matches logged"
          value={analytics.matchLog.length}
          hint="League matches this season"
          className="border-b border-r border-line"
        />
        <Metric
          label="Identity"
          value={analytics.presetLabel}
          hint={analytics.squadEthosLabel}
          tone="text-sky-300"
          className="border-b border-line"
        />
      </div>

      <Panel
        title="Identity match log · Intent vs Outcome"
        right={
          <span className="text-[12px] tabnum text-faint">
            {analytics.matchLog.length} league matches
          </span>
        }
        bodyClassName="flex flex-col"
      >
        {gap ? (
          <div className="grid gap-2 border-b border-line bg-ink-950/60 px-3 py-2 md:grid-cols-[minmax(0,1fr)_auto]">
            <div className="min-w-0">
              <p className="text-[13px] font-semibold text-paper">{gap.headline}</p>
              <p className="mt-0.5 text-[12px] leading-relaxed text-muted">{gap.detail}</p>
            </div>
            <div className="flex items-center gap-4 text-right">
              <div>
                <p className="text-[11px] uppercase tracking-[0.12em] text-faint">Avg intent</p>
                <p className={cn("text-[16px] font-semibold tabnum", scoreTone(gap.averageIntent))}>
                  {gap.averageIntent}%
                </p>
              </div>
              <div>
                <p className="text-[11px] uppercase tracking-[0.12em] text-faint">Avg outcome</p>
                <p className={cn("text-[16px] font-semibold tabnum", scoreTone(gap.averageOutcome))}>
                  {gap.averageOutcome}%
                </p>
              </div>
              <div>
                <p className="text-[11px] uppercase tracking-[0.12em] text-faint">Recurring gap</p>
                <p className="text-[13px] font-semibold tabnum text-amber-300">
                  {gap.recurringAxisLabel
                    ? `${gap.recurringAxisLabel} ${gap.recurringAxisActual} / ${gap.recurringAxisTarget}`
                    : "—"}
                </p>
              </div>
            </div>
          </div>
        ) : null}
        {analytics.matchLog.length === 0 ? (
          <EmptyState
            title="No league matches played yet"
            body="Play a league match to populate the intent vs outcome log and verdicts."
          />
        ) : (
          <div className="overflow-auto">
            <table className="w-full min-w-[860px] border-collapse text-left text-[13px]">
              <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
                <tr>
                  <th className="h-8 w-12 px-2 text-[12px] font-semibold tracking-[0.12em] text-faint">MD</th>
                  <th className="h-8 px-2 text-[12px] font-semibold tracking-[0.12em] text-faint">OPPONENT</th>
                  <th className="h-8 w-16 px-2 text-center text-[12px] font-semibold tracking-[0.12em] text-faint">SCORE</th>
                  <th className="h-8 px-2 text-[12px] font-semibold tracking-[0.12em] text-faint">TACTIC USED</th>
                  <th className="h-8 w-16 px-2 text-right text-[12px] font-semibold tracking-[0.12em] text-faint">INTENT</th>
                  <th className="h-8 w-16 px-2 text-right text-[12px] font-semibold tracking-[0.12em] text-faint">OUTCOME</th>
                  <th className="h-8 w-16 px-2 text-right text-[12px] font-semibold tracking-[0.12em] text-faint">OVERALL</th>
                  <th className="h-8 w-36 px-2 text-[12px] font-semibold tracking-[0.12em] text-faint">VERDICT</th>
                </tr>
              </thead>
              <tbody>
                {analytics.matchLog.map((entry) => (
                  <MatchLogRow key={entry.fixtureId} entry={entry} onNavigate={onNavigate} />
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Panel>

      <Panel
        title="Squad identity audit · Where to strengthen"
        right={
          <span className="text-[12px] text-faint">
            {analytics.presetLabel} · {analytics.players.length} first-team players
          </span>
        }
        bodyClassName="flex flex-col gap-3 p-3"
      >
        {analytics.priorities.length > 0 ? (
          <div>
            <SectionLabel>Recruitment priorities</SectionLabel>
            <div className="mt-1.5 grid gap-2 lg:grid-cols-3">
              {analytics.priorities.map((priority) => (
                <PriorityCard
                  key={priority.group}
                  priority={priority}
                  onScout={() =>
                    onNavigate({
                      kind: "search",
                      tab: "search",
                      position: priority.group,
                      fitsIdentity: true,
                    })
                  }
                />
              ))}
            </div>
          </div>
        ) : null}

        <div>
          <SectionLabel right={<span className="text-[11px] text-faint">Average key attributes vs identity expectations</span>}>
            Unit readiness
          </SectionLabel>
          <div className="mt-1.5 overflow-auto rounded-md border border-line bg-ink-950">
            <table className="w-full min-w-[720px] border-collapse text-left text-[13px]">
              <thead className="bg-ink-850">
                <tr>
                  <th className="h-8 w-28 px-2.5 text-[12px] font-semibold tracking-[0.12em] text-faint">UNIT</th>
                  <th className="h-8 w-16 px-2 text-right text-[12px] font-semibold tracking-[0.12em] text-faint">FIT</th>
                  <th className="h-8 px-2 text-[12px] font-semibold tracking-[0.12em] text-faint">KEY ATTRIBUTES</th>
                  <th className="h-8 w-20 px-2 text-right text-[12px] font-semibold tracking-[0.12em] text-faint">STRONG</th>
                  <th className="h-8 w-20 px-2 text-right text-[12px] font-semibold tracking-[0.12em] text-faint">GOOD</th>
                  <th className="h-8 w-24 px-2 text-right text-[12px] font-semibold tracking-[0.12em] text-faint">MISALIGNED</th>
                  <th className="h-8 w-20 px-2 text-right text-[12px] font-semibold tracking-[0.12em] text-faint">STARTERS</th>
                </tr>
              </thead>
              <tbody>
                {analytics.units.map((unit) => (
                  <UnitRow key={unit.group} unit={unit} />
                ))}
              </tbody>
            </table>
          </div>
        </div>

        <div>
          <SectionLabel right={<span className="text-[11px] text-faint">Sorted by identity fit · starters highlighted</span>}>
            Squad fit list
          </SectionLabel>
          <div className="mt-1.5 max-h-[420px] overflow-auto rounded-md border border-line bg-ink-950">
            <table className="w-full min-w-[680px] border-collapse text-left text-[13px]">
              <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
                <tr>
                  <th className="h-8 w-10 px-2 text-center text-[12px] font-semibold tracking-[0.12em] text-faint">#</th>
                  <th className="h-8 px-2 text-[12px] font-semibold tracking-[0.12em] text-faint">PLAYER</th>
                  <th className="h-8 w-14 px-1 text-center text-[12px] font-semibold tracking-[0.12em] text-faint">POS</th>
                  <th className="h-8 w-12 px-1 text-right text-[12px] font-semibold tracking-[0.12em] text-faint">AGE</th>
                  <th className="h-8 w-12 px-1 text-center text-[12px] font-semibold tracking-[0.12em] text-faint">XI</th>
                  <th className="h-8 w-16 px-2 text-right text-[12px] font-semibold tracking-[0.12em] text-faint">FIT</th>
                  <th className="h-8 w-28 px-2 text-[12px] font-semibold tracking-[0.12em] text-faint">TIER</th>
                  <th className="h-8 px-2 text-[12px] font-semibold tracking-[0.12em] text-faint">REASONS</th>
                </tr>
              </thead>
              <tbody>
                {analytics.players.map((player) => (
                  <PlayerRow key={player.playerId} player={player} onNavigate={onNavigate} />
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </Panel>
    </div>
  );
}

function MatchLogRow({
  entry,
  onNavigate,
}: {
  entry: IdentityMatchLogEntry;
  onNavigate: Navigate;
}) {
  const legacy = entry.verdict === "legacy";
  return (
    <tr
      className="h-[32px] cursor-pointer border-b border-line-soft/60 hover:bg-mint/[0.045]"
      onClick={() => onNavigate({ kind: "match", fixtureId: entry.fixtureId })}
      title={entry.verdictDetail}
    >
      <td className="px-2 tabnum text-faint">{entry.matchday}</td>
      <td className="max-w-52 px-2">
        <span className="mr-1 text-[12px] font-semibold text-faint">{entry.home ? "H" : "A"}</span>
        <EntityLink
          kind="club"
          id={entry.opponentClubId}
          label={entry.opponentName}
          onNavigate={onNavigate}
          className="text-paper"
        />
      </td>
      <td className="px-2 text-center tabnum font-semibold text-paper">
        {entry.goalsFor}–{entry.goalsAgainst}
      </td>
      <td className="max-w-64 truncate px-2 text-[12px] text-muted" title={entry.tacticUsed}>
        {entry.tacticUsed}
      </td>
      <td
        className={cn(
          "px-2 text-right tabnum font-semibold",
          legacy ? "text-faint" : scoreTone(entry.intentScore),
        )}
      >
        {legacy ? "—" : `${entry.intentScore}%`}
      </td>
      <td
        className={cn(
          "px-2 text-right tabnum font-semibold",
          legacy ? "text-faint" : scoreTone(entry.outcomeScore),
        )}
      >
        {legacy ? "—" : `${entry.outcomeScore}%`}
      </td>
      <td
        className={cn(
          "px-2 text-right tabnum font-semibold",
          legacy ? "text-faint" : scoreTone(entry.alignmentScore),
        )}
      >
        {legacy ? "—" : `${entry.alignmentScore}%`}
      </td>
      <td className="px-2" title={entry.verdictDetail}>
        <Badge tone={verdictTone(entry.verdict)}>{entry.verdictLabel}</Badge>
      </td>
    </tr>
  );
}

function PriorityCard({
  priority,
  onScout,
}: {
  priority: RecruitmentPriority;
  onScout: () => void;
}) {
  return (
    <div className="flex flex-col gap-2 rounded-md border border-amber-400/25 bg-amber-400/[0.04] px-2.5 py-2">
      <div>
        <div className="flex items-center justify-between gap-2">
          <span className="text-[12px] font-semibold uppercase tracking-[0.1em] text-amber-300">
            {priority.group}
          </span>
          <span className={cn("text-[12px] font-semibold tabnum", scoreTone(priority.fitRating))}>
            {priority.fitRating}% fit
          </span>
        </div>
        <p className="mt-1 text-[13px] font-semibold leading-snug text-paper">{priority.headline}</p>
        <p className="mt-1 text-[12px] leading-relaxed text-muted">{priority.detail}</p>
      </div>
      <button
        type="button"
        onClick={onScout}
        className="mt-auto h-7 rounded border border-emerald-400/40 bg-emerald-400/10 px-2.5 text-[12px] font-semibold text-emerald-300 hover:bg-emerald-400/20"
      >
        Scout upgrades
      </button>
    </div>
  );
}

function UnitRow({ unit }: { unit: UnitReadiness }) {
  return (
    <tr className="border-b border-line-soft/60 last:border-b-0">
      <td className="px-2.5 py-1.5">
        <span className="text-[13px] font-semibold text-paper">{unit.label}</span>
        <span className="ml-1.5 text-[12px] text-faint">({unit.playerCount})</span>
      </td>
      <td className={cn("px-2 text-right tabnum font-semibold", scoreTone(unit.fitRating))}>
        {unit.fitRating}%
      </td>
      <td className="px-2 py-1.5">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[12px]">
          {unit.keyAttributes.map((attribute) => {
            const delta = (attribute.average ?? 0) - (attribute.expected ?? 0);
            return (
              <span key={attribute.code} className="whitespace-nowrap">
                <span className="text-muted">{attribute.label}</span>{" "}
                <span className={cn("tabnum font-semibold", delta >= -0.3 ? "text-emerald-300" : "text-amber-300")}>
                  {(attribute.average ?? 0).toFixed(1)}
                </span>
                <span className="text-faint"> / {(attribute.expected ?? 0).toFixed(1)}</span>
              </span>
            );
          })}
        </div>
      </td>
      <td className="px-2 text-right tabnum text-emerald-300">{unit.strongFit}</td>
      <td className="px-2 text-right tabnum text-sky-300">{unit.goodFit}</td>
      <td className={cn("px-2 text-right tabnum", unit.misaligned > 0 ? "text-amber-300" : "text-faint")}>
        {unit.misaligned}
      </td>
      <td className="px-2 text-right tabnum text-muted">{unit.starterCount}</td>
    </tr>
  );
}

function PlayerRow({
  player,
  onNavigate,
}: {
  player: PlayerIdentityAudit;
  onNavigate: Navigate;
}) {
  return (
    <tr
      className={cn(
        "h-[30px] cursor-pointer border-b border-line-soft/60 hover:bg-mint/[0.045]",
        player.starter && "bg-mint/[0.03]",
      )}
      onClick={() => onNavigate({ kind: "player", playerId: player.playerId })}
    >
      <td className={cn("px-2 text-center tabnum", player.starter ? "border-l-2 border-l-mint text-mint" : "text-faint")}>
        {player.squadNumber ?? "—"}
      </td>
      <td className="max-w-52 px-2">
        <EntityLink
          kind="player"
          id={player.playerId}
          label={player.name}
          onNavigate={onNavigate}
          className="block truncate text-paper"
        />
      </td>
      <td className="px-1 text-center">
        <PositionBadge code={player.position} group={player.positionGroup} />
      </td>
      <td className="px-1 text-right tabnum text-muted">{player.age}</td>
      <td className="px-1 text-center text-[12px] font-semibold">
        {player.starter ? <span className="text-mint">XI</span> : <span className="text-faint">—</span>}
      </td>
      <td className={cn("px-2 text-right tabnum font-semibold", scoreTone(player.fitScore))}>
        {player.fitScore}%
      </td>
      <td className="px-2" title={player.reasons.join(" · ")}>
        <Badge tone={tierTone(player.tier)}>
          {tierDisplay(player.tier, player.tierLabel)}
        </Badge>
      </td>
      <td className="max-w-[260px] truncate px-2 text-[12px] text-faint" title={player.reasons.join(" · ")}>
        {player.reasons.join(" · ")}
      </td>
    </tr>
  );
}
