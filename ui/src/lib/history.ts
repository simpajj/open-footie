import { useCallback, useMemo, useState } from "react";

export type Route =
  | { kind: "inbox" }
  | { kind: "squad" }
  | { kind: "tactics" }
  | { kind: "league" }
  | { kind: "fixtures" }
  | { kind: "search" }
  | { kind: "finances" }
  | { kind: "player"; playerId: number }
  | { kind: "club"; clubId: number }
  | { kind: "match"; fixtureId: number }
  | { kind: "live"; fixtureId: number }
  | { kind: "menu" }
  | { kind: "new_game" };

type HistoryState = {
  entries: Route[];
  index: number;
};

export function routeKey(route: Route): string {
  switch (route.kind) {
    case "player":
      return `player:${route.playerId}`;
    case "club":
      return `club:${route.clubId}`;
    case "match":
      return `match:${route.fixtureId}`;
    case "live":
      return `live:${route.fixtureId}`;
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
      back,
      forward,
      canBack: state.index > 0,
      canForward: state.index < state.entries.length - 1,
      depth: state.entries.length,
    }),
    [route, push, back, forward, state.entries.length, state.index],
  );
}
