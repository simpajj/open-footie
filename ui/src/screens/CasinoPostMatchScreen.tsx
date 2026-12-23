import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { sfx } from "../audio/sfx";
import { commands } from "../bindings";
import {
  CasinoChipAmount,
  CasinoHearts,
  CasinoPlayerRow,
  CrownEmblem,
  PerkBadge,
  RARITY_CLASS,
  RARITY_TEXT,
} from "../components/CasinoBits";
import { ErrorBlock, LoadingBlock } from "../components/ui";
import type { CasinoRunView, CasinoPlayer } from "../lib/models";
import { peekCachedCasinoRunView } from "../lib/casinoStore";
import { cn } from "../lib/format";
import {
  chaosError,
  chaosGlyph,
  contractSigil,
  contractSubtitle,
  contractTitle,
  grimCopy,
  torchesPhrase,
} from "../casino/chaosTheme";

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
      setError(chaosError(cause));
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
      setError(chaosError(cause));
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
      // Let the ritual wheel grind before revealing the Blood Altar's verdict.
      await new Promise((resolve) => window.setTimeout(resolve, 520));
      const next = insuredSpin
        ? await commands.casinoSpinMutationInsured(mutationPlayerId)
        : await commands.casinoSpinMutation(mutationPlayerId);
      setView(next);
      sfx.casinoWheelResult(next.lastMutation?.outcome === "cursed_knees");
    } catch (cause) {
      setError(chaosError(cause));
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
      setError(chaosError(cause));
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
      setError(chaosError(cause));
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
        <LoadingBlock label="Weighing the Crowns" />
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
          ← Back to Chaos Hub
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
    <div className="chaos-grim relative mx-auto flex h-full min-h-0 w-full max-w-[1520px] flex-col gap-3 overflow-y-auto px-3 py-3 sm:px-4 lg:px-6 lg:py-4">
      <header className="arcade-panel flex shrink-0 flex-wrap items-center gap-3 px-4 py-3">
        <div className="min-w-0 flex-1">
          <p className="text-[11px] font-semibold uppercase tracking-[0.16em] text-[#DBA74E]">
            {summary ? (summary.isEndless ? `Endless #${Math.max(1, summary.matchNumber - 15)}` : `Match ${summary.matchNumber} / 15`) : view.run.matchLabel}
            {summary?.isBoss ? " · Dread Adversary" : ""}
          </p>
          <h1 className="arcade-display chaos-serif mt-0.5 flex flex-wrap items-center gap-2 text-[22px] font-black leading-tight text-paper">
            {summary ? (
              <>
                <span className={summary.won ? "text-[#7C8D99]" : "text-[#C92A35]"}>
                  {summary.won ? "VICTORY" : "DEFEAT"}
                </span>
                <span>
                  {summary.homeGoals}–{summary.awayGoals}
                </span>
                <span className="text-[14px] font-semibold text-muted">
                  vs {grimCopy(summary.opponentName)}
                  {summary.bossTitle ? ` (${grimCopy(summary.bossTitle)})` : ""}
                </span>
                {summary.shootoutHome !== null && summary.shootoutHome !== undefined ? (
                  <span className="rounded border border-[#B8873D]/40 bg-[#B8873D]/10 px-1.5 py-0.5 text-[11px] font-semibold text-[#DBA74E]">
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
            {chaosGlyph(view.run.archetypeIcon)} {grimCopy(view.run.archetypeName)}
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
              <span className="text-[20px]">{chaosGlyph(challenge.icon)}</span>
              <div>
                <p className="text-[13px] font-bold text-[#DBA74E]">
                  DEED FULFILLED! {grimCopy(challenge.name)}
                </p>
                <p className="text-[13px] text-[#A0988A]">{grimCopy(challenge.rewardLabel)}</p>
              </div>
            </div>
          ))}
        </div>
      ) : null}

      {view.phase === "awaiting_endless_choice" ? (
        <section className="arcade-panel arcade-panel-gold flex flex-col items-center gap-4 p-6 text-center">
          <div className="arcade-panel-strip arcade-panel-strip-gold w-full">
            <span>♛ GAUNTLET CLEARED</span>
            <span className="text-[11px]">MATCH 15 / 15 · THE GALACTICOS DEFEATED</span>
          </div>
          <span className="arcade-display chaos-serif text-[58px] leading-none text-[#B8873D] drop-shadow-[0_4px_0_#000]">♛</span>
          <div>
            <h2 className="arcade-display chaos-serif text-[44px] font-black leading-none text-[#DBA74E]">
              CHAOS CHAMPION!
            </h2>
            <p className="mt-2 text-[15px] font-semibold text-[#E6DFCE]">
              {chaosGlyph(view.run.archetypeIcon)} {grimCopy(view.run.archetypeName)} conquered the 15-match gauntlet.
            </p>
          </div>
          <div className="grid w-full max-w-[780px] grid-cols-2 gap-2 text-left sm:grid-cols-3">
            <RunStat label="Banner" value={`${chaosGlyph(view.run.archetypeIcon)} ${grimCopy(view.run.archetypeName)}`} />
            <RunStat
              label="Final Score"
              value={
                summary
                  ? `${summary.homeGoals}–${summary.awayGoals} vs ${grimCopy(summary.opponentName)}`
                  : "—"
              }
            />
            <RunStat label="Peak Fury" value={`x${view.peakComboRun}`} />
            <RunStat label="Ascensions Forged" value={String(view.evolutionsForged)} />
            <RunStat label="Total Crowns Earned" value={view.chipsEarned.toLocaleString()} />
            <RunStat label="Torches Remaining" value={torchesPhrase(view.run.hearts)} />
          </div>
          {view.lastChallengesCompleted.some((challenge) => challenge.id === "casino_champion") ? (
            <div className="arcade-panel arcade-panel-cyan flex items-center gap-3 px-4 py-2.5">
              <span className="arcade-display text-[26px] text-[#DBA74E]">♛</span>
              <p className="text-[13px] font-bold text-[#C6D0D5]">
                CHAOS CHAMPION UNLOCKED! Wonderkid Factory archetype + Hall of Fame Crown are now
                available.
              </p>
            </div>
          ) : null}
          <p className="max-w-[700px] text-[13px] leading-relaxed text-[#A0988A]">
            Bank the victory and seal this run in the Hall of Fame, or carry your squad, relics, and
            Crowns down into Endless Mode. The descent begins with the Match 15 Relic Draft &amp;
            The Tavern before Endless #1 (Match 16+).
          </p>
          <div className="flex flex-wrap items-center justify-center gap-3">
            <button
              type="button"
              onClick={() => void bankVictory()}
              disabled={busy !== null}
              className="arcade-btn arcade-btn-gold h-12 px-6 text-[15px]"
            >
              {busy === "bank" ? "BANKING VICTORY…" : "BANK VICTORY & END RUN"}
            </button>
            <button
              type="button"
              onClick={() => void enterEndless()}
              disabled={busy !== null}
              className="arcade-btn arcade-btn-magenta h-12 px-6 text-[15px]"
            >
              {busy === "endless" ? "OPENING THE ABYSS…" : "DESCEND INTO ENDLESS"}
            </button>
          </div>
        </section>
      ) : view.runOver ? (
        <section className="arcade-panel arcade-panel-magenta flex flex-col items-center gap-3 p-6 text-center">
          <span className="arcade-display chaos-serif text-[44px] leading-none text-[#C92A35]">☠</span>
          <div>
            <p className="text-[11px] font-bold uppercase tracking-[0.2em] text-[#C92A35]">
              Torches extinguished
            </p>
            <h2 className="arcade-display chaos-serif text-[38px] font-black leading-none text-[#DBA74E]">RUN OVER</h2>
            <p className="mt-1 text-[13px] text-muted">
              {chaosGlyph(view.run.archetypeIcon)} {grimCopy(view.run.archetypeName)} · {view.run.matchesPlayed} matches · {view.run.wins} wins
              {view.cleared15 ? " · 15-Match Gauntlet Cleared ♛" : ""}
            </p>
          </div>
          <div className="grid w-full max-w-[620px] grid-cols-2 gap-2 text-left sm:grid-cols-4">
            <RunStat label="Crowns" value={view.run.chips.toLocaleString()} />
            <RunStat label="Ascensions" value={String(view.evolutionsForged)} />
            <RunStat label="Peak Fury" value={`x${view.peakComboRun}`} />
            <RunStat label="Max Crowns Held" value={view.maxChipsHeld.toLocaleString()} />
          </div>
          <p className="text-[13px] text-[#A0988A]">
            Your run has been recorded in the Hall of Fame.
          </p>
          <button
            type="button"
            onClick={onBackToHub}
            className="arcade-btn arcade-btn-gold h-11 px-6 text-[14px]"
          >
            Back to Chaos Hub →
          </button>
        </section>
      ) : view.phase === "post_match" && !view.draftPicked ? (
        <section className="flex flex-col gap-3">
          <div className="arcade-panel arcade-panel-gold flex flex-wrap items-center justify-between gap-2 px-4 py-3">
            <div className="arcade-panel-strip arcade-panel-strip-gold w-full">
              <span>RELIC DRAFT · CLAIM 1 OF 3</span>
              <span className="text-[11px]">NEW RELIC / TEMPERED / DARK ASCENSION</span>
            </div>
            <div>
              <p className="text-[13px] text-[#A0988A]">
                Offers favour owned relics, ascension partners, and ready DARK ASCENSIONS. Raise a
                Lv 5 core + catalyst to fuse.
              </p>
            </div>
            <div className="flex items-center gap-2">
              {view.freeRerollsLeft > 0 ? (
                <span className="arcade-chip border-[#4C8074]/60 text-[#C6D9D2]">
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
                  ? "Scrying…"
                  : view.rerollFree
                    ? "Free Tavern Reroll"
                    : `Tavern Reroll · ${view.rerollCost} Crowns`}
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
                    <span className="flex h-12 w-12 shrink-0 items-center justify-center rounded border border-[#3A343D] bg-[#070709] text-[27px] shadow-[0_3px_0_rgba(0,0,0,0.9)]">
                      {chaosGlyph(card.icon)}
                    </span>
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-1.5">
                        {evolution ? (
                          <span className="chaos-ascension-seal rounded border px-1.5 py-0.5 text-[10px] font-black">
                            DARK ASCENSION
                          </span>
                        ) : card.isNew ? (
                          <span className="rounded border border-[#4C8074]/50 bg-[#4C8074]/15 px-1.5 py-0.5 text-[10px] font-bold tracking-[0.08em] text-[#E6DFCE]">
                            NEW RELIC
                          </span>
                        ) : (
                          <span className="rounded border border-[#7C8D99]/50 bg-[#7C8D99]/15 px-1.5 py-0.5 text-[10px] font-bold tracking-[0.08em] text-[#E6DFCE]">
                            Lv {card.currentLevel} → Lv {card.offeredLevel}
                          </span>
                        )}
                        <span className={cn("text-[10px] font-bold uppercase tracking-[0.1em]", RARITY_TEXT[card.rarity] ?? "text-muted")}>
                          {grimCopy(card.rarityLabel)}
                        </span>
                      </div>
                      <h3 className="arcade-display mt-1 text-[19px] font-black leading-tight text-paper">{grimCopy(card.name)}</h3>
                    </div>
                  </div>
                  {evolution && card.ingredients.length > 0 ? (
                    <div className="arcade-subpanel mt-3 flex flex-wrap items-center gap-1.5 border-[#DBA74E]/50 px-2 py-1.5 text-[13px] font-bold text-[#DBA74E]">
                      {card.ingredientIcons.map((icon, ingredientIndex) => (
                        <span key={`${icon}-${ingredientIndex}`} className="inline-flex items-center gap-1">
                          <span className="text-[15px]">{chaosGlyph(icon)}</span>
                          {grimCopy(card.ingredientNames[ingredientIndex])}
                          {ingredientIndex < card.ingredientIcons.length - 1 ? (
                            <span className="mx-1 text-[#DBA74E]">+</span>
                          ) : null}
                        </span>
                      ))}
                    </div>
                  ) : null}
                  <p className="mt-2 flex-1 text-[13px] leading-relaxed text-[#C9C1B0]">{grimCopy(card.description)}</p>
                  <p className="arcade-subpanel mt-2 px-2.5 py-1.5 text-[13px] font-bold text-paper/95">
                    {grimCopy(card.levelSummary)}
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
                    {busy === "draft"
                      ? evolution
                        ? "Ascending…"
                        : "Claiming…"
                      : evolution
                        ? "DARK ASCENSION"
                        : `Claim ${grimCopy(card.name)}`}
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
              <div className="arcade-panel chaos-tavern-table p-3">
                <div className="arcade-panel-strip arcade-panel-strip-gold">
                  <span>THE TAVERN · CONTRACT DOSSIERS</span>
                  <span className="inline-flex items-center gap-1 text-[11px]">
                    <CrownEmblem /> {view.run.chips.toLocaleString()}
                  </span>
                </div>
                <p className="mb-2 text-[13px] text-[#A0988A]">
                  Unseal three sellsword dossiers laid on dark oak and bind one to your banner.
                  Replaces the weakest at that role (or fills the bench).
                </p>
                <div className="grid gap-2 sm:grid-cols-3">
                  {view.packs.map((pack) => {
                    const tone =
                      pack.tier === "bronze"
                        ? "border-[#B8873D]/45 bg-[#B8873D]/10 hover:bg-[#B8873D]/16"
                        : pack.tier === "gold"
                          ? "border-[#DBA74E]/55 bg-[#B8873D]/14 hover:bg-[#B8873D]/22"
                          : "border-[#71428F]/60 bg-[#71428F]/15 hover:bg-[#71428F]/24";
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
                        <span className="chaos-sigil text-[24px] text-[#B8873D]">
                          {contractSigil(pack.tier)}
                        </span>
                        <span className="arcade-display text-[14px] font-black text-[#E6DFCE]">
                          {contractTitle(pack.tier)}
                        </span>
                        <span className="text-[11px] font-bold uppercase tracking-[0.1em] text-[#A0988A]">
                          {contractSubtitle(pack.tier)}
                        </span>
                        <span className="inline-flex items-center gap-1 text-[13px] font-semibold tabnum text-[#DBA74E]">
                          <CrownEmblem /> {pack.cost}
                        </span>
                        <span className="text-[11px] uppercase tracking-[0.08em] text-[#6E675F]">
                          {busy === `pack-${pack.tier}`
                            ? "Unsealing…"
                            : pack.affordable
                              ? "Unseal dossier"
                              : "Not enough Crowns"}
                        </span>
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="arcade-panel p-3">
                <div className="arcade-panel-strip arcade-panel-strip-cyan">
                  <span>ONE-MATCH RITES</span>
                  <span className="text-[11px]">NEXT FIXTURE ONLY · MAX 1</span>
                </div>
                <p className="mb-2 text-[13px] text-[#A0988A]">
                  Dark one-match rites for the next fixture only. Seal one before you advance.
                </p>
                {view.activeBooster ? (
                  <div className="arcade-subpanel flex items-center gap-2 border-[#4C8074]/60 px-3 py-2 text-[13px]">
                    <span className="text-[20px]">{chaosGlyph(view.activeBooster.icon)}</span>
                    <div>
                      <p className="font-black text-[#C6D9D2]">
                        {grimCopy(view.activeBooster.name)} ACTIVE NEXT MATCH
                      </p>
                      <p className="text-[13px] text-[#A0988A]">{grimCopy(view.activeBooster.description)}</p>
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
                        <span className="text-[15px] font-black normal-case">
                          {chaosGlyph(booster.icon)} {grimCopy(booster.name)}
                        </span>
                        <span className="text-[13px] font-medium normal-case text-paper/80">
                          {grimCopy(booster.description)}
                        </span>
                        <span className="inline-flex items-center gap-1 text-[12px] font-black tabnum text-[#DBA74E]">
                          <CrownEmblem /> {booster.cost}
                        </span>
                      </button>
                    ))}
                  </div>
                )}
              </div>

              <div className="arcade-panel p-3">
                <div className="arcade-panel-strip arcade-panel-strip-magenta">
                  <span>THE BLOOD ALTAR</span>
                  <span className="text-[11px]">RITES OF FLESH AND IRON</span>
                </div>
                <p className="mb-2 text-[13px] text-[#A0988A]">
                  Choose a squad player and set them upon the iron wheel: +5 random attribute · Stat
                  Clone · Role Flip · Supercharge +3 all · or Cursed Knees (-10% max stamina). A
                  Warded Ritual (+{view.insuredMutationCost} Crowns) bars the dark outcomes; Purge
                  Affliction removes Cursed Knees.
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
                    <div className="chaos-ritual-wheel" data-spinning={spinning ? "true" : "false"}>
                      <span className="chaos-ritual-glyph">☠</span>
                    </div>
                    {selectedPlayer ? (
                      <div className="arcade-subpanel border-[#9E1F28]/60 px-2.5 py-2 text-[13px] text-[#A0988A]">
                        <p className="arcade-display text-[14px] font-black text-paper">
                          {selectedPlayer.name}
                        </p>
                        <p className="mt-0.5">
                          {selectedPlayer.positionLabel} · OVR {selectedPlayer.overall} · {selectedPlayer.age} yrs
                        </p>
                        <div className="mt-1.5 grid grid-cols-3 gap-1 text-[13px] tabnum">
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
                        "rounded border px-2.5 py-1.5 text-[13px] font-bold transition-colors",
                        insuredSpin
                          ? "border-[#4C8074] bg-[#4C8074]/18 text-[#C6D9D2]"
                          : "border-[#2D2930] bg-[#070709]/70 text-[#A0988A] hover:border-[#4C8074]/50",
                      )}
                    >
                      {insuredSpin
                        ? `WARDED RITUAL BOUND (+${view.insuredMutationCost})`
                        : `Warded Ritual (+${view.insuredMutationCost} Crowns)`}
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
                      {spinning
                        ? "The wheel grinds…"
                        : `Turn the Wheel · ${insuredSpin ? view.insuredMutationCost : view.mutationCost} Crowns`}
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
                        Purge Affliction · {view.cleanseCurseCost} Crowns
                      </button>
                    ) : null}
                    {view.lastMutation ? (
                      <div
                        key={`${view.lastMutation.title}-${view.lastMutation.changes.length}-${view.lastMutation.detail}`}
                        className="arcade-panel arcade-panel-gold casino-wheel-spin px-2.5 py-2"
                      >
                        <p className="text-[13px] font-black text-[#E6DFCE]">
                          {grimCopy(view.lastMutation.title)}
                        </p>
                        <p className="text-[13px] text-muted">
                          {grimCopy(view.lastMutation.playerName)}: {grimCopy(view.lastMutation.detail)}
                        </p>
                        {view.lastMutation.changes.length > 0 ? (
                          <div className="mt-1 flex flex-wrap gap-1">
                            {view.lastMutation.changes.map((change) => (
                              <span
                                key={change.attribute}
                                className="rounded border border-[#2D2930] bg-[#070709] px-1.5 py-0.5 text-[11px] font-bold tabnum text-[#7C8D99]"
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
                  <span>RELIC FORGE</span>
                  <span className="text-[11px]">
                    NEXT TEMPER · {view.perkUpgradeCost} CROWNS
                    {view.perkLevelTokens > 0 ? ` · ${view.perkLevelTokens} FREE TEMPER${view.perkLevelTokens === 1 ? "" : "S"}` : ""}
                  </span>
                </div>
                <p className="mb-2 text-[13px] text-[#A0988A]">
                  Temper any owned relic by +1 Lv. Each strike costs more; raise a Lv 4 core to Lv 5
                  to unlock its dark ascension.
                </p>
                {upgradeablePerks.length === 0 ? (
                  <p className="arcade-subpanel px-2.5 py-2 text-[13px] text-muted">
                    No relics can be tempered right now.
                  </p>
                ) : (
                  <div className="flex max-h-[190px] flex-col gap-1 overflow-y-auto pr-1">
                    {upgradeablePerks.map((badge) => (
                      <div
                        key={badge.id}
                        className="arcade-subpanel flex items-center justify-between gap-2 px-2 py-1.5"
                      >
                        <span className="min-w-0 truncate text-[13px] font-bold text-paper">
                          {chaosGlyph(badge.icon)} {grimCopy(badge.name)}{" "}
                          <span className="text-[#DBA74E]">Lv {badge.level} → {badge.level + 1}</span>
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
                            <CrownEmblem className="mr-1" />
                            {view.perkUpgradeCost}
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
                              Free temper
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
                  <span>SURGEON'S TABLE</span>
                  <span className="text-[11px]">STEADY HANDS · {view.statClinicCost} CROWNS</span>
                </div>
                <p className="mb-2 text-[13px] text-[#A0988A]">
                  Choose a patient for the surgeon's table: guaranteed +2 to their 3 key attributes
                  (capped at 20, no curse risk). The price climbs with every visit.
                </p>
                <div className="grid gap-2 md:grid-cols-[1fr_170px]">
                  <select
                    value={clinicPlayerId ?? ""}
                    onChange={(event) => setClinicPlayerId(Number(event.target.value))}
                    className="rounded border border-[#2D2930] bg-[#0B0A0C] px-2 py-2 text-[13px] font-semibold text-paper"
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
                    Operate · <CrownEmblem className="mx-1" /> {view.statClinicCost}
                  </button>
                </div>
                {view.lastClinic ? (
                  <div className="arcade-subpanel mt-2 px-2.5 py-1.5 text-[13px]">
                    <p className="font-black text-[#C6D0D5]">
                      {grimCopy(view.lastClinic.playerName)} operated on for {view.lastClinic.cost} Crowns
                    </p>
                    <div className="mt-1 flex flex-wrap gap-1">
                      {view.lastClinic.changes.map((change) => (
                        <span
                          key={change.attribute}
                          className="rounded border border-[#2D2930] bg-[#070709] px-1.5 py-0.5 text-[11px] font-bold tabnum text-[#7C8D99]"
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
                  <span>FIELD TRIAGE &amp; TORCHES</span>
                  <span className="text-[11px]">THE INFIRMARY</span>
                </div>
                <p className="mb-2 text-[13px] text-[#A0988A]">
                  Stitch the wounded or buy back an extinguished Torch at a grim price.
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
                    <p className="text-[13px] font-black">Field Triage</p>
                    <p className="text-[13px] font-medium normal-case text-[#C6D9D2]">
                      Haul every exhausted player back to full stamina.
                    </p>
                    <p className="mt-1 inline-flex items-center gap-1 text-[12px] font-semibold tabnum text-[#DBA74E]">
                      <CrownEmblem /> {view.tonicStaminaCost}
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
                    <p className="text-[13px] font-black">Laudanum</p>
                    <p className="text-[13px] font-medium normal-case text-[#EAD3CD]">
                      Re-light 1 lost Torch (max 3).
                    </p>
                    <p className="mt-1 inline-flex items-center gap-1 text-[12px] font-semibold tabnum text-[#DBA74E]">
                      <CrownEmblem /> {view.tonicHeartCost}
                    </p>
                  </button>
                </div>
                <div className="arcade-subpanel mt-2 flex items-center gap-2 px-2.5 py-1.5 text-[13px]">
                  <CasinoHearts hearts={view.run.hearts} />
                  <span className="text-muted">
                    {view.run.hearts === 3
                      ? "All torches burning"
                      : view.run.hearts === 1
                        ? "One more dark night ends the run."
                        : "A torch gutters — re-light it if you can."}
                  </span>
                </div>
              </div>

              <div className="arcade-panel p-3">
                <div className="arcade-panel-strip arcade-panel-strip-cyan">
                  <span>ACTIVE RELICS</span>
                  <span className="text-[11px]">{view.perks.length} BOUND</span>
                </div>
                <div className="mt-2 flex flex-wrap gap-1.5">
                  {view.perks.map((badge) => (
                    <PerkBadge key={badge.id} badge={badge} compact />
                  ))}
                </div>
                <div className="arcade-subpanel mt-3 grid grid-cols-2 gap-2 p-2.5 text-[13px] text-[#A0988A]">
                  <span>Ascensions forged <b className="text-[#9A63BD]">{view.evolutionsForged}</b></span>
                  <span>Clean sheets <b className="text-[#E6DFCE]">{view.cleanSheetsRun}</b></span>
                  <span>Peak Fury <b className="text-[#DBA74E]">x{view.peakComboRun}</b></span>
                  <span>Blood Moon triggers <b className="text-[#C92A35]">{view.totalFeverTriggers}</b></span>
                </div>
              </div>

              <button
                type="button"
                onClick={() => void nextMatch()}
                disabled={busy !== null || pendingPack !== null || !view.draftPicked}
                className="arcade-next-btn h-14 px-5"
              >
                {busy === "next"
                  ? "Summoning the next adversary…"
                  : view.cleared15 && view.run.matchNumber === 15 && view.phase === "post_match"
                    ? "DESCEND INTO ENDLESS #1 →"
                    : "NEXT MATCH →"}
              </button>
              {pendingPack ? (
                <p className="text-center text-[11px] text-[#DBA74E]">
                  Bind a sellsword from the Tavern Contract to unlock the next fixture.
                </p>
              ) : null}
            </div>
          </div>
        </section>
      )}

      {/* The Spoils — Iron Ledger Modal */}
      {showPayout && payout ? (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4">
          <div className="arcade-scoreboard-modal casino-card-in w-full max-w-[680px] p-5">
            <div className="arcade-panel-strip arcade-panel-strip-gold mb-3">
              <span>THE SPOILS</span>
              <span className="text-[11px]">IRON LEDGER</span>
            </div>
            <div className="flex items-start justify-between gap-3">
              <div>
                <p className="text-[12px] font-bold uppercase tracking-[0.2em] text-[#7C8D99]">
                  SPOILS OF THE PITCH
                </p>
                <h2 className="arcade-display chaos-serif mt-1 text-[28px] font-black leading-none text-[#DBA74E]">
                  {summary?.won ? "THE SPOILS ARE CLAIMED!" : "A cold cut for a cold night"}
                </h2>
                {summary ? (
                  <p className="text-[13px] text-[#A0988A]">
                    {summary.won ? "Victory" : "Defeat"} · {summary.homeGoals}–{summary.awayGoals} vs {grimCopy(summary.opponentName)}
                  </p>
                ) : null}
              </div>
              <CasinoHearts hearts={view.run.hearts} />
            </div>

            <div className="arcade-subpanel mt-4 flex flex-col gap-2 p-3">
              <PayoutRow label="Base Victory Tithe" value={payout.baseWinBonus} index={0} />
              <PayoutRow label="Goals Scored" value={payout.goalsBonus} index={1} />
              <PayoutRow label="Clean Sheet Tithe" value={payout.cleanSheetBonus} index={2} />
              <PayoutRow label="Adversary Slain Tithe" value={payout.bossBonus} index={3} />
              <PayoutRow label="Peak Fury Multiplier" value={payout.comboBonus} index={4} />
              <PayoutRow label="Live Crowns" value={payout.liveChips} index={5} />
              <PayoutRow label="Reckless Valour Bonus" value={payout.highRollerBonus} index={6} />
              {payout.fortressBonusChips > 0 ? (
                <PayoutRow label="Fortress Clean Sheet Tithe" value={payout.fortressBonusChips} index={7} />
              ) : null}
              <div
                className="mt-2 flex items-center justify-between border-t border-[#2D2930] pt-3"
              >
                <span className="arcade-display chaos-serif text-[18px] font-black tracking-[0.08em] text-[#E6DFCE]">
                  TOTAL CROWNS
                </span>
                <span className="arcade-total-count inline-flex items-center gap-1 text-[34px] font-black tabnum">
                  <CrownEmblem large />
                  {countedTotal.toLocaleString()}
                </span>
              </div>
            </div>

            {summary ? (
              <div className="mt-3 flex flex-wrap gap-x-4 gap-y-1 text-[13px] text-[#A0988A]">
                <span>Peak Fury <b className="text-[#DBA74E]">x{summary.peakCombo}</b></span>
                <span>Blood Moon triggers <b className="text-[#C92A35]">{summary.feverTriggers}</b></span>
                <span>Top scorer <b className="text-paper">{grimCopy(summary.topScorerName)} ({summary.topScorerGoals})</b></span>
                {summary.cleanSheet ? <span className="text-[#7C8D99]">Clean sheet ✓</span> : null}
              </div>
            ) : null}

            {view.lastChallengesCompleted.length > 0 ? (
              <div className="mt-3 flex flex-col gap-2">
                {view.lastChallengesCompleted.map((challenge) => (
                  <div
                    key={challenge.id}
                    className="arcade-panel arcade-panel-gold casino-toast-in flex items-center gap-2 px-3 py-2"
                  >
                    <span className="text-[22px]">{chaosGlyph(challenge.icon)}</span>
                    <div>
                      <p className="text-[13px] font-black text-[#DBA74E]">
                        DEED FULFILLED! {grimCopy(challenge.name)}
                      </p>
                      <p className="text-[13px] text-[#A0988A]">{grimCopy(challenge.rewardLabel)}</p>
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
                ? "CLAIM YOUR CROWN →"
                : view.runOver
                  ? "SEE RUN SUMMARY →"
                  : view.draftPicked
                    ? "ENTER THE TAVERN →"
                    : "CONTINUE TO RELIC DRAFT →"}
            </button>
          </div>
        </div>
      ) : null}

      {/* Tavern Contract reveal modal */}
      {pendingPack ? (
        <div className="fixed inset-0 z-40 flex items-center justify-center bg-black/75 p-4">
          <div className="arcade-scoreboard-modal casino-card-in w-full max-w-[980px] p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <p className="text-[12px] font-bold uppercase tracking-[0.2em] text-[#7C8D99]">
                  THE TAVERN · {contractSubtitle(pendingPack.tier)} · UNSEALED
                </p>
                <h2 className="arcade-display chaos-serif text-[26px] font-black leading-none text-[#DBA74E]">
                  {contractTitle(pendingPack.tier)}
                </h2>
                <p className="text-[13px] text-[#A0988A]">
                  Choose one sellsword for your banner. Auto-replaces the weakest at that role (or
                  fills the bench).
                </p>
              </div>
              <span className="inline-flex items-center gap-1 text-[12px] font-bold text-[#DBA74E]">
                <CrownEmblem /> {view.run.chips.toLocaleString()}
              </span>
            </div>
            <div className="mt-3 grid gap-3 md:grid-cols-3">
              {pendingPack.players.map((entry, index) => {
                const player = entry.player;
                const replacement = entry.replacement;
                const upgrade = replacement.overallDelta >= 0;
                return (
                  <article
                    key={player.id}
                    className="arcade-foil-card arcade-pack-reveal flex flex-col border-[#B8873D]/45 bg-gradient-to-b from-[#2A241B] to-[#100E0C] p-3"
                    style={{ animationDelay: `${index * 110}ms` }}
                  >
                    <div className="flex items-center gap-2">
                      <span className="flex h-10 w-10 items-center justify-center rounded border border-[#3A343D] bg-[#070709] text-[14px] font-bold text-[#DBA74E] shadow-[0_2px_0_rgba(0,0,0,0.9)]">
                        {player.positionGroup}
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
                      <span className="arcade-display arcade-on-bright rounded border-2 border-black bg-[#DBA74E] px-2 py-1 text-[18px] font-black tabnum shadow-[2px_2px_0_#000]">
                        {player.overall}
                      </span>
                    </div>
                    <div className="mt-2 grid grid-cols-3 gap-1 text-[13px] text-[#A0988A]">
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
                        upgrade ? "border-[#4C8074]/60" : "border-[#C92A35]/70",
                      )}
                    >
                      {replacement.fillsBench ? (
                        <span className={cn(upgrade ? "text-[#C6D9D2]" : "text-[#C92A35]")}>
                          JOINS THE BENCH ({player.position})
                        </span>
                      ) : (
                        <span className={upgrade ? "text-[#C6D9D2]" : "text-[#C92A35]"}>
                          REPLACES: {replacement.replacesName} ({replacement.replacesPosition} · OVR{" "}
                          {replacement.replacesOverall} → OVR {replacement.newOverall},{" "}
                          {replacement.overallDelta >= 0 ? "+" : ""}
                          {replacement.overallDelta})
                          <span className="mt-1 block text-[11px] font-black uppercase tracking-[0.06em] text-[#DBA74E]">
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
                        ? "Binding…"
                        : `Bind ${player.name.split(" ")[0]}`}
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
      <span className="text-[15px] font-semibold text-[#C9C1B0]">{label}</span>
      <span
        className={cn(
          "arcade-display font-black tabnum",
          value > 0 ? "text-[#DBA74E]" : "text-faint",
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
      <p className="text-[11px] font-bold uppercase tracking-[0.12em] text-[#A0988A]">{label}</p>
      <p className="mt-0.5 truncate text-[17px] font-bold tabnum text-[#DBA74E]">{value}</p>
    </div>
  );
}
