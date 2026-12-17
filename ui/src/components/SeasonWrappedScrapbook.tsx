import { useEffect, useMemo, useState } from "react";

import { commands } from "../bindings";
import { ErrorBlock, LoadingBlock, Panel, type Navigate } from "./ui";
import { SeasonWrappedCard } from "./SeasonWrappedCard";
import { cn, ordinal } from "../lib/format";
import type { SeasonWrapped } from "../lib/models";

export function SeasonWrappedScrapbook({ onNavigate }: { onNavigate: Navigate }) {
  const [history, setHistory] = useState<SeasonWrapped[]>([]);
  const [selectedYear, setSelectedYear] = useState<number | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    void commands
      .getSeasonWrappedHistory()
      .then((next) => {
        if (cancelled) return;
        setHistory(next);
        setSelectedYear(next.length > 0 ? next[next.length - 1].seasonStartYear : null);
      })
      .catch((cause: unknown) => {
        if (!cancelled) setError(cause instanceof Error ? cause.message : String(cause));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const selected = useMemo(() => {
    if (history.length === 0) return null;
    return history.find((entry) => entry.seasonStartYear === selectedYear) ?? history[history.length - 1];
  }, [history, selectedYear]);

  if (loading) {
    return (
      <Panel title="Season Wrapped archive">
        <LoadingBlock label="Loading past seasons" />
      </Panel>
    );
  }
  if (error) {
    return (
      <Panel title="Season Wrapped archive" bodyClassName="p-3">
        <ErrorBlock message={error} />
      </Panel>
    );
  }
  if (history.length === 0 || !selected) {
    return (
      <Panel title="Season Wrapped archive" bodyClassName="p-3">
        <p className="text-[13px] text-faint">
          Completed seasons will be archived here as browsable Season Wrapped cards.
        </p>
      </Panel>
    );
  }

  return (
    <Panel
      title="Season Wrapped archive"
      right={<span className="text-[12px] text-faint">{history.length} season{history.length === 1 ? "" : "s"}</span>}
      bodyClassName="p-3"
    >
      <div className="mb-3 flex flex-wrap gap-1.5">
        {history.map((entry) => (
          <button
            key={entry.seasonStartYear}
            type="button"
            onClick={() => setSelectedYear(entry.seasonStartYear)}
            className={cn(
              "inline-flex h-7 items-center gap-1.5 border px-2.5 text-[12px] font-medium",
              entry.seasonStartYear === selected.seasonStartYear
                ? "border-emerald-400/40 bg-emerald-400/10 text-emerald-300"
                : "border-line bg-ink-850 text-muted hover:bg-ink-800 hover:text-paper",
            )}
          >
            {entry.seasonLabel}
            <span className="tabnum text-faint">
              {ordinal(entry.leaguePosition)} · {entry.boardVerdict}
            </span>
          </button>
        ))}
      </div>
      <SeasonWrappedCard summary={selected} onNavigate={onNavigate} compact />
      <p className="mt-3 border-t border-line pt-2 text-[12px] text-faint">
        Past seasons stay archived as a permanent career scrapbook.
      </p>
    </Panel>
  );
}
