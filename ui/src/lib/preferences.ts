const SHORTLIST_KEY = "openfootie.shortlist.v1";
const EDITOR_KEY = "openfootie.editor.v1";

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

export function loadEditorEnabled(): boolean {
  try {
    return window.localStorage.getItem(EDITOR_KEY) === "on";
  } catch {
    return false;
  }
}

export function saveEditorEnabled(enabled: boolean): void {
  try {
    window.localStorage.setItem(EDITOR_KEY, enabled ? "on" : "off");
  } catch {
    // Ignore storage failures.
  }
}
