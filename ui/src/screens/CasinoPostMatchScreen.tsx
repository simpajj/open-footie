import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { sfx } from "../audio/sfx";
import { commands } from "../bindings";
import { CasinoChipAmount, CasinoHearts, CrownEmblem } from "../components/CasinoBits";
import { ErrorBlock, LoadingBlock } from "../components/ui";
import type { CasinoPlayer, CasinoRunView } from "../lib/models";
import { peekCachedCasinoRunView } from "../lib/casinoStore";
import { cn } from "../lib/format";
import {
  chaosError,
  chaosGlyph,
  grimCopy,
} from "../casino/chaosTheme";
import {
  ATTRIBUTE_LABELS,
  positionCoreAttributes,
  portraitSubjectFromFallen,
  portraitSubjectFromPlayer,
  trinketIdFromName,
} from "../casino/chaosData";
import { ChaosPlayerCard } from "../casino/ChaosPlayerCard";
import { ChaosPortrait } from "../casino/ChaosPortrait";
import {
  ChaosClassCrest,
  ChaosTrinketFrame,
  ChaosTrinketIcon,
  PadlockGlyph,
  SkullGlyph,
} from "../casino/ChaosIcons";

type AltarPact = "empower" | "awaken";

function useCountUp(target: number, duration = 720): number {
  const [value, setValue] = useState(target);
  useEffect(() => {
    let frame = 0;
    const start = performance.now();
    const tick = (now: number) => {
      const progress = Math.min(1, (now - start) / duration);
      const eased = 1 - Math.pow(1 - progress, 3);
      setValue(Math.round(target * eased));
      if (progress < 1) frame = window.requestAnimationFrame(tick);
    };
    frame = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(frame);
  }, [duration, target]);
  return value;
}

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
  const [altarPact, setAltarPact] = useState<AltarPact>("empower");
  const payoutSfxKeyRef = useRef<string | null>(null);

  const load = useCallback(async () => {
    const cached = peekCachedCasinoRunView();
    if (cached) {
      setView(cached);
      setCarePlayerId(cached.squad[0]?.id ?? null);
      setTrinketTargetId(
        cached.squad.find((player) => !player.trinket)?.id ?? cached.squad[0]?.id ?? null,
      );
      setDismissTargetId(cached.squad.find((player) => player.isDreg)?.id ?? cached.squad[0]?.id ?? null);
      setLoading(false);
      return;
    }
    try {
      const next = await commands.casinoPrepareMatch();
      setView(next);
      setCarePlayerId(next.squad[0]?.id ?? null);
      setTrinketTargetId(
        next.squad.find((player) => !player.trinket)?.id ?? next.squad[0]?.id ?? null,
      );
      setDismissTargetId(next.squad.find((player) => player.isDreg)?.id ?? next.squad[0]?.id ?? null);
    } catch (cause) {
      setError(chaosError(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const payoutTotal = useCountUp(view?.lastPayout?.total ?? 0);

  useEffect(() => {
    if (!view?.lastPayout) return;
    const key = `${view.lastMatch?.matchNumber ?? 0}:${view.lastPayout.total}:${view.chipsEarned}`;
    if (payoutSfxKeyRef.current === key) return;
    payoutSfxKeyRef.current = key;
    sfx.casinoPayoutTally();
  }, [view?.lastMatch?.matchNumber, view?.lastPayout, view?.chipsEarned]);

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
      if (
        trinketTargetId === null ||
        !next.squad.some((player) => player.id === trinketTargetId)
      ) {
        setTrinketTargetId(
          next.squad.find((player) => !player.trinket)?.id ?? next.squad[0]?.id ?? null,
        );
      }
      if (
        dismissTargetId === null ||
        !next.squad.some((player) => player.id === dismissTargetId)
      ) {
        setDismissTargetId(next.squad.find((player) => player.isDreg)?.id ?? next.squad[0]?.id ?? null);
      }
    } catch (cause) {
      setError(chaosError(cause));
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
      setError(chaosError(cause));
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
      setError(chaosError(cause));
      setBusy(null);
    }
  };

  const enterEndless = async () => {
    if (busy) return;
    setBusy("endless");
    setError(null);
    try {
      const next = await commands.casinoEnterEndless();
      setView(next);
    } catch (cause) {
      setError(chaosError(cause));
    } finally {
      setBusy(null);
    }
  };

  const hireRecruit = (index: number, dismissId: number | null) => {
    sfx.casinoRecruit();
    void mutate("hire", () => commands.casinoTavernHire(index, dismissId));
  };

  const freeze = (index: number) => {
    sfx.casinoFreeze();
    void mutate("freeze", () => commands.casinoTavernFreeze(index));
  };

  const refreshTavern = () => {
    sfx.casinoRecruit();
    void mutate("refresh", () => commands.casinoTavernRefresh());
  };

  const upgradeTavern = () => {
    sfx.casinoRecruit();
    void mutate("upgrade", () => commands.casinoTavernUpgrade());
  };

  const buyTrinket = (trinketId: string) => {
    sfx.casinoRecruit();
    void mutate("buy", () => commands.casinoBuyTrinket(trinketId));
  };

  const equipTrinket = (playerId: number, trinketId: string) => {
    sfx.casinoRecruit();
    void mutate("equip", () => commands.casinoEquipTrinket(playerId, trinketId));
  };

  const unequipTrinket = (playerId: number) => {
    sfx.casinoFreeze();
    void mutate("unequip", () => commands.casinoUnequipTrinket(playerId));
  };

  const quickTrinket = (player: CasinoPlayer) => {
    if (!view || busy) return;
    if (player.trinket) {
      unequipTrinket(player.id);
      return;
    }
    const first = view.trinketStash[0];
    if (first) equipTrinket(player.id, first.id);
  };

  const dismissPlayer = (playerId: number) => {
    sfx.casinoFreeze();
    void mutate("dismiss", () => commands.casinoTavernDismiss(playerId));
  };

  const treat = (treatment: "heal" | "calm" | "purge" | "relight_torch") => {
    if (!view || busy) return;
    if (treatment !== "relight_torch" && carePlayerId === null) return;
    sfx.casinoSurgeon();
    void mutate("surgeon", () =>
      commands.casinoSurgeonTreat(
        treatment === "relight_torch" ? null : carePlayerId,
        treatment,
      ),
    );
  };

  const sealPact = () => {
    if (!view || busy || carePlayerId === null) return;
    sfx.casinoAltarPact();
    void mutate("altar", () => commands.casinoBloodAltarPact(carePlayerId, altarPact));
  };

  const pickBossTrinket = (trinketId: string) => {
    sfx.casinoBondProc();
    void mutate("boss", () => commands.casinoPickBossTrinket(trinketId));
  };

  const selectedPlayer = useMemo(
    () => view?.squad.find((player) => player.id === carePlayerId) ?? null,
    [view, carePlayerId],
  );
  const trinketTarget = useMemo(
    () => view?.squad.find((player) => player.id === trinketTargetId) ?? null,
    [view, trinketTargetId],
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
        <button
          type="button"
          onClick={onBackToHub}
          className="arcade-btn arcade-btn-dark mt-3 h-9 px-3 text-[12px]"
        >
          ← Hub
        </button>
      </div>
    );
  }

  const squadFull = view.squad.length >= view.squadCap;
  const pendingBoss = view.pendingBossTrinkets.length > 0;
  const summary = view.lastMatch;
  const payout = view.lastPayout;
  const negativeQuirks = selectedPlayer?.quirks.filter((quirk) => !quirk.positive) ?? [];
  const healDisabled =
    busy !== null ||
    carePlayerId === null ||
    view.run.chips < view.surgeonHealCost ||
    selectedPlayer?.wound === "healthy";
  const calmDisabled =
    busy !== null ||
    carePlayerId === null ||
    view.run.chips < view.surgeonCalmCost ||
    (selectedPlayer?.stress ?? 0) === 0;
  const purgeDisabled =
    busy !== null ||
    carePlayerId === null ||
    view.run.chips < view.surgeonPurgeCost ||
    negativeQuirks.length === 0;
  const relightDisabled =
    busy !== null || !view.canRelightTorch || view.run.chips < view.surgeonRelightCost;
  const bloodCultDiscount = /blood\s*cult/i.test(view.run.archetypeName);
  const altarStress = bloodCultDiscount ? 20 : 35;
  const altarCoreAttrs = selectedPlayer
    ? positionCoreAttributes(selectedPlayer.position, selectedPlayer.positionGroup)
        .slice(0, 3)
        .map((attr) => ATTRIBUTE_LABELS[attr])
        .join(" · ")
    : "—";
  const altarAvailable = !view.altarUsedThisVisit && carePlayerId !== null && busy === null;
  const awakenDisabled = !altarAvailable || !selectedPlayer?.isDreg;
  const upgradeCost = view.tavernUpgradeCost;
  const freeUpgrade = view.tavernTier < 4 && upgradeCost === 0;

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
          {view.phase === "awaiting_endless_choice" ? (
            <>
              <button
                type="button"
                onClick={() => void bank()}
                disabled={busy !== null || pendingBoss}
                className="arcade-btn arcade-btn-gold h-10 px-4 text-[13px]"
              >
                {busy === "bank" ? "Banking…" : "Bank Victory"}
              </button>
              <button
                type="button"
                onClick={() => void enterEndless()}
                disabled={busy !== null || pendingBoss}
                className="arcade-btn arcade-btn-danger h-10 px-4 text-[13px]"
              >
                {busy === "endless" ? "Descending…" : "Enter Endless"}
              </button>
            </>
          ) : (
            <button
              type="button"
              onClick={() => void advance()}
              disabled={busy !== null || pendingBoss || view.phase !== "post_match"}
              className="arcade-btn arcade-btn-green h-10 px-5 text-[14px]"
            >
              {busy === "advance"
                ? "Advancing…"
                : pendingBoss
                  ? "Pick a Boss Relic first"
                  : "Advance to Next Match"}
            </button>
          )}
        </div>
      </div>

      {error ? <ErrorBlock message={error} /> : null}

      {view.phase === "awaiting_endless_choice" ? (
        <section className="arcade-panel arcade-panel-gold chaos-featured-frame p-4">
          <div className="arcade-panel-strip arcade-panel-strip-gold">
            <span>GAUNTLET CLEARED</span>
            <span className="text-[11px]">MATCH 15 / 15</span>
          </div>
          <div className="mt-3 flex flex-wrap items-center gap-4">
            <span className="chaos-serif text-[34px] leading-none text-[#DBA74E]">♛</span>
            <div className="min-w-0 flex-1">
              <h2 className="arcade-display chaos-serif text-[28px] font-black leading-none text-[#DBA74E]">
                CHAOS CHAMPION
              </h2>
              <p className="mt-1 text-[13px] text-[#A0988A]">
                {grimCopy(view.run.archetypeName)} conquered the 15-match gauntlet. Bank the run or
                carry this cursed squad into Endless.
              </p>
            </div>
            <div className="grid grid-cols-2 gap-2 text-[13px] sm:grid-cols-4">
              <LedgerStat label="Matches" value={view.run.matchesPlayed} />
              <LedgerStat label="Crowns Earned" value={view.chipsEarned} />
              <LedgerStat label="Dregs Awakened" value={view.dregsPromoted} />
              <LedgerStat label="Torches" value={view.run.hearts} />
            </div>
          </div>
        </section>
      ) : null}

      {pendingBoss ? (
        <section className="arcade-panel arcade-panel-gold chaos-featured-frame p-3">
          <div className="arcade-panel-strip arcade-panel-strip-gold">
            <span>BOSS RELIC · CLAIM 1 OF 3</span>
            <span className="text-[11px]">FREE DROP · CHOOSE BEFORE LEAVING CAMP</span>
          </div>
          <div className="mt-2 grid gap-2 md:grid-cols-3">
            {view.pendingBossTrinkets.map((trinket) => (
              <button
                key={trinket.id}
                type="button"
                disabled={busy !== null}
                onClick={() => pickBossTrinket(trinket.id)}
                className="flex items-start gap-3 rounded border border-[#B8873D]/60 bg-[#21180A] p-3 text-left transition-colors hover:border-[#DBA74E]"
              >
                <ChaosTrinketFrame
                  rarity={trinket.rarity}
                  trinketId={trinket.id}
                  name={trinket.name}
                  size={40}
                />
                <div className="min-w-0 flex-1">
                  <p className="chaos-serif text-[14px] font-bold text-[#DBA74E]">
                    {trinket.name}
                  </p>
                  <p className="text-[10px] uppercase tracking-[0.08em] text-[#A0988A]">
                    {trinket.rarityLabel} Relic
                  </p>
                  <p className="mt-1 text-[12px] leading-snug text-[#A0988A]">
                    {grimCopy(trinket.description)}
                  </p>
                </div>
              </button>
            ))}
          </div>
        </section>
      ) : null}

      {summary && payout ? (
        <section className="grid gap-3 lg:grid-cols-2">
          <div className="arcade-panel p-4">
            <div className="arcade-panel-strip">
              <span>THE SPOILS · {summary.isBoss ? "BOSS SLAIN" : "MATCH REPORT"}</span>
              <span className="text-[11px]">{summary.won ? "VICTORY" : "DEFEAT"}</span>
            </div>
            <div className="mt-2 flex flex-wrap items-center gap-3">
              <span className="arcade-display chaos-serif text-[24px] font-black text-[#DBA74E]">
                {summary.userGoals} – {summary.opponentGoals}
              </span>
              <span className="text-[13px] text-[#A0988A]">
                vs {grimCopy(summary.opponentName)}
                {summary.bossTitle ? ` · ${grimCopy(summary.bossTitle)}` : ""}
              </span>
              {summary.shootoutHome !== null && summary.shootoutHome !== undefined ? (
                <span className="rounded border border-[#B8873D]/50 bg-[#B8873D]/10 px-1.5 py-0.5 text-[11px] font-bold text-[#DBA74E]">
                  PENS {summary.shootoutHome}–{summary.shootoutAway ?? 0}
                </span>
              ) : null}
            </div>
            <div className="mt-2 grid grid-cols-2 gap-1 text-[13px] text-[#A0988A] sm:grid-cols-3">
              <span>
                Top scorer: <b className="text-paper">{grimCopy(summary.topScorerName)}</b> (
                {summary.topScorerGoals})
              </span>
              <span>
                Cards:{" "}
                <b className="text-paper">
                  {summary.userYellowCards}Y/{summary.userRedCards}R
                </b>
              </span>
              <span>
                Dreg starters: <b className="text-paper">{summary.dregStarters}</b>
              </span>
              <span>
                Resolve tests: <b className="text-[#DBA74E]">{summary.resolveTests}</b>
              </span>
              <span>
                Virtues: <b className="text-[#4C8074]">{summary.virtues}</b>
              </span>
              <span>
                Afflictions: <b className="text-[#C92A35]">{summary.afflictions}</b>
              </span>
              <span>
                Wounds: <b className="text-[#C92A35]">{summary.woundsInflicted}</b>
              </span>
              <span>
                Bounty:{" "}
                {summary.bountySelected ? (
                  <b className={summary.bountyCompleted ? "text-[#4C8074]" : "text-[#C92A35]"}>
                    {grimCopy(summary.bountySelected)} {summary.bountyCompleted ? "✓" : "✗"}
                  </b>
                ) : (
                  <b className="text-[#6E675F]">None</b>
                )}
              </span>
            </div>
            {summary.classProcs.length > 0 ? (
              <div className="mt-2 flex flex-wrap gap-1">
                {summary.classProcs.map((proc) => (
                  <span key={proc.classId} className="arcade-chip text-[11px]">
                    <ChaosClassCrest classId={proc.classId} size={13} />
                    {grimCopy(proc.className)} ×{proc.count}
                  </span>
                ))}
              </div>
            ) : null}
            {summary.bondProcs.length > 0 ? (
              <div className="mt-2 flex flex-wrap gap-1">
                {summary.bondProcs.map((proc) => (
                  <span key={proc.bondId} className="arcade-chip border-[#4C8074]/60 text-[11px]">
                    ⛓ {grimCopy(proc.bondName)} ×{proc.count}
                  </span>
                ))}
              </div>
            ) : null}
            {summary.claims.length > 0 ? (
              <div className="mt-2 rounded border border-[#C92A35]/60 bg-[#2A0E12] px-2 py-1.5 text-[12px] text-[#F4D8D0]">
                <p className="chaos-serif flex items-center gap-1 font-bold tracking-[0.06em]">
                  <SkullGlyph size={14} /> CLAIMED BY THE PITCH
                </p>
                {summary.claims.map((claim) => (
                  <p key={claim.playerId}>
                    {grimCopy(claim.name)} · {grimCopy(claim.className) || "Dreg"} · Match{" "}
                    {claim.matchNumber} — {grimCopy(claim.cause)}
                  </p>
                ))}
              </div>
            ) : null}
            {summary.bountySelected ? (
              <div
                className={cn(
                  "chaos-bounty-seal mt-3 flex items-center gap-2 border px-3 py-2",
                  summary.bountyCompleted
                    ? "chaos-bounty-seal-complete"
                    : "chaos-bounty-seal-broken",
                )}
              >
                <span className="inline-flex h-9 w-9 items-center justify-center rounded-full border-2 border-current text-[16px]">
                  {summary.bountyCompleted ? "†" : "✕"}
                </span>
                <div>
                  <p className="chaos-serif text-[12px] font-black uppercase tracking-[0.12em]">
                    {summary.bountyCompleted
                      ? "Bounty Contract Fulfilled"
                      : "Bounty Contract Broken"}
                  </p>
                  <p className="text-[11px] opacity-80">
                    {grimCopy(summary.bountySelected)}
                    {summary.bountyTrinket ? ` · Relic claimed: ${summary.bountyTrinket}` : ""}
                  </p>
                </div>
              </div>
            ) : null}
          </div>

          <div className="arcade-panel chaos-featured-frame p-4">
            <div className="arcade-panel-strip arcade-panel-strip-gold">
              <span>THE SPOILS · CROWN LEDGER</span>
              <span className="text-[11px]">IRON-STAMPED PAYOUT</span>
            </div>
            <div className="mt-2 grid gap-1 text-[13px] text-[#A0988A]">
              <PayoutRow label="Base Purse" value={payout.basePurse} />
              <PayoutRow label="Win Bonus" value={payout.winBonus} />
              <PayoutRow label="Goal Difference" value={payout.goalDiffBonus} />
              <PayoutRow label="Clean Sheet" value={payout.cleanSheetBonus} />
              <PayoutRow label="Boss Bounty" value={payout.bossBounty} />
              <PayoutRow label="Bounty Contract" value={payout.bountyBonus} />
              <PayoutRow label="Guild & Relic Bonus" value={payout.crownBonus} />
              <div className="mt-2 flex items-center justify-between border-t-2 border-[#2D2930] pt-2 text-[16px] font-bold text-[#DBA74E]">
                <span className="chaos-serif text-[15px] uppercase tracking-[0.1em]">Total</span>
                <span className="arcade-total-count tabnum">
                  +{payoutTotal.toLocaleString()}
                </span>
              </div>
            </div>
            {view.lastChallengesCompleted.length > 0 ? (
              <div className="mt-3 flex flex-col gap-1">
                {view.lastChallengesCompleted.map((challenge) => (
                  <p
                    key={challenge.id}
                    className="rounded border border-[#4C8074]/60 bg-[#0E1A18] px-2 py-1 text-[12px] text-[#C6D9D2]"
                  >
                    {chaosGlyph(challenge.icon)} Deed fulfilled: <b>{grimCopy(challenge.name)}</b> —{" "}
                    {grimCopy(challenge.rewardLabel)}
                  </p>
                ))}
              </div>
            ) : null}
          </div>
        </section>
      ) : null}

      {/* The Tavern Wagon */}
      <section className="arcade-panel p-3">
        <div className="chaos-tavern-header flex flex-wrap items-center justify-between gap-2 border-b border-[#2D2930] pb-2">
          <div className="min-w-0">
            <p className="chaos-serif text-[19px] font-black leading-none tracking-[0.08em] text-[#DBA74E]">
              TAVERN RENOWN TIER {view.tavernTier}
            </p>
            <p className="mt-1 text-[13px] text-[#A0988A]">
              {view.tavernTier >= 4
                ? "Peak renown. The wagon carries five sellswords with rare relics."
                : freeUpgrade
                  ? "Renown cost has decayed to nothing — the next upgrade is free."
                  : `Upgrade cost decays -70 Crowns per match · Current upgrade cost ${upgradeCost} Crowns`}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {freeUpgrade ? (
              <span className="chaos-free-upgrade chaos-serif">FREE UPGRADE</span>
            ) : null}
            <span className="arcade-chip border-[#B8873D]/60 text-[12px] text-[#DBA74E]">
              <CrownEmblem /> {upgradeCost} upgrade
            </span>
          </div>
        </div>

        <div className="mt-2 flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={
              busy !== null ||
              !view.canRefreshTavern ||
              view.run.chips < view.tavernRefreshCost
            }
            onClick={refreshTavern}
            className="arcade-btn arcade-btn-dark h-9 px-3 text-[12px]"
          >
            REFRESH TABLE ({view.tavernRefreshCost})
          </button>
          <button
            type="button"
            disabled={
              busy !== null ||
              view.tavernTier >= 4 ||
              view.run.chips < upgradeCost ||
              !view.canUpgradeTavern
            }
            onClick={upgradeTavern}
            className={cn(
              "arcade-btn h-9 px-3 text-[12px]",
              freeUpgrade ? "arcade-btn-gold" : "arcade-btn-dark",
            )}
          >
            {view.tavernTier >= 4
              ? "Tier 4 Reached"
              : freeUpgrade
                ? "Ascend Tier · FREE UPGRADE"
                : `Ascend Tier (${upgradeCost})`}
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

        <div className="mt-3 grid gap-2.5 sm:grid-cols-2 xl:grid-cols-4">
          {view.tavernRecruits.map((recruit, index) => {
            const player = recruit.player;
            const hireDisabled =
              busy !== null ||
              !recruit.affordable ||
              view.run.chips < recruit.fee ||
              (squadFull && dismissTargetId === null);
            return (
              <ChaosPlayerCard
                key={`${player.id}-${index}`}
                player={player}
                className={cn(recruit.locked && "chaos-recruit-frozen")}
                headerRight={
                  <span className="inline-flex items-center gap-1 border border-[#B8873D]/65 bg-[#17120A] px-2 py-0.5 text-[12px] font-bold tabnum text-[#DBA74E] shadow-[0_2px_0_#000]">
                    <CrownEmblem /> {recruit.fee}
                  </span>
                }
                footer={
                  <>
                    <button
                      type="button"
                      disabled={hireDisabled}
                      onClick={() => hireRecruit(index, squadFull ? dismissTargetId : null)}
                      className="chaos-wax-btn h-9 flex-1 px-3 text-[12px]"
                    >
                      {busy === "hire" ? "Binding…" : `HIRE · ${recruit.fee} Crowns`}
                    </button>
                    <button
                      type="button"
                      disabled={busy !== null}
                      onClick={() => freeze(index)}
                      title={recruit.locked ? "Unfreeze this recruit" : "Freeze this recruit with an iron padlock (0 Crowns)"}
                      className={cn(
                        "arcade-btn flex h-9 items-center gap-1 px-2 text-[11px]",
                        recruit.locked ? "arcade-btn-gold" : "arcade-btn-dark",
                      )}
                    >
                      <PadlockGlyph locked={recruit.locked} size={14} />
                      {recruit.locked ? "UNFREEZE" : "FREEZE"}
                    </button>
                  </>
                }
              />
            );
          })}
        </div>
      </section>

      <section className="grid gap-3 xl:grid-cols-[minmax(0,1.15fr)_minmax(0,0.85fr)]">
        <div className="flex flex-col gap-3">
          {/* Squad Roster */}
          <div className="arcade-panel p-3">
            <div className="arcade-panel-strip arcade-panel-strip-cyan">
              <span>SQUAD · {view.squad.length}/{view.squadCap}</span>
              <span className="text-[11px]">CLICK A CARD TO SELECT · CAPTAIN, SURGEON &amp; ALTAR</span>
            </div>
            <div className="mt-2 grid max-h-[440px] gap-1.5 overflow-y-auto pr-1 md:grid-cols-2">
              {view.squad.map((player) => (
                <div
                  key={player.id}
                  className={cn(
                    "rounded border p-1",
                    carePlayerId === player.id
                      ? "border-[#B8873D] bg-[#1C160C]"
                      : "border-transparent",
                  )}
                >
                  <ChaosPlayerCard
                    variant="compact"
                    player={player}
                    selected={carePlayerId === player.id}
                    onClick={() => {
                      setCarePlayerId(player.id);
                      setTrinketTargetId(player.id);
                      if (!player.isDreg) setAltarPact("empower");
                    }}
                    onTrinketClick={() => quickTrinket(player)}
                    trinketDisabled={busy !== null}
                    trinketActionLabel={
                      player.trinket ? "Click to unequip" : "Click to equip first stash relic"
                    }
                  />
                  <div className="mt-1 flex items-center justify-between gap-1 px-1">
                    <span className="text-[11px] text-[#6E675F]">
                      {player.isStarter ? "STARTER" : "BENCH"}
                      {player.matchesSurvived > 0 ? ` · ${player.matchesSurvived} matches survived` : ""}
                    </span>
                    <span className="flex items-center gap-1">
                      {player.trinket ? (
                        <button
                          type="button"
                          disabled={busy !== null}
                          onClick={() => unequipTrinket(player.id)}
                          className="arcade-btn arcade-btn-dark h-6 px-1.5 text-[10px]"
                        >
                          Unequip
                        </button>
                      ) : null}
                      {!player.isDreg && view.squad.length > 11 ? (
                        <button
                          type="button"
                          disabled={busy !== null}
                          onClick={() => dismissPlayer(player.id)}
                          className="arcade-btn arcade-btn-danger h-6 px-1.5 text-[10px]"
                        >
                          Dismiss
                        </button>
                      ) : null}
                    </span>
                  </div>
                </div>
              ))}
            </div>
          </div>

          {/* Relic Peddler & Stash */}
          <div className="arcade-panel p-3">
            <div className="arcade-panel-strip arcade-panel-strip-gold">
              <span>TRINKET PEDDLER · RELIC STASH</span>
              <span className="text-[11px]">2 ROTATING RELICS · 1-CLICK EQUIP</span>
            </div>
            <div className="mt-2 grid gap-2 md:grid-cols-2">
              {view.peddlerOffers.length === 0 ? (
                <p className="text-[12px] text-faint">Sold out until the next match.</p>
              ) : (
                view.peddlerOffers.map((offer) => (
                  <div
                    key={offer.trinket.id}
                    className="flex items-start gap-2 rounded border border-[#2D2930] bg-[#111014] p-2"
                  >
                    <ChaosTrinketFrame
                      rarity={offer.trinket.rarity}
                      trinketId={offer.trinket.id}
                      name={offer.trinket.name}
                      size={40}
                    />
                    <div className="min-w-0 flex-1">
                      <p className="text-[12px] font-bold text-paper">{offer.trinket.name}</p>
                      <p className="text-[11px] text-[#DBA74E]">
                        {offer.trinket.rarityLabel} · {offer.cost} Crowns
                      </p>
                      <p className="mt-1 text-[11px] leading-snug text-[#A0988A]">
                        {grimCopy(offer.trinket.description)}
                      </p>
                      <button
                        type="button"
                        disabled={busy !== null || !offer.affordable}
                        onClick={() => buyTrinket(offer.trinket.id)}
                        className="chaos-wax-btn mt-2 h-8 px-3 text-[11px]"
                      >
                        {busy === "buy" ? "Purchasing…" : `Buy Relic · ${offer.cost}`}
                      </button>
                    </div>
                  </div>
                ))
              )}
            </div>

            <div className="mt-3 border-t border-[#2D2930] pt-2">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="chaos-serif text-[12px] font-black tracking-[0.08em] text-[#DBA74E]">
                  RELIC STASH ({view.trinketStash.length})
                </span>
                <label className="flex items-center gap-1.5 text-[11px] text-[#A0988A]">
                  Bind to:
                  <select
                    value={trinketTargetId ?? ""}
                    onChange={(event) => setTrinketTargetId(Number(event.target.value))}
                    className="rounded border border-[#2D2930] bg-[#111014] px-2 py-1 text-[11px] text-paper"
                  >
                    {view.squad.map((player) => (
                      <option key={player.id} value={player.id}>
                        {player.name}
                        {player.trinket ? ` (replacing ${player.trinket.name})` : " (empty socket)"}
                      </option>
                    ))}
                  </select>
                </label>
              </div>
              {trinketTarget ? (
                <p className="mt-1 text-[11px] text-[#6E675F]">
                  {trinketTarget.name} currently carries{" "}
                  <b className="text-[#A0988A]">
                    {trinketTarget.trinket
                      ? `${trinketTarget.trinket.name} — ${grimCopy(trinketTarget.trinket.description)}`
                      : "no relic"}
                  </b>
                  .
                </p>
              ) : null}
              <div className="mt-1.5 flex max-h-[190px] flex-col gap-1.5 overflow-y-auto pr-1">
                {view.trinketStash.length === 0 ? (
                  <p className="text-[12px] text-faint">Stash empty.</p>
                ) : (
                  view.trinketStash.map((trinket, index) => (
                    <button
                      key={`${trinket.id}-${index}`}
                      type="button"
                      disabled={busy !== null || trinketTargetId === null}
                      onClick={() => trinketTargetId !== null && equipTrinket(trinketTargetId, trinket.id)}
                      title={`${trinket.name} (${trinket.rarityLabel}): ${grimCopy(trinket.description)}${
                        trinketTarget
                          ? ` — replaces ${
                              trinketTarget.trinket
                                ? `${trinketTarget.trinket.name}: ${grimCopy(trinketTarget.trinket.description)}`
                                : "an empty socket"
                            }`
                          : ""
                      }`}
                      className="flex items-start gap-2 rounded border border-[#2D2930] bg-[#111014] px-2 py-1.5 text-left transition-colors hover:border-[#B8873D]"
                    >
                      <ChaosTrinketFrame
                        rarity={trinket.rarity}
                        trinketId={trinket.id}
                        name={trinket.name}
                        size={32}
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
                      <ChaosTrinketIcon
                        trinketId={trinket.id}
                        size={15}
                        className="mt-1 text-[#B8873D]"
                      />
                    </button>
                  ))
                )}
              </div>
            </div>
          </div>
        </div>

        <div className="flex flex-col gap-3">
          {/* The Surgeon's Tent */}
          <div className="arcade-panel p-3">
            <div className="arcade-panel-strip arcade-panel-strip-green">
              <span>THE SURGEON'S TENT</span>
              <span className="text-[11px]">
                PATIENT: {selectedPlayer ? grimCopy(selectedPlayer.name) : "—"}
              </span>
            </div>
            {selectedPlayer ? (
              <div className="mt-2 grid gap-3 lg:grid-cols-[minmax(0,210px)_minmax(0,1fr)]">
                <div className="chaos-surgeon-portrait">
                  <ChaosPortrait
                    subject={portraitSubjectFromPlayer(selectedPlayer)}
                    size={210}
                    className="mx-auto"
                  />
                  <div className="mt-1.5 text-center">
                    <p className="chaos-serif text-[14px] font-black text-[#E6DFCE]">
                      {grimCopy(selectedPlayer.name)}
                    </p>
                    <p className="text-[12px] text-[#A0988A]">
                      {selectedPlayer.class?.name ?? "Dreg"} · {selectedPlayer.woundLabel} ·{" "}
                      {Math.round(selectedPlayer.stamina ?? 0)}% Condition
                    </p>
                  </div>
                </div>
                <div className="flex flex-col gap-2">
                  <div className="grid grid-cols-2 gap-2 text-[12px]">
                    <PreviewStat
                      label="Wound"
                      before={selectedPlayer.woundLabel}
                      after="Healthy"
                    />
                    <PreviewStat
                      label="Condition"
                      before={`${Math.round(selectedPlayer.stamina ?? 0)}%`}
                      after={`${Math.min(100, Math.round(selectedPlayer.stamina ?? 0) + 35)}%`}
                    />
                    <PreviewStat
                      label="Stress"
                      before={`${selectedPlayer.stress}`}
                      after={`${Math.max(0, selectedPlayer.stress - 50)}`}
                    />
                    <PreviewStat
                      label="Negative Quirks"
                      before={`${negativeQuirks.length}`}
                      after={`${Math.max(0, negativeQuirks.length - (negativeQuirks.length > 0 ? 1 : 0))}`}
                    />
                  </div>
                  <p className="text-[12px] leading-snug text-[#A0988A]">
                    Apothecary bench: select a patient from the squad roster, then apply a remedy.
                    Before → after state is previewed beside the bench.
                  </p>
                  <div className="grid gap-1.5 sm:grid-cols-2">
                    <button
                      type="button"
                      disabled={healDisabled}
                      onClick={() => treat("heal")}
                      className="arcade-btn arcade-btn-green h-10 px-2 text-[11px]"
                    >
                      Field Triage · {view.surgeonHealCost}
                    </button>
                    <button
                      type="button"
                      disabled={calmDisabled}
                      onClick={() => treat("calm")}
                      className="arcade-btn arcade-btn-dark h-10 px-2 text-[11px]"
                    >
                      Laudanum -50 · {view.surgeonCalmCost}
                    </button>
                    <button
                      type="button"
                      disabled={purgeDisabled}
                      onClick={() => treat("purge")}
                      className="arcade-btn arcade-btn-dark h-10 px-2 text-[11px]"
                    >
                      Quirk Purge · {view.surgeonPurgeCost}
                    </button>
                    <button
                      type="button"
                      disabled={relightDisabled}
                      onClick={() => treat("relight_torch")}
                      className="arcade-btn arcade-btn-gold h-10 px-2 text-[11px]"
                    >
                      Relight Torch · {view.surgeonRelightCost}
                    </button>
                  </div>
                </div>
              </div>
            ) : (
              <p className="mt-2 text-[12px] text-faint">Select a squad member above.</p>
            )}
          </div>

          {/* The Blood Altar */}
          <div className="arcade-panel p-3">
            <div className="arcade-panel-strip arcade-panel-strip-magenta">
              <span>THE BLOOD ALTAR</span>
              <span className="text-[11px]">
                {view.altarUsedThisVisit ? "FED THIS VISIT · MAX 1 PACT" : "MAX 1 PACT PER VISIT"}
              </span>
            </div>
            {selectedPlayer ? (
              <div className="mt-2">
                <div className="chaos-altar-ring mx-auto flex max-w-[360px] items-center justify-center p-4">
                  <div className="w-full max-w-[320px]">
                    <ChaosPlayerCard player={selectedPlayer} selected />
                  </div>
                </div>
                <div className="mt-3 grid gap-2">
                  <div className="grid grid-cols-2 gap-1.5">
                    <button
                      type="button"
                      onClick={() => setAltarPact("empower")}
                      disabled={view.altarUsedThisVisit || busy !== null}
                      className={cn(
                        "arcade-pill justify-center py-2 text-[12px]",
                        altarPact === "empower" && "arcade-pill-active",
                      )}
                    >
                      Empower
                    </button>
                    <button
                      type="button"
                      onClick={() => setAltarPact("awaken")}
                      disabled={view.altarUsedThisVisit || busy !== null || !selectedPlayer.isDreg}
                      className={cn(
                        "arcade-pill justify-center py-2 text-[12px]",
                        altarPact === "awaken" && "arcade-pill-active",
                      )}
                    >
                      Awaken Dreg
                    </button>
                  </div>
                  <div className="arcade-subpanel border-[#9E1F28]/60 px-3 py-2 text-[12px] leading-relaxed text-[#A0988A]">
                    {altarPact === "empower" ? (
                      <>
                        <p className="chaos-serif text-[12px] font-black uppercase tracking-[0.08em] text-[#C92A35]">
                          Pact Preview · Empower
                        </p>
                        <p className="mt-1">
                          <b className="text-[#E6DFCE]">{grimCopy(selectedPlayer.name)}</b> is carved
                          stronger: <b className="text-[#E6DFCE]">+3</b> to core attributes{" "}
                          <b className="text-[#DBA74E]">{altarCoreAttrs}</b>, gains{" "}
                          <b className="text-[#C92A35]">+{altarStress} Stress</b>, and receives a dark
                          Negative Quirk.
                        </p>
                        <p className="mt-1 text-[11px] text-[#6E675F]">
                          Current Stress {selectedPlayer.stress} →{" "}
                          {Math.min(100, selectedPlayer.stress + altarStress)}. Negative quirks{" "}
                          {negativeQuirks.length} → up to 2.
                        </p>
                      </>
                    ) : (
                      <>
                        <p className="chaos-serif text-[12px] font-black uppercase tracking-[0.08em] text-[#9A63BD]">
                          Pact Preview · Awaken Dreg
                        </p>
                        <p className="mt-1">
                          <b className="text-[#E6DFCE]">{grimCopy(selectedPlayer.name)}</b> will be
                          reborn with a random{" "}
                          <b className="text-[#DBA74E]">
                            {selectedPlayer.positionGroup === "GK"
                              ? "Goalkeeper"
                              : selectedPlayer.positionGroup === "DEF"
                                ? "Defensive"
                                : selectedPlayer.positionGroup === "MID"
                                  ? "Midfield"
                                  : "Attacking"}{" "}
                            Class
                          </b>
                          , gains <b className="text-[#C92A35]">+{altarStress} Stress</b>, and
                          receives a dark Negative Quirk.
                        </p>
                        <p className="mt-1 text-[11px] text-[#6E675F]">
                          Dregs awakened this run: {view.dregsPromoted}.
                        </p>
                      </>
                    )}
                  </div>
                  <button
                    type="button"
                    disabled={
                      busy !== null ||
                      view.altarUsedThisVisit ||
                      carePlayerId === null ||
                      (altarPact === "awaken" && awakenDisabled)
                    }
                    onClick={sealPact}
                    className="chaos-wax-btn h-11 px-4 text-[13px]"
                  >
                    {busy === "altar"
                      ? "The altar drinks…"
                      : view.altarUsedThisVisit
                        ? "THE ALTAR IS SATED THIS VISIT"
                        : altarPact === "empower"
                          ? "CONFIRM EMPOWER PACT"
                          : "CONFIRM AWAKENING"}
                  </button>
                </div>
              </div>
            ) : (
              <p className="mt-2 text-[12px] text-faint">Select a squad member above.</p>
            )}
          </div>
        </div>
      </section>

      {/* The Memorial Wall */}
      <section className="arcade-panel p-3">
        <div className="arcade-panel-strip">
          <span>THE MEMORIAL WALL ({view.memorial.length})</span>
          <span className="text-[11px]">CLAIMED BY THE PITCH · CARVED IN SLATE</span>
        </div>
        {view.memorial.length === 0 ? (
          <p className="mt-2 text-[12px] text-faint">
            No names carved yet. The wall waits in the dark.
          </p>
        ) : (
          <div className="mt-3 grid gap-3 md:grid-cols-2 xl:grid-cols-3">
            {view.memorial.map((fallen) => {
              const record = fallen as typeof fallen & {
                appearances?: number | null;
                goals?: number | null;
              };
              const classId = fallen.className;
              return (
                <article
                  key={`${fallen.playerId}-${fallen.matchNumber}`}
                  className="chaos-gravestone relative flex gap-3 p-3"
                >
                  <span className="relative block h-[118px] w-[100px] shrink-0 overflow-hidden border-2 border-[#0A0908] bg-[#0B0A09] shadow-[0_4px_0_rgba(0,0,0,0.9)]">
                    <ChaosPortrait
                      subject={portraitSubjectFromFallen(fallen)}
                      memorial
                      className="h-full w-full"
                    />
                  </span>
                  <div className="min-w-0 flex-1">
                    <p className="chaos-serif truncate text-[15px] font-black tracking-[0.05em] text-[#C7C0B0]">
                      {grimCopy(fallen.name)}
                    </p>
                    <p className="mt-0.5 flex items-center gap-1 text-[12px] text-[#9E9689]">
                      {classId ? (
                        <ChaosClassCrest classId={classId} size={14} className="text-[#B8873D]" />
                      ) : null}
                      {grimCopy(fallen.className) || "Dreg"} · {fallen.positionLabel}
                      {fallen.veteranStars > 0 ? ` · ${"★".repeat(fallen.veteranStars)}` : ""}
                    </p>
                    {fallen.trinketName ? (
                      <p className="mt-0.5 flex items-center gap-1 text-[11px] text-[#8F877A]">
                        <ChaosTrinketIcon
                          trinketId={trinketIdFromName(fallen.trinketName)}
                          size={12}
                        />
                        {grimCopy(fallen.trinketName)}
                      </p>
                    ) : null}
                    <div className="mt-2 grid grid-cols-2 gap-1 text-[11px]">
                      <span className="border border-[#2E2B26] bg-[#11100E] px-1.5 py-1 text-[#9E9689]">
                        APPEARANCES{" "}
                        <b className="float-right text-[#C7C0B0]">
                          {record.appearances ?? "—"}
                        </b>
                      </span>
                      <span className="border border-[#2E2B26] bg-[#11100E] px-1.5 py-1 text-[#9E9689]">
                        GOALS{" "}
                        <b className="float-right text-[#C7C0B0]">{record.goals ?? "—"}</b>
                      </span>
                    </div>
                    <p className="mt-2 text-[11px] leading-snug text-[#B5565D]">
                      Fell on Match {fallen.matchNumber} — {grimCopy(fallen.cause)}
                    </p>
                  </div>
                  <span className="chaos-gravestone-crack pointer-events-none absolute inset-0" aria-hidden />
                </article>
              );
            })}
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

function PreviewStat({
  label,
  before,
  after,
}: {
  label: string;
  before: string;
  after: string;
}) {
  const unchanged = before === after;
  return (
    <div className="rounded border border-[#2D2930] bg-[#0B0A0C] px-2 py-1.5">
      <p className="text-[10px] font-bold uppercase tracking-[0.08em] text-[#6E675F]">{label}</p>
      <p className="mt-0.5 flex items-center gap-1 text-[12px] font-bold text-[#E6DFCE]">
        <span className={unchanged ? "text-[#6E675F]" : "text-[#A0988A]"}>{before}</span>
        <span className="text-[#B8873D]">→</span>
        <span className={unchanged ? "text-[#6E675F]" : "text-[#4C8074]"}>{after}</span>
      </p>
    </div>
  );
}

function LedgerStat({ label, value }: { label: string; value: number }) {
  return (
    <div className="arcade-stat-tile px-2.5 py-1.5">
      <p className="text-[10px] font-bold uppercase tracking-[0.08em] text-faint">{label}</p>
      <p className="text-[15px] font-bold tabnum text-[#DBA74E]">{value.toLocaleString()}</p>
    </div>
  );
}
