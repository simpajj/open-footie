import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { sfx } from "../audio/sfx";
import { commands } from "../bindings";
import {
  CasinoChipAmount,
  CasinoHearts,
  CasinoPlayerRow,
  PerkBadge,
  RARITY_CLASS,
  RARITY_TEXT,
} from "../components/CasinoBits";
import { ErrorBlock, LoadingBlock } from "../components/ui";
import type { CasinoRunView, CasinoPlayer } from "../lib/models";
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
  const [showPayout, setShowPayout] = useState(false);
  const [mutationPlayerId, setMutationPlayerId] = useState<number | null>(null);
  const [clinicPlayerId, setClinicPlayerId] = useState<number | null>(null);
  const [insuredSpin, setInsuredSpin] = useState(false);
  const [spinning, setSpinning] = useState(false);
  const countedTotal = useCountUp(view?.lastPayout?.total ?? 0);
  const payoutSfxKeyRef = useRef<string | null>(null);
  const packSfxKeyRef = useRef<string | null>(null);

  const load = useCallback(async () => {
    const cached = peekCachedCasinoRunView();
    if (cached) {
      setView(cached);
      setShowPayout(Boolean(cached.lastPayout));
      setMutationPlayerId(cached.squad[0]?.id ?? null);
      setClinicPlayerId(cached.squad[0]?.id ?? null);
      setLoading(false);
      return;
    }
    try {
      const next = await commands.casinoPrepareMatch();
      setView(next);
      setShowPayout(Boolean(next.lastPayout));
      setMutationPlayerId(next.squad[0]?.id ?? null);
      setClinicPlayerId(next.squad[0]?.id ?? null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    if (!showPayout || !view?.lastPayout) return;
    const key = `${view.lastMatch?.matchNumber ?? 0}:${view.lastPayout.total}`;
    if (payoutSfxKeyRef.current === key) return;
    payoutSfxKeyRef.current = key;
    sfx.casinoPayoutTally();
  }, [showPayout, view]);

  useEffect(() => {
    const pack = view?.pendingPack;
    if (!pack) {
      packSfxKeyRef.current = null;
      return;
    }
    const key = `${pack.tier}:${pack.players.map((entry) => entry.player.id).join("-")}`;
    if (packSfxKeyRef.current === key) return;
    packSfxKeyRef.current = key;
    sfx.casinoPackReveal();
  }, [view?.pendingPack]);

  const mutate = async (
    key: string,
    operation: () => Promise<CasinoRunView>,
  ) => {
    if (busy) return;
    setBusy(key);
    setError(null);
    try {
      const next = await operation();
      setView(next);
      if (!mutationPlayerId && next.squad[0]) setMutationPlayerId(next.squad[0].id);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  const spinMutation = async () => {
    if (!view || mutationPlayerId === null || spinning) return;
    setSpinning(true);
    setError(null);
    try {
      sfx.casinoWheelSpin();
      // Let the wheel animation breathe before showing the RNGezus verdict.
      await new Promise((resolve) => window.setTimeout(resolve, 520));
      const next = insuredSpin
        ? await commands.casinoSpinMutationInsured(mutationPlayerId)
        : await commands.casinoSpinMutation(mutationPlayerId);
      setView(next);
      sfx.casinoWheelResult(next.lastMutation?.outcome === "cursed_knees");
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSpinning(false);
    }
  };

  const nextMatch = async () => {
    if (busy) return;
    setBusy("next");
    setError(null);
    try {
      await commands.casinoAdvanceNextMatch();
      onNextMatch();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      setBusy(null);
    }
  };

  const bankVictory = async () => {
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

  const enterEndless = () =>
    mutate("endless", () => commands.casinoEnterEndless());

  const selectedPlayer = useMemo<CasinoPlayer | null>(
    () => view?.squad.find((player) => player.id === mutationPlayerId) ?? null,
    [mutationPlayerId, view],
  );
  const clinicPlayer = useMemo<CasinoPlayer | null>(
    () => view?.squad.find((player) => player.id === clinicPlayerId) ?? null,
    [clinicPlayerId, view],
  );
  const selectedHasCurse =
    selectedPlayer !== null &&
    ((selectedPlayer.maxStamina ?? 100) < 99.5 ||
      selectedPlayer.mutationLabel === "Cursed Knees");
  const upgradeablePerks = useMemo(
    () =>
      (view?.perks ?? []).filter(
        (badge) => badge.maxLevel > 1 && badge.level < badge.maxLevel,
      ),
    [view],
  );

  if (loading && !view) {
    return (
      <div className="mx-auto w-full max-w-[1520px] px-3 py-4 lg:px-6">
        <LoadingBlock label="Counting the Chips" />
      </div>
    );
  }

  if (!view) {
    return (
      <div className="mx-auto w-full max-w-[1520px] px-3 py-4 lg:px-6">
        <ErrorBlock message={error ?? "Post-match view could not load."} />
        <button
          type="button"
          onClick={onBackToHub}
          className="arcade-btn arcade-btn-dark mt-3 h-9 px-3 text-[12px]"
        >
          ← Back to Casino Hub
        </button>
      </div>
    );
  }

  const payout = view.lastPayout;
  const summary = view.lastMatch;
  const canReroll =
    view.canReroll && (view.rerollFree || view.run.chips >= view.rerollCost);
  const pendingPack = view.pendingPack;

  return (
    <div className="casino-arcade relative mx-auto flex h-full min-h-0 w-full max-w-[1520px] flex-col gap-3 overflow-y-auto px-3 py-3 sm:px-4 lg:px-6 lg:py-4">
      <header className="arcade-panel flex shrink-0 flex-wrap items-center gap-3 px-4 py-3">
        <div className="min-w-0 flex-1">
          <p className="text-[11px] font-semibold uppercase tracking-[0.16em] text-amber-300">
            {summary ? (summary.isEndless ? `Endless #${Math.max(1, summary.matchNumber - 15)}` : `Match ${summary.matchNumber} / 15`) : view.run.matchLabel}
            {summary?.isBoss ? " · Boss Fixture" : ""}
          </p>
          <h1 className="arcade-display mt-0.5 flex flex-wrap items-center gap-2 text-[22px] font-black leading-tight text-paper">
            {summary ? (
              <>
                <span className={summary.won ? "text-emerald-300" : "text-rose-300"}>
                  {summary.won ? "VICTORY" : "DEFEAT"}
                </span>
                <span>
                  {summary.homeGoals}–{summary.awayGoals}
                </span>
                <span className="text-[14px] font-semibold text-muted">
                  vs {summary.opponentName}
                  {summary.bossTitle ? ` (${summary.bossTitle})` : ""}
                </span>
                {summary.shootoutHome !== null && summary.shootoutHome !== undefined ? (
                  <span className="rounded border border-amber-400/40 bg-amber-400/10 px-1.5 py-0.5 text-[11px] font-semibold text-amber-200">
                    PENS {summary.shootoutHome}–{summary.shootoutAway ?? 0}
                  </span>
                ) : null}
              </>
            ) : (
              "Post-Match"
            )}
          </h1>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <CasinoHearts hearts={view.run.hearts} />
          <span className="arcade-chip h-9 px-3">
            <CasinoChipAmount value={view.run.chips} />
          </span>
          <span className="arcade-chip">
            {view.run.archetypeIcon} {view.run.archetypeName}
          </span>
          <button
            type="button"
            onClick={onBackToHub}
            className="arcade-btn arcade-btn-dark h-9 px-3 text-[12px]"
          >
            Hub
          </button>
        </div>
      </header>

      {error ? <ErrorBlock message={error} /> : null}

      {view.lastChallengesCompleted.length > 0 && !showPayout ? (
        <div className="flex shrink-0 flex-wrap gap-2">
          {view.lastChallengesCompleted.map((challenge) => (
            <div
              key={challenge.id}
              className="arcade-panel arcade-panel-gold casino-toast-in flex items-center gap-2 px-3 py-2"
            >
              <span className="text-[20px]">{challenge.icon}</span>
              <div>
                <p className="text-[13px] font-bold text-[#FFD60A]">
                  CHALLENGE UNLOCKED! {challenge.name}
                </p>
                <p className="text-[13px] text-[#c6bfe0]">{challenge.rewardLabel}</p>
              </div>
            </div>
          ))}
        </div>
      ) : null}

      {view.phase === "awaiting_endless_choice" ? (
        <section className="arcade-panel arcade-panel-gold flex flex-col items-center gap-4 p-6 text-center">
          <div className="arcade-panel-strip arcade-panel-strip-gold w-full">
            <span>🏆 GAUNTLET CLEARED</span>
            <span className="text-[11px]">MATCH 15 / 15 · THE GALACTICOS DEFEATED</span>
          </div>
          <span className="text-[62px] leading-none drop-shadow-[0_0_24px_rgba(255,214,10,0.85)]">🏆</span>
          <div>
            <h2 className="arcade-display text-[46px] font-black leading-none text-[#FFD60A]">
              CASINO CHAMPION!
            </h2>
            <p className="mt-2 text-[15px] font-semibold text-[#fff8e7]">
              {view.run.archetypeIcon} {view.run.archetypeName} conquered the 15-match gauntlet.
            </p>
          </div>
          <div className="grid w-full max-w-[780px] grid-cols-2 gap-2 text-left sm:grid-cols-3">
            <RunStat label="Archetype" value={`${view.run.archetypeIcon} ${view.run.archetypeName}`} />
            <RunStat
              label="Final Score"
              value={
                summary
                  ? `${summary.homeGoals}–${summary.awayGoals} vs ${summary.opponentName}`
                  : "—"
              }
            />
            <RunStat label="Peak Combo" value={`x${view.peakComboRun}`} />
            <RunStat label="Evolutions Forged" value={String(view.evolutionsForged)} />
            <RunStat label="Total Chips Earned" value={view.chipsEarned.toLocaleString()} />
            <RunStat label="Hearts Remaining" value={"♥".repeat(view.run.hearts) || "0"} />
          </div>
          {view.lastChallengesCompleted.some((challenge) => challenge.id === "casino_champion") ? (
            <div className="arcade-panel arcade-panel-cyan flex items-center gap-3 px-4 py-2.5">
              <span className="text-[26px]">👑</span>
              <p className="text-[13px] font-bold text-[#00F5D4]">
                CASINO CHAMPION UNLOCKED! Wonderkid Factory archetype + Hall of Fame Crown are now
                available.
              </p>
            </div>
          ) : null}
          <p className="max-w-[700px] text-[13px] leading-relaxed text-[#c6bfe0]">
            Bank the victory and end this run in the Hall of Fame, or keep the squad, perks, and
            Chips rolling into Endless Mode. Entering Endless takes you to the Match 15 Level-Up
            Draft &amp; Shop before Endless #1 (Match 16+).
          </p>
          <div className="flex flex-wrap items-center justify-center gap-3">
            <button
              type="button"
              onClick={() => void bankVictory()}
              disabled={busy !== null}
              className="arcade-btn arcade-btn-gold h-12 px-6 text-[15px]"
            >
              {busy === "bank" ? "BANKING VICTORY…" : "🏆 BANK VICTORY & END RUN"}
            </button>
            <button
              type="button"
              onClick={() => void enterEndless()}
              disabled={busy !== null}
              className="arcade-btn arcade-btn-magenta h-12 px-6 text-[15px]"
            >
              {busy === "endless" ? "OPENING ENDLESS…" : "🔥 ENTER ENDLESS MODE"}
            </button>
          </div>
        </section>
      ) : view.runOver ? (
        <section className="arcade-panel arcade-panel-magenta flex flex-col items-center gap-3 p-6 text-center">
          <span className="text-[44px]">💀</span>
          <div>
            <p className="text-[11px] font-bold uppercase tracking-[0.2em] text-rose-300">
              Hearts depleted
            </p>
            <h2 className="arcade-display text-[38px] font-black leading-none text-[#FFD60A]">RUN OVER</h2>
            <p className="mt-1 text-[13px] text-muted">
              {view.run.archetypeIcon} {view.run.archetypeName} · {view.run.matchesPlayed} matches · {view.run.wins} wins
              {view.cleared15 ? " · 15-Match Gauntlet Cleared 👑" : ""}
            </p>
          </div>
          <div className="grid w-full max-w-[620px] grid-cols-2 gap-2 text-left sm:grid-cols-4">
            <RunStat label="Chips" value={view.run.chips.toLocaleString()} />
            <RunStat label="Evolutions" value={String(view.evolutionsForged)} />
            <RunStat label="Peak Combo" value={`x${view.peakComboRun}`} />
            <RunStat label="Max Chips Held" value={view.maxChipsHeld.toLocaleString()} />
          </div>
          <p className="text-[13px] text-[#c6bfe0]">
            Your run has been recorded in the Hall of Fame.
          </p>
          <button
            type="button"
            onClick={onBackToHub}
            className="arcade-btn arcade-btn-gold h-11 px-6 text-[14px]"
          >
            Back to Casino Hub →
          </button>
        </section>
      ) : view.phase === "post_match" && !view.draftPicked ? (
        <section className="flex flex-col gap-3">
          <div className="arcade-panel arcade-panel-gold flex flex-wrap items-center justify-between gap-2 px-4 py-3">
            <div className="arcade-panel-strip arcade-panel-strip-gold w-full">
              <span>FREE LEVEL-UP DRAFT · PICK 1 OF 3</span>
              <span className="text-[11px]">NEW! / UPGRADE / EVOLUTION!</span>
            </div>
            <div>
              <p className="text-[13px] text-[#c6bfe0]">
                Offers favor owned upgrades, evolution partners, and ready EVOLUTIONS. Reach Lv 5 Core + Catalyst to fuse.
              </p>
            </div>
            <div className="flex items-center gap-2">
              {view.freeRerollsLeft > 0 ? (
                <span className="arcade-chip border-[#39FF14]/60 text-[#39FF14]">
                  {view.freeRerollsLeft} FREE REROLL{view.freeRerollsLeft === 1 ? "" : "S"}
                </span>
              ) : null}
              <button
                type="button"
                onClick={() => void mutate("reroll", () => commands.casinoShopReroll())}
                disabled={!canReroll || busy !== null}
                className="arcade-btn arcade-btn-cyan h-9 px-3 text-[12px]"
              >
                {busy === "reroll"
                  ? "Rerolling…"
                  : view.rerollFree
                    ? "🎲 Free Shop Reroll"
                    : `🎲 Shop Reroll · ${view.rerollCost} Chips`}
              </button>
            </div>
          </div>
          <div className="grid gap-3 md:grid-cols-3">
            {view.draftOffers.map((card, index) => {
              const evolution = card.isEvolution;
              const rarityClass = RARITY_CLASS[card.rarity] ?? RARITY_CLASS.common;
              return (
                <article
                  key={card.perkId}
                  className={cn(
                    "arcade-card-in arcade-foil-card casino-card-in relative flex flex-col p-4",
                    rarityClass,
                    evolution && "casino-gold-frame",
                    index % 2 === 0 ? "arcade-tilt-left" : "arcade-tilt-right",
                  )}
                  style={{ animationDelay: `${index * 70}ms` }}
                >
                  <div className="flex items-start gap-3">
                    <span className="flex h-12 w-12 shrink-0 items-center justify-center rounded border-2 border-black bg-[#090616] text-[27px] shadow-[3px_3px_0_rgba(0,0,0,0.85)]">
                      {card.icon}
                    </span>
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-1.5">
                        {evolution ? (
                          <span className="rounded border border-amber-300/70 bg-amber-400/25 px-1.5 py-0.5 text-[10px] font-black tracking-[0.08em] text-amber-100">
                            🧬 EVOLUTION!
                          </span>
                        ) : card.isNew ? (
                          <span className="rounded border border-emerald-400/50 bg-emerald-400/15 px-1.5 py-0.5 text-[10px] font-black tracking-[0.08em] text-emerald-200">
                            NEW!
                          </span>
                        ) : (
                          <span className="rounded border border-sky-400/50 bg-sky-400/15 px-1.5 py-0.5 text-[10px] font-black tracking-[0.08em] text-sky-200">
                            Lv {card.currentLevel} → Lv {card.offeredLevel}
                          </span>
                        )}
                        <span className={cn("text-[10px] font-bold uppercase tracking-[0.1em]", RARITY_TEXT[card.rarity] ?? "text-muted")}>
                          {card.rarityLabel}
                        </span>
                      </div>
                      <h3 className="arcade-display mt-1 text-[19px] font-black leading-tight text-paper">{card.name}</h3>
                    </div>
                  </div>
                  {evolution && card.ingredients.length > 0 ? (
                    <div className="arcade-subpanel mt-3 flex flex-wrap items-center gap-1.5 border-[#FFD60A]/50 px-2 py-1.5 text-[12px] font-bold text-[#FFD60A]">
                      {card.ingredientIcons.map((icon, ingredientIndex) => (
                        <span key={`${icon}-${ingredientIndex}`} className="inline-flex items-center gap-1">
                          <span className="text-[15px]">{icon}</span>
                          {card.ingredientNames[ingredientIndex]}
                          {ingredientIndex < card.ingredientIcons.length - 1 ? (
                            <span className="mx-1 text-amber-300">+</span>
                          ) : null}
                        </span>
                      ))}
                    </div>
                  ) : null}
                  <p className="mt-2 flex-1 text-[13px] leading-relaxed text-[#d6d0ee]">{card.description}</p>
                  <p className="arcade-subpanel mt-2 px-2.5 py-1.5 text-[13px] font-bold text-paper/95">
                    {card.levelSummary}
                  </p>
                  <button
                    type="button"
                    onClick={() => {
                      if (evolution) sfx.casinoEvolution();
                      void mutate("draft", () => commands.casinoPickDraftPerk(card.perkId));
                    }}
                    disabled={busy !== null}
                    className={cn(
                      "arcade-btn mt-3 h-11 px-4 text-[14px]",
                      evolution ? "arcade-btn-gold" : "arcade-btn-green",
                    )}
                  >
                    {busy === "draft" ? "Forging…" : evolution ? "🧬 EVOLVE!" : `Take ${card.name}`}
                  </button>
                </article>
              );
            })}
          </div>
        </section>
      ) : (
        <section className="flex flex-col gap-3">
          <div className="grid gap-3 xl:grid-cols-[1.15fr_1fr]">
            <div className="flex flex-col gap-3">
              <div className="arcade-panel p-3">
                <div className="arcade-panel-strip arcade-panel-strip-gold">
                  <span>🎁 MYSTERY PLAYER PACKS</span>
                  <span className="text-[11px]">🪙 {view.run.chips.toLocaleString()}</span>
                </div>
                <p className="mb-2 text-[13px] text-[#c6bfe0]">
                  Open 3 players, sign 1. Replaces the weakest at that role (or fills the bench).
                </p>
                <div className="grid gap-2 sm:grid-cols-3">
                  {view.packs.map((pack) => {
                    const tone =
                      pack.tier === "bronze"
                        ? "border-orange-400/40 bg-orange-400/10 hover:bg-orange-400/20"
                        : pack.tier === "gold"
                          ? "border-amber-300/50 bg-amber-400/15 hover:bg-amber-400/25"
                          : "border-fuchsia-400/50 bg-fuchsia-500/15 hover:bg-fuchsia-500/25";
                    return (
                      <button
                        key={pack.tier}
                        type="button"
                        disabled={!pack.affordable || busy !== null || pendingPack !== null}
                        onClick={() => {
                          sfx.casinoPackOpen();
                          void mutate(`pack-${pack.tier}`, () =>
                            commands.casinoBuyPack(pack.tier),
                          );
                        }}
                        className={cn(
                          "arcade-pack-card flex flex-col items-center gap-1 px-2 py-3 text-center disabled:cursor-not-allowed disabled:opacity-40",
                          tone,
                        )}
                      >
                        <span className="text-[24px]">
                          {pack.tier === "bronze" ? "🥉" : pack.tier === "gold" ? "🥇" : "💎"}
                        </span>
                        <span className="arcade-display text-[14px] font-black text-paper">{pack.name}</span>
                        <span className="text-[12px] font-semibold tabnum text-amber-200">
                          🪙 {pack.cost}
                        </span>
                        <span className="text-[10px] uppercase tracking-[0.1em] text-faint">
                          {busy === `pack-${pack.tier}` ? "Opening…" : pack.affordable ? "Tap to open" : "Need Chips"}
                        </span>
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="arcade-panel p-3">
                <div className="arcade-panel-strip arcade-panel-strip-cyan">
                  <span>⚡ ONE-MATCH BOOSTERS</span>
                  <span className="text-[11px]">NEXT FIXTURE ONLY · MAX 1</span>
                </div>
                <p className="mb-2 text-[13px] text-[#c6bfe0]">
                  Rotating high-roller power-ups for the next match only. Buy one before you advance.
                </p>
                {view.activeBooster ? (
                  <div className="arcade-subpanel flex items-center gap-2 border-[#39FF14]/60 px-3 py-2 text-[13px]">
                    <span className="text-[20px]">{view.activeBooster.icon}</span>
                    <div>
                      <p className="font-black text-[#39FF14]">
                        {view.activeBooster.name} ACTIVE NEXT MATCH
                      </p>
                      <p className="text-[12px] text-[#c6bfe0]">{view.activeBooster.description}</p>
                    </div>
                  </div>
                ) : (
                  <div className="grid gap-2 sm:grid-cols-3">
                    {view.boosters.map((booster) => (
                      <button
                        key={booster.id}
                        type="button"
                        disabled={
                          busy !== null ||
                          !booster.affordable ||
                          view.run.chips < booster.cost
                        }
                        onClick={() =>
                          void mutate(`booster-${booster.id}`, () =>
                            commands.casinoBuyBooster(booster.id),
                          )
                        }
                        className="arcade-btn arcade-btn-cyan flex flex-col items-start gap-0.5 px-2.5 py-2 text-left disabled:cursor-not-allowed disabled:opacity-40"
                      >
                        <span className="text-[15px] font-black">
                          {booster.icon} {booster.name}
                        </span>
                        <span className="text-[11px] font-medium normal-case text-paper/80">
                          {booster.description}
                        </span>
                        <span className="text-[11px] font-black tabnum text-[#FFD60A]">
                          🪙 {booster.cost}
                        </span>
                      </button>
                    ))}
                  </div>
                )}
              </div>

              <div className="arcade-panel p-3">
                <div className="arcade-panel-strip arcade-panel-strip-magenta">
                  <span>🎡 MUTATION WHEEL</span>
                  <span className="text-[11px]">RNGezus EDITION</span>
                </div>
                <p className="mb-2 text-[13px] text-[#c6bfe0]">
                  Pick any squad player and spin for: +5 random attribute · Stat Clone · Role Flip · Supercharge +3 all · or Cursed Knees (-10% max stamina). Insured Spin (+150 Chips) blocks negative outcomes; Cleanse Curse removes Cursed Knees.
                </p>
                <div className="grid gap-2 md:grid-cols-[1fr_220px]">
                  <div className="max-h-[230px] overflow-y-auto pr-1">
                    <div className="flex flex-col gap-1">
                      {[...view.squad]
                        .sort((first, second) => second.overall - first.overall)
                        .map((player) => (
                          <CasinoPlayerRow
                            key={player.id}
                            player={player}
                            selected={mutationPlayerId === player.id}
                            onClick={() => setMutationPlayerId(player.id)}
                          />
                        ))}
                    </div>
                  </div>
                  <div className="flex flex-col gap-2">
                    {selectedPlayer ? (
                      <div className="arcade-subpanel border-[#FF2A85]/60 px-2.5 py-2 text-[12px] text-[#c6bfe0]">
                        <p className="arcade-display text-[14px] font-black text-paper">
                          {selectedPlayer.name}
                        </p>
                        <p className="mt-0.5">
                          {selectedPlayer.positionLabel} · OVR {selectedPlayer.overall} · {selectedPlayer.age} yrs
                        </p>
                        <div className="mt-1.5 grid grid-cols-3 gap-1 text-[10px]">
                          <span>Fin {selectedPlayer.attributes.finishing}</span>
                          <span>Pas {selectedPlayer.attributes.passing}</span>
                          <span>Dri {selectedPlayer.attributes.dribbling}</span>
                          <span>Tac {selectedPlayer.attributes.tackling}</span>
                          <span>Pac {selectedPlayer.attributes.pace}</span>
                          <span>Str {selectedPlayer.attributes.strength}</span>
                        </div>
                      </div>
                    ) : null}
                    <button
                      type="button"
                      onClick={() => setInsuredSpin((current) => !current)}
                      className={cn(
                        "rounded border-2 px-2.5 py-1.5 text-[12px] font-bold transition-colors",
                        insuredSpin
                          ? "border-[#39FF14] bg-[#39FF14]/15 text-[#39FF14]"
                          : "border-black bg-[#090616]/70 text-[#c6bfe0]",
                      )}
                    >
                      {insuredSpin ? "✅ INSURED SPIN ON (+150)" : "🛡️ Insured Spin (+150 Chips)"}
                    </button>
                    <button
                      type="button"
                      onClick={() => void spinMutation()}
                      disabled={
                        selectedPlayer === null ||
                        spinning ||
                        busy !== null ||
                        view.run.chips < (insuredSpin ? view.insuredMutationCost : view.mutationCost)
                      }
                      className="arcade-btn arcade-btn-magenta flex h-11 items-center justify-center gap-2 px-3 text-[13px]"
                    >
                      <span className={cn("inline-block text-[18px]", spinning && "casino-wheel-spin")}>
                        🎡
                      </span>
                      {spinning
                        ? "Spinning the wheel…"
                        : `Spin Wheel · ${insuredSpin ? view.insuredMutationCost : view.mutationCost} Chips`}
                    </button>
                    {selectedHasCurse && selectedPlayer ? (
                      <button
                        type="button"
                        onClick={() =>
                          void mutate("cleanse", () =>
                            commands.casinoCleanseCurse(selectedPlayer.id),
                          )
                        }
                        disabled={
                          busy !== null || view.run.chips < view.cleanseCurseCost
                        }
                        className="arcade-btn arcade-btn-gold h-10 px-3 text-[12px]"
                      >
                        🧼 Cleanse Curse · {view.cleanseCurseCost} Chips
                      </button>
                    ) : null}
                    {view.lastMutation ? (
                      <div
                        key={`${view.lastMutation.title}-${view.lastMutation.changes.length}-${view.lastMutation.detail}`}
                        className="arcade-panel arcade-panel-gold casino-wheel-spin px-2.5 py-2"
                      >
                        <p className="text-[13px] font-black text-amber-100">
                          {view.lastMutation.title}
                        </p>
                        <p className="text-[11px] text-muted">
                          {view.lastMutation.playerName}: {view.lastMutation.detail}
                        </p>
                        {view.lastMutation.changes.length > 0 ? (
                          <div className="mt-1 flex flex-wrap gap-1">
                            {view.lastMutation.changes.map((change) => (
                              <span
                                key={change.attribute}
                                className="rounded border-2 border-black bg-[#090616] px-1.5 py-0.5 text-[11px] font-bold tabnum text-[#00F5D4]"
                              >
                                {change.attribute} {change.before} → {change.after}
                              </span>
                            ))}
                          </div>
                        ) : null}
                      </div>
                    ) : null}
                  </div>
                </div>
              </div>
            </div>

            <div className="flex flex-col gap-3">
              <div className="arcade-panel p-3">
                <div className="arcade-panel-strip arcade-panel-strip-gold">
                  <span>⬆️ PERK UPGRADE TERMINAL</span>
                  <span className="text-[11px]">
                    NEXT +1 LV · {view.perkUpgradeCost} CHIPS
                    {view.perkLevelTokens > 0 ? ` · ${view.perkLevelTokens} FREE TOKEN${view.perkLevelTokens === 1 ? "" : "S"}` : ""}
                  </span>
                </div>
                <p className="mb-2 text-[13px] text-[#c6bfe0]">
                  Buy +1 Lv on any owned non-maxed base perk. Cost escalates each purchase; push a Lv 4 core to Lv 5 to unlock its Evolution.
                </p>
                {upgradeablePerks.length === 0 ? (
                  <p className="arcade-subpanel px-2.5 py-2 text-[12px] text-muted">
                    No owned base perks can be upgraded right now.
                  </p>
                ) : (
                  <div className="flex max-h-[190px] flex-col gap-1 overflow-y-auto pr-1">
                    {upgradeablePerks.map((badge) => (
                      <div
                        key={badge.id}
                        className="arcade-subpanel flex items-center justify-between gap-2 px-2 py-1.5"
                      >
                        <span className="min-w-0 truncate text-[12px] font-bold text-paper">
                          {badge.icon} {badge.name}{" "}
                          <span className="text-[#FFD60A]">Lv {badge.level} → {badge.level + 1}</span>
                        </span>
                        <span className="flex shrink-0 items-center gap-1">
                          <button
                            type="button"
                            disabled={
                              busy !== null || view.run.chips < view.perkUpgradeCost
                            }
                            onClick={() =>
                              void mutate(`upgrade-${badge.id}`, () =>
                                commands.casinoBuyPerkLevel(badge.id),
                              )
                            }
                            className="arcade-btn arcade-btn-gold h-7 px-2 text-[11px]"
                          >
                            🪙 {view.perkUpgradeCost}
                          </button>
                          {view.perkLevelTokens > 0 ? (
                            <button
                              type="button"
                              disabled={busy !== null}
                              onClick={() =>
                                void mutate(`token-${badge.id}`, () =>
                                  commands.casinoRedeemPerkLevelToken(badge.id),
                                )
                              }
                              className="arcade-btn arcade-btn-green h-7 px-2 text-[11px]"
                            >
                              Free token
                            </button>
                          ) : null}
                        </span>
                      </div>
                    ))}
                  </div>
                )}
              </div>

              <div className="arcade-panel p-3">
                <div className="arcade-panel-strip arcade-panel-strip-cyan">
                  <span>🏥 TARGETED STAT CLINIC</span>
                  <span className="text-[11px]">SAFE TRAINING · {view.statClinicCost} CHIPS</span>
                </div>
                <p className="mb-2 text-[13px] text-[#c6bfe0]">
                  Pick any squad player for a guaranteed +2 to their 3 key position attributes (capped at 20, zero curse risk). Cost escalates each visit.
                </p>
                <div className="grid gap-2 md:grid-cols-[1fr_170px]">
                  <select
                    value={clinicPlayerId ?? ""}
                    onChange={(event) => setClinicPlayerId(Number(event.target.value))}
                    className="rounded border-2 border-black bg-[#090616] px-2 py-2 text-[13px] font-semibold text-paper"
                  >
                    {view.squad.map((player) => (
                      <option key={player.id} value={player.id}>
                        {player.name} · {player.positionLabel} · OVR {player.overall}
                      </option>
                    ))}
                  </select>
                  <button
                    type="button"
                    disabled={
                      clinicPlayer === null ||
                      busy !== null ||
                      view.run.chips < view.statClinicCost
                    }
                    onClick={() =>
                      clinicPlayer &&
                      void mutate("clinic", () =>
                        commands.casinoBuyStatClinic(clinicPlayer.id),
                      )
                    }
                    className="arcade-btn arcade-btn-cyan h-10 px-2 text-[12px]"
                  >
                    💉 Train · 🪙 {view.statClinicCost}
                  </button>
                </div>
                {view.lastClinic ? (
                  <div className="arcade-subpanel mt-2 px-2.5 py-1.5 text-[12px]">
                    <p className="font-black text-[#00F5D4]">
                      {view.lastClinic.playerName} trained for {view.lastClinic.cost} Chips
                    </p>
                    <div className="mt-1 flex flex-wrap gap-1">
                      {view.lastClinic.changes.map((change) => (
                        <span
                          key={change.attribute}
                          className="rounded border-2 border-black bg-[#090616] px-1.5 py-0.5 text-[11px] font-bold tabnum text-[#39FF14]"
                        >
                          {change.attribute} {change.before} → {change.after}
                        </span>
                      ))}
                    </div>
                  </div>
                ) : null}
              </div>

              <div className="arcade-panel p-3">
                <div className="arcade-panel-strip arcade-panel-strip-green">
                  <span>💉 TONICS &amp; HEARTS</span>
                  <span className="text-[11px]">RECOVERY BAY</span>
                </div>
                <p className="mb-2 text-[13px] text-[#c6bfe0]">
                  Patch up the squad or buy back a lost Heart at a premium.
                </p>
                <div className="mt-2 grid gap-2 sm:grid-cols-2">
                  <button
                    type="button"
                    onClick={() =>
                      void mutate("tonic-stamina", () =>
                        commands.casinoBuyTonic("stamina"),
                      )
                    }
                    disabled={
                      busy !== null ||
                      !view.staminaTonicHelpful ||
                      view.run.chips < view.tonicStaminaCost
                    }
                    className="arcade-btn arcade-btn-green flex flex-col items-start px-3 py-2.5 text-left disabled:cursor-not-allowed"
                  >
                    <p className="text-[13px] font-black">Stamina Tonic</p>
                    <p className="text-[12px] font-medium normal-case text-[#0b2a05]/80">Restore every player to max stamina.</p>
                    <p className="mt-1 text-[12px] font-semibold tabnum text-amber-200">
                      🪙 {view.tonicStaminaCost}
                    </p>
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      void mutate("tonic-heart", () => commands.casinoBuyTonic("heart"))
                    }
                    disabled={
                      busy !== null || !view.canBuyHeart || view.run.chips < view.tonicHeartCost
                    }
                    className="arcade-btn arcade-btn-danger flex flex-col items-start px-3 py-2.5 text-left disabled:cursor-not-allowed"
                  >
                    <p className="text-[13px] font-black">Medical Heart</p>
                    <p className="text-[12px] font-medium normal-case text-[#2a0508]/85">Buy back 1 lost Heart (max 3).</p>
                    <p className="mt-1 text-[12px] font-semibold tabnum text-amber-200">
                      🪙 {view.tonicHeartCost}
                    </p>
                  </button>
                </div>
                <div className="arcade-subpanel mt-2 flex items-center gap-2 px-2.5 py-1.5 text-[13px]">
                  <CasinoHearts hearts={view.run.hearts} />
                  <span className="text-muted">
                    {view.run.hearts === 3
                      ? "Full Hearts"
                      : view.run.hearts === 1
                        ? "One more loss ends the run!"
                        : "One Heart lost — patch up if you can."}
                  </span>
                </div>
              </div>

              <div className="arcade-panel p-3">
                <div className="arcade-panel-strip arcade-panel-strip-cyan">
                  <span>ACTIVE PERKS</span>
                  <span className="text-[11px]">{view.perks.length} OWNED</span>
                </div>
                <div className="mt-2 flex flex-wrap gap-1.5">
                  {view.perks.map((badge) => (
                    <PerkBadge key={badge.id} badge={badge} compact />
                  ))}
                </div>
                <div className="arcade-subpanel mt-3 grid grid-cols-2 gap-2 p-2.5 text-[12px] text-[#c6bfe0]">
                  <span>Evolutions forged <b className="text-fuchsia-200">{view.evolutionsForged}</b></span>
                  <span>Clean sheets <b className="text-emerald-200">{view.cleanSheetsRun}</b></span>
                  <span>Peak combo <b className="text-amber-200">x{view.peakComboRun}</b></span>
                  <span>Fever triggers <b className="text-rose-300">{view.totalFeverTriggers}</b></span>
                </div>
              </div>

              <button
                type="button"
                onClick={() => void nextMatch()}
                disabled={busy !== null || pendingPack !== null || !view.draftPicked}
                className="arcade-next-btn h-14 px-5"
              >
                {busy === "next"
                  ? "Shuffling next fixture…"
                  : view.cleared15 && view.run.matchNumber === 15 && view.phase === "post_match"
                    ? "🔥 ENTER ENDLESS #1 →"
                    : "Next Match →"}
              </button>
              {pendingPack ? (
                <p className="text-center text-[11px] text-amber-300">
                  Pick a player from the Mystery Pack to unlock Next Match.
                </p>
              ) : null}
            </div>
          </div>
        </section>
      )}

      {/* Payout Tally Modal */}
      {showPayout && payout ? (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4">
          <div className="arcade-scoreboard-modal casino-card-in w-full max-w-[680px] p-5">
            <div className="arcade-panel-strip arcade-panel-strip-gold mb-3">
              <span>★ ARCADE SCOREBOARD</span>
              <span className="text-[11px]">PAYOUT TALLY</span>
            </div>
            <div className="flex items-start justify-between gap-3">
              <div>
                <p className="arcade-display text-[13px] font-black tracking-[0.2em] text-[#00F5D4]">
                  HOUSE PAYOUT RESULTS
                </p>
                <h2 className="arcade-display mt-1 text-[28px] font-black leading-none text-[#FFD60A]">
                  {summary?.won ? "💰 THE HOUSE PAYS OUT!" : "Tough beat — here's your cut"}
                </h2>
                {summary ? (
                  <p className="text-[13px] text-[#c6bfe0]">
                    {summary.won ? "Win" : "Loss"} · {summary.homeGoals}–{summary.awayGoals} vs {summary.opponentName}
                  </p>
                ) : null}
              </div>
              <CasinoHearts hearts={view.run.hearts} />
            </div>

            <div className="arcade-subpanel mt-4 flex flex-col gap-2 p-3">
              <PayoutRow label="Base Win Bonus" value={payout.baseWinBonus} index={0} />
              <PayoutRow label="Goals Scored" value={payout.goalsBonus} index={1} />
              <PayoutRow label="Clean Sheet Bonus" value={payout.cleanSheetBonus} index={2} />
              <PayoutRow label="Boss Bonus" value={payout.bossBonus} index={3} />
              <PayoutRow label="Peak Combo Multiplier" value={payout.comboBonus} index={4} />
              <PayoutRow label="Live Chaos Chips" value={payout.liveChips} index={5} />
              <PayoutRow label="High Roller Bonus" value={payout.highRollerBonus} index={6} />
              {payout.fortressBonusChips > 0 ? (
                <PayoutRow label="Fortress Clean Sheet Bonus" value={payout.fortressBonusChips} index={7} />
              ) : null}
              <div
                className="mt-2 flex items-center justify-between border-t-[3px] border-black pt-3"
              >
                <span className="arcade-display text-[18px] font-black tracking-[0.06em] text-[#00F5D4]">
                  TOTAL CHIPS
                </span>
                <span className="arcade-total-count text-[34px] font-black tabnum">
                  +{countedTotal.toLocaleString()}
                </span>
              </div>
            </div>

            {summary ? (
              <div className="mt-3 flex flex-wrap gap-x-4 gap-y-1 text-[13px] text-[#c6bfe0]">
                <span>Peak Combo <b className="text-amber-200">x{summary.peakCombo}</b></span>
                <span>Fever triggers <b className="text-rose-300">{summary.feverTriggers}</b></span>
                <span>Top scorer <b className="text-paper">{summary.topScorerName} ({summary.topScorerGoals})</b></span>
                {summary.cleanSheet ? <span className="text-emerald-300">Clean sheet ✓</span> : null}
              </div>
            ) : null}

            {view.lastChallengesCompleted.length > 0 ? (
              <div className="mt-3 flex flex-col gap-2">
                {view.lastChallengesCompleted.map((challenge) => (
                  <div
                    key={challenge.id}
                    className="arcade-panel arcade-panel-gold casino-toast-in flex items-center gap-2 px-3 py-2"
                  >
                    <span className="text-[22px]">{challenge.icon}</span>
                    <div>
                      <p className="text-[13px] font-black text-[#FFD60A]">
                        CHALLENGE UNLOCKED! {challenge.name}
                      </p>
                      <p className="text-[13px] text-[#c6bfe0]">{challenge.rewardLabel}</p>
                    </div>
                  </div>
                ))}
              </div>
            ) : null}

            <button
              type="button"
              onClick={() => setShowPayout(false)}
              className="arcade-btn arcade-btn-gold mt-4 h-12 w-full text-[15px]"
            >
              {view.phase === "awaiting_endless_choice"
                ? "👑 Claim Your Crown →"
                : view.runOver
                  ? "See Run Summary →"
                  : view.draftPicked
                    ? "Enter Casino Shop →"
                    : "Continue to Level-Up Draft →"}
            </button>
          </div>
        </div>
      ) : null}

      {/* Mystery Pack reveal modal */}
      {pendingPack ? (
        <div className="fixed inset-0 z-40 flex items-center justify-center bg-black/75 p-4">
          <div className="arcade-scoreboard-modal casino-card-in w-full max-w-[980px] p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <p className="arcade-display text-[13px] font-black tracking-[0.2em] text-[#00F5D4]">
                  {pendingPack.tierName} Opened!
                </p>
                <h2 className="arcade-display text-[26px] font-black leading-none text-[#FFD60A]">Pick 1 player to join your squad</h2>
                <p className="text-[13px] text-[#c6bfe0]">
                  Auto-replaces the weakest player at that role (or fills the bench).
                </p>
              </div>
              <span className="text-[12px] text-amber-200">🪙 {view.run.chips.toLocaleString()}</span>
            </div>
            <div className="mt-3 grid gap-3 md:grid-cols-3">
              {pendingPack.players.map((entry, index) => {
                const player = entry.player;
                const replacement = entry.replacement;
                const upgrade = replacement.overallDelta >= 0;
                return (
                  <article
                    key={player.id}
                    className="arcade-foil-card arcade-pack-reveal flex flex-col bg-gradient-to-b from-[#3a2570] to-[#0d0822] p-3"
                    style={{ animationDelay: `${index * 110}ms` }}
                  >
                    <div className="flex items-center gap-2">
                      <span className="flex h-10 w-10 items-center justify-center rounded border-2 border-black bg-[#090616] text-[20px] shadow-[2px_2px_0_rgba(0,0,0,0.85)]">
                        {player.positionGroup === "GK"
                          ? "🧤"
                          : player.positionGroup === "DEF"
                            ? "🛡️"
                            : player.positionGroup === "MID"
                              ? "🎯"
                              : "⚡"}
                      </span>
                      <div className="min-w-0 flex-1">
                        <p className="arcade-display truncate text-[16px] font-black text-paper">
                          {player.name}
                        </p>
                        <p className="text-[13px] text-muted">
                          {player.positionLabel} · Age {player.age}
                          {player.isU21 ? " · U21" : ""}
                        </p>
                      </div>
                      <span className="arcade-display arcade-on-bright rounded border-2 border-black bg-[#FFD60A] px-2 py-1 text-[18px] font-black tabnum shadow-[2px_2px_0_#000]">
                        {player.overall}
                      </span>
                    </div>
                    <div className="mt-2 grid grid-cols-3 gap-1 text-[13px] text-[#c6bfe0]">
                      <span>Fin {player.attributes.finishing}</span>
                      <span>Pas {player.attributes.passing}</span>
                      <span>Dri {player.attributes.dribbling}</span>
                      <span>Tac {player.attributes.tackling}</span>
                      <span>Pac {player.attributes.pace}</span>
                      <span>Gk {player.attributes.goalkeeping}</span>
                    </div>
                    <div
                      className={cn(
                        "arcade-subpanel mt-2.5 px-2.5 py-2 text-[13px] font-bold leading-snug",
                        upgrade ? "border-[#39FF14]/60" : "border-[#FF3344]/70",
                      )}
                    >
                      {replacement.fillsBench ? (
                        <span className={cn(upgrade ? "text-[#39FF14]" : "text-[#FF3344]")}>
                          ADDS TO BENCH ({player.position})
                        </span>
                      ) : (
                        <span className={upgrade ? "text-[#39FF14]" : "text-[#FF3344]"}>
                          REPLACES: {replacement.replacesName} ({replacement.replacesPosition} · OVR{" "}
                          {replacement.replacesOverall} → OVR {replacement.newOverall},{" "}
                          {replacement.overallDelta >= 0 ? "+" : ""}
                          {replacement.overallDelta})
                          <span className="mt-1 block text-[11px] font-black uppercase tracking-[0.06em] text-[#FFD60A]">
                            CURRENT {replacement.replacesIsStarter ? "STARTER" : "BENCH"}
                          </span>
                        </span>
                      )}
                    </div>
                    <button
                      type="button"
                      onClick={() =>
                        void mutate(`pick-pack-${index}`, () =>
                          commands.casinoPickPackPlayer(index),
                        )
                      }
                      disabled={busy !== null}
                      className="arcade-btn arcade-btn-green mt-3 h-10 text-[13px]"
                    >
                      {busy === `pick-pack-${index}`
                        ? "Signing…"
                        : `Sign ${player.name.split(" ")[0]}`}
                    </button>
                  </article>
                );
              })}
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}

function PayoutRow({
  label,
  value,
  index,
}: {
  label: string;
  value: number;
  index: number;
}) {
  return (
    <div
      className="arcade-tally-row flex items-center justify-between"
      style={{ animationDelay: `${index * 95}ms` }}
    >
      <span className="font-bold text-[#d6d0ee]">{label}</span>
      <span
        className={cn(
          "arcade-display font-black tabnum",
          value > 0 ? "text-[#FFD60A]" : "text-faint",
        )}
      >
        +{value.toLocaleString()}
      </span>
    </div>
  );
}

function useCountUp(target: number, duration = 900, delay = 320) {
  const [value, setValue] = useState(0);
  useEffect(() => {
    let animationFrame = 0;
    let startedAt = 0;
    const timer = window.setTimeout(() => {
      const step = (now: number) => {
        if (!startedAt) startedAt = now;
        const progress = Math.min(1, (now - startedAt) / duration);
        const eased = 1 - Math.pow(1 - progress, 3);
        setValue(Math.round(target * eased));
        if (progress < 1) {
          animationFrame = window.requestAnimationFrame(step);
        }
      };
      animationFrame = window.requestAnimationFrame(step);
    }, delay);
    return () => {
      window.clearTimeout(timer);
      window.cancelAnimationFrame(animationFrame);
    };
  }, [target, duration, delay]);
  return value;
}

function RunStat({ label, value }: { label: string; value: string }) {
  return (
    <div className="arcade-stat-tile px-2.5 py-2">
      <p className="arcade-display text-[11px] font-black tracking-[0.12em] text-[#00F5D4]">{label}</p>
      <p className="arcade-display mt-0.5 truncate text-[17px] font-black tabnum text-[#FFD60A]">{value}</p>
    </div>
  );
}
