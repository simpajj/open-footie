import { useEffect, useState } from "react";

import { commands } from "../bindings";
import {
  EmptyState,
  EntityLink,
  ErrorBlock,
  FormPills,
  LoadingBlock,
  Panel,
  type Navigate,
} from "../components/ui";
import { cn, formatDate, ordinal, ratingClass } from "../lib/format";
import type { LiveMatch, MatchReport } from "../lib/models";

export function MatchScreen({
  fixtureId,
  onNavigate,
}: {
  fixtureId: number;
  onNavigate: Navigate;
}) {
  const [report, setReport] = useState<MatchReport | null>(null);
  const [liveReport, setLiveReport] = useState<LiveMatch | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setReport(null);
    void commands
      .getMatchReport(fixtureId)
      .then((next) => {
        if (!cancelled) setReport(next);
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
  }, [fixtureId]);

  useEffect(() => {
    let cancelled = false;
    setLiveReport(null);
    void commands
      .getLiveMatchReport(fixtureId)
      .then((next) => {
        if (!cancelled) setLiveReport(next);
      })
      .catch(() => {
        // A missing archive is normal for matches simulated in the background.
      });
    return () => {
      cancelled = true;
    };
  }, [fixtureId]);

  if (loading) {
    return (
      <Panel title="MATCH REPORT" className="h-full">
        <LoadingBlock label="LOADING MATCH REPORT" />
      </Panel>
    );
  }

  if (error || !report) {
    return (
      <Panel title="MATCH REPORT" className="h-full">
        <div className="p-3">
          <ErrorBlock message={error ?? "Match not found."} />
        </div>
      </Panel>
    );
  }

  const fixture = report.fixture;
  const homeWin = fixture.played && (fixture.homeGoals ?? 0) > (fixture.awayGoals ?? 0);
  const awayWin = fixture.played && (fixture.awayGoals ?? 0) > (fixture.homeGoals ?? 0);

  return (
    <div className="flex h-full min-h-0 flex-col gap-2 overflow-y-auto pr-0.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h1 className="text-[13px] font-semibold tracking-[0.18em] text-paper">MATCH REPORT</h1>
          <p className="mt-0.5 text-[10px] text-faint">
            {report.leagueName} · Matchday {fixture.matchday} · {formatDate(fixture.dateIso)} ·{" "}
            {report.venue}
          </p>
        </div>
        <div className="flex items-center gap-2">
          {fixture.isUserFixture ? (
            <span className="inline-flex h-7 items-center border border-mint/40 bg-mint/10 px-2 text-[9px] font-semibold tracking-[0.1em] text-mint">
              YOUR MATCH
            </span>
          ) : null}
          {report.liveAvailable ? (
            <button
              type="button"
              onClick={() => onNavigate({ kind: "live", fixtureId })}
              className="h-7 border border-mint/60 bg-mint/15 px-3 text-[10px] font-semibold tracking-[0.12em] text-mint hover:bg-mint/25"
            >
              PLAY MATCH
            </button>
          ) : null}
          <button
            type="button"
            onClick={() => onNavigate({ kind: "fixtures" })}
            className="h-7 border border-line bg-ink-850 px-2.5 text-[10px] tracking-[0.08em] text-muted hover:border-mint/40 hover:text-mint"
          >
            ALL FIXTURES
          </button>
        </div>
      </div>

      <Panel bodyClassName="p-0">
        <div className="grid grid-cols-[1fr_auto_1fr] items-center gap-2 px-4 py-5">
          <MatchTeamLink
            clubId={report.home.clubId}
            name={report.home.clubName}
            short={report.home.clubShort}
            position={report.home.position}
            form={report.home.form}
            side="home"
            onNavigate={onNavigate}
          />
          <div className="flex flex-col items-center gap-1 px-4">
            {fixture.played ? (
              <p className="text-4xl font-semibold tabnum tracking-[0.06em] text-paper">
                <span className={cn(homeWin && "text-mint")}>{fixture.homeGoals}</span>
                <span className="mx-2 text-faint">–</span>
                <span className={cn(awayWin && "text-mint")}>{fixture.awayGoals}</span>
              </p>
            ) : (
              <p className="text-2xl font-semibold tracking-[0.2em] text-faint">VS</p>
            )}
            <p className="text-[9px] tracking-[0.18em] text-faint">
              {fixture.played ? (homeWin ? "HOME WIN" : awayWin ? "AWAY WIN" : "DRAW") : "UPCOMING"}
            </p>
          </div>
          <MatchTeamLink
            clubId={report.away.clubId}
            name={report.away.clubName}
            short={report.away.clubShort}
            position={report.away.position}
            form={report.away.form}
            side="away"
            onNavigate={onNavigate}
          />
        </div>
        <div className="flex flex-wrap items-center justify-center gap-x-6 gap-y-1 border-t border-line-soft px-3 py-2 text-[9px] tracking-[0.1em] text-faint">
          <span>{formatDate(fixture.dateIso)}</span>
          <span>{report.venue.toUpperCase()}</span>
          <span>{report.leagueName.toUpperCase()}</span>
          <span>MATCHDAY {fixture.matchday}</span>
        </div>
      </Panel>

      {liveReport ? <LiveStatsPanel live={liveReport} /> : null}

      <div className="grid gap-2 md:grid-cols-2">
        <Panel title="HOME FORM" bodyClassName="p-3">
          <div className="flex items-center justify-between gap-3">
            <div>
              <p className="text-[10px] text-faint">Last five</p>
              <FormPills results={report.home.form} className="mt-1" empty="No matches played" />
            </div>
            <div className="text-right">
              <p className="text-[10px] text-faint">League position</p>
              <p className="text-lg font-semibold tabnum text-paper">
                {report.home.position ? ordinal(report.home.position) : "—"}
              </p>
            </div>
          </div>
          <div className="mt-3 border-t border-line-soft pt-2">
            <p className="text-[9px] tracking-[0.14em] text-faint">TOP SCORER</p>
            {report.home.topScorer ? (
              <div className="mt-1 flex items-center justify-between gap-2 text-[11px]">
                <EntityLink
                  kind="player"
                  id={report.home.topScorer.playerId}
                  label={report.home.topScorer.playerName}
                  onNavigate={onNavigate}
                />
                <span className="tabnum text-mint">{report.home.topScorer.goals}</span>
              </div>
            ) : (
              <p className="mt-1 text-[10px] text-faint">No goals yet.</p>
            )}
          </div>
        </Panel>

        <Panel title="AWAY FORM" bodyClassName="p-3">
          <div className="flex items-center justify-between gap-3">
            <div>
              <p className="text-[10px] text-faint">Last five</p>
              <FormPills results={report.away.form} className="mt-1" empty="No matches played" />
            </div>
            <div className="text-right">
              <p className="text-[10px] text-faint">League position</p>
              <p className="text-lg font-semibold tabnum text-paper">
                {report.away.position ? ordinal(report.away.position) : "—"}
              </p>
            </div>
          </div>
          <div className="mt-3 border-t border-line-soft pt-2">
            <p className="text-[9px] tracking-[0.14em] text-faint">TOP SCORER</p>
            {report.away.topScorer ? (
              <div className="mt-1 flex items-center justify-between gap-2 text-[11px]">
                <EntityLink
                  kind="player"
                  id={report.away.topScorer.playerId}
                  label={report.away.topScorer.playerName}
                  onNavigate={onNavigate}
                />
                <span className="tabnum text-mint">{report.away.topScorer.goals}</span>
              </div>
            ) : (
              <p className="mt-1 text-[10px] text-faint">No goals yet.</p>
            )}
          </div>
        </Panel>
      </div>

      <Panel title="HEAD TO HEAD · RECENT MEETINGS" bodyClassName="min-h-0">
        {report.recentMeetings.length === 0 ? (
          <EmptyState title="FIRST MEETING" body="These clubs have not met earlier in the loaded season." />
        ) : (
          <table className="w-full min-w-[560px] border-collapse text-left text-[11px]">
            <thead className="bg-ink-850">
              <tr>
                <th className="h-8 px-2 text-[9px] font-medium tracking-[0.12em] text-faint">DATE</th>
                <th className="h-8 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">HOME</th>
                <th className="h-8 w-20 px-2 text-center text-[9px] font-medium tracking-[0.12em] text-faint">SCORE</th>
                <th className="h-8 px-2 text-[9px] font-medium tracking-[0.12em] text-faint">AWAY</th>
                <th className="h-8 w-16 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">MD</th>
              </tr>
            </thead>
            <tbody>
              {report.recentMeetings.map((meeting) => (
                <tr
                  key={meeting.id}
                  className="h-[30px] cursor-pointer border-b border-line-soft/60 hover:bg-mint/[0.045]"
                  onClick={() => onNavigate({ kind: "match", fixtureId: meeting.id })}
                >
                  <td className="px-2 text-[10px] tabnum text-faint">{formatDate(meeting.dateIso)}</td>
                  <td className="px-2 text-right">
                    <EntityLink
                      kind="club"
                      id={meeting.homeClubId}
                      label={meeting.homeName}
                      onNavigate={onNavigate}
                    />
                  </td>
                  <td className="px-2 text-center tabnum text-paper">
                    {meeting.homeGoals}–{meeting.awayGoals}
                  </td>
                  <td className="px-2">
                    <EntityLink
                      kind="club"
                      id={meeting.awayClubId}
                      label={meeting.awayName}
                      onNavigate={onNavigate}
                    />
                  </td>
                  <td className="px-2 text-right text-[10px] tabnum text-faint">{meeting.matchday}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Panel>

      <div className="flex flex-wrap items-center justify-between gap-2 text-[9px] tracking-[0.1em] text-faint">
        <span>
          {fixture.played
            ? `RESULT: ${fixture.homeName.toUpperCase()} ${fixture.homeGoals}–${fixture.awayGoals} ${fixture.awayName.toUpperCase()}`
            : "FIXTURE PREVIEW · RESULT NOT YET PLAYED"}
        </span>
        <span>CLICK A CLUB OR PLAYER NAME TO FOLLOW THE LINK</span>
      </div>
    </div>
  );
}

function MatchTeamLink({
  clubId,
  name,
  short,
  position,
  form,
  side,
  onNavigate,
}: {
  clubId: number;
  name: string;
  short: string;
  position: number | null;
  form: string[];
  side: "home" | "away";
  onNavigate: Navigate;
}) {
  return (
    <div
      className={cn(
        "flex min-w-0 flex-col gap-1",
        side === "home" ? "items-start text-left" : "items-end text-right",
      )}
    >
      <span className="text-[9px] tabnum tracking-[0.16em] text-faint">{short}</span>
      <EntityLink
        kind="club"
        id={clubId}
        label={name}
        onNavigate={onNavigate}
        className="max-w-full text-base font-semibold"
      />
      <span className="text-[10px] text-faint">
        {position ? `${position}${position === 1 ? "ST" : position === 2 ? "ND" : position === 3 ? "RD" : "TH"} in the table` : "Unplaced"}
      </span>
      <FormPills results={form} empty="No form" />
    </div>
  );
}

function LiveStatsPanel({ live }: { live: LiveMatch }) {
  const homeRatings = [...live.home.players]
    .filter((player) => player.rating !== null)
    .sort((first, second) => (second.rating ?? 0) - (first.rating ?? 0))
    .slice(0, 5);
  const awayRatings = [...live.away.players]
    .filter((player) => player.rating !== null)
    .sort((first, second) => (second.rating ?? 0) - (first.rating ?? 0))
    .slice(0, 5);
  const rows = [
    {
      label: "POSSESSION",
      home: `${(live.stats.possessionHome ?? 50).toFixed(0)}%`,
      away: `${(live.stats.possessionAway ?? 50).toFixed(0)}%`,
    },
    { label: "SHOTS", home: live.stats.home.shots, away: live.stats.away.shots },
    {
      label: "ON TARGET",
      home: live.stats.home.shotsOnTarget,
      away: live.stats.away.shotsOnTarget,
    },
    { label: "FOULS", home: live.stats.home.fouls, away: live.stats.away.fouls },
    {
      label: "EXPECTED GOALS",
      home: (live.stats.home.xg ?? 0).toFixed(2),
      away: (live.stats.away.xg ?? 0).toFixed(2),
    },
  ];
  return (
    <Panel
      title="LIVE MATCH STATISTICS · SAVED TO SQLITE"
      right={<span className="text-[9px] tracking-[0.1em] text-faint">90 MINUTES</span>}
      bodyClassName="p-3"
    >
      <div className="grid gap-3 md:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
        <div className="flex flex-col gap-1">
          {rows.map((row) => (
            <div
              key={row.label}
              className="flex h-[24px] items-center justify-between border-b border-line-soft/60 text-[10px]"
            >
              <span className="w-12 tabnum text-paper">{row.home}</span>
              <span className="tracking-[0.1em] text-faint">{row.label}</span>
              <span className="w-12 text-right tabnum text-paper">{row.away}</span>
            </div>
          ))}
        </div>
        <div className="grid grid-cols-2 gap-2">
          <RatingTop team={live.home.name} players={homeRatings} />
          <RatingTop team={live.away.name} players={awayRatings} />
        </div>
      </div>
    </Panel>
  );
}

function RatingTop({
  team,
  players,
}: {
  team: string;
  players: LiveMatch["home"]["players"];
}) {
  return (
    <div className="min-w-0">
      <p className="truncate text-[8px] tracking-[0.12em] text-faint">{team.toUpperCase()}</p>
      <div className="mt-1 divide-y divide-line-soft/50">
        {players.map((player) => (
          <div key={player.id} className="flex h-[21px] items-center gap-1 text-[9px]">
            <span className="min-w-0 flex-1 truncate text-muted">{player.name}</span>
            <span className="text-[8px] tabnum text-faint">{player.position}</span>
            <span className={cn("w-7 text-right tabnum", ratingClass(player.rating ?? 0))}>
              {player.rating == null ? "—" : player.rating.toFixed(1)}
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}
