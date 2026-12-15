import { useEffect, useMemo, useState } from "react";

import { commands } from "../bindings";
import { ClubBadge } from "../components/ClubBadge";
import {
  EditorActions,
  EmptyState,
  EntityLink,
  ErrorBlock,
  FormPills,
  LoadingBlock,
  Panel,
  PencilButton,
  PositionBadge,
  SavedPill,
  SectionLabel,
  dirtyFieldClass,
  type Navigate,
} from "../components/ui";
import { cn, sortLabel } from "../lib/format";
import type {
  Fixture,
  LeagueLeaders,
  LeagueSummary,
  LeagueTable,
} from "../lib/models";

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

function zoneFor(
  position: number,
  total: number,
  promotionSpots: number,
  relegationSpots: number,
): "title" | "promotion" | "relegation" | null {
  if (position === 1) return "title";
  if (promotionSpots > 0 && position <= promotionSpots) return "promotion";
  if (relegationSpots > 0 && position > total - relegationSpots) return "relegation";
  return null;
}

export function LeagueScreen({
  leagues,
  initialTable,
  initialFixtures,
  userLeagueId,
  userClubId,
  initialLeagueId,
  editorEnabled,
  onNavigate,
  onLeagueUpdated,
}: {
  leagues: LeagueSummary[];
  initialTable: LeagueTable | null;
  initialFixtures: Fixture[];
  userLeagueId: number;
  userClubId: number;
  initialLeagueId?: number;
  editorEnabled: boolean;
  onNavigate: Navigate;
  onLeagueUpdated: () => void;
}) {
  const [leagueId, setLeagueId] = useState(initialLeagueId ?? userLeagueId);
  const [table, setTable] = useState<LeagueTable | null>(
    leagueId === userLeagueId ? initialTable : null,
  );
  const [fixtures, setFixtures] = useState<Fixture[]>(
    leagueId === userLeagueId ? initialFixtures : [],
  );
  const [leaders, setLeaders] = useState<LeagueLeaders | null>(null);
  const [loading, setLoading] = useState(leagueId !== userLeagueId);
  const [error, setError] = useState<string | null>(null);
  const [leadersError, setLeadersError] = useState<string | null>(null);
  const [editorOpen, setEditorOpen] = useState(false);
  const [editorName, setEditorName] = useState("");
  const [editorReputation, setEditorReputation] = useState(10);
  const [baseline, setBaseline] = useState({ name: "", reputation: 10 });
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);

  useEffect(() => {
    if (initialLeagueId && initialLeagueId !== leagueId) {
      setLeagueId(initialLeagueId);
    }
  }, [initialLeagueId, leagueId]);

  useEffect(() => {
    if (leagueId === userLeagueId) {
      setTable(initialTable);
      setFixtures(initialFixtures);
      setError(null);
      setLoading(false);
      return;
    }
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
  }, [leagueId, userLeagueId, initialTable, initialFixtures]);

  useEffect(() => {
    let cancelled = false;
    setLeaders(null);
    setLeadersError(null);
    void commands
      .getLeagueLeaders(leagueId)
      .then((next) => {
        if (!cancelled) setLeaders(next);
      })
      .catch((cause: unknown) => {
        if (!cancelled) setLeadersError(cause instanceof Error ? cause.message : String(cause));
      });
    return () => {
      cancelled = true;
    };
  }, [leagueId, table]);

  const form = useMemo(() => buildForm(fixtures), [fixtures]);
  const league = leagues.find((entry) => entry.id === leagueId) ?? null;
  const promotionSpots = league?.promotionSpots ?? 0;
  const relegationSpots = league?.relegationSpots ?? 0;

  useEffect(() => {
    if (!league) return;
    setEditorName(league.name);
    setEditorReputation(league.reputation);
    setBaseline({ name: league.name, reputation: league.reputation });
  }, [league?.id, league?.name, league?.reputation]);

  useEffect(() => {
    if (!saved) return;
    const timer = window.setTimeout(() => setSaved(false), 2400);
    return () => window.clearTimeout(timer);
  }, [saved]);

  useEffect(() => {
    if (!editorOpen) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        setEditorName(baseline.name);
        setEditorReputation(baseline.reputation);
        setSaveError(null);
        setEditorOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [editorOpen, baseline]);

  const nameDirty = editorName !== baseline.name;
  const reputationDirty = editorReputation !== baseline.reputation;
  const dirty = nameDirty || reputationDirty;

  const cancelLeague = () => {
    setEditorName(baseline.name);
    setEditorReputation(baseline.reputation);
    setSaveError(null);
    setEditorOpen(false);
  };

  const saveLeague = async (closeAfter: boolean) => {
    if (!league || !dirty || saving) return;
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
      setBaseline({ name: next.name, reputation: next.reputation });
      setTable((current) => (current ? { ...current, leagueName: next.name } : current));
      setSaved(true);
      onLeagueUpdated();
      if (closeAfter) setEditorOpen(false);
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <SectionLabel>League table</SectionLabel>
          <h1 className="mt-0.5 text-[22px] font-semibold tracking-[-0.02em] text-paper">
            {table?.leagueName ?? league?.name ?? "Standings"}
          </h1>
          <p className="mt-1 text-[13px] text-muted">
            {table ? `${table.seasonLabel} · ${table.rows.length} clubs` : "Loading standings"}
            {league ? ` · Reputation ${league.reputation}/20` : ""}
          </p>
        </div>
        <div className="flex items-center gap-2">
          {saved ? <SavedPill /> : null}
          {editorEnabled && league ? (
            <PencilButton
              label={editorOpen ? "Close editor" : "Edit league"}
              active={editorOpen}
              onClick={() => {
                if (editorOpen) {
                  cancelLeague();
                } else {
                  setEditorName(baseline.name);
                  setEditorReputation(baseline.reputation);
                  setEditorOpen(true);
                }
              }}
            />
          ) : null}
          <label className="flex items-center gap-2 text-[13px] text-faint">
            Division
            <select
              value={leagueId}
              onChange={(event) => {
                setLeagueId(Number(event.target.value));
                setEditorOpen(false);
              }}
              className="h-8 rounded-md border border-line bg-ink-900 px-2 text-[13px] text-paper outline-none focus:border-emerald-400/40"
            >
              {leagues.map((entry) => (
                <option key={entry.id} value={entry.id}>
                  {entry.nation} · {entry.name}
                </option>
              ))}
            </select>
          </label>
        </div>
      </div>

      {error ? <ErrorBlock message={error} /> : null}

      {editorEnabled && league && editorOpen ? (
        <Panel
          title="League editor"
          bodyClassName="flex flex-col gap-2 p-3"
        >
          {saveError ? <ErrorBlock message={saveError} /> : null}
          <div className="grid gap-2 sm:grid-cols-3">
            <label className="flex flex-col gap-1 text-[13px] text-faint sm:col-span-2">
              League name
              <input
                value={editorName}
                onChange={(event) => setEditorName(event.target.value)}
                className={cn(
                  "h-8 rounded-md border px-2 text-[13px] text-paper outline-none focus:border-amber-400/40",
                  dirtyFieldClass(nameDirty),
                )}
              />
            </label>
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Reputation (1–20)
              <input
                type="number"
                min={1}
                max={20}
                value={editorReputation}
                onChange={(event) => setEditorReputation(Number(event.target.value))}
                className={cn(
                  "h-8 rounded-md border px-2 text-right tabnum text-[13px] text-paper outline-none focus:border-amber-400/40",
                  dirtyFieldClass(reputationDirty),
                )}
              />
            </label>
          </div>
          <EditorActions
            dirty={dirty}
            saving={saving}
            saved={saved}
            hint="Name and reputation are saved with the career."
            onSave={() => void saveLeague(false)}
            onSaveClose={() => void saveLeague(true)}
            onCancel={cancelLeague}
          />
        </Panel>
      ) : null}

      <div className="grid min-h-0 flex-1 gap-3 xl:grid-cols-[minmax(0,1.45fr)_minmax(300px,0.55fr)]">
        <Panel
          title="Standings"
          right={
            <div className="flex items-center gap-3 text-[12px] text-faint">
              <span className="flex items-center gap-1">
                <span className="h-2.5 w-0.5 rounded bg-amber-400" /> Title
              </span>
              {promotionSpots > 0 ? (
                <span className="flex items-center gap-1">
                  <span className="h-2.5 w-0.5 rounded bg-emerald-400" /> Promotion
                </span>
              ) : null}
              {relegationSpots > 0 ? (
                <span className="flex items-center gap-1">
                  <span className="h-2.5 w-0.5 rounded bg-red-400" /> Relegation
                </span>
              ) : null}
            </div>
          }
          className="min-h-0"
          bodyClassName="min-h-0 overflow-auto"
        >
          {loading ? (
            <LoadingBlock label="Loading table" />
          ) : !table ? (
            <EmptyState title="No table" body="Select a division to load its standings." />
          ) : (
            <table className="w-full min-w-[640px] border-collapse text-left text-[13px]">
              <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
                <tr>
                  <th className="h-8 w-9 px-2 text-center text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                    Pos
                  </th>
                  <th className="h-8 px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                    Club
                  </th>
                  <th className="h-8 w-9 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                    P
                  </th>
                  <th className="h-8 w-9 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                    W
                  </th>
                  <th className="h-8 w-9 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                    D
                  </th>
                  <th className="h-8 w-9 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                    L
                  </th>
                  <th className="h-8 w-11 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                    GF
                  </th>
                  <th className="h-8 w-11 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                    GA
                  </th>
                  <th className="h-8 w-11 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                    GD
                  </th>
                  <th className="h-8 w-11 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                    Pts
                  </th>
                  <th className="h-8 w-[104px] px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                    Form
                  </th>
                </tr>
              </thead>
              <tbody>
                {table.rows.map((row) => {
                  const isUser = row.clubId === userClubId;
                  const zone = zoneFor(row.position, table.rows.length, promotionSpots, relegationSpots);
                  return (
                    <tr
                      key={row.clubId}
                      className={cn(
                        "h-[31px] cursor-pointer border-b border-line/60 transition-colors hover:bg-ink-800/60",
                        isUser && "bg-emerald-400/[0.06]",
                      )}
                      onClick={() => onNavigate({ kind: "club", clubId: row.clubId })}
                    >
                      <td
                        className={cn(
                          "border-l-2 px-2 text-center text-[13px] font-semibold tabnum",
                          zone === "title"
                            ? "border-l-amber-400 text-amber-300"
                            : zone === "promotion"
                              ? "border-l-emerald-400 text-emerald-300"
                              : zone === "relegation"
                                ? "border-l-red-400 text-red-300"
                                : "border-l-transparent text-faint",
                        )}
                      >
                        {row.position}
                      </td>
                      <td className="px-2">
                        <div className="flex min-w-0 items-center gap-2">
                          <ClubBadge
                            shortName={row.shortName}
                            primaryColor={row.primaryColor}
                            secondaryColor={row.secondaryColor}
                            badgeShape={row.badgeShape}
                            badgePattern={row.badgePattern}
                            badgeMotif={row.badgeMotif}
                            badgeEstablished={row.badgeEstablished}
                            badgeText={row.badgeText}
                            size="xs"
                            className="shrink-0"
                          />
                          <span className="w-8 shrink-0 text-[12px] tabnum text-faint">
                            {row.shortName}
                          </span>
                          <EntityLink
                            kind="club"
                            id={row.clubId}
                            label={row.clubName}
                            onNavigate={onNavigate}
                            className={cn("truncate", isUser && "font-medium text-emerald-200")}
                          />
                          {isUser ? (
                            <span className="rounded border border-emerald-400/25 bg-emerald-400/10 px-1 text-[12px] text-emerald-300">
                              You
                            </span>
                          ) : null}
                        </div>
                      </td>
                      <td className="px-1 text-right tabnum text-muted">{row.played}</td>
                      <td className="px-1 text-right tabnum text-muted">{row.won}</td>
                      <td className="px-1 text-right tabnum text-muted">{row.drawn}</td>
                      <td className="px-1 text-right tabnum text-muted">{row.lost}</td>
                      <td className="px-1 text-right tabnum text-muted">{row.goalsFor}</td>
                      <td className="px-1 text-right tabnum text-muted">{row.goalsAgainst}</td>
                      <td
                        className={cn(
                          "px-1 text-right tabnum",
                          row.goalDifference > 0
                            ? "text-emerald-300"
                            : row.goalDifference < 0
                              ? "text-red-300"
                              : "text-muted",
                        )}
                      >
                        {sortLabel(row.goalDifference)}
                      </td>
                      <td className="px-1 text-right text-[12px] font-semibold tabnum text-paper">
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

        <div className="flex min-h-0 flex-col gap-3 overflow-y-auto pr-0.5">
          <Panel title="Division summary" bodyClassName="p-3">
            <div className="grid grid-cols-2 gap-3 text-[13px]">
              <div>
                <p className="text-[12px] uppercase tracking-[0.14em] text-faint">Clubs</p>
                <p className="mt-0.5 text-[15px] font-semibold tabnum text-paper">
                  {table?.rows.length ?? "—"}
                </p>
              </div>
              <div>
                <p className="text-[12px] uppercase tracking-[0.14em] text-faint">Tier</p>
                <p className="mt-0.5 text-[15px] font-semibold tabnum text-paper">
                  {league ? `T${league.tier}` : "—"}
                </p>
              </div>
              <div>
                <p className="text-[12px] uppercase tracking-[0.14em] text-faint">Reputation</p>
                <p className="mt-0.5 text-[15px] font-semibold tabnum text-paper">
                  {league ? `${league.reputation}/20` : "—"}
                </p>
              </div>
              <div>
                <p className="text-[12px] uppercase tracking-[0.14em] text-faint">Promotion</p>
                <p className="mt-0.5 text-[13px] text-emerald-300">
                  {promotionSpots > 0 ? `${promotionSpots} spots` : "—"}
                </p>
              </div>
              <div>
                <p className="text-[12px] uppercase tracking-[0.14em] text-faint">Relegation</p>
                <p className="mt-0.5 text-[13px] text-red-300">
                  {relegationSpots > 0 ? `${relegationSpots} spots` : "—"}
                </p>
              </div>
            </div>
          </Panel>

          <LeaderPanel
            title="Top scorers"
            metric="Goals"
            leaders={leaders?.topScorers ?? []}
            loading={leaders === null}
            error={leadersError}
            onNavigate={onNavigate}
          />
          <LeaderPanel
            title="Top assists"
            metric="Assists"
            leaders={leaders?.topAssists ?? []}
            loading={leaders === null}
            error={leadersError}
            onNavigate={onNavigate}
          />
          <LeaderPanel
            title="Highest rated"
            metric="Rating"
            leaders={leaders?.topRated ?? []}
            loading={leaders === null}
            error={leadersError}
            onNavigate={onNavigate}
          />
        </div>
      </div>
    </div>
  );
}

function LeaderPanel({
  title,
  metric,
  leaders,
  loading,
  error,
  onNavigate,
}: {
  title: string;
  metric: string;
  leaders: LeagueLeaders["topScorers"];
  loading: boolean;
  error: string | null;
  onNavigate: Navigate;
}) {
  return (
    <Panel
      title={title}
      right={<span className="text-[12px] uppercase tracking-[0.12em] text-faint">{metric}</span>}
      bodyClassName="p-1.5"
      className="min-h-0"
    >
      {error ? (
        <p className="px-2 py-2 text-[13px] text-red-300">{error}</p>
      ) : loading ? (
        <p className="px-2 py-2 text-[13px] text-faint">Loading leaders…</p>
      ) : leaders.length === 0 ? (
        <p className="px-2 py-2 text-[13px] text-faint">No players qualify yet.</p>
      ) : (
        <ul className="space-y-0.5">
          {leaders.map((leader, index) => (
            <li key={`${title}-${leader.playerId}`}>
              <div className="flex items-center gap-2 rounded-md px-1.5 py-1 hover:bg-ink-800/60">
                <span className="w-4 text-center text-[13px] tabnum text-faint">{index + 1}</span>
                <PositionBadge
                  code={leader.position}
                  group={leader.positionGroup}
                  className="h-[21px] min-w-[28px] px-1 text-[12px]"
                />
                <div className="min-w-0 flex-1">
                  <EntityLink
                    kind="player"
                    id={leader.playerId}
                    label={leader.playerName}
                    onNavigate={onNavigate}
                    className="block truncate text-[13px] text-paper"
                  />
                  <p className="truncate text-[12px] text-faint">
                    {leader.clubName} · {leader.secondary}
                  </p>
                </div>
                <span className="text-[12px] font-semibold tabnum text-emerald-300">
                  {metric === "Rating"
                    ? (leader.value ?? 0).toFixed(2)
                    : Math.round(leader.value ?? 0)}
                </span>
              </div>
            </li>
          ))}
        </ul>
      )}
    </Panel>
  );
}
