import { useCallback, useEffect, useMemo, useState } from "react";

import { commands } from "../bindings";
import {
  CasinoChipAmount,
  CasinoHearts,
  CasinoPlayerRow,
  PerkBadge,
} from "../components/CasinoBits";
import {
  CasinoTacticalPitch,
  getFormationSlots,
  type TacticalPitchPlayer,
} from "../components/CasinoTacticalPitch";
import { ErrorBlock, LoadingBlock } from "../components/ui";
import type { CasinoRunView } from "../lib/models";
import { cn } from "../lib/format";
import {
  chaosError,
  chaosGlyph,
  grimCopy,
  modifierName,
  modifierSigil,
} from "../casino/chaosTheme";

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
  const [selectedSlot, setSelectedSlot] = useState<number | null>(null);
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
      setError(chaosError(cause));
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
      setSelectedSlot(null);
    } catch (cause) {
      setError(chaosError(cause));
    } finally {
      setSavingTactics(false);
    }
  };

  const selectPitchSlot = (slotIndex: number) => {
    if (!view || savingTactics) return;
    if (selectedSlot === null) {
      setSelectedSlot(slotIndex);
      return;
    }
    if (selectedSlot === slotIndex) {
      setSelectedSlot(null);
      return;
    }
    const nextLineup = [...view.starters];
    [nextLineup[selectedSlot], nextLineup[slotIndex]] = [
      nextLineup[slotIndex],
      nextLineup[selectedSlot],
    ];
    void applyTactics({}, nextLineup);
  };

  const swapBenchPlayer = async (benchId: number) => {
    if (!view || selectedSlot === null || savingTactics) return;
    const nextLineup = view.starters.map((id, slotIndex) =>
      slotIndex === selectedSlot ? benchId : id,
    );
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
      setError(chaosError(cause));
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
      setError(chaosError(cause));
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
  const formationSlots = useMemo(
    () => getFormationSlots(view?.tactics.formation ?? "4-4-2"),
    [view?.tactics.formation],
  );
  const pitchPlayers = useMemo<TacticalPitchPlayer[]>(() => {
    if (!view) return [];
    const result: TacticalPitchPlayer[] = [];
    for (const slot of formationSlots) {
      const starterId = view.starters[slot.index];
      const player = view.squad.find((entry) => entry.id === starterId);
      if (!player) continue;
      result.push({
        id: player.id,
        slotIndex: slot.index,
        name: player.name,
        overall: player.overall,
        stamina: player.stamina ?? 0,
        maxStamina: player.maxStamina ?? 100,
        naturalPosition: player.position,
        slotPosition: slot.code,
        mutationLabel: player.mutationLabel,
      });
    }
    return result;
  }, [formationSlots, view]);

  if (loading && !view) {
    return (
      <div className="mx-auto w-full max-w-[1520px] px-3 py-4 lg:px-6">
        <LoadingBlock label="Walking out under the floodlights" />
      </div>
    );
  }

  if (!view) {
    return (
      <div className="mx-auto w-full max-w-[1520px] px-3 py-4 lg:px-6">
        <ErrorBlock message={error ?? "Pre-match view could not load."} />
        <button
          type="button"
          onClick={onBackToHub}
          className="arcade-btn arcade-btn-dark mt-3 h-9 px-3 text-[12px]"
        >
          ← Back to Chaos Hub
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
    <div className="chaos-grim mx-auto flex h-full min-h-0 w-full max-w-[1520px] flex-col gap-3 overflow-y-auto px-3 py-3 sm:px-4 lg:px-6 lg:py-4">
      <div className="flex flex-wrap items-center gap-3">
        <button
          type="button"
          onClick={onBackToHub}
          className="arcade-btn arcade-btn-dark h-9 px-3 text-[12px]"
        >
          ← Chaos Hub
        </button>
        <div className="arcade-chip h-9 gap-2 px-3">
          <span className="arcade-display chaos-serif text-[#DBA74E]">
            {chaosGlyph(view.run.archetypeIcon)} {grimCopy(view.run.archetypeName)}
          </span>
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
            className="arcade-btn arcade-btn-dark h-11 px-4 text-[13px]"
          >
            {busy === "instant" ? "Simulating…" : "Instant Result"}
          </button>
          <button
            type="button"
            onClick={() => void kickOff()}
            disabled={busy !== null || !opponent}
            className="arcade-btn arcade-btn-green h-11 px-6 text-[15px]"
          >
            {busy === "kickoff" ? "Descending…" : "KICK OFF"}
          </button>
        </div>
      </div>

      {error ? <ErrorBlock message={error} /> : null}

      <section className="arcade-panel arcade-panel-cyan flex flex-wrap items-center gap-3 px-4 py-2.5">
        <span className="flex h-10 w-10 items-center justify-center rounded border border-[#3A343D] bg-[#070709] text-[22px] shadow-[0_2px_0_rgba(0,0,0,0.9)]">
          {chaosGlyph(view.run.archetypeIcon)}
        </span>
        <div className="min-w-0 flex-1">
          <p className="arcade-display text-[12px] font-black uppercase tracking-[0.12em] text-[#7C8D99]">
            BANNER PASSIVE · {grimCopy(view.run.archetypePassiveName)}
          </p>
          <p className="mt-0.5 text-[13px] font-semibold leading-snug text-paper">
            {grimCopy(view.run.archetypePassiveDescription)}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          {view.run.runModifiers.map((id) => (
            <span key={id} className="arcade-chip border-[#9E1F28]/60 text-[#E6DFCE]">
              {modifierSigil(id)} {modifierName(id)}
            </span>
          ))}
          {view.run.runModifiers.length > 0 ? (
            <span className="arcade-chip border-[#B8873D]/60 text-[#DBA74E]">
              x{(view.run.scoreMultiplier ?? 1).toFixed(2)} MULTIPLIER
            </span>
          ) : null}
          {view.activeBooster ? (
            <span className="arcade-chip border-[#4C8074]/60 text-[#C6D9D2]">
              {chaosGlyph(view.activeBooster.icon)} {grimCopy(view.activeBooster.name)} ACTIVE
            </span>
          ) : null}
        </div>
      </section>

      {isBoss && opponent ? (
        <section className="arcade-boss-banner">
          <div className="arcade-boss-stripe">
            <span className="arcade-boss-ribbon">☠ DREAD ADVERSARY</span>
            <span className="ml-auto hidden rounded border border-[#9E1F28]/70 bg-black/70 px-2 py-1 text-[11px] font-bold uppercase tracking-[0.1em] text-[#DBA74E] sm:inline-flex">
              BOSS ENCOUNTER · {opponent.matchLabel}
            </span>
          </div>
          <div className="arcade-boss-inner flex flex-wrap items-center gap-3">
            <span className="flex h-14 w-14 shrink-0 items-center justify-center rounded border border-[#C92A35]/60 bg-[#16090B] text-[30px] text-[#C92A35] shadow-[0_3px_0_rgba(0,0,0,0.92)]">
              ☠
            </span>
            <div className="min-w-0 flex-1">
              <p className="arcade-display chaos-serif text-[24px] font-black leading-none text-[#E6DFCE]">
                {grimCopy(opponent.bossTitle) || grimCopy(opponent.name)}
              </p>
              <p className="mt-1.5 text-[14px] font-semibold leading-snug text-[#DBA74E]">
                {grimCopy(opponent.bossGimmick)}
              </p>
            </div>
          </div>
        </section>
      ) : null}

      <section className="grid gap-3 lg:grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)]">
        <div className="arcade-panel p-4">
          <div className="arcade-panel-strip">
            <span>
              {view.run.isEndless
                ? `ENDLESS DESCENT · #${Math.max(1, view.run.matchNumber - 15)}`
                : view.run.matchLabel}
            </span>
            <span className="text-[11px]">MATCHDAY BRIEFING</span>
          </div>
          <div className="mt-2 flex flex-wrap items-center gap-3">
            <span className="arcade-display chaos-serif text-[26px] font-black leading-none text-[#DBA74E]">
              {grimCopy(view.run.archetypeName)}
            </span>
            <span className="arcade-display chaos-serif text-[20px] font-black text-[#C92A35]">VS</span>
            <span className="arcade-display chaos-serif text-[26px] font-black leading-none text-[#7C8D99]">
              {grimCopy(opponent?.name) || "Unknown Adversary"}
            </span>
          </div>
          <div className="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1 text-[13px] text-[#A0988A]">
            <span>
              {starters.length} starters · OVR{" "}
              <span className="font-semibold text-paper">{avgOverall}</span>
            </span>
            <span>{u21Count} U21 prospects</span>
            <span>
              Opponent rating{" "}
              <span className="font-semibold text-[#C92A35]">{opponent?.rating?.toFixed?.(1) ?? "?"}</span>
            </span>
            <span>Bench {bench.length}</span>
          </div>
        </div>
        <div className="arcade-panel p-4">
          <div className="arcade-panel-strip arcade-panel-strip-cyan">
            <span>ACTIVE RELICS ({view.perks.length})</span>
            <span className="text-[11px]">
              CLEAN SHEETS {view.cleanSheetsRun} · WINS {view.run.wins}
            </span>
          </div>
          <div className="mt-2 flex flex-wrap gap-1.5">
            {view.perks.map((badge) => (
              <PerkBadge key={badge.id} badge={badge} compact />
            ))}
          </div>
        </div>
      </section>

      <section className="grid gap-3 xl:grid-cols-[minmax(0,1.35fr)_minmax(280px,0.9fr)_minmax(300px,1fr)]">
        <div className="arcade-panel p-3">
          <div className="arcade-panel-strip arcade-panel-strip-cyan">
            <span>FORMATION BOARD · INTERACTIVE XI</span>
            <span className="text-[11px]">
              {selectedSlot !== null
                ? `SLOT ${formationSlots[selectedSlot]?.code ?? ""} SELECTED · PICK BENCH OR ANOTHER SLOT`
                : "CLICK A SLOT TO SWAP WITH BENCH OR ANOTHER STARTER"}
            </span>
          </div>
          <CasinoTacticalPitch
            formation={view.tactics.formation}
            players={pitchPlayers}
            selectedSlotIndex={selectedSlot}
            onSelectSlot={selectPitchSlot}
          />
          <p className="mt-2 text-[13px] font-medium leading-snug text-[#A0988A]">
            Click a starter slot, then click a bench player or another starter slot to swap them
            immediately. Changing Formation remaps all 11 slots live.
          </p>
        </div>

        <div className="arcade-panel flex min-h-0 flex-col p-3">
          <div className="arcade-panel-strip arcade-panel-strip-magenta">
            <span>BENCH · {bench.length} AVAILABLE</span>
            <span className="text-[11px]">
              {selectedSlot !== null ? "CLICK TO SWAP IN" : "SELECT A PITCH SLOT FIRST"}
            </span>
          </div>
          <div className="flex max-h-[560px] min-h-0 flex-1 flex-col gap-1.5 overflow-y-auto pr-1">
            {bench.map((player) => (
              <CasinoPlayerRow
                key={player.id}
                player={player}
                right={
                  selectedSlot !== null ? (
                    <span className="rounded border border-[#0A0806] bg-[#B8873D] px-1.5 py-0.5 text-[10px] font-black text-[#100D08] shadow-[0_1px_0_#000]">
                      SWAP IN
                    </span>
                  ) : undefined
                }
                onClick={() => void swapBenchPlayer(player.id)}
              />
            ))}
          </div>
        </div>

        <div className="flex flex-col gap-3">
          <div className="arcade-panel p-3">
            <div className="arcade-panel-strip">
              <span>TACTICAL LEVERS</span>
              <span className="text-[11px]">IRON SETTINGS</span>
            </div>
            <div className="grid gap-2.5">
              <TacticSelect
                label="Formation"
                value={view.tactics.formation}
                options={FORMATIONS.map((value) => ({ value, label: value }))}
                disabled={savingTactics}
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
              <p className="mt-2 text-[13px] font-bold text-[#DBA74E]">Saving tactics…</p>
            ) : null}
          </div>
          <div className="arcade-panel p-3 text-[13px] text-[#A0988A]">
            <div className="arcade-panel-strip arcade-panel-strip-green">
              <span>RUN LEDGER</span>
              <span className="text-[11px]">{grimCopy(view.run.archetypeName)}</span>
            </div>
            <div className="grid grid-cols-2 gap-2">
              <span>
                Crowns earned <b className="text-[#DBA74E]">{view.chipsEarned.toLocaleString()}</b>
              </span>
              <span>
                Crowns spent <b className="text-muted">{view.chipsSpent.toLocaleString()}</b>
              </span>
              <span>
                Ascensions <b className="text-[#9A63BD]">{view.evolutionsForged}</b>
              </span>
              <span>
                Peak Fury <b className="text-[#DBA74E]">x{view.peakComboRun}</b>
              </span>
              <span>
                Blood Moon triggers <b className="text-[#C92A35]">{view.totalFeverTriggers}</b>
              </span>
              <span>
                Max Crowns held <b className="text-[#DBA74E]">{view.maxChipsHeld.toLocaleString()}</b>
              </span>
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
    <div className={cn("flex flex-col gap-1.5", disabled && "opacity-60")}>
      <span className="text-[11px] font-bold uppercase tracking-[0.1em] text-[#6E675F]">
        {label}
      </span>
      <div className="flex flex-wrap gap-1.5">
        {options.map((option) => (
          <button
            key={option.value}
            type="button"
            disabled={disabled}
            onClick={() => onChange(option.value)}
            className={cn(
              "arcade-pill",
              value === option.value && "arcade-pill-active",
            )}
          >
            {option.label}
          </button>
        ))}
      </div>
    </div>
  );
}
