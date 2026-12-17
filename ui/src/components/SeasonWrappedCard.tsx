import type { ReactNode } from "react";

import { cn, formatDate, formatMoney, ordinal } from "../lib/format";
import type { SeasonWrapped } from "../lib/models";
import { Badge, EntityLink, SectionLabel, type Navigate } from "./ui";

function Stat({
  label,
  value,
  hint,
}: {
  label: string;
  value: string;
  hint?: string;
}) {
  return (
    <div className="min-w-0 border border-line bg-ink-950/50 px-3 py-2">
      <p className="truncate text-[11px] font-semibold uppercase tracking-[0.14em] text-faint">
        {label}
      </p>
      <p className="mt-1 truncate text-[18px] font-semibold tabnum leading-none text-paper">
        {value}
      </p>
      {hint ? <p className="mt-1 truncate text-[12px] text-muted">{hint}</p> : null}
    </div>
  );
}

function MomentRow({
  label,
  children,
}: {
  label: string;
  children: ReactNode;
}) {
  return (
    <div className="flex min-w-0 flex-col gap-0.5 border-b border-line-soft py-1.5 last:border-b-0 sm:flex-row sm:items-baseline sm:gap-2">
      <span className="w-[120px] shrink-0 text-[11px] font-semibold uppercase tracking-[0.12em] text-faint">
        {label}
      </span>
      <div className="min-w-0 flex-1 text-[13px] text-muted">{children}</div>
    </div>
  );
}

export function SeasonWrappedCard({
  summary,
  onNavigate,
  showContinue = false,
  onContinue,
  compact = false,
}: {
  summary: SeasonWrapped;
  onNavigate: Navigate;
  showContinue?: boolean;
  onContinue?: () => void;
  compact?: boolean;
}) {
  const deltaLabel =
    summary.reputationDelta > 0
      ? `+${summary.reputationDelta}`
      : summary.reputationDelta < 0
        ? `${summary.reputationDelta}`
        : "No change";
  const deltaTone =
    summary.reputationDelta > 0
      ? "text-emerald-300"
      : summary.reputationDelta < 0
        ? "text-red-300"
        : "text-muted";

  return (
    <div className="flex min-w-0 flex-col gap-3">
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div>
          <SectionLabel>Season Wrapped</SectionLabel>
          <h2 className="mt-1 text-[22px] font-semibold tracking-[-0.02em] text-paper">
            {summary.seasonLabel}
          </h2>
          <p className="mt-0.5 text-[13px] text-muted">
            {summary.leagueName} · {summary.played} league matches
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Badge tone={summary.boardVerdict === "Delighted" || summary.boardVerdict === "Satisfied" ? "emerald" : summary.boardVerdict === "Furious" || summary.boardVerdict === "Under pressure" ? "red" : "neutral"}>
            Board: {summary.boardVerdict}
          </Badge>
          <Badge tone={summary.reputationDelta > 0 ? "emerald" : summary.reputationDelta < 0 ? "red" : "neutral"}>
            Reputation {deltaLabel}
          </Badge>
        </div>
      </div>

      {summary.chapterReadout ? (
        <div className="flex flex-wrap items-center gap-2 border border-amber-400/25 bg-amber-400/[0.05] px-3 py-1.5 text-[12px] text-amber-200">
          <span className="font-semibold uppercase tracking-[0.12em] text-amber-300">Board chapter</span>
          <span>{summary.chapterReadout.replace(/^Board Chapter · /, "")}</span>
        </div>
      ) : null}

      <div className={cn("grid gap-2", compact ? "grid-cols-2 md:grid-cols-4" : "grid-cols-2 md:grid-cols-4")}>
        <Stat
          label="League finish"
          value={`${ordinal(summary.leaguePosition)}`}
          hint={`Board expected ${ordinal(summary.boardExpectation)}`}
        />
        <Stat
          label="Points"
          value={summary.points.toLocaleString("en-GB")}
          hint={`${summary.won}W ${summary.drawn}D ${summary.lost}L`}
        />
        <Stat
          label="Goals"
          value={`${summary.goalsFor}–${summary.goalsAgainst}`}
          hint={`${summary.goalsFor - summary.goalsAgainst >= 0 ? "+" : ""}${summary.goalsFor - summary.goalsAgainst} difference`}
        />
        <Stat
          label="Cup runs"
          value={summary.domesticCupRun}
          hint={`Continental: ${summary.continentalCupRun}`}
        />
      </div>

      <div className="grid gap-2 border border-line bg-ink-950/40 p-3 md:grid-cols-[minmax(0,1fr)_auto]">
        <div className="min-w-0">
          <p className="text-[11px] font-semibold uppercase tracking-[0.14em] text-faint">
            Club identity verdict
          </p>
          <div className="mt-1 flex flex-wrap items-center gap-2">
            <span className="text-[14px] font-semibold text-paper">
              {summary.identityPresetLabel}
            </span>
            <Badge tone="sky">{summary.squadEthosLabel}</Badge>
          </div>
          <p className="mt-1.5 text-[13px] leading-relaxed text-muted">
            {summary.identityVerdict}
          </p>
        </div>
        <div className="flex min-w-[120px] flex-col justify-center rounded border border-line bg-ink-900 px-3 py-2 text-right">
          <p className="text-[11px] font-semibold uppercase tracking-[0.14em] text-faint">
            Alignment
          </p>
          <p
            className={cn(
              "mt-1 text-[24px] font-semibold tabnum leading-none",
              summary.identityAlignment >= 75
                ? "text-emerald-300"
                : summary.identityAlignment >= 60
                  ? "text-amber-300"
                  : "text-red-300",
            )}
          >
            {summary.identityAlignment}%
          </p>
        </div>
      </div>

      <div className="grid gap-3 lg:grid-cols-[minmax(0,1.15fr)_minmax(0,0.85fr)]">
        <div className="border border-line bg-ink-950/40 px-3 py-1.5">
          <SectionLabel className="pt-1.5">Standout moments</SectionLabel>
          <div className="mt-1">
            <MomentRow label="Biggest win">
              {summary.biggestWin ? (
                <>
                  <span className="font-semibold text-paper">{summary.biggestWin.scoreline}</span>{" "}
                  vs.{" "}
                  <EntityLink
                    kind="club"
                    id={summary.biggestWin.opponentClubId}
                    label={summary.biggestWin.opponentName}
                    onNavigate={onNavigate}
                    className="text-paper"
                  />{" "}
                  <span className="text-faint">
                    · {summary.biggestWin.competition} · {formatDate(summary.biggestWin.dateIso)}
                  </span>
                </>
              ) : (
                <span className="text-faint">No win recorded.</span>
              )}
            </MomentRow>
            <MomentRow label="Top scorer">
              {summary.topScorer ? (
                <>
                  <EntityLink
                    kind="player"
                    id={summary.topScorer.playerId}
                    label={summary.topScorer.playerName}
                    onNavigate={onNavigate}
                    className="text-paper"
                  />{" "}
                  <span className="text-faint">· {summary.topScorer.detail}</span>
                </>
              ) : (
                <span className="text-faint">No league goals.</span>
              )}
            </MomentRow>
            <MomentRow label="Player of season">
              {summary.playerOfSeason ? (
                <>
                  <EntityLink
                    kind="player"
                    id={summary.playerOfSeason.playerId}
                    label={summary.playerOfSeason.playerName}
                    onNavigate={onNavigate}
                    className="text-paper"
                  />{" "}
                  <span className="text-faint">· {summary.playerOfSeason.detail}</span>
                </>
              ) : (
                <span className="text-faint">No qualifying minutes.</span>
              )}
            </MomentRow>
            <MomentRow label="Signing">
              {summary.signingOfSeason ? (
                <>
                  <EntityLink
                    kind="player"
                    id={summary.signingOfSeason.playerId}
                    label={summary.signingOfSeason.playerName}
                    onNavigate={onNavigate}
                    className="text-paper"
                  />{" "}
                  <span className="text-faint">
                    · {formatMoney(summary.signingOfSeason.fee)} from{" "}
                  </span>
                  {summary.signingOfSeason.fromClubId ? (
                    <EntityLink
                      kind="club"
                      id={summary.signingOfSeason.fromClubId}
                      label={summary.signingOfSeason.fromClubName}
                      onNavigate={onNavigate}
                      className="text-paper"
                    />
                  ) : (
                    <span className="text-paper">{summary.signingOfSeason.fromClubName}</span>
                  )}
                  <span className="block text-[12px] text-faint">
                    {summary.signingOfSeason.detail}
                  </span>
                </>
              ) : (
                <span className="text-faint">No permanent arrivals.</span>
              )}
            </MomentRow>
            <MomentRow label="Breakthrough">
              {summary.breakthroughYouth ? (
                <>
                  <EntityLink
                    kind="player"
                    id={summary.breakthroughYouth.playerId}
                    label={summary.breakthroughYouth.playerName}
                    onNavigate={onNavigate}
                    className="text-paper"
                  />{" "}
                  <span className="text-faint">· {summary.breakthroughYouth.detail}</span>
                </>
              ) : (
                <span className="text-faint">No U21 contributor.</span>
              )}
            </MomentRow>
          </div>
        </div>

        <div className="flex flex-col gap-2">
          <div className="border border-line bg-ink-950/40 p-3">
            <SectionLabel>Records broken</SectionLabel>
            {summary.recordsBroken.length === 0 ? (
              <p className="mt-2 text-[13px] text-faint">No new club records this season.</p>
            ) : (
              <ul className="mt-2 space-y-1.5">
                {summary.recordsBroken.slice(0, compact ? 4 : 7).map((record) => (
                  <li key={record} className="flex items-start gap-2 text-[13px] leading-snug text-muted">
                    <span className="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-amber-400" />
                    <span>{record}</span>
                  </li>
                ))}
                {compact && summary.recordsBroken.length > 4 ? (
                  <li className="text-[12px] text-faint">
                    +{summary.recordsBroken.length - 4} more records
                  </li>
                ) : null}
              </ul>
            )}
          </div>
          <div className="border border-line bg-ink-950/40 p-3">
            <SectionLabel>Board confidence</SectionLabel>
            <div className="mt-2 flex items-center justify-between gap-3">
              <div>
                <p className="text-[15px] font-semibold text-paper">{summary.boardVerdict}</p>
                <p className="mt-0.5 text-[12px] text-muted">
                  Board confidence {summary.boardConfidence}/100 · Manager reputation{" "}
                  {summary.managerReputation}/20
                </p>
              </div>
              <span className={cn("text-[18px] font-semibold tabnum", deltaTone)}>
                {deltaLabel}
              </span>
            </div>
          </div>
        </div>
      </div>

      {showContinue ? (
        <div className="flex justify-end border-t border-line pt-3">
          <button
            type="button"
            onClick={onContinue}
            className="h-9 border border-emerald-400/50 bg-emerald-400/12 px-5 text-[13px] font-semibold tracking-[0.06em] text-emerald-300 hover:bg-emerald-400/20"
          >
            Continue to Off-Season
          </button>
        </div>
      ) : null}
    </div>
  );
}
