import { useCallback, useEffect, useState } from "react";

import { sfx } from "../audio/sfx";
import { commands } from "../bindings";
import { CasinoChipAmount, CasinoHearts, CrownEmblem } from "../components/CasinoBits";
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
import {
  CHAOS_CLASSES,
  guildCaptain,
  guildCaptainId,
  normalizeClassId,
} from "../casino/chaosData";
import { ChaosPortrait } from "../casino/ChaosPortrait";
import {
  ChaosClassCrest,
  ChaosTrinketFrame,
  ChaosTrinketIcon,
} from "../casino/ChaosIcons";

type Tab = "play" | "compendium" | "challenges" | "hall";
type CompendiumTab = "classes" | "trinkets" | "quirks";

const TABS: Array<{ value: Tab; label: string }> = [
  { value: "play", label: "Play" },
  { value: "compendium", label: "Compendium" },
  { value: "challenges", label: "Challenges" },
  { value: "hall", label: "Hall of Fame" },
];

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
      sfx.unlock();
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
      sfx.unlock();
      if (abandonFirst) {
        await commands.casinoAbandonRun();
      }
      const seed =
        ((Date.now() % 1_000_000_000) + Math.floor(Math.random() * 1_000_000)) % 1_000_000_000;
      const view = await commands.casinoStartRun(selectedArchetype, seed, selectedModifiers);
      setConfirmOverwrite(false);
      onOpenRun(view);
    } catch (cause) {
      setError(chaosError(cause));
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
    <div className="mx-auto flex h-full min-h-0 w-full max-w-[1520px] flex-col gap-3 overflow-hidden px-3 py-3 text-paper sm:px-4 lg:px-6 lg:py-4">
      <header className="arcade-panel chaos-featured-frame relative flex shrink-0 flex-wrap items-center gap-3 px-4 py-3">
        <div className="flex items-center gap-3">
          <span className="chaos-sigil flex h-12 w-12 items-center justify-center rounded border border-[#B8873D]/60 bg-[#0F0E11] text-[25px] text-[#C92A35] shadow-[0_3px_0_rgba(0,0,0,0.92)]">
            ☠
          </span>
          <div>
            <h1 className="arcade-display chaos-serif text-[28px] font-black leading-none text-[#DBA74E]">
              {MODE_TITLE}
            </h1>
            <p className="mt-1 text-[13px] font-medium text-[#A0988A]">
              <span className="chaos-serif text-[12px] tracking-[0.16em] text-[#7C8D99]">
                {MODE_TAGLINE}
              </span>{" "}
              · {MODE_SUBTITLE}
            </p>
          </div>
        </div>
        <div className="ml-auto flex flex-wrap items-center gap-2 text-[13px]">
          <span className="arcade-chip">
            CLASSES{" "}
            <b className="text-[#7C8D99]">
              {hub.compendium.discoveredClasses}/{hub.compendium.classesTotal}
            </b>
          </span>
          <span className="arcade-chip">
            RELICS{" "}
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
              <section className="arcade-panel arcade-panel-gold chaos-featured-frame relative p-4">
                <div className="flex flex-wrap items-center gap-4">
                  <div className="min-w-0 flex-1">
                    <p className="chaos-serif text-[11px] font-black uppercase tracking-[0.18em] text-[#DBA74E]">
                      Active Run · {grimCopy(active.archetypeName)}
                    </p>
                    <p className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-[14px] font-semibold">
                      <span>{shortMatchLabel(active.matchLabel)}</span>
                      <CasinoHearts hearts={active.hearts} />
                      <CasinoChipAmount value={active.chips} />
                      <span className="text-[13px] font-normal text-muted">
                        Tavern Renown Tier {active.tavernTier} · {active.matchesPlayed} matches ·{" "}
                        {active.dregsPromoted} Dregs awakened
                      </span>
                    </p>
                    <p className="mt-1 text-[13px] text-[#A0988A]">
                      {active.phase === "post_match"
                        ? "The Tavern Wagon and camp are open."
                        : active.phase === "awaiting_endless_choice"
                          ? "Gauntlet cleared — bank the run or descend into Endless."
                          : `Next: ${grimCopy(active.opponentName)}${
                              active.bossTitle ? ` · ${grimCopy(active.bossTitle)}` : ""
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
              <div className="flex flex-wrap items-end justify-between gap-2">
                <div>
                  <h2 className="arcade-display chaos-serif text-[21px] font-black text-[#E6DFCE]">
                    Guild Origins
                  </h2>
                  <p className="mb-2 mt-0.5 text-[13px] text-[#A0988A]">
                    Six iron-framed charters. Each guild raises 14 Dregs and one named Captain Hero
                    with a signature Class, Relic, and Guild Passive.
                  </p>
                </div>
                <span className="arcade-chip text-[12px] text-[#9E9689]">
                  14 Dregs + 1 Captain · 15-Match Gauntlet + Endless Descent
                </span>
              </div>
              <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
                {hub.archetypes.map((archetype) => {
                  const selected = selectedArchetype === archetype.id;
                  const captain = guildCaptain(archetype);
                  const classId = normalizeClassId(archetype.starterClass, archetype.starterClassName);
                  const classMeta = classId ? CHAOS_CLASSES[classId] ?? null : null;
                  return (
                    <button
                      key={archetype.id}
                      type="button"
                      disabled={!archetype.unlocked}
                      onClick={() => setSelectedArchetype(archetype.id)}
                      className={cn(
                        "arcade-fighter-card chaos-guild-charter relative overflow-hidden text-left",
                        selected && archetype.unlocked && "arcade-fighter-selected",
                        !archetype.unlocked && "opacity-50",
                      )}
                    >
                      <div className="arcade-fighter-banner">
                        <span className="arcade-fighter-icon">
                          {chaosGlyph(archetype.icon)}
                        </span>
                        <span className="min-w-0 flex-1">
                          <span className="arcade-display chaos-serif block truncate text-[17px] font-black">
                            {grimCopy(archetype.name)}
                          </span>
                          <span className="block truncate text-[12px] uppercase tracking-[0.06em] text-[#A0988A]">
                            {grimCopy(archetype.tagline)}
                          </span>
                        </span>
                      </div>
                      <div className="p-3">
                        <div className="flex items-start gap-3">
                          <span className="relative block h-[84px] w-[72px] shrink-0 overflow-hidden border-2 border-[#0A0806] bg-[#070709] shadow-[0_3px_0_rgba(0,0,0,0.9)]">
                            <ChaosPortrait
                              subject={{
                                id: guildCaptainId(archetype.id),
                                name: captain.name,
                                nation: archetype.name,
                                age: captain.age,
                                classId,
                                className: archetype.starterClassName,
                                isDreg: false,
                              }}
                            />
                            <span className="pointer-events-none absolute inset-x-0 bottom-0 bg-black/70 px-1 py-0.5 text-center text-[9px] font-bold uppercase tracking-[0.08em] text-[#DBA74E]">
                              Captain
                            </span>
                          </span>
                          <div className="min-w-0 flex-1">
                            <p className="truncate text-[13px] font-bold text-[#E6DFCE]">
                              {captain.name}
                            </p>
                            <p className="mt-0.5 flex flex-wrap items-center gap-1 text-[12px] text-[#A0988A]">
                              <ChaosClassCrest classId={classId} size={14} className="text-[#DBA74E]" />
                              {archetype.starterClassName}
                              {classMeta ? ` · ${classMeta.group}` : ""}
                            </p>
                            <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
                              <span className="inline-flex items-center gap-1 border border-[#B8873D]/55 bg-[#B8873D]/10 px-1.5 py-0.5 text-[12px] font-bold tabnum text-[#DBA74E]">
                                <CrownEmblem /> {archetype.startingChips} Crowns
                              </span>
                              <span
                                className="inline-flex items-center gap-1 border border-[#4C8074]/55 bg-[#0E1A18] px-1.5 py-0.5 text-[11px] font-semibold text-[#C6D9D2]"
                                title={archetype.starterTrinketName}
                              >
                                <ChaosTrinketIcon
                                  trinketId={archetype.starterTrinket}
                                  size={14}
                                />
                                {archetype.starterTrinketName}
                              </span>
                            </div>
                            <p className="mt-2 text-[12px] leading-relaxed text-[#A0988A]">
                              {grimCopy(archetype.description)}
                            </p>
                          </div>
                        </div>
                        <div className="arcade-subpanel mt-2.5 border-l-2 border-l-[#4C8074] px-2 py-1.5">
                          <p className="text-[10px] font-bold uppercase tracking-[0.14em] text-[#6E675F]">
                            Guild Passive · {grimCopy(archetype.passiveName)}
                          </p>
                          <p className="text-[13px] leading-snug text-[#E6DFCE]/95">
                            {grimCopy(archetype.passiveDescription)}
                          </p>
                        </div>
                        {!archetype.unlocked ? (
                          <p className="mt-2 text-[12px] font-bold text-[#C92A35]">
                            Sealed: complete {grimCopy(archetype.unlockChallengeName) || "a challenge"}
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
                <span>OATHS · CARVED IRON RUN MODIFIERS</span>
                <span className="text-[12px]">
                  {selectedModifiers.length > 0
                    ? `x${selectedModifierScore.toFixed(2)} score multiplier`
                    : "Swear an Oath for a harder descent"}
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
                        "chaos-oath-toggle px-2.5 py-2 text-left",
                        selected && "chaos-oath-active",
                        !modifier.unlocked && "cursor-not-allowed opacity-45",
                      )}
                    >
                      <div className="flex items-center justify-between gap-1">
                        <span className="text-[12px] font-bold text-[#E6DFCE]">
                          <span className="mr-1 text-[#DBA74E]">{modifierSigil(modifier.id)}</span>
                          {modifierName(modifier.id, modifier.name)}
                        </span>
                        <span className="text-[12px] font-bold tabnum text-[#DBA74E]">
                          x{(modifier.scoreMultiplier ?? 1).toFixed(2)}
                        </span>
                      </div>
                      <p className="mt-1 text-[12px] leading-snug text-[#A0988A]">
                        {modifier.unlocked
                          ? grimCopy(modifier.description)
                          : `Locked: ${grimCopy(modifier.unlockHint)}`}
                      </p>
                      <p className="mt-1 text-[10px] font-bold uppercase tracking-[0.12em] text-[#6E675F]">
                        {selected ? "Oath Sworn" : modifier.unlocked ? "Tap to swear" : "Sealed"}
                      </p>
                    </button>
                  );
                })}
              </div>
              <div className="mt-3 flex flex-wrap items-center gap-3 border-t border-[#2D2930] pt-3">
                <div className="min-w-0 flex-1 text-[13px] text-[#A0988A]">
                  {selectedArchetypeView && !selectedLocked ? (
                    <>
                      Sworn:{" "}
                      <b className="text-[#DBA74E]">
                        {chaosGlyph(selectedArchetypeView.icon)}{" "}
                        {grimCopy(selectedArchetypeView.name)}
                      </b>{" "}
                      · Captain {guildCaptain(selectedArchetypeView).name} (
                      {selectedArchetypeView.starterClassName}) · 14 Dregs · 15-match Gauntlet + Endless
                    </>
                  ) : (
                    "Select an unlocked Guild Charter to begin."
                  )}
                </div>
                <button
                  type="button"
                  onClick={() => void startRun()}
                  disabled={!selectedArchetype || selectedLocked || busy !== null}
                  className="arcade-btn arcade-btn-green h-12 px-7 text-[15px]"
                >
                  {busy === "start" ? "Binding..." : "ENTER THE PITCH"}
                </button>
              </div>
            </section>
          </div>
        ) : null}

        {tab === "compendium" ? (
          <div className="flex flex-col gap-3">
            <div className="arcade-panel flex flex-wrap items-center justify-between gap-2 px-4 py-3">
              <div>
                <h2 className="arcade-display chaos-serif text-[20px] font-black text-[#DBA74E]">
                  Compendium
                </h2>
                <p className="text-[13px] text-[#A0988A]">
                  Twelve Classes, twenty-four Relics, twelve Quirks. Discover them through the
                  Tavern, the pitch, and the Blood Altar.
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
                {hub.compendium.classes.map((entry) => {
                  const classId = normalizeClassId(entry.id, entry.name);
                  return (
                    <article
                      key={entry.id}
                      className={cn(
                        "arcade-panel p-3",
                        !entry.discovered && "opacity-55",
                      )}
                    >
                      <p className="chaos-serif flex items-center gap-1.5 text-[14px] font-bold text-[#E6DFCE]">
                        <ChaosClassCrest
                          classId={classId}
                          size={16}
                          className="text-[#DBA74E]"
                        />
                        {entry.discovered ? entry.name : "??? Class"}
                      </p>
                      <p className="mt-0.5 text-[11px] font-bold uppercase tracking-[0.1em] text-[#7C8D99]">
                        {entry.group}
                      </p>
                      <p className="mt-1 text-[12px] leading-relaxed text-[#A0988A]">
                        {entry.discovered
                          ? grimCopy(entry.description)
                          : "Recruit or awaken this Class to reveal it."}
                      </p>
                    </article>
                  );
                })}
              </div>
            ) : null}
            {compendiumTab === "trinkets" ? (
              <div className="grid gap-2.5 md:grid-cols-2 xl:grid-cols-4">
                {hub.compendium.trinkets.map((entry) => (
                  <article
                    key={entry.id}
                    className={cn(
                      "arcade-panel p-3",
                      !entry.discovered && "opacity-55",
                    )}
                  >
                    <div className="flex items-start gap-2">
                      <ChaosTrinketFrame
                        rarity={entry.rarity}
                        trinketId={entry.id}
                        name={entry.name}
                        size={36}
                      />
                      <div className="min-w-0 flex-1">
                        <p className="chaos-serif truncate text-[14px] font-bold text-[#E6DFCE]">
                          {entry.discovered ? entry.name : "??? Relic"}
                        </p>
                        <p
                          className={cn(
                            "text-[11px] font-bold uppercase tracking-[0.1em]",
                            entry.rarity === "boss"
                              ? "text-[#C9B5D8]"
                              : entry.rarity === "rare"
                                ? "text-[#DBA74E]"
                                : "text-[#9E9689]",
                          )}
                        >
                          {entry.rarityLabel}
                          {entry.discovered ? ` · x${entry.ownedCount} owned` : ""}
                        </p>
                      </div>
                    </div>
                    <p className="mt-2 text-[12px] leading-relaxed text-[#A0988A]">
                      {entry.discovered
                        ? grimCopy(entry.description)
                        : "Found in the Tavern or taken from a slain Boss."}
                    </p>
                  </article>
                ))}
              </div>
            ) : null}
            {compendiumTab === "quirks" ? (
              <div className="grid gap-2.5 md:grid-cols-2 xl:grid-cols-4">
                {hub.compendium.quirks.map((entry) => (
                  <article
                    key={entry.id}
                    className={cn(
                      "arcade-panel p-3",
                      !entry.discovered && "opacity-55",
                    )}
                  >
                    <p className="chaos-serif text-[14px] font-bold text-[#E6DFCE]">
                      {entry.discovered ? `${chaosGlyph(entry.icon) || "◆"} ${entry.name}` : "??? Quirk"}
                    </p>
                    <p
                      className={cn(
                        "text-[11px] font-bold uppercase tracking-[0.1em]",
                        entry.positive ? "text-[#4C8074]" : "text-[#C92A35]",
                      )}
                    >
                      {entry.positive ? "Positive Quirk" : "Negative Quirk"}
                    </p>
                    <p className="mt-1 text-[12px] leading-relaxed text-[#A0988A]">
                      {entry.discovered
                        ? grimCopy(entry.description)
                        : "Encounter this quirk to reveal it."}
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
              <h2 className="arcade-display chaos-serif text-[20px] font-black text-[#E6DFCE]">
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
                    <h3 className="arcade-display chaos-serif text-[15px] font-black text-[#9E9689]">
                      {grimCopy(groupLabel)}
                    </h3>
                    <span className="arcade-chip text-[12px]">
                      {done}/{entries.length}
                    </span>
                  </div>
                  <div className="grid gap-2.5 md:grid-cols-2 xl:grid-cols-4">
                    {entries.map((challenge) => (
                      <article
                        key={challenge.id}
                        className={cn(
                          "arcade-panel p-3",
                          challenge.completed && "arcade-panel-gold",
                        )}
                      >
                        <p className="chaos-serif text-[14px] font-bold text-[#E6DFCE]">
                          <span className="mr-1 text-[#DBA74E]">{chaosGlyph(challenge.icon)}</span>
                          {grimCopy(challenge.name)}
                        </p>
                        <p className="mt-0.5 text-[12px] leading-relaxed text-[#A0988A]">
                          {grimCopy(challenge.description)}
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
                        <p className="mt-2 text-[12px] text-[#DBA74E]">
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
              <Stat label="Runs Ended" value={hub.lifetime.runsCompleted} />
              <Stat label="Gauntlets Cleared" value={hub.lifetime.runsCleared15} />
              <Stat label="Matches Fought" value={hub.lifetime.matchesPlayed} />
              <Stat label="Claimed by the Pitch" value={hub.lifetime.totalClaims} />
              <Stat label="Death's Door Survivals" value={hub.lifetime.deathsDoorSurvived} />
              <Stat label="Virtues Triggered" value={hub.lifetime.totalVirtues} />
              <Stat
                label="Cursed Classes Discovered"
                value={hub.compendium.discoveredClasses}
              />
              <Stat label="Relics Found" value={hub.lifetime.totalTrinketsFound} />
            </div>
            <div className="arcade-panel p-3">
              <h2 className="arcade-display chaos-serif mb-2 text-[19px] font-black text-[#DBA74E]">
                Hall of Fame
              </h2>
              {hub.hallOfFame.length === 0 ? (
                <p className="py-6 text-center text-[13px] text-faint">
                  No souls recorded yet. The ledger is patient.
                </p>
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
                            {chaosGlyph(entry.archetypeIcon)} {grimCopy(entry.archetypeName)}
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
          <div className="arcade-panel chaos-featured-frame w-full max-w-[560px] p-5">
            <h2 className="arcade-display chaos-serif text-[24px] font-black text-[#DBA74E]">
              ABANDON THE CURRENT RUN?
            </h2>
            <p className="mt-2 text-[13px] text-[#A0988A]">
              Starting as {grimCopy(selectedArchetypeView.name)} will abandon the active{" "}
              {grimCopy(active.archetypeName)} run and record it in the Hall of Fame.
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
      <p className="mt-0.5 text-[18px] font-bold tabnum text-[#DBA74E]">
        {value.toLocaleString()}
      </p>
    </div>
  );
}
