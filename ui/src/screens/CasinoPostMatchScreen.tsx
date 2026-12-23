import { useCallback, useEffect, useMemo, useState } from "react";

import { commands } from "../bindings";
import {
  CasinoChipAmount,
  CasinoHearts,
  CasinoPlayerRow,
  PlayerBadges,
  WoundBadge,
} from "../components/CasinoBits";
import { ErrorBlock, LoadingBlock } from "../components/ui";
import type { CasinoRunView } from "../lib/models";
import { peekCachedCasinoRunView } from "../lib/casinoStore";
import { cn } from "../lib/format";

export function CasinoPostMatchScreen({
  onBackToHub,
  onNextMatch,
}: {
  onBackToHub: () => void;
  onNextMatch: () => void;
}) {
  const [view, setView] = useState<CasinoRunView | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [carePlayerId, setCarePlayerId] = useState<number | null>(null);
  const [trinketTargetId, setTrinketTargetId] = useState<number | null>(null);
  const [dismissTargetId, setDismissTargetId] = useState<number | null>(null);

  const load = useCallback(async () => {
    const cached = peekCachedCasinoRunView();
    if (cached) {
      setView(cached);
      setCarePlayerId(cached.squad[0]?.id ?? null);
      setTrinketTargetId(cached.squad.find((player) => !player.trinket)?.id ?? cached.squad[0]?.id ?? null);
      setDismissTargetId(cached.squad.find((player) => player.isDreg)?.id ?? cached.squad[0]?.id ?? null);
      setLoading(false);
      return;
    }
    try {
      const next = await commands.casinoPrepareMatch();
      setView(next);
      setCarePlayerId(next.squad[0]?.id ?? null);
      setTrinketTargetId(next.squad.find((player) => !player.trinket)?.id ?? next.squad[0]?.id ?? null);
      setDismissTargetId(next.squad.find((player) => player.isDreg)?.id ?? next.squad[0]?.id ?? null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const mutate = async (key: string, operation: () => Promise<CasinoRunView>) => {
    if (busy) return;
    setBusy(key);
    setError(null);
    try {
      const next = await operation();
      setView(next);
      if (carePlayerId === null || !next.squad.some((player) => player.id === carePlayerId)) {
        setCarePlayerId(next.squad[0]?.id ?? null);
      }
      if (trinketTargetId === null || !next.squad.some((player) => player.id === trinketTargetId)) {
        setTrinketTargetId(next.squad.find((player) => !player.trinket)?.id ?? next.squad[0]?.id ?? null);
      }
      if (dismissTargetId === null || !next.squad.some((player) => player.id === dismissTargetId)) {
        setDismissTargetId(next.squad.find((player) => player.isDreg)?.id ?? next.squad[0]?.id ?? null);
      }
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  const advance = async () => {
    if (busy) return;
    setBusy("advance");
    setError(null);
    try {
      await commands.casinoAdvanceNextMatch();
      onNextMatch();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      setBusy(null);
    }
  };

  const bank = async () => {
    if (busy) return;
    setBusy("bank");
    setError(null);
    try {
      await commands.casinoBankAndEnd();
      onBackToHub();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      setBusy(null);
    }
  };

  const enterEndless = async () => {
    if (busy) return;
    await mutate("endless", () => commands.casinoEnterEndless());
  };

  const selectedPlayer = useMemo(
    () => view?.squad.find((player) => player.id === carePlayerId) ?? null,
    [view, carePlayerId],
  );

  if (loading && !view) {
    return (
      <div className="mx-auto w-full max-w-[1520px] px-3 py-4 lg:px-6">
        <LoadingBlock label="Counting the dead and the Crowns" />
      </div>
    );
  }
  if (!view) {
    return (
      <div className="mx-auto w-full max-w-[1520px] px-3 py-4 lg:px-6">
        <ErrorBlock message={error ?? "Camp could not load."} />
        <button type="button" onClick={onBackToHub} className="arcade-btn arcade-btn-dark mt-3 h-9 px-3 text-[12px]">
          ← Hub
        </button>
      </div>
    );
  }

  const squadFull = view.squad.length >= view.squadCap;
  const pendingBoss = view.pendingBossTrinkets.length > 0;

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
          {view.phase === "awaiting_endless_choice" ? (
            <>
              <button
                type="button"
                onClick={() => void bank()}
                disabled={busy !== null || pendingBoss}
                className="arcade-btn arcade-btn-gold h-10 px-4 text-[13px]"
              >
                Bank Victory
              </button>
              <button
                type="button"
                onClick={() => void enterEndless()}
                disabled={busy !== null || pendingBoss}
                className="arcade-btn arcade-btn-dark h-10 px-4 text-[13px]"
              >
                Enter Endless
              </button>
            </>
          ) : (
            <button
              type="button"
              onClick={() => void advance()}
              disabled={busy !== null || pendingBoss || view.phase !== "post_match"}
              className="arcade-btn arcade-btn-green h-10 px-5 text-[14px]"
            >
              {busy === "advance" ? "Advancing…" : pendingBoss ? "Pick a Boss relic first" : "Advance to Next Match"}
            </button>
          )}
        </div>
      </div>

      {error ? <ErrorBlock message={error} /> : null}

      {pendingBoss ? (
        <section className="arcade-panel arcade-panel-gold p-3">
          <div className="arcade-panel-strip">
            <span>BOSS RELIC · PICK 1 OF 3</span>
            <span className="text-[11px]">FREE DROP</span>
          </div>
          <div className="mt-2 grid gap-2 md:grid-cols-3">
            {view.pendingBossTrinkets.map((trinket) => (
              <button
                key={trinket.id}
                type="button"
                disabled={busy !== null}
                onClick={() => void mutate("boss", () => commands.casinoPickBossTrinket(trinket.id))}
                className="rounded border border-[#B8873D]/60 bg-[#21180A] p-3 text-left hover:border-[#DBA74E]"
              >
                <p className="text-[14px] font-bold text-[#DBA74E]">
                  {trinket.icon} {trinket.name}
                </p>
                <p className="text-[10px] uppercase text-muted">{trinket.rarityLabel}</p>
                <p className="mt-1 text-[12px] text-[#A0988A]">{trinket.description}</p>
              </button>
            ))}
          </div>
        </section>
      ) : null}

      {view.lastMatch && view.lastPayout ? (
        <section className="grid gap-3 lg:grid-cols-2">
          <div className="arcade-panel p-4">
            <div className="arcade-panel-strip">
              <span>THE SPOILS · {view.lastMatch.isBoss ? "BOSS SLAIN" : "MATCH REPORT"}</span>
              <span className="text-[11px]">{view.lastMatch.won ? "VICTORY" : "DEFEAT"}</span>
            </div>
            <div className="mt-2 flex flex-wrap items-center gap-3">
              <span className="arcade-display text-[22px] font-black text-[#DBA74E]">
                {view.lastMatch.userGoals} – {view.lastMatch.opponentGoals}
              </span>
              <span className="text-[13px] text-[#A0988A]">
                vs {view.lastMatch.opponentName}
                {view.lastMatch.bossTitle ? ` · ${view.lastMatch.bossTitle}` : ""}
              </span>
            </div>
            <div className="mt-2 grid grid-cols-2 gap-1 text-[12px] text-[#A0988A] sm:grid-cols-3">
              <span>Top scorer: <b className="text-paper">{view.lastMatch.topScorerName}</b> ({view.lastMatch.topScorerGoals})</span>
              <span>Cards: <b className="text-paper">{view.lastMatch.userYellowCards}Y/{view.lastMatch.userRedCards}R</b></span>
              <span>Dreg starters: <b className="text-paper">{view.lastMatch.dregStarters}</b></span>
              <span>Resolve tests: <b className="text-[#DBA74E]">{view.lastMatch.resolveTests}</b></span>
              <span>Virtues: <b className="text-[#7FC8B8]">{view.lastMatch.virtues}</b></span>
              <span>Afflictions: <b className="text-[#C92A35]">{view.lastMatch.afflictions}</b></span>
              {view.lastMatch.bountySelected ? (
                <span>
                  Bounty:{" "}
                  <b className={view.lastMatch.bountyCompleted ? "text-[#7FC8B8]" : "text-[#C92A35]"}>
                    {view.lastMatch.bountySelected} {view.lastMatch.bountyCompleted ? "✓" : "✗"}
                  </b>
                </span>
              ) : null}
            </div>
            {view.lastMatch.classProcs.length > 0 ? (
              <div className="mt-2 flex flex-wrap gap-1">
                {view.lastMatch.classProcs.map((proc) => (
                  <span key={proc.classId} className="arcade-chip text-[11px]">
                    {proc.classIcon} {proc.className} ×{proc.count}
                  </span>
                ))}
              </div>
            ) : null}
            {view.lastMatch.claims.length > 0 ? (
              <div className="mt-2 rounded border border-[#C92A35]/60 bg-[#2A0E12] px-2 py-1.5 text-[12px] text-[#F4D8D0]">
                <p className="font-bold">☠ Claimed by the Pitch</p>
                {view.lastMatch.claims.map((claim) => (
                  <p key={claim.playerId}>
                    {claim.name} · {claim.className ?? "Dreg"} · Match {claim.matchNumber} — {claim.cause}
                  </p>
                ))}
              </div>
            ) : null}
          </div>

          <div className="arcade-panel p-4">
            <div className="arcade-panel-strip arcade-panel-strip-gold">
              <span>PAYOUT</span>
              <span className="text-[11px]">CROWNS</span>
            </div>
            <div className="mt-2 grid gap-1 text-[12px] text-[#A0988A]">
              <PayoutRow label="Base Purse" value={view.lastPayout.basePurse} />
              <PayoutRow label="Win Bonus" value={view.lastPayout.winBonus} />
              <PayoutRow label="Goal Difference" value={view.lastPayout.goalDiffBonus} />
              <PayoutRow label="Clean Sheet" value={view.lastPayout.cleanSheetBonus} />
              <PayoutRow label="Boss Bounty" value={view.lastPayout.bossBounty} />
              <PayoutRow label="Bounty Contract" value={view.lastPayout.bountyBonus} />
              <PayoutRow label="Guild & Trinket Bonus" value={view.lastPayout.crownBonus} />
              <div className="mt-1 flex items-center justify-between border-t border-[#2D2930] pt-1.5 text-[15px] font-bold text-[#DBA74E]">
                <span>Total</span>
                <span>+{view.lastPayout.total.toLocaleString()}</span>
              </div>
            </div>
            {view.lastChallengesCompleted.length > 0 ? (
              <div className="mt-3 flex flex-col gap-1">
                {view.lastChallengesCompleted.map((challenge) => (
                  <p key={challenge.id} className="rounded border border-[#4C8074]/60 bg-[#0E1A18] px-2 py-1 text-[12px] text-[#7FC8B8]">
                    {challenge.icon} Challenge fulfilled: <b>{challenge.name}</b> — {challenge.rewardLabel}
                  </p>
                ))}
              </div>
            ) : null}
          </div>
        </section>
      ) : null}

      <section className="arcade-panel p-3">
        <div className="arcade-panel-strip arcade-panel-strip-cyan">
          <span>FACE-UP TAVERN WAGON · TIER {view.tavernTier}</span>
          <span className="text-[11px]">
            Hire up to {view.squadCap} · Upgrade cost {view.tavernUpgradeCost} (decays 70/match)
          </span>
        </div>
        <div className="mt-2 flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={busy !== null || !view.canRefreshTavern || view.run.chips < view.tavernRefreshCost}
            onClick={() => void mutate("refresh", () => commands.casinoTavernRefresh())}
            className="arcade-btn arcade-btn-dark h-9 px-3 text-[12px]"
          >
            Refresh Wagon ({view.tavernRefreshCost})
          </button>
          <button
            type="button"
            disabled={busy !== null || view.tavernTier >= 4 || view.run.chips < view.tavernUpgradeCost}
            onClick={() => void mutate("upgrade", () => commands.casinoTavernUpgrade())}
            className="arcade-btn arcade-btn-gold h-9 px-3 text-[12px]"
          >
            {view.tavernTier >= 4 ? "Tier 4 Reached" : `Upgrade Tier (${view.tavernUpgradeCost})`}
          </button>
          {squadFull ? (
            <label className="ml-auto flex items-center gap-1.5 text-[12px] text-[#A0988A]">
              Dismiss when hiring:
              <select
                value={dismissTargetId ?? ""}
                onChange={(event) => setDismissTargetId(Number(event.target.value))}
                className="rounded border border-[#2D2930] bg-[#111014] px-2 py-1 text-paper"
              >
                {view.squad.map((player) => (
                  <option key={player.id} value={player.id}>
                    {player.name} ({player.overall})
                  </option>
                ))}
              </select>
            </label>
          ) : null}
        </div>
        <div className="mt-3 grid gap-2 lg:grid-cols-2">
          {view.tavernRecruits.map((recruit, index) => {
            const player = recruit.player;
            return (
              <article
                key={`${player.id}-${index}`}
                className={cn(
                  "rounded border p-3",
                  recruit.locked
                    ? "border-[#B8873D]/70 bg-[#1D160B]"
                    : "border-[#2D2930] bg-[#111014]",
                )}
              >
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <p className="text-[14px] font-bold text-paper">
                      {player.position} · {player.name}{" "}
                      <span className="tabnum text-[#DBA74E]">{player.overall}</span>
                    </p>
                    <p className="text-[11px] text-[#A0988A]">
                      {player.age}y · {player.nation} · {player.class?.icon} {player.class?.name ?? "Dreg"}
                    </p>
                  </div>
                  <span className="arcade-chip border-[#B8873D]/60 text-[#DBA74E]">{recruit.fee} Crowns</span>
                </div>
                {player.class ? (
                  <p className="mt-1 text-[11px] text-[#7FC8B8]">{player.class.description}</p>
                ) : null}
                <div className="mt-2 flex flex-wrap items-center gap-1">
                  <PlayerBadges player={player} />
                  <WoundBadge wound={player.wound} />
                </div>
                <div className="mt-2 grid grid-cols-5 gap-1 text-[10px] text-[#A0988A]">
                  <StatMini label="FIN" value={player.attributes.finishing} />
                  <StatMini label="PAS" value={player.attributes.passing} />
                  <StatMini label="DRI" value={player.attributes.dribbling} />
                  <StatMini label="TAC" value={player.attributes.tackling} />
                  <StatMini label="MAR" value={player.attributes.marking} />
                  <StatMini label="CRO" value={player.attributes.crossing} />
                  <StatMini label="GK" value={player.attributes.goalkeeping} />
                  <StatMini label="DEC" value={player.attributes.decisions} />
                  <StatMini label="VIS" value={player.attributes.vision} />
                  <StatMini label="COM" value={player.attributes.composure} />
                  <StatMini label="PAC" value={player.attributes.pace} />
                  <StatMini label="STA" value={player.attributes.stamina} />
                </div>
                <div className="mt-2 flex flex-wrap gap-2">
                  <button
                    type="button"
                    disabled={busy !== null || !recruit.affordable || (squadFull && dismissTargetId === null)}
                    onClick={() =>
                      void mutate("hire", () =>
                        commands.casinoTavernHire(index, squadFull ? dismissTargetId : null),
                      )
                    }
                    className="arcade-btn arcade-btn-green h-8 px-3 text-[11px]"
                  >
                    Hire
                  </button>
                  <button
                    type="button"
                    disabled={busy !== null}
                    onClick={() => void mutate("freeze", () => commands.casinoTavernFreeze(index))}
                    className="arcade-btn arcade-btn-dark h-8 px-3 text-[11px]"
                  >
                    {recruit.locked ? "Unfreeze" : "Freeze (0)"}
                  </button>
                </div>
              </article>
            );
          })}
        </div>
      </section>

      <section className="grid gap-3 xl:grid-cols-[minmax(0,1.1fr)_minmax(0,0.9fr)]">
        <div className="arcade-panel p-3">
          <div className="arcade-panel-strip arcade-panel-strip-cyan">
            <span>SQUAD · {view.squad.length}/{view.squadCap}</span>
            <span className="text-[11px]">CLASS · WOUND · STRESS · TRINKET</span>
          </div>
          <div className="mt-2 flex max-h-[300px] flex-col gap-1.5 overflow-y-auto pr-1">
            {view.squad.map((player) => (
              <CasinoPlayerRow
                key={player.id}
                player={player}
                right={
                  <span className="flex items-center gap-1">
                    {player.trinket ? (
                      <button
                        type="button"
                        disabled={busy !== null}
                        onClick={() => void mutate("unequip", () => commands.casinoUnequipTrinket(player.id))}
                        className="arcade-btn arcade-btn-dark h-7 px-2 text-[10px]"
                      >
                        Unequip
                      </button>
                    ) : null}
                    {!player.isDreg && view.squad.length > 11 ? (
                      <button
                        type="button"
                        disabled={busy !== null}
                        onClick={() => void mutate("dismiss", () => commands.casinoTavernDismiss(player.id))}
                        className="arcade-btn arcade-btn-danger h-7 px-2 text-[10px]"
                      >
                        Dismiss
                      </button>
                    ) : null}
                  </span>
                }
              />
            ))}
          </div>
        </div>

        <div className="flex flex-col gap-3">
          <div className="arcade-panel p-3">
            <div className="arcade-panel-strip">
              <span>TRINKET PEDDLER</span>
              <span className="text-[11px]">2 ROTATING TRINKETS</span>
            </div>
            <div className="mt-2 grid gap-2 md:grid-cols-2">
              {view.peddlerOffers.length === 0 ? (
                <p className="text-[12px] text-faint">Sold out until next week.</p>
              ) : (
                view.peddlerOffers.map((offer) => (
                  <button
                    key={offer.trinket.id}
                    type="button"
                    disabled={busy !== null || !offer.affordable}
                    onClick={() => void mutate("buy", () => commands.casinoBuyTrinket(offer.trinket.id))}
                    className="rounded border border-[#2D2930] bg-[#111014] p-2 text-left hover:border-[#B8873D]"
                  >
                    <p className="text-[12px] font-bold text-paper">
                      {offer.trinket.icon} {offer.trinket.name}
                    </p>
                    <p className="text-[10px] text-[#DBA74E]">{offer.trinket.rarityLabel} · {offer.cost} Crowns</p>
                    <p className="mt-1 text-[11px] text-[#A0988A]">{offer.trinket.description}</p>
                  </button>
                ))
              )}
            </div>
            <div className="mt-3 border-t border-[#2D2930] pt-2">
              <div className="flex items-center justify-between gap-2">
                <span className="text-[11px] font-bold text-[#DBA74E]">
                  STASH ({view.trinketStash.length})
                </span>
                <select
                  value={trinketTargetId ?? ""}
                  onChange={(event) => setTrinketTargetId(Number(event.target.value))}
                  className="rounded border border-[#2D2930] bg-[#111014] px-2 py-1 text-[11px] text-paper"
                >
                  {view.squad.map((player) => (
                    <option key={player.id} value={player.id}>
                      Equip to: {player.name}
                    </option>
                  ))}
                </select>
              </div>
              <div className="mt-1.5 flex max-h-[140px] flex-col gap-1 overflow-y-auto">
                {view.trinketStash.length === 0 ? (
                  <p className="text-[11px] text-faint">Stash empty.</p>
                ) : (
                  view.trinketStash.map((trinket, index) => (
                    <button
                      key={`${trinket.id}-${index}`}
                      type="button"
                      disabled={busy !== null || trinketTargetId === null}
                      onClick={() =>
                        void mutate("equip", () =>
                          commands.casinoEquipTrinket(trinketTargetId ?? 0, trinket.id),
                        )
                      }
                      className="rounded border border-[#2D2930] bg-[#111014] px-2 py-1 text-left text-[11px] hover:border-[#4C8074]"
                    >
                      <b className="text-paper">{trinket.icon} {trinket.name}</b>{" "}
                      <span className="text-[#DBA74E]">{trinket.rarityLabel}</span>
                      <p className="text-[10px] text-[#A0988A]">{trinket.description}</p>
                    </button>
                  ))
                )}
              </div>
            </div>
          </div>

          <div className="arcade-panel p-3">
            <div className="arcade-panel-strip arcade-panel-strip-green">
              <span>THE SURGEON'S TENT</span>
              <span className="text-[11px]">PATIENT: {selectedPlayer?.name ?? "—"}</span>
            </div>
            <select
              value={carePlayerId ?? ""}
              onChange={(event) => setCarePlayerId(Number(event.target.value))}
              className="mt-2 w-full rounded border border-[#2D2930] bg-[#111014] px-2 py-1.5 text-[12px] text-paper"
            >
              {view.squad.map((player) => (
                <option key={player.id} value={player.id}>
                  {player.name} · {player.class?.name ?? "Dreg"} · STA {Math.round(player.stamina ?? 0)}% · STR{" "}
                  {player.stress} · {player.woundLabel}
                </option>
              ))}
            </select>
            <div className="mt-2 grid gap-1.5 sm:grid-cols-2">
              <button
                type="button"
                disabled={busy !== null || carePlayerId === null || view.run.chips < view.surgeonHealCost || selectedPlayer?.wound === "healthy"}
                onClick={() =>
                  void mutate("heal", () =>
                    commands.casinoSurgeonTreat(carePlayerId, "heal"),
                  )
                }
                className="arcade-btn arcade-btn-dark h-9 px-2 text-[11px]"
              >
                Mend Wounds ({view.surgeonHealCost})
              </button>
              <button
                type="button"
                disabled={busy !== null || carePlayerId === null || view.run.chips < view.surgeonCalmCost || (selectedPlayer?.stress ?? 0) === 0}
                onClick={() =>
                  void mutate("calm", () =>
                    commands.casinoSurgeonTreat(carePlayerId, "calm"),
                  )
                }
                className="arcade-btn arcade-btn-dark h-9 px-2 text-[11px]"
              >
                Calm Stress -50 ({view.surgeonCalmCost})
              </button>
              <button
                type="button"
                disabled={busy !== null || carePlayerId === null || view.run.chips < view.surgeonPurgeCost}
                onClick={() =>
                  void mutate("purge", () =>
                    commands.casinoSurgeonTreat(carePlayerId, "purge"),
                  )
                }
                className="arcade-btn arcade-btn-dark h-9 px-2 text-[11px]"
              >
                Purge Negative Quirk ({view.surgeonPurgeCost})
              </button>
              <button
                type="button"
                disabled={busy !== null || !view.canRelightTorch || view.run.chips < view.surgeonRelightCost}
                onClick={() =>
                  void mutate("relight", () =>
                    commands.casinoSurgeonTreat(null, "relight_torch"),
                  )
                }
                className="arcade-btn arcade-btn-gold h-9 px-2 text-[11px]"
              >
                Relight Torch ({view.surgeonRelightCost})
              </button>
            </div>
          </div>

          <div className="arcade-panel p-3">
            <div className="arcade-panel-strip arcade-panel-strip-magenta">
              <span>THE BLOOD ALTAR</span>
              <span className="text-[11px]">
                {view.altarUsedThisVisit ? "FED THIS VISIT" : "MAX 1 PACT PER VISIT"}
              </span>
            </div>
            <p className="mt-2 text-[11px] text-[#A0988A]">
              Patient: <b className="text-paper">{selectedPlayer?.name ?? "—"}</b>.
              Empower: +3 to 3 core attrs, +35 Stress, dark quirk. Awaken: grant a Class to a Dreg.
            </p>
            <div className="mt-2 flex flex-wrap gap-2">
              <button
                type="button"
                disabled={busy !== null || carePlayerId === null || view.altarUsedThisVisit}
                onClick={() =>
                  void mutate("altar", () =>
                    commands.casinoBloodAltarPact(carePlayerId ?? 0, "empower"),
                  )
                }
                className="arcade-btn arcade-btn-danger h-9 px-3 text-[11px]"
              >
                Empower
              </button>
              <button
                type="button"
                disabled={busy !== null || carePlayerId === null || view.altarUsedThisVisit || !selectedPlayer?.isDreg}
                onClick={() =>
                  void mutate("altar", () =>
                    commands.casinoBloodAltarPact(carePlayerId ?? 0, "awaken"),
                  )
                }
                className="arcade-btn arcade-btn-gold h-9 px-3 text-[11px]"
              >
                Awaken Dreg
              </button>
            </div>
          </div>
        </div>
      </section>

      <section className="arcade-panel p-3">
        <div className="arcade-panel-strip">
          <span>MEMORIAL LEDGER ({view.memorial.length})</span>
          <span className="text-[11px]">CLAIMED BY THE PITCH</span>
        </div>
        {view.memorial.length === 0 ? (
          <p className="mt-2 text-[12px] text-faint">No one has been claimed… yet.</p>
        ) : (
          <div className="mt-2 grid gap-1.5 md:grid-cols-2 xl:grid-cols-3">
            {view.memorial.map((fallen) => (
              <div key={`${fallen.playerId}-${fallen.matchNumber}`} className="rounded border border-[#3A2024] bg-[#160A0C] px-3 py-2 text-[12px]">
                <p className="font-bold text-[#EAD3CD]">
                  ☠ {fallen.name} <span className="text-[10px] text-muted">{fallen.positionLabel}</span>
                </p>
                <p className="text-[11px] text-[#A0988A]">
                  {fallen.className ?? "Dreg"}
                  {fallen.trinketName ? ` · ${fallen.trinketName}` : ""} · {fallen.veteranStars}★
                </p>
                <p className="text-[11px] text-[#C92A35]">
                  Match {fallen.matchNumber} — {fallen.cause}
                </p>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}

function PayoutRow({ label, value }: { label: string; value: number }) {
  return (
    <div className="flex items-center justify-between">
      <span>{label}</span>
      <span className="tabnum text-paper">+{value.toLocaleString()}</span>
    </div>
  );
}

function StatMini({ label, value }: { label: string; value: number }) {
  return (
    <span className="flex items-center justify-between rounded bg-black/30 px-1 py-0.5">
      <span>{label}</span>
      <b className="text-paper">{value}</b>
    </span>
  );
}
