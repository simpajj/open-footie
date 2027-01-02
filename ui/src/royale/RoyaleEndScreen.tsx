import type { RoyaleLobbyView_Serialize } from "../bindings";
import { cn } from "../lib/format";
import { HpBar, TribePill } from "./components";
import { ordinal } from "./constants";

export function RoyaleEndScreen({
  lobby,
  onPlayAgain,
  onExit,
}: {
  lobby: RoyaleLobbyView_Serialize;
  onPlayAgain: () => void;
  onExit: () => void;
}) {
  const placement = lobby.human.placement ?? lobby.humanPlacement ?? 8;
  const champion = placement === 1;
  const standings = [...lobby.standings].sort((a, b) => {
    const pa = a.placement ?? 99;
    const pb = b.placement ?? 99;
    return pa - pb || b.hp - a.hp;
  });
  return (
    <div className="min-h-dvh bg-ink-950 px-4 py-8 text-paper lg:px-8">
      <div className="mx-auto max-w-[980px] space-y-4">
        <div
          className={cn(
            "relative overflow-hidden rounded-2xl border p-6 text-center",
            champion
              ? "border-amber-300/60 bg-gradient-to-b from-amber-300/[0.12] to-ink-900/40"
              : "border-line bg-ink-900/60",
          )}
        >
          <div className="pointer-events-none absolute inset-0 opacity-60">
            <div
              className={cn(
                "absolute -left-24 top-0 h-64 w-64 rounded-full blur-3xl",
                champion ? "bg-amber-400/15" : "bg-rose-500/10",
              )}
            />
            <div className="absolute -right-20 bottom-0 h-64 w-64 rounded-full bg-emerald-500/10 blur-3xl" />
          </div>
          <p className="relative text-[10px] font-bold uppercase tracking-[0.22em] text-faint">
            {lobby.gameTitle} · Run Complete
          </p>
          <p
            className={cn(
              "relative mt-2 text-[58px] font-black leading-none tracking-[-0.05em]",
              champion ? "text-amber-200" : "text-paper",
            )}
          >
            {ordinal(placement)}
          </p>
          <p
            className={cn(
              "relative mt-2 text-[16px] font-semibold",
              champion ? "text-amber-100" : "text-muted",
            )}
          >
            {champion
              ? "Champion of the Lobby!"
              : placement <= 4
                ? "Deep run — just short of the crown."
                : "Eliminated — back to the scouting board."}
          </p>
          <div className="relative mt-4 flex flex-wrap items-center justify-center gap-2 text-[11px] text-faint">
            <span className="rounded border border-line bg-ink-900/70 px-2.5 py-1">
              {lobby.human.hero.name}
            </span>
            <span className="rounded border border-line bg-ink-900/70 px-2.5 py-1">
              Round {lobby.round}
            </span>
            <span className="rounded border border-line bg-ink-900/70 px-2.5 py-1">
              {lobby.human.wins}W-{lobby.human.draws}D-{lobby.human.losses}L
            </span>
            <span className="rounded border border-line bg-ink-900/70 px-2.5 py-1">
              Scout Tier {lobby.human.scoutTier}
            </span>
          </div>
          <div className="relative mt-5 flex flex-wrap items-center justify-center gap-2">
            <button
              type="button"
              onClick={onPlayAgain}
              className="h-10 rounded-lg border border-emerald-300/65 bg-emerald-400/18 px-5 text-[12px] font-extrabold uppercase tracking-[0.1em] text-emerald-50 hover:bg-emerald-400/28"
            >
              Play Again
            </button>
            <button
              type="button"
              onClick={onExit}
              className="h-10 rounded-lg border border-line bg-ink-900 px-4 text-[12px] font-semibold text-muted hover:bg-ink-800 hover:text-paper"
            >
              Back to Title
            </button>
          </div>
        </div>

        <div className="grid gap-3 lg:grid-cols-[minmax(0,1fr)_300px]">
          <section className="rounded-xl border border-line bg-ink-900/60 p-3.5">
            <p className="text-[11px] font-semibold uppercase tracking-[0.16em] text-faint">
              Final Standings
            </p>
            <div className="mt-2 space-y-1.5">
              {standings.map((standing) => (
                <div
                  key={standing.managerId}
                  className={cn(
                    "flex items-center gap-2.5 rounded-lg border px-3 py-2",
                    standing.isHuman
                      ? "border-amber-300/45 bg-amber-300/[0.07]"
                      : "border-line-soft bg-ink-950/35",
                  )}
                >
                  <span
                    className={cn(
                      "flex h-7 w-8 shrink-0 items-center justify-center rounded border text-[11px] font-bold tabnum",
                      standing.placement === 1
                        ? "border-amber-300/70 bg-amber-300/15 text-amber-100"
                        : "border-line bg-ink-900 text-muted",
                    )}
                  >
                    {standing.placement ? ordinal(standing.placement) : "—"}
                  </span>
                  <div className="min-w-0 flex-1">
                    <p
                      className={cn(
                        "truncate text-[12px] font-semibold",
                        standing.isHuman ? "text-amber-100" : "text-paper",
                      )}
                    >
                      {standing.isHuman ? "You" : standing.name}
                      <span className="ml-1.5 text-[10px] font-normal text-faint">
                        {standing.heroName}
                      </span>
                    </p>
                    <div className="mt-1 flex items-center gap-2">
                      <HpBar
                        hp={standing.hp}
                        maxHp={standing.maxHp}
                        className="max-w-[120px] flex-1"
                      />
                      <span className="text-[10px] tabnum text-faint">
                        HP {Math.max(0, standing.hp)}/{standing.maxHp}
                      </span>
                    </div>
                  </div>
                  <div className="shrink-0 text-right text-[10px] text-faint">
                    <p className="font-semibold text-muted">
                      T{standing.scoutTier}
                    </p>
                    <p>
                      {standing.wins}-{standing.draws}-{standing.losses}
                    </p>
                  </div>
                </div>
              ))}
            </div>
          </section>

          <aside className="space-y-3">
            <div className="rounded-xl border border-line bg-ink-900/60 p-3.5">
              <p className="text-[11px] font-semibold uppercase tracking-[0.16em] text-faint">
                This Lobby&apos;s Tribes
              </p>
              <p className="mt-2 text-[9px] font-semibold uppercase tracking-[0.1em] text-emerald-300/80">
                Active
              </p>
              <div className="mt-1 flex flex-wrap gap-1">
                {lobby.activeTribes.map((tribe) => (
                  <TribePill key={tribe.id} code={tribe.id} name={tribe.name} size="xs" />
                ))}
              </div>
              <p className="mt-3 text-[9px] font-semibold uppercase tracking-[0.1em] text-rose-300/80">
                Banned
              </p>
              <div className="mt-1 flex flex-wrap gap-1 opacity-70">
                {lobby.bannedTribes.map((tribe) => (
                  <TribePill key={tribe.id} code={tribe.id} name={tribe.name} size="xs" />
                ))}
              </div>
            </div>
            <div className="rounded-xl border border-line bg-ink-900/55 p-3.5 text-[11px] leading-relaxed text-faint">
              <p className="font-semibold uppercase tracking-[0.12em] text-muted">
                Draft tips for next run
              </p>
              <p className="mt-1.5">
                Commit to 1–2 active tribes early, grab 2/3 Triple offers before
                rivals do, and level your Scout Tier when the decayed cost is low.
              </p>
            </div>
          </aside>
        </div>
      </div>
    </div>
  );
}
