import { useCallback, useEffect, useMemo, useState } from "react";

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
  const [spinning, setSpinning] = useState(false);

  const load = useCallback(async () => {
    const cached = peekCachedCasinoRunView();
    if (cached) {
      setView(cached);
      setShowPayout(Boolean(cached.lastPayout));
      setMutationPlayerId(cached.squad[0]?.id ?? null);
      setLoading(false);
      return;
    }
    try {
      const next = await commands.casinoPrepareMatch();
      setView(next);
      setShowPayout(Boolean(next.lastPayout));
      setMutationPlayerId(next.squad[0]?.id ?? null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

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
      // Let the wheel animation breathe before showing the RNGezus verdict.
      await new Promise((resolve) => window.setTimeout(resolve, 520));
      const next = await commands.casinoSpinMutation(mutationPlayerId);
      setView(next);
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

  const selectedPlayer = useMemo<CasinoPlayer | null>(
    () => view?.squad.find((player) => player.id === mutationPlayerId) ?? null,
    [mutationPlayerId, view],
  );

  if (loading && !view) {
    return (
      <div className="mx-auto w-full max-w-[1000px] p-4">
        <LoadingBlock label="Counting the Chips" />
      </div>
    );
  }

  if (!view) {
    return (
      <div className="mx-auto w-full max-w-[900px] p-4">
        <ErrorBlock message={error ?? "Post-match view could not load."} />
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

  const payout = view.lastPayout;
  const summary = view.lastMatch;
  const canReroll =
    view.canReroll && (view.rerollFree || view.run.chips >= view.rerollCost);
  const pendingPack = view.pendingPack;

  return (
    <div className="relative mx-auto flex h-full min-h-0 w-full max-w-[1320px] flex-col gap-3 overflow-y-auto p-3 lg:p-4">
      <header className="flex shrink-0 flex-wrap items-center gap-3 rounded-xl border border-line bg-ink-900/80 px-4 py-3">
        <div className="min-w-0 flex-1">
          <p className="text-[11px] font-semibold uppercase tracking-[0.16em] text-amber-300">
            {summary ? (summary.isEndless ? `Endless #${Math.max(1, summary.matchNumber - 15)}` : `Match ${summary.matchNumber} / 15`) : view.run.matchLabel}
            {summary?.isBoss ? " · Boss Fixture" : ""}
          </p>
          <h1 className="mt-0.5 flex flex-wrap items-center gap-2 text-[20px] font-black tracking-[-0.02em] text-paper">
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
          <span className="inline-flex h-8 items-center rounded-lg border border-amber-400/30 bg-ink-950 px-2.5">
            <CasinoChipAmount value={view.run.chips} />
          </span>
          <span className="rounded-lg border border-line bg-ink-850 px-2.5 py-1.5 text-[12px] text-muted">
            {view.run.archetypeIcon} {view.run.archetypeName}
          </span>
          <button
            type="button"
            onClick={onBackToHub}
            className="h-8 rounded-lg border border-line bg-ink-850 px-3 text-[12px] font-semibold text-muted hover:text-paper"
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
              className="casino-toast-in flex items-center gap-2 rounded-xl border border-amber-300/60 bg-gradient-to-r from-amber-400/20 to-fuchsia-500/15 px-3 py-2"
            >
              <span className="text-[20px]">{challenge.icon}</span>
              <div>
                <p className="text-[12px] font-bold text-amber-100">
                  CHALLENGE UNLOCKED! {challenge.name}
                </p>
                <p className="text-[11px] text-muted">{challenge.rewardLabel}</p>
              </div>
            </div>
          ))}
        </div>
      ) : null}

      {view.runOver ? (
        <section className="flex flex-col items-center gap-3 rounded-2xl border-2 border-rose-400/50 bg-gradient-to-br from-rose-950/60 via-ink-900 to-amber-950/40 p-6 text-center">
          <span className="text-[44px]">💀</span>
          <div>
            <p className="text-[11px] font-bold uppercase tracking-[0.2em] text-rose-300">
              Hearts depleted
            </p>
            <h2 className="text-[30px] font-black tracking-[-0.02em] text-paper">RUN OVER</h2>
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
          <p className="text-[12px] text-muted">
            Your run has been recorded in the Hall of Fame.
          </p>
          <button
            type="button"
            onClick={onBackToHub}
            className="h-10 rounded-lg border border-amber-300/70 bg-amber-400/20 px-5 text-[13px] font-bold text-amber-100 hover:bg-amber-400/30"
          >
            Back to Casino Hub →
          </button>
        </section>
      ) : view.phase === "post_match" && !view.draftPicked ? (
        <section className="flex flex-col gap-3">
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-line bg-ink-900/80 px-4 py-3">
            <div>
              <p className="text-[11px] font-semibold uppercase tracking-[0.16em] text-amber-300">
                Free Level-Up Draft · Pick 1 of 3
              </p>
              <p className="text-[12px] text-muted">
                Offers favor owned upgrades, evolution partners, and ready EVOLUTIONS. Reach Lv 5 Core + Catalyst to fuse.
              </p>
            </div>
            <div className="flex items-center gap-2">
              {view.freeRerollsLeft > 0 ? (
                <span className="rounded border border-emerald-400/40 bg-emerald-400/10 px-2 py-1 text-[11px] font-semibold text-emerald-200">
                  {view.freeRerollsLeft} free reroll{view.freeRerollsLeft === 1 ? "" : "s"}
                </span>
              ) : null}
              <button
                type="button"
                onClick={() => void mutate("reroll", () => commands.casinoShopReroll())}
                disabled={!canReroll || busy !== null}
                className="h-9 rounded-lg border border-line bg-ink-850 px-3 text-[12px] font-semibold text-muted hover:border-amber-400/50 hover:text-amber-200 disabled:cursor-not-allowed disabled:opacity-40"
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
                    "casino-card-in relative flex flex-col rounded-2xl border-2 p-4",
                    rarityClass,
                    evolution && "casino-gold-frame",
                  )}
                  style={{ animationDelay: `${index * 70}ms` }}
                >
                  <div className="flex items-start gap-3">
                    <span className="flex h-12 w-12 shrink-0 items-center justify-center rounded-xl border border-white/15 bg-black/30 text-[27px]">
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
                      <h3 className="mt-1 text-[17px] font-black text-paper">{card.name}</h3>
                    </div>
                  </div>
                  {evolution && card.ingredients.length > 0 ? (
                    <div className="mt-3 flex flex-wrap items-center gap-1.5 rounded-lg border border-amber-300/30 bg-black/25 px-2 py-1.5 text-[11px] text-amber-100">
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
                  <p className="mt-2 flex-1 text-[12px] leading-relaxed text-muted">{card.description}</p>
                  <p className="mt-2 rounded-lg border border-white/10 bg-black/25 px-2.5 py-1.5 text-[12px] font-semibold text-paper/95">
                    {card.levelSummary}
                  </p>
                  <button
                    type="button"
                    onClick={() =>
                      void mutate("draft", () => commands.casinoPickDraftPerk(card.perkId))
                    }
                    disabled={busy !== null}
                    className={cn(
                      "mt-3 h-10 rounded-lg border px-4 text-[13px] font-bold transition-colors disabled:opacity-50",
                      evolution
                        ? "border-amber-300/80 bg-amber-400/25 text-amber-100 hover:bg-amber-400/35"
                        : "border-emerald-400/60 bg-emerald-400/15 text-emerald-200 hover:bg-emerald-400/25",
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
              <div className="rounded-xl border border-line bg-ink-900/80 p-3">
                <div className="mb-2 flex items-center justify-between gap-2">
                  <div>
                    <h2 className="text-[15px] font-black text-paper">🎁 Mystery Player Packs</h2>
                    <p className="text-[11px] text-muted">
                      Open 3 players, sign 1. Replaces the weakest at that role (or fills the bench).
                    </p>
                  </div>
                  <span className="text-[12px] text-amber-200">🪙 {view.run.chips.toLocaleString()}</span>
                </div>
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
                        onClick={() =>
                          void mutate(`pack-${pack.tier}`, () => commands.casinoBuyPack(pack.tier))
                        }
                        className={cn(
                          "flex flex-col items-center gap-1 rounded-xl border-2 px-2 py-3 text-center transition-colors disabled:cursor-not-allowed disabled:opacity-40",
                          tone,
                        )}
                      >
                        <span className="text-[24px]">
                          {pack.tier === "bronze" ? "🥉" : pack.tier === "gold" ? "🥇" : "💎"}
                        </span>
                        <span className="text-[13px] font-bold text-paper">{pack.name}</span>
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

              <div className="rounded-xl border border-line bg-ink-900/80 p-3">
                <div className="mb-2">
                  <h2 className="text-[15px] font-black text-paper">🎡 Mutation Wheel</h2>
                  <p className="text-[11px] text-muted">
                    Pick any squad player and spin for: +5 random attribute · Stat Clone · Role Flip · Supercharge +3 all · or Cursed Knees (-10% max stamina).
                  </p>
                </div>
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
                      <div className="rounded-lg border border-fuchsia-400/30 bg-fuchsia-500/[0.06] px-2.5 py-2 text-[11px] text-muted">
                        <p className="text-[13px] font-bold text-paper">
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
                      onClick={() => void spinMutation()}
                      disabled={
                        selectedPlayer === null ||
                        spinning ||
                        busy !== null ||
                        view.run.chips < view.mutationCost
                      }
                      className="flex h-10 items-center justify-center gap-2 rounded-lg border border-fuchsia-400/60 bg-fuchsia-500/20 px-3 text-[13px] font-bold text-fuchsia-100 hover:bg-fuchsia-500/30 disabled:cursor-not-allowed disabled:opacity-40"
                    >
                      <span className={cn("inline-block text-[18px]", spinning && "casino-wheel-spin")}>
                        🎡
                      </span>
                      {spinning
                        ? "Spinning the wheel…"
                        : `Spin Wheel · ${view.mutationCost} Chips`}
                    </button>
                    {view.lastMutation ? (
                      <div
                        key={`${view.lastMutation.title}-${view.lastMutation.changes.length}-${view.lastMutation.detail}`}
                        className="casino-wheel-spin rounded-lg border border-amber-300/45 bg-amber-400/10 px-2.5 py-2"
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
                                className="rounded border border-line bg-ink-950/60 px-1.5 py-0.5 text-[10px] tabnum text-paper"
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
              <div className="rounded-xl border border-line bg-ink-900/80 p-3">
                <h2 className="text-[15px] font-black text-paper">💉 Tonics &amp; Hearts</h2>
                <p className="text-[11px] text-muted">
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
                    className="rounded-xl border border-emerald-400/40 bg-emerald-400/10 px-3 py-2.5 text-left hover:bg-emerald-400/20 disabled:cursor-not-allowed disabled:opacity-40"
                  >
                    <p className="text-[13px] font-bold text-emerald-200">Stamina Tonic</p>
                    <p className="text-[11px] text-muted">Restore every player to max stamina.</p>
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
                    className="rounded-xl border border-rose-400/40 bg-rose-500/10 px-3 py-2.5 text-left hover:bg-rose-500/20 disabled:cursor-not-allowed disabled:opacity-40"
                  >
                    <p className="text-[13px] font-bold text-rose-200">Medical Heart</p>
                    <p className="text-[11px] text-muted">Buy back 1 lost Heart (max 3).</p>
                    <p className="mt-1 text-[12px] font-semibold tabnum text-amber-200">
                      🪙 {view.tonicHeartCost}
                    </p>
                  </button>
                </div>
                <div className="mt-2 flex items-center gap-2 rounded-lg border border-line bg-ink-950/50 px-2.5 py-1.5 text-[12px]">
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

              <div className="rounded-xl border border-line bg-ink-900/80 p-3">
                <div className="flex items-center justify-between">
                  <h2 className="text-[15px] font-black text-paper">Active Perks</h2>
                  <span className="text-[11px] text-faint">{view.perks.length} owned</span>
                </div>
                <div className="mt-2 flex flex-wrap gap-1.5">
                  {view.perks.map((badge) => (
                    <PerkBadge key={badge.id} badge={badge} compact />
                  ))}
                </div>
                <div className="mt-3 grid grid-cols-2 gap-1.5 rounded-lg border border-line bg-ink-950/50 p-2.5 text-[11px] text-muted">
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
                className="h-12 rounded-xl border-2 border-emerald-400/70 bg-gradient-to-r from-emerald-500/25 to-amber-400/20 px-5 text-[16px] font-black tracking-[0.02em] text-emerald-100 shadow-[0_0_32px_-10px_rgba(16,185,129,0.9)] hover:from-emerald-500/35 hover:to-amber-400/30 disabled:cursor-not-allowed disabled:opacity-40"
              >
                {busy === "next" ? "Shuffling next fixture…" : "Next Match →"}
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
          <div className="casino-card-in w-full max-w-[620px] rounded-2xl border-2 border-amber-300/70 bg-gradient-to-b from-ink-900 via-ink-900 to-amber-950/40 p-5 shadow-[0_0_80px_-16px_rgba(245,158,11,0.9)]">
            <div className="flex items-start justify-between gap-3">
              <div>
                <p className="text-[11px] font-black uppercase tracking-[0.22em] text-amber-300">
                  Payout Tally
                </p>
                <h2 className="mt-0.5 text-[24px] font-black text-paper">
                  {summary?.won ? "💰 THE HOUSE PAYS OUT!" : "Tough beat — here's your cut"}
                </h2>
                {summary ? (
                  <p className="text-[12px] text-muted">
                    {summary.won ? "Win" : "Loss"} · {summary.homeGoals}–{summary.awayGoals} vs {summary.opponentName}
                  </p>
                ) : null}
              </div>
              <CasinoHearts hearts={view.run.hearts} />
            </div>

            <div className="mt-4 flex flex-col gap-1.5 rounded-xl border border-white/10 bg-black/25 p-3">
              <PayoutRow label="Base Win Bonus" value={payout.baseWinBonus} index={0} />
              <PayoutRow label="Goals Scored" value={payout.goalsBonus} index={1} />
              <PayoutRow label="Clean Sheet Bonus" value={payout.cleanSheetBonus} index={2} />
              <PayoutRow label="Boss Bonus" value={payout.bossBonus} index={3} />
              <PayoutRow label="Peak Combo Multiplier" value={payout.comboBonus} index={4} />
              <PayoutRow label="Live Chaos Chips" value={payout.liveChips} index={5} />
              <PayoutRow label="High Roller Bonus" value={payout.highRollerBonus} index={6} />
              <div
                className="casino-payout-line mt-1 flex items-center justify-between border-t border-amber-300/30 pt-2"
                style={{ animationDelay: "640ms" }}
              >
                <span className="text-[15px] font-black uppercase tracking-[0.08em] text-amber-200">
                  Total Chips
                </span>
                <span className="text-[26px] font-black tabnum text-amber-300 drop-shadow-[0_0_14px_rgba(245,158,11,0.8)]">
                  +{payout.total.toLocaleString()}
                </span>
              </div>
            </div>

            {summary ? (
              <div className="mt-3 flex flex-wrap gap-x-4 gap-y-1 text-[11px] text-muted">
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
                    className="casino-toast-in flex items-center gap-2 rounded-xl border border-amber-300/60 bg-gradient-to-r from-amber-400/20 to-fuchsia-500/15 px-3 py-2"
                  >
                    <span className="text-[22px]">{challenge.icon}</span>
                    <div>
                      <p className="text-[12px] font-black text-amber-100">
                        CHALLENGE UNLOCKED! {challenge.name}
                      </p>
                      <p className="text-[11px] text-muted">{challenge.rewardLabel}</p>
                    </div>
                  </div>
                ))}
              </div>
            ) : null}

            <button
              type="button"
              onClick={() => setShowPayout(false)}
              className="mt-4 h-11 w-full rounded-xl border border-amber-300/70 bg-amber-400/20 text-[14px] font-black text-amber-100 hover:bg-amber-400/30"
            >
              {view.runOver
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
          <div className="casino-card-in w-full max-w-[980px] rounded-2xl border-2 border-amber-300/60 bg-ink-900 p-4 shadow-[0_0_70px_-18px_rgba(245,158,11,0.9)]">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <p className="text-[11px] font-black uppercase tracking-[0.2em] text-amber-300">
                  {pendingPack.tierName} Opened!
                </p>
                <h2 className="text-[21px] font-black text-paper">Pick 1 player to join your squad</h2>
                <p className="text-[12px] text-muted">
                  Auto-replaces the weakest player at that role (or fills the bench).
                </p>
              </div>
              <span className="text-[12px] text-amber-200">🪙 {view.run.chips.toLocaleString()}</span>
            </div>
            <div className="mt-3 grid gap-3 md:grid-cols-3">
              {pendingPack.players.map((player, index) => (
                <article
                  key={player.id}
                  className="casino-pack-reveal flex flex-col rounded-2xl border-2 border-amber-300/35 bg-gradient-to-b from-amber-400/[0.08] to-ink-950/80 p-3"
                  style={{ animationDelay: `${index * 110}ms` }}
                >
                  <div className="flex items-center gap-2">
                    <span className="flex h-10 w-10 items-center justify-center rounded-lg border border-white/10 bg-black/30 text-[20px]">
                      {player.positionGroup === "GK"
                        ? "🧤"
                        : player.positionGroup === "DEF"
                          ? "🛡️"
                          : player.positionGroup === "MID"
                            ? "🎯"
                            : "⚡"}
                    </span>
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-[15px] font-black text-paper">{player.name}</p>
                      <p className="text-[11px] text-muted">
                        {player.positionLabel} · Age {player.age}
                        {player.isU21 ? " · U21" : ""}
                      </p>
                    </div>
                    <span className="rounded-lg border border-amber-300/50 bg-amber-400/15 px-2 py-1 text-[16px] font-black tabnum text-amber-200">
                      {player.overall}
                    </span>
                  </div>
                  <div className="mt-2 grid grid-cols-3 gap-1 text-[11px] text-muted">
                    <span>Fin {player.attributes.finishing}</span>
                    <span>Pas {player.attributes.passing}</span>
                    <span>Dri {player.attributes.dribbling}</span>
                    <span>Tac {player.attributes.tackling}</span>
                    <span>Pac {player.attributes.pace}</span>
                    <span>Gk {player.attributes.goalkeeping}</span>
                  </div>
                  <button
                    type="button"
                    onClick={() =>
                      void mutate(`pick-pack-${index}`, () =>
                        commands.casinoPickPackPlayer(index),
                      )
                    }
                    disabled={busy !== null}
                    className="mt-3 h-9 rounded-lg border border-emerald-400/60 bg-emerald-400/20 text-[13px] font-bold text-emerald-100 hover:bg-emerald-400/30 disabled:opacity-50"
                  >
                    {busy === `pick-pack-${index}` ? "Signing…" : `Sign ${player.name.split(" ")[0]}`}
                  </button>
                </article>
              ))}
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
      className="casino-payout-line flex items-center justify-between text-[13px]"
      style={{ animationDelay: `${index * 85}ms` }}
    >
      <span className="text-muted">{label}</span>
      <span
        className={cn(
          "font-bold tabnum",
          value > 0 ? "text-amber-200" : "text-faint",
        )}
      >
        +{value.toLocaleString()}
      </span>
    </div>
  );
}

function RunStat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-lg border border-line bg-ink-950/60 px-2.5 py-2">
      <p className="text-[10px] font-semibold uppercase tracking-[0.12em] text-faint">{label}</p>
      <p className="mt-0.5 truncate text-[15px] font-black tabnum text-paper">{value}</p>
    </div>
  );
}
