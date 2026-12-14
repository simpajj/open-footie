import { useState } from "react";

import { cn, formatDate } from "../lib/format";
import type { SaveSummary } from "../lib/models";
import { ArrowRightIcon, FolderIcon, PlayIcon, ShieldIcon, SparkIcon } from "../components/icons";
import { Crest, EmptyState, LoadingBlock } from "../components/ui";

export function TitleScreen({
  saves,
  loading,
  onResume,
  onNewCareer,
  onLoad,
}: {
  saves: SaveSummary[];
  loading: boolean;
  onResume: (saveId: number) => void;
  onNewCareer: () => void;
  onLoad: (saveId: number) => void;
}) {
  const [showLoad, setShowLoad] = useState(false);
  const latest = saves[0] ?? null;
  const others = saves.slice(1);

  return (
    <div className="relative flex min-h-dvh flex-col overflow-x-hidden bg-ink-950">
      <div
        className="pointer-events-none absolute inset-0"
        style={{
          background:
            "radial-gradient(70% 80% at 18% 10%, rgba(16,185,129,0.11), transparent 60%), radial-gradient(55% 60% at 92% 8%, rgba(245,158,11,0.06), transparent 65%)",
        }}
      />
      <div
        className="pointer-events-none absolute inset-0 opacity-[0.28]"
        style={{
          backgroundImage:
            "linear-gradient(rgba(255,255,255,0.045) 1px, transparent 1px), linear-gradient(90deg, rgba(255,255,255,0.045) 1px, transparent 1px)",
          backgroundSize: "64px 64px",
          maskImage: "linear-gradient(to bottom, black, transparent 72%)",
        }}
      />

      <header className="relative z-10 flex items-center justify-between px-8 py-6 lg:px-12">
        <div className="flex items-center gap-3">
          <span className="flex h-9 w-9 items-center justify-center rounded-lg border border-emerald-400/30 bg-emerald-400/10 text-emerald-300">
            <ShieldIcon size={19} />
          </span>
          <div>
            <p className="text-[15px] font-semibold tracking-[-0.01em] text-paper">OpenFootie</p>
            <p className="text-[10px] uppercase tracking-[0.16em] text-faint">Football Manager</p>
          </div>
        </div>
        <span className="hidden text-[10px] uppercase tracking-[0.14em] text-faint sm:block">
          CM 01/02 inspired
        </span>
      </header>

      <main className="relative z-10 mx-auto grid w-full max-w-[1180px] flex-1 items-center gap-10 px-8 pb-12 pt-4 lg:grid-cols-[minmax(0,1.05fr)_minmax(380px,0.95fr)] lg:px-12">
        <section className="max-w-[540px]">
          <p className="flex items-center gap-2 text-[11px] font-medium uppercase tracking-[0.18em] text-emerald-300/90">
            <SparkIcon size={13} />
            CM 01/02 pacing, modern desktop craft
          </p>
          <h1 className="mt-4 text-[clamp(42px,6vw,74px)] font-semibold leading-[0.96] tracking-[-0.045em] text-paper">
            Dense football.
            <br />
            <span className="text-emerald-400">No noise.</span>
          </h1>
          <p className="mt-5 max-w-[440px] text-[14px] leading-relaxed text-muted">
            Pick a club, set the shape, and read the game. Every match, transfer, and board
            decision stays one keystroke away.
          </p>
          <div className="mt-8 flex flex-wrap items-center gap-x-6 gap-y-3 text-[11px] text-faint">
            <span className="flex items-center gap-2">
              <span className="h-1.5 w-1.5 rounded-full bg-emerald-400" />
              Full simulation depth
            </span>
            <span className="flex items-center gap-2">
              <span className="h-1.5 w-1.5 rounded-full bg-amber-400" />
              Instant Continue
            </span>
            <span className="flex items-center gap-2">
              <span className="h-1.5 w-1.5 rounded-full bg-sky-400" />
              Keyboard first
            </span>
          </div>
        </section>

        <section className="flex flex-col gap-3">
          {loading ? (
            <div className="rounded-xl border border-line bg-ink-900/90 p-6">
              <LoadingBlock label="Checking your saves" />
            </div>
          ) : latest ? (
            <button
              type="button"
              onClick={() => onResume(latest.id)}
              disabled={loading}
              className="group rounded-xl border border-line bg-ink-900/95 p-4 text-left shadow-[0_20px_50px_rgba(0,0,0,0.35)] transition-colors hover:border-emerald-400/35 hover:bg-ink-850 disabled:opacity-60"
            >
              <div className="flex items-start justify-between gap-4">
                <div className="flex min-w-0 items-center gap-3">
                  <Crest primary="#10b981" secondary="#0b0f14" size={38} label={latest.clubName} />
                  <div className="min-w-0">
                    <p className="text-[10px] font-semibold uppercase tracking-[0.16em] text-emerald-300">
                      Resume latest save
                    </p>
                    <p className="mt-0.5 truncate text-[16px] font-semibold text-paper">
                      {latest.clubName}
                    </p>
                    <p className="truncate text-[11px] tabnum text-muted">
                      {latest.managerName} · {latest.seasonLabel} · {formatDate(latest.gameDate)}
                    </p>
                  </div>
                </div>
                <span className="mt-1 inline-flex h-8 w-8 items-center justify-center rounded-full border border-line bg-ink-800 text-muted transition-colors group-hover:border-emerald-400/40 group-hover:text-emerald-300">
                  <ArrowRightIcon size={15} />
                </span>
              </div>
              <div className="mt-3 flex flex-wrap items-center gap-2 border-t border-line pt-3 text-[10px] text-faint">
                <span className="rounded border border-line bg-ink-800 px-1.5 py-0.5">
                  {latest.editorEnabled ? "Editor available" : "Ironman"}
                </span>
                <span className="rounded border border-line bg-ink-800 px-1.5 py-0.5">
                  {latest.autoSave ? "Auto-save" : "Manual save"}
                </span>
                <span className="ml-auto tabnum text-faint/80">
                  {latest.updatedAt
                    ? `Saved ${formatDate(latest.updatedAt.slice(0, 10))}`
                    : "Local save"}
                </span>
              </div>
            </button>
          ) : (
            <div className="rounded-xl border border-line bg-ink-900/95 p-5">
              <p className="text-[13px] font-semibold text-paper">No career yet</p>
              <p className="mt-1 text-[11px] leading-relaxed text-muted">
                Create a manager, choose a world, and pick the club you want to build.
              </p>
            </div>
          )}

          <div className="grid gap-2 sm:grid-cols-2">
            <button
              type="button"
              onClick={onNewCareer}
              disabled={loading}
              className="flex h-[46px] items-center justify-center gap-2 rounded-lg border border-emerald-400/40 bg-emerald-400/12 disabled:opacity-45 text-[12px] font-semibold text-emerald-300 transition-colors hover:bg-emerald-400/20"
            >
              <PlayIcon size={14} />
              New Career
            </button>
            <button
              type="button"
              onClick={() => setShowLoad((value) => !value)}
              disabled={loading}
              className={cn(
                "flex h-[46px] items-center justify-center gap-2 rounded-lg border bg-ink-900 text-[12px] font-semibold transition-colors disabled:opacity-45",
                showLoad
                  ? "border-emerald-400/35 text-paper"
                  : "border-line text-muted hover:bg-ink-850 hover:text-paper",
              )}
            >
              <FolderIcon size={14} />
              Load Career
            </button>
          </div>

          {showLoad ? (
            <div className="rounded-xl border border-line bg-ink-900/95">
              <div className="flex items-center justify-between border-b border-line px-3.5 py-2.5">
                <p className="text-[11px] font-semibold text-paper">Saved careers</p>
                <span className="text-[10px] text-faint">{saves.length}</span>
              </div>
              {saves.length === 0 ? (
                <EmptyState title="No saved careers" body="Start a new career to create your first save." />
              ) : (
                <ul className="max-h-[300px] divide-y divide-line overflow-y-auto">
                  {saves.map((save) => (
                    <li key={save.id}>
                      <button
                        type="button"
                        onClick={() => onLoad(save.id)}
                        disabled={loading}
                        className="flex w-full items-center gap-3 px-3.5 py-2.5 text-left hover:bg-ink-850 disabled:opacity-45"
                      >
                        <Crest primary="#334155" secondary="#0b0f14" size={26} />
                        <span className="min-w-0 flex-1">
                          <span className="block truncate text-[12px] text-paper">{save.name}</span>
                          <span className="block truncate text-[10px] tabnum text-muted">
                            {save.clubName} · {save.managerName} · {formatDate(save.gameDate)}
                          </span>
                        </span>
                        {save.autoSave ? (
                          <span className="rounded border border-line px-1.5 py-0.5 text-[9px] text-faint">
                            Auto
                          </span>
                        ) : null}
                        {!save.editorEnabled ? (
                          <span className="rounded border border-red-400/25 px-1.5 py-0.5 text-[9px] text-red-300">
                            Ironman
                          </span>
                        ) : null}
                      </button>
                    </li>
                  ))}
                </ul>
              )}
              {others.length > 0 ? (
                <p className="border-t border-line px-3.5 py-2 text-[10px] text-faint">
                  Latest save resumes in one click. Older slots stay untouched.
                </p>
              ) : null}
            </div>
          ) : null}
        </section>
      </main>

      <footer className="relative z-10 flex flex-wrap items-center justify-between gap-2 border-t border-line px-8 py-3 text-[10px] text-faint lg:px-12">
        <span>OpenFootie</span>
        <span>Keyboard-first football management</span>
      </footer>
    </div>
  );
}
