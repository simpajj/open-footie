import { useEffect, useMemo, useState } from "react";

import { commands } from "../bindings";
import {
  EmptyState,
  EntityLink,
  ErrorBlock,
  FormPills,
  LoadingBlock,
  Panel,
  PencilButton,
  type Navigate,
} from "../components/ui";
import { cn, sortLabel } from "../lib/format";
import type { Fixture, LeagueSummary, LeagueTable } from "../lib/models";

function buildForm(fixtures: Fixture[]): Map<number, string[]> {
  const form = new Map<number, string[]>();
  for (const fixture of fixtures) {
    if (!fixture.played || fixture.homeGoals === null || fixture.awayGoals === null) continue;
    const homeResult =
      fixture.homeGoals > fixture.awayGoals ? "W" : fixture.homeGoals === fixture.awayGoals ? "D" : "L";
    const awayResult =
      fixture.awayGoals > fixture.homeGoals ? "W" : fixture.homeGoals === fixture.awayGoals ? "D" : "L";
    const home = form.get(fixture.homeClubId) ?? [];
    home.push(homeResult);
    form.set(fixture.homeClubId, home);
    const away = form.get(fixture.awayClubId) ?? [];
    away.push(awayResult);
    form.set(fixture.awayClubId, away);
  }
  for (const [clubId, results] of form) {
    form.set(clubId, results.slice(-5));
  }
  return form;
}

export function LeagueScreen({
  leagues,
  initialTable,
  initialFixtures,
  userLeagueId,
  userClubId,
  editorEnabled,
  onNavigate,
  onLeagueUpdated,
}: {
  leagues: LeagueSummary[];
  initialTable: LeagueTable | null;
  initialFixtures: Fixture[];
  userLeagueId: number;
  userClubId: number;
  editorEnabled: boolean;
  onNavigate: Navigate;
  onLeagueUpdated: () => void;
}) {
  const [leagueId, setLeagueId] = useState(userLeagueId);
  const [table, setTable] = useState<LeagueTable | null>(initialTable);
  const [fixtures, setFixtures] = useState<Fixture[]>(initialFixtures);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [editorOpen, setEditorOpen] = useState(false);
  const [editorName, setEditorName] = useState("");
  const [editorReputation, setEditorReputation] = useState(10);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);

  useEffect(() => {
    if (leagueId === userLeagueId) {
      setTable(initialTable);
      setFixtures(initialFixtures);
      setError(null);
      setLoading(false);
    }
  }, [initialTable, initialFixtures, leagueId, userLeagueId]);

  useEffect(() => {
    if (leagueId === userLeagueId) return;
    let cancelled = false;
    setLoading(true);
    setError(null);
    void Promise.all([commands.getLeagueTable(leagueId), commands.getFixtures(leagueId)])
      .then(([nextTable, nextFixtures]) => {
        if (cancelled) return;
        setTable(nextTable);
        setFixtures(nextFixtures);
      })
      .catch((cause: unknown) => {
        if (cancelled) return;
        setError(cause instanceof Error ? cause.message : String(cause));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [leagueId, userLeagueId]);

  const form = useMemo(() => buildForm(fixtures), [fixtures]);
  const league = leagues.find((entry) => entry.id === leagueId) ?? null;
  const promotionSpots = league?.promotionSpots ?? 0;
  const relegationSpots = league?.relegationSpots ?? 0;

  useEffect(() => {
    if (!league) return;
    setEditorName(league.name);
    setEditorReputation(league.reputation);
  }, [league?.id, league?.name, league?.reputation]);

  const saveLeague = async () => {
    if (!league) return;
    setSaving(true);
    setSaveError(null);
    try {
      const next = await commands.updateLeague({
        leagueId: league.id,
        name: editorName,
        reputation: editorReputation,
      });
      setEditorName(next.name);
      setEditorReputation(next.reputation);
      setTable((current) => (current ? { ...current, leagueName: next.name } : current));
      onLeagueUpdated();
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="flex h-full min-h-0 flex-col gap-2">
      <div className="flex flex-wrap items-end justify-between gap-2">
        <div>
          <h1 className="text-[13px] font-semibold tracking-[0.18em] text-paper">LEAGUE TABLE</h1>
          <p className="mt-0.5 text-[10px] text-faint">
            {table ? `${table.seasonLabel} · ${table.leagueName}` : "Loading standings"}
          </p>
        </div>
        <div className="flex items-center gap-2">
          {editorEnabled && league ? (
            <PencilButton
              label={editorOpen ? "Close editor" : "Edit league"}
              active={editorOpen}
              onClick={() => setEditorOpen((value) => !value)}
            />
          ) : null}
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

      {editorEnabled && league && editorOpen ? (
        <Panel
          title="IN-GAME EDITOR · LEAGUE"
          right={<span className="text-[9px] tracking-[0.12em] text-gold">TRANSACTIONAL SQLITE WRITE</span>}
          bodyClassName="flex flex-col gap-2 p-2.5"
        >
          {saveError ? <ErrorBlock message={saveError} /> : null}
          <div className="grid gap-2 sm:grid-cols-3">
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint sm:col-span-2">
              LEAGUE NAME
              <input
                value={editorName}
                onChange={(event) => setEditorName(event.target.value)}
                className="h-7 border border-line bg-ink-950 px-2 text-[11px] tracking-normal text-paper outline-none focus:border-gold/50"
              />
            </label>
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint">
              REPUTATION (1-20)
              <input
                type="number"
                min={1}
                max={20}
                value={editorReputation}
                onChange={(event) => setEditorReputation(Number(event.target.value))}
                className="h-7 border border-line bg-ink-950 px-2 text-right tabnum text-[11px] text-paper outline-none focus:border-gold/50"
              />
            </label>
          </div>
          <div className="flex flex-wrap items-center justify-between gap-2 border-t border-line-soft pt-2">
            <p className="text-[9px] leading-relaxed text-faint">
              Prize money is not a column in the version-1 schema, so only the persisted name and
              reputation are editable here.
            </p>
            <button
              type="button"
              onClick={() => void saveLeague()}
              disabled={saving}
              className="h-7 border border-gold/50 bg-gold/15 px-3 text-[10px] font-semibold tracking-[0.1em] text-gold hover:bg-gold/25 disabled:opacity-50"
            >
              {saving ? "SAVING…" : "APPLY CHANGES"}
            </button>
          </div>
        </Panel>
      ) : null}

      <Panel
        title={`STANDINGS${league ? ` · ${league.name.toUpperCase()}` : ""}`}
        right={
          <div className="flex items-center gap-3 text-[9px] tracking-[0.08em]">
            {promotionSpots > 0 ? (
              <span className="flex items-center gap-1 text-mint">
                <span className="h-2 w-2 border-l-2 border-mint" /> PROMOTION
              </span>
            ) : null}
            {relegationSpots > 0 ? (
              <span className="flex items-center gap-1 text-danger">
                <span className="h-2 w-2 border-l-2 border-danger" /> RELEGATION
              </span>
            ) : null}
          </div>
        }
        className="min-h-0 flex-1"
        bodyClassName="min-h-0 overflow-auto"
      >
        {loading ? (
          <LoadingBlock label="LOADING TABLE" />
        ) : !table ? (
          <EmptyState title="NO TABLE" body="Select a division to load its standings." />
        ) : (
          <table className="w-full min-w-[820px] border-collapse text-left text-[11px]">
            <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
              <tr>
                <th className="h-8 w-10 px-2 text-center text-[9px] font-medium tracking-[0.12em] text-faint">
                  POS
                </th>
                <th className="h-8 px-2 text-[9px] font-medium tracking-[0.12em] text-faint">CLUB</th>
                <th className="h-8 w-10 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">P</th>
                <th className="h-8 w-10 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">W</th>
                <th className="h-8 w-10 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">D</th>
                <th className="h-8 w-10 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">L</th>
                <th className="h-8 w-12 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">GF</th>
                <th className="h-8 w-12 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">GA</th>
                <th className="h-8 w-12 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">GD</th>
                <th className="h-8 w-12 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">PTS</th>
                <th className="h-8 w-28 px-2 text-[9px] font-medium tracking-[0.12em] text-faint">FORM</th>
              </tr>
            </thead>
            <tbody>
              {table.rows.map((row) => {
                const isUser = row.clubId === userClubId;
                const isPromotion = promotionSpots > 0 && row.position <= promotionSpots;
                const isRelegation =
                  relegationSpots > 0 && row.position > table.rows.length - relegationSpots;
                return (
                  <tr
                    key={row.clubId}
                    className={cn(
                      "h-[31px] cursor-pointer border-b border-line-soft/60 hover:bg-mint/[0.045]",
                      isUser && "bg-mint/[0.05]",
                    )}
                    onClick={() => onNavigate({ kind: "club", clubId: row.clubId })}
                  >
                    <td
                      className={cn(
                        "border-l-2 px-2 text-center tabnum",
                        isPromotion
                          ? "border-l-mint text-mint"
                          : isRelegation
                            ? "border-l-danger text-danger"
                            : "border-l-transparent text-faint",
                      )}
                    >
                      {row.position}
                    </td>
                    <td className="px-2">
                      <div className="flex min-w-0 items-center gap-2">
                        <span className="w-8 shrink-0 text-[9px] tabnum text-faint">
                          {row.shortName}
                        </span>
                        <EntityLink
                          kind="club"
                          id={row.clubId}
                          label={row.clubName}
                          onNavigate={onNavigate}
                          className={cn("truncate", isUser && "font-semibold text-mint")}
                        />
                        {isUser ? (
                          <span className="inline-flex h-[15px] items-center border border-mint/35 bg-mint/10 px-1 text-[8px] text-mint">
                            YOU
                          </span>
                        ) : null}
                      </div>
                    </td>
                    <td className="px-2 text-right tabnum text-muted">{row.played}</td>
                    <td className="px-2 text-right tabnum text-muted">{row.won}</td>
                    <td className="px-2 text-right tabnum text-muted">{row.drawn}</td>
                    <td className="px-2 text-right tabnum text-muted">{row.lost}</td>
                    <td className="px-2 text-right tabnum text-muted">{row.goalsFor}</td>
                    <td className="px-2 text-right tabnum text-muted">{row.goalsAgainst}</td>
                    <td
                      className={cn(
                        "px-2 text-right tabnum",
                        row.goalDifference > 0
                          ? "text-mint"
                          : row.goalDifference < 0
                            ? "text-danger"
                            : "text-muted",
                      )}
                    >
                      {sortLabel(row.goalDifference)}
                    </td>
                    <td className="px-2 text-right text-[12px] font-semibold tabnum text-paper">
                      {row.points}
                    </td>
                    <td className="px-2">
                      <FormPills results={form.get(row.clubId) ?? []} />
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}
      </Panel>

      <div className="flex flex-wrap items-center justify-between gap-2 text-[9px] tracking-[0.1em] text-faint">
        <span>
          {table
            ? `${table.rows.length} clubs · ${table.rows[0]?.played ?? 0} matches played`
            : "—"}
        </span>
        <span>
          {userClubId
            ? `YOUR CLUB: ${table?.rows.find((row) => row.clubId === userClubId)?.clubName ?? "—"} · ${
                table?.rows.find((row) => row.clubId === userClubId)?.points ?? 0
              } PTS`
            : ""}
        </span>
      </div>
    </div>
  );
}
