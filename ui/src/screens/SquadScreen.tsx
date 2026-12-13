import { useMemo, useState } from "react";

import {
  ConditionBar,
  EntityLink,
  LoadingBlock,
  MoraleMeter,
  Panel,
  PositionBadge,
  type Navigate,
} from "../components/ui";
import {
  cn,
  formatCompactMoney,
  formatDate,
  formatMoney,
  ratingClass,
} from "../lib/format";
import type { PlayerSummary, Squad, Tactics } from "../lib/models";

type SortKey =
  | "number"
  | "name"
  | "position"
  | "age"
  | "fitness"
  | "morale"
  | "form"
  | "apps"
  | "goals"
  | "assists"
  | "rating"
  | "value"
  | "wage";

type SortDirection = "asc" | "desc";

const GROUPS = ["ALL", "GK", "DEF", "MID", "ATT"] as const;
type GroupFilter = (typeof GROUPS)[number];

function sortValue(player: PlayerSummary, key: SortKey): string | number {
  switch (key) {
    case "number":
      return player.squadNumber ?? 255;
    case "name":
      return player.name;
    case "position":
      return player.position;
    case "age":
      return player.age;
    case "fitness":
      return player.fitness;
    case "morale":
      return player.morale;
    case "form":
      return player.form;
    case "apps":
      return player.apps;
    case "goals":
      return player.goals;
    case "assists":
      return player.assists;
    case "rating":
      return player.averageRating ?? 0;
    case "value":
      return player.value;
    case "wage":
      return player.wage;
  }
}

function HeaderCell({
  label,
  sortKey,
  active,
  direction,
  onSort,
  align = "left",
  className,
}: {
  label: string;
  sortKey: SortKey;
  active: boolean;
  direction: SortDirection;
  onSort: (key: SortKey) => void;
  align?: "left" | "right" | "center";
  className?: string;
}) {
  return (
    <th
      scope="col"
      className={cn(
        "h-8 whitespace-nowrap px-2 text-[9px] font-medium uppercase tracking-[0.12em] text-faint",
        align === "right" && "text-right",
        align === "center" && "text-center",
        align === "left" && "text-left",
        className,
      )}
    >
      <button
        type="button"
        onClick={() => onSort(sortKey)}
        className={cn(
          "inline-flex items-center gap-1 hover:text-mint",
          align === "right" && "justify-end",
          active && "text-mint",
        )}
      >
        {label}
        <span className={active ? "text-mint" : "text-line"}>
          {active ? (direction === "asc" ? "▲" : "▼") : "·"}
        </span>
      </button>
    </th>
  );
}

export function SquadScreen({
  squad,
  tactics,
  loading,
  togglingPlayerId,
  onNavigate,
  onToggleStarter,
}: {
  squad: Squad | null;
  tactics: Tactics | null;
  loading: boolean;
  togglingPlayerId: number | null;
  onNavigate: Navigate;
  onToggleStarter: (playerId: number) => void;
}) {
  const [query, setQuery] = useState("");
  const [group, setGroup] = useState<GroupFilter>("ALL");
  const [sortKey, setSortKey] = useState<SortKey>("number");
  const [direction, setDirection] = useState<SortDirection>("asc");

  const starters = useMemo(() => new Set(squad?.starters ?? []), [squad?.starters]);

  const players = useMemo(() => {
    if (!squad) return [];
    const needle = query.trim().toLowerCase();
    const filtered = squad.players.filter((player) => {
      if (group !== "ALL" && player.positionGroup !== group) return false;
      if (!needle) return true;
      return (
        player.name.toLowerCase().includes(needle) ||
        player.position.toLowerCase().includes(needle) ||
        player.nation.toLowerCase().includes(needle)
      );
    });
    return filtered.toSorted((first, second) => {
      const firstValue = sortValue(first, sortKey);
      const secondValue = sortValue(second, sortKey);
      const comparison =
        typeof firstValue === "string" && typeof secondValue === "string"
          ? firstValue.localeCompare(secondValue)
          : Number(firstValue) - Number(secondValue);
      return direction === "asc" ? comparison : -comparison;
    });
  }, [squad, query, group, sortKey, direction]);

  const onSort = (key: SortKey) => {
    if (key === sortKey) {
      setDirection((value) => (value === "asc" ? "desc" : "asc"));
    } else {
      setSortKey(key);
      setDirection(key === "name" || key === "position" || key === "number" ? "asc" : "desc");
    }
  };

  if (!squad) {
    return (
      <Panel title="SQUAD REGISTER" className="h-full">
        {loading ? <LoadingBlock label="LOADING SQUAD" /> : <LoadingBlock label="NO SQUAD DATA" />}
      </Panel>
    );
  }

  const injuredCount = squad.players.filter((player) => player.injured).length;
  const ratingCount = squad.players.filter((player) => player.apps > 0).length;
  const teamRating =
    ratingCount === 0
      ? 0
      : squad.players.reduce((total, player) => total + (player.averageRating ?? 0), 0) / ratingCount;

  return (
    <div className="flex h-full min-h-0 flex-col gap-2">
      <div className="grid shrink-0 grid-cols-2 border border-line bg-ink-900 sm:grid-cols-3 xl:grid-cols-6">
        <div className="border-b border-r border-line-soft px-3 py-2">
          <p className="text-[9px] tracking-[0.16em] text-faint">SQUAD</p>
          <p className="mt-0.5 text-base font-semibold tabnum text-paper">
            {squad.players.length}
            <span className="ml-1 text-[10px] font-normal text-faint">players</span>
          </p>
        </div>
        <div className="border-b border-r border-line-soft px-3 py-2">
          <p className="text-[9px] tracking-[0.16em] text-faint">AVG AGE</p>
          <p className="mt-0.5 text-base font-semibold tabnum text-paper">
            {(squad.averageAge ?? 0).toFixed(1)}
          </p>
        </div>
        <div className="border-b border-r border-line-soft px-3 py-2">
          <p className="text-[9px] tracking-[0.16em] text-faint">WEEKLY WAGES</p>
          <p className="mt-0.5 text-base font-semibold tabnum text-paper">
            {formatCompactMoney(squad.weeklyWageSpend)}
            <span className="ml-1 text-[10px] font-normal text-faint">
              / {formatCompactMoney(squad.wageBudget)}
            </span>
          </p>
        </div>
        <div className="border-b border-r border-line-soft px-3 py-2">
          <p className="text-[9px] tracking-[0.16em] text-faint">SQUAD VALUE</p>
          <p className="mt-0.5 text-base font-semibold tabnum text-gold">
            {formatMoney(squad.squadValue)}
          </p>
        </div>
        <div className="border-b border-r border-line-soft px-3 py-2">
          <p className="text-[9px] tracking-[0.16em] text-faint">SHAPE</p>
          <p className="mt-0.5 text-base font-semibold tabnum text-mint">{squad.formation}</p>
        </div>
        <div className="border-b border-line-soft px-3 py-2">
          <p className="text-[9px] tracking-[0.16em] text-faint">FORM / INJURIES</p>
          <p className="mt-0.5 text-base font-semibold tabnum text-paper">
            {teamRating > 0 ? teamRating.toFixed(2) : "—"}
            <span className={cn("ml-2 text-[11px]", injuredCount > 0 ? "text-danger" : "text-faint")}>
              {injuredCount} out
            </span>
          </p>
        </div>
      </div>

      <Panel
        title={`SQUAD REGISTER · ${squad.clubName.toUpperCase()}`}
        right={
          <span className="text-[10px] text-faint">
            {players.length}/{squad.players.length} shown
          </span>
        }
        className="min-h-0 flex-1"
        bodyClassName="flex min-h-0 flex-col"
      >
        <div className="flex flex-wrap items-center gap-2 border-b border-line-soft px-2 py-1.5">
          <div className="flex items-center gap-0">
            {GROUPS.map((value) => (
              <button
                key={value}
                type="button"
                onClick={() => setGroup(value)}
                className={cn(
                  "h-[24px] border px-2 text-[10px] tracking-[0.08em]",
                  "-ml-px first:ml-0",
                  group === value ? "segmented-active relative z-10" : "segmented",
                )}
              >
                {value}
              </button>
            ))}
          </div>
          <label className="flex h-[24px] items-center gap-2 border border-line bg-ink-950 px-2 focus-within:border-mint/50">
            <span className="text-[9px] tracking-[0.12em] text-faint">FILTER</span>
            <input
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="player / position / nation"
              className="w-48 bg-transparent text-[11px] text-paper outline-none placeholder:text-faint"
              aria-label="Filter squad"
            />
          </label>
          <span className="ml-auto hidden text-[9px] tracking-[0.12em] text-faint lg:inline">
            CLICK COLUMN TO SORT · CLICK A ROW TO OPEN THE PROFILE
          </span>
        </div>

        <div className="min-h-0 flex-1 overflow-auto">
          <table className="w-full min-w-[1040px] border-collapse text-left text-[11px]">
            <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
              <tr>
                <HeaderCell
                  label="#"
                  sortKey="number"
                  active={sortKey === "number"}
                  direction={direction}
                  onSort={onSort}
                  align="center"
                  className="w-10"
                />
                <HeaderCell
                  label="Player"
                  sortKey="name"
                  active={sortKey === "name"}
                  direction={direction}
                  onSort={onSort}
                  className="min-w-40"
                />
                <HeaderCell
                  label="Pos"
                  sortKey="position"
                  active={sortKey === "position"}
                  direction={direction}
                  onSort={onSort}
                  align="center"
                />
                <HeaderCell
                  label="Age"
                  sortKey="age"
                  active={sortKey === "age"}
                  direction={direction}
                  onSort={onSort}
                  align="center"
                />
                <HeaderCell
                  label="Condition"
                  sortKey="fitness"
                  active={sortKey === "fitness"}
                  direction={direction}
                  onSort={onSort}
                />
                <HeaderCell
                  label="Morale"
                  sortKey="morale"
                  active={sortKey === "morale"}
                  direction={direction}
                  onSort={onSort}
                  align="center"
                />
                <HeaderCell
                  label="Form"
                  sortKey="form"
                  active={sortKey === "form"}
                  direction={direction}
                  onSort={onSort}
                  align="center"
                />
                <HeaderCell
                  label="Apps"
                  sortKey="apps"
                  active={sortKey === "apps"}
                  direction={direction}
                  onSort={onSort}
                  align="right"
                />
                <HeaderCell
                  label="Gls"
                  sortKey="goals"
                  active={sortKey === "goals"}
                  direction={direction}
                  onSort={onSort}
                  align="right"
                />
                <HeaderCell
                  label="Ast"
                  sortKey="assists"
                  active={sortKey === "assists"}
                  direction={direction}
                  onSort={onSort}
                  align="right"
                />
                <HeaderCell
                  label="Av Rat"
                  sortKey="rating"
                  active={sortKey === "rating"}
                  direction={direction}
                  onSort={onSort}
                  align="right"
                />
                <HeaderCell
                  label="Value"
                  sortKey="value"
                  active={sortKey === "value"}
                  direction={direction}
                  onSort={onSort}
                  align="right"
                />
                <th
                  scope="col"
                  className="h-8 px-2 text-right text-[9px] font-medium uppercase tracking-[0.12em] text-faint"
                >
                  Contract
                </th>
                <th
                  scope="col"
                  className="h-8 px-2 text-center text-[9px] font-medium uppercase tracking-[0.12em] text-faint"
                >
                  XI
                </th>
              </tr>
            </thead>
            <tbody>
              {players.map((player) => {
                const starter = starters.has(player.id);
                const busy = togglingPlayerId === player.id;
                return (
                  <tr
                    key={player.id}
                    className={cn(
                      "h-[32px] cursor-pointer border-b border-line-soft/60 hover:bg-mint/[0.045]",
                      starter && "bg-mint/[0.035]",
                    )}
                    onClick={() => onNavigate({ kind: "player", playerId: player.id })}
                  >
                    <td
                      className={cn(
                        "px-2 text-center text-[10px] tabnum",
                        starter ? "border-l-2 border-l-mint text-mint" : "text-faint",
                      )}
                    >
                      {player.squadNumber ?? "—"}
                    </td>
                    <td className="max-w-52 px-2">
                      <div className="flex min-w-0 items-center gap-1.5">
                        <EntityLink
                          kind="player"
                          id={player.id}
                          label={player.name}
                          onNavigate={onNavigate}
                          className="truncate"
                        />
                        {player.injured ? (
                          <span
                            className="inline-flex h-[15px] items-center border border-danger/40 bg-danger/10 px-1 text-[8px] font-semibold text-danger"
                            title={player.injuryDays ? `Out for ${player.injuryDays} days` : "Injured"}
                          >
                            INJ
                          </span>
                        ) : null}
                        {player.starter ? (
                          <span className="inline-flex h-[15px] items-center border border-mint/35 bg-mint/10 px-1 text-[8px] font-semibold text-mint">
                            XI
                          </span>
                        ) : null}
                      </div>
                    </td>
                    <td className="px-2 text-center">
                      <PositionBadge code={player.position} group={player.positionGroup} />
                    </td>
                    <td className="px-2 text-center tabnum text-muted">{player.age}</td>
                    <td className="px-2">
                      <ConditionBar value={player.fitness} />
                    </td>
                    <td className="px-2 text-center">
                      <MoraleMeter value={player.morale} />
                    </td>
                    <td className="px-2 text-center">
                      <span className="inline-flex items-center gap-1">
                        <span className="h-[3px] w-10 overflow-hidden bg-ink-800">
                          <span
                            className={cn(
                              "block h-full",
                              player.form >= 15
                                ? "bg-mint"
                                : player.form >= 10
                                  ? "bg-gold"
                                  : "bg-danger",
                            )}
                            style={{ width: `${(player.form / 20) * 100}%` }}
                          />
                        </span>
                        <span className="w-5 text-right tabnum text-muted">{player.form}</span>
                      </span>
                    </td>
                    <td className="px-2 text-right tabnum text-muted">{player.apps}</td>
                    <td className="px-2 text-right tabnum text-paper">{player.goals}</td>
                    <td className="px-2 text-right tabnum text-muted">{player.assists}</td>
                    <td className={cn("px-2 text-right tabnum", ratingClass(player.averageRating ?? 0))}>
                      {player.averageRating && player.averageRating > 0 ? player.averageRating.toFixed(2) : "—"}
                    </td>
                    <td className="px-2 text-right tabnum text-gold">
                      {formatMoney(player.value)}
                    </td>
                    <td className="px-2 text-right text-[10px] tabnum text-faint">
                      {formatDate(player.contractExpires)}
                    </td>
                    <td className="px-2 text-center">
                      <button
                        type="button"
                        disabled={player.injured || busy}
                        onClick={(event) => {
                          event.stopPropagation();
                          onToggleStarter(player.id);
                        }}
                        className={cn(
                          "h-[21px] min-w-12 border px-1.5 text-[9px] font-semibold tracking-[0.06em]",
                          starter
                            ? "border-line bg-ink-800 text-muted hover:border-danger/40 hover:text-danger"
                            : "border-mint/35 bg-mint/10 text-mint hover:bg-mint/20",
                          (player.injured || busy) && "opacity-35",
                        )}
                        title={starter ? "Send to the bench" : "Pick in the starting XI"}
                      >
                        {busy ? "…" : starter ? "BENCH" : "START"}
                      </button>
                    </td>
                  </tr>
                );
              })}
              {players.length === 0 ? (
                <tr>
                  <td colSpan={14} className="px-3 py-8 text-center text-[11px] text-faint">
                    No players match the filter.
                  </td>
                </tr>
              ) : null}
            </tbody>
          </table>
        </div>

        <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-t border-line-soft px-2 py-1.5 text-[9px] tracking-[0.08em] text-faint">
          <span>
            XI: {squad.formation} · {squad.players.length - squad.starters.length} on the bench ·{" "}
            {formatCompactMoney(squad.weeklyWageSpend)} p/w
          </span>
          <span>
            {squad.leagueName.toUpperCase()} ·{" "}
            {squad.leaguePosition ? `${squad.leaguePosition}${squad.leaguePosition === 1 ? "ST" : "TH"}` : "UNPLACED"}
            {tactics ? ` · ${tactics.mentality.toUpperCase()}` : ""}
          </span>
        </div>
      </Panel>
    </div>
  );
}
