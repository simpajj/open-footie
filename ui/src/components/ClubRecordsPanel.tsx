import type { ReactNode } from "react";

import { EntityLink, Panel, type Navigate } from "./ui";
import { formatDate, formatMoney, ordinal } from "../lib/format";
import type { Club } from "../lib/models";

function RivalryPill({ kind }: { kind: string }) {
  const derby = kind === "derby";
  return (
    <span
      className={
        derby
          ? "inline-flex h-[18px] items-center rounded border border-amber-400/40 bg-amber-400/12 px-1.5 text-[11px] font-semibold uppercase tracking-[0.08em] text-amber-300"
          : "inline-flex h-[18px] items-center rounded border border-orange-400/35 bg-orange-400/10 px-1.5 text-[11px] font-semibold uppercase tracking-[0.08em] text-orange-300"
      }
    >
      {derby ? "Derby" : "Rivalry"}
    </span>
  );
}

function RecordCell({
  label,
  children,
  hint,
}: {
  label: string;
  children: ReactNode;
  hint?: string;
}) {
  return (
    <div className="min-w-0 border-b border-r border-line-soft px-3 py-2 last:border-r-0">
      <p className="text-[11px] font-semibold uppercase tracking-[0.12em] text-faint">{label}</p>
      <div className="mt-0.5 truncate text-[13px] font-medium text-paper">{children}</div>
      {hint ? <p className="mt-0.5 truncate text-[12px] text-faint">{hint}</p> : null}
    </div>
  );
}

export function ClubRecordsPanel({
  club,
  onNavigate,
}: {
  club: Club;
  onNavigate: Navigate;
}) {
  const records = club.records;
  const trophies = records.trophies;
  const trophyTotal = trophies.leagueTitles + trophies.domesticCups + trophies.continentalCups;
  return (
    <Panel
      title="Club Records & Honours"
      right={
        <span className="text-[12px] tracking-[0.08em] text-faint">
          {trophyTotal} {trophyTotal === 1 ? "TROPHY" : "TROPHIES"}
        </span>
      }
      bodyClassName="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-3"
    >
      <RecordCell
        label="All-time top scorer"
        hint={
          records.topScorer
            ? `${records.topScorer.goals} goals`
            : "No goals recorded yet"
        }
      >
        {records.topScorer ? (
          records.topScorer.playerId ? (
            <EntityLink
              kind="player"
              id={records.topScorer.playerId}
              label={records.topScorer.playerName}
              onNavigate={onNavigate}
            />
          ) : (
            records.topScorer.playerName
          )
        ) : (
          <span className="text-faint">—</span>
        )}
      </RecordCell>

      <RecordCell
        label="All-time appearance leader"
        hint={
          records.appearanceLeader
            ? `${records.appearanceLeader.apps} appearances`
            : "No appearances recorded yet"
        }
      >
        {records.appearanceLeader ? (
          records.appearanceLeader.playerId ? (
            <EntityLink
              kind="player"
              id={records.appearanceLeader.playerId}
              label={records.appearanceLeader.playerName}
              onNavigate={onNavigate}
            />
          ) : (
            records.appearanceLeader.playerName
          )
        ) : (
          <span className="text-faint">—</span>
        )}
      </RecordCell>

      <RecordCell
        label="Most goals in a season"
        hint={records.mostGoalsInSeason?.season}
      >
        {records.mostGoalsInSeason ? (
          <>
            {records.mostGoalsInSeason.playerId ? (
              <EntityLink
                kind="player"
                id={records.mostGoalsInSeason.playerId}
                label={records.mostGoalsInSeason.playerName}
                onNavigate={onNavigate}
              />
            ) : (
              records.mostGoalsInSeason.playerName
            )}
            <span className="ml-1.5 tabnum text-mint">{records.mostGoalsInSeason.goals}</span>
          </>
        ) : (
          <span className="text-faint">—</span>
        )}
      </RecordCell>

      <RecordCell
        label="Record signing"
        hint={records.recordTransferPaid?.season}
      >
        {records.recordTransferPaid ? (
          <>
            {records.recordTransferPaid.playerId ? (
              <EntityLink
                kind="player"
                id={records.recordTransferPaid.playerId}
                label={records.recordTransferPaid.playerName}
                onNavigate={onNavigate}
              />
            ) : (
              <span>{records.recordTransferPaid.playerName}</span>
            )}
            <span className="ml-1.5 tabnum text-gold">
              {formatMoney(records.recordTransferPaid.fee)}
            </span>
            <span className="ml-1.5 text-[12px] text-faint">
              from{" "}
              {records.recordTransferPaid.counterpartyClubId ? (
                <EntityLink
                  kind="club"
                  id={records.recordTransferPaid.counterpartyClubId}
                  label={records.recordTransferPaid.counterpartyClubName}
                  onNavigate={onNavigate}
                />
              ) : (
                records.recordTransferPaid.counterpartyClubName
              )}
            </span>
          </>
        ) : (
          <span className="text-faint">—</span>
        )}
      </RecordCell>

      <RecordCell
        label="Record sale"
        hint={records.recordTransferReceived?.season}
      >
        {records.recordTransferReceived ? (
          <>
            {records.recordTransferReceived.playerId ? (
              <EntityLink
                kind="player"
                id={records.recordTransferReceived.playerId}
                label={records.recordTransferReceived.playerName}
                onNavigate={onNavigate}
              />
            ) : (
              <span>{records.recordTransferReceived.playerName}</span>
            )}
            <span className="ml-1.5 tabnum text-gold">
              {formatMoney(records.recordTransferReceived.fee)}
            </span>
            <span className="ml-1.5 text-[12px] text-faint">
              to{" "}
              {records.recordTransferReceived.counterpartyClubId ? (
                <EntityLink
                  kind="club"
                  id={records.recordTransferReceived.counterpartyClubId}
                  label={records.recordTransferReceived.counterpartyClubName}
                  onNavigate={onNavigate}
                />
              ) : (
                records.recordTransferReceived.counterpartyClubName
              )}
            </span>
          </>
        ) : (
          <span className="text-faint">—</span>
        )}
      </RecordCell>

      <RecordCell
        label="Highest league finish"
        hint={records.highestLeagueFinish?.season}
      >
        {records.highestLeagueFinish ? (
          <>
            Tier {records.highestLeagueFinish.tier} ·{" "}
            {ordinal(records.highestLeagueFinish.position)}
          </>
        ) : (
          <span className="text-faint">—</span>
        )}
      </RecordCell>

      <RecordCell
        label="Biggest win"
        hint={
          records.biggestWin
            ? `${records.biggestWin.competition} · ${formatDate(records.biggestWin.dateIso)}`
            : undefined
        }
      >
        {records.biggestWin ? (
          <>
            <span className="tabnum text-mint">{records.biggestWin.scoreline}</span>
            <span className="ml-1.5 text-[12px] text-muted">
              v{" "}
              <EntityLink
                kind="club"
                id={records.biggestWin.opponentClubId}
                label={records.biggestWin.opponentName}
                onNavigate={onNavigate}
              />
            </span>
          </>
        ) : (
          <span className="text-faint">—</span>
        )}
      </RecordCell>

      <RecordCell
        label="Heaviest defeat"
        hint={
          records.heaviestDefeat
            ? `${records.heaviestDefeat.competition} · ${formatDate(records.heaviestDefeat.dateIso)}`
            : undefined
        }
      >
        {records.heaviestDefeat ? (
          <>
            <span className="tabnum text-red-300">{records.heaviestDefeat.scoreline}</span>
            <span className="ml-1.5 text-[12px] text-muted">
              v{" "}
              <EntityLink
                kind="club"
                id={records.heaviestDefeat.opponentClubId}
                label={records.heaviestDefeat.opponentName}
                onNavigate={onNavigate}
              />
            </span>
          </>
        ) : (
          <span className="text-faint">—</span>
        )}
      </RecordCell>

      <RecordCell
        label="Trophies won"
        hint={`League ${trophies.leagueTitles} · Domestic ${trophies.domesticCups} · Continental ${trophies.continentalCups}`}
      >
        {trophyTotal > 0 ? (
          <span className="text-gold">{trophyTotal} major honours</span>
        ) : (
          <span className="text-faint">None yet</span>
        )}
      </RecordCell>

      <RecordCell
        label="Rivals"
        hint={club.rivals.length === 0 ? "No seeded rivals" : undefined}
      >
        {club.rivals.length === 0 ? (
          <span className="text-faint">—</span>
        ) : (
          <span className="flex flex-wrap items-center gap-2">
            {club.rivals.map((rival) => (
              <span key={rival.clubId} className="inline-flex items-center gap-1.5">
                <EntityLink
                  kind="club"
                  id={rival.clubId}
                  label={rival.name}
                  onNavigate={onNavigate}
                />
                <RivalryPill kind={rival.kind} />
              </span>
            ))}
          </span>
        )}
      </RecordCell>
    </Panel>
  );
}
