import type { ReactNode } from "react";

import type { AppStatus, SeasonPhase } from "../bindings";

const phaseLabels: Record<SeasonPhase, string> = {
  pre_season: "Pre-season",
  league: "League",
  off_season: "Off-season",
};

function formatNumber(value: number): string {
  return value.toLocaleString("en-GB");
}

function Card({
  title,
  accent,
  children,
}: {
  title: string;
  accent: string;
  children: ReactNode;
}) {
  return (
    <article className="flex min-h-36 flex-col border border-pitch-line bg-pitch-900/80">
      <header className="flex items-center gap-2 border-b border-pitch-line px-3 py-2">
        <span className={`h-1.5 w-1.5 ${accent}`} />
        <h2 className="text-[10px] font-semibold tracking-[0.22em] text-slate-300">{title}</h2>
      </header>
      <div className="flex flex-1 flex-col gap-1.5 px-3 py-2.5 text-[11px]">{children}</div>
    </article>
  );
}

function Row({ label, value, tone = "text-slate-200" }: { label: string; value: ReactNode; tone?: string }) {
  return (
    <div className="flex items-baseline justify-between gap-3">
      <span className="text-slate-600">{label}</span>
      <span className={`text-right tabular-nums ${tone}`}>{value}</span>
    </div>
  );
}

export function StatusPanel({
  status,
  error,
  loading,
  onRetry,
}: {
  status: AppStatus | null;
  error: string | null;
  loading: boolean;
  onRetry: () => void;
}) {
  const engine = status?.engine;
  const database = status?.database;

  return (
    <section className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-3 border border-pitch-line bg-pitch-900/80 px-3 py-2.5">
        <div className="min-w-0">
          <p className="text-[9px] tracking-[0.28em] text-emerald-400/70">IPC HANDSHAKE</p>
          <p className="mt-0.5 truncate text-sm text-slate-100">
            {loading
              ? "Contacting simulation core…"
              : error
                ? "Desktop bridge unavailable"
                : (status?.message ?? "No status payload yet")}
          </p>
        </div>
        <button
          type="button"
          onClick={onRetry}
          disabled={loading}
          className="border border-emerald-400/40 bg-emerald-400/10 px-3 py-1.5 text-[10px] font-semibold tracking-[0.16em] text-emerald-300 transition-colors hover:bg-emerald-400/20 disabled:cursor-wait disabled:opacity-50"
        >
          {loading ? "SYNCING…" : "REFRESH [SPACE]"}
        </button>
      </div>

      {error ? (
        <div className="border border-rose-500/40 bg-rose-950/30 px-3 py-2.5 text-[11px] leading-relaxed text-rose-200">
          <span className="mr-2 font-semibold tracking-wider text-rose-400">LINK ERROR</span>
          {error}
        </div>
      ) : null}

      <div className="grid gap-3 lg:grid-cols-3">
        <Card title="SIMULATION CORE" accent="bg-emerald-400">
          {engine ? (
            <>
              <Row label="Engine" value={`v${engine.engineVersion}`} />
              <Row label="Game date" value={engine.date} tone="text-emerald-300" />
              <Row
                label="Season"
                value={`${engine.season} · ${phaseLabels[engine.phase]}`}
              />
              <Row label="Clubs / players" value={`${engine.clubs} / ${formatNumber(engine.players)}`} />
              <div className="mt-auto flex items-center gap-2 border-t border-pitch-line/70 pt-2 text-[10px] text-slate-600">
                <span className="live-dot h-1.5 w-1.5 rounded-full bg-emerald-400" />
                PURE RUST · NO TAURI / SQLITE DEPENDENCIES
              </div>
            </>
          ) : (
            <Skeleton rows={4} />
          )}
        </Card>

        <Card title="MATCH ENGINE" accent="bg-amber-400">
          {engine ? (
            <>
              <Row label="Days simulated" value={formatNumber(engine.daysSimulated)} />
              <Row label="Matches played" value={formatNumber(engine.matchesPlayed)} />
              <Row label="Goals scored" value={formatNumber(engine.goalsScored)} tone="text-amber-300" />
              <Row
                label="Goals / match"
                value={(engine.goalsPerMatch ?? 0).toFixed(2)}
              />
              <div className="mt-auto border-t border-pitch-line/70 pt-2 text-[10px] text-slate-600">
                EVERY 7TH DAY IS A MATCHDAY · SEEDED RNG
              </div>
            </>
          ) : (
            <Skeleton rows={4} />
          )}
        </Card>

        <Card title="PERSISTENCE" accent="bg-sky-400">
          {database ? (
            <>
              <Row
                label="Schema"
                value={`v${database.schemaVersion} / v${database.latestSchemaVersion}`}
                tone={database.upToDate ? "text-sky-300" : "text-rose-300"}
              />
              <Row label="Journal" value={database.journalMode.toUpperCase()} />
              <Row
                label="State"
                value={database.upToDate ? "UP TO DATE" : "MIGRATION NEEDED"}
                tone={database.upToDate ? "text-emerald-300" : "text-rose-300"}
              />
              <div className="mt-auto border-t border-pitch-line/70 pt-2">
                <p className="text-[9px] tracking-wider text-slate-600">SQLITE FILE</p>
                <p className="truncate text-[10px] text-slate-500" title={database.location}>
                  {database.location}
                </p>
              </div>
            </>
          ) : (
            <Skeleton rows={4} />
          )}
        </Card>
      </div>
    </section>
  );
}

function Skeleton({ rows }: { rows: number }) {
  return (
    <div className="flex flex-col gap-2">
      {Array.from({ length: rows }, (_, index) => (
        <div
          key={index}
          className="h-3 animate-pulse bg-pitch-700/60"
          style={{ width: `${90 - index * 12}%` }}
        />
      ))}
    </div>
  );
}
