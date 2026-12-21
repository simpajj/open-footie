import { useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";

import { commands } from "../bindings";
import { ClubBadge } from "../components/ClubBadge";
import { FederationBadge } from "../components/FederationBadge";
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
import { CupCompetitionView } from "./CupCompetitionView";
import { cn, ratingClass, sortLabel } from "../lib/format";
import type {
  Cups,
  Fixture,
  LeagueClubStatRow,
  LeagueLeaders,
  LeaguePlayerStatRow,
  LeagueSummary,
  LeagueTable,
  LeagueTacticalLandscape,
} from "../lib/models";

type LeagueView = "standings" | "player_stats" | "club_stats";
type SortDirection = "asc" | "desc";
type PlayerSortKey =
  | "name"
  | "club"
  | "position"
  | "apps"
  | "starts"
  | "minutes"
  | "goals"
  | "assists"
  | "goalContributions"
  | "rating"
  | "cleanSheets"
  | "yellow"
  | "red";
type ClubSortKey =
  | "club"
  | "played"
  | "possession"
  | "shots"
  | "goalsFor"
  | "goalsAgainst"
  | "cleanSheets"
  | "attendance"
  | "cards"
  | "identity";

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

function alignmentTone(value: number): string {
  if (value >= 75) return "text-emerald-300";
  if (value >= 62) return "text-sky-300";
  if (value >= 50) return "text-amber-300";
  return "text-red-300";
}

function zoneFor(
  position: number,
  total: number,
  promotionSpots: number,
  relegationSpots: number,
  continentalSpots: number,
): "title" | "continental" | "promotion" | "relegation" | null {
  if (position === 1) return "title";
  if (continentalSpots > 0 && position <= continentalSpots) return "continental";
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
  initialView,
  editorEnabled,
  onNavigate,
  onViewChange,
  onLeagueChange,
  onLeagueUpdated,
}: {
  leagues: LeagueSummary[];
  initialTable: LeagueTable | null;
  initialFixtures: Fixture[];
  userLeagueId: number;
  userClubId: number;
  initialLeagueId?: number;
  initialView?: LeagueView;
  editorEnabled: boolean;
  onNavigate: Navigate;
  onViewChange?: (view: LeagueView) => void;
  onLeagueChange?: (leagueId: number) => void;
  onLeagueUpdated: () => void;
}) {
  const [leagueId, setLeagueId] = useState(initialLeagueId ?? userLeagueId);
  const [cupSelection, setCupSelection] = useState("none");
  const [cups, setCups] = useState<Cups | null>(null);
  const [cupsLoading, setCupsLoading] = useState(true);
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
  const [view, setView] = useState<LeagueView>(initialView ?? "standings");
  const [playerStats, setPlayerStats] = useState<LeaguePlayerStatRow[] | null>(null);
  const [clubStats, setClubStats] = useState<LeagueClubStatRow[] | null>(null);
  const [statsLoading, setStatsLoading] = useState(false);
  const [statsError, setStatsError] = useState<string | null>(null);
  const [landscape, setLandscape] = useState<LeagueTacticalLandscape | null>(null);
  const [landscapeLoading, setLandscapeLoading] = useState(false);
  const [landscapeError, setLandscapeError] = useState<string | null>(null);
  const [positionFilter, setPositionFilter] = useState("ALL");
  const [clubFilter, setClubFilter] = useState("ALL");
  const [playerSort, setPlayerSort] = useState<PlayerSortKey>("goals");
  const [playerDirection, setPlayerDirection] = useState<SortDirection>("desc");
  const [clubSort, setClubSort] = useState<ClubSortKey>("played");
  const [clubDirection, setClubDirection] = useState<SortDirection>("desc");
  const [editorOpen, setEditorOpen] = useState(false);
  const [editorName, setEditorName] = useState("");
  const [editorReputation, setEditorReputation] = useState(10);
  const [baseline, setBaseline] = useState({ name: "", reputation: 10 });
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);

  useEffect(() => {
    const target = initialLeagueId ?? userLeagueId;
    if (target !== leagueId) {
      setLeagueId(target);
      setCupSelection("none");
    }
  }, [initialLeagueId, userLeagueId, leagueId]);

  useEffect(() => {
    setView(initialView ?? "standings");
  }, [initialView]);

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
  }, [initialTable]);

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

  useEffect(() => {
    let cancelled = false;
    setPlayerStats(null);
    setClubStats(null);
    setStatsError(null);
    setStatsLoading(true);
    void Promise.all([
      commands.getLeaguePlayerStats(leagueId),
      commands.getLeagueClubStats(leagueId),
    ])
      .then(([nextPlayers, nextClubs]) => {
        if (cancelled) return;
        setPlayerStats(nextPlayers);
        setClubStats(nextClubs);
      })
      .catch((cause: unknown) => {
        if (!cancelled) {
          setStatsError(cause instanceof Error ? cause.message : String(cause));
        }
      })
      .finally(() => {
        if (!cancelled) setStatsLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [leagueId, table]);

  useEffect(() => {
    let cancelled = false;
    setLandscape(null);
    setLandscapeError(null);
    setLandscapeLoading(true);
    void commands
      .getLeagueTacticalLandscape(leagueId)
      .then((next) => {
        if (!cancelled) setLandscape(next);
      })
      .catch((cause: unknown) => {
        if (!cancelled) {
          setLandscapeError(cause instanceof Error ? cause.message : String(cause));
        }
      })
      .finally(() => {
        if (!cancelled) setLandscapeLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [leagueId, table]);

  const form = useMemo(() => buildForm(fixtures), [fixtures]);
  const league = leagues.find((entry) => entry.id === leagueId) ?? null;

  const playerRows = useMemo(() => {
    const rows = (playerStats ?? []).filter((row) => {
      if (positionFilter !== "ALL" && row.positionGroup !== positionFilter) return false;
      if (clubFilter !== "ALL" && row.clubId !== Number(clubFilter)) return false;
      return true;
    });
    const metric = (row: LeaguePlayerStatRow): number | string => {
      switch (playerSort) {
        case "name":
          return row.playerName;
        case "club":
          return row.clubName;
        case "position":
          return row.position;
        case "apps":
          return row.apps;
        case "starts":
          return row.starts;
        case "minutes":
          return row.minutes;
        case "goals":
          return row.goals;
        case "assists":
          return row.assists;
        case "goalContributions":
          return row.goalContributions;
        case "rating":
          return row.averageRating ?? 0;
        case "cleanSheets":
          return row.cleanSheets;
        case "yellow":
          return row.yellowCards;
        case "red":
          return row.redCards;
      }
    };
    return [...rows].sort((first, second) => {
      const a = metric(first);
      const b = metric(second);
      let comparison =
        typeof a === "string" && typeof b === "string"
          ? a.localeCompare(b)
          : Number(a) - Number(b);
      if (comparison === 0) comparison = first.playerName.localeCompare(second.playerName);
      return playerDirection === "asc" ? comparison : -comparison;
    });
  }, [playerStats, positionFilter, clubFilter, playerSort, playerDirection]);

  const clubRows = useMemo(() => {
    const rows = clubStats ?? [];
    const metric = (row: LeagueClubStatRow): number | string => {
      switch (clubSort) {
        case "club":
          return row.clubName;
        case "played":
          return row.played;
        case "possession":
          return row.averagePossession ?? 0;
        case "shots":
          return row.shotsPerGame ?? 0;
        case "goalsFor":
          return row.goalsFor;
        case "goalsAgainst":
          return row.goalsAgainst;
        case "cleanSheets":
          return row.cleanSheets;
        case "attendance":
          return row.averageAttendance ?? 0;
        case "cards":
          return row.yellowCards + row.redCards * 2;
        case "identity":
          return row.identityAlignment ?? 0;
      }
    };
    return [...rows].sort((first, second) => {
      const a = metric(first);
      const b = metric(second);
      let comparison =
        typeof a === "string" && typeof b === "string"
          ? a.localeCompare(b)
          : Number(a) - Number(b);
      if (comparison === 0) comparison = first.clubName.localeCompare(second.clubName);
      return clubDirection === "asc" ? comparison : -comparison;
    });
  }, [clubStats, clubSort, clubDirection]);

  const sortByPlayerMetric = (key: PlayerSortKey) => {
    if (key === playerSort) {
      setPlayerDirection((value) => (value === "asc" ? "desc" : "asc"));
    } else {
      setPlayerSort(key);
      setPlayerDirection(key === "name" || key === "club" || key === "position" ? "asc" : "desc");
    }
  };

  const sortByClubMetric = (key: ClubSortKey) => {
    if (key === clubSort) {
      setClubDirection((value) => (value === "asc" ? "desc" : "asc"));
    } else {
      setClubSort(key);
      setClubDirection(key === "club" || key === "goalsAgainst" ? "asc" : "desc");
    }
  };

  const viewAllPlayers = (key: "goals" | "assists" | "rating") => {
    setPositionFilter("ALL");
    setClubFilter("ALL");
    setPlayerSort(key);
    setPlayerDirection("desc");
    setView("player_stats");
    onViewChange?.("player_stats");
  };
  const promotionSpots = league?.promotionSpots ?? 0;
  const relegationSpots = league?.relegationSpots ?? 0;
  const continentalSpots = league?.tier === 1 ? 5 : 0;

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

  const isDomesticCupSelection = cupSelection.startsWith("domestic:");
  const isContinentalCupSelection = cupSelection === "continental";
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
      : "LEAGUE TABLE";
  const headerTitle = isContinentalCupSelection
    ? selectedContinentalCup?.name ?? cups?.continental?.name ?? "Continental Cup"
    : isDomesticCupSelection
      ? selectedDomesticCup?.name ?? "Domestic Cup"
      : table?.leagueName ?? league?.name ?? "Standings";
  const headerSubtitle: ReactNode = isContinentalCupSelection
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
    : isDomesticCupSelection
      ? selectedDomesticCup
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
      : table
        ? `${table.seasonLabel} · ${table.rows.length} clubs${
            league ? ` · Reputation ${league.reputation}/20` : ""
          }`
        : "Loading standings";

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
          <SectionLabel>{headerEyebrow}</SectionLabel>
          <h1 className="mt-0.5 text-[22px] font-semibold tracking-[-0.02em] text-paper">
            {headerTitle}
          </h1>
          <p className="mt-1 text-[13px] text-muted">{headerSubtitle}</p>
          {table?.activeDirective ? (
            <div className="mt-1.5">
              <FederationBadge directive={table.activeDirective} inlineSummary />
            </div>
          ) : null}
        </div>
        <div className="flex items-center gap-2">
          {saved ? <SavedPill /> : null}
          {cupSelection === "none" && editorEnabled && league ? (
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
            Competition
            <select
              value={cupSelection === "none" ? `league:${leagueId}` : cupSelection}
              onChange={(event) => {
                const value = event.target.value;
                setEditorOpen(false);
                if (value.startsWith("league:")) {
                  setCupSelection("none");
                  const nextLeagueId = Number(value.slice("league:".length));
                  setLeagueId(nextLeagueId);
                  onLeagueChange?.(nextLeagueId);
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
          </label>
        </div>
      </div>

      {error ? <ErrorBlock message={error} /> : null}

      {cupSelection === "none" && editorEnabled && league && editorOpen ? (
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

      {view === "standings" && cupSelection !== "none" ? (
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
      {view !== "standings" && statsLoading ? (
        <div className="flex justify-end">
          <span className="text-[12px] text-faint">Loading stats…</span>
        </div>
      ) : null}

      <div
        className={cn(
          "grid min-h-0 flex-1 gap-3 overflow-hidden",
          view === "standings" &&
            "xl:grid-cols-[minmax(0,1.45fr)_minmax(300px,0.55fr)] xl:grid-rows-[minmax(0,1fr)]",
        )}
      >
        <Panel
          title={
            view === "standings"
              ? "Standings"
              : view === "player_stats"
                ? "Player Stats"
                : "Club Stats"
          }
          right={
            view === "standings" ? (
              <div className="flex items-center gap-3 text-[12px] text-faint">
                <span className="flex items-center gap-1">
                  <span className="h-2.5 w-0.5 rounded bg-amber-400" /> Title
                </span>
                {continentalSpots > 0 ? (
                  <span className="flex items-center gap-1">
                    <span className="h-2.5 w-0.5 rounded bg-steel-400" /> Continental
                  </span>
                ) : null}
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
            ) : view === "player_stats" ? (
              <div className="flex flex-wrap items-center gap-2 text-[12px] text-faint">
                <select
                  value={positionFilter}
                  onChange={(event) => setPositionFilter(event.target.value)}
                  aria-label="Filter player stats by position group"
                  className="h-7 rounded-md border border-line bg-ink-900 px-1.5 text-[12px] text-paper outline-none focus:border-steel-400/50"
                >
                  <option value="ALL">All positions</option>
                  <option value="GK">Goalkeepers</option>
                  <option value="DEF">Defence</option>
                  <option value="MID">Midfield</option>
                  <option value="ATT">Attack</option>
                </select>
                <select
                  value={clubFilter}
                  onChange={(event) => setClubFilter(event.target.value)}
                  aria-label="Filter player stats by club"
                  className="h-7 max-w-[180px] rounded-md border border-line bg-ink-900 px-1.5 text-[12px] text-paper outline-none focus:border-steel-400/50"
                >
                  <option value="ALL">All clubs</option>
                  {(table?.rows ?? []).map((row) => (
                    <option key={row.clubId} value={row.clubId}>
                      {row.clubName}
                    </option>
                  ))}
                </select>
              </div>
            ) : (
              <span className="text-[12px] text-faint">
                {clubRows.length} clubs · {league ? `${table?.seasonLabel ?? ""}` : ""}
              </span>
            )
          }
          className="min-h-0"
          bodyClassName="min-h-0 overflow-auto"
        >
          {view === "standings" ? (
          loading ? (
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
                  const zone = zoneFor(
                    row.position,
                    table.rows.length,
                    promotionSpots,
                    relegationSpots,
                    continentalSpots,
                  );
                  return (
                    <tr
                      key={row.clubId}
                      className={cn(
                        "h-[31px] cursor-pointer border-b border-line/60 transition-colors hover:bg-ink-800/60",
                        isUser && "bg-steel-400/[0.06]",
                      )}
                      onClick={() => onNavigate({ kind: "club", clubId: row.clubId })}
                    >
                      <td
                        className={cn(
                          "border-l-2 px-2 text-center text-[13px] font-semibold tabnum",
                          zone === "title"
                            ? "border-l-amber-400 text-amber-300"
                            : zone === "continental"
                              ? "border-l-steel-400 text-steel-300"
                              : zone === "promotion"
                                ? "border-l-emerald-400 text-emerald-300"
                                : zone === "relegation"
                                  ? "border-l-red-400 text-red-300"
                                  : "border-l-transparent text-muted",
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
                            className={cn("truncate", isUser && "font-medium text-steel-200")}
                          />
                          {isUser ? (
                            <span className="rounded border border-steel-400/30 bg-steel-400/10 px-1 text-[12px] text-steel-200">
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
          )
          ) : view === "player_stats" ? (
            <PlayerStatsTable
              rows={playerRows}
              loading={statsLoading}
              error={statsError}
              sortKey={playerSort}
              direction={playerDirection}
              onSort={sortByPlayerMetric}
              onNavigate={onNavigate}
            />
          ) : (
            <div className="flex flex-col gap-2">
              <LeagueTacticalLandscapeCard
                landscape={landscape}
                loading={landscapeLoading}
                error={landscapeError}
              />
              <ClubStatsTable
                rows={clubRows}
                loading={statsLoading}
                error={statsError}
                sortKey={clubSort}
                direction={clubDirection}
                onSort={sortByClubMetric}
                onNavigate={onNavigate}
              />
            </div>
          )}
        </Panel>

        {view === "standings" ? (
        <div className="flex min-h-0 flex-col gap-3 overflow-y-auto pr-0.5">
          <Panel title="Division summary" bodyClassName="p-3" className="shrink-0">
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
                <p className="text-[12px] uppercase tracking-[0.14em] text-faint">Continental</p>
                <p className="mt-0.5 text-[13px] text-steel-300">
                  {continentalSpots > 0 ? `${continentalSpots} spots` : "—"}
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

          <MonthlyAwardPanel
            award={leaders?.monthlyAward ?? null}
            loading={leaders === null}
            error={leadersError}
            onNavigate={onNavigate}
          />

          <LeaderPanel
            title="Top scorers"
            metric="Goals"
            leaders={leaders?.topScorers ?? []}
            loading={leaders === null}
            error={leadersError}
            onNavigate={onNavigate}
            onViewAll={() => viewAllPlayers("goals")}
          />
          <LeaderPanel
            title="Top assists"
            metric="Assists"
            leaders={leaders?.topAssists ?? []}
            loading={leaders === null}
            error={leadersError}
            onNavigate={onNavigate}
            onViewAll={() => viewAllPlayers("assists")}
          />
          <LeaderPanel
            title="Highest rated"
            metric="Rating"
            leaders={leaders?.topRated ?? []}
            loading={leaders === null}
            error={leadersError}
            onNavigate={onNavigate}
            onViewAll={() => viewAllPlayers("rating")}
          />
        </div>
        ) : null}
      </div>
      </>
      )}
    </div>
  );
}

function MonthlyAwardPanel({
  award,
  loading,
  error,
  onNavigate,
}: {
  award: NonNullable<LeagueLeaders["monthlyAward"]> | null;
  loading: boolean;
  error: string | null;
  onNavigate: Navigate;
}) {
  if (!award) {
    return null;
  }
  return (
    <Panel
      title="Monthly awards"
      right={<span className="text-[12px] tabnum text-faint">{award.monthLabel}</span>}
      bodyClassName="p-2.5"
      className="shrink-0"
    >
      {error ? (
        <p className="px-1 py-1 text-[13px] text-red-300">{error}</p>
      ) : loading ? (
        <p className="px-1 py-1 text-[13px] text-faint">Loading awards…</p>
      ) : (
        <div className="flex flex-col gap-2 text-[13px]">
          {award.playerOfMonth ? (
            <div>
              <p className="text-[12px] uppercase tracking-[0.12em] text-faint">
                Player of the Month
              </p>
              <div className="mt-0.5 flex flex-wrap items-baseline gap-x-1.5">
                <EntityLink
                  kind="player"
                  id={award.playerOfMonth.playerId}
                  label={award.playerOfMonth.playerName}
                  onNavigate={onNavigate}
                  className="text-paper"
                />
                <span className="text-faint">·</span>
                {award.playerOfMonth.clubId ? (
                  <EntityLink
                    kind="club"
                    id={award.playerOfMonth.clubId}
                    label={award.playerOfMonth.clubName}
                    onNavigate={onNavigate}
                    className="text-muted"
                  />
                ) : (
                  <span className="text-muted">{award.playerOfMonth.clubName}</span>
                )}
              </div>
              <p className="mt-0.5 text-[12px] text-emerald-300/90">
                {award.playerOfMonth.detail}
              </p>
              {award.playerShortlist.length > 1 ? (
                <p className="mt-1 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[12px] text-faint">
                  <span>Shortlist:</span>
                  {award.playerShortlist.slice(1).map((player) => (
                    <span key={player.playerId} className="inline-flex items-center gap-1">
                      <EntityLink
                        kind="player"
                        id={player.playerId}
                        label={player.playerName}
                        onNavigate={onNavigate}
                      />
                      {player.clubId ? (
                        <EntityLink
                          kind="club"
                          id={player.clubId}
                          label={`(${player.clubName})`}
                          onNavigate={onNavigate}
                          className="text-faint"
                        />
                      ) : (
                        <span>({player.clubName})</span>
                      )}
                    </span>
                  ))}
                </p>
              ) : null}
            </div>
          ) : null}
          {award.managerOfMonth ? (
            <div className="border-t border-line pt-1.5">
              <p className="text-[12px] uppercase tracking-[0.12em] text-faint">
                Manager of the Month
              </p>
              <div className="mt-0.5 flex flex-wrap items-baseline gap-x-1.5">
                <EntityLink
                  kind="club"
                  id={award.managerOfMonth.clubId}
                  label={award.managerOfMonth.clubName}
                  onNavigate={onNavigate}
                  className="text-paper"
                />
                {award.managerRunnerUp ? (
                  <span className="inline-flex items-center gap-1 text-[12px] text-faint">
                    · Runner-up:{" "}
                    <EntityLink
                      kind="club"
                      id={award.managerRunnerUp.clubId}
                      label={award.managerRunnerUp.clubName}
                      onNavigate={onNavigate}
                      className="text-faint"
                    />
                  </span>
                ) : null}
              </div>
              <p className="mt-0.5 text-[12px] text-amber-300/90">
                {award.managerOfMonth.detail}
              </p>
            </div>
          ) : null}
        </div>
      )}
    </Panel>
  );
}

function LeaderPanel({
  title,
  metric,
  leaders,
  loading,
  error,
  onNavigate,
  onViewAll,
}: {
  title: string;
  metric: string;
  leaders: LeagueLeaders["topScorers"];
  loading: boolean;
  error: string | null;
  onNavigate: Navigate;
  onViewAll: () => void;
}) {
  return (
    <Panel
      title={title}
      right={
        <div className="flex items-center gap-2">
          <span className="text-[12px] uppercase tracking-[0.12em] text-faint">{metric}</span>
          <button
            type="button"
            onClick={onViewAll}
            className="h-6 rounded border border-line bg-ink-850 px-1.5 text-[11px] font-semibold text-steel-300 hover:border-steel-400/40 hover:bg-steel-400/10"
          >
            View all
          </button>
        </div>
      }
      bodyClassName="p-1.5"
      className="shrink-0"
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
                    <EntityLink
                      kind="club"
                      id={leader.clubId}
                      label={leader.clubName}
                      onNavigate={onNavigate}
                      className="font-normal text-faint"
                    />{" "}
                    · {leader.secondary}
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

function SortHeader<K extends string>({
  label,
  sortKey,
  activeKey,
  direction,
  onSort,
  align = "right",
  className,
}: {
  label: string;
  sortKey: K;
  activeKey: K;
  direction: SortDirection;
  onSort: (key: K) => void;
  align?: "left" | "right" | "center";
  className?: string;
}) {
  const active = sortKey === activeKey;
  return (
    <th
      className={cn(
        "h-8 whitespace-nowrap px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint",
        align === "right" ? "text-right" : align === "center" ? "text-center" : "text-left",
        className,
      )}
    >
      <button
        type="button"
        onClick={() => onSort(sortKey)}
        className={cn(
          "inline-flex items-center gap-1 whitespace-nowrap uppercase tracking-[0.12em] hover:text-paper",
          active && "text-paper",
        )}
      >
        {label}
        <span className={cn("text-[10px]", active ? "text-steel-300" : "text-faint/60")}>
          {active ? (direction === "asc" ? "▲" : "▼") : "↕"}
        </span>
      </button>
    </th>
  );
}

function PlayerStatsTable({
  rows,
  loading,
  error,
  sortKey,
  direction,
  onSort,
  onNavigate,
}: {
  rows: LeaguePlayerStatRow[];
  loading: boolean;
  error: string | null;
  sortKey: PlayerSortKey;
  direction: SortDirection;
  onSort: (key: PlayerSortKey) => void;
  onNavigate: Navigate;
}) {
  if (error) return <div className="p-3"><ErrorBlock message={error} /></div>;
  if (loading) return <LoadingBlock label="Loading player stats" />;
  if (rows.length === 0) {
    return (
      <EmptyState
        title="No player stats match"
        body="Play a league match or widen the position and club filters."
      />
    );
  }
  return (
    <table className="w-full min-w-[1020px] border-collapse whitespace-nowrap text-left text-[13px]">
      <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
        <tr>
          <SortHeader label="Player" sortKey="name" activeKey={sortKey} direction={direction} onSort={onSort} align="left" className="px-2.5" />
          <SortHeader label="Club" sortKey="club" activeKey={sortKey} direction={direction} onSort={onSort} align="left" />
          <SortHeader label="Pos" sortKey="position" activeKey={sortKey} direction={direction} onSort={onSort} align="center" className="w-14" />
          <SortHeader label="Apps" sortKey="apps" activeKey={sortKey} direction={direction} onSort={onSort} className="w-12" />
          <SortHeader label="Starts" sortKey="starts" activeKey={sortKey} direction={direction} onSort={onSort} className="w-14" />
          <SortHeader label="Mins" sortKey="minutes" activeKey={sortKey} direction={direction} onSort={onSort} className="w-14" />
          <SortHeader label="Gls" sortKey="goals" activeKey={sortKey} direction={direction} onSort={onSort} className="w-11" />
          <SortHeader label="Ast" sortKey="assists" activeKey={sortKey} direction={direction} onSort={onSort} className="w-11" />
          <SortHeader label="G+A" sortKey="goalContributions" activeKey={sortKey} direction={direction} onSort={onSort} className="w-11" />
          <SortHeader label="Avg" sortKey="rating" activeKey={sortKey} direction={direction} onSort={onSort} className="w-14" />
          <SortHeader label="CS" sortKey="cleanSheets" activeKey={sortKey} direction={direction} onSort={onSort} className="w-10" />
          <SortHeader label="YC" sortKey="yellow" activeKey={sortKey} direction={direction} onSort={onSort} className="w-10" />
          <SortHeader label="RC" sortKey="red" activeKey={sortKey} direction={direction} onSort={onSort} className="w-10" />
        </tr>
      </thead>
      <tbody>
        {rows.map((row) => (
          <tr key={row.playerId} className="h-[31px] border-b border-line-soft/60 hover:bg-ink-800/50">
            <td className="max-w-[190px] px-2.5">
              <EntityLink
                kind="player"
                id={row.playerId}
                label={row.playerName}
                onNavigate={onNavigate}
                className="block truncate text-paper"
              />
            </td>
            <td className="max-w-[160px] px-2">
              <EntityLink
                kind="club"
                id={row.clubId}
                label={row.clubName}
                onNavigate={onNavigate}
                className="block truncate text-muted"
              />
            </td>
            <td className="px-2 text-center">
              <PositionBadge code={row.position} group={row.positionGroup} />
            </td>
            <td className="px-2 text-right tabnum text-muted">{row.apps}</td>
            <td className="px-2 text-right tabnum text-muted">{row.starts}</td>
            <td className="px-2 text-right tabnum text-muted">{row.minutes}</td>
            <td className="px-2 text-right tabnum font-semibold text-paper">{row.goals}</td>
            <td className="px-2 text-right tabnum text-paper">{row.assists}</td>
            <td className="px-2 text-right tabnum text-emerald-300">{row.goalContributions}</td>
            <td className={cn("px-2 text-right tabnum font-semibold", ratingClass(row.averageRating ?? 0))}>
              {(row.averageRating ?? 0) > 0 ? (row.averageRating ?? 0).toFixed(2) : "—"}
            </td>
            <td className="px-2 text-right tabnum text-muted">
              {row.positionGroup === "GK" ? row.cleanSheets : "—"}
            </td>
            <td className={cn("px-2 text-right tabnum", row.yellowCards > 0 ? "text-amber-300" : "text-faint")}>
              {row.yellowCards}
            </td>
            <td className={cn("px-2 text-right tabnum", row.redCards > 0 ? "text-red-300" : "text-faint")}>
              {row.redCards}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function LeagueTacticalLandscapeCard({
  landscape,
  loading,
  error,
}: {
  landscape: LeagueTacticalLandscape | null;
  loading: boolean;
  error: string | null;
}) {
  if (loading && !landscape) {
    return (
      <div className="rounded-md border border-line bg-ink-950/40 px-3 py-2 text-[12px] text-faint">
        Loading tactical landscape…
      </div>
    );
  }
  if (error || !landscape) {
    return error ? (
      <div className="rounded-md border border-red-400/30 bg-red-400/5 px-3 py-2 text-[12px] text-red-300">
        {error}
      </div>
    ) : null;
  }
  const shown = landscape.presets;
  const shifts = landscape.recentShifts;
  return (
    <div className="rounded-md border border-line bg-ink-950/40 px-3 py-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <p className="text-[12px] font-semibold uppercase tracking-[0.14em] text-faint">
            League Tactical Landscape
          </p>
          <p className="mt-0.5 text-[12px] text-muted">
            {landscape.seasonLabel} · {landscape.totalClubs} clubs ·{" "}
            {shifts.length > 0
              ? `${shifts.length} summer shift${shifts.length === 1 ? "" : "s"}`
              : "No summer shifts"}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          {shown.map((row) => (
            <span
              key={row.preset}
              className="inline-flex items-center gap-1 rounded-full border border-line bg-ink-900 px-2 py-0.5 text-[12px] text-muted"
            >
              <span className="font-semibold text-paper">{row.label}</span>
              <span className="tabnum text-faint">
                {row.count} ({(row.percent ?? 0).toFixed(0)}%)
              </span>
            </span>
          ))}
        </div>
      </div>
      {shifts.length > 0 ? (
        <div className="mt-1.5 flex flex-wrap gap-x-3 gap-y-1 text-[12px] text-muted">
          {shifts.map((shift) => (
            <span key={`${shift.clubId}-${shift.season}`} className="inline-flex items-center gap-1">
              <span className="font-semibold text-paper">{shift.clubName}</span>
              <span className="text-faint">
                {shift.fromLabel} → {shift.toLabel}
              </span>
              <span className="text-sky-300/90">{shift.kindLabel}</span>
            </span>
          ))}
        </div>
      ) : null}
    </div>
  );
}

function ClubStatsTable({
  rows,
  loading,
  error,
  sortKey,
  direction,
  onSort,
  onNavigate,
}: {
  rows: LeagueClubStatRow[];
  loading: boolean;
  error: string | null;
  sortKey: ClubSortKey;
  direction: SortDirection;
  onSort: (key: ClubSortKey) => void;
  onNavigate: Navigate;
}) {
  if (error) return <div className="p-3"><ErrorBlock message={error} /></div>;
  if (loading) return <LoadingBlock label="Loading club stats" />;
  if (rows.length === 0) {
    return <EmptyState title="No club stats yet" body="Club match totals appear after the first matchday." />;
  }
  return (
    <table className="w-full min-w-[980px] border-collapse whitespace-nowrap text-left text-[13px]">
      <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
        <tr>
          <SortHeader label="Club" sortKey="club" activeKey={sortKey} direction={direction} onSort={onSort} align="left" className="px-3" />
          <SortHeader label="P" sortKey="played" activeKey={sortKey} direction={direction} onSort={onSort} className="w-12" />
          <SortHeader label="Poss %" sortKey="possession" activeKey={sortKey} direction={direction} onSort={onSort} className="w-20" />
          <SortHeader label="Shots/G" sortKey="shots" activeKey={sortKey} direction={direction} onSort={onSort} className="w-20" />
          <SortHeader label="GF" sortKey="goalsFor" activeKey={sortKey} direction={direction} onSort={onSort} className="w-12" />
          <SortHeader label="GA" sortKey="goalsAgainst" activeKey={sortKey} direction={direction} onSort={onSort} className="w-12" />
          <SortHeader label="CS" sortKey="cleanSheets" activeKey={sortKey} direction={direction} onSort={onSort} className="w-12" />
          <SortHeader label="Avg Att (Fill)" sortKey="attendance" activeKey={sortKey} direction={direction} onSort={onSort} className="w-36" />
          <SortHeader label="Cards" sortKey="cards" activeKey={sortKey} direction={direction} onSort={onSort} className="w-20" />
          <SortHeader label="Identity %" sortKey="identity" activeKey={sortKey} direction={direction} onSort={onSort} className="w-24" />
        </tr>
      </thead>
      <tbody>
        {rows.map((row) => (
          <tr key={row.clubId} className="h-[31px] border-b border-line-soft/60 hover:bg-ink-800/50">
            <td className="max-w-[200px] px-3">
              <span className="mr-2 inline-block w-8 text-[12px] tabnum text-faint">{row.shortName}</span>
              <EntityLink
                kind="club"
                id={row.clubId}
                label={row.clubName}
                onNavigate={onNavigate}
                className="text-paper"
              />
            </td>
            <td className="px-2 text-right tabnum text-muted">{row.played}</td>
            <td className="px-2 text-right tabnum text-paper">{(row.averagePossession ?? 0).toFixed(1)}%</td>
            <td className="px-2 text-right tabnum text-muted">{(row.shotsPerGame ?? 0).toFixed(1)}</td>
            <td className="px-2 text-right tabnum text-emerald-300">{row.goalsFor}</td>
            <td className="px-2 text-right tabnum text-red-300">{row.goalsAgainst}</td>
            <td className="px-2 text-right tabnum text-muted">{row.cleanSheets}</td>
            <td className="px-3 text-right tabnum text-muted">
              {Math.round(row.averageAttendance ?? 0).toLocaleString("en-GB")} (
              {(row.capacityFillPercent ?? 0).toFixed(0)}%)
            </td>
            <td className="px-2 text-right tabnum text-[12px]">
              <span className="text-amber-300">{row.yellowCards}</span>
              <span className="text-faint"> / </span>
              <span className="text-red-300">{row.redCards}</span>
            </td>
            <td className={cn("px-3 text-right tabnum font-semibold", alignmentTone(row.identityAlignment ?? 0))}>
              {(row.identityAlignment ?? 0).toFixed(1)}%
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
