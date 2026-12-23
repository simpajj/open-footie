import { useCallback, useEffect, useState } from "react";

import { commands } from "../bindings";
import {
  CasinoChipAmount,
  CasinoHearts,
  CrownEmblem,
  RARITY_CLASS,
  RARITY_TEXT,
} from "../components/CasinoBits";
import { ErrorBlock, LoadingBlock } from "../components/ui";
import type { CasinoHubView, CasinoRunView } from "../lib/models";
import { cn } from "../lib/format";
import {
  MODE_SUBTITLE,
  MODE_TAGLINE,
  MODE_TITLE,
  chaosError,
  chaosGlyph,
  grimCopy,
  modifierName,
  modifierSigil,
  shortMatchLabel,
} from "../casino/chaosTheme";

type Tab = "play" | "codex" | "challenges" | "hall";

const TABS: Array<{ value: Tab; label: string }> = [
  { value: "play", label: "Play" },
  { value: "codex", label: "Codex" },
  { value: "challenges", label: "Challenges" },
  { value: "hall", label: "Hall of Fame" },
];

const GROUP_LABELS: Record<string, string> = {
  Core: "Core Rites",
  "Team Mastery": "Blood Craft",
  "High-Stakes": "High Stakes",
};

export function CasinoHubScreen({
  onOpenRun,
}: {
  onOpenRun: (view: CasinoRunView) => void;
}) {
  const [hub, setHub] = useState<CasinoHubView | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<Tab>("play");
  const [selectedArchetype, setSelectedArchetype] = useState<string | null>(null);
  const [selectedModifiers, setSelectedModifiers] = useState<string[]>([]);
  const [confirmAbandon, setConfirmAbandon] = useState(false);
  const [confirmOverwrite, setConfirmOverwrite] = useState(false);

  const loadHub = useCallback(async () => {
    try {
      const next = await commands.casinoGetHub();
      setHub(next);
      setError(null);
      if (!selectedArchetype) {
        const firstUnlocked = next.archetypes.find((entry) => entry.unlocked);
        if (firstUnlocked) setSelectedArchetype(firstUnlocked.id);
      }
    } catch (cause) {
      setError(chaosError(cause));
    } finally {
      setLoading(false);
    }
  }, [selectedArchetype]);

  useEffect(() => {
    void loadHub();
  }, [loadHub]);

  const resumeRun = async () => {
    if (busy) return;
    setBusy("resume");
    setError(null);
    try {
      const view = await commands.casinoPrepareMatch();
      onOpenRun(view);
    } catch (cause) {
      setError(chaosError(cause));
    } finally {
      setBusy(null);
    }
  };

  const abandonRun = async () => {
    if (busy) return;
    setBusy("abandon");
    setError(null);
    try {
      const next = await commands.casinoAbandonRun();
      setHub(next);
      setConfirmAbandon(false);
    } catch (cause) {
      setError(chaosError(cause));
    } finally {
      setBusy(null);
    }
  };

  const performStart = async (abandonFirst: boolean) => {
    if (!hub || !selectedArchetype || busy) return;
    setBusy("start");
    setError(null);
    try {
      if (abandonFirst) {
        await commands.casinoAbandonRun();
      }
      const seed =
        ((Date.now() % 1_000_000_000) + Math.floor(Math.random() * 1_000_000)) %
        1_000_000_000;
      const view = await commands.casinoStartRun(
        selectedArchetype,
        seed,
        selectedModifiers,
      );
      setConfirmOverwrite(false);
      onOpenRun(view);
    } catch (cause) {
      setError(chaosError(cause));
      if (abandonFirst) {
        const refreshed = await commands.casinoGetHub().catch(() => null);
        if (refreshed) setHub(refreshed);
      }
    } finally {
      setBusy(null);
    }
  };

  const startRun = async () => {
    if (!hub || !selectedArchetype || busy) return;
    const activeNow = hub.activeRun && hub.activeRun.phase !== "run_over";
    if (activeNow) {
      setConfirmOverwrite(true);
      return;
    }
    await performStart(false);
  };

  if (loading && !hub) {
    return (
      <div className="mx-auto w-full max-w-[1520px] px-3 py-4 lg:px-6">
        <LoadingBlock label="Opening the gates of the abyss" />
      </div>
    );
  }

  if (!hub) {
    return (
      <div className="mx-auto w-full max-w-[1520px] px-3 py-4 lg:px-6">
        <ErrorBlock message={error ?? "Chaos Hub could not load."} />
      </div>
    );
  }

  const active = hub.activeRun;
  const selectedArchetypeView = hub.archetypes.find((entry) => entry.id === selectedArchetype);
  const selectedLocked = selectedArchetypeView?.unlocked === false;
  const toggleModifier = (id: string) => {
    setSelectedModifiers((current) =>
      current.includes(id) ? current.filter((entry) => entry !== id) : [...current, id],
    );
  };
  const selectedModifierScore = selectedModifiers.reduce((total, id) => {
    const modifier = hub.modifiers.find((entry) => entry.id === id);
    return total * (modifier?.scoreMultiplier ?? 1);
  }, 1);
  const modifierById = new Map(hub.modifiers.map((entry) => [entry.id, entry]));
  const challengeGroups = ["Core", "Team Mastery", "High-Stakes"];

  return (
    <div className="chaos-grim mx-auto flex h-full min-h-0 w-full max-w-[1520px] flex-col gap-3 overflow-hidden px-3 py-3 sm:px-4 lg:px-6 lg:py-4">
      <header className="arcade-panel flex shrink-0 flex-wrap items-center gap-3 px-4 py-3">
        <div className="flex items-center gap-3">
          <span className="chaos-sigil flex h-12 w-12 items-center justify-center rounded border border-[#B8873D]/55 bg-[#0F0E11] text-[26px] text-[#C92A35] shadow-[0_3px_0_rgba(0,0,0,0.92)]">
            ☠
          </span>
          <div>
            <h1 className="arcade-display chaos-serif text-[26px] font-black leading-none text-[#DBA74E]">
              {MODE_TITLE}
            </h1>
            <p className="mt-1 text-[13px] font-medium text-[#A0988A]">
              {MODE_TAGLINE} · {MODE_SUBTITLE}
            </p>
          </div>
        </div>
        <div className="ml-auto flex flex-wrap items-center gap-2">
          <span className="arcade-chip">
            CODEX <span className="arcade-cyan-text">{hub.discoveredCount}/{hub.codexTotal}</span>
          </span>
          <span className="arcade-chip">
            CHALLENGES <span className="arcade-gold-text">{hub.completedChallenges}/{hub.challengeTotal}</span>
          </span>
        </div>
      </header>

      {error ? <ErrorBlock message={error} /> : null}

      <div className="flex shrink-0 flex-wrap items-end gap-1.5 border-b-2 border-[#2D2930]">
        {TABS.map((entry) => (
          <button
            key={entry.value}
            type="button"
            onClick={() => setTab(entry.value)}
            className={cn("arcade-tab", tab === entry.value && "arcade-tab-active")}
          >
            {entry.label}
            {entry.value === "codex" ? (
              <span className="ml-1.5 opacity-75">{hub.discoveredCount}/{hub.codexTotal}</span>
            ) : null}
            {entry.value === "challenges" ? (
              <span className="ml-1.5 opacity-75">{hub.completedChallenges}/{hub.challengeTotal}</span>
            ) : null}
          </button>
        ))}
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto pr-1">
        {tab === "play" ? (
          <div className="flex flex-col gap-4">
            {active ? (
              <section className="arcade-panel arcade-panel-gold relative overflow-hidden p-4">
                <div className="flex flex-wrap items-center gap-4">
                  <span className="flex h-14 w-14 items-center justify-center rounded border border-[#3A343D] bg-[#070709] text-[30px] shadow-[0_3px_0_rgba(0,0,0,0.9)]">
                    {chaosGlyph(active.archetypeIcon)}
                  </span>
                  <div className="min-w-0 flex-1">
                    <p className="text-[11px] font-semibold uppercase tracking-[0.16em] text-[#DBA74E]">
                      Active Run · {grimCopy(active.archetypeName)}
                    </p>
                    <p className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-[14px] font-semibold text-paper">
                      <span>{shortMatchLabel(active.matchLabel)}</span>
                      <CasinoHearts hearts={active.hearts} />
                      <CasinoChipAmount value={active.chips} />
                      <span className="text-[13px] font-normal text-muted">
                        {active.matchesPlayed} played · {active.evolutionsForged} ascension{active.evolutionsForged === 1 ? "" : "s"}
                      </span>
                    </p>
                    <p className="mt-1 text-[13px] text-[#A0988A]">
                      {active.phase === "awaiting_endless_choice"
                        ? "Gauntlet cleared — resume to Bank Victory or descend into Endless."
                        : active.phase === "post_match"
                          ? "The Tavern is open — resume to claim your relic and upgrades."
                          : `Next: ${grimCopy(active.opponentName)}${active.bossTitle ? ` · DREAD ADVERSARY: ${grimCopy(active.bossTitle)}` : ` (rating ${active.opponentRating ?? "?"})`}`}
                    </p>
                    {active.bossGimmick && active.phase !== "post_match" ? (
                      <p className="mt-1 text-[13px] font-bold text-[#C92A35]">
                        ⚠ {grimCopy(active.bossGimmick)}
                      </p>
                    ) : null}
                    {active.runModifiers.length > 0 ? (
                      <p className="mt-1 flex flex-wrap items-center gap-1.5 text-[12px] font-bold text-[#7C8D99]">
                        <span>OATHS &amp; CURSES</span>
                        {active.runModifiers.map((id) => {
                          const modifier = modifierById.get(id);
                          return (
                            <span key={id} className="arcade-chip border-[#7C8D99]/50 text-[#C6D0D5]">
                              {modifierSigil(id)} {modifierName(id, modifier?.name)}
                            </span>
                          );
                        })}
                        <span className="text-[#DBA74E]">
                          x{(active.scoreMultiplier ?? 1).toFixed(2)} MULTIPLIER
                        </span>
                      </p>
                    ) : null}
                  </div>
                  <div className="flex shrink-0 flex-wrap items-center gap-2">
                    {confirmAbandon ? (
                      <>
                        <button
                          type="button"
                          onClick={() => void abandonRun()}
                          disabled={busy !== null}
                          className="arcade-btn arcade-btn-danger h-9 px-3 text-[12px]"
                        >
                          {busy === "abandon" ? "Abandoning…" : "Confirm abandon"}
                        </button>
                        <button
                          type="button"
                          onClick={() => setConfirmAbandon(false)}
                          className="arcade-btn arcade-btn-dark h-9 px-3 text-[12px]"
                        >
                          Cancel
                        </button>
                      </>
                    ) : (
                      <>
                        <button
                          type="button"
                          onClick={() => void resumeRun()}
                          disabled={busy !== null}
                          className="arcade-btn arcade-btn-gold h-10 px-4 text-[14px]"
                        >
                          {busy === "resume" ? "Loading…" : "Resume Run"}
                        </button>
                        <button
                          type="button"
                          onClick={() => setConfirmAbandon(true)}
                          disabled={busy !== null}
                          className="arcade-btn arcade-btn-dark h-10 px-3 text-[12px]"
                        >
                          Abandon Run
                        </button>
                      </>
                    )}
                  </div>
                </div>
              </section>
            ) : null}

            <section>
              <div className="mb-2 flex items-center justify-between gap-2">
                <div>
                  <h2 className="arcade-display chaos-serif text-[19px] font-black text-[#E6DFCE]">
                    Starter Squads
                  </h2>
                  <p className="mt-0.5 text-[13px] text-[#A0988A]">
                    Eight sworn companies, each bound to a unique banner passive and a Lv 1 signature
                    relic. Four answer your call from the start; four must be earned in blood.
                  </p>
                </div>
              </div>
              <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-4">
                {hub.archetypes.map((archetype) => {
                  const selected = selectedArchetype === archetype.id;
                  return (
                    <button
                      key={archetype.id}
                      type="button"
                      disabled={!archetype.unlocked}
                      onClick={() => setSelectedArchetype(archetype.id)}
                      className={cn(
                        "arcade-fighter-card relative overflow-visible",
                        selected && archetype.unlocked && "arcade-fighter-selected",
                        !archetype.unlocked && "arcade-fighter-locked",
                      )}
                    >
                      {archetype.unlocked ? (
                        selected ? (
                          <span className="arcade-stamp">SWORN</span>
                        ) : (
                          <span className="arcade-stamp arcade-stamp-ready">FOR HIRE</span>
                        )
                      ) : (
                        <span className="arcade-stamp arcade-stamp-locked">LOCKED</span>
                      )}
                      <div className="arcade-fighter-banner">
                        <span className="arcade-fighter-icon">
                          {archetype.unlocked ? chaosGlyph(archetype.icon) : "☠"}
                        </span>
                        <span className="min-w-0 flex-1">
                          <span className="arcade-display chaos-serif block truncate text-[17px] font-black leading-tight">
                            {grimCopy(archetype.name)}
                          </span>
                          <span className="block truncate text-[13px] font-semibold uppercase tracking-[0.06em] text-[#A0988A]">
                            {grimCopy(archetype.tagline)}
                          </span>
                        </span>
                      </div>
                      <div className="p-3">
                        <p className="text-[13px] leading-relaxed text-[#A0988A]">
                          {grimCopy(archetype.description)}
                        </p>
                        <div className="arcade-subpanel mt-2 border-l-2 border-l-[#4C8074] px-2 py-1.5">
                          <p className="text-[10px] font-bold uppercase tracking-[0.12em] text-[#6E675F]">
                            Banner Passive
                          </p>
                          <p className="text-[12px] font-bold uppercase tracking-[0.06em] text-[#7C8D99]">
                            {grimCopy(archetype.passiveName)}
                          </p>
                          <p className="mt-0.5 text-[13px] font-semibold leading-snug text-paper/95">
                            {grimCopy(archetype.passiveDescription)}
                          </p>
                        </div>
                        <p className="mt-2.5 text-[10px] font-bold uppercase tracking-[0.12em] text-[#6E675F]">
                          Signature Relic
                        </p>
                        <div className="mt-1 flex flex-wrap items-center gap-2 text-[13px]">
                          <span className="arcade-chip border-[#B8873D]/60 text-[#DBA74E]">
                            <CrownEmblem /> {archetype.startingChips} CROWNS
                          </span>
                          <span className="arcade-chip">
                            {chaosGlyph(archetype.starterPerkIcon)} {grimCopy(archetype.starterPerkName)} LV 1
                          </span>
                        </div>
                        {!archetype.unlocked ? (
                          <p className="mt-2.5 text-[13px] font-bold uppercase tracking-[0.04em] text-[#C92A35]">
                            Complete {grimCopy(archetype.unlockChallengeName) || "a challenge"} to break the seal
                          </p>
                        ) : null}
                      </div>
                    </button>
                  );
                })}
              </div>
              <div className="arcade-panel mt-3 p-3">
                <div className="arcade-panel-strip arcade-panel-strip-cyan">
                  <span>OATHS &amp; CURSES · OPTIONAL IRON TOGGLES</span>
                  <span className="text-[11px]">
                    {selectedModifiers.length > 0
                      ? `${selectedModifiers.length} BOUND · x${selectedModifierScore.toFixed(2)} MULTIPLIER`
                      : "BIND THEM FOR A HEAVIER MULTIPLIER"}
                  </span>
                </div>
                <div className="mt-2 grid gap-2 md:grid-cols-2 xl:grid-cols-5">
                  {hub.modifiers.map((modifier) => {
                    const selected = selectedModifiers.includes(modifier.id);
                    return (
                      <button
                        key={modifier.id}
                        type="button"
                        disabled={!modifier.unlocked}
                        title={
                          modifier.unlocked
                            ? grimCopy(modifier.description)
                            : `SEALED — ${grimCopy(modifier.unlockHint)}`
                        }
                        onClick={() => toggleModifier(modifier.id)}
                        className={cn(
                          "chaos-oath-toggle px-2.5 py-2 text-left",
                          selected && "chaos-oath-active",
                          !modifier.unlocked && "cursor-not-allowed opacity-45",
                        )}
                      >
                        <div className="flex items-center justify-between gap-1">
                          <span className="truncate text-[12px] font-bold text-[#E6DFCE]">
                            {modifier.unlocked ? modifierSigil(modifier.id) : "✕"}{" "}
                            {modifierName(modifier.id, modifier.name)}
                          </span>
                          <span className="rounded border border-[#B8873D]/50 bg-[#B8873D]/10 px-1.5 py-0.5 text-[10px] font-bold tabnum text-[#DBA74E]">
                            x{(modifier.scoreMultiplier ?? 1).toFixed(2)}
                          </span>
                        </div>
                        <p className="mt-1 text-[12px] leading-snug text-[#A0988A]">
                          {modifier.unlocked
                            ? grimCopy(modifier.description)
                            : `Sealed: ${grimCopy(modifier.unlockHint)}`}
                        </p>
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="arcade-panel mt-3 flex flex-wrap items-center gap-3 px-4 py-3">
                <div className="min-w-0 flex-1 text-[13px] text-[#A0988A]">
                  {selectedArchetypeView && !selectedLocked ? (
                    <>
                      SWORN:{" "}
                      <span className="arcade-display chaos-serif text-[#DBA74E]">
                        {chaosGlyph(selectedArchetypeView.icon)} {grimCopy(selectedArchetypeView.name)}
                      </span>{" "}
                      · 18 blades · 15-match gauntlet + Endless descent
                      {selectedModifiers.length > 0 ? (
                        <>
                          {" "}
                          ·{" "}
                          <span className="font-bold text-[#7C8D99]">
                            x{selectedModifierScore.toFixed(2)} MULTIPLIER
                          </span>
                        </>
                      ) : null}
                    </>
                  ) : (
                    "Select an unsealed company to begin."
                  )}
                </div>
                <button
                  type="button"
                  onClick={() => void startRun()}
                  disabled={!selectedArchetype || selectedLocked || busy !== null}
                  className="arcade-btn arcade-btn-green h-11 px-6 text-[15px]"
                >
                  {busy === "start" ? "Sealing the pact…" : "ENTER THE PITCH"}
                </button>
              </div>
            </section>
          </div>
        ) : null}

        {tab === "codex" ? (
          <div className="flex flex-col gap-3">
            <div className="arcade-panel flex flex-wrap items-center justify-between gap-2 px-4 py-3">
              <div>
                <h2 className="arcade-display chaos-serif text-[19px] font-black text-[#DBA74E]">
                  Codex · {hub.discoveredCount} / {hub.codexTotal} Discovered
                </h2>
                <p className="mt-0.5 text-[13px] text-[#A0988A]">
                  24 temperable base relics, 8 wildcards, and 8 dark ascensions. Fusion rites reveal once
                  both ingredients are discovered.
                </p>
              </div>
              <div className="flex items-center gap-2 text-[13px]">
                <span className="arcade-chip">{hub.discoveredCount}/{hub.codexTotal} RELICS</span>
                <span className="arcade-chip text-[#DBA74E]">
                  {hub.codex.filter((entry) => entry.isEvolved).length} ASCENSIONS
                </span>
              </div>
            </div>
            <div className="grid grid-cols-1 gap-2.5 md:grid-cols-2 xl:grid-cols-4">
              {hub.codex.map((card) => {
                const discovered = card.discovered;
                const rarityClass = RARITY_CLASS[card.rarity] ?? RARITY_CLASS.common;
                return (
                  <article
                    key={card.id}
                    className={cn(
                      "arcade-foil-card relative flex min-h-[196px] flex-col p-3",
                      rarityClass,
                      !discovered && "casino-silhouette",
                      card.isEvolved && discovered && "casino-gold-frame",
                    )}
                  >
                    <div className="flex items-start gap-2">
                      <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded border border-[#3A343D] bg-[#070709] text-[22px] shadow-[0_2px_0_rgba(0,0,0,0.9)]">
                        {discovered ? chaosGlyph(card.icon) : "?"}
                      </span>
                      <div className="min-w-0 flex-1">
                        <p className={cn("arcade-display truncate text-[14px] font-black", discovered ? "text-paper" : "text-faint")}>
                          {discovered ? grimCopy(card.name) : "Unknown Relic"}
                        </p>
                        <p className={cn("text-[10px] font-semibold uppercase tracking-[0.1em]", RARITY_TEXT[card.rarity] ?? "text-muted")}>
                          {discovered ? grimCopy(card.rarityLabel) : "???"}
                          {discovered && card.ownedLevel > 0 ? ` · Lv ${card.ownedLevel}/${card.maxLevel}` : ""}
                        </p>
                      </div>
                      {discovered && !card.unlocked ? (
                        <span className="rounded border border-[#C92A35]/40 bg-[#C92A35]/10 px-1.5 py-0.5 text-[9px] font-semibold text-[#C92A35]">
                          SEALED
                        </span>
                      ) : null}
                    </div>
                    <p className={cn("mt-2 flex-1 text-[13px] leading-relaxed", discovered ? "text-[#C9C1B0]" : "text-faint")}>
                      {discovered
                        ? grimCopy(card.description)
                        : card.unlocked
                          ? "Claim or ascend this relic to reveal its Codex entry."
                          : `Sealed until ${grimCopy(card.unlockChallengeName) || "a deed is fulfilled"}.`}
                    </p>
                    {discovered ? (
                      <>
                        <p className="arcade-subpanel mt-1.5 px-2 py-1 text-[13px] font-bold text-paper/95">
                          {grimCopy(card.levelSummary)}
                        </p>
                        {card.evolutionHint ? (
                          <p className="mt-1.5 text-[12px] font-bold text-[#DBA74E]">
                            ✦ {grimCopy(card.evolutionHint)}
                          </p>
                        ) : null}
                      </>
                    ) : null}
                  </article>
                );
              })}
            </div>
          </div>
        ) : null}

        {tab === "challenges" ? (
          <div className="flex flex-col gap-3">
            <div className="arcade-panel px-4 py-3">
              <h2 className="arcade-display chaos-serif text-[19px] font-black text-[#E6DFCE]">
                Challenges · {hub.completedChallenges} / {hub.challengeTotal} Fulfilled
              </h2>
              <p className="mt-0.5 text-[13px] text-[#A0988A]">
                Deeds are carved in iron across every run. Rewards unseal relics, banners, and Tavern rites.
              </p>
            </div>
            {challengeGroups.map((groupLabel) => {
              const entries = hub.challenges.filter((challenge) => challenge.groupLabel === groupLabel);
              if (entries.length === 0) return null;
              const done = entries.filter((challenge) => challenge.completed).length;
              return (
                <section key={groupLabel}>
                  <div className="mb-1.5 flex items-center justify-between gap-2">
                    <h3 className="arcade-display text-[15px] font-black text-[#7C8D99]">
                      {GROUP_LABELS[groupLabel] ?? groupLabel}
                    </h3>
                    <span className="arcade-chip text-[11px]">
                      {done}/{entries.length} FULFILLED
                    </span>
                  </div>
                  <div className="grid grid-cols-1 gap-2.5 md:grid-cols-2 xl:grid-cols-4">
                    {entries.map((challenge) => (
                      <article
                        key={challenge.id}
                        className={cn(
                          "arcade-panel p-3",
                          challenge.completed && "arcade-panel-gold",
                        )}
                      >
                        <div className="flex items-start gap-2.5">
                          <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded border border-[#3A343D] bg-[#070709] text-[21px] shadow-[0_2px_0_rgba(0,0,0,0.9)]">
                            {chaosGlyph(challenge.icon)}
                          </span>
                          <div className="min-w-0 flex-1">
                            <div className="flex items-center gap-2">
                              <p className="arcade-display truncate text-[14px] font-black text-paper">
                                {grimCopy(challenge.name)}
                              </p>
                              {challenge.completed ? (
                                <span className="rounded border border-[#4C8074]/50 bg-[#4C8074]/15 px-1.5 py-0.5 text-[9px] font-bold text-[#E6DFCE]">
                                  FULFILLED
                                </span>
                              ) : null}
                            </div>
                            <p className="mt-0.5 text-[13px] leading-relaxed text-[#A0988A]">
                              {grimCopy(challenge.description)}
                            </p>
                          </div>
                        </div>
                        <div className="mt-2 flex items-center gap-2">
                          <div className="h-1.5 flex-1 overflow-hidden rounded-sm bg-[#1C1A1F]">
                            <div
                              className={cn(
                                "h-full rounded-sm transition-all",
                                challenge.completed ? "bg-[#4C8074]" : "bg-[#B8873D]/80",
                              )}
                              style={{ width: `${challenge.completed ? 100 : challenge.progressPct}%` }}
                            />
                          </div>
                          <span className="text-[10px] tabnum text-faint">
                            {challenge.completed ? "100%" : `${challenge.progressPct}%`}
                          </span>
                        </div>
                        <p className="arcade-chip mt-2 border-[#B8873D]/60 text-[#DBA74E]">
                          † {grimCopy(challenge.rewardLabel)}
                        </p>
                      </article>
                    ))}
                  </div>
                </section>
              );
            })}
          </div>
        ) : null}

        {tab === "hall" ? (
          <div className="flex flex-col gap-3">
            <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
              <StatCard label="Runs Ended" value={hub.lifetime.runsCompleted.toLocaleString()} />
              <StatCard label="15-Match Gauntlets" value={hub.lifetime.runsCleared15.toLocaleString()} />
              <StatCard label="Matches Fought" value={hub.lifetime.matchesPlayed.toLocaleString()} />
              <StatCard label="Ascensions Forged" value={hub.lifetime.evolutionsForged.toLocaleString()} />
              <StatCard label="Best Peak Fury" value={`x${hub.lifetime.bestPeakCombo}`} />
              <StatCard label="Best Crowns Held" value={hub.lifetime.bestChipsHeld.toLocaleString()} />
              <StatCard label="Deepest Endless Descent" value={hub.lifetime.bestEndlessMatch > 0 ? `Endless #${Math.max(0, hub.lifetime.bestEndlessMatch - 15)}` : "—"} />
              <StatCard label="Adversaries Slain" value={hub.lifetime.bossesBeaten.join(", ") || "—"} />
            </div>
            <div className="arcade-panel p-3">
              <div className="mb-2 flex items-center justify-between gap-2">
                <h2 className="arcade-display chaos-serif text-[19px] font-black text-[#DBA74E]">
                  Hall of Fame
                </h2>
                <span className="arcade-chip text-[11px]">TOP {hub.hallOfFame.length} RUNS</span>
              </div>
              {hub.hallOfFame.length === 0 ? (
                <div className="arcade-subpanel border-dashed px-4 py-8 text-center text-[13px] text-[#6E675F]">
                  No runs recorded yet. Lose all 3 Torches or abandon a run to enter the Hall of Fame.
                </div>
              ) : (
                <div className="overflow-x-auto">
                  <table className="arcade-table w-full min-w-[760px] border-collapse text-[13px]">
                    <thead>
                      <tr className="border-b border-line text-left text-[11px] uppercase tracking-[0.1em] text-faint">
                        <th className="py-1.5 pr-3">#</th>
                        <th className="py-1.5 pr-3">Banner</th>
                        <th className="py-1.5 pr-3">Score</th>
                        <th className="py-1.5 pr-3">Reached</th>
                        <th className="py-1.5 pr-3">Wins</th>
                        <th className="py-1.5 pr-3">Crowns</th>
                        <th className="py-1.5 pr-3">Ascensions</th>
                        <th className="py-1.5 pr-3">Oaths</th>
                        <th className="py-1.5 pr-3">Torches</th>
                        <th className="py-1.5">Champion</th>
                      </tr>
                    </thead>
                    <tbody>
                      {hub.hallOfFame.map((entry, index) => (
                        <tr key={`${entry.seed}-${index}`} className="border-b border-line-soft last:border-0">
                          <td className="py-1.5 pr-3 font-semibold text-faint">{index + 1}</td>
                          <td className="py-1.5 pr-3 font-semibold text-paper">
                            {chaosGlyph(entry.archetypeIcon)} {grimCopy(entry.archetypeName)}
                          </td>
                          <td className="py-1.5 pr-3 font-bold tabnum text-[#DBA74E]">{entry.score.toLocaleString()}</td>
                          <td className="py-1.5 pr-3 tabnum text-muted">
                            {entry.endlessReached > 0 ? `Endless #${entry.endlessReached}` : `Match ${Math.min(entry.matchNumber, 15)}`}
                          </td>
                          <td className="py-1.5 pr-3 tabnum text-muted">{entry.matchesWon}</td>
                          <td className="py-1.5 pr-3 tabnum text-[#DBA74E]">
                            <span className="inline-flex items-center gap-1">
                              <CrownEmblem /> {entry.chips.toLocaleString()}
                            </span>
                          </td>
                          <td className="py-1.5 pr-3 tabnum text-[#9A63BD]">{entry.evolutions}</td>
                          <td className="py-1.5 pr-3">
                            {entry.runModifiers.length > 0 ? (
                              <span className="flex flex-wrap items-center gap-1 text-[11px] font-bold text-[#7C8D99]">
                                {entry.runModifiers.map((id) => (
                                  <span key={id} title={modifierName(id, modifierById.get(id)?.name)}>
                                    {modifierSigil(id)}
                                  </span>
                                ))}
                                <span className="text-[#DBA74E]">
                                  x{(entry.scoreMultiplier ?? 1).toFixed(2)}
                                </span>
                              </span>
                            ) : (
                              <span className="text-faint">—</span>
                            )}
                          </td>
                          <td className="py-1.5 pr-3">
                            <CasinoHearts hearts={entry.heartsLeft} max={3} />
                          </td>
                          <td className="py-1.5">
                            {entry.crown ? (
                              <span className="inline-flex items-center gap-1 rounded border border-[#B8873D]/50 bg-[#B8873D]/15 px-1.5 py-0.5 text-[10px] font-bold text-[#DBA74E]">
                                ♛ Champion
                              </span>
                            ) : (
                              <span className="text-faint">—</span>
                            )}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          </div>
        ) : null}
      </div>

      {confirmOverwrite && active && selectedArchetypeView ? (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4">
          <div className="arcade-scoreboard-modal casino-card-in w-full max-w-[600px] p-5">
            <p className="text-[12px] font-bold uppercase tracking-[0.18em] text-[#C92A35]">
              ⚠ SAVE SLOT OVERWRITE
            </p>
            <h2 className="arcade-display chaos-serif mt-1 text-[30px] font-black leading-none text-[#DBA74E]">
              ABANDON THE CURRENT RUN?
            </h2>
            <p className="mt-3 flex flex-wrap items-center gap-2 text-[14px] font-semibold text-paper">
              <span>
                Active run: {chaosGlyph(active.archetypeIcon)} {grimCopy(active.archetypeName)} · {active.matchLabel}
              </span>
              <CasinoHearts hearts={active.hearts} />
              <CasinoChipAmount value={active.chips} />
            </p>
            <p className="mt-2 text-[13px] leading-relaxed text-[#A0988A]">
              Starting a new run as{" "}
              <span className="font-bold text-[#7C8D99]">
                {chaosGlyph(selectedArchetypeView.icon)} {grimCopy(selectedArchetypeView.name)}
              </span>{" "}
              will abandon the current run and record it in the Hall of Fame.
            </p>
            <div className="mt-5 flex flex-wrap justify-end gap-2">
              <button
                type="button"
                onClick={() => setConfirmOverwrite(false)}
                disabled={busy !== null}
                className="arcade-btn arcade-btn-dark h-11 px-4 text-[13px]"
              >
                CANCEL
              </button>
              <button
                type="button"
                onClick={() => void performStart(true)}
                disabled={busy !== null}
                className="arcade-btn arcade-btn-danger h-11 px-5 text-[13px]"
              >
                {busy === "start" ? "ABANDONING & BINDING…" : "ABANDON & START NEW"}
              </button>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}

function StatCard({ label, value }: { label: string; value: string }) {
  return (
    <div className="arcade-stat-tile px-3 py-2">
      <p className="text-[11px] font-bold uppercase tracking-[0.12em] text-[#6E675F]">{label}</p>
      <p className="mt-0.5 truncate text-[18px] font-bold tabnum text-[#DBA74E]">{value}</p>
    </div>
  );
}
