import { useCallback, useEffect, useState } from "react";

import { commands } from "../bindings";
import { RARITY_CLASS, RARITY_TEXT } from "../components/CasinoBits";
import { ErrorBlock, LoadingBlock } from "../components/ui";
import type { CasinoHubView, CasinoRunView } from "../lib/models";
import { cn } from "../lib/format";

type Tab = "play" | "codex" | "challenges" | "hall";

const TABS: Array<{ value: Tab; label: string }> = [
  { value: "play", label: "Play" },
  { value: "codex", label: "Codex" },
  { value: "challenges", label: "Challenges" },
  { value: "hall", label: "Hall of Fame" },
];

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
      setError(cause instanceof Error ? cause.message : String(cause));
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
      setError(cause instanceof Error ? cause.message : String(cause));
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
      setError(cause instanceof Error ? cause.message : String(cause));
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
      setError(cause instanceof Error ? cause.message : String(cause));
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
        <LoadingBlock label="Opening the Casino floor" />
      </div>
    );
  }

  if (!hub) {
    return (
      <div className="mx-auto w-full max-w-[1520px] px-3 py-4 lg:px-6">
        <ErrorBlock message={error ?? "Casino Hub could not load."} />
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
    <div className="casino-arcade mx-auto flex h-full min-h-0 w-full max-w-[1520px] flex-col gap-3 overflow-hidden px-3 py-3 sm:px-4 lg:px-6 lg:py-4">
      <header className="arcade-panel flex shrink-0 flex-wrap items-center gap-3 px-4 py-3">
        <div className="flex items-center gap-3">
          <span className="flex h-12 w-12 items-center justify-center rounded border-[3px] border-black bg-[#090616] text-[28px] shadow-[3px_3px_0_rgba(0,0,0,0.85)]">
            🎰
          </span>
          <div>
            <h1 className="arcade-display text-[26px] font-black leading-none text-[#FFD60A]">
              Casino Mode
            </h1>
            <p className="mt-1 text-[13px] font-medium text-[#c6bfe0]">
              Championship Manager meets Vampire Survivors &amp; Balatro · RNGezus is watching
            </p>
          </div>
        </div>
        <div className="ml-auto flex flex-wrap items-center gap-2">
          <span className="arcade-chip">
            📖 CODEX <span className="arcade-cyan-text">{hub.discoveredCount}/{hub.codexTotal}</span>
          </span>
          <span className="arcade-chip">
            🏆 CHALLENGES <span className="arcade-gold-text">{hub.completedChallenges}/{hub.challengeTotal}</span>
          </span>
        </div>
      </header>

      {error ? <ErrorBlock message={error} /> : null}

      <div className="flex shrink-0 flex-wrap items-end gap-1.5 border-b-[3px] border-black">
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
                  <span className="flex h-14 w-14 items-center justify-center rounded border-2 border-black bg-[#090616] text-[30px] shadow-[3px_3px_0_rgba(0,0,0,0.85)]">
                    {active.archetypeIcon}
                  </span>
                  <div className="min-w-0 flex-1">
                    <p className="text-[11px] font-semibold uppercase tracking-[0.16em] text-amber-300">
                      Active Run · {active.archetypeName}
                    </p>
                    <p className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-[14px] font-semibold text-paper">
                      <span>{active.matchLabel}</span>
                      <span className="text-rose-300">{"♥".repeat(active.hearts)}{"♡".repeat(Math.max(0, 3 - active.hearts))}</span>
                      <span className="text-amber-200">🪙 {active.chips.toLocaleString()}</span>
                      <span className="text-[13px] font-normal text-muted">
                        {active.matchesPlayed} played · {active.evolutionsForged} evolution{active.evolutionsForged === 1 ? "" : "s"}
                      </span>
                    </p>
                    <p className="mt-1 text-[13px] text-[#c6bfe0]">
                      {active.phase === "awaiting_endless_choice"
                        ? "🏆 Gauntlet cleared — resume to Bank Victory or Enter Endless."
                        : active.phase === "post_match"
                          ? "Shop is open — resume to pick your draft and upgrades."
                          : `Next: ${active.opponentName}${active.bossTitle ? ` · BOSS: ${active.bossTitle}` : ` (rating ${active.opponentRating ?? "?"})`}`}
                    </p>
                    {active.bossGimmick && active.phase !== "post_match" ? (
                      <p className="mt-1 text-[13px] font-bold text-[#FF3344]">⚠ {active.bossGimmick}</p>
                    ) : null}
                    {active.runModifiers.length > 0 ? (
                      <p className="mt-1 flex flex-wrap items-center gap-1.5 text-[12px] font-bold text-[#00F5D4]">
                        <span>RUN MODIFIERS</span>
                        {active.runModifiers.map((id) => {
                          const modifier = modifierById.get(id);
                          return (
                            <span key={id} className="arcade-chip border-[#00F5D4]/50 text-[#00F5D4]">
                              {modifier?.icon ?? "🎲"} {modifier?.name ?? id}
                            </span>
                          );
                        })}
                        <span className="text-[#FFD60A]">
                          x{(active.scoreMultiplier ?? 1).toFixed(2)} SCORE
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
                          {busy === "resume" ? "Loading…" : "▶ Resume Run"}
                        </button>
                        <button
                          type="button"
                          onClick={() => setConfirmAbandon(true)}
                          disabled={busy !== null}
                          className="arcade-btn arcade-btn-dark h-10 px-3 text-[12px]"
                        >
                          Abandon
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
                  <h2 className="arcade-display text-[19px] font-black text-[#00F5D4]">Starter Archetypes</h2>
                  <p className="mt-0.5 text-[13px] text-[#c6bfe0]">
                    Eight distinct starting squads, each with a unique team passive and a Lv 1 signature perk. Four are unlocked from the start, four are earned through challenges.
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
                          <span className="arcade-stamp">SELECTED</span>
                        ) : (
                          <span className="arcade-stamp arcade-stamp-ready">READY</span>
                        )
                      ) : (
                        <span className="arcade-stamp arcade-stamp-locked">LOCKED</span>
                      )}
                      <div
                        className="arcade-fighter-banner"
                        style={{
                          background: `linear-gradient(100deg, ${archetype.primaryColor}, ${archetype.secondaryColor})`,
                        }}
                      >
                        <span className="arcade-fighter-icon">
                          {archetype.unlocked ? archetype.icon : "🔒"}
                        </span>
                        <span className="min-w-0 flex-1">
                          <span className="arcade-display block truncate text-[19px] font-black leading-tight">
                            {archetype.name}
                          </span>
                          <span className="block truncate text-[13px] font-black uppercase tracking-[0.06em] opacity-85">
                            {archetype.tagline}
                          </span>
                        </span>
                      </div>
                      <div className="p-3">
                        <p className="text-[13px] leading-relaxed text-[#c6bfe0]">
                          {archetype.description}
                        </p>
                        <div className="arcade-subpanel mt-2 border-[#00F5D4]/40 px-2 py-1.5">
                          <p className="text-[11px] font-black uppercase tracking-[0.08em] text-[#00F5D4]">
                            {archetype.passiveName}
                          </p>
                          <p className="mt-0.5 text-[12px] font-semibold leading-snug text-paper/95">
                            {archetype.passiveDescription}
                          </p>
                        </div>
                        <div className="mt-2.5 flex flex-wrap items-center gap-2 text-[13px]">
                          <span className="arcade-chip border-[#FFD60A]/60 text-[#FFD60A]">
                            🪙 {archetype.startingChips} CHIPS
                          </span>
                          <span className="arcade-chip">
                            {archetype.starterPerkIcon} {archetype.starterPerkName} LV 1
                          </span>
                        </div>
                        {!archetype.unlocked ? (
                          <p className="mt-2.5 text-[13px] font-black uppercase tracking-[0.04em] text-[#FF3344]">
                            Beat {archetype.unlockChallengeName ?? "a challenge"} to unlock
                          </p>
                        ) : null}
                      </div>
                    </button>
                  );
                })}
              </div>
              <div className="arcade-panel mt-3 p-3">
                <div className="arcade-panel-strip arcade-panel-strip-cyan">
                  <span>RUN MODIFIERS · OPTIONAL TOGGLES</span>
                  <span className="text-[11px]">
                    {selectedModifiers.length > 0
                      ? `${selectedModifiers.length} ACTIVE · x${selectedModifierScore.toFixed(2)} SCORE`
                      : "STACK THEM FOR A BIGGER SCORE MULTIPLIER"}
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
                            ? modifier.description
                            : `LOCKED — ${modifier.unlockHint}`
                        }
                        onClick={() => toggleModifier(modifier.id)}
                        className={cn(
                          "rounded border-2 px-2.5 py-2 text-left transition-colors",
                          selected
                            ? "border-[#00F5D4] bg-[#00F5D4]/15"
                            : "border-black bg-[#090616]/70 hover:border-[#FFD60A]/60",
                          !modifier.unlocked && "cursor-not-allowed opacity-45",
                        )}
                      >
                        <div className="flex items-center justify-between gap-1">
                          <span className="arcade-display text-[12px] font-black text-paper">
                            {modifier.unlocked ? modifier.icon : "🔒"} {modifier.name}
                          </span>
                          <span className="rounded border border-amber-300/50 bg-amber-400/10 px-1.5 py-0.5 text-[10px] font-black text-[#FFD60A]">
                            x{(modifier.scoreMultiplier ?? 1).toFixed(2)}
                          </span>
                        </div>
                        <p className="mt-1 text-[11px] leading-snug text-[#c6bfe0]">
                          {modifier.unlocked ? modifier.description : `Unlock: ${modifier.unlockHint}`}
                        </p>
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="arcade-panel mt-3 flex flex-wrap items-center gap-3 px-4 py-3">
                <div className="min-w-0 flex-1 text-[13px] text-[#c6bfe0]">
                  {selectedArchetypeView && !selectedLocked ? (
                    <>
                      SELECTED: <span className="arcade-display text-[#FFD60A]">{selectedArchetypeView.icon} {selectedArchetypeView.name}</span>
                      {" "}· 18-man squad · 15-match gauntlet + Endless Mode
                      {selectedModifiers.length > 0 ? (
                        <> · <span className="font-bold text-[#00F5D4]">x{selectedModifierScore.toFixed(2)} SCORE</span></>
                      ) : null}
                    </>
                  ) : (
                    "Select an unlocked archetype to begin."
                  )}
                </div>
                <button
                  type="button"
                  onClick={() => void startRun()}
                  disabled={!selectedArchetype || selectedLocked || busy !== null}
                  className="arcade-btn arcade-btn-green h-11 px-6 text-[15px]"
                >
                  {busy === "start" ? "Shuffling the deck…" : "🎲 Start Run"}
                </button>
              </div>
            </section>
          </div>
        ) : null}

        {tab === "codex" ? (
          <div className="flex flex-col gap-3">
            <div className="arcade-panel flex flex-wrap items-center justify-between gap-2 px-4 py-3">
              <div>
                <h2 className="arcade-display text-[19px] font-black text-[#FFD60A]">
                  Codex · {hub.discoveredCount} / {hub.codexTotal} Discovered
                </h2>
                <p className="mt-0.5 text-[13px] text-[#c6bfe0]">
                  24 upgradable base perks, 8 wildcards, and 8 evolved fusions. Evolution recipes reveal once both ingredients are discovered.
                </p>
              </div>
              <div className="flex items-center gap-2 text-[13px]">
                <span className="arcade-chip">📖 {hub.discoveredCount}/{hub.codexTotal}</span>
                <span className="arcade-chip text-[#FFD60A]">🧬 {hub.codex.filter((entry) => entry.isEvolved).length} EVOLUTIONS</span>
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
                      <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded border-2 border-black bg-[#090616] text-[22px] shadow-[2px_2px_0_rgba(0,0,0,0.85)]">
                        {discovered ? card.icon : "❓"}
                      </span>
                      <div className="min-w-0 flex-1">
                        <p className={cn("arcade-display truncate text-[14px] font-black", discovered ? "text-paper" : "text-faint")}>
                          {discovered ? card.name : "Undiscovered Perk"}
                        </p>
                        <p className={cn("text-[10px] font-semibold uppercase tracking-[0.1em]", RARITY_TEXT[card.rarity] ?? "text-muted")}>
                          {discovered ? card.rarityLabel : "???"}
                          {discovered && card.ownedLevel > 0 ? ` · Lv ${card.ownedLevel}/${card.maxLevel}` : ""}
                        </p>
                      </div>
                      {discovered && !card.unlocked ? (
                        <span className="rounded border border-rose-400/40 bg-rose-400/10 px-1.5 py-0.5 text-[9px] font-semibold text-rose-300">
                          Locked
                        </span>
                      ) : null}
                    </div>
                    <p className={cn("mt-2 flex-1 text-[13px] leading-relaxed", discovered ? "text-[#d6d0ee]" : "text-faint")}>
                      {discovered
                        ? card.description
                        : card.unlocked
                          ? "Draft or evolve this perk to reveal its Codex entry."
                          : `Locked until ${card.unlockChallengeName ?? "a challenge is completed"}.`}
                    </p>
                    {discovered ? (
                      <>
                        <p className="arcade-subpanel mt-1.5 px-2 py-1 text-[13px] font-bold text-paper/95">
                          {card.levelSummary}
                        </p>
                        {card.evolutionHint ? (
                          <p className="mt-1.5 text-[12px] font-bold text-[#FFD60A]">
                            🧬 {card.evolutionHint}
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
              <h2 className="arcade-display text-[19px] font-black text-[#FF2A85]">
                Challenges · {hub.completedChallenges} / {hub.challengeTotal} Complete
              </h2>
              <p className="mt-0.5 text-[13px] text-[#c6bfe0]">
                Progress is tracked permanently across runs. Rewards unlock perks, archetypes, and shop perks.
              </p>
            </div>
            {challengeGroups.map((groupLabel) => {
              const entries = hub.challenges.filter((challenge) => challenge.groupLabel === groupLabel);
              if (entries.length === 0) return null;
              const done = entries.filter((challenge) => challenge.completed).length;
              return (
                <section key={groupLabel}>
                  <div className="mb-1.5 flex items-center justify-between gap-2">
                    <h3 className="arcade-display text-[15px] font-black text-[#00F5D4]">
                      {groupLabel}
                    </h3>
                    <span className="arcade-chip text-[11px]">
                      {done}/{entries.length} COMPLETE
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
                          <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded border-2 border-black bg-[#090616] text-[21px] shadow-[2px_2px_0_rgba(0,0,0,0.85)]">
                            {challenge.icon}
                          </span>
                          <div className="min-w-0 flex-1">
                            <div className="flex items-center gap-2">
                              <p className="arcade-display truncate text-[14px] font-black text-paper">{challenge.name}</p>
                              {challenge.completed ? (
                                <span className="rounded border border-emerald-400/50 bg-emerald-400/15 px-1.5 py-0.5 text-[9px] font-bold text-emerald-200">
                                  COMPLETE
                                </span>
                              ) : null}
                            </div>
                            <p className="mt-0.5 text-[13px] leading-relaxed text-[#c6bfe0]">{challenge.description}</p>
                          </div>
                        </div>
                        <div className="mt-2 flex items-center gap-2">
                          <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-ink-800">
                            <div
                              className={cn(
                                "h-full rounded-full transition-all",
                                challenge.completed ? "bg-emerald-400" : "bg-amber-400/80",
                              )}
                              style={{ width: `${challenge.completed ? 100 : challenge.progressPct}%` }}
                            />
                          </div>
                          <span className="text-[10px] tabnum text-faint">
                            {challenge.completed ? "100%" : `${challenge.progressPct}%`}
                          </span>
                        </div>
                        <p className="arcade-chip mt-2 border-[#FFD60A]/60 text-[#FFD60A]">
                          🎁 {challenge.rewardLabel}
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
              <StatCard label="Runs Completed" value={hub.lifetime.runsCompleted.toLocaleString()} />
              <StatCard label="15-Match Clears" value={hub.lifetime.runsCleared15.toLocaleString()} />
              <StatCard label="Matches Played" value={hub.lifetime.matchesPlayed.toLocaleString()} />
              <StatCard label="Evolutions Forged" value={hub.lifetime.evolutionsForged.toLocaleString()} />
              <StatCard label="Best Peak Combo" value={`x${hub.lifetime.bestPeakCombo}`} />
              <StatCard label="Best Chips Held" value={hub.lifetime.bestChipsHeld.toLocaleString()} />
              <StatCard label="Best Endless Match" value={hub.lifetime.bestEndlessMatch > 0 ? `Endless #${Math.max(0, hub.lifetime.bestEndlessMatch - 15)}` : "—"} />
              <StatCard label="Bosses Beaten" value={hub.lifetime.bossesBeaten.join(", ") || "—"} />
            </div>
            <div className="arcade-panel p-3">
              <div className="mb-2 flex items-center justify-between gap-2">
                <h2 className="arcade-display text-[19px] font-black text-[#FFD60A]">👑 Hall of Fame</h2>
                <span className="arcade-chip text-[11px]">TOP {hub.hallOfFame.length} RUNS</span>
              </div>
              {hub.hallOfFame.length === 0 ? (
                <div className="arcade-subpanel border-dashed px-4 py-8 text-center text-[13px] text-[#9a90bd]">
                  No runs recorded yet. Lose all 3 Hearts or abandon a run to enter the Hall of Fame.
                </div>
              ) : (
                <div className="overflow-x-auto">
                  <table className="arcade-table w-full min-w-[760px] border-collapse text-[13px]">
                    <thead>
                      <tr className="border-b border-line text-left text-[11px] uppercase tracking-[0.1em] text-faint">
                        <th className="py-1.5 pr-3">#</th>
                        <th className="py-1.5 pr-3">Archetype</th>
                        <th className="py-1.5 pr-3">Score</th>
                        <th className="py-1.5 pr-3">Reached</th>
                        <th className="py-1.5 pr-3">Wins</th>
                        <th className="py-1.5 pr-3">Chips</th>
                        <th className="py-1.5 pr-3">Evolutions</th>
                        <th className="py-1.5 pr-3">Modifiers</th>
                        <th className="py-1.5 pr-3">Hearts</th>
                        <th className="py-1.5">Crown</th>
                      </tr>
                    </thead>
                    <tbody>
                      {hub.hallOfFame.map((entry, index) => (
                        <tr key={`${entry.seed}-${index}`} className="border-b border-line-soft last:border-0">
                          <td className="py-1.5 pr-3 font-semibold text-faint">{index + 1}</td>
                          <td className="py-1.5 pr-3 font-semibold text-paper">
                            {entry.archetypeIcon} {entry.archetypeName}
                          </td>
                          <td className="py-1.5 pr-3 font-bold tabnum text-amber-300">{entry.score.toLocaleString()}</td>
                          <td className="py-1.5 pr-3 tabnum text-muted">
                            {entry.endlessReached > 0 ? `Endless #${entry.endlessReached}` : `Match ${Math.min(entry.matchNumber, 15)}`}
                          </td>
                          <td className="py-1.5 pr-3 tabnum text-muted">{entry.matchesWon}</td>
                          <td className="py-1.5 pr-3 tabnum text-amber-200">🪙 {entry.chips.toLocaleString()}</td>
                          <td className="py-1.5 pr-3 tabnum text-fuchsia-200">{entry.evolutions}</td>
                          <td className="py-1.5 pr-3">
                            {entry.runModifiers.length > 0 ? (
                              <span className="flex flex-wrap items-center gap-1 text-[11px] font-bold text-[#00F5D4]">
                                {entry.runModifiers.map((id) => (
                                  <span key={id} title={modifierById.get(id)?.name ?? id}>
                                    {modifierById.get(id)?.icon ?? "🎲"}
                                  </span>
                                ))}
                                <span className="text-[#FFD60A]">
                                  x{(entry.scoreMultiplier ?? 1).toFixed(2)}
                                </span>
                              </span>
                            ) : (
                              <span className="text-faint">—</span>
                            )}
                          </td>
                          <td className="py-1.5 pr-3 text-rose-300">{"♥".repeat(entry.heartsLeft)}</td>
                          <td className="py-1.5">
                            {entry.crown ? (
                              <span className="inline-flex items-center gap-1 rounded border border-amber-400/50 bg-amber-400/15 px-1.5 py-0.5 text-[10px] font-bold text-amber-200">
                                👑 Champion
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
            <p className="arcade-display text-[13px] font-black tracking-[0.18em] text-[#FF2A85]">
              ⚠ SAVE SLOT OVERWRITE
            </p>
            <h2 className="arcade-display mt-1 text-[32px] font-black leading-none text-[#FFD60A]">
              OVERWRITE ACTIVE RUN?
            </h2>
            <p className="mt-3 text-[14px] font-semibold text-paper">
              Active run: {active.archetypeIcon} {active.archetypeName} · {active.matchLabel} · ♥{active.hearts} · 🪙{" "}
              {active.chips.toLocaleString()}
            </p>
            <p className="mt-2 text-[13px] leading-relaxed text-[#c6bfe0]">
              Starting a new run as{" "}
              <span className="font-black text-[#00F5D4]">
                {selectedArchetypeView.icon} {selectedArchetypeView.name}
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
                {busy === "start" ? "ABANDONING & SHUFFLING…" : "ABANDON & START NEW"}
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
      <p className="arcade-display text-[11px] font-black tracking-[0.12em] text-[#00F5D4]">{label}</p>
      <p className="arcade-display mt-0.5 truncate text-[18px] font-black tabnum text-[#FFD60A]">{value}</p>
    </div>
  );
}
