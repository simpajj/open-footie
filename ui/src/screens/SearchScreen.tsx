import { useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";

import { commands } from "../bindings";

import {
  EmptyState,
  EntityLink,
  ErrorBlock,
  LoadingBlock,
  Panel,
  PositionBadge,
  type Navigate,
} from "../components/ui";
import { cn, formatCompactMoney, formatMoney } from "../lib/format";
import type { PlayerSummary, TransferMarket } from "../lib/models";

type SortKey = "name" | "age" | "ability" | "value" | "rating" | "goals";
type SortDirection = "asc" | "desc";

const POSITION_OPTIONS = [
  ["", "Any position"],
  ["GK", "Goalkeeper"],
  ["DEF", "Defence (all)"],
  ["DC", "Centre-back"],
  ["DL", "Left-back"],
  ["DR", "Right-back"],
  ["MID", "Midfield (all)"],
  ["DM", "Defensive mid"],
  ["MC", "Central mid"],
  ["AM", "Attacking mid"],
  ["AML", "Left wing"],
  ["AMR", "Right wing"],
  ["ATT", "Attack (all)"],
  ["ST", "Striker"],
] as const;

const GRID_TEMPLATE =
  "38px minmax(150px, 1.7fr) 40px 34px minmax(120px, 1.2fr) 44px 32px 32px 32px 32px 68px 42px 28px 48px";

const ROLE_OPTIONS = [
  ["key_player", "Key player"],
  ["first_team", "First team"],
  ["rotation", "Rotation"],
  ["backup", "Backup"],
  ["prospect", "Prospect"],
] as const;

export function SearchScreen({
  players,
  loading,
  error,
  shortlist,
  onToggleShortlist,
  onNavigate,
  onRetry,
  userClubId,
  onChanged,
}: {
  players: PlayerSummary[] | null;
  loading: boolean;
  error: string | null;
  shortlist: Set<number>;
  onToggleShortlist: (playerId: number) => void;
  onNavigate: Navigate;
  onRetry: () => void;
  userClubId: number;
  onChanged: () => void;
}) {
  const [query, setQuery] = useState("");
  const [position, setPosition] = useState("");
  const [ageMin, setAgeMin] = useState("15");
  const [ageMax, setAgeMax] = useState("50");
  const [maxValue, setMaxValue] = useState("");
  const [minAbility, setMinAbility] = useState("0");
  const [minFinishing, setMinFinishing] = useState("0");
  const [minPassing, setMinPassing] = useState("0");
  const [minTackling, setMinTackling] = useState("0");
  const [minPace, setMinPace] = useState("0");
  const [minGoalkeeping, setMinGoalkeeping] = useState("0");
  const [freeAgentsOnly, setFreeAgentsOnly] = useState(false);
  const [shortlistOnly, setShortlistOnly] = useState(false);
  const [sortKey, setSortKey] = useState<SortKey>("ability");
  const [direction, setDirection] = useState<SortDirection>("desc");
  const [transferListedOnly, setTransferListedOnly] = useState(false);
  const [market, setMarket] = useState<TransferMarket | null>(null);
  const [marketError, setMarketError] = useState<string | null>(null);
  const [selected, setSelected] = useState<PlayerSummary | null>(null);
  const [bidOpen, setBidOpen] = useState(false);
  const [bidFee, setBidFee] = useState("0");
  const [bidWage, setBidWage] = useState("0");
  const [bidYears, setBidYears] = useState("3");
  const [bidRole, setBidRole] = useState("rotation");
  const [savingAction, setSavingAction] = useState(false);

  const scrollRef = useRef<HTMLDivElement>(null);

  const refreshMarket = () => {
    void commands
      .getTransferMarket()
      .then((next) => {
        setMarket(next);
        setMarketError(null);
      })
      .catch((cause: unknown) =>
        setMarketError(cause instanceof Error ? cause.message : String(cause)),
      );
  };

  useEffect(() => {
    refreshMarket();
  }, []);

  const openPlayer = (player: PlayerSummary) => {
    setSelected(player);
    setBidOpen(false);
    setBidFee(player.clubId === null ? "0" : String(player.value));
    setBidWage(String(Math.max(500, Math.round(player.wage * 1.1))));
    setBidYears("3");
    setBidRole(player.age <= 21 ? "prospect" : "rotation");
    setMarketError(null);
  };

  const runAction = async (action: () => Promise<unknown>) => {
    setSavingAction(true);
    setMarketError(null);
    try {
      await action();
      refreshMarket();
      onChanged();
    } catch (cause) {
      setMarketError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSavingAction(false);
    }
  };

  const rows = useMemo(() => {
    if (!players) return [];
    const needle = query.trim().toLowerCase();
    const minAge = Number(ageMin) || 0;
    const maxAge = Number(ageMax) || 99;
    const valueCap = maxValue.trim() === "" ? Number.POSITIVE_INFINITY : Number(maxValue) * 1_000_000;
    const abilityFloor = Number(minAbility) || 0;
    const finishingFloor = Number(minFinishing) || 0;
    const passingFloor = Number(minPassing) || 0;
    const tacklingFloor = Number(minTackling) || 0;
    const paceFloor = Number(minPace) || 0;
    const goalkeepingFloor = Number(minGoalkeeping) || 0;

    const filtered = players.filter((player) => {
      if (player.age < minAge || player.age > maxAge) return false;
      if (player.value > valueCap) return false;
      if (player.currentAbility < abilityFloor) return false;
      if (player.attributes.finishing < finishingFloor) return false;
      if (player.attributes.passing < passingFloor) return false;
      if (player.attributes.tackling < tacklingFloor) return false;
      if (player.attributes.pace < paceFloor) return false;
      if (player.attributes.goalkeeping < goalkeepingFloor) return false;
      if (freeAgentsOnly && player.clubId !== null) return false;
      if (shortlistOnly && !shortlist.has(player.id)) return false;
      if (transferListedOnly && !player.transferListed) return false;
      if (position) {
        if (["GK", "DEF", "MID", "ATT"].includes(position)) {
          if (player.positionGroup !== position) return false;
        } else if (player.position !== position) {
          return false;
        }
      }
      if (!needle) return true;
      return (
        player.name.toLowerCase().includes(needle) ||
        player.clubName.toLowerCase().includes(needle) ||
        player.nation.toLowerCase().includes(needle) ||
        player.position.toLowerCase().includes(needle)
      );
    });

    return filtered.toSorted((first, second) => {
      let comparison = 0;
      switch (sortKey) {
        case "name":
          comparison = first.name.localeCompare(second.name);
          break;
        case "age":
          comparison = first.age - second.age;
          break;
        case "ability":
          comparison = first.currentAbility - second.currentAbility;
          break;
        case "value":
          comparison = first.value - second.value;
          break;
        case "rating":
          comparison = (first.averageRating ?? 0) - (second.averageRating ?? 0);
          break;
        case "goals":
          comparison = first.goals - second.goals;
          break;
      }
      if (comparison === 0) comparison = first.name.localeCompare(second.name);
      return direction === "asc" ? comparison : -comparison;
    });
  }, [
    players,
    query,
    position,
    ageMin,
    ageMax,
    maxValue,
    minAbility,
    minFinishing,
    minPassing,
    minTackling,
    minPace,
    minGoalkeeping,
    freeAgentsOnly,
    shortlistOnly,
    transferListedOnly,
    shortlist,
    sortKey,
    direction,
  ]);

  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => 30,
    overscan: 14,
  });

  const onSort = (key: SortKey) => {
    if (key === sortKey) {
      setDirection((value) => (value === "asc" ? "desc" : "asc"));
    } else {
      setSortKey(key);
      setDirection(key === "name" || key === "age" ? "asc" : "desc");
    }
  };

  const reset = () => {
    setQuery("");
    setPosition("");
    setAgeMin("15");
    setAgeMax("50");
    setMaxValue("");
    setMinAbility("0");
    setMinFinishing("0");
    setMinPassing("0");
    setMinTackling("0");
    setMinPace("0");
    setMinGoalkeeping("0");
    setFreeAgentsOnly(false);
    setShortlistOnly(false);
  };

  const activeFilters = [
    query.trim() !== "",
    position !== "",
    ageMin !== "15" || ageMax !== "50",
    maxValue.trim() !== "",
    minAbility !== "0",
    minFinishing !== "0",
    minPassing !== "0",
    minTackling !== "0",
    minPace !== "0",
    minGoalkeeping !== "0",
    freeAgentsOnly,
    shortlistOnly,
    transferListedOnly,
  ].filter(Boolean).length;

  const virtualRows = virtualizer.getVirtualItems();

  return (
    <div className="flex h-full min-h-0 flex-col gap-2">
      <div className="flex flex-wrap items-end justify-between gap-2">
        <div>
          <h1 className="text-[13px] font-semibold tracking-[0.18em] text-paper">
            TRANSFERS / PLAYER SEARCH
          </h1>
          <p className="mt-0.5 text-[10px] text-faint">
            {players ? `${players.length.toLocaleString("en-GB")} players indexed` : "Building scouting index"} ·{" "}
            {shortlist.size} shortlisted
          </p>
        </div>
        <div className="flex items-center gap-2">
          <span className="hidden text-[9px] tracking-[0.1em] text-faint xl:inline">
            VIRTUALISED TABLE · {activeFilters} FILTERS ACTIVE
          </span>
          <button
            type="button"
            onClick={reset}
            className="h-7 border border-line bg-ink-850 px-2.5 text-[9px] tracking-[0.1em] text-muted hover:border-mint/40 hover:text-mint"
          >
            RESET FILTERS
          </button>
        </div>
      </div>

      {error ? (
        <div className="flex flex-wrap items-center gap-2">
          <div className="min-w-0 flex-1">
            <ErrorBlock message={error} />
          </div>
          <button
            type="button"
            onClick={onRetry}
            className="h-7 border border-mint/40 bg-mint/10 px-2.5 text-[9px] tracking-[0.1em] text-mint hover:bg-mint/20"
          >
            RETRY INDEX
          </button>
        </div>
      ) : null}

      {market ? (
        <Panel
          title="TRANSFER MARKET"
          bodyClassName="px-2.5 py-1.5"
          right={
            <span className="text-[9px] tracking-[0.08em] text-faint">
              {market.windowOpen ? "WINDOW OPEN" : "WINDOW CLOSED"} · {market.listedCount} LISTED ·{" "}
              {market.freeAgentCount} FREE AGENTS
            </span>
          }
        >
          <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[10px] text-muted">
            <span>
              BALANCE <span className="tabnum text-gold">{formatMoney(market.balance)}</span>
            </span>
            <span>
              WAGES <span className="tabnum text-paper">{formatMoney(market.weeklyWageSpend)}</span>
              <span className="text-faint"> / {formatMoney(market.wageBudget)}</span>
            </span>
            {market.scouting.length > 0 ? (
              <span className="text-info">
                SCOUTING: {market.scouting.map((brief) => `${brief.playerName} (${brief.daysRemaining}d)`).join(" · ")}
              </span>
            ) : null}
          </div>

          {market.offers.length > 0 ? (
            <div className="mt-1.5 space-y-1 border-t border-line-soft pt-1.5">
              {market.offers.map((offer) => (
                <div key={offer.id} className="flex flex-wrap items-center gap-2 text-[10px]">
                  <span className="border border-warn/40 bg-warn/10 px-1.5 py-0.5 text-[8px] tracking-[0.08em] text-warn">
                    INCOMING BID
                  </span>
                  <EntityLink
                    kind="player"
                    id={offer.playerId}
                    label={offer.playerName}
                    onNavigate={onNavigate}
                  />
                  <span className="text-faint">from {offer.fromClubName}</span>
                  <span className="tabnum text-gold">{formatMoney(offer.fee)}</span>
                  <span className="text-faint">expires {offer.expiresOn}</span>
                  <button
                    type="button"
                    disabled={savingAction}
                    onClick={() => void runAction(() => commands.respondTransferOffer({ offerId: offer.id, accept: true }))}
                    className="h-[21px] border border-mint/40 bg-mint/10 px-2 text-[8px] tracking-[0.08em] text-mint hover:bg-mint/20 disabled:opacity-40"
                  >
                    ACCEPT
                  </button>
                  <button
                    type="button"
                    disabled={savingAction}
                    onClick={() => void runAction(() => commands.respondTransferOffer({ offerId: offer.id, accept: false }))}
                    className="h-[21px] border border-line px-2 text-[8px] tracking-[0.08em] text-muted hover:text-danger disabled:opacity-40"
                  >
                    REJECT
                  </button>
                </div>
              ))}
            </div>
          ) : null}

          {market.negotiations.length > 0 ? (
            <div className="mt-1.5 space-y-1 border-t border-line-soft pt-1.5">
              {market.negotiations.map((negotiation) => (
                <div key={negotiation.id} className="flex flex-wrap items-center gap-2 text-[10px]">
                  <span className="border border-line bg-ink-850 px-1.5 py-0.5 text-[8px] tracking-[0.08em] text-muted">
                    {negotiation.statusLabel.toUpperCase()}
                  </span>
                  <EntityLink
                    kind="player"
                    id={negotiation.playerId}
                    label={negotiation.playerName}
                    onNavigate={onNavigate}
                  />
                  <span className="text-faint">{negotiation.fromClubName}</span>
                  <span className="tabnum text-gold">{formatMoney(negotiation.fee)}</span>
                  <span className="text-muted">{negotiation.message}</span>
                  {negotiation.status === "countered" ? (
                    <button
                      type="button"
                      disabled={savingAction}
                      onClick={() => void runAction(() => commands.acceptTransferCounter(negotiation.id))}
                      className="h-[21px] border border-gold/45 bg-gold/10 px-2 text-[8px] tracking-[0.08em] text-gold hover:bg-gold/20 disabled:opacity-40"
                    >
                      ACCEPT COUNTER
                    </button>
                  ) : null}
                </div>
              ))}
            </div>
          ) : null}

          {selected ? (
            <div className="mt-1.5 border-t border-line-soft pt-1.5">
              <div className="flex flex-wrap items-center gap-2 text-[10px]">
                <span className="border border-mint/35 bg-mint/10 px-1.5 py-0.5 text-[8px] tracking-[0.08em] text-mint">
                  ACTION
                </span>
                <EntityLink kind="player" id={selected.id} label={selected.name} onNavigate={onNavigate} />
                <span className="text-faint">
                  {selected.clubName} · {selected.positionLabel} · {selected.age} · CA{" "}
                  {selected.scouted ? selected.currentAbility : `${selected.abilityLow}-${selected.abilityHigh}`}
                </span>
                <span className="tabnum text-gold">{formatMoney(selected.value)}</span>
                {selected.scoutStatus !== "known" ? (
                  <button
                    type="button"
                    disabled={savingAction || selected.scoutStatus === "scouting"}
                    onClick={() => void runAction(() => commands.startScouting({ playerId: selected.id }))}
                    className="h-[21px] border border-info/40 bg-info/10 px-2 text-[8px] tracking-[0.08em] text-info hover:bg-info/20 disabled:opacity-40"
                  >
                    {selected.scoutStatus === "scouting"
                      ? `SCOUTING ${selected.scoutingDaysRemaining ?? 0}d`
                      : "SCOUT 3-7 DAYS"}
                  </button>
                ) : null}
                {selected.clubId === userClubId ? (
                  <button
                    type="button"
                    disabled={savingAction}
                    onClick={() =>
                      void runAction(() =>
                        commands.setTransferListed({
                          playerId: selected.id,
                          listed: !selected.transferListed,
                        }),
                      )
                    }
                    className="h-[21px] border border-warn/40 bg-warn/10 px-2 text-[8px] tracking-[0.08em] text-warn hover:bg-warn/20 disabled:opacity-40"
                  >
                    {selected.transferListed ? "REMOVE FROM LIST" : "TRANSFER LIST"}
                  </button>
                ) : (
                  <button
                    type="button"
                    disabled={
                      savingAction ||
                      (selected.clubId !== null && !market.windowOpen) ||
                      selected.currentAbility === 0
                    }
                    onClick={() => setBidOpen((open) => !open)}
                    className="h-[21px] border border-mint/40 bg-mint/10 px-2 text-[8px] tracking-[0.08em] text-mint hover:bg-mint/20 disabled:opacity-40"
                  >
                    {selected.clubId === null ? "SIGN FREE AGENT" : "MAKE A BID"}
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => {
                    setSelected(null);
                    setBidOpen(false);
                  }}
                  className="ml-auto text-[12px] leading-none text-faint hover:text-paper"
                >
                  ×
                </button>
              </div>
              {bidOpen ? (
                <div className="mt-1.5 grid grid-cols-2 gap-1.5 border border-line bg-ink-950 p-2 sm:grid-cols-5">
                  <MarketField label="FEE">
                    <input
                      type="number"
                      min={0}
                      disabled={selected.clubId === null}
                      value={selected.clubId === null ? "0" : bidFee}
                      onChange={(event) => setBidFee(event.target.value)}
                      className="w-full bg-transparent tabnum text-[11px] text-paper outline-none disabled:text-faint"
                    />
                  </MarketField>
                  <MarketField label="WEEKLY WAGE">
                    <input
                      type="number"
                      min={500}
                      value={bidWage}
                      onChange={(event) => setBidWage(event.target.value)}
                      className="w-full bg-transparent tabnum text-[11px] text-paper outline-none"
                    />
                  </MarketField>
                  <MarketField label="CONTRACT YEARS">
                    <input
                      type="number"
                      min={1}
                      max={5}
                      value={bidYears}
                      onChange={(event) => setBidYears(event.target.value)}
                      className="w-full bg-transparent tabnum text-[11px] text-paper outline-none"
                    />
                  </MarketField>
                  <MarketField label="SQUAD ROLE">
                    <select
                      value={bidRole}
                      onChange={(event) => setBidRole(event.target.value)}
                      className="w-full bg-transparent text-[11px] text-paper outline-none"
                    >
                      {ROLE_OPTIONS.map(([value, label]) => (
                        <option key={value} value={value} className="bg-ink-900">
                          {label}
                        </option>
                      ))}
                    </select>
                  </MarketField>
                  <div className="flex items-end">
                    <button
                      type="button"
                      disabled={savingAction}
                      onClick={() =>
                        void runAction(() =>
                          commands.submitTransferBid({
                            playerId: selected.id,
                            fee: selected.clubId === null ? 0 : Number(bidFee) || 0,
                            wage: Number(bidWage) || 0,
                            contractYears: Math.max(1, Math.min(5, Number(bidYears) || 1)),
                            role: bidRole,
                          }),
                        )
                      }
                      className="h-[26px] w-full border border-mint/50 bg-mint/15 px-2 text-[9px] font-semibold tracking-[0.08em] text-mint hover:bg-mint/25 disabled:opacity-40"
                    >
                      SEND BID
                    </button>
                  </div>
                </div>
              ) : null}
            </div>
          ) : null}
          {marketError ? <div className="mt-1 text-[10px] text-danger">{marketError}</div> : null}
        </Panel>
      ) : null}

      <Panel title="SCOUTING FILTERS" bodyClassName="px-2 py-1.5">
        <div className="grid grid-cols-2 gap-x-3 gap-y-1.5 lg:grid-cols-4 xl:grid-cols-6">
          <SearchField label="NAME / CLUB">
            <input
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="e.g. Clarke"
              className="w-full bg-transparent text-[11px] text-paper outline-none placeholder:text-faint"
            />
          </SearchField>
          <SearchField label="POSITION">
            <select
              value={position}
              onChange={(event) => setPosition(event.target.value)}
              className="w-full bg-transparent text-[11px] text-paper outline-none"
            >
              {POSITION_OPTIONS.map(([value, label]) => (
                <option key={value} value={value} className="bg-ink-900">
                  {label}
                </option>
              ))}
            </select>
          </SearchField>
          <SearchField label="AGE RANGE">
            <div className="flex items-center gap-1">
              <input
                value={ageMin}
                onChange={(event) => setAgeMin(event.target.value)}
                type="number"
                min={14}
                max={50}
                className="w-10 bg-transparent tabnum text-[11px] text-paper outline-none"
                aria-label="Minimum age"
              />
              <span className="text-faint">–</span>
              <input
                value={ageMax}
                onChange={(event) => setAgeMax(event.target.value)}
                type="number"
                min={14}
                max={50}
                className="w-10 bg-transparent tabnum text-[11px] text-paper outline-none"
                aria-label="Maximum age"
              />
            </div>
          </SearchField>
          <SearchField label="MAX VALUE (£M)">
            <input
              value={maxValue}
              onChange={(event) => setMaxValue(event.target.value)}
              type="number"
              min={0}
              placeholder="no limit"
              className="w-full bg-transparent tabnum text-[11px] text-paper outline-none placeholder:text-faint"
            />
          </SearchField>
          <SearchField label="MIN CURRENT ABILITY">
            <input
              value={minAbility}
              onChange={(event) => setMinAbility(event.target.value)}
              type="number"
              min={0}
              max={200}
              className="w-full bg-transparent tabnum text-[11px] text-paper outline-none"
            />
          </SearchField>
          <div className="flex items-end gap-3 pb-0.5 text-[9px] tracking-[0.06em] text-faint">
            <Toggle
              label="FREE AGENTS"
              checked={freeAgentsOnly}
              onChange={() => setFreeAgentsOnly((value) => !value)}
            />
            <Toggle
              label="TRANSFER LISTED"
              checked={transferListedOnly}
              onChange={() => setTransferListedOnly((value) => !value)}
            />
            <Toggle
              label="SHORTLIST"
              checked={shortlistOnly}
              onChange={() => setShortlistOnly((value) => !value)}
            />
          </div>
        </div>
        <div className="mt-1.5 grid grid-cols-3 gap-x-3 gap-y-1.5 border-t border-line-soft pt-1.5 sm:grid-cols-5">
          <AttributeFilter label="FINISHING" value={minFinishing} onChange={setMinFinishing} />
          <AttributeFilter label="PASSING" value={minPassing} onChange={setMinPassing} />
          <AttributeFilter label="TACKLING" value={minTackling} onChange={setMinTackling} />
          <AttributeFilter label="PACE" value={minPace} onChange={setMinPace} />
          <AttributeFilter label="GOALKEEPING" value={minGoalkeeping} onChange={setMinGoalkeeping} />
        </div>
      </Panel>

      <Panel
        className="min-h-0 flex-1"
        title={`RESULTS · ${rows.length.toLocaleString("en-GB")}`}
        right={
          <span className="text-[9px] tracking-[0.1em] text-faint">
            {loading ? "LOADING…" : `${rows.length.toLocaleString("en-GB")} of ${(players?.length ?? 0).toLocaleString("en-GB")}`}
          </span>
        }
        bodyClassName="flex min-h-0 flex-col"
      >
        <div
          className="grid shrink-0 border-b border-line bg-ink-850 text-[9px] font-medium tracking-[0.1em] text-faint"
          style={{ gridTemplateColumns: GRID_TEMPLATE }}
        >
          <span className="px-1 py-2 text-center">ID</span>
          <SortCell label="PLAYER" active={sortKey === "name"} direction={direction} onClick={() => onSort("name")} />
          <span className="px-1 py-2 text-center">POS</span>
          <SortCell label="AGE" active={sortKey === "age"} direction={direction} onClick={() => onSort("age")} align="right" />
          <span className="px-2 py-2">CLUB</span>
          <SortCell label="CA" active={sortKey === "ability"} direction={direction} onClick={() => onSort("ability")} align="right" />
          <span className="px-1 py-2 text-right">FIN</span>
          <span className="px-1 py-2 text-right">PAS</span>
          <span className="px-1 py-2 text-right">TAC</span>
          <span className="px-1 py-2 text-right">PAC</span>
          <SortCell label="VALUE" active={sortKey === "value"} direction={direction} onClick={() => onSort("value")} align="right" />
          <SortCell label="RAT" active={sortKey === "rating"} direction={direction} onClick={() => onSort("rating")} align="right" />
          <span className="px-1 py-2 text-center">★</span>
          <span className="px-1 py-2 text-center">ACT</span>
        </div>

        <div ref={scrollRef} className="min-h-0 flex-1 overflow-auto">
          {loading ? (
            <LoadingBlock label="INDEXING 10,000 PLAYERS" />
          ) : !players ? (
            <EmptyState title="NO SCOUTING DATA" body="The player index is loading." />
          ) : rows.length === 0 ? (
            <EmptyState title="NO PLAYERS MATCH" body="Loosen an attribute minimum or widen the age range." />
          ) : (
            <div
              className="relative min-w-[760px]"
              style={{ height: `${virtualizer.getTotalSize()}px` }}
            >
              {virtualRows.map((virtualRow) => {
                const player = rows[virtualRow.index];
                if (!player) return null;
                const shortlisted = shortlist.has(player.id);
                return (
                  <div
                    key={player.id}
                    className={cn(
                      "absolute left-0 top-0 grid w-full cursor-pointer items-center border-b border-line-soft/60 text-[11px] hover:bg-mint/[0.045]",
                      virtualRow.index % 2 === 1 && "bg-ink-925/40",
                    )}
                    style={{
                      gridTemplateColumns: GRID_TEMPLATE,
                      height: `${virtualRow.size}px`,
                      transform: `translateY(${virtualRow.start}px)`,
                    }}
                    onClick={() => onNavigate({ kind: "player", playerId: player.id })}
                  >
                    <span className="px-1 text-center text-[9px] tabnum text-faint">{player.id}</span>
                    <span className="min-w-0 px-2">
                      <EntityLink
                        kind="player"
                        id={player.id}
                        label={player.name}
                        onNavigate={onNavigate}
                        className="block truncate"
                      />
                    </span>
                    <span className="text-center">
                      <PositionBadge
                        code={player.position}
                        group={player.positionGroup}
                        className="h-[17px] min-w-[27px] text-[8px]"
                      />
                    </span>
                    <span className="px-1 text-right tabnum text-muted">{player.age}</span>
                    <span className="min-w-0 px-2">
                      {player.clubId ? (
                        <EntityLink
                          kind="club"
                          id={player.clubId}
                          label={player.clubName}
                          onNavigate={onNavigate}
                          className="block truncate text-muted"
                        />
                      ) : (
                        <span className="text-faint">Free agent</span>
                      )}
                    </span>
                    <span className="px-1 text-right tabnum text-paper">
                      {player.scouted ? player.currentAbility : `${player.abilityLow}-${player.abilityHigh}`}
                    </span>
                    <span className="px-1 text-right tabnum text-muted">
                      {player.scouted ? player.attributes.finishing : `${player.attributesLow.finishing}-${player.attributesHigh.finishing}`}
                    </span>
                    <span className="px-1 text-right tabnum text-muted">
                      {player.scouted ? player.attributes.passing : `${player.attributesLow.passing}-${player.attributesHigh.passing}`}
                    </span>
                    <span className="px-1 text-right tabnum text-muted">
                      {player.scouted ? player.attributes.tackling : `${player.attributesLow.tackling}-${player.attributesHigh.tackling}`}
                    </span>
                    <span className="px-1 text-right tabnum text-muted">
                      {player.scouted ? player.attributes.pace : `${player.attributesLow.pace}-${player.attributesHigh.pace}`}
                    </span>
                    <span className="px-2 text-right tabnum text-gold">{formatCompactMoney(player.value)}</span>
                    <span className="px-2 text-right tabnum text-muted">
                      {player.averageRating && player.averageRating > 0 ? player.averageRating.toFixed(1) : "—"}
                    </span>
                    <span className="text-center">
                      <button
                        type="button"
                        onClick={(event) => {
                          event.stopPropagation();
                          onToggleShortlist(player.id);
                        }}
                        className={cn(
                          "h-[18px] w-[20px] border text-[10px]",
                          shortlisted
                            ? "border-gold/50 bg-gold/15 text-gold"
                            : "border-line bg-ink-850 text-faint hover:border-gold/40 hover:text-gold",
                        )}
                        title={shortlisted ? "Remove from shortlist" : "Add to shortlist"}
                      >
                        {shortlisted ? "★" : "☆"}
                      </button>
                    </span>
                    <span className="text-center">
                      <button
                        type="button"
                        onClick={(event) => {
                          event.stopPropagation();
                          openPlayer(player);
                        }}
                        className="h-[18px] w-[38px] border border-line bg-ink-850 text-[8px] tracking-[0.06em] text-muted hover:border-mint/40 hover:text-mint"
                        title="Open transfer actions"
                      >
                        {player.transferListed ? "LISTED" : "ACT"}
                      </button>
                    </span>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        <div className="flex shrink-0 items-center justify-between border-t border-line-soft px-2 py-1 text-[9px] text-faint">
          <span>
            {players
              ? `${players.filter((player) => player.clubId === null).length.toLocaleString("en-GB")} free agents in pool`
              : "—"}
          </span>
          <span>
            {formatMoney(rows[0]?.value ?? 0)} top value shown · {virtualizer.getVirtualItems().length} rows in DOM
          </span>
        </div>
      </Panel>
    </div>
  );
}

function MarketField({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="flex min-w-0 flex-col gap-0.5 border border-line bg-ink-900 px-1.5 py-1 focus-within:border-mint/45">
      <span className="text-[8px] tracking-[0.1em] text-faint">{label}</span>
      {children}
    </label>
  );
}

function SearchField({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="flex min-w-0 flex-col gap-0.5 border border-line bg-ink-950 px-2 py-1 focus-within:border-mint/45">
      <span className="text-[8px] tracking-[0.12em] text-faint">{label}</span>
      {children}
    </label>
  );
}

function AttributeFilter({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <label className="flex items-center justify-between gap-2 border border-line bg-ink-950 px-2 py-1 text-[8px] tracking-[0.1em] text-faint focus-within:border-mint/45">
      <span className="truncate">MIN {label}</span>
      <input
        value={value}
        onChange={(event) => onChange(event.target.value)}
        type="number"
        min={0}
        max={20}
        className="w-9 bg-transparent text-right tabnum text-[10px] text-paper outline-none"
      />
    </label>
  );
}

function Toggle({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onChange}
      className={cn(
        "inline-flex h-[22px] items-center gap-1 border px-1.5 text-[8px] tracking-[0.08em]",
        checked ? "border-mint/45 bg-mint/10 text-mint" : "border-line bg-ink-950 text-faint hover:text-muted",
      )}
    >
      <span className={cn("h-1.5 w-1.5", checked ? "bg-mint" : "bg-line")} />
      {label}
    </button>
  );
}

function SortCell({
  label,
  active,
  direction,
  onClick,
  align = "left",
}: {
  label: string;
  active: boolean;
  direction: SortDirection;
  onClick: () => void;
  align?: "left" | "right";
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cn(
        "px-1 py-2 text-[9px] font-medium tracking-[0.1em] hover:text-mint",
        align === "right" ? "text-right" : "text-left",
        active ? "text-mint" : "text-faint",
      )}
    >
      {label} {active ? (direction === "asc" ? "▲" : "▼") : "·"}
    </button>
  );
}
