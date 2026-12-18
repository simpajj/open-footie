import { useCallback, useMemo, useState } from "react";

export type Route =
  | { kind: "title" }
  | { kind: "inbox" }
  | { kind: "squad"; view?: "first" | "depth" | "academy" }
  | { kind: "tactics"; view?: "first" | "depth" | "academy" }
  | { kind: "league"; leagueId?: number; view?: "standings" | "player_stats" | "club_stats" }
  | { kind: "fixtures"; scope?: "club" | "league"; filter?: "all" | "results" | "upcoming" }
  | { kind: "search"; tab?: "search" | "shortlist" | "centre" | "scouting"; position?: string; fitsIdentity?: boolean }
  | { kind: "finances" }
  | { kind: "club_ops"; tab?: "profile" | "identity" | "analytics" | "facilities" | "staff" | "finances"; analyticsTab?: "audit" | "contracts" }
  | { kind: "player"; playerId: number; profileTab?: "overview" | "history" }
  | { kind: "club"; clubId: number; tab?: "overview" | "museum" }
  | { kind: "staff"; staffId: number }
  | { kind: "match"; fixtureId: number }
  | { kind: "pre_match"; fixtureId: number }
  | { kind: "live"; fixtureId: number }
  | { kind: "menu" }
  | { kind: "new_game"; mode?: "procedural" | "pack" }
  | { kind: "casino_hub" }
  | { kind: "casino_pre_match" }
  | { kind: "casino_live" }
  | { kind: "casino_post_match" };

type HistoryState = {
  entries: Route[];
  index: number;
};

export function routeKey(route: Route): string {
  switch (route.kind) {
    case "player":
      return `player:${route.playerId}`;
    case "club":
      return `club:${route.clubId}:${route.tab ?? "overview"}`;
    case "staff":
      return `staff:${route.staffId}`;
    case "match":
      return `match:${route.fixtureId}`;
    case "pre_match":
      return `pre_match:${route.fixtureId}`;
    case "live":
      return `live:${route.fixtureId}`;
    case "squad":
    case "tactics":
      return route.view === undefined ? route.kind : `${route.kind}:${route.view}`;
    case "league":
      return [
        "league",
        route.leagueId ?? "",
        route.view ?? "standings",
      ].join(":");
    case "fixtures":
      return `fixtures:${route.scope ?? "club"}:${route.filter ?? "all"}`;
    case "search":
      return [
        "search",
        route.tab ?? "search",
        route.position ?? "",
        route.fitsIdentity ? "fit" : "",
      ].join(":");
    case "new_game":
      return route.mode === undefined ? "new_game" : `new_game:${route.mode}`;
    case "club_ops":
      return [
        "club_ops",
        route.tab ?? "profile",
        route.analyticsTab ?? "audit",
      ].join(":");
    case "player":
      return `player:${route.playerId}:${route.profileTab ?? "overview"}`;
    default:
      return route.kind;
  }
}

export function useRouteHistory(initial: Route) {
  const [state, setState] = useState<HistoryState>({
    entries: [initial],
    index: 0,
  });

  const push = useCallback((route: Route) => {
    setState((current) => {
      const active = current.entries[current.index];
      if (active && routeKey(active) === routeKey(route)) {
        return current;
      }
      const entries = current.entries.slice(0, current.index + 1);
      entries.push(route);
      // A long session should not grow an unbounded navigation stack.
      if (entries.length > 80) {
        entries.splice(0, entries.length - 80);
      }
      return { entries, index: entries.length - 1 };
    });
  }, []);

  /** Update the current history entry in place so Back restores UI state
   * such as the active tab without adding a new navigation step. */
  const replace = useCallback((route: Route) => {
    setState((current) => {
      const entries = current.entries.slice();
      entries[current.index] = route;
      return { ...current, entries };
    });
  }, []);

  const reset = useCallback((route: Route) => {
    setState({ entries: [route], index: 0 });
  }, []);

  const back = useCallback(() => {
    setState((current) =>
      current.index > 0 ? { ...current, index: current.index - 1 } : current,
    );
  }, []);

  const forward = useCallback(() => {
    setState((current) =>
      current.index < current.entries.length - 1
        ? { ...current, index: current.index + 1 }
        : current,
    );
  }, []);

  const route = state.entries[state.index] ?? initial;
  return useMemo(
    () => ({
      route,
      push,
      replace,
      reset,
      back,
      forward,
      canBack: state.index > 0,
      canForward: state.index < state.entries.length - 1,
      depth: state.entries.length,
    }),
    [route, push, replace, reset, back, forward, state.entries.length, state.index],
  );
}
