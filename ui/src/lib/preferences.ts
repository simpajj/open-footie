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

const ALERT_DISMISSALS_KEY = "openfootie.alert-dismissals.v1";

export function loadAlertDismissals(): Record<string, string> {
  try {
    const raw = window.localStorage.getItem(ALERT_DISMISSALS_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const result: Record<string, string> = {};
    for (const [key, value] of Object.entries(parsed as Record<string, unknown>)) {
      if (typeof value === "string") result[key] = value;
    }
    return result;
  } catch {
    return {};
  }
}

export function saveAlertDismissals(dismissals: Record<string, string>): void {
  try {
    window.localStorage.setItem(ALERT_DISMISSALS_KEY, JSON.stringify(dismissals));
  } catch {
    // The in-memory dismissals still work for the session.
  }
}
