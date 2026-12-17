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
  onBackToTitle,
  onOpenRun,
}: {
  onBackToTitle: () => void;
  onOpenRun: (view: CasinoRunView) => void;
}) {
  const [hub, setHub] = useState<CasinoHubView | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<Tab>("play");
  const [selectedArchetype, setSelectedArchetype] = useState<string | null>(null);
  const [confirmAbandon, setConfirmAbandon] = useState(false);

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

  const startRun = async () => {
    if (!hub || !selectedArchetype || busy) return;
    setBusy("start");
    setError(null);
    try {
      const seed = (Date.now() ^ Math.floor(Math.random() * 1_000_000)) % 1_000_000_000;
      const view = await commands.casinoStartRun(selectedArchetype, seed);
      onOpenRun(view);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  if (loading && !hub) {
    return (
      <div className="mx-auto w-full max-w-[1240px] p-4">
        <LoadingBlock label="Opening the Casino floor" />
      </div>
    );
  }

  if (!hub) {
    return (
      <div className="mx-auto w-full max-w-[900px] p-4">
        <ErrorBlock message={error ?? "Casino Hub could not load."} />
      </div>
    );
  }

  const active = hub.activeRun;
  const hasActive = Boolean(active && active.phase !== "run_over");
  const selectedArchetypeView = hub.archetypes.find((entry) => entry.id === selectedArchetype);
  const selectedLocked = selectedArchetypeView?.unlocked === false;

  return (
    <div className="mx-auto flex h-full min-h-0 w-full max-w-[1320px] flex-col gap-3 overflow-hidden p-3 lg:p-4">
      <header className="flex shrink-0 flex-wrap items-center gap-3 rounded-xl border border-amber-400/25 bg-ink-900/80 px-4 py-3">
        <div className="flex items-center gap-3">
          <span className="flex h-11 w-11 items-center justify-center rounded-xl border border-amber-400/50 bg-amber-400/15 text-[24px] shadow-[0_0_26px_-8px_rgba(245,158,11,0.9)]">
            🎰
          </span>
          <div>
            <h1 className="text-[22px] font-bold tracking-[-0.02em] text-paper">
              Casino Mode
            </h1>
            <p className="text-[12px] text-muted">
              Championship Manager meets Vampire Survivors &amp; Balatro · RNGezus is watching
            </p>
          </div>
        </div>
        <div className="ml-auto flex flex-wrap items-center gap-2">
          <span className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-line bg-ink-850 px-2.5 text-[12px] text-muted">
            📖 Codex <span className="font-semibold text-paper">{hub.discoveredCount}/{hub.codexTotal}</span>
          </span>
          <span className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-line bg-ink-850 px-2.5 text-[12px] text-muted">
            🏆 Challenges <span className="font-semibold text-paper">{hub.completedChallenges}/{hub.challengeTotal}</span>
          </span>
          <button
            type="button"
            onClick={onBackToTitle}
            className="h-8 rounded-lg border border-line bg-ink-850 px-3 text-[12px] font-semibold text-muted hover:bg-ink-800 hover:text-paper"
          >
            ← Title
          </button>
        </div>
      </header>

      {error ? <ErrorBlock message={error} /> : null}

      <div className="flex shrink-0 flex-wrap items-center gap-1 border-b border-line">
        {TABS.map((entry) => (
          <button
            key={entry.value}
            type="button"
            onClick={() => setTab(entry.value)}
            className={cn(
              "relative h-9 px-4 text-[13px] font-semibold transition-colors",
              tab === entry.value
                ? "text-amber-200"
                : "text-muted hover:text-paper",
            )}
          >
            {entry.label}
            {entry.value === "codex" ? (
              <span className="ml-1.5 text-[11px] text-faint">{hub.discoveredCount}/{hub.codexTotal}</span>
            ) : null}
            {entry.value === "challenges" ? (
              <span className="ml-1.5 text-[11px] text-faint">{hub.completedChallenges}/{hub.challengeTotal}</span>
            ) : null}
            {tab === entry.value ? (
              <span className="absolute inset-x-2 bottom-0 h-[2px] rounded-full bg-amber-400" />
            ) : null}
          </button>
        ))}
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto pr-1">
        {tab === "play" ? (
          <div className="flex flex-col gap-4">
            {active ? (
              <section className="relative overflow-hidden rounded-xl border border-amber-400/40 bg-gradient-to-r from-amber-400/[0.12] via-ink-900 to-fuchsia-500/[0.08] p-4">
                <div className="flex flex-wrap items-center gap-4">
                  <span className="flex h-14 w-14 items-center justify-center rounded-xl border border-amber-400/40 bg-ink-950/60 text-[30px]">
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
                      <span className="text-[12px] font-normal text-muted">
                        {active.matchesPlayed} played · {active.evolutionsForged} evolution{active.evolutionsForged === 1 ? "" : "s"}
                      </span>
                    </p>
                    <p className="mt-1 text-[12px] text-muted">
                      {active.phase === "post_match" ? "Shop is open — resume to pick your draft and upgrades." : `Next: ${active.opponentName}${active.bossTitle ? ` · BOSS: ${active.bossTitle}` : ` (rating ${active.opponentRating ?? "?"})`}`}
                    </p>
                    {active.bossGimmick && active.phase !== "post_match" ? (
                      <p className="mt-1 text-[12px] font-medium text-rose-300">⚠ {active.bossGimmick}</p>
                    ) : null}
                  </div>
                  <div className="flex shrink-0 flex-wrap items-center gap-2">
                    {confirmAbandon ? (
                      <>
                        <button
                          type="button"
                          onClick={() => void abandonRun()}
                          disabled={busy !== null}
                          className="h-9 rounded-lg border border-rose-400/60 bg-rose-500/20 px-3 text-[12px] font-bold text-rose-200 hover:bg-rose-500/30 disabled:opacity-50"
                        >
                          {busy === "abandon" ? "Abandoning…" : "Confirm abandon"}
                        </button>
                        <button
                          type="button"
                          onClick={() => setConfirmAbandon(false)}
                          className="h-9 rounded-lg border border-line bg-ink-850 px-3 text-[12px] text-muted hover:text-paper"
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
                          className="h-10 rounded-lg border border-amber-400/70 bg-amber-400/20 px-4 text-[13px] font-bold text-amber-100 shadow-[0_0_24px_-8px_rgba(245,158,11,0.9)] hover:bg-amber-400/30 disabled:opacity-50"
                        >
                          {busy === "resume" ? "Loading…" : "▶ Resume Run"}
                        </button>
                        <button
                          type="button"
                          onClick={() => setConfirmAbandon(true)}
                          disabled={busy !== null}
                          className="h-10 rounded-lg border border-line bg-ink-850 px-3 text-[12px] text-muted hover:border-rose-400/50 hover:text-rose-300"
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
                  <h2 className="text-[15px] font-semibold text-paper">Starter Archetypes</h2>
                  <p className="text-[12px] text-muted">
                    Pick one of three (plus two unlockable) starting squads. Each begins with 3 Hearts, Chips, and a Lv 1 Perk.
                  </p>
                </div>
                {hasActive ? (
                  <span className="rounded-md border border-line bg-ink-850 px-2 py-1 text-[11px] text-faint">
                    Abandon or finish your active run to start a new one
                  </span>
                ) : null}
              </div>
              <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
                {hub.archetypes.map((archetype) => {
                  const selected = selectedArchetype === archetype.id;
                  return (
                    <button
                      key={archetype.id}
                      type="button"
                      disabled={!archetype.unlocked}
                      onClick={() => setSelectedArchetype(archetype.id)}
                      className={cn(
                        "relative overflow-hidden rounded-xl border-2 p-3 text-left transition-all",
                        !archetype.unlocked && "cursor-not-allowed opacity-60",
                        selected
                          ? "border-amber-400/80 bg-ink-850 shadow-[0_0_30px_-10px_rgba(245,158,11,0.85)]"
                          : "border-line bg-ink-900/70 hover:border-line hover:bg-ink-850",
                      )}
                    >
                      <span
                        className="absolute inset-x-0 top-0 h-1"
                        style={{ background: `linear-gradient(90deg, ${archetype.primaryColor}, ${archetype.secondaryColor})` }}
                      />
                      <div className="flex items-start gap-3">
                        <span className="flex h-12 w-12 shrink-0 items-center justify-center rounded-lg border border-white/10 bg-ink-950/60 text-[25px]">
                          {archetype.unlocked ? archetype.icon : "🔒"}
                        </span>
                        <div className="min-w-0 flex-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="text-[14px] font-bold text-paper">{archetype.name}</span>
                            {!archetype.unlocked ? (
                              <span className="rounded border border-rose-400/40 bg-rose-400/10 px-1.5 py-0.5 text-[10px] font-semibold text-rose-300">
                                {archetype.unlockChallengeName ?? "Locked"}
                              </span>
                            ) : null}
                          </div>
                          <p className="mt-0.5 text-[12px] font-medium text-amber-200/90">{archetype.tagline}</p>
                          <p className="mt-1 text-[12px] leading-relaxed text-muted">{archetype.description}</p>
                          <div className="mt-2 flex flex-wrap items-center gap-2 text-[11px]">
                            <span className="rounded border border-amber-400/30 bg-amber-400/10 px-1.5 py-0.5 text-amber-200">
                              🪙 {archetype.startingChips} starting Chips
                            </span>
                            <span className="rounded border border-line bg-ink-950/50 px-1.5 py-0.5 text-muted">
                              {archetype.starterPerkIcon} {archetype.starterPerkName} Lv 1
                            </span>
                          </div>
                        </div>
                      </div>
                      {selected && archetype.unlocked ? (
                        <span className="absolute right-2 top-2 inline-flex h-5 w-5 items-center justify-center rounded-full bg-amber-400 text-[12px] font-bold text-ink-950">
                          ✓
                        </span>
                      ) : null}
                    </button>
                  );
                })}
              </div>
              <div className="mt-3 flex flex-wrap items-center gap-3 rounded-xl border border-line bg-ink-900/70 px-4 py-3">
                <div className="min-w-0 flex-1 text-[12px] text-muted">
                  {selectedArchetypeView && !selectedLocked ? (
                    <>
                      Selected: <span className="font-semibold text-paper">{selectedArchetypeView.icon} {selectedArchetypeView.name}</span>
                      {" "}· 18-man squad · 3 Hearts · 15-match gauntlet + Endless Mode
                    </>
                  ) : (
                    "Select an unlocked archetype to begin."
                  )}
                </div>
                <button
                  type="button"
                  onClick={() => void startRun()}
                  disabled={!selectedArchetype || selectedLocked || hasActive || busy !== null}
                  className="h-10 rounded-lg border border-emerald-400/60 bg-emerald-400/15 px-5 text-[13px] font-bold text-emerald-200 hover:bg-emerald-400/25 disabled:cursor-not-allowed disabled:opacity-40"
                >
                  {busy === "start" ? "Shuffling the deck…" : "🎲 Start Run"}
                </button>
              </div>
            </section>
          </div>
        ) : null}

        {tab === "codex" ? (
          <div className="flex flex-col gap-3">
            <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-line bg-ink-900/70 px-4 py-3">
              <div>
                <h2 className="text-[15px] font-semibold text-paper">
                  Codex · <span className="text-amber-300">{hub.discoveredCount} / {hub.codexTotal} Discovered</span>
                </h2>
                <p className="text-[12px] text-muted">
                  24 upgradable base perks, 8 wildcards, and 8 evolved fusions. Evolution recipes reveal once both ingredients are discovered.
                </p>
              </div>
              <div className="flex items-center gap-2 text-[12px]">
                <span className="rounded border border-line bg-ink-850 px-2 py-1 text-muted">{hub.discoveredCount}/{hub.codexTotal} discovered</span>
                <span className="rounded border border-amber-400/30 bg-amber-400/10 px-2 py-1 text-amber-200">
                  {hub.codex.filter((entry) => entry.isEvolved).length} evolutions
                </span>
              </div>
            </div>
            <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
              {hub.codex.map((card) => {
                const discovered = card.discovered;
                const rarityClass = RARITY_CLASS[card.rarity] ?? RARITY_CLASS.common;
                return (
                  <article
                    key={card.id}
                    className={cn(
                      "relative flex min-h-[176px] flex-col rounded-xl border-2 p-3",
                      rarityClass,
                      !discovered && "casino-silhouette border-line",
                      card.isEvolved && discovered && "casino-gold-frame",
                    )}
                  >
                    <div className="flex items-start gap-2">
                      <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-white/10 bg-black/25 text-[21px]">
                        {discovered ? card.icon : "❓"}
                      </span>
                      <div className="min-w-0 flex-1">
                        <p className={cn("truncate text-[13px] font-bold", discovered ? "text-paper" : "text-faint")}>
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
                    <p className={cn("mt-2 flex-1 text-[11px] leading-relaxed", discovered ? "text-muted" : "text-faint")}>
                      {discovered
                        ? card.description
                        : card.unlocked
                          ? "Draft or evolve this perk to reveal its Codex entry."
                          : `Locked until ${card.unlockChallengeName ?? "a challenge is completed"}.`}
                    </p>
                    {discovered ? (
                      <>
                        <p className="mt-1.5 rounded border border-white/10 bg-black/20 px-2 py-1 text-[11px] font-medium text-paper/90">
                          {card.levelSummary}
                        </p>
                        {card.evolutionHint ? (
                          <p className="mt-1.5 text-[10px] font-semibold text-amber-300">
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
            <div className="rounded-xl border border-line bg-ink-900/70 px-4 py-3">
              <h2 className="text-[15px] font-semibold text-paper">
                Challenges · <span className="text-amber-300">{hub.completedChallenges} / {hub.challengeTotal} Complete</span>
              </h2>
              <p className="text-[12px] text-muted">
                Progress is tracked permanently across runs. Rewards unlock perks, archetypes, and shop perks.
              </p>
            </div>
            <div className="grid gap-2.5 md:grid-cols-2 xl:grid-cols-3">
              {hub.challenges.map((challenge) => (
                <article
                  key={challenge.id}
                  className={cn(
                    "rounded-xl border-2 p-3",
                    challenge.completed
                      ? "border-emerald-400/45 bg-emerald-400/[0.07]"
                      : "border-line bg-ink-900/70",
                  )}
                >
                  <div className="flex items-start gap-2.5">
                    <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-white/10 bg-ink-950/60 text-[20px]">
                      {challenge.icon}
                    </span>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center gap-2">
                        <p className="truncate text-[13px] font-bold text-paper">{challenge.name}</p>
                        {challenge.completed ? (
                          <span className="rounded border border-emerald-400/50 bg-emerald-400/15 px-1.5 py-0.5 text-[9px] font-bold text-emerald-200">
                            COMPLETE
                          </span>
                        ) : null}
                      </div>
                      <p className="mt-0.5 text-[12px] leading-relaxed text-muted">{challenge.description}</p>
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
                  <p className="mt-2 inline-flex rounded border border-amber-400/30 bg-amber-400/10 px-2 py-1 text-[11px] font-semibold text-amber-200">
                    🎁 {challenge.rewardLabel}
                  </p>
                </article>
              ))}
            </div>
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
            <div className="rounded-xl border border-line bg-ink-900/70 p-3">
              <div className="mb-2 flex items-center justify-between gap-2">
                <h2 className="text-[15px] font-semibold text-paper">Hall of Fame</h2>
                <span className="text-[12px] text-faint">Top {hub.hallOfFame.length} runs</span>
              </div>
              {hub.hallOfFame.length === 0 ? (
                <div className="rounded-lg border border-dashed border-line px-4 py-8 text-center text-[13px] text-faint">
                  No runs recorded yet. Lose all 3 Hearts or abandon a run to enter the Hall of Fame.
                </div>
              ) : (
                <div className="overflow-x-auto">
                  <table className="w-full min-w-[760px] border-collapse text-[12px]">
                    <thead>
                      <tr className="border-b border-line text-left text-[11px] uppercase tracking-[0.1em] text-faint">
                        <th className="py-1.5 pr-3">#</th>
                        <th className="py-1.5 pr-3">Archetype</th>
                        <th className="py-1.5 pr-3">Score</th>
                        <th className="py-1.5 pr-3">Reached</th>
                        <th className="py-1.5 pr-3">Wins</th>
                        <th className="py-1.5 pr-3">Chips</th>
                        <th className="py-1.5 pr-3">Evolutions</th>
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
    </div>
  );
}

function StatCard({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-lg border border-line bg-ink-900/70 px-3 py-2">
      <p className="text-[10px] font-semibold uppercase tracking-[0.14em] text-faint">{label}</p>
      <p className="mt-0.5 truncate text-[16px] font-bold tabnum text-paper">{value}</p>
    </div>
  );
}
