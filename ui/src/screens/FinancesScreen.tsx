import {
  Crest,
  EntityLink,
  EmptyState,
  LoadingBlock,
  Metric,
  Panel,
  PositionBadge,
  type Navigate,
} from "../components/ui";
import { cn, formatDate, formatMoney } from "../lib/format";
import type { Club } from "../lib/models";

export function FinancesScreen({
  club,
  loading,
  onNavigate,
}: {
  club: Club | null;
  loading: boolean;
  onNavigate: Navigate;
}) {
  if (!club) {
    return (
      <Panel title="CLUB FINANCES" className="h-full">
        {loading ? <LoadingBlock label="LOADING FINANCES" /> : <LoadingBlock label="NO CLUB DATA" />}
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
    .slice(0, 10);

  return (
    <div className="flex h-full min-h-0 flex-col gap-2 overflow-y-auto pr-0.5">
      <div className="flex flex-wrap items-center justify-between gap-3 border border-line bg-ink-900 px-3 py-2.5">
        <div className="flex min-w-0 items-center gap-3">
          <Crest
            primary={club.primaryColor}
            secondary={club.secondaryColor}
            size={42}
            label={club.name}
          />
          <div className="min-w-0">
            <h1 className="truncate text-lg font-semibold tracking-[0.02em] text-paper">
              {club.name}
            </h1>
            <p className="mt-0.5 text-[10px] text-faint">
              {club.leagueName} ·{" "}
              {club.leaguePosition ? `position ${club.leaguePosition}` : "unplaced"} ·{" "}
              {club.stadiumName} ({club.stadiumCapacity.toLocaleString("en-GB")})
            </p>
          </div>
        </div>
        <button
          type="button"
          onClick={() => onNavigate({ kind: "club", clubId: club.id })}
          className="h-7 border border-line bg-ink-850 px-2.5 text-[10px] tracking-[0.08em] text-muted hover:border-mint/40 hover:text-mint"
        >
          CLUB PROFILE →
        </button>
      </div>

      <div className="grid grid-cols-2 border border-line bg-ink-900 md:grid-cols-3 xl:grid-cols-6">
        <Metric label="CASH BALANCE" value={formatMoney(club.balance)} tone="text-mint" className="border-b border-r border-line-soft" />
        <Metric label="TRANSFER FUNDS" value={formatMoney(club.balance)} tone="text-gold" className="border-b border-r border-line-soft" />
        <Metric label="WEEKLY WAGE SPEND" value={formatMoney(wageSpend)} className="border-b border-r border-line-soft" />
        <Metric label="WAGE BUDGET" value={formatMoney(wageBudget)} className="border-b border-r border-line-soft" />
        <Metric label="ANNUAL WAGE BILL" value={formatMoney(annualWageBill)} className="border-b border-r border-line-soft" />
        <Metric label="SQUAD VALUE" value={formatMoney(club.squadValue)} className="border-b border-line-soft" />
      </div>

      <div className="grid gap-2 xl:grid-cols-[minmax(0,0.8fr)_minmax(0,1.6fr)]">
        <div className="flex flex-col gap-2">
          <Panel title="WAGE BUDGET" bodyClassName="p-3">
            <div className="flex items-end justify-between gap-2">
              <div>
                <p className="text-[9px] tracking-[0.14em] text-faint">USED</p>
                <p className="mt-0.5 text-2xl font-semibold tabnum text-paper">
                  {wagePercent.toFixed(0)}%
                </p>
              </div>
              <div className="text-right text-[10px] text-faint">
                <p className="tabnum text-muted">{formatMoney(wageSpend)} p/w</p>
                <p className="tabnum">of {formatMoney(wageBudget)} p/w</p>
              </div>
            </div>
            <div className="mt-2 h-2 overflow-hidden bg-ink-800">
              <div
                className={cn(
                  "h-full",
                  wagePercent > 95 ? "bg-danger" : wagePercent > 80 ? "bg-gold" : "bg-mint",
                )}
                style={{ width: `${Math.max(2, wagePercent)}%` }}
              />
            </div>
            <p className="mt-2 text-[10px] leading-relaxed text-faint">
              {wagePercent > 95
                ? "The wage bill is at the ceiling. New signings would strain the board."
                : wagePercent > 80
                  ? "There is some headroom, but the board is watching the wage line."
                  : "The wage bill is comfortably inside the board's budget."}
            </p>
          </Panel>

          <Panel title="CLUB HEALTH" bodyClassName="py-1 text-[11px]">
            <Row label="Reputation" value={`${club.reputation}/20`} />
            <Row label="League tier" value={`Tier ${club.leagueTier}`} />
            <Row label="Squad size" value={`${club.players.length}`} />
            <Row label="Average age" value={(club.averageAge ?? 0).toFixed(1)} />
            <Row label="Captain wage" value={formatMoney(earners[0]?.wage ?? 0)} />
            <Row label="Stadium" value={club.stadiumName} />
            <Row label="Capacity" value={club.stadiumCapacity.toLocaleString("en-GB")} last />
          </Panel>

          <Panel title="EXPIRING CONTRACTS" bodyClassName="divide-y divide-line-soft/60">
            {expiring.map((player) => (
              <div
                key={player.id}
                className="flex h-[28px] items-center gap-2 px-2 hover:bg-mint/[0.04]"
              >
                <PositionBadge code={player.position} group={player.positionGroup} />
                <EntityLink
                  kind="player"
                  id={player.id}
                  label={player.name}
                  onNavigate={onNavigate}
                  className="min-w-0 flex-1 truncate text-[11px]"
                />
                <span className="text-[10px] tabnum text-faint">
                  {formatDate(player.contractExpires)}
                </span>
              </div>
            ))}
          </Panel>
        </div>

        <Panel
          title="WAGE BILL · HIGHEST EARNERS"
          right={<span className="text-[9px] text-faint">{formatMoney(annualWageBill)} annual</span>}
          bodyClassName="min-h-0 overflow-auto"
        >
          {earners.length === 0 ? (
            <EmptyState title="NO CONTRACTS" />
          ) : (
            <table className="w-full min-w-[620px] border-collapse text-left text-[11px]">
              <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
                <tr>
                  <th className="h-8 px-2 text-[9px] font-medium tracking-[0.12em] text-faint">PLAYER</th>
                  <th className="h-8 px-2 text-[9px] font-medium tracking-[0.12em] text-faint">POS</th>
                  <th className="h-8 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">AGE</th>
                  <th className="h-8 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">WAGE</th>
                  <th className="h-8 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">VALUE</th>
                  <th className="h-8 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">EXPIRES</th>
                  <th className="h-8 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">SHARE</th>
                </tr>
              </thead>
              <tbody>
                {earners.map((player) => (
                  <tr
                    key={player.id}
                    className="h-[30px] cursor-pointer border-b border-line-soft/60 hover:bg-mint/[0.045]"
                    onClick={() => onNavigate({ kind: "player", playerId: player.id })}
                  >
                    <td className="max-w-52 px-2">
                      <EntityLink
                        kind="player"
                        id={player.id}
                        label={player.name}
                        onNavigate={onNavigate}
                        className="block truncate"
                      />
                    </td>
                    <td className="px-2">
                      <PositionBadge code={player.position} group={player.positionGroup} />
                    </td>
                    <td className="px-2 text-right tabnum text-muted">{player.age}</td>
                    <td className="px-2 text-right tabnum text-paper">{formatMoney(player.wage)}</td>
                    <td className="px-2 text-right tabnum text-gold">{formatMoney(player.value)}</td>
                    <td className="px-2 text-right text-[10px] tabnum text-faint">
                      {formatDate(player.contractExpires)}
                    </td>
                    <td className="px-2 text-right tabnum text-muted">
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
  );
}

function Row({
  label,
  value,
  last = false,
}: {
  label: string;
  value: string;
  last?: boolean;
}) {
  return (
    <div
      className={cn(
        "flex h-7 items-center justify-between border-b border-line-soft px-2.5",
        last && "border-b-0",
      )}
    >
      <span className="text-faint">{label}</span>
      <span className="truncate tabnum text-muted">{value}</span>
    </div>
  );
}
