import { useEffect, useMemo, useState } from "react";

import { commands } from "../bindings";
import { ClubBadge } from "../components/ClubBadge";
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
import type { LiveMatch, MatchIdentityPulse, MatchReport } from "../lib/models";

type Side = "home" | "away";
type ReportClubProfile = MatchReport["home"];

type ReportEvent = {
  minute: number;
  side: Side | null;
  kind: string;
  playerId: number | null;
  playerName: string;
  partnerId: number | null;
  partnerName: string | null;
  reason: string | null;
  scoreHome: number | null;
  scoreAway: number | null;
};

type TeamStats = {
  shots: number;
  shotsOnTarget: number;
  fouls: number;
  yellowCards: number;
  redCards: number;
};

type ReportStats = {
  possessionHome: number;
  possessionAway: number;
  home: TeamStats;
  away: TeamStats;
};

type MatchDetail = {
  stats: ReportStats;
  events: ReportEvent[];
};

function sideOf(value: string | null | undefined): Side | null {
  return value === "home" || value === "away" ? value : null;
}

function normalizeReportDetail(report: MatchReport, live: LiveMatch | null): MatchDetail | null {
  if (report.stats) {
    const stats = report.stats;
    return {
      stats: {
        possessionHome: stats.possessionHome ?? 50,
        possessionAway: stats.possessionAway ?? 50,
        home: {
          shots: stats.home.shots,
          shotsOnTarget: stats.home.shotsOnTarget,
          fouls: stats.home.fouls,
          yellowCards: stats.home.yellowCards,
          redCards: stats.home.redCards,
        },
        away: {
          shots: stats.away.shots,
          shotsOnTarget: stats.away.shotsOnTarget,
          fouls: stats.away.fouls,
          yellowCards: stats.away.yellowCards,
          redCards: stats.away.redCards,
        },
      },
      events: report.events
        .map((event) => ({
          minute: event.minute,
          side: sideOf(event.side),
          kind: event.kind,
          playerId: event.playerId ?? null,
          playerName: event.playerName ?? "Unknown player",
          partnerId: event.partnerId ?? null,
          partnerName: event.partnerName ?? null,
          reason: event.reason ?? null,
          scoreHome: event.scoreHome ?? null,
          scoreAway: event.scoreAway ?? null,
        }))
        .sort((first, second) => first.minute - second.minute),
    };
  }
  // Older live archives still carry the full event stream and stats even when
  // the career save predates compact match details.
  if (live) {
    const possessionHome = live.stats.possessionHome ?? 50;
    const possessionAway = live.stats.possessionAway ?? 100 - possessionHome;
    const events = live.events
      .filter((event) =>
        ["goal", "yellow_card", "red_card", "substitution", "injury"].includes(event.kind),
      )
      .map((event) => ({
        minute: event.minute,
        side: sideOf(event.side),
        kind: event.kind,
        playerId: event.actorId ?? null,
        playerName: event.actorName ?? "Unknown player",
        partnerId: event.partnerId ?? null,
        partnerName: event.partnerName ?? null,
        reason: event.reason ?? event.severity ?? null,
        scoreHome: event.scoreHome ?? null,
        scoreAway: event.scoreAway ?? null,
      }))
      .sort((first, second) => first.minute - second.minute);
    return {
      stats: {
        possessionHome,
        possessionAway,
        home: {
          shots: live.stats.home.shots,
          shotsOnTarget: live.stats.home.shotsOnTarget,
          fouls: live.stats.home.fouls,
          yellowCards: live.stats.home.yellowCards,
          redCards: live.stats.home.redCards,
        },
        away: {
          shots: live.stats.away.shots,
          shotsOnTarget: live.stats.away.shotsOnTarget,
          fouls: live.stats.away.fouls,
          yellowCards: live.stats.away.yellowCards,
          redCards: live.stats.away.redCards,
        },
      },
      events,
    };
  }
  return null;
}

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

  const detail = useMemo(
    () => (report ? normalizeReportDetail(report, liveReport) : null),
    [report, liveReport],
  );

  if (loading) {
    return (
      <Panel title="Match report" className="h-full">
        <LoadingBlock label="Loading match report" />
      </Panel>
    );
  }

  if (error || !report) {
    return (
      <Panel title="Match report" className="h-full">
        <div className="p-3">
          <ErrorBlock message={error ?? "Match not found."} />
        </div>
      </Panel>
    );
  }

  const fixture = report.fixture;
  const homeWin = fixture.played && (fixture.homeGoals ?? 0) > (fixture.awayGoals ?? 0);
  const awayWin = fixture.played && (fixture.awayGoals ?? 0) > (fixture.homeGoals ?? 0);
  const homeGoals =
    detail?.events.filter((event) => event.kind === "goal" && event.side === "home") ?? [];
  const awayGoals =
    detail?.events.filter((event) => event.kind === "goal" && event.side === "away") ?? [];
  const homeReds =
    detail?.events.filter((event) => event.kind === "red_card" && event.side === "home") ?? [];
  const awayReds =
    detail?.events.filter((event) => event.kind === "red_card" && event.side === "away") ?? [];

  return (
    <div className="flex h-full min-h-0 flex-col gap-2 overflow-y-auto pr-0.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h1 className="text-[13px] font-semibold tracking-[0.18em] text-paper">Match report</h1>
          <p className="mt-0.5 text-[13px] tabnum text-faint">
            {report.leagueName} ·{" "}
            {fixture.isCup ? (fixture.stageLabel ?? "Cup tie") : `Matchday ${fixture.matchday}`} ·{" "}
            {formatDate(fixture.dateIso)} · {report.venue}
          </p>
        </div>
        <div className="flex items-center gap-2">
          {fixture.isUserFixture ? (
            <span className="inline-flex h-7 items-center border border-mint/40 bg-mint/10 px-2 text-[12px] font-semibold tracking-[0.1em] text-mint">
              YOUR MATCH
            </span>
          ) : null}
          {report.liveAvailable ? (
            <button
              type="button"
              onClick={() => onNavigate({ kind: "pre_match", fixtureId })}
              className="h-7 border border-mint/60 bg-mint/15 px-3 text-[12px] font-semibold tracking-[0.12em] text-mint hover:bg-mint/25"
            >
              PLAY MATCH
            </button>
          ) : null}
          <button
            type="button"
            onClick={() => onNavigate({ kind: "fixtures" })}
            className="h-7 border border-line bg-ink-850 px-2.5 text-[12px] tracking-[0.08em] text-muted hover:border-mint/40 hover:text-mint"
          >
            ALL FIXTURES
          </button>
        </div>
      </div>

      {fixture.played && (report.homeIdentityPulse || report.awayIdentityPulse) ? (
        <IdentityPulseStrip
          homePulse={report.homeIdentityPulse}
          awayPulse={report.awayIdentityPulse}
          homeShort={report.home.clubShort}
          awayShort={report.away.clubShort}
          homeClubId={report.home.clubId}
          awayClubId={report.away.clubId}
          onNavigate={onNavigate}
        />
      ) : null}

      <Panel bodyClassName="p-0">
        <div className="grid grid-cols-[1fr_auto_1fr] items-center gap-2 px-4 py-5">
          <MatchTeamLink
            clubId={report.home.clubId}
            name={report.home.clubName}
            short={report.home.clubShort}
            primaryColor={report.home.primaryColor}
            secondaryColor={report.home.secondaryColor}
            badgeShape={report.home.badgeShape}
            badgePattern={report.home.badgePattern}
            badgeMotif={report.home.badgeMotif}
            badgeEstablished={report.home.badgeEstablished}
            badgeText={report.home.badgeText}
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
            <p className="text-[12px] tracking-[0.18em] text-faint">
              {fixture.played
                ? report.shootout
                  ? "After extra time"
                  : report.extraTime
                    ? "After extra time"
                    : homeWin
                      ? "Home win"
                      : awayWin
                        ? "Away win"
                        : "Draw"
                : "Upcoming"}
            </p>
            {report.shootout ? (
              <div className="rounded-md border border-amber-400/30 bg-amber-400/10 px-2.5 py-1 text-center">
                <p className="text-[11px] font-semibold uppercase tracking-[0.12em] text-amber-300">
                  Penalties {report.shootout.homePenalties}–{report.shootout.awayPenalties}
                  {report.shootout.suddenDeath ? " · sudden death" : ""}
                </p>
                <div className="mt-1 flex flex-wrap items-center justify-center gap-1">
                  {report.shootout.kicks.map((kick, index) => (
                    <span
                      key={`${kick.side}-${index}`}
                      title={`${kick.playerName} (${kick.side === "home" ? report.home.clubShort : report.away.clubShort}) ${kick.scored ? "scored" : "missed"}`}
                      className={cn(
                        "inline-flex h-4 w-4 items-center justify-center rounded-full border text-[9px] font-bold",
                        kick.scored
                          ? "border-mint/50 bg-mint/20 text-mint"
                          : "border-red-400/50 bg-red-400/10 text-red-300",
                      )}
                    >
                      {kick.scored ? "✓" : "×"}
                    </span>
                  ))}
                </div>
              </div>
            ) : null}
          </div>
          <MatchTeamLink
            clubId={report.away.clubId}
            name={report.away.clubName}
            short={report.away.clubShort}
            primaryColor={report.away.primaryColor}
            secondaryColor={report.away.secondaryColor}
            badgeShape={report.away.badgeShape}
            badgePattern={report.away.badgePattern}
            badgeMotif={report.away.badgeMotif}
            badgeEstablished={report.away.badgeEstablished}
            badgeText={report.away.badgeText}
            position={report.away.position}
            form={report.away.form}
            side="away"
            onNavigate={onNavigate}
          />
        </div>
        {fixture.played && detail ? (
          <div className="grid grid-cols-2 gap-4 border-t border-line-soft px-4 py-2 text-[12px]">
            <SideSummary
              side="home"
              goals={homeGoals}
              redCards={homeReds}
              onNavigate={onNavigate}
            />
            <SideSummary
              side="away"
              goals={awayGoals}
              redCards={awayReds}
              onNavigate={onNavigate}
            />
          </div>
        ) : null}
        <div className="flex flex-wrap items-center justify-center gap-x-6 gap-y-1 border-t border-line-soft px-3 py-2 text-[12px] tracking-[0.1em] text-faint">
          <span className="tabnum">{formatDate(fixture.dateIso)}</span>
          <span>{report.venue.toUpperCase()}</span>
          <span>{report.leagueName.toUpperCase()}</span>
          <span>
            {fixture.isCup
              ? (fixture.stageLabel ?? "Cup tie").toUpperCase()
              : `MATCHDAY ${fixture.matchday}`}
          </span>
        </div>
      </Panel>

      {fixture.played ? (
        detail ? (
          <div className="grid gap-2 lg:grid-cols-[minmax(0,0.9fr)_minmax(0,1.1fr)]">
            <MatchStatsPanel
              stats={detail.stats}
              homeShort={report.home.clubShort}
              awayShort={report.away.clubShort}
              homeClubId={report.home.clubId}
              awayClubId={report.away.clubId}
              onNavigate={onNavigate}
            />
            <KeyEventsPanel
              events={detail.events}
              homeShort={report.home.clubShort}
              awayShort={report.away.clubShort}
              homeClubId={report.home.clubId}
              awayClubId={report.away.clubId}
              onNavigate={onNavigate}
            />
          </div>
        ) : (
          <Panel title="Match stats & events" bodyClassName="px-3 py-3">
            <p className="text-[13px] leading-relaxed text-muted">
              Detailed stats and events were not saved for this archived fixture. The final score,
              league table, and form remain up to date.
            </p>
          </Panel>
        )
      ) : null}

      <div className="grid gap-2 md:grid-cols-2">
        <Panel title="Home form" bodyClassName="p-3">
          <div className="flex items-center justify-between gap-3">
            <div>
              <p className="text-[13px] text-faint">Last five</p>
              <FormPills results={report.home.form} className="mt-1" empty="No matches played" />
            </div>
            <div className="text-right">
              <p className="text-[13px] text-faint">League position</p>
              <p className="text-lg font-semibold tabnum text-paper">
                {report.home.position ? ordinal(report.home.position) : "—"}
              </p>
            </div>
          </div>
          <div className="mt-3 border-t border-line-soft pt-2">
            <p className="text-[12px] tracking-[0.14em] text-faint">Top scorer</p>
            {report.home.topScorer ? (
              <div className="mt-1 flex items-center justify-between gap-2 text-[13px]">
                <EntityLink
                  kind="player"
                  id={report.home.topScorer.playerId}
                  label={report.home.topScorer.playerName}
                  onNavigate={onNavigate}
                />
                <span className="tabnum text-mint">{report.home.topScorer.goals}</span>
              </div>
            ) : (
              <p className="mt-1 text-[13px] text-faint">No goals yet.</p>
            )}
          </div>
        </Panel>

        <Panel title="Away form" bodyClassName="p-3">
          <div className="flex items-center justify-between gap-3">
            <div>
              <p className="text-[13px] text-faint">Last five</p>
              <FormPills results={report.away.form} className="mt-1" empty="No matches played" />
            </div>
            <div className="text-right">
              <p className="text-[13px] text-faint">League position</p>
              <p className="text-lg font-semibold tabnum text-paper">
                {report.away.position ? ordinal(report.away.position) : "—"}
              </p>
            </div>
          </div>
          <div className="mt-3 border-t border-line-soft pt-2">
            <p className="text-[12px] tracking-[0.14em] text-faint">Top scorer</p>
            {report.away.topScorer ? (
              <div className="mt-1 flex items-center justify-between gap-2 text-[13px]">
                <EntityLink
                  kind="player"
                  id={report.away.topScorer.playerId}
                  label={report.away.topScorer.playerName}
                  onNavigate={onNavigate}
                />
                <span className="tabnum text-mint">{report.away.topScorer.goals}</span>
              </div>
            ) : (
              <p className="mt-1 text-[13px] text-faint">No goals yet.</p>
            )}
          </div>
        </Panel>
      </div>

      <Panel title="Head to head · recent meetings" bodyClassName="min-h-0">
        {report.recentMeetings.length === 0 ? (
          <EmptyState title="First meeting" body="These clubs have not met earlier in the loaded season." />
        ) : (
          <table className="w-full min-w-[560px] border-collapse text-left text-[13px]">
            <thead className="bg-ink-850">
              <tr>
                <th className="h-8 px-2 text-[12px] font-semibold tracking-[0.12em] text-faint">DATE</th>
                <th className="h-8 px-2 text-right text-[12px] font-semibold tracking-[0.12em] text-faint">HOME</th>
                <th className="h-8 w-20 px-2 text-center text-[12px] font-semibold tracking-[0.12em] text-faint">SCORE</th>
                <th className="h-8 px-2 text-[12px] font-semibold tracking-[0.12em] text-faint">AWAY</th>
                <th className="h-8 w-16 px-2 text-right text-[12px] font-semibold tracking-[0.12em] text-faint">MD</th>
              </tr>
            </thead>
            <tbody>
              {report.recentMeetings.map((meeting) => (
                <tr
                  key={meeting.id}
                  className="h-[30px] cursor-pointer border-b border-line-soft/60 hover:bg-mint/[0.045]"
                  onClick={() => onNavigate({ kind: "match", fixtureId: meeting.id })}
                >
                  <td className="px-2 text-[13px] tabnum text-faint">{formatDate(meeting.dateIso)}</td>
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
                  <td className="px-2 text-right text-[13px] tabnum text-faint">{meeting.matchday}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Panel>

      <div className="flex flex-wrap items-center justify-between gap-2 text-[13px] text-faint">
        <span className="inline-flex flex-wrap items-center gap-1">
          {fixture.played ? (
            <>
              <EntityLink
                kind="club"
                id={report.home.clubId}
                label={fixture.homeName}
                onNavigate={onNavigate}
                className="font-normal text-faint"
              />{" "}
              <span className="tabnum">
                {fixture.homeGoals}–{fixture.awayGoals}
              </span>{" "}
              <EntityLink
                kind="club"
                id={report.away.clubId}
                label={fixture.awayName}
                onNavigate={onNavigate}
                className="font-normal text-faint"
              />
            </>
          ) : (
            "Fixture preview · result not yet played"
          )}
        </span>
      </div>
    </div>
  );
}

function IdentityPulseStrip({
  homePulse,
  awayPulse,
  homeShort,
  awayShort,
  homeClubId,
  awayClubId,
  onNavigate,
}: {
  homePulse: MatchIdentityPulse | null;
  awayPulse: MatchIdentityPulse | null;
  homeShort: string;
  awayShort: string;
  homeClubId: number;
  awayClubId: number;
  onNavigate: Navigate;
}) {
  const sides: Array<{ short: string; clubId: number; pulse: MatchIdentityPulse | null }> = [
    { short: homeShort, clubId: homeClubId, pulse: homePulse },
    { short: awayShort, clubId: awayClubId, pulse: awayPulse },
  ];
  return (
    <Panel title="Identity pulse" bodyClassName="grid gap-2 p-2 sm:grid-cols-2">
      {sides.map(({ short, clubId, pulse }) =>
        pulse ? (
          <div
            key={short}
            className="flex min-w-0 flex-col gap-1 rounded-md border border-line bg-ink-950 px-2.5 py-1.5"
          >
            <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
              <EntityLink
                kind="club"
                id={clubId}
                label={short}
                onNavigate={onNavigate}
                className="text-[12px] font-semibold tracking-[0.08em] text-faint"
              />
              <span className="min-w-0 truncate text-[12px] text-muted">{pulse.presetLabel}</span>
              <span
                title={pulse.verdictDetail}
                className={cn(
                  "ml-auto inline-flex h-[20px] shrink-0 items-center rounded border px-1.5 text-[11px] font-semibold",
                  pulse.verdict === "legacy"
                    ? "border-line bg-ink-800 text-muted"
                    : pulse.verdict === "executed_to_plan"
                      ? "border-emerald-400/30 bg-emerald-400/10 text-emerald-300"
                      : pulse.verdict === "tactical_mismatch"
                        ? "border-red-400/30 bg-red-400/10 text-red-300"
                        : pulse.verdict === "outperformed_intent"
                          ? "border-sky-400/30 bg-sky-400/10 text-sky-300"
                          : "border-amber-400/30 bg-amber-400/10 text-amber-300",
                )}
              >
                {pulse.verdictLabel}
              </span>
            </div>
            <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
              <span
                className={cn(
                  "text-[18px] font-semibold tabnum",
                  pulse.verdict === "legacy"
                    ? "text-faint"
                    : pulse.alignmentScore >= 75
                      ? "text-emerald-300"
                      : pulse.alignmentScore >= 65
                        ? "text-sky-300"
                        : "text-amber-300",
                )}
              >
                {pulse.verdict === "legacy" ? "—" : `${pulse.alignmentScore}%`}
                <span className="ml-1 text-[11px] font-medium uppercase tracking-[0.08em] text-faint">
                  overall
                </span>
              </span>
              <span className="inline-flex items-center gap-1.5 text-[12px]">
                <span className="text-faint">Intent</span>
                <span className="font-semibold tabnum text-sky-300">
                  {pulse.verdict === "legacy" ? "N/A" : `${pulse.intentScore}%`}
                </span>
              </span>
              <span className="inline-flex items-center gap-1.5 text-[12px]">
                <span className="text-faint">Outcome</span>
                <span className="font-semibold tabnum text-amber-300">
                  {pulse.verdict === "legacy" ? "N/A" : `${pulse.outcomeScore}%`}
                </span>
              </span>
            </div>
            <p className="text-[12px] leading-snug text-muted">{pulse.verdictDetail}</p>
            <span className="flex flex-wrap items-center gap-1">
              {pulse.tags.map((tag) => (
                <span
                  key={tag.code}
                  title={tag.label}
                  className={cn(
                    "inline-flex h-[19px] items-center rounded border px-1.5 text-[11px] font-semibold",
                    tag.positive
                      ? "border-emerald-400/30 bg-emerald-400/10 text-emerald-300"
                      : "border-amber-400/30 bg-amber-400/10 text-amber-300",
                  )}
                >
                  {tag.label}
                </span>
              ))}
            </span>
          </div>
        ) : null,
      )}
    </Panel>
  );
}

function MatchTeamLink({
  clubId,
  name,
  short,
  primaryColor,
  secondaryColor,
  badgeShape,
  badgePattern,
  badgeMotif,
  badgeEstablished,
  badgeText,
  position,
  form,
  side,
  onNavigate,
}: {
  clubId: number;
  name: string;
  short: string;
  primaryColor: string;
  secondaryColor: string;
  badgeShape: ReportClubProfile["badgeShape"];
  badgePattern: ReportClubProfile["badgePattern"];
  badgeMotif: ReportClubProfile["badgeMotif"];
  badgeEstablished: ReportClubProfile["badgeEstablished"];
  badgeText: ReportClubProfile["badgeText"];
  position: number | null;
  form: string[];
  side: Side;
  onNavigate: Navigate;
}) {
  const badge = (
    <ClubBadge
      shortName={short}
      primaryColor={primaryColor}
      secondaryColor={secondaryColor}
      badgeShape={badgeShape}
      badgePattern={badgePattern}
      badgeMotif={badgeMotif}
      badgeEstablished={badgeEstablished}
      badgeText={badgeText}
      size="md"
      title={name}
    />
  );
  return (
    <div
      className={cn(
        "flex min-w-0 flex-col gap-1",
        side === "home" ? "items-start text-left" : "items-end text-right",
      )}
    >
      <div className={cn("flex items-center gap-2.5", side === "away" && "flex-row-reverse")}>
        {badge}
        <div className="min-w-0">
          <span className="block text-[12px] tabnum tracking-[0.16em] text-faint">{short}</span>
          <EntityLink
            kind="club"
            id={clubId}
            label={name}
            onNavigate={onNavigate}
            className="block max-w-full text-base font-medium"
          />
        </div>
      </div>
      <span className="text-[13px] text-faint">
        {position ? `${position}${position === 1 ? "ST" : position === 2 ? "ND" : position === 3 ? "RD" : "TH"} in the table` : "Unplaced"}
      </span>
      <FormPills results={form} empty="No form" />
    </div>
  );
}

type GroupedGoal = {
  key: string;
  playerId: number | null;
  playerName: string;
  minutes: number[];
};

function groupGoals(goals: ReportEvent[]): GroupedGoal[] {
  const groups = new Map<string, GroupedGoal>();
  for (const goal of goals) {
    const key = goal.playerId !== null ? `id:${goal.playerId}` : `name:${goal.playerName}`;
    const existing = groups.get(key);
    if (existing) {
      existing.minutes.push(goal.minute);
      existing.minutes.sort((first, second) => first - second);
    } else {
      groups.set(key, {
        key,
        playerId: goal.playerId,
        playerName: goal.playerName,
        minutes: [goal.minute],
      });
    }
  }
  return [...groups.values()].sort(
    (first, second) =>
      (first.minutes[0] ?? 0) - (second.minutes[0] ?? 0) ||
      first.playerName.localeCompare(second.playerName),
  );
}

function SideSummary({
  side,
  goals,
  redCards,
  onNavigate,
}: {
  side: Side;
  goals: ReportEvent[];
  redCards: ReportEvent[];
  onNavigate: Navigate;
}) {
  const align = side === "home" ? "items-start text-left" : "items-end text-right";
  const groupedGoals = groupGoals(goals);
  return (
    <div className={cn("flex min-w-0 flex-col gap-1", align)}>
      <span className="text-[12px] uppercase tracking-[0.14em] text-faint">
        {side === "home" ? "Home scorers" : "Away scorers"}
      </span>
      {groupedGoals.length === 0 && redCards.length === 0 ? (
        <span className="text-[13px] text-faint">No goals or red cards</span>
      ) : null}
      {groupedGoals.map((goal) => (
        <div
          key={goal.key}
          className={cn(
            "flex flex-wrap items-baseline gap-x-1.5 text-[13px]",
            side === "away" && "justify-end",
          )}
        >
          <span className="font-medium text-paper">
            {goal.playerId !== null ? (
              <EntityLink
                kind="player"
                id={goal.playerId}
                label={goal.playerName}
                onNavigate={onNavigate}
                className="font-medium text-paper"
              />
            ) : (
              goal.playerName
            )}
          </span>
          <span className="tabnum text-faint">
            {goal.minutes.map((minute) => `${minute}'`).join(", ")}
          </span>
        </div>
      ))}
      {redCards.map((card, index) => (
        <div
          key={`red-${card.minute}-${card.playerId ?? index}-${index}`}
          className={cn(
            "flex flex-wrap items-center gap-x-1.5 text-[13px]",
            side === "away" && "justify-end",
          )}
        >
          <span className="inline-flex h-[18px] items-center rounded border border-red-400/40 bg-red-400/10 px-1 text-[12px] font-semibold text-red-300">
            RED
          </span>
          {card.playerId !== null ? (
            <EntityLink
              kind="player"
              id={card.playerId}
              label={card.playerName}
              onNavigate={onNavigate}
              className="font-normal text-muted"
            />
          ) : (
            <span className="text-muted">{card.playerName}</span>
          )}
          <span className="tabnum text-faint">{card.minute}'</span>
        </div>
      ))}
    </div>
  );
}

function MatchStatsPanel({
  stats,
  homeShort,
  awayShort,
  homeClubId,
  awayClubId,
  onNavigate,
}: {
  stats: ReportStats;
  homeShort: string;
  awayShort: string;
  homeClubId: number;
  awayClubId: number;
  onNavigate: Navigate;
}) {
  const rows: Array<{ label: string; home: number; away: number; suffix?: string }> = [
    {
      label: "Possession",
      home: stats.possessionHome,
      away: stats.possessionAway,
      suffix: "%",
    },
    { label: "Shots", home: stats.home.shots, away: stats.away.shots },
    {
      label: "Shots on target",
      home: stats.home.shotsOnTarget,
      away: stats.away.shotsOnTarget,
    },
    { label: "Fouls", home: stats.home.fouls, away: stats.away.fouls },
    { label: "Yellow cards", home: stats.home.yellowCards, away: stats.away.yellowCards },
    { label: "Red cards", home: stats.home.redCards, away: stats.away.redCards },
  ];
  return (
    <Panel
      title="Match stats"
      right={
        <span className="inline-flex items-center gap-1 text-[12px] tabnum tracking-[0.12em] text-faint">
          <EntityLink
            kind="club"
            id={homeClubId}
            label={homeShort}
            onNavigate={onNavigate}
            className="font-normal text-faint"
          />{" "}
          ·{" "}
          <EntityLink
            kind="club"
            id={awayClubId}
            label={awayShort}
            onNavigate={onNavigate}
            className="font-normal text-faint"
          />
        </span>
      }
      bodyClassName="p-1.5"
    >
      <div className="divide-y divide-line-soft/60">
        {rows.map((row) => {
          const homeLabel = `${Math.round(row.home * 10) / 10}${row.suffix ?? ""}`;
          const awayLabel = `${Math.round(row.away * 10) / 10}${row.suffix ?? ""}`;
          const homeLeads = row.home > row.away;
          const awayLeads = row.away > row.home;
          return (
            <div
              key={row.label}
              className="grid h-[28px] grid-cols-[60px_1fr_60px] items-center gap-2 px-1.5 text-[13px]"
            >
              <span
                className={cn(
                  "text-left tabnum",
                  homeLeads ? "font-semibold text-paper" : "text-muted",
                )}
              >
                {homeLabel}
              </span>
              <span className="text-center text-[12px] tracking-[0.05em] text-faint">
                {row.label}
              </span>
              <span
                className={cn(
                  "text-right tabnum",
                  awayLeads ? "font-semibold text-paper" : "text-muted",
                )}
              >
                {awayLabel}
              </span>
            </div>
          );
        })}
      </div>
    </Panel>
  );
}

function KeyEventsPanel({
  events,
  homeShort,
  awayShort,
  homeClubId,
  awayClubId,
  onNavigate,
}: {
  events: ReportEvent[];
  homeShort: string;
  awayShort: string;
  homeClubId: number;
  awayClubId: number;
  onNavigate: Navigate;
}) {
  return (
    <Panel
      title="Key events"
      right={<span className="text-[12px] tabnum text-faint">{events.length} recorded</span>}
      bodyClassName="min-h-0 overflow-auto"
    >
      {events.length === 0 ? (
        <EmptyState title="No key events" body="This match had no goals, cards, subs, or injuries." />
      ) : (
        <ol className="divide-y divide-line-soft/60">
          {events.map((event, index) => {
            const tone =
              event.kind === "goal"
                ? "border-mint/40 bg-mint/10 text-mint"
                : event.kind === "red_card"
                  ? "border-red-400/40 bg-red-400/10 text-red-300"
                  : event.kind === "yellow_card"
                    ? "border-amber-400/40 bg-amber-400/10 text-amber-300"
                    : event.kind === "injury"
                      ? "border-orange-400/35 bg-orange-400/10 text-orange-300"
                      : "border-line bg-ink-800 text-muted";
            const label =
              event.kind === "goal"
                ? "GOAL"
                : event.kind === "red_card"
                  ? "RED"
                  : event.kind === "yellow_card"
                    ? "YELLOW"
                    : event.kind === "injury"
                      ? "INJURY"
                      : "SUB";
            const sideCode =
              event.side === "home" ? homeShort : event.side === "away" ? awayShort : "";
            const sideClubId =
              event.side === "home" ? homeClubId : event.side === "away" ? awayClubId : null;
            return (
              <li
                key={`${event.kind}-${event.minute}-${event.playerId ?? index}-${index}`}
                className="grid grid-cols-[38px_64px_1fr] items-start gap-2 px-2.5 py-1.5 text-[13px]"
              >
                <span className="pt-0.5 text-right text-[12px] tabnum text-faint">
                  {event.minute}'
                </span>
                <span
                  className={cn(
                    "inline-flex h-[20px] items-center justify-center rounded border px-1 text-[12px] font-semibold tracking-[0.04em]",
                    tone,
                  )}
                >
                  {label}
                </span>
                <div className="min-w-0 leading-snug">
                  <EventDescription event={event} onNavigate={onNavigate} />
                  <div className="mt-0.5 flex flex-wrap items-center gap-x-2 text-[12px] text-faint">
                    {sideCode && sideClubId !== null ? (
                      <EntityLink
                        kind="club"
                        id={sideClubId}
                        label={sideCode}
                        onNavigate={onNavigate}
                        className="font-normal tracking-[0.08em] text-faint"
                      />
                    ) : null}
                    {event.kind === "goal" &&
                    event.scoreHome !== null &&
                    event.scoreAway !== null ? (
                      <span className="tabnum">
                        {event.scoreHome}–{event.scoreAway}
                      </span>
                    ) : null}
                    {event.reason && event.kind !== "substitution" ? (
                      <span>{event.reason}</span>
                    ) : null}
                  </div>
                </div>
              </li>
            );
          })}
        </ol>
      )}
    </Panel>
  );
}

function EventDescription({
  event,
  onNavigate,
}: {
  event: ReportEvent;
  onNavigate: Navigate;
}) {
  if (event.kind === "substitution") {
    return (
      <p className="text-muted">
        {event.partnerId !== null ? (
          <EntityLink
            kind="player"
            id={event.partnerId}
            label={event.partnerName ?? "Substitute"}
            onNavigate={onNavigate}
            className="font-medium text-paper"
          />
        ) : (
          <span className="font-medium text-paper">{event.partnerName ?? "Substitute"}</span>
        )}{" "}
        on for{" "}
        {event.playerId !== null ? (
          <EntityLink
            kind="player"
            id={event.playerId}
            label={event.playerName}
            onNavigate={onNavigate}
            className="font-normal text-paper"
          />
        ) : (
          <span className="text-paper">{event.playerName}</span>
        )}
      </p>
    );
  }
  return (
    <p className="text-muted">
      {event.playerId !== null ? (
        <EntityLink
          kind="player"
          id={event.playerId}
          label={event.playerName}
          onNavigate={onNavigate}
          className="font-medium text-paper"
        />
      ) : (
        <span className="font-medium text-paper">{event.playerName}</span>
      )}
      {event.kind === "goal" && event.partnerName ? (
        <span className="text-faint">
          {" "}· assist{" "}
          {event.partnerId !== null ? (
            <EntityLink
              kind="player"
              id={event.partnerId}
              label={event.partnerName}
              onNavigate={onNavigate}
              className="font-normal text-faint"
            />
          ) : (
            event.partnerName
          )}
        </span>
      ) : null}
    </p>
  );
}
