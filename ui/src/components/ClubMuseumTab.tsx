import { useEffect, useMemo, useState } from "react";

import { commands } from "../bindings";
import {
  Badge,
  EmptyState,
  EntityLink,
  ErrorBlock,
  LoadingBlock,
  Panel,
  PositionBadge,
  type Navigate,
} from "./ui";
import { positionedFormation } from "../lib/formation";
import { cn, formatMoney } from "../lib/format";
import type { BestXiPlayer, ClubEra, ClubMuseum, IconicNumber } from "../lib/models";

function EraCard({ era }: { era: ClubEra }) {
  return (
    <div className="border border-line bg-ink-950/45">
      <div className="flex flex-wrap items-start justify-between gap-2 border-b border-line-soft px-3 py-2">
        <div className="min-w-0">
          <p className="text-[14px] font-semibold text-paper">{era.title}</p>
          <p className="mt-0.5 text-[12px] text-muted">{era.headline}</p>
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          {era.trophyCount > 0 ? <Badge tone="amber">{era.trophyCount} trophies</Badge> : null}
          {era.promotionCount > 0 ? (
            <Badge tone="emerald">{era.promotionCount} promoted</Badge>
          ) : null}
          {era.relegationCount > 0 ? (
            <Badge tone="red">{era.relegationCount} relegated</Badge>
          ) : null}
          {era.topPerformer ? (
            <Badge tone="sky">Star: {era.topPerformer}</Badge>
          ) : null}
        </div>
      </div>
      <div className="divide-y divide-line-soft">
        {era.seasons.map((season) => (
          <details key={season.seasonStartYear} className="group px-3 py-1.5">
            <summary className="flex cursor-pointer list-none flex-wrap items-center gap-x-3 gap-y-1 text-[13px] text-muted marker:hidden">
              <span className="font-semibold text-paper">{season.seasonLabel}</span>
              <span>
                {season.leagueName} ·{" "}
                {season.leaguePosition > 0 ? `${season.leaguePosition}${ordinalSuffix(season.leaguePosition)}` : "—"} ·{" "}
                {season.points} pts
              </span>
              <span className="text-faint">{season.identityPresetLabel}</span>
              {season.trophies > 0 || season.domesticCupRun === "Winners" || season.continentalCupRun === "Winners" ? (
                <Badge tone="amber" className="h-[18px] px-1.5 text-[11px]">
                  {season.leaguePosition === 1 ? "League winners" : "Cup winners"}
                </Badge>
              ) : null}
              <span className="ml-auto text-[12px] text-faint group-open:hidden">Details</span>
            </summary>
            <div className="mt-1 grid gap-1 border-t border-line-soft pt-2 text-[12px] text-muted sm:grid-cols-2">
              <p>
                <span className="text-faint">Board: </span>
                {season.boardVerdict}
              </p>
              <p>
                <span className="text-faint">Cups: </span>
                {season.domesticCupRun} · {season.continentalCupRun}
              </p>
              <p>
                <span className="text-faint">Top scorer: </span>
                {season.topScorerName
                  ? `${season.topScorerName}${season.topScorerDetail ? ` (${season.topScorerDetail})` : ""}`
                  : "—"}
              </p>
              <p>
                <span className="text-faint">Player of the season: </span>
                {season.playerOfSeasonName
                  ? `${season.playerOfSeasonName}${season.playerOfSeasonDetail ? ` (${season.playerOfSeasonDetail})` : ""}`
                  : "—"}
              </p>
            </div>
          </details>
        ))}
      </div>
    </div>
  );
}

function ordinalSuffix(value: number): string {
  const mod100 = value % 100;
  if (mod100 >= 11 && mod100 <= 13) return "th";
  switch (value % 10) {
    case 1:
      return "st";
    case 2:
      return "nd";
    case 3:
      return "rd";
    default:
      return "th";
  }
}

function BestXiPitch({
  museum,
  onNavigate,
}: {
  museum: ClubMuseum;
  onNavigate: Navigate;
}) {
  const slots = useMemo(
    () => positionedFormation(museum.bestXi.formation),
    [museum.bestXi.formation],
  );
  const playerBySlot = useMemo(() => {
    const map = new Map<number, BestXiPlayer>();
    for (const player of museum.bestXi.players) {
      map.set(player.slotIndex, player);
    }
    return map;
  }, [museum.bestXi.players]);

  if (museum.bestXi.players.length === 0) {
    return (
      <EmptyState
        title="No all-time XI yet"
        body="Play matches and complete seasons to build a best XI from club appearances and ratings."
      />
    );
  }

  return (
    <div className="relative mx-auto aspect-[5/6] max-h-[620px] min-h-[360px] w-full max-w-[620px] overflow-hidden rounded-lg border border-emerald-400/12 bg-ink-950">
      <div className="absolute inset-x-2 inset-y-2 rounded border border-emerald-400/14" />
      <div className="absolute left-1/2 top-1/2 h-20 w-20 -translate-x-1/2 -translate-y-1/2 rounded-full border border-emerald-400/12" />
      <div className="absolute left-1/2 top-1/2 h-px w-full -translate-y-1/2 bg-emerald-400/[0.08]" />
      <div className="absolute left-1/2 top-0 h-[15%] w-[34%] -translate-x-1/2 border-x border-b border-emerald-400/12" />
      <div className="absolute bottom-0 left-1/2 h-[15%] w-[48%] -translate-x-1/2 border-x border-t border-emerald-400/12" />
      <div className="absolute bottom-0 left-1/2 h-[7%] w-[24%] -translate-x-1/2 border-x border-t border-emerald-400/18" />
      {slots.map((slot) => {
        const player = playerBySlot.get(slot.index);
        if (!player) return null;
        return (
          <div
            key={slot.index}
            className="absolute z-10 flex w-[122px] -translate-x-1/2 -translate-y-1/2 flex-col items-center gap-0.5 rounded-lg border border-white/[0.08] bg-ink-900/95 px-1.5 py-1.5 text-center shadow-[0_2px_10px_rgba(0,0,0,0.35)]"
            style={{ left: `${slot.x}%`, top: `${slot.y}%` }}
            title={`${player.playerName} · ${player.apps} apps · ${player.goals} goals · ${player.assists} assists · ${(player.avgRating ?? 0).toFixed(2)} avg`}
          >
            <span className="flex w-full items-center justify-center gap-1">
              <PositionBadge
                code={slot.position}
                className="h-[18px] min-w-[26px] shrink-0 rounded-sm px-1 text-[12px]"
              />
              {player.playerExists ? (
                <EntityLink
                  kind="player"
                  id={player.playerId}
                  label={player.playerName.split(" ").slice(-1)[0] ?? player.playerName}
                  onNavigate={onNavigate}
                  className="min-w-0 flex-1 truncate text-[12px] font-medium text-paper"
                  title={player.playerName}
                />
              ) : (
                <span className="min-w-0 flex-1 truncate text-[12px] font-medium text-paper">
                  {player.playerName.split(" ").slice(-1)[0] ?? player.playerName}
                </span>
              )}
            </span>
            <span className="w-full truncate text-[10px] tabnum text-faint">
              {player.apps} apps · {player.goals}g {player.assists}a
            </span>
            <span
              className={cn(
                "text-[11px] font-semibold tabnum",
                (player.avgRating ?? 0) >= 7.3
                  ? "text-emerald-300"
                  : (player.avgRating ?? 0) >= 6.8
                    ? "text-amber-300"
                    : "text-muted",
              )}
            >
              {(player.avgRating ?? 0).toFixed(2)} avg
            </span>
          </div>
        );
      })}
    </div>
  );
}

function IconicNumbersPanel({
  museum,
  selected,
  onSelect,
  busy,
  onAssign,
}: {
  museum: ClubMuseum;
  selected: Record<number, number | "">;
  onSelect: (number: number, playerId: number | "") => void;
  busy: number | null;
  onAssign: (record: IconicNumber, playerId: number) => void;
}) {
  if (museum.iconicNumbers.length === 0) {
    return (
      <EmptyState
        title="No iconic numbers yet"
        body="Club legends who retire after 120 appearances, 50 goals, or three seasons as captain earn a retired shirt number."
      />
    );
  }
  return (
    <div className="grid gap-2 md:grid-cols-2">
      {museum.iconicNumbers.map((record) => {
        const chosen = selected[record.number];
        const needsHolder = !record.holderPlayerId && museum.isUserClub;
        return (
          <div key={record.number} className="flex gap-3 border border-line bg-ink-950/45 p-2.5">
            <div className="flex h-12 w-12 shrink-0 flex-col items-center justify-center rounded border border-amber-400/35 bg-amber-400/10 text-amber-300">
              <span className="text-[10px] uppercase tracking-[0.1em]">No.</span>
              <span className="text-[20px] font-bold leading-none tabnum">{record.number}</span>
            </div>
            <div className="min-w-0 flex-1">
              <p className="truncate text-[13px] font-semibold text-paper">
                {record.legendName}
              </p>
              <p className="mt-0.5 text-[12px] text-faint">
                Retired {record.retiredSeason} · #{record.number}
              </p>
              {record.holderPlayerId ? (
                <p className="mt-1 inline-flex items-center rounded border border-emerald-400/30 bg-emerald-400/10 px-1.5 py-0.5 text-[12px] font-medium text-emerald-300">
                  #{record.number} · Inherited from {record.legendName}
                  {record.holderName ? ` · ${record.holderName}` : ""}
                </p>
              ) : needsHolder ? (
                <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
                  <select
                    value={chosen === undefined ? "" : String(chosen)}
                    onChange={(event) =>
                      onSelect(
                        record.number,
                        event.target.value === "" ? "" : Number(event.target.value),
                      )
                    }
                    disabled={busy === record.number}
                    className="h-7 min-w-0 flex-1 rounded border border-line bg-ink-950 px-1.5 text-[12px] text-paper outline-none focus:border-amber-400/40"
                  >
                    <option value="" className="bg-ink-900">
                      Choose successor (U23)…
                    </option>
                    {museum.eligibleSuccessors.map((player) => (
                      <option key={player.playerId} value={player.playerId} className="bg-ink-900">
                        {player.name} · {player.position} · {player.age} ·{" "}
                        {player.squadTier === "academy" ? "Academy" : "First Team"}
                      </option>
                    ))}
                  </select>
                  <button
                    type="button"
                    disabled={!chosen || busy === record.number}
                    onClick={() => {
                      if (typeof chosen === "number") onAssign(record, chosen);
                    }}
                    className="h-7 border border-amber-400/40 bg-amber-400/10 px-2 text-[12px] font-semibold text-amber-300 hover:bg-amber-400/20 disabled:opacity-40"
                  >
                    {busy === record.number ? "Passing…" : `Pass Down #${record.number}`}
                  </button>
                </div>
              ) : (
                <p className="mt-1 text-[12px] text-amber-300/85">Available to pass down</p>
              )}
            </div>
          </div>
        );
      })}
    </div>
  );
}

export function ClubMuseumTab({
  clubId,
  onNavigate,
  onChanged,
}: {
  clubId: number;
  onNavigate: Navigate;
  onChanged?: () => void;
}) {
  const [museum, setMuseum] = useState<ClubMuseum | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<Record<number, number | "">>({});
  const [busyNumber, setBusyNumber] = useState<number | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setMuseum(null);
    void commands
      .getClubMuseum(clubId)
      .then((next) => {
        if (!cancelled) setMuseum(next);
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
  }, [clubId]);

  const assign = async (record: IconicNumber, playerId: number) => {
    if (busyNumber !== null) return;
    setBusyNumber(record.number);
    setError(null);
    try {
      const next = await commands.assignIconicNumber(record.number, playerId);
      setMuseum(next);
      setSelected((current) => ({ ...current, [record.number]: "" }));
      onChanged?.();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusyNumber(null);
    }
  };

  if (loading && !museum) {
    return (
      <Panel title="Club museum" className="min-h-[280px]">
        <LoadingBlock label="Opening the club museum" />
      </Panel>
    );
  }
  if (error || !museum) {
    return (
      <Panel title="Club museum" className="min-h-[280px]">
        <div className="p-3">
          <ErrorBlock message={error ?? "The club museum could not be loaded."} />
        </div>
      </Panel>
    );
  }

  return (
    <div className="flex flex-col gap-2">
      {error ? <ErrorBlock message={error} /> : null}
      <Panel
        title="Club eras"
        right={<span className="text-[12px] text-faint">{museum.eras.length} eras</span>}
        bodyClassName="flex flex-col gap-2 p-2.5"
      >
        {museum.eras.length === 0 ? (
          <EmptyState
            title="No completed seasons yet"
            body="Season Wrapped summaries and identity history will cluster into eras after the first full season."
          />
        ) : (
          museum.eras.map((era) => <EraCard key={`${era.startYear}-${era.endYear}-${era.label}`} era={era} />)
        )}
      </Panel>

      <Panel
        title="All-Time Best XI"
        right={
          <span className="text-[12px] text-faint">
            {museum.bestXi.formation} · weighted by apps, rating, goals and honours
          </span>
        }
        bodyClassName="p-2.5"
      >
        <BestXiPitch museum={museum} onNavigate={onNavigate} />
      </Panel>

      <Panel title="Iconic shirt numbers" bodyClassName="p-2.5">
        <IconicNumbersPanel
          museum={museum}
          selected={selected}
          busy={busyNumber}
          onSelect={(number, playerId) =>
            setSelected((current) => ({ ...current, [number]: playerId }))
          }
          onAssign={(record, playerId) => void assign(record, playerId)}
        />
      </Panel>

      <Panel
        title="Where Are They Now?"
        right={<span className="text-[12px] text-faint">{museum.formerPlayers.length} former players</span>}
        bodyClassName="overflow-auto"
      >
        {museum.formerPlayers.length === 0 ? (
          <EmptyState
            title="No former players yet"
            body="Notable departed or retired players (25+ club apps or £5M+ fees) will be tracked here."
          />
        ) : (
          <table className="w-full min-w-[760px] border-collapse text-left text-[13px]">
            <thead className="bg-ink-850 text-[12px] tracking-[0.1em] text-faint">
              <tr>
                <th className="h-8 px-2">PLAYER</th>
                <th className="h-8 px-2 text-center">POS</th>
                <th className="h-8 px-2 text-right">APPS</th>
                <th className="h-8 px-2 text-right">GLS</th>
                <th className="h-8 px-2 text-right">AST</th>
                <th className="h-8 px-2 text-right">AVG</th>
                <th className="h-8 px-2 text-right">FEE</th>
                <th className="h-8 px-2">STATUS</th>
              </tr>
            </thead>
            <tbody>
              {museum.formerPlayers.map((player) => (
                <tr key={player.playerId} className="h-[32px] border-b border-line-soft/60">
                  <td className="max-w-52 px-2">
                    {player.linkPlayerId ? (
                      <EntityLink
                        kind="player"
                        id={player.linkPlayerId}
                        label={player.playerName}
                        onNavigate={onNavigate}
                      />
                    ) : (
                      <span className="font-medium text-paper">{player.playerName}</span>
                    )}
                  </td>
                  <td className="px-2 text-center">
                    <PositionBadge
                      code={player.position}
                      title={player.positionLabel}
                    />
                  </td>
                  <td className="px-2 text-right tabnum text-muted">{player.apps}</td>
                  <td className="px-2 text-right tabnum text-paper">{player.goals}</td>
                  <td className="px-2 text-right tabnum text-muted">{player.assists}</td>
                  <td className="px-2 text-right tabnum text-muted">
                    {player.avgRating !== null && player.avgRating > 0 ? player.avgRating.toFixed(2) : "—"}
                  </td>
                  <td className="px-2 text-right tabnum text-gold">
                    {player.transferFee > 0 ? formatMoney(player.transferFee) : "—"}
                  </td>
                  <td className="px-2 text-muted">
                    {player.linkStaffId ? (
                      <EntityLink
                        kind="staff"
                        id={player.linkStaffId}
                        label={player.statusLabel}
                        onNavigate={onNavigate}
                      />
                    ) : player.linkClubId ? (
                      <EntityLink
                        kind="club"
                        id={player.linkClubId}
                        label={player.statusLabel}
                        onNavigate={onNavigate}
                      />
                    ) : (
                      <span className={player.statusKind === "retired" ? "text-faint" : ""}>
                        {player.statusLabel}
                      </span>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Panel>
    </div>
  );
}
