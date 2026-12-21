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
import { cn, formatShortDate, ordinal } from "../lib/format";
import type { Cups, Fixture, LeagueSummary } from "../lib/models";
import { CupCompetitionView } from "./CupCompetitionView";

type Scope = "club" | "league";
type ResultFilter = "all" | "results" | "upcoming";

const MONTH_NAMES = [
  "JANUARY",
  "FEBRUARY",
  "MARCH",
  "APRIL",
  "MAY",
  "JUNE",
  "JULY",
  "AUGUST",
  "SEPTEMBER",
  "OCTOBER",
  "NOVEMBER",
  "DECEMBER",
] as const;

function competitionKey(fixture: Fixture): string {
  if (fixture.competition === "league") return `league:${fixture.leagueId}`;
  if (fixture.competition === "domestic_cup") return `domestic:${fixture.cupId ?? 0}`;
  return "continental";
}

function competitionBadge(fixture: Fixture): { label: string; className: string } {
  if (fixture.competition === "league") {
    return {
      label: "LGE",
      className: "border-steel-400/30 bg-steel-400/10 text-steel-200",
    };
  }
  if (fixture.competition === "domestic_cup") {
    return {
      label: "CUP",
      className: "border-amber-400/30 bg-amber-400/10 text-amber-300",
    };
  }
  return {
    label: "CONT",
    className: "border-amber-400/30 bg-amber-400/10 text-amber-300",
  };
}

function roundLabel(fixture: Fixture): string {
  if (!fixture.isCup) return `MD ${fixture.matchday}`;
  switch (fixture.stage) {
    case "group":
      return "GRP";
    case "preliminary":
      return "R1";
    case "round_of_32":
      return "R2";
    case "round_of_16":
      return "R3";
    case "quarter_final":
      return "QF";
    case "semi_final":
      return "SF";
    case "final":
      return "F";
    default:
      return `R${fixture.matchday}`;
  }
}

function monthLabel(monthKey: string): string {
  const [year, month] = monthKey.split("-");
  const index = Number(month) - 1;
  const name = MONTH_NAMES[index] ?? month;
  return `${name} ${year}`;
}

type FixtureGroup = {
  key: string;
  label: string;
  fixtures: Fixture[];
};

export function FixturesScreen({
  leagues,
  initialFixtures,
  userLeagueId,
  userClubId,
  initialScope,
  initialFilter,
  onFilterChange,
  onNavigate,
}: {
  leagues: LeagueSummary[];
  initialFixtures: Fixture[];
  userLeagueId: number;
  userClubId: number;
  initialScope?: Scope;
  initialFilter?: ResultFilter;
  onFilterChange?: (filter: ResultFilter) => void;
  onNavigate: Navigate;
}) {
  const [leagueId, setLeagueId] = useState(userLeagueId);
  const [cupSelection, setCupSelection] = useState("none");
  const [cups, setCups] = useState<Cups | null>(null);
  const [cupsLoading, setCupsLoading] = useState(true);
  const [fixtures, setFixtures] = useState<Fixture[]>(initialFixtures);
  const [clubFixtures, setClubFixtures] = useState<Fixture[]>(initialFixtures);
  const [clubFixturesLoading, setClubFixturesLoading] = useState(false);
  const [clubFixturesError, setClubFixturesError] = useState<string | null>(null);
  const [clubCompetition, setClubCompetition] = useState("all");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const scope = initialScope ?? "club";
  const [filter, setFilter] = useState<ResultFilter>(initialFilter ?? "all");

  useEffect(() => {
    if (scope === "club") setCupSelection("none");
  }, [scope]);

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
    setClubFixturesLoading(true);
    setClubFixturesError(null);
    void commands
      .getClubFixtures()
      .then((next) => {
        if (!cancelled) setClubFixtures(next);
      })
      .catch((cause: unknown) => {
        if (!cancelled) {
          setClubFixturesError(cause instanceof Error ? cause.message : String(cause));
          setClubFixtures(initialFixtures);
        }
      })
      .finally(() => {
        if (!cancelled) setClubFixturesLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [initialFixtures, userClubId]);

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

  const clubCompetitionOptions = useMemo(() => {
    const map = new Map<string, string>();
    for (const fixture of clubFixtures) {
      const key = competitionKey(fixture);
      if (!map.has(key)) map.set(key, fixture.competitionName);
    }
    return [...map.entries()].sort((first, second) => {
      const firstIsLeague = first[0].startsWith("league:");
      const secondIsLeague = second[0].startsWith("league:");
      if (firstIsLeague !== secondIsLeague) return firstIsLeague ? -1 : 1;
      return first[1].localeCompare(second[1]);
    });
  }, [clubFixtures]);

  const grouped = useMemo<FixtureGroup[]>(() => {
    const resultFiltered = (list: Fixture[]) =>
      list.filter((fixture) => {
        if (filter === "results") return fixture.played;
        if (filter === "upcoming") return !fixture.played;
        return true;
      });

    if (scope === "club") {
      const base = resultFiltered(
        clubFixtures.filter((fixture) => {
          if (fixture.homeClubId !== userClubId && fixture.awayClubId !== userClubId) {
            return false;
          }
          if (clubCompetition !== "all" && competitionKey(fixture) !== clubCompetition) {
            return false;
          }
          return true;
        }),
      ).sort((first, second) => {
        const dateCompare = first.dateIso.localeCompare(second.dateIso);
        if (dateCompare !== 0) return dateCompare;
        const matchdayCompare = first.matchday - second.matchday;
        if (matchdayCompare !== 0) return matchdayCompare;
        return first.id - second.id;
      });
      const groups = new Map<string, Fixture[]>();
      for (const fixture of base) {
        const key = fixture.dateIso.slice(0, 7);
        const list = groups.get(key) ?? [];
        list.push(fixture);
        groups.set(key, list);
      }
      return [...groups.entries()]
        .sort((first, second) => first[0].localeCompare(second[0]))
        .map(([key, list]) => ({ key, label: monthLabel(key), fixtures: list }));
    }

    const base = resultFiltered(fixtures).sort((first, second) => {
      const matchdayCompare = first.matchday - second.matchday;
      if (matchdayCompare !== 0) return matchdayCompare;
      const dateCompare = first.dateIso.localeCompare(second.dateIso);
      if (dateCompare !== 0) return dateCompare;
      return first.id - second.id;
    });
    const groups = new Map<number, Fixture[]>();
    for (const fixture of base) {
      const list = groups.get(fixture.matchday) ?? [];
      list.push(fixture);
      groups.set(fixture.matchday, list);
    }
    return [...groups.entries()]
      .sort((first, second) => first[0] - second[0])
      .map(([matchday, list]) => ({
        key: `md-${matchday}`,
        label: `Matchday ${matchday}`,
        fixtures: list,
      }));
  }, [fixtures, clubFixtures, scope, filter, userClubId, clubCompetition]);

  const league = leagues.find((entry) => entry.id === leagueId) ?? null;
  const nextFixture = clubFixtures.find(
    (fixture) =>
      !fixture.played && (fixture.homeClubId === userClubId || fixture.awayClubId === userClubId),
  );
  const userClubFixtures = clubFixtures.filter(
    (fixture) => fixture.homeClubId === userClubId || fixture.awayClubId === userClubId,
  );
  const total = grouped.reduce((sum, entry) => sum + entry.fixtures.length, 0);
  const isDomesticCupSelection = cupSelection.startsWith("domestic:");
  const isContinentalCupSelection = cupSelection === "continental";
  const viewingCup =
    scope === "league" && (isDomesticCupSelection || isContinentalCupSelection);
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
  const headerTitle = viewingCup
    ? isContinentalCupSelection
      ? selectedContinentalCup?.name ?? cups?.continental?.name ?? "Continental Cup"
      : selectedDomesticCup?.name ?? "Domestic Cup"
    : scope === "club"
      ? "My club season"
      : "League matchdays";
  const headerSubtitle: ReactNode = viewingCup
    ? isContinentalCupSelection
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
      : selectedDomesticCup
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
      : scope === "club"
        ? `${userClubFixtures.length} club fixtures across all competitions${
            nextFixture ? ` · next ${formatShortDate(nextFixture.dateIso)}` : " · season complete"
          }`
        : `${league?.name ?? "League"} · ${userClubFixtures.length} club fixtures${
            nextFixture ? ` · next ${formatShortDate(nextFixture.dateIso)}` : " · season complete"
          }`;

  const displayedLoading =
    scope === "club" ? clubFixturesLoading && clubFixtures.length === 0 : loading;
  const displayedError =
    scope === "club" && clubFixturesError ? clubFixturesError : error;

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
          <label className="flex items-center gap-2 text-[13px] text-faint">
            Competition
            {scope === "club" ? (
              <select
                value={clubCompetition}
                onChange={(event) => setClubCompetition(event.target.value)}
                className="h-8 max-w-[260px] rounded-md border border-line bg-ink-900 px-2 text-[13px] text-paper outline-none focus:border-steel-400/50"
              >
                <option value="all">All competitions</option>
                {clubCompetitionOptions.map(([key, label]) => (
                  <option key={key} value={key}>
                    {label}
                  </option>
                ))}
              </select>
            ) : (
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
                className="h-8 max-w-[260px] rounded-md border border-line bg-ink-900 px-2 text-[13px] text-paper outline-none focus:border-steel-400/50"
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
            )}
          </label>
        </div>
      </div>

      {viewingCup ? (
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
          {total} fixtures · {grouped.reduce((sum, group) => sum + group.fixtures.filter((fixture) => fixture.played).length, 0)} played
        </span>
      </div>

      {displayedError ? <ErrorBlock message={displayedError} /> : null}

      <Panel className="min-h-0 flex-1" bodyClassName="min-h-0 overflow-auto">
        {displayedLoading ? (
          <LoadingBlock label="Loading fixtures" />
        ) : grouped.length === 0 ? (
          <EmptyState
            title="No fixtures"
            body={
              scope === "club"
                ? "No club fixtures match the current competition and result filters."
                : "No league fixtures match the current filter."
            }
          />
        ) : (
          <table className="w-full min-w-[780px] border-collapse text-left text-[13px]">
            <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
              <tr>
                <th className="h-8 w-[140px] px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                  Date
                </th>
                <th className="h-8 w-[126px] px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                  Comp · Round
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
              {grouped.map((group) => (
                <FixtureGroupRows
                  key={group.key}
                  label={group.label}
                  fixtures={group.fixtures}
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

function FixtureGroupRows({
  label,
  fixtures,
  userClubId,
  nextFixtureId,
  onNavigate,
}: {
  label: string;
  fixtures: Fixture[];
  userClubId: number;
  nextFixtureId: number | null;
  onNavigate: Navigate;
}) {
  return (
    <>
      <tr>
        <td
          colSpan={6}
          className="h-7 border-y border-line bg-ink-950/45 px-2 text-[12px] font-semibold uppercase tracking-[0.16em] text-faint"
        >
          {label}
        </td>
      </tr>
      {fixtures.map((fixture) => {
        const isUser = fixture.homeClubId === userClubId || fixture.awayClubId === userClubId;
        const isNext = fixture.id === nextFixtureId;
        const clickable = fixture.played || isUser;
        const badge = competitionBadge(fixture);
        return (
          <tr
            key={fixture.id}
            className={cn(
              "h-[31px] border-b border-line/60 transition-colors",
              clickable && "cursor-pointer hover:bg-ink-800/60",
              isUser && "bg-steel-400/[0.035]",
              isNext && "bg-steel-400/[0.08]",
            )}
            onClick={() => {
              if (clickable) onNavigate({ kind: "match", fixtureId: fixture.id });
            }}
          >
            <td className="px-2 text-[13px] tabnum text-muted">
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
            <td className="px-2">
              <div className="flex items-center gap-1.5 whitespace-nowrap">
                <span
                  className={cn(
                    "inline-flex h-[18px] items-center rounded border px-1 text-[10px] font-semibold tracking-[0.06em]",
                    badge.className,
                  )}
                >
                  {badge.label}
                </span>
                <span className="text-[12px] font-medium tabnum text-muted">
                  {roundLabel(fixture)}
                </span>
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
                <span className="w-8 shrink-0 text-[12px] tabnum text-muted">{fixture.homeShort}</span>
                <EntityLink
                  kind="club"
                  id={fixture.homeClubId}
                  label={fixture.homeName}
                  onNavigate={onNavigate}
                  className={cn(
                    "truncate",
                    isUser && fixture.homeClubId === userClubId && "font-medium text-steel-200",
                  )}
                />
                {isUser &&
                fixture.awayClubId === userClubId &&
                fixture.homeLeaguePosition ? (
                  <span className="shrink-0 text-[11px] tabnum text-muted">
                    ({ordinal(fixture.homeLeaguePosition)})
                  </span>
                ) : null}
              </div>
            </td>
            <td className="px-2 text-center">
              {fixture.played ? (
                <span className="inline-flex min-w-[56px] items-center justify-center gap-1 whitespace-nowrap rounded border border-line bg-ink-900 px-1.5 py-0.5 text-[12px] font-semibold tabnum text-paper">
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
                    isUser && fixture.awayClubId === userClubId && "font-medium text-steel-200",
                  )}
                />
                {isUser &&
                fixture.homeClubId === userClubId &&
                fixture.awayLeaguePosition ? (
                  <span className="shrink-0 text-[11px] tabnum text-muted">
                    ({ordinal(fixture.awayLeaguePosition)})
                  </span>
                ) : null}
                <span className="w-8 shrink-0 text-[12px] tabnum text-muted">{fixture.awayShort}</span>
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
            <td className="px-2 text-right text-[12px] uppercase tracking-[0.08em] text-muted">
              {isUser ? (fixture.homeClubId === userClubId ? "Home" : "Away") : "—"}
            </td>
          </tr>
        );
      })}
    </>
  );
}
