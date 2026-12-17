import { useCallback, useEffect, useMemo, useState } from "react";

import { commands } from "../bindings";
import {
  CasinoChipAmount,
  CasinoHearts,
  CasinoPlayerRow,
  PerkBadge,
} from "../components/CasinoBits";
import { ErrorBlock, LoadingBlock } from "../components/ui";
import type { CasinoRunView } from "../lib/models";
import { cn } from "../lib/format";

const FORMATIONS = ["4-4-2", "4-3-3", "3-5-2", "4-2-3-1"] as const;
const MENTALITIES = [
  { value: "defensive", label: "Defensive" },
  { value: "balanced", label: "Balanced" },
  { value: "attacking", label: "Attacking" },
  { value: "overload", label: "Overload" },
];
const PASSING = [
  { value: "short", label: "Short" },
  { value: "mixed", label: "Mixed" },
  { value: "direct", label: "Direct" },
];
const PRESSING = [
  { value: "low", label: "Low" },
  { value: "normal", label: "Normal" },
  { value: "high", label: "High" },
];
const MARKING = [
  { value: "zonal", label: "Zonal" },
  { value: "mixed", label: "Mixed" },
  { value: "man_marking", label: "Man-Marking" },
];

export function CasinoPreMatchScreen({
  onBackToHub,
  onGoLive,
  onFinished,
}: {
  onBackToHub: () => void;
  onGoLive: () => void;
  onFinished: (view: CasinoRunView) => void;
}) {
  const [view, setView] = useState<CasinoRunView | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [swapOut, setSwapOut] = useState<number | null>(null);
  const [savingTactics, setSavingTactics] = useState(false);

  const loadView = useCallback(async () => {
    try {
      const next = await commands.casinoPrepareMatch();
      if (next.phase !== "pre_match") {
        onFinished(next);
        return;
      }
      setView(next);
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }, [onFinished]);

  useEffect(() => {
    void loadView();
  }, [loadView]);

  const applyTactics = async (
    change: Partial<{
      formation: string;
      mentality: string;
      passing: string;
      pressing: string;
      marking: string;
    }>,
    lineup?: number[] | null,
  ) => {
    if (!view || savingTactics) return;
    setSavingTactics(true);
    setError(null);
    try {
      const nextTactics = {
        formation: change.formation ?? view.tactics.formation,
        mentality: change.mentality ?? view.tactics.mentality,
        passing: change.passing ?? view.tactics.passing,
        pressing: change.pressing ?? view.tactics.pressing,
        marking: change.marking ?? view.tactics.marking,
      };
      const next = await commands.casinoUpdateLineupTactics(
        nextTactics,
        lineup === undefined ? null : lineup,
      );
      setView(next);
      setSwapOut(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSavingTactics(false);
    }
  };

  const swapStarter = async (benchId: number) => {
    if (!view || swapOut === null || savingTactics) return;
    const nextLineup = view.starters.map((id) => (id === swapOut ? benchId : id));
    await applyTactics({}, nextLineup);
  };

  const kickOff = async () => {
    if (busy) return;
    setBusy("kickoff");
    setError(null);
    try {
      await commands.casinoStartLiveMatch();
      onGoLive();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      setBusy(null);
    }
  };

  const instantResult = async () => {
    if (busy) return;
    setBusy("instant");
    setError(null);
    try {
      const next = await commands.casinoFinishMatch();
      onFinished(next);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      setBusy(null);
    }
  };

  const starters = useMemo(
    () => view?.squad.filter((player) => player.isStarter) ?? [],
    [view],
  );
  const bench = useMemo(
    () => view?.squad.filter((player) => !player.isStarter) ?? [],
    [view],
  );

  if (loading && !view) {
    return (
      <div className="mx-auto w-full max-w-[1000px] p-4">
        <LoadingBlock label="Walking out of the tunnel" />
      </div>
    );
  }

  if (!view) {
    return (
      <div className="mx-auto w-full max-w-[900px] p-4">
        <ErrorBlock message={error ?? "Pre-match view could not load."} />
        <button
          type="button"
          onClick={onBackToHub}
          className="mt-3 h-8 rounded border border-line bg-ink-850 px-3 text-[12px] text-muted hover:text-paper"
        >
          ← Back to Casino Hub
        </button>
      </div>
    );
  }

  const opponent = view.opponent;
  const isBoss = opponent?.isBoss ?? false;
  const avgOverall =
    starters.length === 0
      ? 0
      : Math.round(
          starters.reduce((total, player) => total + player.overall, 0) / starters.length,
        );
  const u21Count = view.squad.filter((player) => player.isU21).length;

  return (
    <div className="mx-auto flex h-full min-h-0 w-full max-w-[1320px] flex-col gap-3 overflow-y-auto p-3 lg:p-4">
      <div className="flex flex-wrap items-center gap-3">
        <button
          type="button"
          onClick={onBackToHub}
          className="h-8 rounded-lg border border-line bg-ink-900 px-3 text-[12px] font-semibold text-muted hover:bg-ink-850 hover:text-paper"
        >
          ← Casino Hub
        </button>
        <div className="flex items-center gap-2 rounded-lg border border-line bg-ink-900 px-3 py-1.5">
          <span className="text-[12px] text-muted">{view.run.archetypeIcon} {view.run.archetypeName}</span>
          <span className="h-4 w-px bg-line" />
          <CasinoHearts hearts={view.run.hearts} />
          <span className="h-4 w-px bg-line" />
          <CasinoChipAmount value={view.run.chips} />
        </div>
        <div className="ml-auto flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => void instantResult()}
            disabled={busy !== null || !opponent}
            className="h-10 rounded-lg border border-line bg-ink-850 px-4 text-[12px] font-semibold text-muted hover:border-amber-400/40 hover:text-amber-200 disabled:opacity-50"
          >
            {busy === "instant" ? "Simulating…" : "⚡ Instant Result"}
          </button>
          <button
            type="button"
            onClick={() => void kickOff()}
            disabled={busy !== null || !opponent}
            className="h-10 rounded-lg border border-emerald-400/60 bg-emerald-400/20 px-5 text-[14px] font-bold text-emerald-100 shadow-[0_0_26px_-8px_rgba(16,185,129,0.8)] hover:bg-emerald-400/30 disabled:opacity-50"
          >
            {busy === "kickoff" ? "Kicking off…" : "▶ KICK OFF"}
          </button>
        </div>
      </div>

      {error ? <ErrorBlock message={error} /> : null}

      {isBoss && opponent ? (
        <section className="relative overflow-hidden rounded-xl border-2 border-rose-400/60 bg-gradient-to-r from-rose-950/80 via-amber-950/50 to-rose-950/80 px-4 py-3">
          <div className="flex flex-wrap items-center gap-3">
            <span className="flex h-12 w-12 shrink-0 items-center justify-center rounded-xl border border-rose-400/60 bg-rose-500/20 text-[28px] shadow-[0_0_28px_-6px_rgba(244,63,94,0.9)]">
              ☠️
            </span>
            <div className="min-w-0 flex-1">
              <p className="text-[11px] font-bold uppercase tracking-[0.18em] text-rose-300">
                Boss Warning · {opponent.matchLabel}
              </p>
              <p className="text-[18px] font-black tracking-[-0.01em] text-paper">
                {opponent.bossTitle ?? opponent.name}
              </p>
              <p className="text-[12px] font-medium text-amber-200/90">{opponent.bossGimmick}</p>
            </div>
          </div>
        </section>
      ) : null}

      <section className="grid gap-3 lg:grid-cols-[1.15fr_1fr]">
        <div className="rounded-xl border border-line bg-ink-900/80 p-4">
          <p className="text-[11px] font-semibold uppercase tracking-[0.16em] text-amber-300">
            {view.run.isEndless ? `Endless Mode · #${Math.max(1, view.run.matchNumber - 15)}` : view.run.matchLabel}
          </p>
          <div className="mt-2 flex flex-wrap items-center gap-3">
            <span className="text-[26px] font-black tracking-[-0.02em] text-paper">
              {view.run.archetypeName}
            </span>
            <span className="text-[20px] font-bold text-faint">vs</span>
            <span className="text-[26px] font-black tracking-[-0.02em] text-paper">
              {opponent?.name ?? "Mystery Opponent"}
            </span>
          </div>
          <div className="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1 text-[12px] text-muted">
            <span>
              {starters.length} starters · OVR{" "}
              <span className="font-semibold text-paper">{avgOverall}</span>
            </span>
            <span>{u21Count} U21 prospects</span>
            <span>Opponent rating <span className="font-semibold text-rose-300">{opponent?.rating?.toFixed?.(1) ?? "?"}</span></span>
            <span>Bench {bench.length}</span>
          </div>
        </div>
        <div className="rounded-xl border border-line bg-ink-900/80 p-4">
          <div className="flex items-center justify-between gap-2">
            <p className="text-[11px] font-semibold uppercase tracking-[0.16em] text-faint">
              Active Perks ({view.perks.length})
            </p>
            <span className="text-[11px] text-faint">
              Clean sheets: {view.cleanSheetsRun} · Wins: {view.run.wins}
            </span>
          </div>
          <div className="mt-2 flex flex-wrap gap-1.5">
            {view.perks.map((badge) => (
              <PerkBadge key={badge.id} badge={badge} compact />
            ))}
          </div>
        </div>
      </section>

      <section className="grid gap-3 xl:grid-cols-[1.05fr_1fr_0.95fr]">
        <div className="rounded-xl border border-line bg-ink-900/80 p-3">
          <div className="mb-2 flex items-center justify-between">
            <h2 className="text-[13px] font-bold text-paper">Quick XI</h2>
            <span className="text-[11px] text-faint">
              {swapOut !== null ? "Now pick a bench player to swap in" : "Click a starter, then a bench player"}
            </span>
          </div>
          <div className="flex max-h-[420px] flex-col gap-1 overflow-y-auto pr-1">
            {starters.map((player) => (
              <CasinoPlayerRow
                key={player.id}
                player={player}
                selected={swapOut === player.id}
                onClick={() => setSwapOut(swapOut === player.id ? null : player.id)}
              />
            ))}
          </div>
        </div>

        <div className="rounded-xl border border-line bg-ink-900/80 p-3">
          <div className="mb-2 flex items-center justify-between">
            <h2 className="text-[13px] font-bold text-paper">Bench</h2>
            <span className="text-[11px] text-faint">{bench.length} available</span>
          </div>
          <div className="flex max-h-[420px] flex-col gap-1 overflow-y-auto pr-1">
            {bench.map((player) => (
              <CasinoPlayerRow
                key={player.id}
                player={player}
                right={
                  swapOut !== null ? (
                    <span className="rounded border border-amber-400/40 bg-amber-400/10 px-1.5 py-0.5 text-[10px] font-semibold text-amber-200">
                      Swap in
                    </span>
                  ) : undefined
                }
                onClick={() => void swapStarter(player.id)}
              />
            ))}
          </div>
        </div>

        <div className="flex flex-col gap-3">
          <div className="rounded-xl border border-line bg-ink-900/80 p-3">
            <h2 className="mb-2 text-[13px] font-bold text-paper">Tactics Tweak</h2>
            <div className="grid gap-2">
              <TacticSelect
                label="Formation"
                value={view.tactics.formation}
                options={FORMATIONS.map((value) => ({ value, label: value }))}
                disabled={savingTactics || swapOut !== null}
                onChange={(value) => void applyTactics({ formation: value })}
              />
              <TacticSelect
                label="Mentality"
                value={view.tactics.mentality}
                options={MENTALITIES}
                disabled={savingTactics}
                onChange={(value) => void applyTactics({ mentality: value })}
              />
              <TacticSelect
                label="Passing"
                value={view.tactics.passing}
                options={PASSING}
                disabled={savingTactics}
                onChange={(value) => void applyTactics({ passing: value })}
              />
              <TacticSelect
                label="Pressing"
                value={view.tactics.pressing}
                options={PRESSING}
                disabled={savingTactics}
                onChange={(value) => void applyTactics({ pressing: value })}
              />
              <TacticSelect
                label="Marking"
                value={view.tactics.marking}
                options={MARKING}
                disabled={savingTactics}
                onChange={(value) => void applyTactics({ marking: value })}
              />
            </div>
            {savingTactics ? (
              <p className="mt-2 text-[11px] text-amber-300">Saving tactics…</p>
            ) : null}
          </div>
          <div className="rounded-xl border border-line bg-ink-900/80 p-3 text-[12px] text-muted">
            <h2 className="mb-1.5 text-[13px] font-bold text-paper">Run Ledger</h2>
            <div className="grid grid-cols-2 gap-1.5">
              <span>Chips earned <b className="text-amber-200">{view.chipsEarned.toLocaleString()}</b></span>
              <span>Chips spent <b className="text-muted">{view.chipsSpent.toLocaleString()}</b></span>
              <span>Evolutions <b className="text-fuchsia-200">{view.evolutionsForged}</b></span>
              <span>Peak combo <b className="text-amber-200">x{view.peakComboRun}</b></span>
              <span>Fever triggers <b className="text-rose-300">{view.totalFeverTriggers}</b></span>
              <span>Max Chips held <b className="text-amber-200">{view.maxChipsHeld.toLocaleString()}</b></span>
            </div>
          </div>
        </div>
      </section>
    </div>
  );
}

function TacticSelect({
  label,
  value,
  options,
  disabled,
  onChange,
}: {
  label: string;
  value: string;
  options: Array<{ value: string; label: string }>;
  disabled: boolean;
  onChange: (value: string) => void;
}) {
  return (
    <label className={cn("flex items-center gap-2 text-[12px]", disabled && "opacity-60")}>
      <span className="w-[78px] shrink-0 text-[11px] font-semibold uppercase tracking-[0.08em] text-faint">
        {label}
      </span>
      <select
        value={value}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value)}
        className="h-8 min-w-0 flex-1 rounded-md border border-line bg-ink-950 px-2 text-[12px] font-medium text-paper outline-none focus:border-amber-400/60"
      >
        {options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
    </label>
  );
}
