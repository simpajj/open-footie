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
  Segmented,
  type Navigate,
} from "../components/ui";
import { cn, formatMoney } from "../lib/format";
import type {
  ClubAnalytics,
  ContractHorizonGroup,
  DepthChartCandidate,
  IdentityMatchLogEntry,
  IdentityVerdict,
  PlayerIdentityAudit,
  RecruitmentPriority,
  SquadAgeProfile,
  UnitReadiness,
  WageEfficiency,
  WageEfficiencyPlayer,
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

type AnalyticsSubView = "depth" | "audit" | "contracts";
type SquadFilter = "starters" | "full";

const ANALYTICS_TABS: Array<{ value: AnalyticsSubView; label: string }> = [
  { value: "depth", label: "Squad Depth" },
  { value: "audit", label: "Identity Audit" },
  { value: "contracts", label: "Contracts & Wages" },
];

const SQUAD_FILTER_OPTIONS: Array<{ value: SquadFilter; label: string }> = [
  { value: "starters", label: "Starters Only" },
  { value: "full", label: "Full Squad" },
];

export function AnalyticsTab({
  clubId,
  initialSubView,
  onSubViewChange,
  onNavigate,
}: {
  clubId: number;
  initialSubView?: AnalyticsSubView;
  onSubViewChange?: (view: AnalyticsSubView) => void;
  onNavigate: Navigate;
}) {
  const [analytics, setAnalytics] = useState<ClubAnalytics | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [subView, setSubView] = useState<AnalyticsSubView>(initialSubView ?? "depth");
  const [squadFilter, setSquadFilter] = useState<SquadFilter>("starters");

  useEffect(() => {
    setSubView(initialSubView ?? "depth");
  }, [clubId, initialSubView]);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setAnalytics(null);
    setSquadFilter("starters");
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
  const visiblePlayers =
    squadFilter === "starters"
      ? analytics.players.filter((player) => player.starter)
      : analytics.players;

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

      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="inline-flex items-center gap-1 rounded-full border border-line bg-ink-900 p-1">
          {ANALYTICS_TABS.map((tab) => (
            <button
              key={tab.value}
              type="button"
              onClick={() => {
                setSubView(tab.value);
                onSubViewChange?.(tab.value);
              }}
              className={cn(
                "h-7 rounded-full px-3.5 text-[12px] font-semibold transition-colors",
                subView === tab.value
                  ? "bg-emerald-400/15 text-emerald-200 shadow-[inset_0_0_0_1px_rgba(16,185,129,0.35)]"
                  : "text-muted hover:bg-ink-800 hover:text-paper",
              )}
            >
              {tab.label}
            </button>
          ))}
        </div>
        <span className="text-[12px] text-faint">
          {subView === "depth"
            ? `${analytics.depthFormation} shape · ${analytics.depthChart.length} positions`
            : subView === "audit"
              ? `${analytics.matchLog.length} matches · ${analytics.players.length} squad players`
              : `${analytics.contractHorizon.length} contract years · ${analytics.ageProfile.total} players`}
        </span>
      </div>

      {subView === "depth" ? (
        <>
          <Panel
            title={`Positional Depth Chart · ${analytics.depthFormation}`}
            right={
              <span className="text-[12px] text-faint">
                Primary/secondary fit only · thin slots flagged
              </span>
            }
            bodyClassName="overflow-auto"
          >
            <table className="w-full min-w-[900px] border-collapse text-left text-[13px]">
              <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
                <tr>
                  <th className="h-8 w-36 px-2.5 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Slot</th>
                  <th className="h-8 px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">1st · Starter</th>
                  <th className="h-8 px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">2nd · Backup</th>
                  <th className="h-8 px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">3rd · Reserve / U19</th>
                </tr>
              </thead>
              <tbody>
                {analytics.depthChart.map((slot) => {
                  const required = slot.slotCount > 1 ? 3 : 2;
                  return (
                    <tr
                      key={slot.position}
                      className={cn(
                        "border-b border-line-soft/60 last:border-b-0",
                        slot.thin &&
                          (slot.optionsCount === 0 ? "bg-red-400/[0.05]" : "bg-amber-400/[0.04]"),
                      )}
                    >
                      <td className="px-2.5 py-2 align-top">
                        <div className="flex items-center gap-1.5">
                          <PositionBadge code={slot.position} className="min-w-[34px]" />
                          {slot.slotCount > 1 ? (
                            <span className="text-[12px] tabnum text-faint">×{slot.slotCount}</span>
                          ) : null}
                        </div>
                        {slot.thin ? (
                          <div className="mt-1.5 flex flex-col items-start gap-1">
                            <Badge tone={slot.optionsCount === 0 ? "red" : "amber"}>
                              {slot.optionsCount === 0
                                ? "No cover"
                                : `Thin · ${slot.optionsCount}/${required}`}
                            </Badge>
                            <p className="text-[11px] text-faint">
                              {slot.optionsCount} in-position option{slot.optionsCount === 1 ? "" : "s"}
                            </p>
                            <button
                              type="button"
                              onClick={() =>
                                onNavigate({
                                  kind: "search",
                                  tab: "search",
                                  position: slot.position,
                                  fitsIdentity: true,
                                })
                              }
                              className="text-[12px] font-semibold text-emerald-300 hover:text-emerald-200"
                            >
                              Scout upgrades →
                            </button>
                          </div>
                        ) : (
                          <p className="mt-1 text-[12px] text-faint">
                            {slot.optionsCount} in-position options
                          </p>
                        )}
                      </td>
                      <td className="px-2 py-2 align-top">
                        <DepthCell candidate={slot.first} onNavigate={onNavigate} />
                      </td>
                      <td className="px-2 py-2 align-top">
                        <DepthCell candidate={slot.second} onNavigate={onNavigate} />
                      </td>
                      <td className="px-2 py-2 align-top">
                        <DepthCell candidate={slot.third} onNavigate={onNavigate} />
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </Panel>

          <Panel
            title="Recruitment Priorities"
            right={
              <span className="text-[12px] text-faint">
                {analytics.presetLabel} · {analytics.priorities.length} focus areas
              </span>
            }
            bodyClassName="p-3"
          >
            {analytics.priorities.length > 0 ? (
              <div className="grid gap-2.5 lg:grid-cols-3">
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
            ) : (
              <EmptyState
                title="No urgent priorities"
                body="The squad covers the active identity's key units well."
              />
            )}
          </Panel>
        </>
      ) : subView === "audit" ? (
        <>
          <Panel
            title="Identity Match Log · Intent vs. Outcome"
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
              <div className="max-h-[360px] overflow-auto">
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
            title="Unit Readiness"
            right={
              <span className="text-[12px] text-faint">
                Average key attributes vs identity expectations
              </span>
            }
            bodyClassName="overflow-auto"
          >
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
          </Panel>

          <Panel
            title="Squad Fit List"
            right={
              <div className="flex items-center gap-2">
                <span className="text-[12px] text-faint">
                  {visiblePlayers.length} of {analytics.players.length}
                </span>
                <Segmented
                  options={SQUAD_FILTER_OPTIONS}
                  value={squadFilter}
                  onChange={setSquadFilter}
                />
              </div>
            }
            bodyClassName="overflow-auto"
          >
            {visiblePlayers.length === 0 ? (
              <EmptyState
                title="No players match this filter"
                body="Switch to Full Squad to inspect the rest of the senior group."
              />
            ) : (
              <div className="max-h-[420px] overflow-auto rounded-b-lg">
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
                    {visiblePlayers.map((player) => (
                      <PlayerRow key={player.playerId} player={player} onNavigate={onNavigate} />
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </Panel>
        </>
      ) : (
        <>
          <Panel
            title="Contract & Age Horizon"
            right={
              <span className="text-[12px] text-faint">
                Age buckets and expiring starters by year
              </span>
            }
            bodyClassName="p-4"
          >
            <div className="grid gap-5 lg:grid-cols-[minmax(250px,0.75fr)_minmax(0,1.25fr)]">
              <AgeProfileStrip profile={analytics.ageProfile} />
              <div className="flex flex-col gap-2.5">
                {analytics.contractHorizon.map((group) => (
                  <ContractYearGroup key={group.year} group={group} onNavigate={onNavigate} />
                ))}
              </div>
            </div>
          </Panel>

          <Panel
            title="Wage Efficiency"
            right={
              <span className="text-[12px] text-faint">
                Avg {(analytics.wageEfficiency.squadAverageRating ?? 0).toFixed(2)} · Median{" "}
                {formatMoney(analytics.wageEfficiency.medianWage)}/w
              </span>
            }
            bodyClassName="p-4"
          >
            <WageEfficiencyCards efficiency={analytics.wageEfficiency} onNavigate={onNavigate} />
          </Panel>
        </>
      )}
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

function depthFitTone(tier: DepthChartCandidate["identityTier"]): "emerald" | "sky" | "neutral" {
  if (tier === "strong_fit") return "emerald";
  if (tier === "good_fit") return "sky";
  return "neutral";
}

function DepthCell({
  candidate,
  onNavigate,
}: {
  candidate: DepthChartCandidate | null | undefined;
  onNavigate: Navigate;
}) {
  if (!candidate) {
    return <span className="text-[13px] text-faint">— no option</span>;
  }
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <div className="flex min-w-0 flex-wrap items-center gap-1.5">
        <EntityLink
          kind="player"
          id={candidate.playerId}
          label={candidate.name}
          onNavigate={onNavigate}
          className="truncate text-paper"
        />
        {candidate.isAcademy ? (
          <span className="rounded border border-sky-400/25 bg-sky-400/10 px-1 text-[11px] font-semibold text-sky-300">
            U19
          </span>
        ) : null}
      </div>
      <div className="flex flex-wrap items-center gap-1.5 text-[12px] text-faint">
        <span>{candidate.position}</span>
        <span>{candidate.isNatural ? "Natural" : candidate.isSecondary ? "Secondary" : "Out of pos"}</span>
        <span>Age {candidate.age}</span>
        <span>Exp {candidate.contractExpiryYear}</span>
        <Badge
          tone={depthFitTone(candidate.identityTier)}
          className="h-[18px] px-1.5 text-[11px]"
        >
          {candidate.identityTier === "neutral" ? "Neutral" : candidate.identityTierLabel}
        </Badge>
      </div>
      {candidate.starterElsewhere || candidate.outOfPosition ? (
        <div className="flex flex-wrap items-center gap-1">
          {candidate.starterElsewhere ? (
            <Badge tone="amber" className="h-[18px] px-1.5 text-[11px]">
              Starter at {candidate.starterElsewhere}
            </Badge>
          ) : null}
          {candidate.outOfPosition ? (
            <Badge tone="red" className="h-[18px] px-1.5 text-[11px]">
              Out of pos
            </Badge>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}

function AgeProfileStrip({ profile }: { profile: SquadAgeProfile }) {
  const total = Math.max(1, profile.total);
  const buckets = [
    { label: "<=21", value: profile.le21, tone: "bg-sky-400/70 text-sky-300" },
    { label: "22-29", value: profile.age2229, tone: "bg-emerald-400/70 text-emerald-300" },
    { label: "30+", value: profile.age30Plus, tone: "bg-amber-400/70 text-amber-300" },
  ];
  return (
    <div>
      <SectionLabel
        right={
          <span className="text-[11px] text-faint">
            Avg age {(profile.averageAge ?? 0).toFixed(1)} · {profile.total} players
          </span>
        }
      >
        Squad age distribution
      </SectionLabel>
      <div className="mt-1.5 grid grid-cols-3 gap-2">
        {buckets.map((bucket) => (
          <div key={bucket.label} className="rounded-md border border-line bg-ink-950/60 px-2 py-1.5">
            <div className="flex items-baseline justify-between gap-1">
              <span className="text-[11px] font-semibold uppercase tracking-[0.1em] text-faint">
                {bucket.label}
              </span>
              <span className={cn("text-[14px] font-semibold tabnum", bucket.tone.split(" ")[1])}>
                {bucket.value}
              </span>
            </div>
            <div className="mt-1 h-1 overflow-hidden rounded-full bg-ink-800">
              <div
                className={cn("h-full rounded-full", bucket.tone.split(" ")[0])}
                style={{ width: `${Math.round((bucket.value / total) * 100)}%` }}
              />
            </div>
            <p className="mt-0.5 text-right text-[11px] tabnum text-faint">
              {Math.round((bucket.value / total) * 100)}%
            </p>
          </div>
        ))}
      </div>
    </div>
  );
}

function ContractYearGroup({
  group,
  onNavigate,
}: {
  group: ContractHorizonGroup;
  onNavigate: Navigate;
}) {
  const urgent = group.starters > 0;
  return (
    <div
      className={cn(
        "rounded-md border px-3 py-2.5",
        urgent ? "border-amber-400/30 bg-amber-400/[0.04]" : "border-line bg-ink-950/60",
      )}
    >
      <div className="flex items-center justify-between gap-2">
        <span className="text-[13px] font-semibold tabnum text-paper">{group.year}</span>
        <span className="text-[12px] text-faint">
          {group.total} players
          {urgent ? (
            <span className="ml-1.5 font-semibold text-amber-300">
              · {group.starters} starter{group.starters === 1 ? "" : "s"}
            </span>
          ) : null}
        </span>
      </div>
      <div className="mt-2 flex flex-wrap gap-1.5">
        {group.players.map((player) => (
          <span
            key={player.playerId}
            title={`${player.position} · age ${player.age} · ${formatMoney(player.wage)}/w`}
            className={cn(
              "inline-flex items-center gap-1 rounded border px-1.5 py-0.5 text-[12px]",
              player.starter
                ? "border-amber-400/35 bg-amber-400/10 text-amber-200"
                : "border-line bg-ink-900 text-muted",
            )}
          >
            {player.starter ? <span className="text-[10px]">XI</span> : null}
            <EntityLink
              kind="player"
              id={player.playerId}
              label={player.name}
              onNavigate={onNavigate}
              className="font-normal text-inherit"
            />
            <span className="tabnum text-[11px] text-faint">{player.age}</span>
          </span>
        ))}
      </div>
    </div>
  );
}

function WageEfficiencyCards({
  efficiency,
  onNavigate,
}: {
  efficiency: WageEfficiency;
  onNavigate: Navigate;
}) {
  return (
    <div className="grid gap-5 sm:grid-cols-2">
      <div>
        <SectionLabel right={<span className="text-[11px] text-faint">High rating vs wage</span>}>
          Top Value
        </SectionLabel>
        <div className="mt-2.5 flex flex-col gap-2.5">
          {efficiency.topValue.length === 0 ? (
            <p className="rounded-md border border-line bg-ink-950/60 px-2.5 py-2 text-[12px] text-faint">
              Needs at least three appearances to rank value for money.
            </p>
          ) : (
            efficiency.topValue.map((player) => (
              <WagePlayerRow key={player.playerId} player={player} onNavigate={onNavigate} />
            ))
          )}
        </div>
      </div>
      <div>
        <SectionLabel right={<span className="text-[11px] text-faint">Expensive or misaligned</span>}>
          Watch List
        </SectionLabel>
        <div className="mt-2.5 flex flex-col gap-2.5">
          {efficiency.concerns.length === 0 ? (
            <p className="rounded-md border border-line bg-ink-950/60 px-2.5 py-2 text-[12px] text-faint">
              No high earners flagged for performance or identity misalignment.
            </p>
          ) : (
            efficiency.concerns.map((player) => (
              <WagePlayerRow key={player.playerId} player={player} onNavigate={onNavigate} showFlags />
            ))
          )}
        </div>
      </div>
    </div>
  );
}

function WagePlayerRow({
  player,
  onNavigate,
  showFlags = false,
}: {
  player: WageEfficiencyPlayer;
  onNavigate: Navigate;
  showFlags?: boolean;
}) {
  return (
    <div className="flex items-start justify-between gap-3 rounded-md border border-line bg-ink-950/60 px-3 py-2.5">
      <div className="min-w-0">
        <div className="flex min-w-0 items-center gap-1.5">
          <EntityLink
            kind="player"
            id={player.playerId}
            label={player.name}
            onNavigate={onNavigate}
            className="truncate text-paper"
          />
          <span className="shrink-0 text-[11px] tabnum text-faint">{player.position}</span>
        </div>
        <p className="mt-1 text-[12px] text-faint">
          {player.apps} apps ·{" "}
          <span className={ratingTone(player.averageRating ?? 0)}>
            {(player.averageRating ?? 0).toFixed(2)}
          </span>{" "}
          avg
        </p>
        {showFlags && player.flags.length > 0 ? (
          <div className="mt-1 flex flex-wrap gap-1">
            {player.flags.map((flag) => (
              <Badge key={flag} tone="amber" className="h-[18px] px-1.5 text-[11px]">
                {flag}
              </Badge>
            ))}
          </div>
        ) : null}
      </div>
      <div className="shrink-0 text-right">
        <p className="text-[13px] font-semibold tabnum text-amber-300">
          {formatMoney(player.wage)}/w
        </p>
        <p className="text-[11px] tabnum text-faint">
          {showFlags ? `${player.identityFitScore}% fit` : `${(player.valueScore ?? 0).toFixed(1)} value`}
        </p>
      </div>
    </div>
  );
}

function ratingTone(rating: number): string {
  if (rating >= 7.2) return "text-emerald-300";
  if (rating >= 6.5) return "text-sky-300";
  if (rating > 0) return "text-amber-300";
  return "text-faint";
}
