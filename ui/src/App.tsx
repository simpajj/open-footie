import { useCallback, useEffect, useState } from "react";

import { commands } from "./bindings";
import {
  Crest,
  ErrorBlock,
  Kbd,
  LoadingBlock,
  Panel,
} from "./components/ui";
import { formatMoney } from "./lib/format";
import { useRouteHistory } from "./lib/history";
import type {
  AdvanceReport,
  AppStatus,
  Club,
  Fixture,
  InboxItem,
  LeagueSummary,
  LeagueTable,
  PlayerSummary,
  Squad,
  Tactics,
} from "./lib/models";
import { loadShortlist, saveShortlist } from "./lib/preferences";
import { ClubScreen } from "./screens/ClubScreen";
import { FinancesScreen } from "./screens/FinancesScreen";
import { FixturesScreen } from "./screens/FixturesScreen";
import { InboxScreen } from "./screens/InboxScreen";
import { LeagueScreen } from "./screens/LeagueScreen";
import { LiveMatchScreen } from "./screens/LiveMatchScreen";
import { MatchScreen } from "./screens/MatchScreen";
import { MenuScreen } from "./screens/MenuScreen";
import { NewGameScreen } from "./screens/NewGameScreen";
import { PlayerScreen } from "./screens/PlayerScreen";
import { SearchScreen } from "./screens/SearchScreen";
import { SquadScreen } from "./screens/SquadScreen";
import { TacticsScreen } from "./screens/TacticsScreen";

const TAURI_AVAILABLE =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const STOP_LABELS: Record<NonNullable<AdvanceReport["stop"]>, string> = {
  user_match: "MATCHDAY",
  injury_to_starter: "INJURY",
  transfer_offer: "TRANSFER OFFER",
  month_end: "MONTH END",
  season_end: "SEASON END",
};

const PHASE_LABELS: Record<AppStatus["engine"]["phase"], string> = {
  pre_season: "Pre-season",
  league: "League",
  off_season: "Off-season",
};

type TacticsChange = {
  formation: string;
  mentality: string;
  passing: string;
  pressing: string;
  lineup: number[] | null;
};

export default function App() {
  const { route, push, back, forward, canBack, canForward } = useRouteHistory({
    kind: "squad",
  });

  const [status, setStatus] = useState<AppStatus | null>(null);
  const [squad, setSquad] = useState<Squad | null>(null);
  const [tactics, setTactics] = useState<Tactics | null>(null);
  const [inbox, setInbox] = useState<InboxItem[]>([]);
  const [leagues, setLeagues] = useState<LeagueSummary[]>([]);
  const [table, setTable] = useState<LeagueTable | null>(null);
  const [fixtures, setFixtures] = useState<Fixture[]>([]);
  const [club, setClub] = useState<Club | null>(null);
  const [allPlayers, setAllPlayers] = useState<PlayerSummary[] | null>(null);
  const [searchLoading, setSearchLoading] = useState(false);
  const [searchError, setSearchError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [advancing, setAdvancing] = useState(false);
  const [lastReport, setLastReport] = useState<AdvanceReport | null>(null);
  const [togglingPlayerId, setTogglingPlayerId] = useState<number | null>(null);
  const [tacticsSaving, setTacticsSaving] = useState(false);
  const [shortlist, setShortlist] = useState<Set<number>>(loadShortlist);

  const loadGame = useCallback(async () => {
    if (!TAURI_AVAILABLE) {
      setError(
        "Desktop bridge not detected. Launch the app with `cargo tauri dev` instead of opening the Vite URL directly.",
      );
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const nextStatus = await commands.getAppStatus();
      setStatus(nextStatus);
      const [nextSquad, nextTactics, nextInbox, nextLeagues, nextClub] = await Promise.all([
        commands.getSquad(),
        commands.getTactics(),
        commands.getInbox(80),
        commands.getLeagues(),
        commands.getClub(nextStatus.engine.clubId),
      ]);
      setSquad(nextSquad);
      setTactics(nextTactics);
      setInbox(nextInbox);
      setLeagues(nextLeagues);
      setClub(nextClub);
      const leagueId =
        nextLeagues.find((entry) => entry.isUserLeague)?.id ?? nextStatus.engine.leagueId;
      const [nextTable, nextFixtures] = await Promise.all([
        commands.getLeagueTable(leagueId),
        commands.getFixtures(leagueId),
      ]);
      setTable(nextTable);
      setFixtures(nextFixtures);
      setAllPlayers(null);
      setSearchError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  const refreshGame = useCallback(async () => {
    const nextStatus = await commands.getAppStatus();
    setStatus(nextStatus);
    const [nextSquad, nextTactics, nextInbox, nextTable, nextFixtures, nextClub, nextLeagues] =
      await Promise.all([
        commands.getSquad(),
        commands.getTactics(),
        commands.getInbox(80),
        commands.getLeagueTable(nextStatus.engine.leagueId),
        commands.getFixtures(nextStatus.engine.leagueId),
        commands.getClub(nextStatus.engine.clubId),
        commands.getLeagues(),
      ]);
    setSquad(nextSquad);
    setTactics(nextTactics);
    setInbox(nextInbox);
    setTable(nextTable);
    setFixtures(nextFixtures);
    setClub(nextClub);
    setLeagues(nextLeagues);
    setAllPlayers(null);
    setSearchError(null);
  }, []);

  useEffect(() => {
    void loadGame();
  }, [loadGame]);

  const loadSearch = useCallback(async () => {
    if (!TAURI_AVAILABLE) return;
    setSearchLoading(true);
    setSearchError(null);
    try {
      setAllPlayers(await commands.getAllPlayers());
    } catch (cause) {
      setSearchError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSearchLoading(false);
    }
  }, []);

  useEffect(() => {
    if (
      route.kind === "search" &&
      allPlayers === null &&
      !searchLoading &&
      searchError === null
    ) {
      void loadSearch();
    }
  }, [route.kind, allPlayers, searchLoading, searchError, loadSearch]);

  const advance = useCallback(async () => {
    if (advancing || loading || !status) return;
    setAdvancing(true);
    setError(null);
    try {
      const report = await commands.advanceToMatchday();
      setLastReport(report);
      await refreshGame();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setAdvancing(false);
    }
  }, [advancing, loading, status, refreshGame]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      const typing =
        target instanceof HTMLInputElement ||
        target instanceof HTMLTextAreaElement ||
        target instanceof HTMLSelectElement ||
        target?.isContentEditable === true;

      if (event.altKey && event.key === "ArrowLeft") {
        event.preventDefault();
        back();
        return;
      }
      if (event.altKey && event.key === "ArrowRight") {
        event.preventDefault();
        forward();
        return;
      }
      // The live screen owns Space for pause/play.
      if (event.code === "Space" && !event.repeat && !typing && route.kind !== "live") {
        event.preventDefault();
        void advance();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [back, forward, advance, route.kind]);

  const toggleShortlist = (playerId: number) => {
    setShortlist((current) => {
      const next = new Set(current);
      if (next.has(playerId)) next.delete(playerId);
      else next.add(playerId);
      saveShortlist(next);
      return next;
    });
  };

  const markRead = (itemId: number) => {
    setInbox((current) =>
      current.map((item) => (item.id === itemId ? { ...item, read: true } : item)),
    );
    void commands
      .markInboxRead(itemId)
      .then(() => commands.getAppStatus())
      .then(setStatus)
      .catch((cause: unknown) => setError(cause instanceof Error ? cause.message : String(cause)));
  };

  const markAllRead = () => {
    setInbox((current) => current.map((item) => ({ ...item, read: true })));
    void commands
      .markAllInboxRead()
      .then(() => commands.getAppStatus())
      .then(setStatus)
      .catch((cause: unknown) => setError(cause instanceof Error ? cause.message : String(cause)));
  };

  const toggleStarter = async (playerId: number) => {
    setTogglingPlayerId(playerId);
    try {
      const nextTactics = await commands.toggleStarter(playerId);
      setTactics(nextTactics);
      setSquad(await commands.getSquad());
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setTogglingPlayerId(null);
    }
  };

  const setTacticsAndRefresh = async (change: TacticsChange) => {
    setTacticsSaving(true);
    try {
      const nextTactics = await commands.setTactics(change);
      setTactics(nextTactics);
      setSquad(await commands.getSquad());
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setTacticsSaving(false);
    }
  };

  const autoPick = async () => {
    setTacticsSaving(true);
    try {
      const nextTactics = await commands.autoPickLineup();
      setTactics(nextTactics);
      setSquad(await commands.getSquad());
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setTacticsSaving(false);
    }
  };

  const unread = inbox.filter((item) => !item.read).length;
  const engine = status?.engine;
  const editorEnabled = engine?.editorEnabled ?? false;
  const activeKind =
    route.kind === "player"
      ? "squad"
      : route.kind === "match" || route.kind === "live"
        ? "fixtures"
        : route.kind;
  const inLiveMatch = route.kind === "live";

  const navItems = [
    { kind: "inbox" as const, label: "Inbox", code: "IN", badge: unread },
    { kind: "squad" as const, label: "Squad", code: "SQ", badge: 0 },
    { kind: "tactics" as const, label: "Tactics", code: "TC", badge: 0 },
    { kind: "league" as const, label: "League Table", code: "LT", badge: 0 },
    { kind: "fixtures" as const, label: "Fixtures", code: "FX", badge: 0 },
    {
      kind: "search" as const,
      label: "Transfers / Search",
      code: "TR",
      badge: shortlist.size,
    },
    { kind: "finances" as const, label: "Club Finances", code: "CF", badge: 0 },
    { kind: "menu" as const, label: "Game Menu", code: "GM", badge: 0 },
  ];

  const content = (() => {
    if (!TAURI_AVAILABLE) {
      return (
        <Panel title="DESKTOP BRIDGE" className="h-full">
          <div className="p-4">
            <ErrorBlock message={error ?? "Desktop bridge not detected."} />
            <p className="mt-3 text-[11px] leading-relaxed text-faint">
              Run the Tauri shell from the repository root: <code>cargo tauri dev</code>. The
              Vite URL alone cannot reach the Rust simulation or SQLite save.
            </p>
          </div>
        </Panel>
      );
    }

    if (loading && !status) {
      return (
        <Panel title="OPENFOOTIE" className="h-full">
          <LoadingBlock label="STARTING CAREER" />
        </Panel>
      );
    }

    if (!status) {
      return (
        <Panel title="STARTUP ERROR" className="h-full">
          <div className="p-4">
            <ErrorBlock message={error ?? "The simulation did not start."} />
            <button
              type="button"
              onClick={() => void loadGame()}
              className="mt-3 h-7 border border-mint/40 bg-mint/10 px-3 text-[10px] tracking-[0.12em] text-mint hover:bg-mint/20"
            >
              RETRY
            </button>
          </div>
        </Panel>
      );
    }

    switch (route.kind) {
      case "inbox":
        return (
          <InboxScreen
            inbox={inbox}
            loading={loading}
            unread={unread}
            onNavigate={push}
            onMarkRead={markRead}
            onMarkAllRead={markAllRead}
          />
        );
      case "squad":
        return (
          <SquadScreen
            squad={squad}
            tactics={tactics}
            loading={loading}
            togglingPlayerId={togglingPlayerId}
            onNavigate={push}
            onToggleStarter={(playerId) => void toggleStarter(playerId)}
          />
        );
      case "tactics":
        return (
          <TacticsScreen
            squad={squad}
            tactics={tactics}
            saving={tacticsSaving}
            onSetTactics={(change) => void setTacticsAndRefresh(change)}
            onAutoPick={() => void autoPick()}
            onNavigate={push}
          />
        );
      case "league":
        return (
          <LeagueScreen
            leagues={leagues}
            initialTable={table}
            initialFixtures={fixtures}
            userLeagueId={status.engine.leagueId}
            userClubId={status.engine.clubId}
            editorEnabled={editorEnabled}
            onNavigate={push}
            onLeagueUpdated={() => {
              void refreshGame().catch((cause: unknown) =>
                setError(cause instanceof Error ? cause.message : String(cause)),
              );
            }}
          />
        );
      case "fixtures":
        return (
          <FixturesScreen
            leagues={leagues}
            initialFixtures={fixtures}
            userLeagueId={status.engine.leagueId}
            userClubId={status.engine.clubId}
            onNavigate={push}
          />
        );
      case "search":
        return (
          <SearchScreen
            players={allPlayers}
            loading={searchLoading}
            error={searchError}
            shortlist={shortlist}
            onToggleShortlist={toggleShortlist}
            onNavigate={push}
            onRetry={() => void loadSearch()}
            userClubId={status.engine.clubId}
            onChanged={() => {
              void loadSearch();
              void refreshGame();
            }}
          />
        );
      case "finances":
        return <FinancesScreen club={club} loading={loading} onNavigate={push} />;
      case "menu":
        return (
          <MenuScreen
            status={status}
            editorEnabled={editorEnabled}
            onNavigate={push}
            onRefresh={refreshGame}
          />
        );
      case "new_game":
        return (
          <NewGameScreen
            onStarted={loadGame}
            onNavigate={push}
            defaultClubId={status.engine.clubId}
          />
        );
      case "player":
        return (
          <PlayerScreen
            playerId={route.playerId}
            editorEnabled={editorEnabled}
            shortlist={shortlist}
            onToggleShortlist={toggleShortlist}
            onNavigate={push}
            onPlayerUpdated={() => {
              void refreshGame().catch((cause: unknown) =>
                setError(cause instanceof Error ? cause.message : String(cause)),
              );
            }}
          />
        );
      case "club":
        return (
          <ClubScreen
            clubId={route.clubId}
            editorEnabled={editorEnabled}
            onNavigate={push}
            onClubUpdated={() => {
              void refreshGame().catch((cause: unknown) =>
                setError(cause instanceof Error ? cause.message : String(cause)),
              );
            }}
          />
        );
      case "match":
        return <MatchScreen fixtureId={route.fixtureId} onNavigate={push} />;
      case "live":
        return (
          <LiveMatchScreen
            fixtureId={route.fixtureId}
            onNavigate={push}
            onFinished={() => {
              setLastReport(null);
              void refreshGame().catch((cause: unknown) =>
                setError(cause instanceof Error ? cause.message : String(cause)),
              );
            }}
          />
        );
      default:
        return null;
    }
  })();

  return (
    <div className="flex h-dvh flex-col overflow-hidden bg-ink-950 text-paper">
      <header className="flex h-[58px] shrink-0 items-center gap-3 border-b border-line bg-ink-900 px-3">
        <div className="flex min-w-0 shrink items-center gap-2.5">
          <Crest
            primary={club?.primaryColor ?? "#78f2ad"}
            secondary={club?.secondaryColor ?? "#0c120e"}
            size={30}
            label={engine?.clubName}
          />
          <div className="min-w-0">
            <p className="truncate text-[12px] font-semibold tracking-[0.02em] text-paper">
              {engine?.clubName ?? "OPENFOOTIE"}
            </p>
            <p className="truncate text-[9px] tracking-[0.08em] text-faint">
              {engine?.managerName ?? "A. NEWMAN"} · {engine?.leagueName ?? "NO LEAGUE"}
            </p>
          </div>
        </div>

        <div className="hidden h-8 w-px bg-line sm:block" />

        <div className="hidden min-w-0 items-center gap-5 sm:flex">
          <div>
            <p className="text-[8px] tracking-[0.16em] text-faint">DATE</p>
            <p className="mt-0.5 whitespace-nowrap text-[12px] font-semibold tabnum text-mint">
              {engine?.date ?? "—"}
            </p>
          </div>
          <div>
            <p className="text-[8px] tracking-[0.16em] text-faint">SEASON</p>
            <p className="mt-0.5 whitespace-nowrap text-[11px] tabnum text-muted">
              {engine?.season ?? "—"}
              <span className="ml-2 border border-line bg-ink-850 px-1.5 py-0.5 text-[8px] uppercase tracking-[0.1em] text-faint">
                {engine ? PHASE_LABELS[engine.phase] : "—"}
              </span>
            </p>
          </div>
          <div className="hidden lg:block">
            <p className="text-[8px] tracking-[0.16em] text-faint">POSITION</p>
            <p className="mt-0.5 text-[11px] tabnum text-muted">
              {engine?.leaguePosition ?? "—"}{" "}
              <span className="text-faint">· {engine?.unreadInbox ?? 0} unread</span>
            </p>
          </div>
        </div>

        <div className="ml-auto flex shrink-0 items-center gap-2">
          <div className="hidden text-right md:block">
            <p className="text-[8px] tracking-[0.16em] text-faint">BALANCE</p>
            <p className="mt-0.5 text-[12px] font-semibold tabnum text-gold">
              {formatMoney(club?.balance ?? squad?.balance ?? 0)}
            </p>
          </div>
          <div className="flex items-center">
            <button
              type="button"
              onClick={back}
              disabled={!canBack}
              title="Back (Alt+Left)"
              className="flex h-8 w-8 items-center justify-center border border-line bg-ink-850 text-[13px] text-muted hover:border-mint/40 hover:text-mint disabled:opacity-30"
            >
              ←
            </button>
            <button
              type="button"
              onClick={forward}
              disabled={!canForward}
              title="Forward (Alt+Right)"
              className="-ml-px flex h-8 w-8 items-center justify-center border border-line bg-ink-850 text-[13px] text-muted hover:border-mint/40 hover:text-mint disabled:opacity-30"
            >
              →
            </button>
          </div>
          <button
            type="button"
            onClick={() => void advance()}
            disabled={advancing || loading || !status || inLiveMatch}
            className="group flex h-9 min-w-[132px] items-center justify-center gap-3 border border-mint/55 bg-mint/15 px-3 text-[11px] font-bold tracking-[0.16em] text-mint hover:bg-mint/25 disabled:opacity-50"
          >
            {inLiveMatch ? "MATCHDAY LIVE" : advancing ? "SIMULATING…" : "CONTINUE"}
            <span className="border border-mint/30 px-1.5 py-0.5 text-[8px] tracking-[0.08em] text-mint/70 group-hover:border-mint/60">
              SPACE
            </span>
          </button>
        </div>
      </header>

      {lastReport ? (
        <div className="flex shrink-0 flex-wrap items-center gap-x-4 gap-y-1 border-b border-mint/25 bg-mint/[0.055] px-3 py-1.5 text-[10px]">
          <span className="inline-flex h-[18px] items-center border border-mint/40 bg-mint/10 px-1.5 text-[8px] font-semibold tracking-[0.12em] text-mint">
            {lastReport.stop ? STOP_LABELS[lastReport.stop] : "CONTINUE"}
          </span>
          <span className="tabnum text-muted">
            {lastReport.fromDate} → {lastReport.toDate}
          </span>
          <span className="tabnum text-faint">
            {lastReport.daysAdvanced} days · {lastReport.matchesPlayed} matches ·{" "}
            {lastReport.goalsScored} goals
          </span>
          {lastReport.userMatch ? (
            <button
              type="button"
              onClick={() =>
                push({ kind: "match", fixtureId: lastReport.userMatch?.fixtureId ?? 0 })
              }
              className="entity-link text-[10px]"
            >
              {lastReport.userMatch.scoreline} · open report
            </button>
          ) : null}
          {lastReport.pendingMatch ? (
            <div className="flex items-center gap-2">
              <span className="text-[10px] text-paper">
                {lastReport.pendingMatch.homeName} v {lastReport.pendingMatch.awayName}
              </span>
              <button
                type="button"
                onClick={() => {
                  if (lastReport.pendingMatch) {
                    push({ kind: "live", fixtureId: lastReport.pendingMatch.fixtureId });
                  }
                }}
                className="h-6 border border-mint/50 bg-mint/15 px-2 text-[9px] font-semibold tracking-[0.1em] text-mint hover:bg-mint/25"
              >
                PLAY MATCH
              </button>
            </div>
          ) : null}
          {lastReport.newInbox.length > 0 ? (
            <button
              type="button"
              onClick={() => push({ kind: "inbox" })}
              className="text-[10px] text-mint/80 underline underline-offset-2 hover:text-mint"
            >
              {lastReport.newInbox.length} new inbox{" "}
              {lastReport.newInbox.length === 1 ? "story" : "stories"}
            </button>
          ) : null}
          <button
            type="button"
            onClick={() => setLastReport(null)}
            className="ml-auto text-[13px] leading-none text-faint hover:text-paper"
            title="Dismiss"
          >
            ×
          </button>
        </div>
      ) : null}

      {error && status ? (
        <div className="shrink-0 border-b border-danger/30 bg-danger/[0.06] px-3 py-1 text-[10px] text-danger">
          {error}
        </div>
      ) : null}

      <div className="flex min-h-0 flex-1">
        <aside className="hidden w-[188px] shrink-0 flex-col border-r border-line bg-ink-925 md:flex">
          <div className="border-b border-line px-3 py-2.5">
            <p className="text-[8px] tracking-[0.22em] text-faint">MANAGER</p>
            <p className="mt-1 truncate text-[11px] font-semibold text-paper">
              {engine?.managerName ?? "A. NEWMAN"}
            </p>
            <p className="truncate text-[9px] text-faint">
              {engine?.clubName ?? "Unattached"}
            </p>
          </div>

          <nav className="flex flex-col gap-0.5 p-1.5" aria-label="Sections">
            {navItems.map((item) => {
              const active = activeKind === item.kind;
              return (
                <button
                  key={item.kind}
                  type="button"
                  onClick={() => push({ kind: item.kind })}
                  className={`flex h-[30px] items-center gap-2 border px-2 text-left text-[11px] ${
                    active
                      ? "border-mint/35 bg-mint/10 text-mint"
                      : "border-transparent text-muted hover:border-line hover:bg-ink-900 hover:text-paper"
                  }`}
                >
                  <span className={`w-5 shrink-0 text-[8px] tracking-[0.06em] ${active ? "text-mint/60" : "text-faint"}`}>
                    {item.code}
                  </span>
                  <span className="min-w-0 flex-1 truncate">{item.label}</span>
                  {item.badge > 0 ? (
                    <span
                      className={`inline-flex h-[16px] min-w-[16px] items-center justify-center border px-1 text-[8px] font-semibold tabnum ${
                        active
                          ? "border-mint/40 bg-mint/15 text-mint"
                          : "border-line bg-ink-800 text-muted"
                      }`}
                    >
                      {item.badge}
                    </span>
                  ) : null}
                </button>
              );
            })}
          </nav>

          {editorEnabled ? (
            <div className="mx-1.5 mt-1 border-t border-line-soft pt-2">
              <div className="flex w-full items-center gap-2 border border-gold/45 bg-gold/10 px-2 py-1.5 text-[10px] text-gold">
                <span className="flex h-[14px] w-[26px] items-center justify-end border border-gold/50 bg-gold/20 px-0.5">
                  <span className="h-2 w-2 bg-gold" />
                </span>
                <span className="flex-1">EDITOR</span>
                <span className="text-[8px] tracking-[0.1em]">ON</span>
              </div>
              <p className="mt-1 px-1 text-[8px] leading-relaxed text-faint">
                Pencil icons open God Mode. CA/PA, hidden numbers, clubs, and leagues are editable.
              </p>
            </div>
          ) : null}

          <div className="mt-auto border-t border-line px-3 py-2 text-[9px]">
            <div className="flex items-center justify-between">
              <span className="text-faint">DATABASE</span>
              <span className={status?.database.upToDate ? "text-mint" : "text-warn"}>
                {status?.database.upToDate ? "OK" : "—"}
              </span>
            </div>
            <div className="mt-1 flex items-center justify-between">
              <span className="text-faint">SCHEMA</span>
              <span className="tabnum text-muted">v{status?.database.schemaVersion ?? "—"}</span>
            </div>
            <div className="mt-1 flex items-center justify-between">
              <span className="text-faint">SHORTLIST</span>
              <span className="tabnum text-gold">{shortlist.size}</span>
            </div>
            <p className="mt-2 border-t border-line-soft pt-1.5 text-[8px] leading-relaxed tracking-[0.1em] text-faint">
              SIM-CORE ⟂ DB ⟂ UI
              <br />
              TYPED IPC · SQLITE · RUST
            </p>
          </div>
        </aside>

        <main className="min-h-0 min-w-0 flex-1 overflow-hidden p-2 lg:p-3">{content}</main>
      </div>

      <footer className="flex h-6 shrink-0 items-center justify-between border-t border-line bg-ink-950 px-2.5 text-[9px] text-faint">
        <div className="flex items-center gap-3">
          <span className="flex items-center gap-1">
            <Kbd>SPACE</Kbd> continue
          </span>
          <span className="hidden items-center gap-1 sm:flex">
            <Kbd>ALT</Kbd>+<Kbd>←</Kbd>/<Kbd>→</Kbd> history
          </span>
          <span className="hidden items-center gap-1 lg:flex">
            <Kbd>CLICK</Kbd> names to follow links
          </span>
        </div>
        <div className="flex items-center gap-3">
          <span className="hidden text-faint sm:inline">
            {engine ? `${engine.players.toLocaleString("en-GB")} players · ${engine.clubs} clubs` : "—"}
          </span>
          <span className="text-faint">v{status?.appVersion ?? "0.1.0"}</span>
        </div>
      </footer>
    </div>
  );
}
