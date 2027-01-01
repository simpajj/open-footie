import { useState } from "react";

import type { RoyaleHeroView, RoyaleSetupView, RoyaleTribeView } from "../bindings";
import { cn } from "../lib/format";
import { TribePill, ThresholdRow } from "./components";
import { withAlpha } from "./constants";

function TribeCard({
  tribe,
  active,
}: {
  tribe: RoyaleTribeView;
  active: boolean;
}) {
  const [expanded, setExpanded] = useState(false);
  return (
    <div
      className={cn(
        "rounded-lg border p-2.5 transition-colors",
        active
          ? "border-line bg-ink-900/85"
          : "border-line-soft bg-ink-950/45 opacity-70",
      )}
    >
      <button
        type="button"
        onClick={() => setExpanded((value) => !value)}
        className="flex w-full items-start justify-between gap-2 text-left"
      >
        <div className="min-w-0">
          <TribePill code={tribe.id} name={tribe.name} />
          <p className="mt-1.5 text-[11px] leading-snug text-muted">{tribe.tagline}</p>
        </div>
        <span
          className={cn(
            "shrink-0 rounded border px-1.5 py-0.5 text-[9px] font-bold uppercase tracking-[0.08em]",
            active
              ? "border-emerald-400/45 bg-emerald-400/10 text-emerald-200"
              : "border-rose-400/35 bg-rose-400/10 text-rose-300",
          )}
        >
          {active ? "Active" : "Banned"}
        </span>
      </button>
      {expanded ? (
        <div className="mt-2 border-t border-line-soft pt-2">
          <ThresholdRow thresholds={tribe.thresholds} compact />
        </div>
      ) : (
        <p className="mt-1.5 text-[10px] text-faint">
          Click to inspect 2 / 4 / 6 synergy thresholds
        </p>
      )}
    </div>
  );
}

function HeroOptionCard({
  hero,
  index,
  disabled,
  onPick,
}: {
  hero: RoyaleHeroView;
  index: number;
  disabled: boolean;
  onPick: () => void;
}) {
  const passive = hero.kind === "passive";
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={onPick}
      className={cn(
        "group flex flex-col rounded-xl border bg-ink-900/90 p-4 text-left transition-all",
        "hover:-translate-y-0.5 hover:border-amber-300/55 disabled:cursor-not-allowed disabled:opacity-50",
        "border-line",
      )}
      style={{
        boxShadow: "inset 0 1px 0 rgba(255,255,255,0.03)",
      }}
    >
      <div className="flex items-start justify-between gap-2">
        <div>
          <p className="text-[10px] font-semibold uppercase tracking-[0.16em] text-faint">
            Manager Choice {index + 1}
          </p>
          <h3 className="mt-1 text-[18px] font-semibold tracking-[-0.01em] text-paper">
            {hero.name}
          </h3>
          <p className="text-[11px] text-muted">{hero.epithet}</p>
        </div>
        <span
          className={cn(
            "shrink-0 rounded-md border px-2 py-1 text-[10px] font-bold uppercase tracking-[0.08em]",
            passive
              ? "border-sky-400/45 bg-sky-400/10 text-sky-200"
              : "border-amber-300/55 bg-amber-300/12 text-amber-200",
          )}
        >
          {passive ? "Passive" : `${hero.cost} Coin Power`}
        </span>
      </div>
      <p className="mt-4 flex-1 rounded-lg border border-line-soft bg-ink-950/45 p-3 text-[12px] leading-relaxed text-slate-200">
        {hero.description}
      </p>
      <div className="mt-3 flex items-center justify-between">
        <span className="text-[10px] uppercase tracking-[0.1em] text-faint">
          {passive ? "Always on" : "Once per round"}
        </span>
        <span
          className="rounded-md border border-amber-300/45 bg-amber-300/10 px-2.5 py-1 text-[11px] font-semibold text-amber-100 transition-colors group-hover:bg-amber-300/20"
          style={{ borderColor: withAlpha("#fbbf24", "66") }}
        >
          Pick Manager →
        </span>
      </div>
    </button>
  );
}


export function RoyaleSetupScreen({
  setup,
  busy,
  onPickHero,
  onBack,
}: {
  setup: RoyaleSetupView;
  busy: boolean;
  onPickHero: (index: number) => void;
  onBack: () => void;
}) {
  const activeIds = new Set(setup.activeTribes.map((tribe) => tribe.id));
  const allTribes = [...setup.activeTribes, ...setup.bannedTribes].sort((a, b) =>
    a.name.localeCompare(b.name),
  );
  return (
    <div className="min-h-dvh bg-ink-950 px-4 py-5 text-paper lg:px-8">
      <div className="mx-auto max-w-[1280px]">
        <header className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <p className="text-[11px] font-semibold uppercase tracking-[0.22em] text-amber-300/85">
              11v11 Football Auto-Battler
            </p>
            <h1 className="mt-1 text-[30px] font-semibold leading-none tracking-[-0.03em] text-paper">
              {setup.gameTitle}
            </h1>
            <p className="mt-2 max-w-[720px] text-[13px] leading-relaxed text-muted">
              8 managers. 30 HP. 5 active Tactical Tribes. Draft a full XI, chase
              In-Form triples, and outlast seven rivals in compressed
              highlight-reel clashes until only one manager remains.
            </p>
          </div>
          <div className="flex items-center gap-2">
            <span className="rounded-md border border-line bg-ink-900 px-2.5 py-1.5 text-[11px] tabnum text-faint">
              Lobby seed {setup.seed}
            </span>
            <button
              type="button"
              onClick={onBack}
              disabled={busy}
              className="h-8 rounded-md border border-line bg-ink-900 px-3 text-[11px] font-medium text-muted hover:bg-ink-800 hover:text-paper disabled:opacity-45"
            >
              Back to Title
            </button>
          </div>
        </header>

        <section className="mt-5 rounded-xl border border-line bg-ink-900/60 p-3.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <p className="text-[11px] font-semibold uppercase tracking-[0.16em] text-emerald-300">
                Matchday Pool — 5 Active Tribes
              </p>
              <p className="mt-0.5 text-[11px] text-faint">
                Only these tribes plus Neutral/Core cards appear in this run&apos;s
                shared transfer pool.
              </p>
            </div>
            <p className="text-[11px] font-medium text-rose-300/85">
              3 tribes banned this lobby
            </p>
          </div>
          <div className="mt-3 grid gap-2 sm:grid-cols-2 xl:grid-cols-4">
            {allTribes.map((tribe) => (
              <TribeCard
                key={tribe.id}
                tribe={tribe}
                active={activeIds.has(tribe.id)}
              />
            ))}
          </div>
        </section>

        <section className="mt-5">
          <div className="flex flex-wrap items-end justify-between gap-2">
            <div>
              <p className="text-[11px] font-semibold uppercase tracking-[0.16em] text-faint">
                Choose your Manager
              </p>
              <p className="mt-0.5 text-[12px] text-muted">
                Pick 1 of 3 hero powers. Every hero in the lobby is unique.
              </p>
            </div>
            <div className="flex gap-1.5 text-[10px] text-faint">
              <span className="rounded border border-line bg-ink-900 px-2 py-1">
                30 HP (+5 Gaffer)
              </span>
              <span className="rounded border border-line bg-ink-900 px-2 py-1">
                3 Coins start · 10 cap
              </span>
              <span className="rounded border border-line bg-ink-900 px-2 py-1">
                3/1/1/0 economy
              </span>
            </div>
          </div>
          <div className="mt-3 grid gap-3 lg:grid-cols-3">
            {setup.heroChoices.map((hero, index) => (
              <HeroOptionCard
                key={hero.id}
                hero={hero}
                index={index}
                disabled={busy}
                onPick={() => onPickHero(index)}
              />
            ))}
          </div>
        </section>
      </div>
    </div>
  );
}
