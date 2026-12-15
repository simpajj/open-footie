import { formatDate } from "../lib/format";
import type { SimProgress } from "../lib/models";

/**
 * Understated modal for a background Continue. The date and stage come from
 * typed `sim://progress` events, so the overlay moves even while the worker
 * holds the game state.
 */
export function SimProgressOverlay({
  progress,
  fallbackDate,
  stopping,
  onStop,
}: {
  progress: SimProgress | null;
  fallbackDate: string | null;
  stopping: boolean;
  onStop: () => void;
}) {
  const date = progress?.currentDate ?? fallbackDate;
  return (
    <div className="fixed inset-0 z-[80] flex items-center justify-center bg-ink-950/65 p-4 backdrop-blur-[1px]">
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Advancing the calendar"
        className="w-full max-w-sm border border-line bg-ink-850 p-4 shadow-2xl"
      >
        <div className="flex items-center gap-2">
          <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-mint" />
          <p className="text-[13px] font-semibold tracking-[0.14em] text-paper">PROCESSING…</p>
          <span className="ml-auto text-[12px] tracking-[0.1em] text-faint">CONTINUE</span>
        </div>

        <p className="mt-2 text-[22px] font-semibold tabnum leading-none text-paper">
          {date ? formatDate(date) : "—"}
        </p>
        <p className="mt-1 text-[13px] text-muted">
          {stopping ? "Stopping after the current day…" : (progress?.stage ?? "Preparing the calendar…")}
        </p>

        <div className="mt-3 grid grid-cols-2 gap-2 border-y border-line-soft py-2">
          <div>
            <p className="text-[12px] uppercase tracking-[0.12em] text-faint">Days</p>
            <p className="mt-0.5 text-[14px] font-semibold tabnum text-paper">
              {progress?.daysElapsed ?? 0}
            </p>
          </div>
          <div className="text-right">
            <p className="text-[12px] uppercase tracking-[0.12em] text-faint">Matches</p>
            <p className="mt-0.5 text-[14px] font-semibold tabnum text-paper">
              {progress?.matchesSimulated ?? 0}
            </p>
          </div>
        </div>

        <div className="mt-3 flex items-center justify-between gap-3">
          <p className="text-[12px] leading-relaxed text-faint">
            Stop finishes the current day, then pauses on a clean boundary.
          </p>
          <button
            type="button"
            onClick={onStop}
            disabled={stopping}
            className="h-7 shrink-0 border border-warn/45 bg-warn/10 px-3 text-[12px] font-semibold tracking-[0.08em] text-warn hover:bg-warn/20 disabled:opacity-45"
          >
            {stopping ? "Stopping…" : "Stop"}
          </button>
        </div>
      </div>
    </div>
  );
}
