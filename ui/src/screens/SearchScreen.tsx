import { useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";

import { commands } from "../bindings";
import { IdentityFitBadge } from "../components/identity";
import {
  AlertIcon,
  CheckIcon,
  CloseIcon,
  SearchIcon,
  StarIcon,
  TransferIcon,
} from "../components/icons";
import {
  Badge,
  EmptyState,
  EntityLink,
  ErrorBlock,
  LinkifiedText,
  LoadingBlock,
  Panel,
  PositionBadge,
  SectionLabel,
  type Navigate,
} from "../components/ui";
import { attributeClass, cn, formatCompactMoney, formatMoney } from "../lib/format";
import type { DeadlineDay, PlayerSummary, TransferMarket } from "../lib/models";
import { ScoutingTab } from "./ScoutingTab";

type Tab = "search" | "shortlist" | "centre" | "scouting";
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
  "minmax(150px, 1.3fr) 42px 42px minmax(110px, 0.9fr) 58px 88px 72px 66px 66px 66px 66px 72px 48px 66px";

type ContractExpiryFilter = "any" | "within_6_months" | "within_1_year";
type ScoutStatusFilter = "all" | "scouted" | "unscouted";

export function SearchScreen({
  players,
  loading,
  error,
  shortlist,
  market,
  onToggleShortlist,
  onNavigate,
  onRetry,
  userClubId,
  initialTab,
  initialPosition,
  initialFitsIdentity,
  onChanged,
  onMarketChanged,
}: {
  players: PlayerSummary[] | null;
  loading: boolean;
  error: string | null;
  shortlist: Set<number>;
  market: TransferMarket | null;
  onToggleShortlist: (playerId: number) => void;
  onNavigate: Navigate;
  onRetry: () => void;
  userClubId: number;
  initialTab?: Tab;
  initialPosition?: string;
  initialFitsIdentity?: boolean;
  onChanged: () => void;
  onMarketChanged: (market: TransferMarket) => void;
}) {
  const tab = initialTab ?? "search";
  const [query, setQuery] = useState("");
  const [position, setPosition] = useState(initialPosition ?? "");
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
  const [transferListedOnly, setTransferListedOnly] = useState(false);
  const [excludeOwnClub, setExcludeOwnClub] = useState(true);
  const [fitsIdentityOnly, setFitsIdentityOnly] = useState(initialFitsIdentity ?? false);
  const [realisticOnly, setRealisticOnly] = useState(true);
  const [attributesOpen, setAttributesOpen] = useState(false);
  const [nationId, setNationId] = useState("");
  const [leagueId, setLeagueId] = useState("");
  const [contractExpiry, setContractExpiry] = useState<ContractExpiryFilter>("any");
  const [scoutStatus, setScoutStatus] = useState<ScoutStatusFilter>("all");
  const [sortKey, setSortKey] = useState<SortKey>("ability");
  const [direction, setDirection] = useState<SortDirection>("desc");
  const [actionBusy, setActionBusy] = useState<string | null>(null);
  const [marketError, setMarketError] = useState<string | null>(null);
  const [scoutError, setScoutError] = useState<string | null>(null);
  const [wishlistBusy, setWishlistBusy] = useState(false);
  const [wishlistError, setWishlistError] = useState<string | null>(null);
  const acknowledgedWishlistRef = useRef(false);

  useEffect(() => {
    if (initialPosition !== undefined) setPosition(initialPosition);
    if (initialFitsIdentity !== undefined) setFitsIdentityOnly(initialFitsIdentity);
  }, [initialPosition, initialFitsIdentity]);

  const refreshMarket = () => {
    void commands
      .getTransferMarket()
      .then((next) => {
        onMarketChanged(next);
        setMarketError(null);
      })
      .catch((cause: unknown) =>
        setMarketError(cause instanceof Error ? cause.message : String(cause)),
      );
  };

  useEffect(() => {
    refreshMarket();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const runAction = async (name: string, action: () => Promise<TransferMarket>) => {
    setActionBusy(name);
    setMarketError(null);
    setScoutError(null);
    try {
      const next = await action();
      onMarketChanged(next);
      onChanged();
    } catch (cause) {
      setScoutError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setActionBusy(null);
    }
  };

  const startScouting = (player: PlayerSummary) =>
    runAction(`scout-${player.id}`, () => commands.startScouting({ playerId: player.id }));

  useEffect(() => {
    if (tab !== "search" || !market) return;
    if (!market.wishlistBriefs.some((brief) => brief.newMatchIds.length > 0)) return;
    if (acknowledgedWishlistRef.current) return;
    acknowledgedWishlistRef.current = true;
    void commands
      .acknowledgeWishlistMatches()
      .then((next) => {
        onMarketChanged(next);
        onChanged();
      })
      .catch(() => undefined)
      .finally(() => {
        acknowledgedWishlistRef.current = false;
      });
  }, [tab, market, onChanged, onMarketChanged]);

  const optionalAttribute = (value: string): number | null => {
    const parsed = Number(value);
    return Number.isFinite(parsed) && parsed > 0 ? Math.round(parsed) : null;
  };

  const pinWishlistBrief = async () => {
    if (wishlistBusy || !market) return;
    if (market.wishlistBriefs.length >= 3) {
      setWishlistError("Up to three wishlist briefs can be active.");
      return;
    }
    setWishlistBusy(true);
    setWishlistError(null);
    const groupCodes = ["GK", "DEF", "MID", "ATT"];
    const positionGroup = groupCodes.includes(position) ? position : null;
    const positionCode = position && !positionGroup ? position : null;
    const parsedAgeMax = Number(ageMax);
    const maxAge =
      Number.isFinite(parsedAgeMax) && parsedAgeMax > 0 && parsedAgeMax < 50
        ? Math.round(parsedAgeMax)
        : null;
    const parsedMaxValue = maxValue.trim() === "" ? null : Number(maxValue) * 1_000_000;
    const maxValueCap =
      parsedMaxValue !== null && Number.isFinite(parsedMaxValue)
        ? Math.round(parsedMaxValue)
        : null;
    try {
      const next = await commands.createWishlistBrief({
        label: null,
        position: positionCode,
        positionGroup,
        maxAge,
        minPace: optionalAttribute(minPace),
        minPassing: optionalAttribute(minPassing),
        minFinishing: optionalAttribute(minFinishing),
        minTackling: optionalAttribute(minTackling),
        minGoalkeeping: optionalAttribute(minGoalkeeping),
        maxValue: maxValueCap,
        realisticOnly,
      });
      onMarketChanged(next);
      onChanged();
    } catch (cause) {
      setWishlistError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setWishlistBusy(false);
    }
  };

  const deleteWishlistBrief = async (briefId: number) => {
    if (wishlistBusy) return;
    setWishlistBusy(true);
    setWishlistError(null);
    try {
      const next = await commands.deleteWishlistBrief(briefId);
      onMarketChanged(next);
      onChanged();
    } catch (cause) {
      setWishlistError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setWishlistBusy(false);
    }
  };

  const rows = useMemo(() => {
    if (!players) return [];
    const needle = query.trim().toLowerCase();
    const minAge = Number(ageMin) || 0;
    const maxAge = Number(ageMax) || 99;
    const valueCap =
      maxValue.trim() === "" ? Number.POSITIVE_INFINITY : Number(maxValue) * 1_000_000;
    const abilityFloor = Number(minAbility) || 0;
    const finishingFloor = Number(minFinishing) || 0;
    const passingFloor = Number(minPassing) || 0;
    const tacklingFloor = Number(minTackling) || 0;
    const paceFloor = Number(minPace) || 0;
    const goalkeepingFloor = Number(minGoalkeeping) || 0;

    const filtered = players.filter((player) => {
      const known = player.scouted ? player.attributes : player.attributesLow;
      if (player.age < minAge || player.age > maxAge) return false;
      if (player.value > valueCap) return false;
      if (player.currentAbility < abilityFloor) return false;
      if (known.finishing < finishingFloor) return false;
      if (known.passing < passingFloor) return false;
      if (known.tackling < tacklingFloor) return false;
      if (known.pace < paceFloor) return false;
      if (known.goalkeeping < goalkeepingFloor) return false;
      if (excludeOwnClub && player.clubId === userClubId) return false;
      if (freeAgentsOnly && player.clubId !== null) return false;
      if (shortlistOnly && !shortlist.has(player.id)) return false;
      if (transferListedOnly && !player.transferListed) return false;
      if (fitsIdentityOnly && player.identityFit.tier === "neutral") return false;
      if (realisticOnly && player.interestTier !== "keen" && player.interestTier !== "open") {
        return false;
      }
      if (
        contractExpiry === "within_6_months" &&
        player.contractExpiry !== "free_agent" &&
        player.contractExpiry !== "within_6_months"
      ) {
        return false;
      }
      if (contractExpiry === "within_1_year" && player.contractExpiry === "beyond") {
        return false;
      }
      if (nationId && player.nationId !== Number(nationId)) return false;
      if (leagueId && player.leagueId !== Number(leagueId)) return false;
      if (
        scoutStatus === "scouted" &&
        player.scoutStatus !== "known" &&
        player.scoutStatus !== "scouted"
      ) {
        return false;
      }
      if (
        scoutStatus === "unscouted" &&
        (player.scoutStatus === "known" || player.scoutStatus === "scouted")
      ) {
        return false;
      }
      if (tab === "shortlist" && !shortlist.has(player.id)) return false;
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
      if (fitsIdentityOnly) {
        const fitRank = (tier: PlayerSummary["identityFit"]["tier"]) =>
          tier === "strong_fit" ? 0 : tier === "good_fit" ? 1 : 2;
        const fitComparison = fitRank(first.identityFit.tier) - fitRank(second.identityFit.tier);
        if (fitComparison !== 0) return fitComparison;
      }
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
    excludeOwnClub,
    freeAgentsOnly,
    shortlistOnly,
    transferListedOnly,
    fitsIdentityOnly,
    realisticOnly,
    nationId,
    leagueId,
    contractExpiry,
    scoutStatus,
    shortlist,
    tab,
    sortKey,
    direction,
  ]);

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
    setTransferListedOnly(false);
    setExcludeOwnClub(true);
    setFitsIdentityOnly(false);
    setRealisticOnly(true);
    setNationId("");
    setLeagueId("");
    setContractExpiry("any");
    setScoutStatus("all");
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
    excludeOwnClub,
    fitsIdentityOnly,
    realisticOnly,
    nationId !== "",
    leagueId !== "",
    contractExpiry !== "any",
    scoutStatus !== "all",
  ].filter(Boolean).length;

  const activeAttributeFilters = [
    minFinishing,
    minPassing,
    minTackling,
    minPace,
    minGoalkeeping,
  ].filter((value) => Number(value) > 0).length;

  const userListedPlayers = useMemo(
    () =>
      (players ?? []).filter(
        (player) => player.clubId === userClubId && market?.userListed.includes(player.id),
      ),
    [players, userClubId, market?.userListed],
  );

  const scopedLeagues = useMemo(() => {
    const leagues = market?.scoutingLeagues ?? [];
    if (!nationId) return leagues;
    return leagues.filter((league) => league.nationId === Number(nationId));
  }, [market?.scoutingLeagues, nationId]);

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <SectionLabel>Transfers</SectionLabel>
          <h1 className="mt-0.5 text-[22px] font-semibold tracking-[-0.02em] text-paper">
            {tab === "search"
              ? "Player search"
              : tab === "shortlist"
                ? "Shortlist"
                : tab === "scouting"
                  ? "Scouting"
                  : "Transfer centre"}
          </h1>
          <p className="mt-1 text-[13px] text-muted">
            {market ? (
              <>
                {market.windowOpen ? (
                  <span className="text-emerald-300">Window open</span>
                ) : (
                  <span className="text-amber-300">Window closed</span>
                )}
                {" · "}Balance <span className="tabnum text-paper">{formatMoney(market.balance)}</span>
                {" · "}Wages <span className="tabnum text-paper">{formatMoney(market.weeklyWageSpend)}</span>
                <span className="text-faint"> / {formatMoney(market.wageBudget)}</span>
              </>
            ) : (
              "Loading market…"
            )}
          </p>
        </div>
      </div>

      {tab === "centre" ? (
        <TransferCentre
          market={market}
          error={scoutError ?? marketError}
          busy={actionBusy !== null}
          onNavigate={onNavigate}
          onAction={runAction}
          onRefresh={refreshMarket}
          userListedPlayers={userListedPlayers}
        />
      ) : tab === "scouting" ? (
        <ScoutingTab
          market={market}
          busy={actionBusy}
          error={scoutError ?? marketError}
          shortlist={shortlist}
          onNavigate={onNavigate}
          onToggleShortlist={onToggleShortlist}
          onAction={runAction}
        />
      ) : (
        <>
          {error ? (
            <div className="flex flex-wrap items-center gap-2">
              <div className="min-w-0 flex-1">
                <ErrorBlock message={error} />
              </div>
              <button
                type="button"
                onClick={onRetry}
                className="h-8 rounded-md border border-steel-400/40 bg-steel-400/12 px-3 text-[13px] text-steel-200 hover:bg-steel-400/20"
              >
                Retry index
              </button>
            </div>
          ) : null}
          {scoutError ? <ErrorBlock message={scoutError} /> : null}

          <Panel
            title="Filters"
            right={
              <span className="text-[13px] text-faint">
                {activeFilters > 0 ? `${activeFilters} active` : "No active filters"}
              </span>
            }
            bodyClassName="p-2.5"
          >
            <div className="grid grid-cols-2 gap-2 md:grid-cols-3 lg:grid-cols-4 xl:grid-cols-6">
              <SearchField label="Name / club">
                <input
                  value={query}
                  onChange={(event) => setQuery(event.target.value)}
                  placeholder="e.g. Clarke"
                  className="w-full bg-transparent text-[13px] text-paper outline-none placeholder:text-faint"
                />
              </SearchField>
              <SearchField label="Position">
                <select
                  value={position}
                  onChange={(event) => setPosition(event.target.value)}
                  className="w-full bg-transparent text-[13px] text-paper outline-none"
                >
                  {POSITION_OPTIONS.map(([value, label]) => (
                    <option key={value} value={value} className="bg-ink-900">
                      {label}
                    </option>
                  ))}
                </select>
              </SearchField>
              <SearchField label="Nation">
                <select
                  value={nationId}
                  onChange={(event) => {
                    const next = event.target.value;
                    setNationId(next);
                    if (next) {
                      const current = (market?.scoutingLeagues ?? []).find(
                        (league) => league.id === Number(leagueId),
                      );
                      if (current && current.nationId !== Number(next)) setLeagueId("");
                    }
                  }}
                  className="w-full bg-transparent text-[13px] text-paper outline-none"
                  aria-label="Filter by nation"
                >
                  <option value="" className="bg-ink-900">
                    All nations
                  </option>
                  {(market?.scoutingNations ?? []).map((nation) => (
                    <option key={nation.id} value={nation.id} className="bg-ink-900">
                      {nation.name}
                    </option>
                  ))}
                </select>
              </SearchField>
              <SearchField label="League">
                <select
                  value={leagueId}
                  onChange={(event) => setLeagueId(event.target.value)}
                  className="w-full bg-transparent text-[13px] text-paper outline-none"
                  aria-label="Filter by league"
                >
                  <option value="" className="bg-ink-900">
                    All leagues
                  </option>
                  {scopedLeagues.map((league) => (
                    <option key={league.id} value={league.id} className="bg-ink-900">
                      {league.name} · Tier {league.tier}
                    </option>
                  ))}
                </select>
              </SearchField>
              <SearchField label="Age range">
                <div className="flex items-center gap-1">
                  <input
                    value={ageMin}
                    onChange={(event) => setAgeMin(event.target.value)}
                    type="number"
                    min={14}
                    max={50}
                    className="w-9 bg-transparent tabnum text-[13px] text-paper outline-none"
                    aria-label="Minimum age"
                  />
                  <span className="text-faint">–</span>
                  <input
                    value={ageMax}
                    onChange={(event) => setAgeMax(event.target.value)}
                    type="number"
                    min={14}
                    max={50}
                    className="w-9 bg-transparent tabnum text-[13px] text-paper outline-none"
                    aria-label="Maximum age"
                  />
                </div>
              </SearchField>
              <SearchField label="Max value (£M)">
                <input
                  value={maxValue}
                  onChange={(event) => setMaxValue(event.target.value)}
                  type="number"
                  min={0}
                  placeholder="No limit"
                  className="w-full bg-transparent tabnum text-[13px] text-paper outline-none placeholder:text-faint"
                />
              </SearchField>
              <SearchField label="Min current ability">
                <input
                  value={minAbility}
                  onChange={(event) => setMinAbility(event.target.value)}
                  type="number"
                  min={0}
                  max={200}
                  className="w-full bg-transparent tabnum text-[13px] text-paper outline-none"
                />
              </SearchField>
              <SearchField label="Contract expiry">
                <select
                  value={contractExpiry}
                  onChange={(event) => setContractExpiry(event.target.value as ContractExpiryFilter)}
                  className="w-full bg-transparent text-[13px] text-paper outline-none"
                  aria-label="Filter by contract expiry"
                >
                  <option value="any" className="bg-ink-900">
                    Any
                  </option>
                  <option value="within_6_months" className="bg-ink-900">
                    ≤ 6m
                  </option>
                  <option value="within_1_year" className="bg-ink-900">
                    ≤ 1y
                  </option>
                </select>
              </SearchField>
              <SearchField label="Scout status">
                <select
                  value={scoutStatus}
                  onChange={(event) => setScoutStatus(event.target.value as ScoutStatusFilter)}
                  className="w-full bg-transparent text-[13px] text-paper outline-none"
                  aria-label="Filter by scout status"
                >
                  <option value="all" className="bg-ink-900">
                    All
                  </option>
                  <option value="scouted" className="bg-ink-900">
                    Scouted
                  </option>
                  <option value="unscouted" className="bg-ink-900">
                    Unscouted
                  </option>
                </select>
              </SearchField>
              <div className="col-span-2 flex flex-wrap items-end gap-2 pb-0.5 md:col-span-3 lg:col-span-4 xl:col-span-6">
                <Toggle
                  label="Free agents"
                  checked={freeAgentsOnly}
                  onChange={() => setFreeAgentsOnly((value) => !value)}
                />
                <Toggle
                  label="Listed"
                  checked={transferListedOnly}
                  onChange={() => setTransferListedOnly((value) => !value)}
                />
                <Toggle
                  label="Shortlist"
                  checked={shortlistOnly}
                  onChange={() => setShortlistOnly((value) => !value)}
                />
                <Toggle
                  label="Exclude my club"
                  title="Hide players already at your club from search results"
                  checked={excludeOwnClub}
                  onChange={() => setExcludeOwnClub((value) => !value)}
                  prominent
                />
                <Toggle
                  label="Fits Club Identity"
                  checked={fitsIdentityOnly}
                  onChange={() => setFitsIdentityOnly((value) => !value)}
                />
                <Toggle
                  label="Realistic"
                  title="Show achievable Keen and Open targets first"
                  checked={realisticOnly}
                  onChange={() => setRealisticOnly((value) => !value)}
                  prominent
                />
              </div>
            </div>
            <div className="mt-2 flex flex-wrap items-center justify-between gap-2 border-t border-line pt-2">
              <button
                type="button"
                onClick={() => setAttributesOpen((value) => !value)}
                aria-expanded={attributesOpen}
                className={cn(
                  "inline-flex h-7 items-center gap-1.5 rounded-md border px-2.5 text-[13px] font-medium transition-colors",
                  attributesOpen
                    ? "border-steel-400/45 bg-steel-400/12 text-steel-100"
                    : "border-line bg-ink-850 text-muted hover:bg-ink-800 hover:text-paper",
                )}
              >
                {`Attributes ${attributesOpen ? "▴" : "▾"}`}
                {activeAttributeFilters > 0 ? (
                  <span className="inline-flex h-[18px] min-w-[18px] items-center justify-center rounded-full bg-steel-400/20 px-1 text-[11px] font-semibold tabnum text-steel-100">
                    {activeAttributeFilters}
                  </span>
                ) : null}
              </button>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  disabled={!market || wishlistBusy || (market?.wishlistBriefs.length ?? 0) >= 3}
                  title={
                    (market?.wishlistBriefs.length ?? 0) >= 3
                      ? "Up to three wishlist briefs can be active"
                      : "Pin these search filters as a wishlist brief"
                  }
                  onClick={() => void pinWishlistBrief()}
                  className="h-7 rounded-md border border-steel-400/40 bg-steel-400/12 px-2.5 text-[13px] font-medium text-steel-200 hover:bg-steel-400/20 disabled:opacity-40"
                >
                  {wishlistBusy ? "Pinning…" : "Pin as Wishlist Brief"}
                </button>
                <button
                  type="button"
                  onClick={reset}
                  className="h-7 rounded-md border border-line bg-ink-850 px-2.5 text-[13px] text-muted hover:bg-ink-800 hover:text-paper"
                >
                  Reset filters
                </button>
              </div>
            </div>
            {attributesOpen ? (
              <div className="mt-2 grid grid-cols-3 gap-2 sm:grid-cols-5">
                <AttributeFilter label="Finishing" value={minFinishing} onChange={setMinFinishing} />
                <AttributeFilter label="Passing" value={minPassing} onChange={setMinPassing} />
                <AttributeFilter label="Tackling" value={minTackling} onChange={setMinTackling} />
                <AttributeFilter label="Pace" value={minPace} onChange={setMinPace} />
                <AttributeFilter label="Goalkeeping" value={minGoalkeeping} onChange={setMinGoalkeeping} />
              </div>
            ) : null}
          </Panel>

          {wishlistError ? <ErrorBlock message={wishlistError} /> : null}
          {(market?.wishlistBriefs ?? []).length > 0 ? (
            <div className="flex flex-wrap items-center gap-1.5 rounded-md border border-line bg-ink-900/55 px-2.5 py-1.5">
              <span className="mr-1 text-[11px] font-semibold uppercase tracking-[0.12em] text-faint">
                Wishlist Briefs
              </span>
              {(market?.wishlistBriefs ?? []).map((brief) => (
                <span
                  key={brief.id}
                  className="inline-flex h-[24px] max-w-full items-center gap-1 rounded-full border border-amber-400/25 bg-amber-400/[0.06] pl-2 pr-1 text-[12px] text-amber-100"
                >
                  <span className="truncate" title={brief.label}>
                    {brief.label}
                  </span>
                  <span className="shrink-0 text-[11px] text-faint">
                    · {brief.matchedPlayerIds.length} matched
                  </span>
                  {brief.newMatchIds.length > 0 ? (
                    <span className="shrink-0 rounded-full bg-amber-400/20 px-1 text-[10px] font-semibold text-amber-200">
                      {brief.newMatchIds.length} new
                    </span>
                  ) : null}
                  <button
                    type="button"
                    disabled={wishlistBusy}
                    onClick={() => void deleteWishlistBrief(brief.id)}
                    aria-label={`Delete wishlist brief ${brief.label}`}
                    title="Delete wishlist brief"
                    className="ml-0.5 inline-flex h-4 w-4 items-center justify-center rounded-full opacity-60 hover:bg-white/10 hover:opacity-100 disabled:opacity-30"
                  >
                    <CloseIcon size={10} />
                  </button>
                </span>
              ))}
            </div>
          ) : null}

          <PlayerTable
            rows={rows}
            loading={loading}
            players={players}
            shortlist={shortlist}
            userClubId={userClubId}
            tab={tab}
            sortKey={sortKey}
            direction={direction}
            busy={actionBusy}
            onSort={onSort}
            onNavigate={onNavigate}
            onToggleShortlist={onToggleShortlist}
            onScout={startScouting}
          />
        </>
      )}
    </div>
  );
}

function PlayerTable({
  rows,
  loading,
  players,
  shortlist,
  userClubId,
  tab,
  sortKey,
  direction,
  busy,
  onSort,
  onNavigate,
  onToggleShortlist,
  onScout,
}: {
  rows: PlayerSummary[];
  loading: boolean;
  players: PlayerSummary[] | null;
  shortlist: Set<number>;
  userClubId: number;
  tab: Tab;
  sortKey: SortKey;
  direction: SortDirection;
  busy: string | null;
  onSort: (key: SortKey) => void;
  onNavigate: Navigate;
  onToggleShortlist: (playerId: number) => void;
  onScout: (player: PlayerSummary) => void;
}) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => 36,
    overscan: 14,
  });

  useEffect(() => {
    scrollRef.current?.scrollTo({ top: 0 });
    virtualizer.scrollToOffset(0);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab]);

  return (
    <Panel
      className="min-h-0 flex-1"
      title={tab === "shortlist" ? "Shortlisted players" : "Results"}
      right={
        <span className="text-[13px] tabnum text-faint">
          {loading
            ? "Loading…"
            : `${rows.length.toLocaleString("en-GB")} of ${(players?.length ?? 0).toLocaleString("en-GB")}`}
        </span>
      }
      bodyClassName="flex min-h-0 flex-col"
    >
      <div ref={scrollRef} className="min-h-0 flex-1 overflow-auto">
        <div
          className="sticky top-0 z-10 grid min-w-[1060px] border-b border-line bg-ink-850 text-[12px] font-medium uppercase tracking-[0.1em] text-faint"
          style={{ gridTemplateColumns: GRID_TEMPLATE }}
        >
          <SortCell label="Player" active={sortKey === "name"} direction={direction} onClick={() => onSort("name")} />
          <span className="px-1 py-2 text-center">Pos</span>
          <SortCell label="Age" active={sortKey === "age"} direction={direction} onClick={() => onSort("age")} align="right" />
          <span className="px-2 py-2">Club</span>
          <span className="px-1 py-2 text-center">Fit</span>
          <span className="px-1 py-2 text-center">INTEREST</span>
          <SortCell label="CA" active={sortKey === "ability"} direction={direction} onClick={() => onSort("ability")} align="right" />
          <span className="px-1.5 py-2 text-right">Fin</span>
          <span className="px-1.5 py-2 text-right">Pas</span>
          <span className="px-1.5 py-2 text-right">Tac</span>
          <span className="px-1.5 py-2 text-right">Pac</span>
          <SortCell label="Value" active={sortKey === "value"} direction={direction} onClick={() => onSort("value")} align="right" />
          <SortCell label="Rat" active={sortKey === "rating"} direction={direction} onClick={() => onSort("rating")} align="right" />
          <span className="px-1 py-2 text-center">Actions</span>
        </div>
        {loading ? (
          <LoadingBlock label="Loading players" />
        ) : !players ? (
          <EmptyState title="No scouting data" body="The player index is loading." />
        ) : rows.length === 0 ? (
          <EmptyState
            title={tab === "shortlist" ? "No shortlisted players" : "No players match"}
            body={
              tab === "shortlist"
                ? "Add players from the search table to build a shortlist."
                : "Loosen an attribute minimum or widen the age range."
            }
          />
        ) : (
          <div className="relative min-w-[1060px]" style={{ height: `${virtualizer.getTotalSize()}px` }}>
            {virtualizer.getVirtualItems().map((virtualRow) => {
              const player = rows[virtualRow.index];
              if (!player) return null;
              const shortlisted = shortlist.has(player.id);
              const canScout = !player.scouted && player.scoutStatus !== "in_progress";
              const scoutingId = `scout-${player.id}`;
              const scouting = player.scoutStatus === "in_progress";
              return (
                <div
                  key={player.id}
                  className={cn(
                    "group absolute left-0 top-0 grid w-full cursor-pointer items-center border-b border-line/60 text-[13px] transition-colors hover:bg-ink-800/60",
                    virtualRow.index % 2 === 1 && "bg-ink-925/30",
                    scouting && "shadow-[inset_2px_0_0_0_rgba(56,189,248,0.4)]",
                  )}
                  style={{
                    gridTemplateColumns: GRID_TEMPLATE,
                    height: `${virtualRow.size}px`,
                    transform: `translateY(${virtualRow.start}px)`,
                  }}
                  onClick={() => onNavigate({ kind: "player", playerId: player.id })}
                >
                  <span className="flex min-w-0 flex-col justify-center gap-0.5 px-2">
                    <span className="flex min-w-0 items-center gap-1.5">
                      {scouting ? (
                        <span
                          className="inline-block h-1.5 w-1.5 shrink-0 animate-pulse rounded-full bg-sky-400"
                          title={`Scouting · ${player.scoutingDaysRemaining ?? 0}d remaining`}
                        />
                      ) : null}
                      <EntityLink
                        kind="player"
                        id={player.id}
                        label={player.name}
                        onNavigate={onNavigate}
                        className="block min-w-0 truncate text-paper"
                      />
                    </span>
                    {player.loanInfo || player.pendingTransfer || player.releaseClause !== null ? (
                      <span className="flex min-w-0 items-center gap-1 truncate text-[10px] leading-none">
                        {player.loanInfo ? (
                          <span
                            title={
                              player.loanInfo.parentClubId === userClubId
                                ? `Loaned Out (to ${player.loanInfo.borrowingClubName})`
                                : `On Loan (from ${player.loanInfo.parentClubName})`
                            }
                            className="shrink-0 rounded border border-sky-400/30 bg-sky-400/10 px-1 py-0.5 font-semibold text-sky-300"
                          >
                            {player.loanInfo.parentClubId === userClubId
                              ? `Loaned Out (to ${player.loanInfo.borrowingClubName})`
                              : `On Loan (from ${player.loanInfo.parentClubName})`}
                          </span>
                        ) : null}
                        {player.pendingTransfer ? (
                          <span
                            title={`Joining ${player.pendingTransfer.toClubName} (Pre-Contract)`}
                            className="shrink-0 rounded border border-amber-400/30 bg-amber-400/10 px-1 py-0.5 font-semibold text-amber-300"
                          >
                            Joining {player.pendingTransfer.toClubName} (Pre-Contract)
                          </span>
                        ) : null}
                        {player.releaseClause !== null ? (
                          <span
                            title={`Release Clause ${formatMoney(player.releaseClause)}`}
                            className="shrink-0 rounded border border-emerald-400/30 bg-emerald-400/10 px-1 py-0.5 font-semibold text-emerald-300"
                          >
                            RC {formatCompactMoney(player.releaseClause)}
                          </span>
                        ) : null}
                      </span>
                    ) : null}
                  </span>
                  <span className="text-center">
                    <PositionBadge
                      code={player.position}
                      group={player.positionGroup}
                      className="h-[21px] min-w-[28px] px-1 text-[12px]"
                    />
                  </span>
                  <span className="whitespace-nowrap px-1 text-right tabnum text-muted">{player.age}</span>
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
                  <span className="flex justify-center">
                    {player.identityFit.tier === "neutral" ? (
                      <span className="text-[12px] text-faint">—</span>
                    ) : (
                      <IdentityFitBadge fit={player.identityFit} />
                    )}
                  </span>
                  <span className="flex justify-center">
                    <InterestBadge player={player} />
                  </span>
                  <span className="whitespace-nowrap px-2 text-right tabnum text-paper">
                    {player.scouted ? player.currentAbility : `${player.abilityLow}–${player.abilityHigh}`}
                  </span>
                  <AttributeCell player={player} keyName="finishing" />
                  <AttributeCell player={player} keyName="passing" />
                  <AttributeCell player={player} keyName="tackling" />
                  <AttributeCell player={player} keyName="pace" />
                  <span className="whitespace-nowrap px-2 text-right tabnum text-amber-300">
                    {formatCompactMoney(player.value)}
                  </span>
                  <span className="whitespace-nowrap px-1 text-right tabnum text-muted">
                    {player.averageRating && player.averageRating > 0
                      ? player.averageRating.toFixed(1)
                      : "—"}
                  </span>
                  <span className="flex items-center justify-center gap-1">
                    <button
                      type="button"
                      onClick={(event) => {
                        event.stopPropagation();
                        onToggleShortlist(player.id);
                      }}
                      className={cn(
                        "inline-flex h-[22px] w-[24px] items-center justify-center rounded border",
                        shortlisted
                          ? "border-amber-400/50 bg-amber-400/15 text-amber-200"
                          : "border-amber-400/25 bg-ink-850 text-amber-300/80 hover:border-amber-400/50 hover:bg-amber-400/10 hover:text-amber-200",
                      )}
                      title={shortlisted ? "Remove from shortlist" : "Add to shortlist"}
                    >
                      <StarIcon size={11} filled={shortlisted} />
                    </button>
                    <button
                      type="button"
                      disabled={!canScout || busy === scoutingId}
                      onClick={(event) => {
                        event.stopPropagation();
                        onScout(player);
                      }}
                      className={cn(
                        "inline-flex h-[24px] w-[28px] items-center justify-center rounded border text-[13px]",
                        canScout
                          ? "border-sky-400/45 bg-sky-400/15 text-sky-200 hover:bg-sky-400/25"
                          : "border-line bg-ink-800 text-muted/75",
                      )}
                      title={
                        canScout
                          ? "Scout player"
                          : player.scoutStatus === "in_progress"
                            ? `Scouting · ${player.scoutingDaysRemaining ?? 0}d`
                            : "Fully scouted"
                      }
                    >
                      {busy === scoutingId ? "…" : <SearchIcon size={11} />}
                    </button>
                  </span>
                </div>
              );
            })}
          </div>
        )}
      </div>

      <div className="flex shrink-0 items-center justify-between border-t border-line px-2.5 py-1.5 text-[13px] text-faint">
        <span>
          {players
            ? `${players.filter((player) => player.clubId === null).length.toLocaleString("en-GB")} free agents in the pool`
            : "—"}
        </span>
        <span>{rows.length.toLocaleString("en-GB")} rows shown</span>
      </div>
    </Panel>
  );
}

function InterestBadge({ player }: { player: PlayerSummary }) {
  const tier = player.interestTier;
  const label =
    tier === "keen"
      ? "Keen"
      : tier === "open"
        ? "Open"
        : tier === "doubtful"
          ? "Doubtful"
          : "Uninterested";
  const tone =
    tier === "keen"
      ? "border-emerald-400/35 bg-emerald-400/10 text-emerald-300"
      : tier === "open"
        ? "border-amber-400/30 bg-amber-400/10 text-amber-300"
        : tier === "doubtful"
          ? "border-line bg-ink-800 text-faint"
          : "border-line/60 bg-transparent text-faint/50";
  return (
    <span
      title={player.interestReason}
      className={cn(
        "inline-flex h-[19px] max-w-full items-center justify-center truncate whitespace-nowrap rounded border px-1 text-[10px] font-semibold leading-none",
        tone,
      )}
    >
      {label}
    </span>
  );
}

function AttributeCell({
  player,
  keyName,
}: {
  player: PlayerSummary;
  keyName: "finishing" | "passing" | "tackling" | "pace";
}) {
  if (!player.scouted) {
    return (
      <span className="whitespace-nowrap px-1.5 text-right tabnum text-faint">
        {player.attributesLow[keyName]}–{player.attributesHigh[keyName]}
      </span>
    );
  }
  return (
    <span className={cn("whitespace-nowrap px-1.5 text-right tabnum", attributeClass(player.attributes[keyName]))}>
      {player.attributes[keyName]}
    </span>
  );
}

function DeadlineDayPanel({
  deadline,
  offers,
  busy,
  onNavigate,
  onAction,
}: {
  deadline: DeadlineDay;
  offers: TransferMarket["offers"];
  busy: boolean;
  onNavigate: Navigate;
  onAction: (name: string, action: () => Promise<TransferMarket>) => Promise<void>;
}) {
  const beats = ["09:00", "14:00", "19:00", "22:00", "23:00"];
  const feed = [...deadline.feed].reverse();
  const kindTone = (kind: string): "amber" | "emerald" | "sky" | "neutral" | "orange" => {
    switch (kind) {
      case "transfer":
        return "amber";
      case "panic_bid":
        return "orange";
      case "bargain":
        return "emerald";
      case "window_closed":
        return "neutral";
      default:
        return "sky";
    }
  };
  const kindLabel = (kind: string) => {
    switch (kind) {
      case "transfer":
        return "Deal";
      case "panic_bid":
        return "Late bid";
      case "bargain":
        return "Bargain";
      case "window_closed":
        return "Closed";
      default:
        return "Update";
    }
  };
  return (
    <Panel
      title="Transfer Deadline Day"
      right={
        <span
          className={cn(
            "text-[12px] font-semibold",
            deadline.closed ? "text-muted" : "text-amber-300",
          )}
        >
          {deadline.dateIso}
        </span>
      }
      bodyClassName="p-3"
      className={cn("shrink-0", !deadline.closed && "border-amber-400/35")}
    >
      <div className="flex flex-wrap items-center gap-3">
        <div className="flex items-baseline gap-2">
          <span
            className={cn(
              "text-[28px] font-semibold leading-none tabnum",
              deadline.closed ? "text-muted" : "text-amber-300",
            )}
          >
            {deadline.timeLabel}
          </span>
          <span className={cn("text-[13px]", deadline.closed ? "text-muted" : "text-amber-200")}>
            {deadline.statusLabel}
          </span>
        </div>
        <div className="flex items-center gap-1">
          {beats.map((label, index) => {
            const current = deadline.beat === index;
            const done = deadline.beat > index;
            return (
              <span
                key={label}
                className={cn(
                  "rounded border px-1.5 py-0.5 text-[12px] tabnum",
                  current
                    ? "border-amber-400/50 bg-amber-400/15 text-amber-200"
                    : done
                      ? "border-emerald-400/25 bg-emerald-400/10 text-emerald-300/80"
                      : "border-line bg-ink-950 text-faint",
                )}
              >
                {label}
              </span>
            );
          })}
        </div>
        {!deadline.closed ? (
          <div className="ml-auto flex flex-wrap items-center gap-2">
            <button
              type="button"
              disabled={busy}
              onClick={() =>
                void onAction("deadline-advance", () => commands.advanceDeadlineBeat())
              }
              className="h-8 rounded-md border border-amber-400/45 bg-amber-400/12 px-3 text-[13px] font-semibold text-amber-200 hover:bg-amber-400/20 disabled:opacity-45"
            >
              Advance to Next Beat
            </button>
            <button
              type="button"
              disabled={busy}
              onClick={() =>
                void onAction("deadline-skip", () => commands.skipTransferDeadline())
              }
              className="h-8 rounded-md border border-line bg-ink-850 px-3 text-[13px] text-muted hover:bg-ink-800 hover:text-paper disabled:opacity-45"
            >
              Skip to Window Close
            </button>
          </div>
        ) : null}
      </div>

      {offers.length > 0 ? (
        <div className="mt-3 border-t border-line pt-2">
          <p className="text-[12px] font-semibold uppercase tracking-[0.14em] text-faint">
            Incoming offers requiring a decision
          </p>
          <div className="mt-1.5 space-y-1.5">
            {offers.map((offer) => (
              <div
                key={offer.id}
                className="flex flex-wrap items-center gap-2 rounded-md border border-amber-400/20 bg-amber-400/[0.04] px-2.5 py-1.5"
              >
                <Badge tone="amber">
                  <AlertIcon size={11} />
                  Bid
                </Badge>
                <EntityLink
                  kind="player"
                  id={offer.playerId}
                  label={offer.playerName}
                  onNavigate={onNavigate}
                  className="text-[12px] text-paper"
                />
                <span className="inline-flex items-center gap-1 text-[13px] text-muted">
                  from{" "}
                  <EntityLink
                    kind="club"
                    id={offer.fromClubId}
                    label={offer.fromClubName}
                    onNavigate={onNavigate}
                    className="font-normal text-muted"
                  />
                </span>
                <span className="text-[12px] font-semibold tabnum text-amber-300">
                  {formatMoney(offer.fee)}
                </span>
                <div className="ml-auto flex items-center gap-1.5">
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() =>
                      void onAction(`deadline-offer-accept-${offer.id}`, () =>
                        commands.respondTransferOffer({ offerId: offer.id, accept: true }),
                      )
                    }
                    className="h-7 rounded border border-steel-400/40 bg-steel-400/12 px-2 text-[13px] font-medium text-steel-200 hover:bg-steel-400/20 disabled:opacity-45"
                  >
                    Accept
                  </button>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() =>
                      void onAction(`deadline-offer-reject-${offer.id}`, () =>
                        commands.respondTransferOffer({ offerId: offer.id, accept: false }),
                      )
                    }
                    className="h-7 rounded border border-line px-2 text-[13px] text-muted hover:bg-ink-800 hover:text-red-300 disabled:opacity-45"
                  >
                    Reject
                  </button>
                </div>
              </div>
            ))}
          </div>
        </div>
      ) : null}

      <div className="mt-3 border-t border-line pt-2">
        <p className="text-[12px] font-semibold uppercase tracking-[0.14em] text-faint">
          Deadline Day Feed
        </p>
        {feed.length === 0 ? (
          <p className="mt-1.5 text-[13px] text-faint">
            No deadline activity yet. Advance the clock to see late moves.
          </p>
        ) : (
          <div className="mt-1.5 max-h-[220px] space-y-1.5 overflow-y-auto pr-1">
            {feed.map((entry, index) => {
              const entryEntities = [
                entry.playerId && entry.playerName
                  ? { kind: "player" as const, id: entry.playerId, label: entry.playerName }
                  : null,
                entry.fromClubId && entry.fromClubName
                  ? { kind: "club" as const, id: entry.fromClubId, label: entry.fromClubName }
                  : null,
                entry.toClubId && entry.toClubName
                  ? { kind: "club" as const, id: entry.toClubId, label: entry.toClubName }
                  : null,
              ].filter((entity): entity is NonNullable<typeof entity> => entity !== null);
              return (
              <div
                key={`${entry.beat}-${entry.kind}-${entry.playerId ?? "x"}-${index}`}
                className="rounded-md border border-line bg-ink-950 px-2.5 py-1.5"
              >
                <div className="flex flex-wrap items-center gap-2">
                  <span className="text-[12px] tabnum text-faint">{entry.timeLabel}</span>
                  <Badge tone={kindTone(entry.kind)}>{kindLabel(entry.kind)}</Badge>
                  <span className="text-[13px] font-medium text-paper">
                    <LinkifiedText
                      text={entry.headline}
                      entities={entryEntities}
                      onNavigate={onNavigate}
                    />
                  </span>
                  {entry.discountPercent ? (
                    <span className="text-[12px] tabnum text-emerald-300">
                      -{entry.discountPercent}%
                    </span>
                  ) : null}
                </div>
                <p className="mt-0.5 text-[12px] leading-relaxed text-muted">
                  <LinkifiedText
                    text={entry.detail}
                    entities={entryEntities}
                    onNavigate={onNavigate}
                  />
                </p>
                {entry.playerId || entry.fromClubId || entry.toClubId ? (
                  <div className="mt-1 flex flex-wrap items-center gap-2 text-[12px]">
                    {entry.playerId ? (
                      <EntityLink
                        kind="player"
                        id={entry.playerId}
                        label={entry.playerName ?? "Player"}
                        onNavigate={onNavigate}
                        className="text-paper"
                      />
                    ) : null}
                    {entry.fromClubId ? (
                      <EntityLink
                        kind="club"
                        id={entry.fromClubId}
                        label={entry.fromClubName ?? "Club"}
                        onNavigate={onNavigate}
                        className="text-muted"
                      />
                    ) : null}
                    {entry.toClubId ? (
                      <>
                        <span className="text-faint">→</span>
                        <EntityLink
                          kind="club"
                          id={entry.toClubId}
                          label={entry.toClubName ?? "Club"}
                          onNavigate={onNavigate}
                          className="text-muted"
                        />
                      </>
                    ) : null}
                  </div>
                ) : null}
              </div>
              );
            })}
          </div>
        )}
      </div>
    </Panel>
  );
}

function TransferCentre({
  market,
  error,
  busy,
  onNavigate,
  onAction,
  onRefresh,
  userListedPlayers,
}: {
  market: TransferMarket | null;
  error: string | null;
  busy: boolean;
  onNavigate: Navigate;
  onAction: (name: string, action: () => Promise<TransferMarket>) => Promise<void>;
  onRefresh: () => void;
  userListedPlayers: PlayerSummary[];
}) {
  if (!market) {
    return (
      <Panel title="Transfer centre" className="min-h-0 flex-1">
        <div className="p-3">
          {error ? <ErrorBlock message={error} /> : <LoadingBlock label="Loading transfer centre" />}
        </div>
      </Panel>
    );
  }

  const activeNegotiations = market.negotiations.filter(
    (entry) => entry.status === "pending" || entry.status === "countered",
  );
  const incomingBidCount = market.offers.length + market.loanOffers.length;
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto">
      {market.deadline ? (
        <DeadlineDayPanel
          deadline={market.deadline}
          offers={market.offers}
          busy={busy}
          onNavigate={onNavigate}
          onAction={onAction}
        />
      ) : null}
      <div className="grid min-h-0 gap-3 xl:grid-cols-[minmax(0,1.2fr)_minmax(320px,0.8fr)]">
      <div className="flex min-h-0 flex-col gap-3">
        {error ? <ErrorBlock message={error} /> : null}
        <Panel
          title="Incoming offers"
          right={
            <div className="flex items-center gap-2">
              <span className="text-[13px] text-faint">
                {market.offers.length} active
              </span>
              {incomingBidCount >= 2 ? (
                <button
                  type="button"
                  disabled={busy}
                  onClick={() =>
                    void onAction("reject-all-offers", () =>
                      commands.rejectAllIncomingOffers(),
                    )
                  }
                  className="h-7 rounded border border-red-400/35 bg-red-400/10 px-2 text-[13px] font-medium text-red-300 hover:bg-red-400/18 disabled:opacity-45"
                >
                  Reject All
                </button>
              ) : null}
            </div>
          }
          bodyClassName="p-2.5"
        >
          {market.offers.length === 0 ? (
            <p className="px-1 py-2 text-[13px] text-faint">No clubs have bid for your players.</p>
          ) : (
            <div className="space-y-2">
              {market.offers.map((offer) => (
                <div
                  key={offer.id}
                  className="flex flex-wrap items-center gap-2 rounded-md border border-line bg-ink-950 px-2.5 py-2"
                >
                  <Badge tone="amber">
                    <AlertIcon size={11} />
                    Bid
                  </Badge>
                  <EntityLink
                    kind="player"
                    id={offer.playerId}
                    label={offer.playerName}
                    onNavigate={onNavigate}
                    className="text-[12px] text-paper"
                  />
                  <span className="inline-flex items-center gap-1 text-[13px] text-muted">
                    from{" "}
                    <EntityLink
                      kind="club"
                      id={offer.fromClubId}
                      label={offer.fromClubName}
                      onNavigate={onNavigate}
                      className="font-normal text-muted"
                    />
                  </span>
                  <span className="text-[12px] font-semibold tabnum text-amber-300">
                    {formatMoney(offer.fee)}
                  </span>
                  <span className="text-[13px] text-faint">expires {offer.expiresOn}</span>
                  <div className="ml-auto flex items-center gap-1.5">
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() =>
                        void onAction(`offer-accept-${offer.id}`, () =>
                          commands.respondTransferOffer({ offerId: offer.id, accept: true }),
                        )
                      }
                      className="h-7 rounded border border-steel-400/40 bg-steel-400/12 px-2 text-[13px] font-medium text-steel-200 hover:bg-steel-400/20 disabled:opacity-45"
                    >
                      Accept
                    </button>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() =>
                        void onAction(`offer-reject-${offer.id}`, () =>
                          commands.respondTransferOffer({ offerId: offer.id, accept: false }),
                        )
                      }
                      className="h-7 rounded border border-line px-2 text-[13px] text-muted hover:bg-ink-800 hover:text-red-300 disabled:opacity-45"
                    >
                      Reject
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </Panel>

        <Panel
          title="Negotiations"
          right={
            <button
              type="button"
              onClick={onRefresh}
              className="text-[13px] text-faint hover:text-paper"
            >
              Refresh
            </button>
          }
          bodyClassName="p-2.5"
          className="min-h-0"
        >
          {activeNegotiations.length === 0 ? (
            <p className="px-1 py-2 text-[13px] text-faint">
              No live negotiations. Make a bid from a player profile.
            </p>
          ) : (
            <div className="space-y-2">
              {activeNegotiations.map((negotiation) => (
                <div
                  key={negotiation.id}
                  className="rounded-md border border-line bg-ink-950 px-2.5 py-2"
                >
                  <div className="flex flex-wrap items-center gap-2">
                    <Badge tone={negotiation.status === "countered" ? "amber" : "neutral"}>
                      {negotiation.statusLabel}
                    </Badge>
                    <EntityLink
                      kind="player"
                      id={negotiation.playerId}
                      label={negotiation.playerName}
                      onNavigate={onNavigate}
                      className="text-[12px] text-paper"
                    />
                    {negotiation.fromClubId ? (
                      <EntityLink
                        kind="club"
                        id={negotiation.fromClubId}
                        label={negotiation.fromClubName}
                        onNavigate={onNavigate}
                        className="font-normal text-[13px] text-muted"
                      />
                    ) : (
                      <span className="text-[13px] text-muted">{negotiation.fromClubName}</span>
                    )}
                    <span className="text-[12px] tabnum text-amber-300">
                      {formatMoney(negotiation.fee)}
                    </span>
                    <span className="text-[13px] text-faint">
                      {formatMoney(negotiation.wage)}/w · {negotiation.contractYears}y ·{" "}
                      {negotiation.roleLabel}
                      {negotiation.preContract ? " · Pre-contract" : ""}
                      {negotiation.sellOnPct > 0 ? ` · ${negotiation.sellOnPct}% sell-on` : ""}
                      {negotiation.releaseClause !== null
                        ? ` · RC ${formatCompactMoney(negotiation.releaseClause)}`
                        : ""}
                    </span>
                  </div>
                  <p className="mt-1 text-[13px] leading-relaxed text-muted">
                    <LinkifiedText
                      text={negotiation.message}
                      entities={[
                        {
                          kind: "player",
                          id: negotiation.playerId,
                          label: negotiation.playerName,
                        },
                        ...(negotiation.fromClubId
                          ? [
                              {
                                kind: "club" as const,
                                id: negotiation.fromClubId,
                                label: negotiation.fromClubName,
                              },
                            ]
                          : []),
                      ]}
                      onNavigate={onNavigate}
                    />
                  </p>
                  {negotiation.status === "countered" ? (
                    <div className="mt-1.5 flex flex-wrap items-center gap-2 border-t border-line pt-1.5">
                      <span className="text-[13px] text-amber-300">
                        Counter: fee {formatMoney(negotiation.counterFee ?? 0)} · wage{" "}
                        {formatMoney(negotiation.counterWage ?? 0)}/w
                        {(negotiation.counterSellOnPct ?? 0) > 0
                          ? ` · ${negotiation.counterSellOnPct}% sell-on`
                          : ""}
                        {negotiation.counterReleaseClause !== null
                          ? ` · RC ${formatCompactMoney(negotiation.counterReleaseClause)}`
                          : ""}
                      </span>
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() =>
                          void onAction(`counter-${negotiation.id}`, () =>
                            commands.acceptTransferCounter(negotiation.id),
                          )
                        }
                        className="ml-auto h-7 rounded border border-amber-400/40 bg-amber-400/10 px-2 text-[13px] font-medium text-amber-300 hover:bg-amber-400/18 disabled:opacity-45"
                      >
                        Accept counter
                      </button>
                    </div>
                  ) : null}
                </div>
              ))}
            </div>
          )}
        </Panel>

        <Panel
          title="Loan offers"
          right={
            <span className="text-[13px] text-faint">
              {market.loanOffers.length} active
            </span>
          }
          bodyClassName="p-2.5"
        >
          {market.loanOffers.length === 0 ? (
            <p className="px-1 py-2 text-[13px] text-faint">
              No loan offers for your listed players yet.
            </p>
          ) : (
            <div className="space-y-2">
              {market.loanOffers.map((offer) => (
                <div
                  key={offer.id}
                  className="flex flex-wrap items-center gap-2 rounded-md border border-line bg-ink-950 px-2.5 py-2"
                >
                  <Badge tone="sky">Loan</Badge>
                  <EntityLink
                    kind="player"
                    id={offer.playerId}
                    label={offer.playerName}
                    onNavigate={onNavigate}
                    className="text-[12px] text-paper"
                  />
                  <span className="text-[13px] text-muted">
                    to{" "}
                    <EntityLink
                      kind="club"
                      id={offer.toClubId}
                      label={offer.toClubName}
                      onNavigate={onNavigate}
                      className="font-normal text-muted"
                    />
                  </span>
                  <span className="text-[12px] tabnum text-sky-300">
                    {offer.wageSharePct}% wages · {offer.playingTimeLabel}
                    {offer.optionalBuyFee !== null
                      ? ` · option ${formatCompactMoney(offer.optionalBuyFee)}`
                      : ""}
                  </span>
                  <span className="text-[13px] text-faint">expires {offer.expiresOn}</span>
                  <div className="ml-auto flex items-center gap-1.5">
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() =>
                        void onAction(`loan-accept-${offer.id}`, () =>
                          commands.respondLoanOffer({ offerId: offer.id, accept: true }),
                        )
                      }
                      className="h-7 rounded border border-steel-400/40 bg-steel-400/12 px-2 text-[13px] font-medium text-steel-200 hover:bg-steel-400/20 disabled:opacity-45"
                    >
                      Accept
                    </button>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() =>
                        void onAction(`loan-reject-${offer.id}`, () =>
                          commands.respondLoanOffer({ offerId: offer.id, accept: false }),
                        )
                      }
                      className="h-7 rounded border border-line px-2 text-[13px] text-muted hover:bg-ink-800 hover:text-red-300 disabled:opacity-45"
                    >
                      Reject
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </Panel>

        <Panel
          title="Active loans"
          right={
            <span className="text-[13px] text-faint">
              {market.loans.length} · {market.incomingLoanCount}/{market.loanCap} in
            </span>
          }
          bodyClassName="p-2.5"
        >
          {market.loans.length === 0 ? (
            <p className="px-1 py-2 text-[13px] text-faint">No active loans.</p>
          ) : (
            <div className="space-y-1">
              {market.loans.map((loan) => (
                <div
                  key={loan.playerId}
                  className="rounded-md border border-line bg-ink-950 px-2 py-1.5"
                >
                  <div className="flex flex-wrap items-center gap-2">
                    <Badge tone={loan.direction === "in" ? "sky" : "neutral"}>
                      {loan.direction === "in" ? "In" : "Out"}
                    </Badge>
                    <EntityLink
                      kind="player"
                      id={loan.playerId}
                      label={loan.playerName}
                      onNavigate={onNavigate}
                      className="text-[12px] text-paper"
                    />
                    <span className="text-[13px] text-muted">
                      {loan.direction === "in" ? (
                        <>from {loan.parentClubName}</>
                      ) : (
                        <>to {loan.borrowingClubName}</>
                      )}
                    </span>
                    <span className="text-[13px] text-faint">
                      {loan.wageSharePct}% wages · ends {loan.endDate}
                    </span>
                    {loan.optionalBuyFee !== null ? (
                      <span className="text-[12px] tabnum text-amber-300">
                        option {formatCompactMoney(loan.optionalBuyFee)}
                      </span>
                    ) : null}
                    <div className="ml-auto flex items-center gap-1.5">
                      {loan.direction === "out" && loan.canRecall ? (
                        <button
                          type="button"
                          disabled={busy}
                          onClick={() =>
                            void onAction(`loan-recall-${loan.playerId}`, () =>
                              commands.recallLoan(loan.playerId),
                            )
                          }
                          className="h-7 rounded border border-line px-2 text-[13px] text-muted hover:bg-ink-800 hover:text-paper disabled:opacity-45"
                        >
                          Recall
                        </button>
                      ) : null}
                      {loan.optionPending ? (
                        <>
                          <button
                            type="button"
                            disabled={busy}
                            onClick={() =>
                              void onAction(`loan-option-${loan.playerId}`, () =>
                                commands.resolveLoanOption({
                                  playerId: loan.playerId,
                                  trigger: true,
                                }),
                              )
                            }
                            className="h-7 rounded border border-steel-400/40 bg-steel-400/12 px-2 text-[13px] font-medium text-steel-200 hover:bg-steel-400/20 disabled:opacity-45"
                          >
                            Trigger Option
                          </button>
                          <button
                            type="button"
                            disabled={busy}
                            onClick={() =>
                              void onAction(`loan-return-${loan.playerId}`, () =>
                                commands.resolveLoanOption({
                                  playerId: loan.playerId,
                                  trigger: false,
                                }),
                              )
                            }
                            className="h-7 rounded border border-line px-2 text-[13px] text-muted hover:bg-ink-800 hover:text-paper disabled:opacity-45"
                          >
                            Return Player
                          </button>
                        </>
                      ) : null}
                    </div>
                  </div>
                </div>
              ))}
            </div>
          )}
        </Panel>

        <Panel
          title="Pending pre-contracts"
          right={
            <span className="text-[13px] text-faint">
              {market.pendingTransfers.length} agreed
            </span>
          }
          bodyClassName="p-2.5"
        >
          {market.pendingTransfers.length === 0 ? (
            <p className="px-1 py-2 text-[13px] text-faint">No pre-contract moves pending.</p>
          ) : (
            <div className="space-y-1">
              {market.pendingTransfers.map((transfer) => (
                <div
                  key={transfer.playerId}
                  className="flex flex-wrap items-center gap-2 rounded-md border border-line bg-ink-950 px-2 py-1.5"
                >
                  <Badge tone="amber">Pre-contract</Badge>
                  <EntityLink
                    kind="player"
                    id={transfer.playerId}
                    label={transfer.playerName}
                    onNavigate={onNavigate}
                    className="text-[12px] text-paper"
                  />
                  <span className="text-[13px] text-muted">
                    {transfer.fromClubName} → {transfer.toClubName}
                  </span>
                  <span className="text-[13px] text-faint">
                    {formatMoney(transfer.wage)}/w · {transfer.contractYears}y ·{" "}
                    {transfer.squadRoleLabel} · joins {transfer.effectiveDate}
                  </span>
                </div>
              ))}
            </div>
          )}
        </Panel>

        <Panel title="Your transfer list" bodyClassName="p-2.5">
          {userListedPlayers.length === 0 ? (
            <p className="px-1 py-2 text-[13px] text-faint">No listed players.</p>
          ) : (
            <div className="space-y-1">
              {userListedPlayers.map((player) => (
                <div
                  key={player.id}
                  className="flex items-center gap-2 rounded-md px-1.5 py-1 hover:bg-ink-800/60"
                >
                  <PositionBadge code={player.position} group={player.positionGroup} />
                  <EntityLink
                    kind="player"
                    id={player.id}
                    label={player.name}
                    onNavigate={onNavigate}
                    className="min-w-0 flex-1 truncate text-[13px] text-paper"
                  />
                  <span className="text-[13px] tabnum text-amber-300">{formatMoney(player.value)}</span>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() =>
                      void onAction(`unlist-${player.id}`, () =>
                        commands.setTransferListed({ playerId: player.id, listed: false }),
                      )
                    }
                    className="h-6 rounded border border-line px-1.5 text-[12px] text-muted hover:text-paper disabled:opacity-45"
                  >
                    Unlist
                  </button>
                </div>
              ))}
            </div>
          )}
        </Panel>
      </div>

      <div className="flex flex-col gap-3">
        <Panel title="Market status" bodyClassName="p-3">
          <div className="grid grid-cols-2 gap-3">
            <StatusStat label="Window" value={market.windowOpen ? "Open" : "Closed"} tone={market.windowOpen ? "text-emerald-300" : "text-amber-300"} />
            <StatusStat label="Balance" value={formatMoney(market.balance)} />
            <StatusStat label="Weekly wages" value={formatMoney(market.weeklyWageSpend)} hint={`of ${formatMoney(market.wageBudget)}`} />
            <StatusStat label="Free agents" value={market.freeAgentCount.toLocaleString("en-GB")} />
            <StatusStat label="Listed" value={String(market.listedCount)} />
            <StatusStat label="Bids" value={String(market.offers.length)} />
          </div>
        </Panel>

        <Panel title="Scouting briefs" bodyClassName="p-2.5">
          {market.scouting.length === 0 ? (
            <p className="px-1 py-2 text-[13px] text-faint">No active scouting briefs.</p>
          ) : (
            <div className="space-y-1">
              {market.scouting.map((brief) => (
                <div key={brief.playerId} className="flex items-center gap-2 rounded-md px-1.5 py-1">
                  <Badge tone="sky">
                    {brief.daysRemaining}d
                  </Badge>
                  <EntityLink
                    kind="player"
                    id={brief.playerId}
                    label={brief.playerName}
                    onNavigate={onNavigate}
                    className="min-w-0 flex-1 truncate text-[13px] text-paper"
                  />
                  <span className="text-[13px] tabnum text-faint">{formatMoney(brief.cost)}</span>
                </div>
              ))}
            </div>
          )}
        </Panel>

        <Panel title="Quick links" bodyClassName="p-1.5">
          <button
            type="button"
            onClick={() => onNavigate({ kind: "squad" })}
            className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-[13px] text-muted hover:bg-ink-800 hover:text-paper"
          >
            <TransferIcon size={13} />
            Your squad and contracts
            <span className="ml-auto text-[13px] text-faint">Open</span>
          </button>
          <button
            type="button"
            onClick={() => onNavigate({ kind: "club_ops", tab: "finances" })}
            className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-[13px] text-muted hover:bg-ink-800 hover:text-paper"
          >
            <CheckIcon size={13} />
            Club finances
          </button>
        </Panel>
      </div>
      </div>
    </div>
  );
}

function StatusStat({
  label,
  value,
  hint,
  tone = "text-paper",
}: {
  label: string;
  value: string;
  hint?: string;
  tone?: string;
}) {
  return (
    <div>
      <p className="text-[13px] text-faint">{label}</p>
      <p className={cn("mt-0.5 text-[13px] font-semibold tabnum", tone)}>{value}</p>
      {hint ? <p className="text-[12px] text-faint">{hint}</p> : null}
    </div>
  );
}

function SearchField({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="flex min-w-0 flex-col gap-0.5 rounded-md border border-line bg-ink-950 px-2 py-1.5 focus-within:border-steel-400/50">
      <span className="text-[13px] font-medium text-faint">{label}</span>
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
    <label className="flex items-center justify-between gap-2 rounded-md border border-line bg-ink-950 px-2 py-1 text-[13px] text-faint focus-within:border-steel-400/50">
      <span className="truncate">Min {label}</span>
      <input
        value={value}
        onChange={(event) => onChange(event.target.value)}
        type="number"
        min={0}
        max={20}
        className="w-9 bg-transparent text-right tabnum text-[13px] text-paper outline-none"
      />
    </label>
  );
}

function Toggle({
  label,
  checked,
  onChange,
  title,
  prominent = false,
}: {
  label: string;
  checked: boolean;
  onChange: () => void;
  title?: string;
  prominent?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onChange}
      title={title}
      className={cn(
        "inline-flex h-[23px] items-center gap-1 rounded border px-1.5 text-[13px]",
        checked
          ? "border-steel-400/50 bg-steel-400/12 text-steel-100"
          : "border-line bg-ink-950 text-faint hover:text-muted",
        prominent && checked && "font-semibold ring-1 ring-steel-400/30",
        prominent && !checked && "font-medium",
      )}
    >
      <span className={cn("h-1.5 w-1.5 rounded-full", checked ? "bg-steel-300" : "bg-line")} />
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
        "px-1 py-2 text-[12px] font-medium uppercase tracking-[0.1em] hover:text-paper",
        align === "right" ? "text-right" : "text-left",
        active ? "text-steel-300" : "text-faint",
      )}
    >
      {label} {active ? (direction === "asc" ? "↑" : "↓") : ""}
    </button>
  );
}
