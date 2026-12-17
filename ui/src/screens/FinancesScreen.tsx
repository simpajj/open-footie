import { useEffect, useState } from "react";

import { commands } from "../bindings";
import { ClubBadge } from "../components/ClubBadge";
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
import { cn, formatDate, formatMoney } from "../lib/format";
import type { Club, ClubFinanceSummary, FinanceLine } from "../lib/models";

const TICKET_POLICIES = [
  { value: "low", label: "Low" },
  { value: "standard", label: "Standard" },
  { value: "premium", label: "Premium" },
];

type FinanceSubView = "cash" | "revenue" | "wages";

const FINANCE_TABS: Array<{ value: FinanceSubView; label: string }> = [
  { value: "cash", label: "Cash Flow" },
  { value: "revenue", label: "Revenue & Sponsors" },
  { value: "wages", label: "Wages & Contracts" },
];

function signedMoney(value: number): string {
  return `${value >= 0 ? "+" : ""}${formatMoney(value)}`;
}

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
  const [subView, setSubView] = useState<FinanceSubView>("cash");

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

  useEffect(() => {
    setSubView("cash");
  }, [club?.id]);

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
  const sponsorPending = Boolean(summary?.sponsorOfferActive && summary.sponsorOffers.length > 0);
  const ticketLocked = Boolean(summary?.ticketPolicyLockReason);
  const projectedIncomeByLabel = new Map(
    (summary?.projectedIncome ?? []).map((line) => [line.label, line]),
  );
  const projectedExpenditureByLabel = new Map(
    (summary?.projectedExpenditure ?? []).map((line) => [line.label, line]),
  );
  const weeksLabel = summary
    ? `${summary.weeksElapsed} week${summary.weeksElapsed === 1 ? "" : "s"}`
    : "";
  const homeGamesLabel = summary
    ? `${summary.homeMatchesPlayed} home league game${summary.homeMatchesPlayed === 1 ? "" : "s"}`
    : "";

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
                {club.leagueName} ·{" "}
                {club.leaguePosition ? `${club.leaguePosition} in the table` : "unplaced"} ·{" "}
                {club.stadiumName} ({club.stadiumCapacity.toLocaleString("en-GB")})
              </p>
            </div>
          </div>
        </div>
      ) : null}

      <div className="grid grid-cols-2 overflow-hidden rounded-lg border border-line bg-ink-850 md:grid-cols-4">
        <Metric
          label="Balance"
          value={formatMoney(club.balance)}
          tone="text-emerald-300"
          hint="Cash available now"
          className="border-b border-r border-line"
        />
        <Metric
          label="Wage Budget Used"
          value={`${wagePercent.toFixed(0)}%`}
          hint={`${formatMoney(wageSpend)} of ${formatMoney(wageBudget)} p/w`}
          className="border-b border-r border-line"
        />
        <Metric
          label="Projected Net"
          value={summary ? signedMoney(summary.projectedNet) : "—"}
          tone={
            !summary
              ? "text-muted"
              : summary.projectedNet >= 0
                ? "text-emerald-300"
                : "text-red-300"
          }
          hint="Full-season run rate"
          className="border-b border-r border-line"
        />
        <Metric
          label="Main Sponsor"
          value={
            !summary ? (
              "—"
            ) : sponsorPending ? (
              <Badge tone="amber">Pending Choice</Badge>
            ) : (
              summary.sponsorContract.label
            )
          }
          hint={
            !summary
              ? "Loading sponsor status"
              : sponsorPending
                ? "Sign a deal in Revenue & Sponsors"
                : `${summary.sponsorContract.name} · ${summary.sponsorContract.seasonsRemaining} season${
                    summary.sponsorContract.seasonsRemaining === 1 ? "" : "s"
                  } remaining`
          }
          className="border-b border-line"
        />
      </div>

      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="inline-flex items-center gap-1 rounded-full border border-line bg-ink-900 p-1">
          {FINANCE_TABS.map((tab) => (
            <button
              key={tab.value}
              type="button"
              onClick={() => setSubView(tab.value)}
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
          {summary ? `${summary.seasonLabel} · ${weeksLabel} · ${homeGamesLabel}` : "Loading ledger"}
        </span>
      </div>

      {summaryError ? <ErrorBlock message={summaryError} /> : null}

      {subView === "cash" ? (
        <div className="grid gap-3 xl:grid-cols-[minmax(0,1fr)_280px]">
          <Panel
            title="Profit & Loss"
            right={
              <div className="flex items-center gap-2">
                {summary?.ledgerBackfilled ? (
                  <Badge tone="amber">Ledger tracking started mid-season</Badge>
                ) : null}
                {summary ? (
                  <span className="hidden text-[12px] text-faint sm:inline">
                    Season-to-date vs full-season projection
                  </span>
                ) : null}
              </div>
            }
            bodyClassName="overflow-auto"
          >
            {summaryError ? (
              <ErrorBlock message={summaryError} />
            ) : !summary ? (
              <LoadingBlock label="Building season ledger" />
            ) : (
              <CombinedPnlTable summary={summary} projectedIncomeByLabel={projectedIncomeByLabel} projectedExpenditureByLabel={projectedExpenditureByLabel} />
            )}
          </Panel>

          <Panel title="Club health" bodyClassName="px-3.5 py-1.5">
            <Row label="Reputation" value={`${club.reputation}/20`} />
            <Row label="League tier" value={`Tier ${club.leagueTier}`} />
            <Row label="Squad size" value={`${club.players.length}`} />
            <Row label="Stadium" value={club.stadiumName} />
            <Row label="Capacity" value={club.stadiumCapacity.toLocaleString("en-GB")} />
            <Row label="Fanbase" value={club.fanbaseSize.toLocaleString("en-GB")} />
            <Row label="Fan loyalty" value={`${club.fanLoyalty}/20`} />
            <Row
              label="Avg attendance"
              value={
                (club.averageAttendance ?? 0) > 0
                  ? `${Math.round(club.averageAttendance ?? 0).toLocaleString("en-GB")} (${(club.capacityFillPercent ?? 0).toFixed(0)}%)`
                  : "—"
              }
            />
            <Row label="Top earner" value={formatMoney(earners[0]?.wage ?? 0)} />
            <Row label="Annual wage bill" value={formatMoney(annualWageBill)} last />
          </Panel>
        </div>
      ) : subView === "revenue" ? (
        <div className="grid gap-3 xl:grid-cols-2">
          <Panel title="Ticket Pricing" bodyClassName="flex flex-col gap-3 p-4">
            {summaryError ? <ErrorBlock message={summaryError} /> : null}
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <SectionLabel>Matchday pricing policy</SectionLabel>
                <p className="mt-1 text-[12px] leading-relaxed text-faint">
                  {summary?.ticketPolicyHint ?? "Balanced gate price and attendance."}
                </p>
                {summary?.ticketPolicyLockReason ? (
                  <p className="mt-1 text-[12px] text-amber-300">
                    {summary.ticketPolicyLockReason}
                  </p>
                ) : null}
              </div>
              <Segmented
                options={
                  ticketLocked
                    ? TICKET_POLICIES.filter((option) => option.value !== "premium")
                    : TICKET_POLICIES
                }
                value={summary?.ticketPricing ?? "standard"}
                onChange={(value) => void setTicketPolicy(value)}
                disabled={!summary || busy !== null}
              />
            </div>
            {!summary ? (
              <LoadingBlock label="Projecting ticket revenue" />
            ) : (
              <div className="grid gap-2 sm:grid-cols-3">
                {summary.ticketPolicyOptions.map((option) => {
                  const selected = summary.ticketPricing === option.policy;
                  return (
                    <button
                      key={option.policy}
                      type="button"
                      disabled={busy !== null || (ticketLocked && option.policy === "premium")}
                      title={
                        ticketLocked && option.policy === "premium"
                          ? summary?.ticketPolicyLockReason ?? "Locked by club charter"
                          : undefined
                      }
                      onClick={() => void setTicketPolicy(option.policy)}
                      className={cn(
                        "rounded-lg border p-3 text-left transition-colors disabled:opacity-60",
                        selected
                          ? "border-emerald-400/45 bg-emerald-400/[0.08]"
                          : "border-line bg-ink-900 hover:border-emerald-400/25 hover:bg-ink-800/70",
                      )}
                    >
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-[13px] font-semibold text-paper">{option.label}</span>
                        {selected ? (
                          <span className="text-[10px] font-semibold uppercase tracking-[0.1em] text-emerald-300">
                            Active
                          </span>
                        ) : null}
                      </div>
                      <div className="mt-2 space-y-1 text-[12px]">
                        <div className="flex items-center justify-between gap-2">
                          <span className="text-faint">Ticket</span>
                          <span className="tabnum text-paper">{formatMoney(option.ticketPrice)}</span>
                        </div>
                        <div className="flex items-center justify-between gap-2">
                          <span className="text-faint">Avg attendance</span>
                          <span className="tabnum text-paper">
                            {option.projectedAttendance.toLocaleString("en-GB")}
                          </span>
                        </div>
                        <div className="flex items-center justify-between gap-2">
                          <span className="text-faint">Gate / home match</span>
                          <span className="tabnum text-emerald-300">
                            {formatMoney(option.perHomeMatchGate)}
                          </span>
                        </div>
                        <div className="flex items-center justify-between gap-2 border-t border-line/70 pt-1">
                          <span className="text-faint">Season gate</span>
                          <span className="tabnum font-semibold text-paper">
                            {formatMoney(option.projectedSeasonGate)}
                          </span>
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>
            )}
          </Panel>

          <Panel title="Main Sponsor" bodyClassName="flex flex-col gap-3 p-4">
            {actionError ? <ErrorBlock message={actionError} /> : null}
            {!summary ? (
              <LoadingBlock label="Loading sponsor terms" />
            ) : sponsorPending ? (
              <div className="flex flex-col gap-3">
                <div className="rounded-md border border-amber-400/30 bg-amber-400/10 px-3 py-2 text-[13px] leading-relaxed text-amber-200">
                  Choose a main sponsor deal. Until you sign, the guaranteed fallback applies.
                </div>
                {summary.sponsorOffers.map((offer) => (
                  <div
                    key={offer.kind}
                    className="rounded-lg border border-line bg-ink-900 p-4"
                  >
                    <div className="flex flex-wrap items-start justify-between gap-2">
                      <div className="min-w-0">
                        <p className="text-[14px] font-semibold text-paper">{offer.label}</p>
                        <p className="mt-0.5 text-[12px] text-faint">{offer.name}</p>
                      </div>
                      <div className="text-right">
                        <p className="text-[14px] font-semibold tabnum text-emerald-300">
                          {formatMoney(offer.baseSeasonal)}/yr
                        </p>
                        <p className="text-[12px] text-faint">
                          {offer.seasons} season{offer.seasons === 1 ? "" : "s"}
                        </p>
                      </div>
                    </div>
                    <p className="mt-2 text-[13px] text-paper">{offer.headline}</p>
                    <p className="mt-1 text-[12px] leading-relaxed text-muted">{offer.detail}</p>
                    {offer.performanceBonus > 0 || offer.cupBonus > 0 ? (
                      <p className="mt-1.5 text-[12px] tabnum text-emerald-300/90">
                        {offer.performanceBonus > 0
                          ? `Promotion / Top 4 bonus ${formatMoney(offer.performanceBonus)}`
                          : ""}
                        {offer.performanceBonus > 0 && offer.cupBonus > 0 ? " · " : ""}
                        {offer.cupBonus > 0 ? `Cup QF+ bonus ${formatMoney(offer.cupBonus)}` : ""}
                      </p>
                    ) : null}
                    {offer.identityBonus > 0 ? (
                      <p className="mt-1.5 text-[12px] tabnum text-emerald-300/90">
                        Identity + U23 minutes bonus {formatMoney(offer.identityBonus)}
                      </p>
                    ) : null}
                    <button
                      type="button"
                      disabled={busy !== null}
                      onClick={() => void chooseDeal(offer.kind)}
                      className="mt-3 h-8 rounded-md border border-emerald-400/45 bg-emerald-400/15 px-3 text-[12px] font-semibold tracking-[0.04em] text-emerald-200 transition-colors hover:bg-emerald-400/25 disabled:opacity-50"
                    >
                      {busy === `sponsor-${offer.kind}` ? "Signing…" : "Sign Deal"}
                    </button>
                  </div>
                ))}
              </div>
            ) : (
              <ActiveSponsorCard summary={summary} club={club} />
            )}
          </Panel>
        </div>
      ) : (
        <div className="flex flex-col gap-3">
          <Panel
            title="Wage Budget"
            right={
              <span className="text-[12px] text-faint">
                {formatMoney(wageSpend)} p/w of {formatMoney(wageBudget)} p/w
              </span>
            }
            bodyClassName="p-4"
          >
            <div className="flex flex-wrap items-end justify-between gap-3">
              <div>
                <p className="text-[12px] uppercase tracking-[0.14em] text-faint">Used</p>
                <p className="mt-0.5 text-[24px] font-semibold tabnum text-paper">
                  {wagePercent.toFixed(0)}%
                </p>
              </div>
              <div className="text-right text-[13px] text-faint">
                <p className="tabnum text-muted">{formatMoney(annualWageBill)} annual</p>
                <p className="tabnum">
                  {formatMoney(Math.max(0, wageBudget - wageSpend))} p/w headroom
                </p>
              </div>
            </div>
            <div className="mt-2 h-2.5 overflow-hidden rounded-full bg-ink-800">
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

          <div className="grid gap-3 xl:grid-cols-[330px_minmax(0,1fr)]">
            <Panel title="Expiring Contracts" bodyClassName="divide-y divide-line">
              {expiring.length === 0 ? (
                <p className="px-3 py-3 text-[13px] text-faint">No contracts on file.</p>
              ) : (
                expiring.map((player) => (
                  <div
                    key={player.id}
                    className="flex h-[36px] items-center gap-2.5 px-3 hover:bg-ink-800/60"
                  >
                    <PositionBadge code={player.position} group={player.positionGroup} />
                    <EntityLink
                      kind="player"
                      id={player.id}
                      label={player.name}
                      onNavigate={onNavigate}
                      className="min-w-0 flex-1 truncate text-[13px] text-paper"
                    />
                    <span className="text-[13px] tabnum text-faint">
                      {formatDate(player.contractExpires)}
                    </span>
                  </div>
                ))
              )}
            </Panel>

            <Panel
              title="Highest Earners"
              right={
                <span className="text-[13px] text-faint">
                  {formatMoney(annualWageBill)} annual
                </span>
              }
              bodyClassName="min-h-0 overflow-auto"
            >
              {earners.length === 0 ? (
                <EmptyState title="No contracts" />
              ) : (
                <table className="w-full min-w-[640px] border-collapse text-left text-[13px]">
                  <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
                    <tr>
                      <th className="h-9 px-3 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                        Player
                      </th>
                      <th className="h-9 px-3 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                        Pos
                      </th>
                      <th className="h-9 px-3 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                        Age
                      </th>
                      <th className="h-9 px-3 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                        Wage
                      </th>
                      <th className="h-9 px-3 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                        Value
                      </th>
                      <th className="h-9 px-3 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                        Expires
                      </th>
                      <th className="h-9 px-3 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                        Share
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {earners.map((player) => (
                      <tr
                        key={player.id}
                        className="h-[34px] cursor-pointer border-b border-line/60 hover:bg-ink-800/60"
                        onClick={() => onNavigate({ kind: "player", playerId: player.id })}
                      >
                        <td className="max-w-56 px-3">
                          <EntityLink
                            kind="player"
                            id={player.id}
                            label={player.name}
                            onNavigate={onNavigate}
                            className="block truncate text-paper"
                          />
                        </td>
                        <td className="px-3">
                          <PositionBadge code={player.position} group={player.positionGroup} />
                        </td>
                        <td className="px-3 text-right tabnum text-muted">{player.age}</td>
                        <td className="px-3 text-right tabnum text-paper">
                          {formatMoney(player.wage)}
                        </td>
                        <td className="px-3 text-right tabnum text-amber-300">
                          {formatMoney(player.value)}
                        </td>
                        <td className="px-3 text-right text-[13px] tabnum text-faint">
                          {formatDate(player.contractExpires)}
                        </td>
                        <td className="px-3 text-right tabnum text-muted">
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
      )}
    </div>
  );
}

function CombinedPnlTable({
  summary,
  projectedIncomeByLabel,
  projectedExpenditureByLabel,
}: {
  summary: ClubFinanceSummary;
  projectedIncomeByLabel: Map<string, FinanceLine>;
  projectedExpenditureByLabel: Map<string, FinanceLine>;
}) {
  return (
    <table className="w-full min-w-[520px] border-collapse text-left text-[13px]">
      <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
        <tr>
          <th className="h-8 px-3 text-[11px] font-semibold uppercase tracking-[0.12em] text-faint">
            Line
          </th>
          <th className="h-8 w-[140px] px-3 text-right text-[11px] font-semibold uppercase tracking-[0.12em] text-faint">
            Season-to-Date
          </th>
          <th className="h-8 w-[140px] px-3 text-right text-[11px] font-semibold uppercase tracking-[0.12em] text-faint">
            Full-Season Proj.
          </th>
        </tr>
      </thead>
      <tbody>
        <SectionHeader label="Income" />
        {summary.income.map((line) => (
          <CombinedPnlRow
            key={`in-${line.label}`}
            label={line.label}
            hint={line.hint}
            actual={line.amount}
            projected={projectedIncomeByLabel.get(line.label)?.amount ?? 0}
            tone="emerald"
          />
        ))}
        <TotalRow
          label="Total Income"
          actual={summary.totalIncome}
          projected={summary.projectedTotalIncome}
          tone="emerald"
        />
        <SectionHeader label="Expenditure" />
        {summary.expenditure.map((line) => (
          <CombinedPnlRow
            key={`out-${line.label}`}
            label={line.label}
            hint={line.hint}
            actual={line.amount}
            projected={projectedExpenditureByLabel.get(line.label)?.amount ?? 0}
            tone="red"
          />
        ))}
        <TotalRow
          label="Total Expenditure"
          actual={summary.totalExpenditure}
          projected={summary.projectedTotalExpenditure}
          tone="red"
        />
        <FooterRow
          label="Operating Margin"
          title="Operating income minus operating expenditure, excluding transfers, dividends, and capital projects"
          actual={summary.operatingMargin}
          projected={summary.projectedOperatingMargin}
        />
        <FooterRow
          label="Net Cash Flow"
          title="All actual ledger income minus expenditure, including transfers, dividends, and capital projects"
          actual={summary.net}
          projected={summary.projectedNet}
        />
      </tbody>
    </table>
  );
}

function SectionHeader({ label }: { label: string }) {
  return (
    <tr>
      <td
        colSpan={3}
        className="h-7 border-y border-line bg-ink-950/45 px-3 text-[11px] font-semibold uppercase tracking-[0.14em] text-faint"
      >
        {label}
      </td>
    </tr>
  );
}

function CombinedPnlRow({
  label,
  hint,
  actual,
  projected,
  tone,
}: {
  label: string;
  hint: string;
  actual: number;
  projected: number;
  tone: "emerald" | "red";
}) {
  return (
    <tr className="h-[29px] border-b border-line/50" title={hint}>
      <td className="px-3 text-[13px] text-muted">{label}</td>
      <td
        className={cn(
          "px-3 text-right tabnum",
          actual === 0 ? "text-faint" : tone === "emerald" ? "text-emerald-300/90" : "text-red-300/90",
        )}
      >
        {formatMoney(actual)}
      </td>
      <td className="px-3 text-right tabnum text-muted">{formatMoney(projected)}</td>
    </tr>
  );
}

function TotalRow({
  label,
  actual,
  projected,
  tone,
}: {
  label: string;
  actual: number;
  projected: number;
  tone: "emerald" | "red";
}) {
  return (
    <tr className="h-[32px] border-b border-line bg-ink-950/25">
      <td className="px-3 text-[13px] font-semibold text-paper">{label}</td>
      <td
        className={cn(
          "px-3 text-right font-semibold tabnum",
          tone === "emerald" ? "text-emerald-300" : "text-red-300",
        )}
      >
        {formatMoney(actual)}
      </td>
      <td className="px-3 text-right font-semibold tabnum text-paper">
        {formatMoney(projected)}
      </td>
    </tr>
  );
}

function FooterRow({
  label,
  title,
  actual,
  projected,
}: {
  label: string;
  title: string;
  actual: number;
  projected: number;
}) {
  return (
    <tr className="h-[34px] border-b border-line last:border-b-0" title={title}>
      <td className="px-3 text-[13px] font-semibold text-paper">{label}</td>
      <td
        className={cn(
          "px-3 text-right font-semibold tabnum",
          actual >= 0 ? "text-emerald-300" : "text-red-300",
        )}
      >
        {signedMoney(actual)}
      </td>
      <td
        className={cn(
          "px-3 text-right font-semibold tabnum",
          projected >= 0 ? "text-emerald-300" : "text-red-300",
        )}
      >
        {signedMoney(projected)}
      </td>
    </tr>
  );
}

function ActiveSponsorCard({
  summary,
  club,
}: {
  summary: ClubFinanceSummary;
  club: Club;
}) {
  const contract = summary.sponsorContract;
  const progress = summary.sponsorProgress;
  return (
    <div className="flex flex-col gap-3">
      <div className="rounded-lg border border-line bg-ink-900 p-4">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <p className="truncate text-[14px] font-semibold text-paper">{contract.name}</p>
              <Badge tone="emerald">{contract.label}</Badge>
            </div>
            <p className="mt-1 text-[12px] text-faint">
              {contract.seasonsRemaining} season{contract.seasonsRemaining === 1 ? "" : "s"} remaining
            </p>
          </div>
          <div className="text-right">
            <p className="text-[16px] font-semibold tabnum text-emerald-300">
              {formatMoney(contract.baseSeasonal)}/yr
            </p>
            <p className="text-[12px] text-faint">fixed seasonal base</p>
          </div>
        </div>
      </div>

      <div className="rounded-lg border border-line bg-ink-950 p-4">
        <div className="flex items-center justify-between gap-2">
          <SectionLabel>Bonus progress</SectionLabel>
          {contract.hasBonuses ? (
            <Badge tone="sky">Bonuses active</Badge>
          ) : (
            <Badge tone="neutral">No bonuses</Badge>
          )}
        </div>
        {contract.kind === "guaranteed_flat" ? (
          <p className="mt-2 text-[12px] leading-relaxed text-muted">
            Flat guaranteed income with no performance conditions.
          </p>
        ) : contract.kind === "performance" ? (
          <div className="mt-2 space-y-2.5">
            <ConditionRow
              label={progress.performanceTargetLabel}
              detail={
                club.leaguePosition
                  ? `Currently ${club.leaguePosition} in the table`
                  : "Season position not yet set"
              }
              met={progress.performanceMet}
            />
            <ConditionRow
              label="Cup Quarter-Final+"
              detail="Reach the last eight in either cup"
              met={progress.cupMet}
            />
          </div>
        ) : (
          <div className="mt-2 space-y-3">
            <ProgressBarRow
              label="Club Identity alignment"
              value={progress.identityAlignment}
              target={70}
              met={progress.identityAlignment >= 70}
            />
            <ProgressBarRow
              label="U23 minutes"
              value={progress.identityU23Percent}
              target={25}
              met={progress.identityU23Percent >= 25}
            />
            <div className="flex items-center justify-between border-t border-line/70 pt-2 text-[12px]">
              <span className="text-faint">Combined bonus condition</span>
              <Badge tone={progress.identityMet ? "emerald" : "neutral"}>
                {progress.identityMet ? "Achieved" : "In progress"}
              </Badge>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}

function ConditionRow({
  label,
  detail,
  met,
}: {
  label: string;
  detail: string;
  met: boolean;
}) {
  return (
    <div className="flex items-center justify-between gap-3 rounded-md border border-line/70 bg-ink-900/60 px-3 py-2">
      <div className="min-w-0">
        <p className="truncate text-[13px] font-medium text-paper">{label}</p>
        <p className="mt-0.5 truncate text-[12px] text-faint">{detail}</p>
      </div>
      <Badge tone={met ? "emerald" : "neutral"}>{met ? "Achieved" : "In progress"}</Badge>
    </div>
  );
}

function ProgressBarRow({
  label,
  value,
  target,
  met,
}: {
  label: string;
  value: number;
  target: number;
  met: boolean;
}) {
  const percent = Math.max(0, Math.min(100, (value / target) * 100));
  return (
    <div>
      <div className="flex items-center justify-between gap-2 text-[12px]">
        <span className="text-muted">{label}</span>
        <span className="tabnum text-paper">
          {value}% / {target}%
        </span>
      </div>
      <div className="mt-1 flex items-center gap-2">
        <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-ink-800">
          <div
            className={cn("h-full rounded-full", met ? "bg-emerald-400" : "bg-amber-400")}
            style={{ width: `${Math.max(2, percent)}%` }}
          />
        </div>
        <Badge tone={met ? "emerald" : "neutral"}>{met ? "Met" : "Open"}</Badge>
      </div>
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
