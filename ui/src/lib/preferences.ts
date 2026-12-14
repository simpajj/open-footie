const SHORTLIST_KEY = "openfootie.shortlist.v1";

export function loadShortlist(): Set<number> {
  try {
    const raw = window.localStorage.getItem(SHORTLIST_KEY);
    if (!raw) return new Set();
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return new Set();
    return new Set(
      parsed.filter((value): value is number => typeof value === "number" && value > 0),
    );
  } catch {
    return new Set();
  }
}

export function saveShortlist(ids: Set<number>): void {
  try {
    window.localStorage.setItem(SHORTLIST_KEY, JSON.stringify([...ids]));
  } catch {
    // Local storage can be unavailable in hardened webviews; the in-memory
    // shortlist still works for the session.
  }
}
