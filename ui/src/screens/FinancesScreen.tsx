import { useEffect, useState } from "react";

import { commands } from "../bindings";
import { ClubBadge } from "../components/ClubBadge";
import {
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
import { cn, formatDate, formatMoney } from "../lib/format";
import type { Club, ClubFinanceSummary, FinanceLine } from "../lib/models";

const TICKET_POLICIES = [
  { value: "low", label: "Low" },
  { value: "standard", label: "Standard" },
  { value: "premium", label: "Premium" },
];

export function FinancesScreen({
  club,
  loading,
  onNavigate,
  embedded = false,
}: {
  club: Club | null;
  loading: boolean;
  onNavigate: Navigate;
  embedded?: boolean;
}) {
  const [summary, setSummary] = useState<ClubFinanceSummary | null>(null);
  const [summaryError, setSummaryError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [refreshTick, setRefreshTick] = useState(0);

  useEffect(() => {
    if (!club) return;
    let cancelled = false;
    setSummary(null);
    setSummaryError(null);
    void commands
      .getClubFinanceSummary(club.id)
      .then((next) => {
        if (!cancelled) setSummary(next);
      })
      .catch((cause: unknown) => {
        if (!cancelled) setSummaryError(cause instanceof Error ? cause.message : String(cause));
      });
    return () => {
      cancelled = true;
    };
  }, [club?.id, club?.balance, refreshTick]);

  const chooseDeal = async (kind: string) => {
    if (busy) return;
    setBusy(`sponsor-${kind}`);
    setActionError(null);
    try {
      const next = await commands.chooseSponsorDeal(kind);
      setSummary(next);
      setRefreshTick((value) => value + 1);
    } catch (cause) {
      setActionError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  const setTicketPolicy = async (policy: string) => {
    if (busy) return;
    setBusy(`ticket-${policy}`);
    setActionError(null);
    try {
      const next = await commands.setTicketPricing(policy);
      setSummary(next);
      setRefreshTick((value) => value + 1);
    } catch (cause) {
      setActionError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  if (!club) {
    return (
      <Panel title="Club finances" className="h-full">
        {loading ? <LoadingBlock label="Loading finances" /> : <LoadingBlock label="No club data" />}
      </Panel>
    );
  }

  const wageSpend = club.weeklyWageSpend;
  const wageBudget = club.wageBudget;
  const wagePercent = wageBudget > 0 ? Math.min(100, (wageSpend / wageBudget) * 100) : 0;
  const annualWageBill = wageSpend * 52;
  const earners = [...club.players].sort((first, second) => second.wage - first.wage);
  const expiring = [...club.players]
    .filter((player) => player.clubId === club.id)
    .sort((first, second) => first.contractExpires.localeCompare(second.contractExpires))
    .slice(0, 8);
  const maxLine = Math.max(
    1,
    ...(summary?.income ?? []).map((line) => line.amount),
    ...(summary?.expenditure ?? []).map((line) => line.amount),
  );

  return (
    <div className="flex h-full min-h-0 flex-col gap-3 overflow-y-auto pr-0.5">
      {!embedded ? (
        <div className="flex flex-wrap items-end justify-between gap-3">
          <div className="flex min-w-0 items-center gap-3">
            <ClubBadge
              shortName={club.shortName}
              primaryColor={club.primaryColor}
              secondaryColor={club.secondaryColor}
              badgeShape={club.badgeShape}
              badgePattern={club.badgePattern}
              badgeMotif={club.badgeMotif}
              badgeEstablished={club.badgeEstablished}
              badgeText={club.badgeText}
              size="md"
              title={club.name}
            />
            <div className="min-w-0">
              <SectionLabel>Club finances</SectionLabel>
              <h1 className="mt-0.5 truncate text-[22px] font-semibold tracking-[-0.02em] text-paper">
                {club.name}
              </h1>
              <p className="mt-1 text-[13px] text-muted">
                {club.leagueName} · {club.leaguePosition ? `${club.leaguePosition} in the table` : "unplaced"} ·{" "}
                {club.stadiumName} ({club.stadiumCapacity.toLocaleString("en-GB")})
              </p>
            </div>
          </div>
        </div>
      ) : null}

      <div className="grid grid-cols-2 overflow-hidden rounded-lg border border-line bg-ink-850 md:grid-cols-3 xl:grid-cols-6">
        <Metric label="Cash balance" value={formatMoney(club.balance)} tone="text-emerald-300" className="border-b border-r border-line" />
        <Metric label="Weekly wages" value={formatMoney(wageSpend)} className="border-b border-r border-line" />
        <Metric label="Wage budget" value={formatMoney(wageBudget)} className="border-b border-r border-line" />
        <Metric label="Annual wages" value={formatMoney(annualWageBill)} className="border-b border-r border-line" />
        <Metric label="Squad value" value={formatMoney(club.squadValue)} tone="text-amber-300" className="border-b border-r border-line" />
        <Metric label="Average age" value={(club.averageAge ?? 0).toFixed(1)} className="border-b border-line" />
      </div>

      <div className="grid gap-3 xl:grid-cols-[minmax(0,0.72fr)_minmax(0,1.28fr)]">
        <div className="flex flex-col gap-3">
          <Panel title="Wage budget" bodyClassName="p-3.5">
            <div className="flex items-end justify-between gap-2">
              <div>
                <p className="text-[12px] uppercase tracking-[0.14em] text-faint">Used</p>
                <p className="mt-0.5 text-[24px] font-semibold tabnum text-paper">
                  {wagePercent.toFixed(0)}%
                </p>
              </div>
              <div className="text-right text-[13px] text-faint">
                <p className="tabnum text-muted">{formatMoney(wageSpend)} p/w</p>
                <p className="tabnum">of {formatMoney(wageBudget)} p/w</p>
              </div>
            </div>
            <div className="mt-2 h-2 overflow-hidden rounded-full bg-ink-800">
              <div
                className={cn(
                  "h-full rounded-full",
                  wagePercent > 95 ? "bg-red-500" : wagePercent > 80 ? "bg-amber-400" : "bg-emerald-500",
                )}
                style={{ width: `${Math.max(2, wagePercent)}%` }}
              />
            </div>
            <p className="mt-2 text-[13px] leading-relaxed text-muted">
              {wagePercent > 95
                ? "The wage bill is at the ceiling. New signings would strain the board."
                : wagePercent > 80
                  ? "Some headroom remains, but the board is watching the wage line."
                  : "The wage bill is comfortably inside the board's budget."}
            </p>
          </Panel>

          <Panel title="Revenue controls" bodyClassName="flex flex-col gap-3 p-3.5">
            {actionError ? <ErrorBlock message={actionError} /> : null}
            <div>
              <div className="flex items-center justify-between gap-2">
                <SectionLabel>Ticket pricing</SectionLabel>
                <Segmented
                  options={TICKET_POLICIES}
                  value={summary?.ticketPricing ?? "standard"}
                  onChange={(value) => void setTicketPolicy(value)}
                  disabled={!summary || busy !== null}
                />
              </div>
              <p className="mt-1.5 text-[12px] leading-relaxed text-faint">
                {summary?.ticketPolicyHint ?? "Balanced gate price and attendance."}
              </p>
            </div>
            <div className="border-t border-line pt-2.5">
              <SectionLabel>Main sponsor</SectionLabel>
              {summary?.sponsorOfferActive && summary.sponsorOffers.length > 0 ? (
                <div className="mt-1.5 space-y-1.5">
                  <p className="text-[12px] leading-relaxed text-amber-300">
                    A new deal is waiting for your signature. Until you choose, the guaranteed
                    fallback applies.
                  </p>
                  {summary.sponsorOffers.map((offer) => (
                    <button
                      key={offer.kind}
                      type="button"
                      disabled={busy !== null}
                      onClick={() => void chooseDeal(offer.kind)}
                      className="w-full rounded-md border border-line bg-ink-900 px-2.5 py-2 text-left transition-colors hover:border-emerald-400/40 hover:bg-emerald-400/[0.06] disabled:opacity-50"
                    >
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-[13px] font-semibold text-paper">{offer.label}</span>
                        <span className="text-[12px] tabnum text-emerald-300">
                          {formatMoney(offer.baseSeasonal)}/yr · {offer.seasons} seasons
                        </span>
                      </div>
                      <p className="mt-0.5 text-[12px] text-muted">{offer.headline}</p>
                      <p className="mt-0.5 text-[12px] leading-snug text-faint">{offer.detail}</p>
                      {offer.performanceBonus > 0 || offer.cupBonus > 0 ? (
                        <p className="mt-0.5 text-[11px] tabnum text-emerald-300/90">
                          {offer.performanceBonus > 0
                            ? `Promotion / Top 4 bonus ${formatMoney(offer.performanceBonus)}`
                            : ""}
                          {offer.performanceBonus > 0 && offer.cupBonus > 0 ? " · " : ""}
                          {offer.cupBonus > 0 ? `Cup QF+ bonus ${formatMoney(offer.cupBonus)}` : ""}
                        </p>
                      ) : null}
                      {offer.identityBonus > 0 ? (
                        <p className="mt-0.5 text-[11px] tabnum text-emerald-300/90">
                          Identity + U23 minutes bonus {formatMoney(offer.identityBonus)}
                        </p>
                      ) : null}
                    </button>
                  ))}
                </div>
              ) : summary ? (
                <div className="mt-1.5 rounded-md border border-line bg-ink-950 px-2.5 py-2">
                  <div className="flex items-center justify-between gap-2">
                    <span className="truncate text-[13px] font-semibold text-paper">
                      {summary.sponsorContract.name}
                    </span>
                    <span className="shrink-0 text-[12px] tabnum text-emerald-300">
                      {formatMoney(summary.sponsorContract.baseSeasonal)}/yr
                    </span>
                  </div>
                  <p className="mt-0.5 text-[12px] text-muted">
                    {summary.sponsorContract.label} · {summary.sponsorContract.seasonsRemaining} season
                    {summary.sponsorContract.seasonsRemaining === 1 ? "" : "s"} remaining
                    {summary.sponsorContract.hasBonuses ? " · performance bonuses active" : " · no bonuses"}
                  </p>
                </div>
              ) : (
                <p className="mt-1.5 text-[13px] text-faint">Loading sponsor terms…</p>
              )}
            </div>
          </Panel>

          <Panel title="Club health" bodyClassName="px-3.5 py-1.5">
            <Row label="Reputation" value={`${club.reputation}/20`} />
            <Row label="League tier" value={`Tier ${club.leagueTier}`} />
            <Row label="Squad size" value={`${club.players.length}`} />
            <Row label="Stadium" value={club.stadiumName} />
            <Row label="Capacity" value={club.stadiumCapacity.toLocaleString("en-GB")} />
            <Row label="Top earner" value={formatMoney(earners[0]?.wage ?? 0)} last />
          </Panel>

          <Panel title="Expiring contracts" bodyClassName="divide-y divide-line">
            {expiring.length === 0 ? (
              <p className="px-3 py-3 text-[13px] text-faint">No contracts on file.</p>
            ) : (
              expiring.map((player) => (
                <div key={player.id} className="flex h-[30px] items-center gap-2 px-2.5 hover:bg-ink-800/60">
                  <PositionBadge code={player.position} group={player.positionGroup} />
                  <EntityLink
                    kind="player"
                    id={player.id}
                    label={player.name}
                    onNavigate={onNavigate}
                    className="min-w-0 flex-1 truncate text-[13px] text-paper"
                  />
                  <span className="text-[13px] tabnum text-faint">{formatDate(player.contractExpires)}</span>
                </div>
              ))
            )}
          </Panel>
        </div>

        <div className="flex flex-col gap-3">
          <Panel
            title="Season-to-date cash flow"
            right={
              summary ? (
                <span className="text-[13px] text-faint">
                  {summary.seasonLabel} · {summary.weeksElapsed} weeks · {summary.homeMatchesPlayed} home league games
                </span>
              ) : null
            }
            bodyClassName="p-3.5"
          >
            {summaryError ? (
              <ErrorBlock message={summaryError} />
            ) : !summary ? (
              <LoadingBlock label="Building season ledger" />
            ) : (
              <>
                <div className="grid gap-4 sm:grid-cols-2">
                  <div>
                    <SectionLabel>Income</SectionLabel>
                    <div className="mt-1.5 space-y-1.5">
                      {summary.income.map((line) => (
                        <FinanceRow key={line.label} line={line} max={maxLine} tone="emerald" />
                      ))}
                    </div>
                    <div className="mt-2 flex items-center justify-between border-t border-line pt-1.5 text-[13px]">
                      <span className="text-faint">Total income</span>
                      <span className="font-semibold tabnum text-emerald-300">
                        {formatMoney(summary.totalIncome)}
                      </span>
                    </div>
                  </div>
                  <div>
                    <SectionLabel>Expenditure</SectionLabel>
                    <div className="mt-1.5 space-y-1.5">
                      {summary.expenditure.map((line) => (
                        <FinanceRow key={line.label} line={line} max={maxLine} tone="red" />
                      ))}
                    </div>
                    <div className="mt-2 flex items-center justify-between border-t border-line pt-1.5 text-[13px]">
                      <span className="text-faint">Total expenditure</span>
                      <span className="font-semibold tabnum text-red-300">
                        {formatMoney(summary.totalExpenditure)}
                      </span>
                    </div>
                  </div>
                </div>
                <div className="mt-3 flex items-center justify-between rounded-md border border-line bg-ink-950 px-3 py-2">
                  <span className="text-[13px] text-muted">Net cash flow this season</span>
                  <span
                    className={cn(
                      "text-[14px] font-semibold tabnum",
                      summary.net >= 0 ? "text-emerald-300" : "text-red-300",
                    )}
                  >
                    {summary.net >= 0 ? "+" : ""}
                    {formatMoney(summary.net)}
                  </span>
                </div>
                <p className="mt-2 text-[13px] leading-relaxed text-faint">
                  Actual ledger movements this season. Every wage, gate, prize, transfer, and
                  running cost lands in exactly one line.
                </p>
              </>
            )}
          </Panel>

          <Panel
            title="Projected full-season run rate"
            right={
              summary ? (
                <span className="text-[13px] text-faint">Current squad, prices, and schedule</span>
              ) : null
            }
            bodyClassName="p-3.5"
          >
            {!summary ? (
              <LoadingBlock label="Projecting full season" />
            ) : (
              <>
                <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                  <ProjectionMetric label="Income" value={summary.projectedTotalIncome} tone="text-emerald-300" />
                  <ProjectionMetric label="Expenditure" value={summary.projectedTotalExpenditure} tone="text-red-300" />
                  <ProjectionMetric
                    label="Operating margin"
                    value={summary.projectedOperatingMargin}
                    tone={summary.projectedOperatingMargin >= 0 ? "text-emerald-300" : "text-red-300"}
                  />
                  <ProjectionMetric
                    label="Projected net"
                    value={summary.projectedNet}
                    tone={summary.projectedNet >= 0 ? "text-emerald-300" : "text-red-300"}
                  />
                </div>
                <div className="mt-3 grid gap-3 sm:grid-cols-2">
                  <CompactLineList title="Projected income" lines={summary.projectedIncome} tone="emerald" />
                  <CompactLineList title="Projected expenditure" lines={summary.projectedExpenditure} tone="red" />
                </div>
                <p className="mt-2 text-[12px] leading-relaxed text-faint">
                  Full-season estimate at today's squad, ticket policy, sponsor deal, and league
                  position. Transfers and future facility projects are excluded from the run rate.
                </p>
              </>
            )}
          </Panel>

          <Panel
            title="Highest earners"
            right={<span className="text-[13px] text-faint">{formatMoney(annualWageBill)} annual</span>}
            bodyClassName="min-h-0 overflow-auto"
          >
            {earners.length === 0 ? (
              <EmptyState title="No contracts" />
            ) : (
              <table className="w-full min-w-[600px] border-collapse text-left text-[13px]">
                <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
                  <tr>
                    <th className="h-8 px-2.5 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Player</th>
                    <th className="h-8 px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Pos</th>
                    <th className="h-8 px-2 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Age</th>
                    <th className="h-8 px-2 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Wage</th>
                    <th className="h-8 px-2 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Value</th>
                    <th className="h-8 px-2 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Expires</th>
                    <th className="h-8 px-2.5 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Share</th>
                  </tr>
                </thead>
                <tbody>
                  {earners.map((player) => (
                    <tr
                      key={player.id}
                      className="h-[30px] cursor-pointer border-b border-line/60 hover:bg-ink-800/60"
                      onClick={() => onNavigate({ kind: "player", playerId: player.id })}
                    >
                      <td className="max-w-52 px-2.5">
                        <EntityLink
                          kind="player"
                          id={player.id}
                          label={player.name}
                          onNavigate={onNavigate}
                          className="block truncate text-paper"
                        />
                      </td>
                      <td className="px-2">
                        <PositionBadge code={player.position} group={player.positionGroup} />
                      </td>
                      <td className="px-2 text-right tabnum text-muted">{player.age}</td>
                      <td className="px-2 text-right tabnum text-paper">{formatMoney(player.wage)}</td>
                      <td className="px-2 text-right tabnum text-amber-300">{formatMoney(player.value)}</td>
                      <td className="px-2 text-right text-[13px] tabnum text-faint">
                        {formatDate(player.contractExpires)}
                      </td>
                      <td className="px-2.5 text-right tabnum text-muted">
                        {wageSpend > 0 ? `${((player.wage / wageSpend) * 100).toFixed(1)}%` : "—"}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </Panel>
        </div>
      </div>
    </div>
  );
}

function ProjectionMetric({
  label,
  value,
  tone,
}: {
  label: string;
  value: number;
  tone: string;
}) {
  return (
    <div className="rounded-md border border-line bg-ink-950 px-2.5 py-2">
      <p className="truncate text-[11px] font-medium uppercase tracking-[0.12em] text-faint">{label}</p>
      <p className={cn("mt-0.5 truncate text-[15px] font-semibold tabnum", tone)}>
        {value >= 0 && label !== "Expenditure" ? "+" : ""}
        {formatMoney(value)}
      </p>
    </div>
  );
}

function CompactLineList({
  title,
  lines,
  tone,
}: {
  title: string;
  lines: FinanceLine[];
  tone: "emerald" | "red";
}) {
  return (
    <div>
      <SectionLabel>{title}</SectionLabel>
      <div className="mt-1 space-y-0.5">
        {lines.map((line) => (
          <div key={line.label} className="flex items-center justify-between gap-2 text-[12px]">
            <span className="truncate text-muted">{line.label}</span>
            <span className={cn("tabnum", tone === "emerald" ? "text-emerald-300/90" : "text-red-300/90")}>
              {formatMoney(line.amount)}
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}

function FinanceRow({ line, max, tone }: { line: FinanceLine; max: number; tone: "emerald" | "red" }) {
  const width = Math.max(2, Math.min(100, (line.amount / max) * 100));
  return (
    <div>
      <div className="flex items-center justify-between gap-2 text-[13px]">
        <span className="truncate text-muted">{line.label}</span>
        <span className="tabnum text-paper">{formatMoney(line.amount)}</span>
      </div>
      <div className="mt-0.5 h-1 overflow-hidden rounded-full bg-ink-800">
        <div
          className={cn("h-full rounded-full", tone === "emerald" ? "bg-emerald-500/80" : "bg-red-500/70")}
          style={{ width: `${width}%` }}
        />
      </div>
      <p className="mt-0.5 text-[12px] text-faint">{line.hint}</p>
    </div>
  );
}

function Row({ label, value, last = false }: { label: string; value: string; last?: boolean }) {
  return (
    <div
      className={cn(
        "flex h-8 items-center justify-between gap-3 border-b border-line",
        last && "border-b-0",
      )}
    >
      <span className="text-[13px] text-faint">{label}</span>
      <span className="truncate tabnum text-[13px] text-muted">{value}</span>
    </div>
  );
}
