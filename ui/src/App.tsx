import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { commands, events } from "./bindings";
import { ClubBadge } from "./components/ClubBadge";
import { CommandPalette } from "./components/CommandPalette";
import { HoverCardContext } from "./components/EntityHoverCard";
import { JobOfferBanner } from "./components/JobOfferBanner";
import { SeasonWrappedModal } from "./components/SeasonWrappedModal";
import { SimProgressOverlay } from "./components/SimProgressOverlay";
import {
  AlertIcon,
  ArrowLeftIcon,
  ArrowRightIcon,
  CalendarIcon,
  ChevronDownIcon,
  CloseIcon,
  InboxIcon,
  MenuIcon,
  PlayIcon,
  SearchIcon,
  SquadIcon,
  TableIcon,
  TransferIcon,
  WalletIcon,
} from "./components/icons";
import { ErrorBlock, LoadingBlock, Panel } from "./components/ui";
import { cn, daysBetween, formatMoney, ordinal } from "./lib/format";
import { useRouteHistory, type Route } from "./lib/history";
import type {
  AdvanceReport,
  AppStatus,
  CasinoRunView,
  Club,
  Fixture,
  InboxItem,
  JobOffer,
  LeagueSummary,
  LiveMatch,
  LeagueTable,
  PlayerSummary,
  SaveSummary,
  SeasonWrapped,
  SimProgress,
  Squad,
  Tactics,
  TransferMarket,
} from "./lib/models";
import {
  loadAlertDismissals,
  loadShortlist,
  saveAlertDismissals,
  saveShortlist,
} from "./lib/preferences";
import { cacheCasinoRunView } from "./lib/casinoStore";
import { CasinoHubScreen } from "./screens/CasinoHubScreen";
import { CasinoLiveScreen } from "./screens/CasinoLiveScreen";
import { CasinoPostMatchScreen } from "./screens/CasinoPostMatchScreen";
import { CasinoPreMatchScreen } from "./screens/CasinoPreMatchScreen";
import { ClubOperationsScreen } from "./screens/ClubOperationsScreen";
import { ClubScreen } from "./screens/ClubScreen";
import { FixturesScreen } from "./screens/FixturesScreen";
import { InboxScreen } from "./screens/InboxScreen";
import { LeagueScreen } from "./screens/LeagueScreen";
import { LiveMatchScreen } from "./screens/LiveMatchScreen";
import { MatchScreen } from "./screens/MatchScreen";
import { MenuScreen } from "./screens/MenuScreen";
import { NewGameScreen } from "./screens/NewGameScreen";
import { PlayerScreen } from "./screens/PlayerScreen";
import { PreMatchScreen } from "./screens/PreMatchScreen";
import { SearchScreen } from "./screens/SearchScreen";
import { SquadScreen } from "./screens/SquadScreen";
import { StaffScreen } from "./screens/StaffScreen";
import { TitleScreen } from "./screens/TitleScreen";

const TAURI_AVAILABLE =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const STOP_LABELS: Record<NonNullable<AdvanceReport["stop"]>, string> = {
  user_match: "Matchday",
  injury_to_starter: "Injury",
  transfer_offer: "Transfer offer",
  transfer_deadline: "Deadline day",
  month_end: "Board review",
  season_end: "Season complete",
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
  marking: string;
  lineup: number[] | null;
};

type NavLink = {
  key: string;
  label: string;
  route: Route;
  active: boolean;
  children?: NavLink[];
};

function NavSubmenu({
  links,
  onNavigate,
}: {
  links: NavLink[];
  onNavigate: (route: Route) => void;
}) {
  return (
    <div className="ml-[26px] mt-0.5 flex flex-col gap-0.5 border-l border-line pl-2">
      {links.map((link) => (
        <button
          key={link.key}
          type="button"
          onClick={() => onNavigate(link.route)}
          className={cn(
            "flex h-[26px] w-full items-center rounded px-2 text-left text-[12px] transition-colors",
            link.active
              ? "bg-steel-400/[0.10] font-medium text-steel-200"
              : "text-muted hover:bg-ink-800 hover:text-paper",
          )}
        >
          <span className="truncate">{link.label}</span>
        </button>
      ))}
    </div>
  );
}

type ActiveMatch = {
  fixtureId: number;
  minute: number;
  homeScore: number;
  awayScore: number;
  paused: boolean;
  finished: boolean;
  committed: boolean;
};

function activeMatchFromLive(live: LiveMatch): ActiveMatch {
  return {
    fixtureId: live.fixtureId,
    minute: live.minute,
    homeScore: live.home.score,
    awayScore: live.away.score,
    paused: live.paused,
    finished: live.finished,
    committed: live.committed,
  };
}

function isTypingTarget(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLSelectElement ||
    (target instanceof HTMLElement && target.isContentEditable)
  );
}

export default function App() {
  const { route, push, replace, reset, back, forward, canBack, canForward } = useRouteHistory({
    kind: "title",
  });

  const [careerActive, setCareerActive] = useState(false);
  const [status, setStatus] = useState<AppStatus | null>(null);
  const [squad, setSquad] = useState<Squad | null>(null);
  const [tactics, setTactics] = useState<Tactics | null>(null);
  const [inbox, setInbox] = useState<InboxItem[]>([]);
  const [leagues, setLeagues] = useState<LeagueSummary[]>([]);
  const [table, setTable] = useState<LeagueTable | null>(null);
  const [fixtures, setFixtures] = useState<Fixture[]>([]);
  const [club, setClub] = useState<Club | null>(null);
  const [market, setMarket] = useState<TransferMarket | null>(null);
  const [allPlayers, setAllPlayers] = useState<PlayerSummary[] | null>(null);
  const [searchLoading, setSearchLoading] = useState(false);
  const [searchError, setSearchError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [advancing, setAdvancing] = useState(false);
  const [stopRequested, setStopRequested] = useState(false);
  const [progress, setProgress] = useState<SimProgress | null>(null);
  const [lastReport, setLastReport] = useState<AdvanceReport | null>(null);
  const [tacticsSaving, setTacticsSaving] = useState(false);
  const [shortlist, setShortlist] = useState<Set<number>>(loadShortlist);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [saves, setSaves] = useState<SaveSummary[]>([]);
  const [savesLoading, setSavesLoading] = useState(true);
  const [activeMatch, setActiveMatch] = useState<ActiveMatch | null>(null);
  const [seasonWrapped, setSeasonWrapped] = useState<SeasonWrapped | null>(null);
  const [jobOffers, setJobOffers] = useState<JobOffer[]>([]);
  const [jobOfferBusy, setJobOfferBusy] = useState<number | null>(null);
  const [expandedNav, setExpandedNav] = useState<Record<string, boolean>>({});
  const [dismissedAlerts, setDismissedAlerts] =
    useState<Record<string, string>>(loadAlertDismissals);

  const activeMatchRef = useRef<ActiveMatch | null>(null);
  const previousRouteKindRef = useRef(route.kind);

  const updateActiveMatch = useCallback((live: LiveMatch) => {
    const snapshot = activeMatchFromLive(live);
    if (snapshot.committed || snapshot.finished) {
      setActiveMatch(null);
      return;
    }
    setActiveMatch((current) => {
      if (
        current &&
        current.fixtureId === snapshot.fixtureId &&
        current.minute === snapshot.minute &&
        current.homeScore === snapshot.homeScore &&
        current.awayScore === snapshot.awayScore &&
        current.paused === snapshot.paused &&
        current.finished === snapshot.finished &&
        current.committed === snapshot.committed
      ) {
        return current;
      }
      return snapshot;
    });
  }, []);

  useEffect(() => {
    activeMatchRef.current = activeMatch;
  }, [activeMatch]);

  // Leaving a live match freezes the clock server-side and keeps the active
  // match indicator alive so Return to Match reopens the exact session.
  useEffect(() => {
    const wasLive = previousRouteKindRef.current === "live";
    previousRouteKindRef.current = route.kind;
    if (!wasLive || route.kind === "live") return;
    const current = activeMatchRef.current;
    if (!current || current.finished || current.committed || current.paused) return;
    void commands
      .pauseLiveMatch()
      .then((view) => updateActiveMatch(view))
      .catch(() => undefined);
  }, [route.kind, updateActiveMatch]);

  // A kicked-off fixture always returns to the live screen, never the pre-match
  // team sheet.
  useEffect(() => {
    if (
      route.kind === "pre_match" &&
      activeMatch &&
      activeMatch.fixtureId === route.fixtureId &&
      !activeMatch.finished &&
      !activeMatch.committed
    ) {
      push({ kind: "live", fixtureId: route.fixtureId });
    }
  }, [route, activeMatch, push]);

  const refreshGame = useCallback(async (): Promise<AppStatus> => {
    const nextStatus = await commands.getAppStatus();
    setStatus(nextStatus);
    const leagueId = nextStatus.engine.leagueId;
    const [
      nextSquad,
      nextTactics,
      nextInbox,
      nextTable,
      nextFixtures,
      nextClub,
      nextLeagues,
      nextMarket,
      nextJobOffers,
    ] = await Promise.all([
      commands.getSquad(),
      commands.getTactics(),
      commands.getInbox(80),
      commands.getLeagueTable(leagueId),
      commands.getFixtures(leagueId),
      commands.getClub(nextStatus.engine.clubId),
      commands.getLeagues(),
      commands.getTransferMarket().catch(() => null),
      commands.getJobOffers().catch(() => [] as JobOffer[]),
    ]);
    setSquad(nextSquad);
    setTactics(nextTactics);
    setInbox(nextInbox);
    setTable(nextTable);
    setFixtures(nextFixtures);
    setClub(nextClub);
    setLeagues(nextLeagues);
    setMarket(nextMarket);
    setJobOffers(nextJobOffers);
    setAllPlayers(null);
    setSearchError(null);
    return nextStatus;
  }, []);

  const loadSaves = useCallback(async () => {
    if (!TAURI_AVAILABLE) {
      setSavesLoading(false);
      return;
    }
    try {
      setSaves(await commands.listSaves());
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSavesLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadSaves();
  }, [loadSaves]);

  const deleteSave = useCallback(
    async (saveId: number) => {
      const result = await commands.deleteSave(saveId);
      await loadSaves();
      return result;
    },
    [loadSaves],
  );

  const backToTitle = useCallback(() => {
    setPaletteOpen(false);
    reset({ kind: "title" });
    void loadSaves();
  }, [loadSaves, reset]);

  const respondJobOffer = useCallback(
    async (offerId: number, accept: boolean) => {
      if (jobOfferBusy !== null) return;
      setJobOfferBusy(offerId);
      setError(null);
      try {
        const next = await commands.respondJobOffer(offerId, accept);
        if (accept) {
          await refreshGame();
          setLastReport(null);
          setActiveMatch(null);
          setSeasonWrapped(null);
          reset({ kind: "inbox" });
        }
        setJobOffers(next);
      } catch (cause) {
        setError(cause instanceof Error ? cause.message : String(cause));
      } finally {
        setJobOfferBusy(null);
      }
    },
    [jobOfferBusy, refreshGame, reset],
  );

  const loadCareer = useCallback(
    async (saveId: number) => {
      setLoading(true);
      setError(null);
      try {
        await commands.loadGame(saveId);
        const nextStatus = await refreshGame();
        setLastReport(null);
        setActiveMatch(null);
        setSeasonWrapped(null);
        setCareerActive(true);
        reset(nextStatus.engine.unreadInbox > 0 ? { kind: "inbox" } : { kind: "squad" });
      } catch (cause) {
        setError(cause instanceof Error ? cause.message : String(cause));
      } finally {
        setLoading(false);
      }
    },
    [refreshGame, reset],
  );

  const startCareer = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      await refreshGame();
      setLastReport(null);
      setActiveMatch(null);
      setSeasonWrapped(null);
      setCareerActive(true);
      reset({ kind: "inbox" });
      await loadSaves();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      throw cause;
    } finally {
      setLoading(false);
    }
  }, [refreshGame, loadSaves, reset]);

  const loadSearch = useCallback(async () => {
    if (!TAURI_AVAILABLE) return;
    setSearchLoading(true);
    setSearchError(null);
    try {
      setAllPlayers(await commands.searchPlayers({}));
    } catch (cause) {
      setSearchError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSearchLoading(false);
    }
  }, []);

  useEffect(() => {
    if (careerActive && route.kind === "search" && allPlayers === null && !searchLoading && searchError === null) {
      void loadSearch();
    }
  }, [careerActive, route.kind, allPlayers, searchLoading, searchError, loadSearch]);

  useEffect(() => {
    if (!TAURI_AVAILABLE) return;
    let unlisten: (() => void) | null = null;
    void events.simProgress
      .listen((event) => setProgress(event.payload))
      .then((off) => {
        unlisten = off;
      });
    return () => {
      unlisten?.();
    };
  }, []);

  const advance = useCallback(async () => {
    if (advancing || loading || !status) return;
    setAdvancing(true);
    setStopRequested(false);
    setError(null);
    setProgress({
      currentDate: status.engine.dateIso,
      daysElapsed: 0,
      stage: "Advancing calendar",
      matchesSimulated: 0,
    });
    try {
      const report = await commands.advanceToMatchday();
      setLastReport(report);
      await refreshGame();
      if (report.seasonWrapped) setSeasonWrapped(report.seasonWrapped);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      // A worker error can still leave the career a day or more ahead. Refresh
      // the shell so the header date never lies about the current state.
      void refreshGame().catch(() => undefined);
    } finally {
      setAdvancing(false);
      setStopRequested(false);
      setProgress(null);
    }
  }, [advancing, loading, status, refreshGame]);

  const stopAdvance = useCallback(() => {
    if (!advancing || stopRequested) return;
    setStopRequested(true);
    void commands.cancelAdvance().catch((cause: unknown) => {
      setStopRequested(false);
      setError(cause instanceof Error ? cause.message : String(cause));
    });
  }, [advancing, stopRequested]);

  const advanceDeadlineBeat = useCallback(async () => {
    try {
      const next = await commands.advanceDeadlineBeat();
      setMarket(next);
      setError(null);
      await refreshGame();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  }, [refreshGame]);

  const skipDeadlineDay = useCallback(async () => {
    try {
      const next = await commands.skipTransferDeadline();
      setMarket(next);
      setError(null);
      await refreshGame();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  }, [refreshGame]);

  const unread = inbox.filter((item) => !item.read).length;
  const engine = status?.engine;
  const editorEnabled = engine?.editorEnabled ?? false;
  const inLiveMatch = route.kind === "live";
  const inPreMatch = route.kind === "pre_match";

  const nextFixture = useMemo(() => engine?.nextFixture ?? null, [engine?.nextFixture]);

  const pendingFixture = useMemo(() => {
    if (!engine || !nextFixture) return null;
    return nextFixture.dateIso <= engine.dateIso ? nextFixture : null;
  }, [engine, nextFixture]);

  const urgent = Boolean(
    market &&
      (market.offers.length > 0 ||
        market.negotiations.some((negotiation) => negotiation.status === "countered")),
  );
  const deadline = market?.deadline ?? null;
  const deadlineActive = Boolean(deadline && !deadline.closed);
  const alertDate = engine?.dateIso ?? "";
  const actionableAlerts = engine?.actionableAlerts ?? [];
  const visibleAlerts = actionableAlerts.filter(
    (alert) => dismissedAlerts[alert.id] !== alertDate,
  );
  const wishlistNewCount = market?.wishlistNewMatchCount ?? 0;

  useEffect(() => {
    saveAlertDismissals(dismissedAlerts);
  }, [dismissedAlerts]);

  useEffect(() => {
    if (!status || !alertDate) return;
    const activeIds = new Set(status.engine.actionableAlerts.map((alert) => alert.id));
    setDismissedAlerts((current) => {
      let changed = false;
      const next: Record<string, string> = {};
      for (const [id, date] of Object.entries(current)) {
        if (date === alertDate && activeIds.has(id)) {
          next[id] = date;
        } else {
          changed = true;
        }
      }
      return changed ? next : current;
    });
  }, [status, alertDate]);

  const dismissAlert = (alertId: string) => {
    setDismissedAlerts((current) => ({ ...current, [alertId]: alertDate }));
  };

  const openAlert = (kind: string) => {
    switch (kind) {
      case "injured_starter":
        push({ kind: "squad", view: "first" });
        break;
      case "pending_bid":
        push({ kind: "search", tab: "centre" });
        break;
      case "expiring_contracts":
        push({ kind: "club_ops", tab: "analytics", analyticsTab: "contracts" });
        break;
      case "scout_report":
        push({ kind: "search", tab: "scouting" });
        break;
      case "wishlist_match":
        push({ kind: "search", tab: "search" });
        break;
      default:
        break;
    }
  };

  const returnToMatch = Boolean(activeMatch && !inLiveMatch);
  const activeMatchLabel =
    activeMatch && !inLiveMatch
      ? `Return to Match · ${activeMatch.minute}' (${activeMatch.homeScore}–${activeMatch.awayScore})`
      : null;
  const matchday = Boolean(pendingFixture);
  const nextFixtureCupLabel = nextFixture?.isCup
    ? nextFixture.competition === "continental_cup"
      ? "Continental"
      : "Cup"
    : null;
  const continueLabel = inLiveMatch
    ? "Matchday live"
    : activeMatchLabel
      ? activeMatchLabel
      : inPreMatch
        ? "Pre-match ready"
        : urgent
          ? "Action required"
          : pendingFixture
            ? pendingFixture.isCup
              ? pendingFixture.competition === "continental_cup"
                ? "Matchday · Continental Kick Off"
                : "Matchday · Cup Kick Off"
              : "Matchday · Kick Off"
            : deadlineActive
              ? `Deadline Day · ${deadline?.timeLabel ?? "09:00"}`
              : nextFixture && engine
                ? `Continue · Next: ${nextFixture.opponentName} (${nextFixture.isHome ? "H" : "A"})${
                    nextFixtureCupLabel
                      ? ` · ${nextFixtureCupLabel} in ${daysBetween(engine.dateIso, nextFixture.dateIso)}d`
                      : ` in ${daysBetween(engine.dateIso, nextFixture.dateIso)}d`
                  }`
                : "Continue";

  const onContinue = () => {
    if (inLiveMatch) return;
    if (activeMatch) {
      push({ kind: "live", fixtureId: activeMatch.fixtureId });
      return;
    }
    if (inPreMatch) return;
    if (urgent) {
      push({ kind: "search", tab: "centre" });
      return;
    }
    if (pendingFixture) {
      push({ kind: "pre_match", fixtureId: pendingFixture.fixtureId });
      return;
    }
    if (deadlineActive) {
      push({ kind: "search", tab: "centre" });
      return;
    }
    void advance();
  };

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        if (!careerActive || advancing) return;
        event.preventDefault();
        setPaletteOpen((value) => !value);
        return;
      }
      if (event.key === "Escape" && paletteOpen) {
        event.preventDefault();
        setPaletteOpen(false);
        return;
      }
      if (!careerActive || paletteOpen || advancing) return;
      if (isTypingTarget(event.target)) return;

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
      if (
        event.code === "Space" &&
        !event.repeat &&
        route.kind !== "live" &&
        route.kind !== "pre_match" &&
        route.kind !== "new_game" &&
        route.kind !== "title" &&
        (route.kind !== "inbox" || unread === 0) &&
        !route.kind.startsWith("casino_")
      ) {
        event.preventDefault();
        onContinue();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [advancing, back, forward, careerActive, paletteOpen, route.kind, onContinue, unread]);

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

  const setCaptains = async (captainId: number | null, viceCaptainId: number | null) => {
    setTacticsSaving(true);
    try {
      const nextSquad = await commands.setClubCaptains(captainId, viceCaptainId);
      setSquad(nextSquad);
      setTactics(await commands.getTactics());
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      throw cause;
    } finally {
      setTacticsSaving(false);
    }
  };

  if (!TAURI_AVAILABLE) {
    return (
      <div className="flex h-dvh items-center justify-center bg-ink-950 p-6">
        <Panel title="Desktop bridge" className="w-full max-w-xl">
          <div className="p-5">
            <ErrorBlock message={error ?? "Desktop bridge not detected."} />
            <p className="mt-3 text-[13px] leading-relaxed text-muted">
              Launch the desktop app with <code className="rounded bg-ink-800 px-1">cargo tauri dev</code>.
              The Vite preview alone cannot reach the simulation.
            </p>
          </div>
        </Panel>
      </div>
    );
  }

  const inCasinoRoute =
    route.kind === "casino_hub" ||
    route.kind === "casino_pre_match" ||
    route.kind === "casino_live" ||
    route.kind === "casino_post_match";

  const openCasinoView = (view: CasinoRunView) => {
    if (
      view.phase === "post_match" ||
      view.phase === "awaiting_endless_choice" ||
      view.runOver
    ) {
      cacheCasinoRunView(view);
      push({ kind: "casino_post_match" });
    } else {
      cacheCasinoRunView(null);
      push({ kind: "casino_pre_match" });
    }
  };

  if (inCasinoRoute) {
    return (
      <div className="casino-arcade casino-shell flex h-dvh flex-col overflow-hidden text-paper">
        <header className="arcade-topbar flex h-[58px] shrink-0 items-center gap-2 border-b-[3px] border-black bg-[#130D2A] px-3 shadow-[0_4px_0_rgba(0,0,0,0.85)]">
          <button
            type="button"
            onClick={back}
            disabled={!canBack}
            className="arcade-btn arcade-btn-dark flex h-9 w-9 items-center justify-center text-paper disabled:opacity-30"
            title="Back"
            aria-label="Back"
          >
            <ArrowLeftIcon size={14} />
          </button>
          <button
            type="button"
            onClick={() => {
              cacheCasinoRunView(null);
              push({ kind: "casino_hub" });
            }}
            className="flex items-center gap-2 rounded-md px-2 py-1 text-left hover:bg-ink-850"
          >
            <span className="flex h-9 w-9 items-center justify-center rounded border-2 border-black bg-[#090616] text-[22px] shadow-[2px_2px_0_rgba(0,0,0,0.85)]">
              🎰
            </span>
            <span>
              <span className="arcade-display block text-[15px] font-black leading-tight text-[#FFD60A]">
                Casino Mode
              </span>
              <span className="arcade-display block text-[11px] tracking-[0.18em] text-[#00F5D4]">
                RNGezus Arena
              </span>
            </span>
          </button>
          <div className="ml-auto flex items-center gap-2">
            {route.kind !== "casino_hub" ? (
              <button
                type="button"
                onClick={() => {
                  cacheCasinoRunView(null);
                  push({ kind: "casino_hub" });
                }}
                className="arcade-btn arcade-btn-cyan h-9 px-3 text-[12px]"
              >
                Casino Hub
              </button>
            ) : null}
            <button
              type="button"
              onClick={() => reset({ kind: "title" })}
              className="arcade-btn arcade-btn-dark h-9 px-3 text-[12px]"
            >
              ← Back to Title
            </button>
          </div>
        </header>
        <main className="min-h-0 min-w-0 flex-1 overflow-hidden">
          {route.kind === "casino_hub" ? (
            <CasinoHubScreen onOpenRun={openCasinoView} />
          ) : null}
          {route.kind === "casino_pre_match" ? (
            <CasinoPreMatchScreen
              onBackToHub={() => push({ kind: "casino_hub" })}
              onGoLive={() => push({ kind: "casino_live" })}
              onFinished={(view) => {
                cacheCasinoRunView(view);
                replace({ kind: "casino_post_match" });
              }}
            />
          ) : null}
          {route.kind === "casino_live" ? (
            <CasinoLiveScreen
              onBackToHub={() => push({ kind: "casino_hub" })}
              onFinished={(view) => {
                cacheCasinoRunView(view);
                replace({ kind: "casino_post_match" });
              }}
            />
          ) : null}
          {route.kind === "casino_post_match" ? (
            <CasinoPostMatchScreen
              onBackToHub={() => {
                cacheCasinoRunView(null);
                reset({ kind: "casino_hub" });
              }}
              onNextMatch={() => {
                cacheCasinoRunView(null);
                replace({ kind: "casino_pre_match" });
              }}
            />
          ) : null}
        </main>
      </div>
    );
  }

  if (!careerActive || route.kind === "title") {
    if (!careerActive && route.kind === "new_game") {
      return (
        <div className="flex h-dvh flex-col overflow-hidden bg-ink-950 p-4 lg:p-6">
          {error ? (
            <div className="mx-auto mb-3 w-full max-w-[1180px]">
              <ErrorBlock message={error} />
            </div>
          ) : null}
          <div className="mx-auto min-h-0 w-full max-w-[1180px] flex-1">
            <NewGameScreen
              onStarted={startCareer}
              onCancel={back}
              onNavigate={push}
            />
          </div>
        </div>
      );
    }
    return (
      <div className="relative">
        {error ? (
          <div className="fixed inset-x-4 top-4 z-50 mx-auto max-w-xl">
            <ErrorBlock message={error} />
          </div>
        ) : null}
        <TitleScreen
          saves={saves}
          loading={savesLoading || loading}
          onResume={(saveId) => void loadCareer(saveId)}
          onNewCareer={() => push({ kind: "new_game" })}
          onLoad={(saveId) => void loadCareer(saveId)}
          onDeleteSave={deleteSave}
          onImportWorldPack={() => push({ kind: "new_game", mode: "pack" })}
          onCasino={() => push({ kind: "casino_hub" })}
          activeCareer={
            careerActive && engine
              ? {
                  clubName: engine.clubName,
                  managerName: engine.managerName,
                  seasonLabel: engine.season,
                }
              : null
          }
          onResumeActive={() => reset(unread > 0 ? { kind: "inbox" } : { kind: "squad" })}
        />
      </div>
    );
  }

  const activeKind =
    route.kind === "player" || route.kind === "tactics"
      ? "squad"
      : route.kind === "match" || route.kind === "live" || route.kind === "pre_match"
        ? "fixtures"
        : route.kind === "finances" || route.kind === "staff"
          ? "club_ops"
          : route.kind;

  const squadView =
    route.kind === "squad" || route.kind === "tactics" ? (route.view ?? "first") : null;
  const leagueView = route.kind === "league" ? (route.view ?? "standings") : null;
  const fixtureScope = route.kind === "fixtures" ? (route.scope ?? "club") : null;
  const fixtureFilter: "all" | "results" | "upcoming" =
    route.kind === "fixtures" ? (route.filter ?? "all") : "all";
  const transferTab = route.kind === "search" ? (route.tab ?? "search") : null;
  const transferExtras: { position?: string; fitsIdentity?: boolean } =
    route.kind === "search"
      ? { position: route.position, fitsIdentity: route.fitsIdentity }
      : {};
  const leagueExtras: { leagueId?: number } =
    route.kind === "league" && route.leagueId !== undefined ? { leagueId: route.leagueId } : {};
  const clubTab =
    route.kind === "club_ops"
      ? (route.tab ?? "profile")
      : route.kind === "finances"
        ? "finances"
        : null;
  const navItems: Array<NavLink & { icon: typeof InboxIcon; badge?: number }> = [
    {
      key: "inbox",
      route: { kind: "inbox" },
      label: "Inbox",
      active: activeKind === "inbox",
      icon: InboxIcon,
      badge: unread,
    },
    {
      key: "squad",
      route: { kind: "squad", view: "first" },
      label: "Squad & Tactics",
      active: activeKind === "squad",
      icon: SquadIcon,
      children: [
        {
          key: "first",
          route: { kind: "squad", view: "first" },
          label: "First Team",
          active: squadView === "first",
        },
        {
          key: "depth",
          route: { kind: "squad", view: "depth" },
          label: "Squad Depth",
          active: squadView === "depth",
        },
        {
          key: "academy",
          route: { kind: "squad", view: "academy" },
          label: "Academy",
          active: squadView === "academy",
        },
      ],
    },
    {
      key: "league",
      route: { kind: "league", view: "standings", ...leagueExtras },
      label: "League Table",
      active: activeKind === "league",
      icon: TableIcon,
      children: [
        {
          key: "standings",
          route: { kind: "league", view: "standings", ...leagueExtras },
          label: "Standings",
          active: leagueView === "standings",
        },
        {
          key: "player_stats",
          route: { kind: "league", view: "player_stats", ...leagueExtras },
          label: "Player Stats",
          active: leagueView === "player_stats",
        },
        {
          key: "club_stats",
          route: { kind: "league", view: "club_stats", ...leagueExtras },
          label: "Club Stats",
          active: leagueView === "club_stats",
        },
      ],
    },
    {
      key: "fixtures",
      route: { kind: "fixtures", scope: "club", filter: fixtureFilter },
      label: "Fixtures",
      active: activeKind === "fixtures",
      icon: CalendarIcon,
      children: [
        {
          key: "club",
          route: { kind: "fixtures", scope: "club", filter: fixtureFilter },
          label: "My club",
          active: fixtureScope === "club",
        },
        {
          key: "league",
          route: { kind: "fixtures", scope: "league", filter: fixtureFilter },
          label: "League matchdays",
          active: fixtureScope === "league",
        },
      ],
    },
    {
      key: "transfers",
      route: { kind: "search", tab: "search", ...transferExtras },
      label: "Transfers",
      active: activeKind === "search",
      icon: TransferIcon,
      badge: wishlistNewCount,
      children: [
        {
          key: "search",
          route: { kind: "search", tab: "search", ...transferExtras },
          label: "Player search",
          active: transferTab === "search",
        },
        {
          key: "shortlist",
          route: { kind: "search", tab: "shortlist", ...transferExtras },
          label: "Shortlist",
          active: transferTab === "shortlist",
        },
        {
          key: "centre",
          route: { kind: "search", tab: "centre", ...transferExtras },
          label: "Transfer centre",
          active: transferTab === "centre",
        },
        {
          key: "scouting",
          route: { kind: "search", tab: "scouting", ...transferExtras },
          label: "Scouting",
          active: transferTab === "scouting",
        },
      ],
    },
    {
      key: "club",
      route: { kind: "club_ops", tab: "profile" },
      label: "Club",
      active: activeKind === "club_ops",
      icon: WalletIcon,
      children: [
        {
          key: "profile",
          route: { kind: "club_ops", tab: "profile" },
          label: "Profile",
          active: clubTab === "profile",
        },
        {
          key: "identity",
          route: { kind: "club_ops", tab: "identity" },
          label: "Identity",
          active: clubTab === "identity",
        },
        {
          key: "analytics",
          route: { kind: "club_ops", tab: "analytics" },
          label: "Analytics",
          active: clubTab === "analytics",
        },
        {
          key: "facilities",
          route: { kind: "club_ops", tab: "facilities" },
          label: "Facilities",
          active: clubTab === "facilities",
        },
        {
          key: "staff",
          route: { kind: "club_ops", tab: "staff" },
          label: "Staff",
          active: clubTab === "staff",
        },
        {
          key: "finances",
          route: { kind: "club_ops", tab: "finances" },
          label: "Finances",
          active: clubTab === "finances",
        },
      ],
    },
    {
      key: "menu",
      route: { kind: "menu" },
      label: "Game Menu",
      active: activeKind === "menu",
      icon: MenuIcon,
    },
  ];

  const content = (() => {
    if (loading && !status) {
      return (
        <Panel title="Loading career" className="h-full">
          <LoadingBlock label="Preparing your career" />
        </Panel>
      );
    }
    if (!status) {
      return (
        <Panel title="Startup error" className="h-full">
          <div className="p-4">
            <ErrorBlock message={error ?? "The simulation did not start."} />
            <button
              type="button"
              onClick={() => void startCareer()}
              className="mt-3 h-8 rounded-md border border-steel-400/40 bg-steel-400/12 px-3 text-[13px] text-steel-200 hover:bg-steel-400/20"
            >
              Retry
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
            onChapterSelected={() => {
              void refreshGame().catch((cause: unknown) =>
                setError(cause instanceof Error ? cause.message : String(cause)),
              );
            }}
          />
        );
      case "squad":
      case "tactics":
        return (
          <SquadScreen
            squad={squad}
            tactics={tactics}
            club={club}
            loading={loading}
            saving={tacticsSaving}
            onNavigate={push}
            onSetTactics={(change) => void setTacticsAndRefresh(change)}
            onAutoPick={() => void autoPick()}
            onSetCaptains={(captainId, viceCaptainId) => setCaptains(captainId, viceCaptainId)}
            onSquadChanged={() =>
              refreshGame()
                .then(() => undefined)
                .catch((cause: unknown) =>
                  setError(cause instanceof Error ? cause.message : String(cause)),
                )
            }
            editorEnabled={editorEnabled}
            initialView={route.view}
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
            initialLeagueId={route.leagueId}
            initialView={route.view}
            editorEnabled={editorEnabled}
            onNavigate={push}
            onViewChange={(view) => replace({ ...route, view })}
            onLeagueChange={(leagueId) => replace({ ...route, leagueId })}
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
            initialScope={route.scope}
            initialFilter={route.filter}
            onFilterChange={(filter) => replace({ ...route, filter })}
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
            market={market}
            onToggleShortlist={toggleShortlist}
            onNavigate={push}
            onRetry={() => void loadSearch()}
            userClubId={status.engine.clubId}
            initialTab={route.tab}
            initialPosition={route.position}
            initialFitsIdentity={route.fitsIdentity}
            onMarketChanged={setMarket}
            onChanged={() => {
              void loadSearch();
              void refreshGame().catch((cause: unknown) =>
                setError(cause instanceof Error ? cause.message : String(cause)),
              );
            }}
          />
        );
      case "finances":
      case "club_ops":
        return (
          <ClubOperationsScreen
            club={club}
            loading={loading}
            editorEnabled={editorEnabled}
            initialTab={route.kind === "club_ops" ? route.tab : "finances"}
            initialAnalyticsTab={route.kind === "club_ops" ? route.analyticsTab : undefined}
            onAnalyticsTabChange={(analyticsTab) =>
              replace(
                route.kind === "club_ops"
                  ? { ...route, analyticsTab }
                  : { kind: "club_ops", tab: "analytics", analyticsTab },
              )
            }
            onNavigate={push}
            onClubUpdated={() => {
              void refreshGame().catch((cause: unknown) =>
                setError(cause instanceof Error ? cause.message : String(cause)),
              );
            }}
          />
        );
      case "menu":
        return (
          <MenuScreen
            status={status}
            editorEnabled={editorEnabled}
            onNavigate={push}
            onBackToTitle={backToTitle}
            onRefresh={async () => {
              await refreshGame();
              await loadSaves();
            }}
            onCareerLoaded={() => {
              setLastReport(null);
              reset({ kind: "inbox" });
            }}
            onDeleteSave={deleteSave}
          />
        );
      case "new_game":
        return (
          <NewGameScreen
            onStarted={startCareer}
            onCancel={back}
            onNavigate={push}
            initialMode={route.mode}
          />
        );
      case "player":
        return (
          <PlayerScreen
            playerId={route.playerId}
            editorEnabled={editorEnabled}
            shortlist={shortlist}
            squad={squad}
            userClubId={status.engine.clubId}
            market={market}
            onToggleShortlist={toggleShortlist}
            initialProfileTab={route.profileTab}
            onProfileTabChange={(profileTab) => replace({ ...route, profileTab })}
            onNavigate={push}
            onPlayerUpdated={() => {
              void refreshGame().catch((cause: unknown) =>
                setError(cause instanceof Error ? cause.message : String(cause)),
              );
            }}
            onMarketChanged={setMarket}
            onSetCaptains={setCaptains}
          />
        );
      case "club":
        return (
          <ClubScreen
            clubId={route.clubId}
            editorEnabled={editorEnabled}
            initialTab={route.tab ?? "overview"}
            onTabChange={(tab) => replace({ ...route, tab })}
            onNavigate={push}
            onClubUpdated={() => {
              void refreshGame().catch((cause: unknown) =>
                setError(cause instanceof Error ? cause.message : String(cause)),
              );
            }}
          />
        );
      case "staff":
        return <StaffScreen staffId={route.staffId} onNavigate={push} />;
      case "match":
        return <MatchScreen fixtureId={route.fixtureId} onNavigate={push} />;
      case "pre_match":
        return (
          <PreMatchScreen
            fixtureId={route.fixtureId}
            onNavigate={push}
            onMatchStarted={updateActiveMatch}
            onFinished={() => {
              setLastReport(null);
              setActiveMatch(null);
              void refreshGame().catch((cause: unknown) =>
                setError(cause instanceof Error ? cause.message : String(cause)),
              );
            }}
          />
        );
      case "live":
        return (
          <LiveMatchScreen
            fixtureId={route.fixtureId}
            onNavigate={push}
            onMatchState={updateActiveMatch}
            onFinished={() => {
              setLastReport(null);
              setActiveMatch(null);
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
    <HoverCardContext.Provider
      value={{ shortlistedIds: shortlist, toggleShortlist }}
    >
      <div className="flex h-dvh flex-col overflow-hidden bg-ink-950 text-paper">
      <header className="relative flex h-[60px] shrink-0 items-center gap-3 border-b border-line bg-ink-900 px-3.5 lg:px-4">
        {club ? (
          <span
            className="absolute inset-x-0 top-0 h-[3px] opacity-60"
            style={{ backgroundColor: club.primaryColor }}
          />
        ) : null}

        <div className="flex shrink-0 items-center">
          <button
            type="button"
            onClick={back}
            disabled={!canBack}
            title="Back (Alt+Left)"
            aria-label="Back"
            className="flex h-8 w-8 items-center justify-center rounded-l-md border border-line bg-ink-850 text-muted hover:bg-ink-800 hover:text-paper disabled:opacity-30"
          >
            <ArrowLeftIcon size={14} />
          </button>
          <button
            type="button"
            onClick={forward}
            disabled={!canForward}
            title="Forward (Alt+Right)"
            aria-label="Forward"
            className="-ml-px flex h-8 w-8 items-center justify-center rounded-r-md border border-line bg-ink-850 text-muted hover:bg-ink-800 hover:text-paper disabled:opacity-30"
          >
            <ArrowRightIcon size={14} />
          </button>
        </div>

        <button
          type="button"
          onClick={() => push({ kind: "squad" })}
          className="flex min-w-0 shrink items-center gap-2.5 rounded-md px-1 py-1 text-left hover:bg-ink-800/60"
          title="Open Squad & Tactics"
        >
          <ClubBadge
            shortName={club?.shortName ?? "OFT"}
            primaryColor={club?.primaryColor ?? "#10b981"}
            secondaryColor={club?.secondaryColor ?? "#0b0f14"}
            badgeShape={club?.badgeShape ?? "heater"}
            badgePattern={club?.badgePattern ?? "halves"}
            badgeMotif={club?.badgeMotif ?? "monogram"}
            badgeEstablished={club?.badgeEstablished}
            badgeText={club?.badgeText}
            size="sm"
            title={engine?.clubName}
          />
          <div className="min-w-0">
            <p className="truncate text-[13px] font-semibold leading-tight text-paper">
              {engine?.clubName ?? "OpenFootie"}
            </p>
            <p className="mt-0.5 truncate text-[13px] text-muted">
              {engine?.leagueName ?? "—"}
              {engine?.leaguePosition ? ` · ${ordinal(engine.leaguePosition)}` : ""} ·{" "}
              {PHASE_LABELS[engine?.phase ?? "pre_season"]}
            </p>
          </div>
        </button>

        <div className="hidden h-8 w-px bg-line md:block" />

        <div className="hidden min-w-0 items-center gap-6 md:flex">
          <div>
            <p className="text-[12px] font-medium uppercase tracking-[0.14em] text-faint">Date</p>
            <p className="mt-0.5 whitespace-nowrap text-[12px] font-semibold tabnum text-paper">
              {engine?.date ?? "—"}
            </p>
          </div>
          <div className="hidden lg:block">
            <p className="text-[12px] font-medium uppercase tracking-[0.14em] text-faint">
              Balance
            </p>
            <p className="mt-0.5 whitespace-nowrap text-[12px] font-semibold tabnum text-paper">
              {formatMoney(club?.balance ?? squad?.balance ?? 0)}
            </p>
          </div>
          <div className="hidden xl:block">
            <p className="text-[12px] font-medium uppercase tracking-[0.14em] text-faint">
              Season
            </p>
            <p className="mt-0.5 whitespace-nowrap text-[12px] tabnum text-muted">
              {engine?.season ?? "—"}
            </p>
          </div>
        </div>

        <div className="ml-auto flex shrink-0 items-center gap-2">
          {deadline ? (
            <button
              type="button"
              onClick={() => push({ kind: "search", tab: "centre" })}
              title="Open Transfer Deadline Day"
              className={cn(
                "hidden h-8 items-center gap-1.5 rounded-md border px-2.5 text-[12px] font-semibold sm:inline-flex",
                deadline.closed
                  ? "border-line bg-ink-850 text-muted"
                  : "border-amber-400/45 bg-amber-400/10 text-amber-300 hover:bg-amber-400/20",
              )}
            >
              <span className="tabnum">{deadline.timeLabel}</span>
              <span>{deadline.closed ? "Window closed" : "Deadline Day"}</span>
            </button>
          ) : null}
          <button
            type="button"
            onClick={() => setPaletteOpen(true)}
            className="hidden h-8 items-center gap-2 rounded-md border border-line bg-ink-850 px-2.5 text-[13px] text-muted hover:bg-ink-800 hover:text-paper sm:flex"
            title="Command palette (⌘K)"
          >
            <SearchIcon size={13} />
            <span className="hidden lg:inline">Search</span>
            <span className="rounded border border-line bg-ink-900 px-1 py-0.5 text-[12px] text-faint">
              ⌘K
            </span>
          </button>

          {editorEnabled ? (
            <span className="hidden h-8 items-center gap-1.5 rounded-md border border-amber-400/30 bg-amber-400/[0.08] px-2.5 text-[13px] font-medium text-amber-300 lg:inline-flex">
              <span className="h-1.5 w-1.5 rounded-full bg-amber-400" />
              Editor
            </span>
          ) : null}

          <button
            type="button"
            onClick={onContinue}
            disabled={advancing || loading || inLiveMatch || (!activeMatch && inPreMatch) || !status}
            title={returnToMatch ? "Return to live match" : "Continue (Space)"}
            className={cn(
              "group flex h-9 max-w-[380px] items-center justify-center gap-2 rounded-md border px-3 text-[13px] font-semibold transition-colors disabled:opacity-50",
              returnToMatch
                ? "border-amber-400/50 bg-amber-400/12 text-amber-200 hover:bg-amber-400/20"
                : urgent
                  ? "border-amber-400/45 bg-amber-400/10 text-amber-300 hover:bg-amber-400/20"
                  : matchday
                    ? "border-emerald-300/85 bg-emerald-400/20 text-emerald-50 shadow-[0_0_0_1px_rgba(52,211,153,0.35),0_0_20px_rgba(16,185,129,0.38)] hover:bg-emerald-400/30"
                    : "border-emerald-400/55 bg-emerald-400/14 text-emerald-200 hover:bg-emerald-400/24",
            )}
          >
            {advancing ? (
              "Simulating…"
            ) : inLiveMatch ? (
              "Matchday live"
            ) : (
              <>
                {matchday ? (
                  <span className="h-1.5 w-1.5 shrink-0 animate-pulse rounded-full bg-emerald-300" />
                ) : returnToMatch || !urgent ? (
                  <PlayIcon size={11} />
                ) : null}
                <span className="truncate">{continueLabel}</span>
              </>
            )}
          </button>
        </div>
      </header>

      {visibleAlerts.length > 0 ? (
        <div className="flex shrink-0 items-center gap-1.5 overflow-x-auto border-b border-line bg-ink-900/65 px-3.5 py-1.5 lg:px-4">
          {visibleAlerts.slice(0, 6).map((alert) => {
            const toneClass =
              alert.tone === "danger"
                ? "border-red-400/35 bg-red-400/[0.07] text-red-200"
                : alert.tone === "warning"
                  ? "border-amber-400/35 bg-amber-400/[0.07] text-amber-200"
                  : "border-steel-400/35 bg-steel-400/[0.07] text-steel-200";
            return (
              <div
                key={alert.id}
                className={cn(
                  "inline-flex h-[26px] shrink-0 items-center gap-1 rounded-full border pl-2 pr-1",
                  toneClass,
                )}
              >
                <button
                  type="button"
                  onClick={() => openAlert(alert.kind)}
                  className="inline-flex items-center gap-1.5 text-[12px] font-medium hover:brightness-110"
                >
                  <AlertIcon size={11} />
                  {alert.label}
                </button>
                <button
                  type="button"
                  aria-label={`Dismiss ${alert.label}`}
                  title="Dismiss for today"
                  onClick={() => dismissAlert(alert.id)}
                  className="inline-flex h-4 w-4 items-center justify-center rounded-full opacity-60 hover:bg-white/10 hover:opacity-100"
                >
                  <CloseIcon size={10} />
                </button>
              </div>
            );
          })}
        </div>
      ) : null}

      <JobOfferBanner
        offers={jobOffers}
        busyId={jobOfferBusy}
        onRespond={(offerId, accept) => void respondJobOffer(offerId, accept)}
      />

      {deadline ? (
        <div
          className={cn(
            "flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-b px-4 py-2 text-[13px]",
            deadline.closed
              ? "border-line bg-ink-900/60"
              : "border-amber-400/25 bg-amber-400/[0.06]",
          )}
        >
          <span
            className={cn(
              "inline-flex h-[22px] items-center rounded border px-2 text-[12px] font-semibold",
              deadline.closed
                ? "border-line bg-ink-800 text-muted"
                : "border-amber-400/40 bg-amber-400/12 text-amber-300",
            )}
          >
            Transfer Deadline Day
          </span>
          <span className="tabnum text-paper">{deadline.timeLabel}</span>
          <span className={deadline.closed ? "text-muted" : "text-amber-300"}>
            {deadline.statusLabel}
          </span>
          <span className="text-faint">
            {deadline.feed.length} update{deadline.feed.length === 1 ? "" : "s"}
          </span>
          {deadline.incomingOffers > 0 ? (
            <span className="text-amber-300">{deadline.incomingOffers} bid{deadline.incomingOffers === 1 ? "" : "s"} waiting</span>
          ) : null}
          {!deadline.closed ? (
            <div className="ml-auto flex items-center gap-2">
              <button
                type="button"
                onClick={() => void advanceDeadlineBeat()}
                className="h-7 rounded border border-amber-400/40 bg-amber-400/10 px-2 text-[13px] font-medium text-amber-300 hover:bg-amber-400/20"
              >
                Advance to Next Beat
              </button>
              <button
                type="button"
                onClick={() => void skipDeadlineDay()}
                className="h-7 rounded border border-line bg-ink-850 px-2 text-[13px] text-muted hover:bg-ink-800 hover:text-paper"
              >
                Skip Deadline Day
              </button>
            </div>
          ) : (
            <button
              type="button"
              onClick={() => push({ kind: "search", tab: "centre" })}
              className="ml-auto text-[13px] text-steel-300 hover:text-steel-200"
            >
              Open Transfer Centre
            </button>
          )}
        </div>
      ) : null}

      {lastReport ? (
        <div className="flex shrink-0 flex-wrap items-center gap-x-4 gap-y-1 border-b border-line bg-ink-900/60 px-4 py-2 text-[13px]">
          <span className="inline-flex h-[22px] items-center rounded border border-steel-400/35 bg-steel-400/10 px-2 text-[12px] font-semibold text-steel-200">
            {lastReport.stop ? STOP_LABELS[lastReport.stop] : "Continue"}
          </span>
          <span className="tabnum text-muted">
            {lastReport.fromDate} → {lastReport.toDate}
          </span>
          <span className="tabnum text-faint">
            {lastReport.daysAdvanced} days · {lastReport.matchesPlayed} matches
          </span>
          {lastReport.userMatch ? (
            <button
              type="button"
              onClick={() =>
                push({ kind: "match", fixtureId: lastReport.userMatch?.fixtureId ?? 0 })
              }
              className="entity-link font-medium text-steel-300"
            >
              {lastReport.userMatch.scoreline} · match report
            </button>
          ) : null}
          {lastReport.pendingMatch && !inLiveMatch && !inPreMatch ? (
            <div className="flex items-center gap-2">
              <span className="text-muted">
                {lastReport.pendingMatch.homeName} v {lastReport.pendingMatch.awayName}
              </span>
              <button
                type="button"
                onClick={() => {
                  if (activeMatch) {
                    push({ kind: "live", fixtureId: activeMatch.fixtureId });
                  } else if (lastReport.pendingMatch) {
                    push({ kind: "pre_match", fixtureId: lastReport.pendingMatch.fixtureId });
                  }
                }}
                className={cn(
                  "h-6 rounded border px-2 text-[13px] font-semibold",
                  activeMatch
                    ? "border-amber-400/50 bg-amber-400/12 text-amber-200 hover:bg-amber-400/20"
                    : "border-emerald-400/40 bg-emerald-400/12 font-medium text-emerald-300 hover:bg-emerald-400/20",
                )}
              >
                {activeMatch
                  ? `Return to Match · ${activeMatch.minute}' (${activeMatch.homeScore}–${activeMatch.awayScore})`
                  : "Kick off"}
              </button>
            </div>
          ) : null}
          {lastReport.newInbox.length > 0 ? (
            <button
              type="button"
              onClick={() => push({ kind: "inbox" })}
              className="text-[13px] text-steel-300/90 hover:text-steel-200"
            >
              {lastReport.newInbox.length} new{" "}
              {lastReport.newInbox.length === 1 ? "story" : "stories"}
            </button>
          ) : null}
          <button
            type="button"
            onClick={() => setLastReport(null)}
            className="ml-auto text-[15px] leading-none text-faint hover:text-paper"
            title="Dismiss"
            aria-label="Dismiss update"
          >
            ×
          </button>
        </div>
      ) : null}

      {error && status ? (
        <div className="shrink-0 border-b border-red-400/25 bg-red-400/[0.05] px-4 py-1.5 text-[13px] text-red-300">
          {error}
        </div>
      ) : null}

      <div className="flex min-h-0 flex-1">
        <aside className="hidden w-[212px] shrink-0 flex-col border-r border-line bg-ink-900 md:flex">
          <div className="px-3 pb-2 pt-3">
            <p className="text-[12px] font-medium uppercase tracking-[0.16em] text-faint">Manager</p>
            <p className="mt-1 truncate text-[12px] font-medium text-paper">
              {engine?.managerName ?? "—"}
            </p>
            <p className="truncate text-[13px] text-muted">
              {engine?.managerNationality || "Nationality unset"} · {engine?.clubName ?? "—"}
            </p>
          </div>

          <nav
            className="min-h-0 flex-1 overflow-y-auto px-2 py-1"
            aria-label="Sections"
          >
            <div className="flex flex-col gap-0.5">
              {navItems.map((item) => {
                const Icon = item.icon;
                const open = expandedNav[item.key] ?? item.active;
                return (
                  <div key={item.key} className="flex flex-col">
                    <div
                      className={cn(
                        "flex h-[34px] items-center rounded-md transition-colors",
                        item.active
                          ? "bg-steel-400/10 text-steel-200"
                          : "text-muted hover:bg-ink-800 hover:text-paper",
                      )}
                    >
                      <button
                        type="button"
                        onClick={() => push(item.route)}
                        className="flex h-full min-w-0 flex-1 items-center gap-2.5 rounded-md px-2.5 text-left text-[12px]"
                      >
                        <Icon
                          size={15}
                          className={cn(
                            "shrink-0",
                            item.active ? "text-steel-300" : "text-faint",
                          )}
                        />
                        <span className="min-w-0 flex-1 truncate">{item.label}</span>
                        {item.badge && item.badge > 0 ? (
                          <span
                            className={cn(
                              "inline-flex h-[22px] min-w-[22px] items-center justify-center rounded-full px-1 text-[12px] font-semibold tabnum",
                              item.active
                                ? "bg-steel-400/20 text-steel-200"
                                : "bg-ink-800 text-muted",
                            )}
                          >
                            {item.badge}
                          </span>
                        ) : null}
                      </button>
                      {item.children ? (
                        <button
                          type="button"
                          onClick={() =>
                            setExpandedNav((current) => ({ ...current, [item.key]: !open }))
                          }
                          aria-label={open ? `Collapse ${item.label}` : `Expand ${item.label}`}
                          aria-expanded={open}
                          className="mr-1 flex h-6 w-6 shrink-0 items-center justify-center rounded text-faint hover:bg-ink-800 hover:text-paper"
                        >
                          <ChevronDownIcon
                            size={12}
                            className={cn("transition-transform", !open && "-rotate-90")}
                          />
                        </button>
                      ) : null}
                    </div>
                    {item.children && open ? (
                      <NavSubmenu links={item.children} onNavigate={push} />
                    ) : null}
                  </div>
                );
              })}
            </div>
          </nav>

          <div className="mt-auto border-t border-line px-3 py-2.5">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[13px] text-faint">Shortlist</span>
              <span className="text-[13px] tabnum text-muted">{shortlist.size}</span>
            </div>
          </div>
        </aside>

        <main className="min-h-0 min-w-0 flex-1 overflow-hidden p-3 lg:p-4">{content}</main>
      </div>

      {advancing ? (
        <SimProgressOverlay
          progress={progress}
          fallbackDate={engine?.dateIso ?? null}
          stopping={stopRequested}
          onStop={stopAdvance}
        />
      ) : null}

      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        onNavigate={push}
      />

      {seasonWrapped ? (
        <SeasonWrappedModal
          summary={seasonWrapped}
          onNavigate={(route) => {
            setSeasonWrapped(null);
            push(route);
          }}
          onClose={() => setSeasonWrapped(null)}
        />
      ) : null}
      </div>
    </HoverCardContext.Provider>
  );
}
