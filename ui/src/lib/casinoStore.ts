import type { CasinoRunView } from "./models";

let cachedPostMatchView: CasinoRunView | null = null;

export function cacheCasinoRunView(view: CasinoRunView | null) {
  cachedPostMatchView = view;
}

export function takeCachedCasinoRunView(): CasinoRunView | null {
  const view = cachedPostMatchView;
  cachedPostMatchView = null;
  return view;
}

export function peekCachedCasinoRunView(): CasinoRunView | null {
  return cachedPostMatchView;
}
