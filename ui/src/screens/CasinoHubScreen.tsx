import { useCallback, useEffect, useState } from "react";

import { commands } from "../bindings";
import { CasinoChipAmount, CasinoHearts, CrownEmblem } from "../components/CasinoBits";
import { ErrorBlock, LoadingBlock } from "../components/ui";
import type { CasinoHubView, CasinoRunView } from "../lib/models";
import { cn } from "../lib/format";

type Tab = "play" | "compendium" | "challenges" | "hall";
type CompendiumTab = "classes" | "trinkets" | "quirks";

const TABS: Array<{ value: Tab; label: string }> = [
  { value: "play", label: "Play" },
  { value: "compendium", label: "Compendium" },
  { value: "challenges", label: "Challenges" },
  { value: "hall", label: "Hall of Fame" },
];

const RARITY_TEXT: Record<string, string> = {
  common: "text-[#C9C1B0]",
  rare: "text-[#7FC8B8]",
  boss: "text-[#DBA74E]",
};

export function CasinoHubScreen({ onOpenRun }: { onOpenRun: (view: CasinoRunView) => void }) {
  const [hub, setHub] = useState<CasinoHubView | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<Tab>("play");
  const [compendiumTab, setCompendiumTab] = useState<CompendiumTab>("classes");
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
        const first = next.archetypes.find((entry) => entry.unlocked);
        if (first) setSelectedArchetype(first.id);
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
        ((Date.now() % 1_000_000_000) + Math.floor(Math.random() * 1_000_000)) % 1_000_000_000;
      const view = await commands.casinoStartRun(selectedArchetype, seed, selectedModifiers);
      setConfirmOverwrite(false);
      onOpenRun(view);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      const refreshed = await commands.casinoGetHub().catch(() => null);
      if (refreshed) setHub(refreshed);
    } finally {
      setBusy(null);
    }
  };

  const startRun = async () => {
    if (!hub || !selectedArchetype || busy) return;
    if (hub.activeRun && hub.activeRun.phase !== "run_over") {
      setConfirmOverwrite(true);
      return;
    }
    await performStart(false);
  };

  if (loading && !hub) {
    return (
      <div className="mx-auto w-full max-w-[1520px] px-3 py-4 lg:px-6">
        <LoadingBlock label="Opening the gates" />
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
  const toggleModifier = (id: string) =>
    setSelectedModifiers((current) =>
      current.includes(id) ? current.filter((entry) => entry !== id) : [...current, id],
    );
  const selectedModifierScore = selectedModifiers.reduce((total, id) => {
    const modifier = hub.modifiers.find((entry) => entry.id === id);
    return total * (modifier?.scoreMultiplier ?? 1);
  }, 1);
  const groupLabels = Array.from(new Set(hub.challenges.map((entry) => entry.groupLabel)));

  return (
    <div className="mx-auto flex h-full min-h-0 w-full max-w-[1520px] flex-col gap-3 overflow-hidden px-3 py-3 text-paper sm:px-4 lg:px-6">
      <header className="arcade-panel flex shrink-0 flex-wrap items-center gap-3 px-4 py-3">
        <div className="flex items-center gap-3">
          <span className="flex h-12 w-12 items-center justify-center rounded border border-[#B8873D]/55 bg-[#0F0E11] text-[26px] text-[#C92A35]">
            ☠
          </span>
          <div>
            <h1 className="arcade-display text-[26px] font-black leading-none text-[#DBA74E]">
              CHAOS MODE
            </h1>
            <p className="mt-1 text-[13px] text-[#A0988A]">
              Dregs, Classes, Stress, Wounds, Blood Bonds &amp; The Tavern
            </p>
          </div>
        </div>
        <div className="ml-auto flex flex-wrap items-center gap-2 text-[12px]">
          <span className="arcade-chip">
            CLASSES{" "}
            <b className="text-[#7FC8B8]">
              {hub.compendium.discoveredClasses}/{hub.compendium.classesTotal}
            </b>
          </span>
          <span className="arcade-chip">
            TRINKETS{" "}
            <b className="text-[#DBA74E]">
              {hub.compendium.discoveredTrinkets}/{hub.compendium.trinketsTotal}
            </b>
          </span>
          <span className="arcade-chip">
            CHALLENGES{" "}
            <b className="text-[#DBA74E]">
              {hub.completedChallenges}/{hub.challengeTotal}
            </b>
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
          </button>
        ))}
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto pr-1">
        {tab === "play" ? (
          <div className="flex flex-col gap-4">
            {active ? (
              <section className="arcade-panel arcade-panel-gold p-4">
                <div className="flex flex-wrap items-center gap-4">
                  <div className="min-w-0 flex-1">
                    <p className="text-[11px] font-bold uppercase tracking-[0.16em] text-[#DBA74E]">
                      Active Run · {active.archetypeName}
                    </p>
                    <p className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-[14px] font-semibold">
                      <span>{active.matchLabel}</span>
                      <CasinoHearts hearts={active.hearts} />
                      <CasinoChipAmount value={active.chips} />
                      <span className="text-[12px] font-normal text-muted">
                        Tavern Tier {active.tavernTier} · {active.matchesPlayed} matches ·{" "}
                        {active.dregsPromoted} Dregs awakened
                      </span>
                    </p>
                    <p className="mt-1 text-[13px] text-[#A0988A]">
                      {active.phase === "post_match"
                        ? "The Tavern and Camp are open."
                        : active.phase === "awaiting_endless_choice"
                          ? "Gauntlet cleared — bank the run or descend into Endless."
                          : `Next: ${active.opponentName}${
                              active.bossTitle ? ` · ${active.bossTitle}` : ""
                            }`}
                    </p>
                  </div>
                  <div className="flex shrink-0 flex-wrap gap-2">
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
                          Abandon
                        </button>
                      </>
                    )}
                  </div>
                </div>
              </section>
            ) : null}

            <section>
              <h2 className="arcade-display text-[19px] font-black text-[#E6DFCE]">Guild Origins</h2>
              <p className="mb-2 mt-0.5 text-[13px] text-[#A0988A]">
                Each guild starts with 14 Dregs, 1 named Captain Hero with a signature Class and
                Trinket, 3 Torches, and a unique Guild Passive.
              </p>
              <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
                {hub.archetypes.map((archetype) => {
                  const selected = selectedArchetype === archetype.id;
                  return (
                    <button
                      key={archetype.id}
                      type="button"
                      disabled={!archetype.unlocked}
                      onClick={() => setSelectedArchetype(archetype.id)}
                      className={cn(
                        "arcade-fighter-card text-left",
                        selected && archetype.unlocked && "arcade-fighter-selected",
                        !archetype.unlocked && "opacity-50",
                      )}
                    >
                      <div className="arcade-fighter-banner">
                        <span className="arcade-fighter-icon">{archetype.icon}</span>
                        <span className="min-w-0 flex-1">
                          <span className="arcade-display block truncate text-[17px] font-black">
                            {archetype.name}
                          </span>
                          <span className="block truncate text-[12px] uppercase tracking-[0.06em] text-[#A0988A]">
                            {archetype.tagline}
                          </span>
                        </span>
                      </div>
                      <div className="p-3">
                        <p className="text-[13px] leading-relaxed text-[#A0988A]">
                          {archetype.description}
                        </p>
                        <div className="arcade-subpanel mt-2 border-l-2 border-l-[#4C8074] px-2 py-1.5">
                          <p className="text-[10px] font-bold uppercase tracking-[0.12em] text-faint">
                            Guild Passive · {archetype.passiveName}
                          </p>
                          <p className="text-[13px] text-paper/95">{archetype.passiveDescription}</p>
                        </div>
                        <div className="mt-2 flex flex-wrap items-center gap-1.5 text-[12px]">
                          <span className="arcade-chip border-[#B8873D]/60 text-[#DBA74E]">
                            <CrownEmblem /> {archetype.startingChips} Crowns
                          </span>
                          <span className="arcade-chip">
                            {archetype.starterClassIcon} {archetype.starterClassName} Captain
                          </span>
                          <span className="arcade-chip">
                            {archetype.starterTrinketIcon} {archetype.starterTrinketName}
                          </span>
                        </div>
                        {!archetype.unlocked ? (
                          <p className="mt-2 text-[12px] font-bold text-[#C92A35]">
                            Locked: complete {archetype.unlockChallengeName ?? "a challenge"}
                          </p>
                        ) : null}
                      </div>
                    </button>
                  );
                })}
              </div>
            </section>

            <section className="arcade-panel p-3">
              <div className="arcade-panel-strip arcade-panel-strip-cyan">
                <span>OATHS · OPTIONAL RUN MODIFIERS</span>
                <span className="text-[11px]">
                  {selectedModifiers.length > 0
                    ? `x${selectedModifierScore.toFixed(2)} multiplier`
                    : "Bind them for a harder run"}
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
                      onClick={() => toggleModifier(modifier.id)}
                      className={cn(
                        "rounded border px-2.5 py-2 text-left",
                        selected
                          ? "border-[#B8873D] bg-[#241B0C]"
                          : "border-[#2D2930] bg-[#111014]",
                        !modifier.unlocked && "cursor-not-allowed opacity-45",
                      )}
                    >
                      <div className="flex items-center justify-between gap-1">
                        <span className="text-[12px] font-bold">
                          {modifier.icon} {modifier.name}
                        </span>
                        <span className="text-[10px] tabnum text-[#DBA74E]">
                          x{(modifier.scoreMultiplier ?? 1).toFixed(2)}
                        </span>
                      </div>
                      <p className="mt-1 text-[11px] leading-snug text-[#A0988A]">
                        {modifier.unlocked ? modifier.description : `Locked: ${modifier.unlockHint}`}
                      </p>
                    </button>
                  );
                })}
              </div>
              <div className="mt-3 flex flex-wrap items-center gap-3">
                <div className="min-w-0 flex-1 text-[13px] text-[#A0988A]">
                  {selectedArchetypeView && !selectedLocked ? (
                    <>
                      Sworn:{" "}
                      <b className="text-[#DBA74E]">
                        {selectedArchetypeView.icon} {selectedArchetypeView.name}
                      </b>{" "}
                      · 14 Dregs + {selectedArchetypeView.starterClassName} Captain · 15-match
                      Gauntlet + Endless
                    </>
                  ) : (
                    "Select a guild to begin."
                  )}
                </div>
                <button
                  type="button"
                  onClick={() => void startRun()}
                  disabled={!selectedArchetype || selectedLocked || busy !== null}
                  className="arcade-btn arcade-btn-green h-11 px-6 text-[15px]"
                >
                  {busy === "start" ? "Binding…" : "ENTER THE PITCH"}
                </button>
              </div>
            </section>
          </div>
        ) : null}

        {tab === "compendium" ? (
          <div className="flex flex-col gap-3">
            <div className="arcade-panel flex flex-wrap items-center justify-between gap-2 px-4 py-3">
              <div>
                <h2 className="arcade-display text-[19px] font-black text-[#DBA74E]">Compendium</h2>
                <p className="text-[13px] text-[#A0988A]">
                  Classes · Trinkets · Quirks. Discover them through recruitment, matches, and the
                  Tavern.
                </p>
              </div>
              <div className="flex gap-1.5">
                {(["classes", "trinkets", "quirks"] as CompendiumTab[]).map((entry) => (
                  <button
                    key={entry}
                    type="button"
                    onClick={() => setCompendiumTab(entry)}
                    className={cn("arcade-pill", compendiumTab === entry && "arcade-pill-active")}
                  >
                    {entry.toUpperCase()}
                  </button>
                ))}
              </div>
            </div>
            {compendiumTab === "classes" ? (
              <div className="grid gap-2.5 md:grid-cols-2 xl:grid-cols-4">
                {hub.compendium.classes.map((entry) => (
                  <article key={entry.id} className={cn("arcade-panel p-3", !entry.discovered && "opacity-55")}>
                    <p className="arcade-display text-[14px] font-bold text-paper">
                      {entry.discovered ? `${entry.icon} ${entry.name}` : "??? Class"}
                    </p>
                    <p className="text-[10px] font-bold text-[#7FC8B8]">{entry.group}</p>
                    <p className="mt-1 text-[12px] leading-relaxed text-[#A0988A]">
                      {entry.discovered ? entry.description : "Recruit or awaken this class to reveal it."}
                    </p>
                  </article>
                ))}
              </div>
            ) : null}
            {compendiumTab === "trinkets" ? (
              <div className="grid gap-2.5 md:grid-cols-2 xl:grid-cols-4">
                {hub.compendium.trinkets.map((entry) => (
                  <article
                    key={entry.id}
                    className={cn("arcade-panel p-3", !entry.discovered && "opacity-55")}
                  >
                    <p className="arcade-display text-[14px] font-bold text-paper">
                      {entry.discovered ? `${entry.icon} ${entry.name}` : "??? Trinket"}
                    </p>
                    <p className={cn("text-[10px] font-bold uppercase", RARITY_TEXT[entry.rarity] ?? "text-muted")}>
                      {entry.rarityLabel}
                      {entry.discovered ? ` · x${entry.ownedCount} owned` : ""}
                    </p>
                    <p className="mt-1 text-[12px] leading-relaxed text-[#A0988A]">
                      {entry.discovered ? entry.description : "Found in the Tavern or taken from a Boss."}
                    </p>
                  </article>
                ))}
              </div>
            ) : null}
            {compendiumTab === "quirks" ? (
              <div className="grid gap-2.5 md:grid-cols-2 xl:grid-cols-4">
                {hub.compendium.quirks.map((entry) => (
                  <article key={entry.id} className={cn("arcade-panel p-3", !entry.discovered && "opacity-55")}>
                    <p className="arcade-display text-[14px] font-bold text-paper">
                      {entry.discovered ? `${entry.icon} ${entry.name}` : "??? Quirk"}
                    </p>
                    <p className={cn("text-[10px] font-bold", entry.positive ? "text-[#7FC8B8]" : "text-[#C92A35]")}>
                      {entry.positive ? "POSITIVE" : "NEGATIVE"}
                    </p>
                    <p className="mt-1 text-[12px] leading-relaxed text-[#A0988A]">
                      {entry.discovered ? entry.description : "Encounter this quirk to reveal it."}
                    </p>
                  </article>
                ))}
              </div>
            ) : null}
          </div>
        ) : null}

        {tab === "challenges" ? (
          <div className="flex flex-col gap-3">
            <div className="arcade-panel px-4 py-3">
              <h2 className="arcade-display text-[19px] font-black text-[#E6DFCE]">
                Challenges · {hub.completedChallenges} / {hub.challengeTotal}
              </h2>
              <p className="text-[13px] text-[#A0988A]">
                Deeds are carved across every run and unlock guilds, Oaths, and starting Crowns.
              </p>
            </div>
            {groupLabels.map((groupLabel) => {
              const entries = hub.challenges.filter((entry) => entry.groupLabel === groupLabel);
              const done = entries.filter((entry) => entry.completed).length;
              return (
                <section key={groupLabel}>
                  <div className="mb-1.5 flex items-center justify-between">
                    <h3 className="arcade-display text-[15px] font-black text-[#7C8D99]">{groupLabel}</h3>
                    <span className="arcade-chip text-[11px]">
                      {done}/{entries.length}
                    </span>
                  </div>
                  <div className="grid gap-2.5 md:grid-cols-2 xl:grid-cols-4">
                    {entries.map((challenge) => (
                      <article
                        key={challenge.id}
                        className={cn("arcade-panel p-3", challenge.completed && "arcade-panel-gold")}
                      >
                        <p className="arcade-display text-[14px] font-bold text-paper">
                          {challenge.icon} {challenge.name}
                        </p>
                        <p className="mt-0.5 text-[12px] leading-relaxed text-[#A0988A]">
                          {challenge.description}
                        </p>
                        <div className="mt-2 h-1.5 overflow-hidden rounded bg-[#1C1A1F]">
                          <div
                            className={cn(
                              "h-full",
                              challenge.completed ? "bg-[#4C8074]" : "bg-[#B8873D]/80",
                            )}
                            style={{ width: `${challenge.completed ? 100 : challenge.progressPct}%` }}
                          />
                        </div>
                        <p className="mt-2 text-[11px] text-[#DBA74E]">† {challenge.rewardLabel}</p>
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
              <Stat label="Runs Ended" value={hub.lifetime.runsCompleted} />
              <Stat label="Gauntlets Cleared" value={hub.lifetime.runsCleared15} />
              <Stat label="Matches Fought" value={hub.lifetime.matchesPlayed} />
              <Stat label="Claimed by the Pitch" value={hub.lifetime.totalClaims} />
              <Stat label="Death's Door Survivals" value={hub.lifetime.deathsDoorSurvived} />
              <Stat label="Virtues Triggered" value={hub.lifetime.totalVirtues} />
              <Stat label="Dregs Awakened" value={hub.lifetime.totalDregsPromoted} />
              <Stat label="Trinkets Found" value={hub.lifetime.totalTrinketsFound} />
            </div>
            <div className="arcade-panel p-3">
              <h2 className="arcade-display mb-2 text-[19px] font-black text-[#DBA74E]">
                Hall of Fame
              </h2>
              {hub.hallOfFame.length === 0 ? (
                <p className="py-6 text-center text-[13px] text-faint">No runs recorded yet.</p>
              ) : (
                <div className="overflow-x-auto">
                  <table className="arcade-table w-full min-w-[780px] border-collapse text-[13px]">
                    <thead>
                      <tr className="border-b border-line text-left text-[11px] uppercase text-faint">
                        <th className="py-1.5 pr-3">#</th>
                        <th className="py-1.5 pr-3">Guild</th>
                        <th className="py-1.5 pr-3">Score</th>
                        <th className="py-1.5 pr-3">Reached</th>
                        <th className="py-1.5 pr-3">Crowns</th>
                        <th className="py-1.5 pr-3">Tavern</th>
                        <th className="py-1.5 pr-3">Memorial</th>
                        <th className="py-1.5 pr-3">Dregs</th>
                        <th className="py-1.5">Torches</th>
                      </tr>
                    </thead>
                    <tbody>
                      {hub.hallOfFame.map((entry, index) => (
                        <tr key={`${entry.seed}-${index}`} className="border-b border-line-soft">
                          <td className="py-1.5 pr-3 text-faint">{index + 1}</td>
                          <td className="py-1.5 pr-3 font-semibold">
                            {entry.archetypeIcon} {entry.archetypeName}
                          </td>
                          <td className="py-1.5 pr-3 font-bold tabnum text-[#DBA74E]">
                            {entry.score.toLocaleString()}
                          </td>
                          <td className="py-1.5 pr-3 tabnum">
                            {entry.endlessReached > 0
                              ? `Endless #${entry.endlessReached}`
                              : `Match ${Math.min(entry.matchNumber, 15)}`}
                          </td>
                          <td className="py-1.5 pr-3 tabnum text-[#DBA74E]">
                            {entry.chips.toLocaleString()}
                          </td>
                          <td className="py-1.5 pr-3 tabnum">T{entry.tavernTier}</td>
                          <td className="py-1.5 pr-3 tabnum">{entry.memorialCount}</td>
                          <td className="py-1.5 pr-3 tabnum">{entry.dregsPromoted}</td>
                          <td className="py-1.5">
                            <CasinoHearts hearts={entry.heartsLeft} />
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
          <div className="arcade-panel w-full max-w-[560px] p-5">
            <h2 className="arcade-display text-[24px] font-black text-[#DBA74E]">
              ABANDON THE CURRENT RUN?
            </h2>
            <p className="mt-2 text-[13px] text-[#A0988A]">
              Starting as {selectedArchetypeView.name} will abandon the active {active.archetypeName}{" "}
              run and record it in the Hall of Fame.
            </p>
            <div className="mt-5 flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setConfirmOverwrite(false)}
                className="arcade-btn arcade-btn-dark h-10 px-4 text-[13px]"
              >
                CANCEL
              </button>
              <button
                type="button"
                onClick={() => void performStart(true)}
                className="arcade-btn arcade-btn-danger h-10 px-4 text-[13px]"
              >
                ABANDON &amp; START
              </button>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}

function Stat({ label, value }: { label: string; value: number }) {
  return (
    <div className="arcade-stat-tile px-3 py-2">
      <p className="text-[11px] font-bold uppercase tracking-[0.1em] text-faint">{label}</p>
      <p className="mt-0.5 text-[18px] font-bold tabnum text-[#DBA74E]">{value.toLocaleString()}</p>
    </div>
  );
}
