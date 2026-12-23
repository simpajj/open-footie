import { useCallback, useEffect, useMemo, useState } from "react";

import { sfx } from "../audio/sfx";
import { commands } from "../bindings";
import { CasinoChipAmount, CasinoHearts } from "../components/CasinoBits";
import {
  CasinoTacticalPitch,
  getFormationSlots,
  type TacticalPitchPlayer,
} from "../components/CasinoTacticalPitch";
import { ErrorBlock, LoadingBlock } from "../components/ui";
import type { CasinoPlayer, CasinoRunView } from "../lib/models";
import { cn } from "../lib/format";
import { chaosError, chaosGlyph, grimCopy } from "../casino/chaosTheme";
import {
  bondBonus,
  normalizeClassId,
  portraitSubjectFromPlayer,
} from "../casino/chaosData";
import { ChaosPlayerCard } from "../casino/ChaosPlayerCard";
import { ChaosPortrait } from "../casino/ChaosPortrait";
import { ChaosTrinketFrame, ChaosTrinketIcon } from "../casino/ChaosIcons";

const FORMATIONS = ["4-4-2", "4-3-3", "3-5-2", "4-2-3-1"];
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
      setError(chaosError(cause));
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
      setError(chaosError(cause));
    } finally {
      setBusy(null);
    }
  };

  const selectPitchSlot = (slotIndex: number) => {
    if (!view || busy) return;
    if (selectedSlot === null) {
      setSelectedSlot(slotIndex);
      const starterId = view.starters[slotIndex];
      if (starterId !== undefined) setEquipTarget(starterId);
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
      sfx.unlock();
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
      onFinished(await commands.casinoFinishMatch());
    } catch (cause) {
      setError(chaosError(cause));
      setBusy(null);
    }
  };

  const equipTrinket = async (playerId: number, trinketId: string) => {
    if (!view || busy) return;
    setBusy("trinket");
    setError(null);
    try {
      sfx.casinoRecruit();
      const next = await commands.casinoEquipTrinket(playerId, trinketId);
      setView(next);
      setEquipTarget(playerId);
    } catch (cause) {
      setError(chaosError(cause));
    } finally {
      setBusy(null);
    }
  };

  const unequipTrinket = async (playerId: number) => {
    if (!view || busy) return;
    setBusy("trinket");
    setError(null);
    try {
      sfx.casinoFreeze();
      setView(await commands.casinoUnequipTrinket(playerId));
    } catch (cause) {
      setError(chaosError(cause));
    } finally {
      setBusy(null);
    }
  };

  const quickTrinket = (player: CasinoPlayer) => {
    if (!view || busy) return;
    if (player.trinket) {
      void unequipTrinket(player.id);
      return;
    }
    const first = view.trinketStash[0];
    if (first) void equipTrinket(player.id, first.id);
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
        age: player.age,
        nation: player.nation,
        classId: normalizeClassId(player.class?.id, player.class?.name),
        classIcon: player.class?.icon ?? null,
        classLabel: player.class?.name ?? null,
        isDreg: player.isDreg,
        wound: player.wound,
        stress: player.stress,
        scars: player.scars,
        resolveState: player.resolveState,
        trinketId: player.trinket?.id ?? null,
        trinketIcon: player.trinket?.icon ?? null,
        trinketName: player.trinket?.name ?? null,
        trinketRarity: player.trinket?.rarity ?? null,
        quirks: player.quirks,
        attributes: player.attributes,
      });
    }
    return result;
  }, [formationSlots, view]);

  const focusedPlayer = useMemo(() => {
    if (!view) return null;
    if (selectedSlot !== null) {
      const starterId = view.starters[selectedSlot];
      const starter = view.squad.find((player) => player.id === starterId);
      if (starter) return starter;
    }
    return view.squad.find((player) => player.id === equipTarget) ?? starters[0] ?? view.squad[0] ?? null;
  }, [equipTarget, selectedSlot, starters, view]);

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
        <button
          type="button"
          onClick={onBackToHub}
          className="arcade-btn arcade-btn-dark h-9 px-3 text-[12px]"
        >
          ← Hub
        </button>
        <div className="arcade-chip h-9 gap-2 px-3">
          <span className="arcade-display chaos-serif text-[13px] text-[#DBA74E]">
            {chaosGlyph(view.run.archetypeIcon)} {grimCopy(view.run.archetypeName)}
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
            <span>{shortMatchLabel(view.run.matchLabel)}</span>
            <span className="text-[11px]">MATCHDAY BRIEFING</span>
          </div>
          <div className="mt-2 flex flex-wrap items-center gap-3">
            <span className="arcade-display chaos-serif text-[24px] font-black text-[#DBA74E]">
              {grimCopy(view.run.archetypeName)}
            </span>
            <span className="arcade-display chaos-serif text-[18px] font-black text-[#C92A35]">VS</span>
            <span className="arcade-display chaos-serif text-[24px] font-black text-[#7C8D99]">
              {grimCopy(opponent?.name) || "Unknown"}
            </span>
          </div>
          <div className="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-[13px] text-[#A0988A]">
            <span>
              XI OVR <b className="text-paper">{avgOverall}</b>
            </span>
            <span>
              Opponent rating{" "}
              <b className="text-[#C92A35]">{(opponent?.rating ?? 0).toFixed(1)}</b>
            </span>
            <span>Bench {bench.length}</span>
            <span>Torches {view.run.hearts}</span>
          </div>
          {opponent?.bossGimmick ? (
            <p className="mt-2 text-[13px] font-semibold text-[#DBA74E]">
              ☠ {grimCopy(opponent.bossTitle)} · {grimCopy(opponent.bossGimmick)}
            </p>
          ) : null}
          <p className="mt-2 text-[12px] text-[#A0988A]">
            <b className="text-[#4C8074]">{grimCopy(view.run.archetypePassiveName)}</b> ·{" "}
            {grimCopy(view.run.archetypePassiveDescription)}
          </p>
        </div>

        <div className="arcade-panel p-4">
          <div className="arcade-panel-strip arcade-panel-strip-cyan">
            <span>BLOOD BONDS ({view.bloodBonds.length})</span>
            <span className="text-[11px]">ADJACENT STARTER SYNCHRONY</span>
          </div>
          {view.bloodBonds.length === 0 ? (
            <p className="mt-2 text-[12px] text-faint">
              No active bonds. Place linked Classes adjacent or start 3+ countrymen together.
            </p>
          ) : (
            <div className="mt-2 flex flex-col gap-1.5">
              {view.bloodBonds.map((bond) => {
                const bonus = bondBonus(bond.kind);
                return (
                  <div
                    key={bond.kind}
                    className="rounded border border-[#4C8074]/55 bg-[#0E1A18] px-2.5 py-1.5"
                  >
                    <p className="text-[12px] font-bold text-[#C6D9D2]">
                      {bond.name}{" "}
                      <span className="ml-1 font-sans text-[11px] font-semibold text-[#DBA74E]">
                        · {bonus.short}
                      </span>
                    </p>
                    <p className="text-[11px] text-[#A0988A]">{grimCopy(bond.description)}</p>
                    <p className="text-[10px] text-muted">{bond.playerNames.join(" · ")}</p>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </section>

      <section className="arcade-panel p-3">
        <div className="arcade-panel-strip arcade-panel-strip-gold">
          <span>OPTIONAL BOUNTY CONTRACT</span>
          <span className="text-[11px]">SEAL 0 OR 1 BEFORE KICK-OFF</span>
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
                  "rounded border px-3 py-2 text-left transition-colors",
                  selected
                    ? "chaos-bounty-sealed border-[#B8873D] bg-[#241B0C]"
                    : "border-[#2D2930] bg-[#111014] hover:border-[#4D4550]",
                )}
              >
                <p className="chaos-serif text-[13px] font-bold text-[#DBA74E]">
                  {selected ? "† " : ""}
                  {grimCopy(bounty.name)}
                </p>
                <p className="text-[12px] text-[#A0988A]">{grimCopy(bounty.description)}</p>
                <p className="mt-1 text-[12px] text-[#4C8074]">
                  Reward: +{bounty.rewardCrowns} Crowns
                  {bounty.rewardTrinket ? ` + 1 ${bounty.rewardTrinket} Relic` : ""}
                </p>
              </button>
            );
          })}
        </div>
      </section>

      <section className="grid gap-3 xl:grid-cols-[minmax(0,1.35fr)_minmax(300px,0.9fr)_minmax(330px,1fr)]">
        <div className="arcade-panel p-3">
          <div className="arcade-panel-strip arcade-panel-strip-cyan">
            <span>FORMATION · INTERACTIVE XI</span>
            <span className="text-[11px]">
              {selectedSlot !== null
                ? `SLOT ${formationSlots[selectedSlot]?.code ?? ""} SELECTED — CHOOSE A SWAP OR CLICK AGAIN`
                : "CLICK A PORTRAIT NODE TO SWAP"}
            </span>
          </div>
          <CasinoTacticalPitch
            formation={view.tactics.formation}
            players={pitchPlayers}
            bonds={view.bloodBonds}
            selectedSlotIndex={selectedSlot}
            onSelectSlot={selectPitchSlot}
          />
          <p className="mt-2 text-[12px] leading-snug text-[#A0988A]">
            Portrait nodes carry scars, Condition, Stress, Relics and a pulsing crimson ring at
            Death's Door. Glowing lines are active Blood Bonds between linked slots.
          </p>
          {starters.some((player) => player.wound === "wounded") ? (
            <p className="mt-2 border border-[#C92A35] bg-[#2A0B0E] px-2 py-1.5 text-[12px] font-bold text-[#F4D8D0]">
              ☠ DEATH'S DOOR IN THE XI — a Wounded starter can be claimed by the pitch. Swap or risk
              the grave before Kick Off.
            </p>
          ) : null}
        </div>

        <div className="arcade-panel flex min-h-0 flex-col p-3">
          <div className="arcade-panel-strip arcade-panel-strip-magenta">
            <span>BENCH · {bench.length}</span>
            <span className="text-[11px]">CLICK TO SWAP IN</span>
          </div>
          <div className="mt-2 flex max-h-[580px] flex-col gap-1.5 overflow-y-auto pr-1">
            {bench.map((player) => (
              <ChaosPlayerCard
                key={player.id}
                variant="compact"
                player={player}
                selected={equipTarget === player.id && selectedSlot === null}
                onClick={() => {
                  if (selectedSlot !== null) {
                    void swapBenchPlayer(player.id);
                  } else {
                    setEquipTarget(player.id);
                  }
                }}
                onTrinketClick={() => quickTrinket(player)}
                trinketDisabled={busy !== null}
                trinketActionLabel={player.trinket ? "Click to unequip" : "Click to equip first stash relic"}
                headerRight={
                  selectedSlot !== null ? (
                    <span className="rounded border border-[#0A0806] bg-[#B8873D] px-1.5 py-0.5 text-[10px] font-black text-[#100D08]">
                      SWAP IN
                    </span>
                  ) : undefined
                }
              />
            ))}
          </div>
        </div>

        <div className="flex flex-col gap-3">
          {focusedPlayer ? (
            <div className="arcade-panel p-3">
              <div className="arcade-panel-strip arcade-panel-strip-gold">
                <span>CAPTAIN'S DOSSIER</span>
                <span className="text-[11px]">
                  {focusedPlayer.isStarter ? "STARTER" : "BENCH"} · TARGET FOR RELICS
                </span>
              </div>
              <div className="mt-2">
                <ChaosPlayerCard
                  player={focusedPlayer}
                  selected
                  onClick={() => setEquipTarget(focusedPlayer.id)}
                  onTrinketClick={() => quickTrinket(focusedPlayer)}
                  trinketDisabled={busy !== null}
                  trinketActionLabel={
                    focusedPlayer.trinket
                      ? "Click to unequip"
                      : view.trinketStash[0]
                        ? `Click to equip ${view.trinketStash[0].name}`
                        : "Stash empty"
                  }
                />
              </div>
            </div>
          ) : null}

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
              <span>RELIC STASH ({view.trinketStash.length})</span>
              <span className="text-[11px]">1-CLICK BIND</span>
            </div>
            <div className="mt-2 flex flex-col gap-2">
              <div className="flex items-center gap-2">
                <span className="relative block h-[42px] w-[36px] shrink-0 overflow-hidden border border-[#0A0806] bg-black">
                  {focusedPlayer ? (
                    <ChaosPortrait
                      subject={portraitSubjectFromPlayer(focusedPlayer)}
                      className="h-full w-full"
                    />
                  ) : null}
                </span>
                <label className="min-w-0 flex-1 text-[11px] font-bold uppercase tracking-[0.08em] text-[#6E675F]">
                  Bind relic to
                  <select
                    value={equipTarget ?? ""}
                    onChange={(event) => setEquipTarget(Number(event.target.value))}
                    className="mt-1 w-full rounded border border-[#2D2930] bg-[#111014] px-2 py-1 text-[12px] font-semibold normal-case tracking-normal text-paper"
                  >
                    {view.squad.map((player) => (
                      <option key={player.id} value={player.id}>
                        {player.name} ({player.class?.name ?? "Dreg"})
                      </option>
                    ))}
                  </select>
                </label>
              </div>
              {view.trinketStash.length === 0 ? (
                <p className="text-[12px] text-faint">
                  Stash empty. Buy Relics at the Tavern or take them from Bosses.
                </p>
              ) : (
                <div className="flex max-h-[240px] flex-col gap-1.5 overflow-y-auto pr-1">
                  {view.trinketStash.map((trinket, index) => (
                    <button
                      key={`${trinket.id}-${index}`}
                      type="button"
                      disabled={busy !== null || equipTarget === null}
                      onClick={() => equipTarget !== null && void equipTrinket(equipTarget, trinket.id)}
                      className="flex items-start gap-2 rounded border border-[#2D2930] bg-[#111014] px-2 py-1.5 text-left transition-colors hover:border-[#B8873D]"
                    >
                      <ChaosTrinketFrame
                        rarity={trinket.rarity}
                        trinketId={trinket.id}
                        name={trinket.name}
                        size={34}
                      />
                      <span className="min-w-0 flex-1">
                        <span className="flex items-center gap-1.5">
                          <b className="truncate text-[12px] text-paper">{trinket.name}</b>
                          <span
                            className={cn(
                              "text-[10px] font-bold uppercase tracking-[0.06em]",
                              trinket.rarity === "boss"
                                ? "text-[#C9B5D8]"
                                : trinket.rarity === "rare"
                                  ? "text-[#DBA74E]"
                                  : "text-[#9E9689]",
                            )}
                          >
                            {trinket.rarityLabel}
                          </span>
                        </span>
                        <span className="block text-[11px] leading-snug text-[#A0988A]">
                          {grimCopy(trinket.description)}
                        </span>
                      </span>
                      <ChaosTrinketIcon trinketId={trinket.id} size={15} className="mt-1 text-[#B8873D]" />
                    </button>
                  ))}
                </div>
              )}
            </div>
          </div>
        </div>
      </section>
    </div>
  );
}

function shortMatchLabel(label: string): string {
  return grimCopy(label).replace(/\s*\/\s*15\b/, "");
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
