import { useCallback, useEffect, useState } from "react";

import { commands, type AppStatus, type SeasonPhase } from "./bindings";
import { SquadGrid } from "./components/SquadGrid";
import { StatusPanel } from "./components/StatusPanel";

const NAV_ITEMS = [
  { label: "Squad", hint: "1", active: true },
  { label: "Tactics", hint: "2", active: false },
  { label: "Fixtures", hint: "3", active: false },
  { label: "League table", hint: "4", active: false },
  { label: "Transfers", hint: "5", active: false },
  { label: "Club", hint: "6", active: false },
  { label: "Save game", hint: "7", active: false },
] as const;

const phaseLabels: Record<SeasonPhase, string> = {
  pre_season: "Pre-season",
  league: "League",
  off_season: "Off-season",
};

export default function App() {
  const [status, setStatus] = useState<AppStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  const refreshStatus = useCallback(async () => {
    setLoading(true);
    try {
      if (!("__TAURI_INTERNALS__" in window)) {
        throw new Error(
          "Tauri bridge not detected. Launch the desktop shell with `cargo tauri dev` instead of opening the Vite URL directly.",
        );
      }
      const next = await commands.getAppStatus();
      setStatus(next);
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refreshStatus();
  }, [refreshStatus]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const typing =
        event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement;
      if (event.code === "Space" && !event.repeat && !typing) {
        event.preventDefault();
        void refreshStatus();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [refreshStatus]);

  const engine = status?.engine;
  const database = status?.database;
  const online = status !== null && error === null;

  return (
    <div className="scanlines flex h-dvh flex-col overflow-hidden bg-pitch-950 text-slate-300">
      <header className="flex h-14 shrink-0 items-center justify-between border-b border-pitch-line bg-pitch-900/95 px-4">
        <div className="flex items-center gap-3">
          <div className="relative flex h-8 w-8 items-center justify-center border border-emerald-400/60 bg-emerald-400/10">
            <span className="absolute inset-x-1 top-1/2 h-px bg-emerald-400/40" />
            <span className="h-2.5 w-2.5 rounded-full border border-amber-signal" />
          </div>
          <div>
            <h1 className="text-sm font-semibold tracking-[0.3em] text-slate-100">OPENFOOTIE</h1>
            <p className="text-[9px] tracking-[0.2em] text-slate-600">
              CM 01/02 INSPIRED · PHASE 4
            </p>
          </div>
        </div>

        <div className="flex items-center gap-4 text-[10px]">
          <div className="hidden items-center gap-2 sm:flex">
            <span className="text-slate-600">SEASON</span>
            <span className="tabular-nums text-slate-300">{engine?.season ?? "----/--"}</span>
          </div>
          <div className="hidden items-center gap-2 lg:flex">
            <span className="text-slate-600">SCHEMA</span>
            <span className="tabular-nums text-slate-300">
              v{database?.schemaVersion ?? "—"}
            </span>
          </div>
          <span
            className={`inline-flex items-center gap-2 border px-2 py-1 tracking-[0.16em] ${
              online
                ? "border-emerald-400/40 bg-emerald-400/10 text-emerald-300"
                : "border-rose-400/40 bg-rose-400/10 text-rose-300"
            }`}
          >
            <span
              className={`h-1.5 w-1.5 rounded-full ${
                online ? "live-dot bg-emerald-400" : "bg-rose-400"
              }`}
            />
            {online ? "IPC ONLINE" : loading ? "LINKING" : "IPC OFFLINE"}
          </span>
        </div>
      </header>

      <div className="flex min-h-0 flex-1">
        <aside className="hidden w-52 shrink-0 flex-col border-r border-pitch-line bg-pitch-900/60 md:flex">
          <div className="border-b border-pitch-line px-3 py-3">
            <p className="text-[9px] tracking-[0.22em] text-slate-600">MANAGER</p>
            <p className="mt-0.5 text-xs text-slate-200">
              {engine?.managerName ?? "A. NEWMAN"}
            </p>
            <p className="text-[10px] text-slate-600">
              {engine ? `${engine.clubName} · ${engine.leagueName}` : "Unattached"}
            </p>
          </div>

          <nav className="flex flex-col gap-0.5 p-2" aria-label="Sections">
            {NAV_ITEMS.map((item) => (
              <button
                key={item.label}
                type="button"
                disabled={!item.active}
                title={item.active ? item.label : `${item.label} lands in a later phase`}
                className={`flex items-center gap-2 px-2 py-1.5 text-left text-[11px] ${
                  item.active
                    ? "border border-emerald-400/30 bg-emerald-400/10 text-emerald-200"
                    : "border border-transparent text-slate-500 hover:border-pitch-line hover:text-slate-400 disabled:cursor-not-allowed disabled:hover:border-transparent disabled:hover:text-slate-500"
                }`}
              >
                <span className="w-3 text-[9px] text-slate-600">{item.hint}</span>
                {item.label}
                {!item.active ? (
                  <span className="ml-auto text-[8px] tracking-wider text-slate-700">LOCKED</span>
                ) : null}
              </button>
            ))}
          </nav>

          <div className="mt-auto border-t border-pitch-line px-3 py-3 text-[10px]">
            <div className="flex items-center justify-between">
              <span className="text-slate-600">DATABASE</span>
              <span className={database?.upToDate ? "text-emerald-300" : "text-slate-500"}>
                {database?.upToDate ? "MIGRATED" : "—"}
              </span>
            </div>
            <div className="mt-1 flex items-center justify-between">
              <span className="text-slate-600">JOURNAL</span>
              <span className="uppercase text-slate-400">{database?.journalMode ?? "—"}</span>
            </div>
            <div className="mt-1 flex items-center justify-between">
              <span className="text-slate-600">ENGINE</span>
              <span className="text-slate-400">
                {engine ? `v${engine.engineVersion}` : "—"}
              </span>
            </div>
            <p className="mt-3 border-t border-pitch-line/70 pt-2 text-[8px] leading-relaxed tracking-wider text-slate-700">
              SIM-CORE ⟂ DB ⟂ UI
              <br />
              TYPED IPC VIA TAURI-SPECTA
            </p>
          </div>
        </aside>

        <main className="grid-noise min-w-0 flex-1 overflow-y-auto p-3 lg:p-4">
          <div className="mx-auto flex max-w-[1600px] flex-col gap-3">
            <section className="flex flex-wrap items-center justify-between gap-3 border border-pitch-line bg-pitch-900/60 px-3 py-2">
              <div className="flex flex-wrap items-center gap-4">
                <div>
                  <p className="text-[9px] tracking-[0.22em] text-slate-600">GAME DATE</p>
                  <p className="mt-0.5 text-xl font-semibold tabular-nums text-emerald-300">
                    {engine?.date ?? "—"}
                  </p>
                </div>
                <div className="h-9 w-px bg-pitch-line" />
                <div>
                  <p className="text-[9px] tracking-[0.22em] text-slate-600">SEASON / PHASE</p>
                  <p className="mt-1 text-[11px] text-slate-300">
                    {engine?.season ?? "—"}{" "}
                    <span className="ml-1 border border-pitch-600 bg-pitch-800 px-1.5 py-0.5 text-[9px] uppercase tracking-wider text-slate-400">
                      {engine ? phaseLabels[engine.phase] : "—"}
                    </span>
                  </p>
                </div>
                <div className="hidden h-9 w-px bg-pitch-line sm:block" />
                <div className="hidden sm:block">
                  <p className="text-[9px] tracking-[0.22em] text-slate-600">MATCHES</p>
                  <p className="mt-1 text-[11px] tabular-nums text-slate-300">
                    {engine?.matchesPlayed ?? "—"}{" "}
                    <span className="text-slate-600">played</span>
                  </p>
                </div>
              </div>

              <button
                type="button"
                onClick={() => void refreshStatus()}
                disabled={loading}
                className="group flex items-center gap-3 border border-emerald-400/50 bg-emerald-400/15 px-4 py-2 text-[11px] font-semibold tracking-[0.2em] text-emerald-200 transition-colors hover:bg-emerald-400/25 disabled:cursor-wait disabled:opacity-60"
              >
                {loading ? "SYNCING…" : "SYNC STATUS"}
                <span className="border border-emerald-300/30 px-1.5 py-0.5 text-[9px] tracking-wider text-emerald-300/80 group-hover:border-emerald-300/60">
                  SPACE
                </span>
              </button>
            </section>

            <StatusPanel
              status={status}
              error={error}
              loading={loading}
              onRetry={() => void refreshStatus()}
            />

            <SquadGrid />
          </div>
        </main>
      </div>

      <footer className="flex h-7 shrink-0 items-center justify-between border-t border-pitch-line bg-pitch-950 px-3 text-[9px] tracking-wider text-slate-600">
        <div className="flex items-center gap-4">
          <span>
            <kbd className="mr-1 border border-pitch-600 px-1 text-slate-500">SPACE</kbd>
            Sync status
          </span>
          <span className="hidden sm:inline">
            <kbd className="mr-1 border border-pitch-600 px-1 text-slate-500">ALT+←/→</kbd>
            History
          </span>
          <span className="hidden lg:inline">
            <kbd className="mr-1 border border-pitch-600 px-1 text-slate-500">F1</kbd>
            Help
          </span>
        </div>
        <div className="flex items-center gap-4">
          <span className="text-slate-700">TAURI v2</span>
          <span className="hidden text-slate-700 sm:inline">RUST · SQLITE · REACT</span>
          <span className="text-slate-500">v{status?.appVersion ?? "0.1.0"}</span>
        </div>
      </footer>
    </div>
  );
}
