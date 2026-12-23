import { useCallback, useEffect, useMemo, useState } from "react";

import { commands } from "../bindings";
import {
  CasinoChipAmount,
  CasinoHearts,
  CasinoPlayerRow,
  PlayerBadges,
  WoundBadge,
} from "../components/CasinoBits";
import {
  CasinoTacticalPitch,
  getFormationSlots,
  type TacticalPitchPlayer,
} from "../components/CasinoTacticalPitch";
import { ErrorBlock, LoadingBlock } from "../components/ui";
import type { CasinoRunView } from "../lib/models";
import { cn } from "../lib/format";

const FORMATIONS = ["4-4-2", "4-4-3", "4-3-3", "3-5-2", "4-2-3-1"].filter((f) => f !== "4-4-3");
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
  const [equipTarget, setEquipTarget] = useState<number | null>(null);

  const loadView = useCallback(async () => {
    try {
      const next = await commands.casinoPrepareMatch();
      if (next.phase !== "pre_match") {
        onFinished(next);
        return;
      }
      setView(next);
      setEquipTarget(next.squad.find((player) => !player.trinket)?.id ?? next.squad[0]?.id ?? null);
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
    if (!view || busy) return;
    setBusy("tactics");
    setError(null);
    try {
      const next = await commands.casinoUpdateLineupTactics(
        {
          formation: change.formation ?? view.tactics.formation,
          mentality: change.mentality ?? view.tactics.mentality,
          passing: change.passing ?? view.tactics.passing,
          pressing: change.pressing ?? view.tactics.pressing,
          marking: change.marking ?? view.tactics.marking,
        },
        lineup === undefined ? null : lineup,
      );
      setView(next);
      setSelectedSlot(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  const selectBounty = async (index: number | null) => {
    if (!view || busy) return;
    setBusy("bounty");
    setError(null);
    try {
      setView(await commands.casinoSelectBounty(index));
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  const selectPitchSlot = (slotIndex: number) => {
    if (!view || busy) return;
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
    if (!view || selectedSlot === null || busy) return;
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
      setError(cause instanceof Error ? cause.message : String(cause));
      setBusy(null);
    }
  };

  const instantResult = async () => {
    if (busy) return;
    setBusy("instant");
    setError(null);
    try {
      onFinished(await commands.casinoFinishMatch());
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      setBusy(null);
    }
  };

  const equipTrinket = async (trinketId: string) => {
    if (!view || equipTarget === null || busy) return;
    setBusy("trinket");
    setError(null);
    try {
      setView(await commands.casinoEquipTrinket(equipTarget, trinketId));
      const next = await commands.casinoPrepareMatch();
      setView(next);
      setEquipTarget(next.squad.find((player) => !player.trinket)?.id ?? equipTarget);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  const starters = useMemo(() => view?.squad.filter((player) => player.isStarter) ?? [], [view]);
  const bench = useMemo(() => view?.squad.filter((player) => !player.isStarter) ?? [], [view]);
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
        classIcon: player.class?.icon ?? null,
        classLabel: player.class?.name ?? null,
        wound: player.wound,
        stress: player.stress,
        trinketIcon: player.trinket?.icon ?? null,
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
        <button type="button" onClick={onBackToHub} className="arcade-btn arcade-btn-dark mt-3 h-9 px-3 text-[12px]">
          ← Back to Hub
        </button>
      </div>
    );
  }

  const opponent = view.opponent;
  const avgOverall =
    starters.length === 0
      ? 0
      : Math.round(starters.reduce((total, player) => total + player.overall, 0) / starters.length);

  return (
    <div className="mx-auto flex h-full min-h-0 w-full max-w-[1520px] flex-col gap-3 overflow-y-auto px-3 py-3 text-paper sm:px-4 lg:px-6">
      <div className="flex flex-wrap items-center gap-3">
        <button type="button" onClick={onBackToHub} className="arcade-btn arcade-btn-dark h-9 px-3 text-[12px]">
          ← Hub
        </button>
        <div className="arcade-chip h-9 gap-2 px-3">
          <span className="arcade-display text-[#DBA74E]">
            {view.run.archetypeIcon} {view.run.archetypeName}
          </span>
          <span className="h-4 w-px bg-line" />
          <CasinoHearts hearts={view.run.hearts} />
          <span className="h-4 w-px bg-line" />
          <CasinoChipAmount value={view.run.chips} />
        </div>
        <div className="ml-auto flex flex-wrap gap-2">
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
            {busy === "kickoff" ? "Kicking off…" : "KICK OFF"}
          </button>
        </div>
      </div>

      {error ? <ErrorBlock message={error} /> : null}

      <section className="grid gap-3 lg:grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)]">
        <div className="arcade-panel p-4">
          <div className="arcade-panel-strip">
            <span>{view.run.matchLabel}</span>
            <span className="text-[11px]">MATCHDAY BRIEFING</span>
          </div>
          <div className="mt-2 flex flex-wrap items-center gap-3">
            <span className="arcade-display text-[24px] font-black text-[#DBA74E]">
              {view.run.archetypeName}
            </span>
            <span className="arcade-display text-[18px] font-black text-[#C92A35]">VS</span>
            <span className="arcade-display text-[24px] font-black text-[#7C8D99]">
              {opponent?.name ?? "Unknown"}
            </span>
          </div>
          <div className="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-[13px] text-[#A0988A]">
            <span>XI OVR <b className="text-paper">{avgOverall}</b></span>
            <span>Opponent rating <b className="text-[#C92A35]">{(opponent?.rating ?? 0).toFixed(1)}</b></span>
            <span>Bench {bench.length}</span>
            <span>Torches {view.run.hearts}</span>
          </div>
          {opponent?.bossGimmick ? (
            <p className="mt-2 text-[13px] font-semibold text-[#DBA74E]">
              ☠ {opponent.bossTitle}: {opponent.bossGimmick}
            </p>
          ) : null}
          <p className="mt-2 text-[12px] text-[#A0988A]">
            <b className="text-[#7FC8B8]">{view.run.archetypePassiveName}</b> ·{" "}
            {view.run.archetypePassiveDescription}
          </p>
        </div>

        <div className="arcade-panel p-4">
          <div className="arcade-panel-strip arcade-panel-strip-cyan">
            <span>BLOOD BONDS ({view.bloodBonds.length})</span>
            <span className="text-[11px]">ADJACENT STARTER SYNERGIES</span>
          </div>
          {view.bloodBonds.length === 0 ? (
            <p className="mt-2 text-[12px] text-faint">
              No active bonds. Place linked classes adjacent or start 3+ countrymen together.
            </p>
          ) : (
            <div className="mt-2 flex flex-col gap-1.5">
              {view.bloodBonds.map((bond) => (
                <div key={bond.kind} className="rounded border border-[#4C8074]/50 bg-[#0E1A18] px-2 py-1.5">
                  <p className="text-[12px] font-bold text-[#7FC8B8]">🔗 {bond.name}</p>
                  <p className="text-[11px] text-[#A0988A]">{bond.description}</p>
                  <p className="text-[10px] text-muted">{bond.playerNames.join(" · ")}</p>
                </div>
              ))}
            </div>
          )}
        </div>
      </section>

      <section className="arcade-panel p-3">
        <div className="arcade-panel-strip arcade-panel-strip-cyan">
          <span>OPTIONAL BOUNTY CONTRACT</span>
          <span className="text-[11px]">PICK 0 OR 1 BEFORE KICK-OFF</span>
        </div>
        <div className="mt-2 grid gap-2 md:grid-cols-2">
          {view.bountyOffers.map((bounty, index) => {
            const selected = view.selectedBounty === bounty.id;
            return (
              <button
                key={bounty.id}
                type="button"
                onClick={() => void selectBounty(selected ? null : index)}
                className={cn(
                  "rounded border px-3 py-2 text-left",
                  selected
                    ? "border-[#B8873D] bg-[#241B0C]"
                    : "border-[#2D2930] bg-[#111014] hover:border-[#4D4550]",
                )}
              >
                <p className="text-[13px] font-bold text-[#DBA74E]">
                  {selected ? "✓ " : ""}
                  {bounty.name}
                </p>
                <p className="text-[12px] text-[#A0988A]">{bounty.description}</p>
                <p className="mt-1 text-[11px] text-[#7FC8B8]">
                  Reward: +{bounty.rewardCrowns} Crowns
                  {bounty.rewardTrinket ? ` + 1 ${bounty.rewardTrinket} Trinket` : ""}
                </p>
              </button>
            );
          })}
        </div>
      </section>

      <section className="grid gap-3 xl:grid-cols-[minmax(0,1.35fr)_minmax(280px,0.9fr)_minmax(300px,1fr)]">
        <div className="arcade-panel p-3">
          <div className="arcade-panel-strip arcade-panel-strip-cyan">
            <span>FORMATION · INTERACTIVE XI</span>
            <span className="text-[11px]">
              {selectedSlot !== null
                ? `SLOT ${formationSlots[selectedSlot]?.code ?? ""} SELECTED`
                : "CLICK A SLOT TO SWAP"}
            </span>
          </div>
          <CasinoTacticalPitch
            formation={view.tactics.formation}
            players={pitchPlayers}
            selectedSlotIndex={selectedSlot}
            onSelectSlot={selectPitchSlot}
          />
          <div className="mt-2 flex flex-wrap gap-1.5">
            {starters.map((player) => (
              <span key={player.id} title={player.name}>
                {player.class?.icon ?? "·"} {player.name.split(" ").pop()}{" "}
                {player.wound !== "healthy" ? <WoundBadge wound={player.wound} /> : null}
              </span>
            ))}
          </div>
        </div>

        <div className="arcade-panel flex min-h-0 flex-col p-3">
          <div className="arcade-panel-strip arcade-panel-strip-magenta">
            <span>BENCH · {bench.length}</span>
            <span className="text-[11px]">CLICK TO SWAP IN</span>
          </div>
          <div className="mt-2 flex max-h-[520px] flex-col gap-1.5 overflow-y-auto pr-1">
            {bench.map((player) => (
              <CasinoPlayerRow
                key={player.id}
                player={player}
                right={
                  selectedSlot !== null ? (
                    <span className="rounded bg-[#B8873D] px-1.5 py-0.5 text-[10px] font-black text-[#100D08]">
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
            </div>
            <div className="mt-2 grid gap-2">
              <TacticSelect
                label="Formation"
                value={view.tactics.formation}
                options={FORMATIONS.map((value) => ({ value, label: value }))}
                disabled={busy !== null}
                onChange={(value) => void applyTactics({ formation: value })}
              />
              <TacticSelect
                label="Mentality"
                value={view.tactics.mentality}
                options={MENTALITIES}
                disabled={busy !== null}
                onChange={(value) => void applyTactics({ mentality: value })}
              />
              <TacticSelect
                label="Passing"
                value={view.tactics.passing}
                options={PASSING}
                disabled={busy !== null}
                onChange={(value) => void applyTactics({ passing: value })}
              />
              <TacticSelect
                label="Pressing"
                value={view.tactics.pressing}
                options={PRESSING}
                disabled={busy !== null}
                onChange={(value) => void applyTactics({ pressing: value })}
              />
              <TacticSelect
                label="Marking"
                value={view.tactics.marking}
                options={MARKING}
                disabled={busy !== null}
                onChange={(value) => void applyTactics({ marking: value })}
              />
            </div>
          </div>

          <div className="arcade-panel p-3">
            <div className="arcade-panel-strip arcade-panel-strip-green">
              <span>TRINKET STASH ({view.trinketStash.length})</span>
            </div>
            <div className="mt-2 flex flex-col gap-2">
              <select
                value={equipTarget ?? ""}
                onChange={(event) => setEquipTarget(Number(event.target.value))}
                className="rounded border border-[#2D2930] bg-[#111014] px-2 py-1 text-[12px] text-paper"
              >
                {view.squad.map((player) => (
                  <option key={player.id} value={player.id}>
                    {player.name} ({player.class?.name ?? "Dreg"})
                  </option>
                ))}
              </select>
              {view.trinketStash.length === 0 ? (
                <p className="text-[12px] text-faint">Stash empty. Buy trinkets at the Tavern.</p>
              ) : (
                view.trinketStash.map((trinket, index) => (
                  <button
                    key={`${trinket.id}-${index}`}
                    type="button"
                    disabled={busy !== null || equipTarget === null}
                    onClick={() => void equipTrinket(trinket.id)}
                    className="rounded border border-[#2D2930] bg-[#111014] px-2 py-1.5 text-left text-[12px] hover:border-[#4C8074]"
                  >
                    <b className="text-paper">{trinket.icon} {trinket.name}</b>
                    <span className="ml-1 text-[10px] text-[#DBA74E]">{trinket.rarityLabel}</span>
                    <p className="text-[11px] text-[#A0988A]">{trinket.description}</p>
                  </button>
                ))
              )}
            </div>
          </div>

          <div className="arcade-panel p-3 text-[12px] text-[#A0988A]">
            <div className="arcade-panel-strip">
              <span>PRE-MATCH SQUAD</span>
            </div>
            <div className="mt-2 flex max-h-[220px] flex-col gap-1 overflow-y-auto">
              {starters.slice(0, 11).map((player) => (
                <div key={player.id} className="flex flex-col gap-0.5 rounded border border-[#242128] px-2 py-1">
                  <span className="flex items-center justify-between text-[12px] font-semibold text-paper">
                    <span>{player.position} {player.name}</span>
                    <span className="tabnum text-[#DBA74E]">{player.overall}</span>
                  </span>
                  <PlayerBadges player={player} />
                </div>
              ))}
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
    <div className={cn("flex flex-col gap-1", disabled && "opacity-60")}>
      <span className="text-[10px] font-bold uppercase tracking-[0.1em] text-faint">{label}</span>
      <div className="flex flex-wrap gap-1">
        {options.map((option) => (
          <button
            key={option.value}
            type="button"
            disabled={disabled}
            onClick={() => onChange(option.value)}
            className={cn("arcade-pill", value === option.value && "arcade-pill-active")}
          >
            {option.label}
          </button>
        ))}
      </div>
    </div>
  );
}
