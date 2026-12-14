import { useEffect, useMemo, useState } from "react";

import { commands } from "../bindings";
import {
  EmptyState,
  EntityLink,
  ErrorBlock,
  LoadingBlock,
  Panel,
  type Navigate,
} from "../components/ui";
import { cn, formatShortDate } from "../lib/format";
import type { Fixture, LeagueSummary } from "../lib/models";

type FixtureFilter = "ALL" | "RESULTS" | "UPCOMING";

export function FixturesScreen({
  leagues,
  initialFixtures,
  userLeagueId,
  userClubId,
  onNavigate,
}: {
  leagues: LeagueSummary[];
  initialFixtures: Fixture[];
  userLeagueId: number;
  userClubId: number;
  onNavigate: Navigate;
}) {
  const [leagueId, setLeagueId] = useState(userLeagueId);
  const [fixtures, setFixtures] = useState<Fixture[]>(initialFixtures);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState<FixtureFilter>("ALL");
  const [myClubOnly, setMyClubOnly] = useState(false);

  useEffect(() => {
    if (leagueId === userLeagueId) {
      setFixtures(initialFixtures);
      setError(null);
      setLoading(false);
    }
  }, [initialFixtures, leagueId, userLeagueId]);

  useEffect(() => {
    if (leagueId === userLeagueId) return;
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
  }, [leagueId, userLeagueId]);

  const grouped = useMemo(() => {
    const filtered = fixtures.filter((fixture) => {
      if (myClubOnly && fixture.homeClubId !== userClubId && fixture.awayClubId !== userClubId) {
        return false;
      }
      if (filter === "RESULTS") return fixture.played;
      if (filter === "UPCOMING") return !fixture.played;
      return true;
    });
    const groups = new Map<number, Fixture[]>();
    for (const fixture of filtered) {
      const list = groups.get(fixture.matchday) ?? [];
      list.push(fixture);
      groups.set(fixture.matchday, list);
    }
    return [...groups.entries()].sort((first, second) => first[0] - second[0]);
  }, [fixtures, filter, myClubOnly, userClubId]);

  const league = leagues.find((entry) => entry.id === leagueId) ?? null;
  const nextFixture = fixtures.find((fixture) => !fixture.played);

  return (
    <div className="flex h-full min-h-0 flex-col gap-2">
      <div className="flex flex-wrap items-end justify-between gap-2">
        <div>
          <h1 className="text-[13px] font-semibold tracking-[0.18em] text-paper">FIXTURES</h1>
          <p className="mt-0.5 text-[10px] text-faint">
            {league?.name ?? "League"} · {nextFixture ? `next ${nextFixture.date}` : "season complete"}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <div className="flex items-center">
            {(["ALL", "RESULTS", "UPCOMING"] as const).map((value) => (
              <button
                key={value}
                type="button"
                onClick={() => setFilter(value)}
                className={cn(
                  "-ml-px h-7 border px-2 text-[9px] tracking-[0.1em] first:ml-0",
                  filter === value ? "segmented-active relative z-10" : "segmented",
                )}
              >
                {value}
              </button>
            ))}
          </div>
          <button
            type="button"
            onClick={() => setMyClubOnly((value) => !value)}
            className={cn(
              "h-7 border px-2 text-[9px] tracking-[0.1em]",
              myClubOnly ? "segmented-active" : "segmented",
            )}
          >
            MY CLUB
          </button>
          <label className="flex items-center gap-2 text-[9px] tracking-[0.12em] text-faint">
            DIVISION
            <select
              value={leagueId}
              onChange={(event) => setLeagueId(Number(event.target.value))}
              className="h-7 border border-line bg-ink-900 px-2 text-[10px] text-paper outline-none focus:border-mint/50"
            >
              {leagues.map((entry) => (
                <option key={entry.id} value={entry.id}>
                  {entry.nation} · {entry.name} (T{entry.tier})
                </option>
              ))}
            </select>
          </label>
        </div>
      </div>

      {error ? <ErrorBlock message={error} /> : null}

      <Panel
        className="min-h-0 flex-1"
        title={`${grouped.reduce((total, entry) => total + entry[1].length, 0)} FIXTURES`}
        right={
          <span className="text-[9px] tracking-[0.1em] text-faint">
            CLICK A RESULT FOR THE MATCH REPORT
          </span>
        }
        bodyClassName="min-h-0 overflow-auto"
      >
        {loading ? (
          <LoadingBlock label="LOADING FIXTURES" />
        ) : grouped.length === 0 ? (
          <EmptyState title="NO FIXTURES" body="No matches match the current filter." />
        ) : (
          <table className="w-full min-w-[780px] border-collapse text-left text-[11px]">
            <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
              <tr>
                <th className="h-8 w-20 px-2 text-[9px] font-medium tracking-[0.12em] text-faint">DATE</th>
                <th className="h-8 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">HOME</th>
                <th className="h-8 w-24 px-2 text-center text-[9px] font-medium tracking-[0.12em] text-faint">SCORE</th>
                <th className="h-8 px-2 text-[9px] font-medium tracking-[0.12em] text-faint">AWAY</th>
                <th className="h-8 w-24 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">REPORT</th>
              </tr>
            </thead>
            <tbody>
              {grouped.map(([matchday, matchdayFixtures]) => (
                <MatchdayGroup
                  key={matchday}
                  matchday={matchday}
                  fixtures={matchdayFixtures}
                  userClubId={userClubId}
                  onNavigate={onNavigate}
                />
              ))}
            </tbody>
          </table>
        )}
      </Panel>

      <div className="flex items-center justify-between text-[9px] tracking-[0.1em] text-faint">
        <span>{fixtures.filter((fixture) => fixture.played).length} results · {fixtures.filter((fixture) => !fixture.played).length} to play</span>
        <span>MATCH REPORTS OPEN IN THE HISTORY STACK</span>
      </div>
    </div>
  );
}

function MatchdayGroup({
  matchday,
  fixtures,
  userClubId,
  onNavigate,
}: {
  matchday: number;
  fixtures: Fixture[];
  userClubId: number;
  onNavigate: Navigate;
}) {
  return (
    <>
      <tr>
        <td colSpan={5} className="h-7 border-y border-line-soft bg-ink-950 px-2 text-[9px] font-semibold tracking-[0.18em] text-mint/70">
          MATCHDAY {matchday}
        </td>
      </tr>
      {fixtures.map((fixture) => {
        const isUser = fixture.homeClubId === userClubId || fixture.awayClubId === userClubId;
        const clickable = fixture.played || isUser;
        return (
          <tr
            key={fixture.id}
            className={cn(
              "h-[30px] border-b border-line-soft/60",
              clickable && "cursor-pointer hover:bg-mint/[0.045]",
              isUser && "bg-mint/[0.045]",
              isUser && !fixture.played && "border-l-2 border-l-mint/50",
            )}
            onClick={() => {
              if (clickable) onNavigate({ kind: "match", fixtureId: fixture.id });
            }}
          >
            <td className="px-2 text-[10px] tabnum text-faint">{formatShortDate(fixture.dateIso)}</td>
            <td className="px-2 text-right">
              <div className="flex items-center justify-end gap-2">
                <span className="w-8 text-[9px] tabnum text-faint">{fixture.homeShort}</span>
                <EntityLink
                  kind="club"
                  id={fixture.homeClubId}
                  label={fixture.homeName}
                  onNavigate={onNavigate}
                  className={cn("truncate", isUser && (fixture.homeClubId === userClubId ? "text-mint" : ""))}
                />
              </div>
            </td>
            <td className="px-2 text-center">
              {fixture.played ? (
                <span className="inline-flex min-w-14 items-center justify-center gap-1 border border-line bg-ink-850 px-1.5 py-0.5 text-[11px] font-semibold tabnum text-paper">
                  {fixture.homeGoals}
                  <span className="text-faint">-</span>
                  {fixture.awayGoals}
                </span>
              ) : (
                <span className="inline-flex min-w-14 items-center justify-center border border-line/60 bg-ink-900 px-1.5 py-0.5 text-[10px] text-faint">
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
                  className={cn("truncate", isUser && (fixture.awayClubId === userClubId ? "text-mint" : ""))}
                />
                <span className="w-8 text-[9px] tabnum text-faint">{fixture.awayShort}</span>
              </div>
            </td>
            <td className="px-2 text-right text-[9px] tracking-[0.1em]">
              {clickable ? (
                <span className="text-mint/70">OPEN →</span>
              ) : (
                <span className="text-line">—</span>
              )}
            </td>
          </tr>
        );
      })}
    </>
  );
}
