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
import { cn, formatDate, ordinal } from "../lib/format";
import type { MatchReport } from "../lib/models";

export function MatchScreen({
  fixtureId,
  onNavigate,
}: {
  fixtureId: number;
  onNavigate: Navigate;
}) {
  const [report, setReport] = useState<MatchReport | null>(null);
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
