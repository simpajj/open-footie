import { useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";

import { commands } from "../bindings";
import { ClubBadge } from "../components/ClubBadge";
import {
  Badge,
  EmptyState,
  EntityLink,
  ErrorBlock,
  LoadingBlock,
  Panel,
  SectionLabel,
  Segmented,
  type Navigate,
} from "../components/ui";
import { cn, formatShortDate } from "../lib/format";
import type { Cups, Fixture, LeagueSummary } from "../lib/models";
import { CupCompetitionView } from "./CupCompetitionView";

type Scope = "club" | "league";
type ResultFilter = "all" | "results" | "upcoming";

export function FixturesScreen({
  leagues,
  initialFixtures,
  userLeagueId,
  userClubId,
  initialScope,
  initialFilter,
  onScopeChange,
  onFilterChange,
  onNavigate,
}: {
  leagues: LeagueSummary[];
  initialFixtures: Fixture[];
  userLeagueId: number;
  userClubId: number;
  initialScope?: Scope;
  initialFilter?: ResultFilter;
  onScopeChange?: (scope: Scope) => void;
  onFilterChange?: (filter: ResultFilter) => void;
  onNavigate: Navigate;
}) {
  const [leagueId, setLeagueId] = useState(userLeagueId);
  const [cupSelection, setCupSelection] = useState("none");
  const [cups, setCups] = useState<Cups | null>(null);
  const [cupsLoading, setCupsLoading] = useState(true);
  const [fixtures, setFixtures] = useState<Fixture[]>(initialFixtures);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [scope, setScope] = useState<Scope>(initialScope ?? "club");
  const [filter, setFilter] = useState<ResultFilter>(initialFilter ?? "all");

  useEffect(() => {
    setScope(initialScope ?? "club");
  }, [initialScope]);

  useEffect(() => {
    setFilter(initialFilter ?? "all");
  }, [initialFilter]);

  useEffect(() => {
    if (leagueId === userLeagueId) {
      setFixtures(initialFixtures);
      setError(null);
      setLoading(false);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setError(null);
    void commands
      .getFixtures(leagueId)
      .then((next) => {
        if (!cancelled) setFixtures(next);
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
  }, [leagueId, userLeagueId, initialFixtures]);

  useEffect(() => {
    let cancelled = false;
    setCupsLoading(true);
    void commands
      .getCups()
      .then((next) => {
        if (!cancelled) setCups(next);
      })
      .catch(() => undefined)
      .finally(() => {
        if (!cancelled) setCupsLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [initialFixtures]);

  const grouped = useMemo(() => {
    const filtered = fixtures.filter((fixture) => {
      if (scope === "club" && fixture.homeClubId !== userClubId && fixture.awayClubId !== userClubId) {
        return false;
      }
      if (filter === "results") return fixture.played;
      if (filter === "upcoming") return !fixture.played;
      return true;
    });
    const groups = new Map<number, Fixture[]>();
    for (const fixture of filtered) {
      const list = groups.get(fixture.matchday) ?? [];
      list.push(fixture);
      groups.set(fixture.matchday, list);
    }
    return [...groups.entries()].sort((first, second) => first[0] - second[0]);
  }, [fixtures, scope, filter, userClubId]);

  const league = leagues.find((entry) => entry.id === leagueId) ?? null;
  const nextFixture = fixtures.find(
    (fixture) =>
      !fixture.played && (fixture.homeClubId === userClubId || fixture.awayClubId === userClubId),
  );
  const clubFixtures = fixtures.filter(
    (fixture) => fixture.homeClubId === userClubId || fixture.awayClubId === userClubId,
  );
  const total = grouped.reduce((sum, entry) => sum + entry[1].length, 0);
  const isDomesticCupSelection = cupSelection.startsWith("domestic:");
  const isContinentalCupSelection = cupSelection === "continental";
  const viewingCup = isDomesticCupSelection || isContinentalCupSelection;
  const selectedDomesticCup = isDomesticCupSelection
    ? cups?.domestic.find(
        (cup) => cup.id === Number(cupSelection.slice("domestic:".length)),
      ) ?? null
    : null;
  const selectedContinentalCup = isContinentalCupSelection ? cups?.continental ?? null : null;
  const cupSeasonLabel = cups?.seasonLabel ?? "";
  const headerEyebrow = isContinentalCupSelection
    ? "CONTINENTAL CUP"
    : isDomesticCupSelection
      ? "DOMESTIC CUP"
      : "Fixtures";
  const headerTitle = isContinentalCupSelection
    ? selectedContinentalCup?.name ?? cups?.continental?.name ?? "Continental Cup"
    : isDomesticCupSelection
      ? selectedDomesticCup?.name ?? "Domestic Cup"
      : scope === "club"
        ? "My club season"
        : "League matchdays";
  const headerSubtitle: ReactNode = isContinentalCupSelection
    ? selectedContinentalCup
      ? (
          <>
            {cupSeasonLabel} · 16 clubs · 4 groups of 4 · top two advance
            {selectedContinentalCup.winnerName ? (
              <>
                {" "}· Holder:{" "}
                {selectedContinentalCup.winnerClubId ? (
                  <EntityLink
                    kind="club"
                    id={selectedContinentalCup.winnerClubId}
                    label={selectedContinentalCup.winnerName}
                    onNavigate={onNavigate}
                    className="font-normal text-muted"
                  />
                ) : (
                  selectedContinentalCup.winnerName
                )}
              </>
            ) : null}
          </>
        )
      : "Loading cup format"
    : isDomesticCupSelection
      ? selectedDomesticCup
        ? (
            <>
              {cupSeasonLabel} · 40 clubs · Tier 1 + Tier 2 knockout
              {selectedDomesticCup.winnerName ? (
                <>
                  {" "}· Winner:{" "}
                  {selectedDomesticCup.winnerClubId ? (
                    <EntityLink
                      kind="club"
                      id={selectedDomesticCup.winnerClubId}
                      label={selectedDomesticCup.winnerName}
                      onNavigate={onNavigate}
                      className="font-normal text-muted"
                    />
                  ) : (
                    selectedDomesticCup.winnerName
                  )}
                </>
              ) : null}
            </>
          )
        : "Loading cup format"
      : `${league?.name ?? "League"} · ${clubFixtures.length} club fixtures${
          nextFixture ? ` · next ${formatShortDate(nextFixture.dateIso)}` : " · season complete"
        }`;

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <SectionLabel>{headerEyebrow}</SectionLabel>
          <h1 className="mt-0.5 text-[22px] font-semibold tracking-[-0.02em] text-paper">
            {headerTitle}
          </h1>
          <p className="mt-1 text-[13px] tabnum text-muted">{headerSubtitle}</p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {!viewingCup ? (
            <Segmented
              options={[
                { value: "club", label: "My club" },
                { value: "league", label: "League matchdays" },
              ]}
              value={scope}
              onChange={(next) => {
                setScope(next);
                onScopeChange?.(next);
              }}
            />
          ) : null}
          <label className="flex items-center gap-2 text-[13px] text-faint">
            Competition
            <select
              value={cupSelection === "none" ? `league:${leagueId}` : cupSelection}
              onChange={(event) => {
                const value = event.target.value;
                if (value.startsWith("league:")) {
                  setCupSelection("none");
                  setLeagueId(Number(value.slice("league:".length)));
                } else {
                  setCupSelection(value);
                }
              }}
              className="h-8 max-w-[260px] rounded-md border border-line bg-ink-900 px-2 text-[13px] text-paper outline-none focus:border-emerald-400/40"
            >
              {leagues.map((entry) => (
                <option key={entry.id} value={`league:${entry.id}`}>
                  {entry.nation} · {entry.name}
                </option>
              ))}
              {(cups?.domestic ?? []).map((cup) => (
                <option key={`domestic:${cup.id}`} value={`domestic:${cup.id}`}>
                  {cup.nationName} · {cup.name}
                </option>
              ))}
              {cups?.continental ? (
                <option value="continental">{cups.continental.name}</option>
              ) : null}
            </select>
          </label>
        </div>
      </div>

      {cupSelection !== "none" ? (
        <div className="min-h-0 flex-1 overflow-y-auto pr-0.5">
          <CupCompetitionView
            cups={cups}
            selection={cupSelection}
            userClubId={userClubId}
            loading={cupsLoading}
            onNavigate={onNavigate}
          />
        </div>
      ) : (
      <>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <Segmented
          options={[
            { value: "all", label: "All" },
            { value: "results", label: "Results" },
            { value: "upcoming", label: "Upcoming" },
          ]}
          value={filter}
          onChange={(next) => {
            setFilter(next);
            onFilterChange?.(next);
          }}
        />
        <span className="text-[13px] text-faint">
          {total} fixtures · {fixtures.filter((fixture) => fixture.played).length} played
        </span>
      </div>

      {error ? <ErrorBlock message={error} /> : null}

      <Panel className="min-h-0 flex-1" bodyClassName="min-h-0 overflow-auto">
        {loading ? (
          <LoadingBlock label="Loading fixtures" />
        ) : grouped.length === 0 ? (
          <EmptyState
            title="No fixtures"
            body={
              scope === "club"
                ? "No club fixtures match the current filter."
                : "No league fixtures match the current filter."
            }
          />
        ) : (
          <table className="w-full min-w-[700px] border-collapse text-left text-[13px]">
            <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
              <tr>
                <th className="h-8 w-[132px] px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                  Date
                </th>
                <th className="h-8 px-2 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                  Home
                </th>
                <th className="h-8 w-[78px] px-2 text-center text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                  Score
                </th>
                <th className="h-8 px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                  Away
                </th>
                <th className="h-8 w-[54px] px-2 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                  Venue
                </th>
              </tr>
            </thead>
            <tbody>
              {grouped.map(([matchday, matchdayFixtures]) => (
                <MatchdayGroup
                  key={matchday}
                  matchday={matchday}
                  fixtures={matchdayFixtures}
                  userClubId={userClubId}
                  nextFixtureId={nextFixture?.id ?? null}
                  onNavigate={onNavigate}
                />
              ))}
            </tbody>
          </table>
        )}
      </Panel>
      </>
      )}
    </div>
  );
}

function MatchdayGroup({
  matchday,
  fixtures,
  userClubId,
  nextFixtureId,
  onNavigate,
}: {
  matchday: number;
  fixtures: Fixture[];
  userClubId: number;
  nextFixtureId: number | null;
  onNavigate: Navigate;
}) {
  return (
    <>
      <tr>
        <td
          colSpan={5}
          className="h-7 border-y border-line bg-ink-950/45 px-2 text-[12px] font-semibold uppercase tracking-[0.16em] text-faint"
        >
          Matchday {matchday}
        </td>
      </tr>
      {fixtures.map((fixture) => {
        const isUser = fixture.homeClubId === userClubId || fixture.awayClubId === userClubId;
        const isNext = fixture.id === nextFixtureId;
        const clickable = fixture.played || isUser;
        return (
          <tr
            key={fixture.id}
            className={cn(
              "h-[31px] border-b border-line/60 transition-colors",
              clickable && "cursor-pointer hover:bg-ink-800/60",
              isUser && "bg-emerald-400/[0.035]",
              isNext && "bg-emerald-400/[0.07]",
            )}
            onClick={() => {
              if (clickable) onNavigate({ kind: "match", fixtureId: fixture.id });
            }}
          >
            <td className="px-2 text-[13px] tabnum text-faint">
              <div className="flex items-center gap-1.5 whitespace-nowrap">
                <span>{formatShortDate(fixture.dateIso)}</span>
                {fixture.rivalryKind ? (
                  <Badge
                    tone={fixture.rivalryKind === "derby" ? "amber" : "orange"}
                    className="h-[18px] px-1 text-[10px] uppercase tracking-[0.06em]"
                  >
                    {fixture.rivalryKind === "derby" ? "Derby" : "Rivalry"}
                  </Badge>
                ) : null}
              </div>
            </td>
            <td className="px-2 text-right">
              <div className="flex items-center justify-end gap-2">
                <ClubBadge
                  shortName={fixture.homeShort}
                  primaryColor={fixture.homePrimaryColor}
                  secondaryColor={fixture.homeSecondaryColor}
                  badgeShape={fixture.homeBadgeShape}
                  badgePattern={fixture.homeBadgePattern}
                  badgeMotif={fixture.homeBadgeMotif}
                  badgeEstablished={fixture.homeBadgeEstablished}
                  badgeText={fixture.homeBadgeText}
                  size="xs"
                  className="shrink-0"
                />
                <span className="w-8 shrink-0 text-[12px] tabnum text-faint">{fixture.homeShort}</span>
                <EntityLink
                  kind="club"
                  id={fixture.homeClubId}
                  label={fixture.homeName}
                  onNavigate={onNavigate}
                  className={cn(
                    "truncate",
                    isUser && fixture.homeClubId === userClubId && "font-medium text-emerald-200",
                  )}
                />
              </div>
            </td>
            <td className="px-2 text-center">
              {fixture.played ? (
                <span className="inline-flex min-w-[56px] items-center justify-center gap-1 rounded border border-line bg-ink-900 px-1.5 py-0.5 text-[12px] font-semibold tabnum text-paper">
                  {fixture.homeGoals}
                  <span className="text-faint">–</span>
                  {fixture.awayGoals}
                </span>
              ) : (
                <span className="inline-flex min-w-[56px] items-center justify-center rounded border border-line/60 bg-ink-900 px-1.5 py-0.5 text-[13px] text-faint">
                  v
                </span>
              )}
            </td>
            <td className="px-2">
              <div className="flex items-center gap-2">
                <EntityLink
                  kind="club"
                  id={fixture.awayClubId}
                  label={fixture.awayName}
                  onNavigate={onNavigate}
                  className={cn(
                    "truncate",
                    isUser && fixture.awayClubId === userClubId && "font-medium text-emerald-200",
                  )}
                />
                <span className="w-8 shrink-0 text-[12px] tabnum text-faint">{fixture.awayShort}</span>
                <ClubBadge
                  shortName={fixture.awayShort}
                  primaryColor={fixture.awayPrimaryColor}
                  secondaryColor={fixture.awaySecondaryColor}
                  badgeShape={fixture.awayBadgeShape}
                  badgePattern={fixture.awayBadgePattern}
                  badgeMotif={fixture.awayBadgeMotif}
                  badgeEstablished={fixture.awayBadgeEstablished}
                  badgeText={fixture.awayBadgeText}
                  size="xs"
                  className="shrink-0"
                />
              </div>
            </td>
            <td className="px-2 text-right text-[12px] uppercase tracking-[0.08em] text-faint">
              {isUser ? (fixture.homeClubId === userClubId ? "Home" : "Away") : "—"}
            </td>
          </tr>
        );
      })}
    </>
  );
}
