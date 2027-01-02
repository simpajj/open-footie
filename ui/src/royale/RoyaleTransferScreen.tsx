import { useEffect, useMemo, useState } from "react";
import type { DragEvent as ReactDragEvent } from "react";

import type {
  RoyaleCardView_Serialize,
  RoyaleLobbyView_Serialize,
  RoyaleSlotView_Serialize,
  RoyaleSynergyView_Serialize,
} from "../bindings";
import { commands } from "../bindings";
import { cn } from "../lib/format";
import { HpBar, TribePill } from "./components";
import { ordinal, pitchPosition, tribeStyle, withAlpha } from "./constants";
import { KitShirt, TribeIcon } from "./tribeVisuals";

type SlotRef = { bench: boolean; index: number };

function surname(name: string): string {
  const parts = name.trim().split(/\s+/);
  return parts.length > 1 ? parts[parts.length - 1] : (parts[0] ?? name);
}

function slotLabel(slot: SlotRef, lobby: RoyaleLobbyView_Serialize): string {
  if (slot.bench) return `Bench ${slot.index + 1}`;
  const match = lobby.starters.find((entry) => entry.index === slot.index);
  return `XI ${match ? match.slotPosition : `#${slot.index + 1}`}`;
}

function cardAt(
  lobby: RoyaleLobbyView_Serialize,
  slot: SlotRef,
): RoyaleCardView_Serialize | null {
  const list = slot.bench ? lobby.bench : lobby.starters;
  return list.find((entry) => entry.index === slot.index)?.card ?? null;
}

function nationalityTrim(nationality: string): string {
  switch (nationality) {
    case "Albion":
      return "#e2e8f0";
    case "Esperia":
      return "#fbbf24";
    case "Norrland":
      return "#60a5fa";
    default:
      return "#94a3b8";
  }
}

function cardTooltip(card: RoyaleCardView_Serialize, extra?: string): string {
  const secondary = card.secondaryPositions.length
    ? ` · Alt ${card.secondaryPositions.join("/")}`
    : "";
  const attrs = card.keyAttributes
    .map((attribute) => `${attribute.label} ${attribute.value}`)
    .join(" · ");
  const copies = card.inForm
    ? "In-Form card (fused from 3 copies)"
    : card.ownedCopies >= 2
      ? `${card.ownedCopies}/3 copies owned — next copy fuses In-Form!`
      : `${card.ownedCopies}/3 copies owned`;
  const lines = [
    `${card.name}${card.inForm ? " ★" : ""} — ${card.position} (${card.positionLabel})${secondary}`,
    `Tier ${card.tier} · ${card.nationality} · ${card.age}y · OVR ${card.overall}${
      card.growthLevel > 0 ? ` · Growth +${card.growthLevel}` : ""
    }`,
    `Tribe: ${card.tribeName ?? "Neutral"}`,
    `Attributes: ${attrs}`,
    `${card.traitTag}: ${card.passive}`,
    `In-Form ×2: ${card.passiveInForm}`,
    copies,
  ];
  if (extra) lines.push(extra);
  return lines.join("\n");
}

// Mirrors `sim-core`'s deterministic auto-placement for Discover rewards so
// the modal can state the exact destination before the player confirms.
function positionGroup(code: string): "GK" | "DEF" | "MID" | "ATT" {
  switch (code) {
    case "GK":
      return "GK";
    case "DC":
    case "DL":
    case "DR":
      return "DEF";
    case "DM":
    case "MC":
    case "AM":
      return "MID";
    case "AML":
    case "AMR":
    case "ST":
      return "ATT";
    default:
      return "MID";
  }
}

function positionalFit(slotPosition: string, actual: string): number {
  if (slotPosition === actual) return 1;
  const expected = positionGroup(slotPosition);
  const actualGroup = positionGroup(actual);
  if (expected === "GK" || actualGroup === "GK") return 0;
  let base = 0.5;
  if (expected === "DEF" && actualGroup === "DEF") base = 0.72;
  else if (expected === "DEF" && actualGroup === "MID") base = 0.52;
  else if (expected === "DEF" && actualGroup === "ATT") base = 0.12;
  else if (expected === "MID" && actualGroup === "DEF") base = 0.58;
  else if (expected === "MID" && actualGroup === "MID") base = 0.78;
  else if (expected === "MID" && actualGroup === "ATT") base = 0.6;
  else if (expected === "ATT" && actualGroup === "DEF") base = 0.08;
  else if (expected === "ATT" && actualGroup === "MID") base = 0.56;
  else if (expected === "ATT" && actualGroup === "ATT") base = 0.8;
  let bump = 0;
  if (
    (slotPosition === "DL" && actual === "DR") ||
    (slotPosition === "DR" && actual === "DL")
  ) {
    bump = 0.14;
  } else if (
    (slotPosition === "DL" && actual === "AML") ||
    (slotPosition === "DR" && actual === "AMR")
  ) {
    bump = 0.1;
  } else if (
    (slotPosition === "DM" && actual === "DC") ||
    (slotPosition === "DC" && actual === "DM")
  ) {
    bump = 0.16;
  } else if (
    (slotPosition === "MC" && actual === "AM") ||
    (slotPosition === "AM" && actual === "MC")
  ) {
    bump = 0.12;
  } else if (
    (slotPosition === "AML" && actual === "AM") ||
    (slotPosition === "AMR" && actual === "AM")
  ) {
    bump = 0.08;
  } else if (slotPosition === "ST" && actual === "AM") {
    bump = 0.1;
  }
  return Math.min(1, base + bump);
}

function slotFit(slotPosition: string, card: RoyaleCardView_Serialize): number {
  let best = positionalFit(slotPosition, card.position);
  for (const secondary of card.secondaryPositions) {
    best = Math.max(best, positionalFit(slotPosition, secondary));
  }
  return best;
}

function placementQuality(card: RoyaleCardView_Serialize): number {
  return card.overall + (card.inForm ? 4 : 0);
}

function describeDiscoverPlacement(
  lobby: RoyaleLobbyView_Serialize,
  card: RoyaleCardView_Serialize,
): string {
  const emptyBench = lobby.bench.find((slot) => !slot.card);
  if (emptyBench) {
    return `Will be placed on Bench (${emptyBench.slotLabel}).`;
  }
  const dregCandidates = lobby.starters
    .filter((slot) => slot.card?.isDreg)
    .map((slot) => ({ slot, fit: slotFit(slot.slotPosition, card) }))
    .sort(
      (a, b) => b.fit - a.fit || a.slot.index - b.slot.index,
    );
  if (dregCandidates.length > 0) {
    const slot = dregCandidates[0].slot;
    const target = slot.card!;
    return `Replaces: ${slot.slotPosition} — ${target.name} (${target.overall})`;
  }
  let targetSlot: RoyaleSlotView_Serialize | null = null;
  let targetCard: RoyaleCardView_Serialize | null = null;
  let weakest = Number.POSITIVE_INFINITY;
  for (const slot of lobby.bench) {
    if (!slot.card) continue;
    const quality = placementQuality(slot.card);
    if (quality < weakest) {
      weakest = quality;
      targetSlot = slot;
      targetCard = slot.card;
    }
  }
  for (const slot of lobby.starters) {
    if (!slot.card) continue;
    const quality = placementQuality(slot.card);
    if (quality < weakest) {
      weakest = quality;
      targetSlot = slot;
      targetCard = slot.card;
    }
  }
  if (!targetSlot || !targetCard) return "Will be placed in your squad.";
  const slotLabelText =
    targetSlot.line === "bench"
      ? targetSlot.slotLabel
      : targetSlot.slotPosition;
  return `Replaces: ${slotLabelText} — ${targetCard.name} (${targetCard.position} · ${targetCard.overall})`;
}

// ---------------------------------------------------------------------------
// Crisp inline SVG iconography
// ---------------------------------------------------------------------------

function CoinIcon({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 16 16" className={cn("shrink-0", className)} aria-hidden="true">
      <circle cx="8" cy="8" r="6.4" fill="#fbbf24" stroke="#fef3c7" strokeWidth="1" />
      <circle cx="8" cy="8" r="3.9" fill="none" stroke="#b45309" strokeWidth="1.1" />
      <path
        d="M8 5.5v5M6.3 7h3.4M6.3 9.2h3.4"
        stroke="#78350f"
        strokeWidth="1.15"
        strokeLinecap="round"
      />
    </svg>
  );
}

function HeartIcon({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 16 16" className={cn("shrink-0", className)} aria-hidden="true">
      <path
        d="M8 13.5S2.2 10 2.2 5.7A3.2 3.2 0 0 1 8 3.8a3.2 3.2 0 0 1 5.8 1.9C13.8 10 8 13.5 8 13.5Z"
        fill="currentColor"
      />
    </svg>
  );
}

function ArrowUpIcon({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 16 16"
      className={cn("shrink-0", className)}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.9"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M8 13V3.5M4 7.5 8 3.5l4 4" />
    </svg>
  );
}

function RefreshIcon({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 16 16"
      className={cn("shrink-0", className)}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M13 8a5 5 0 1 1-1.4-3.5" />
      <path d="M13 3v2.7h-2.7" />
    </svg>
  );
}

function SnowflakeIcon({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 16 16"
      className={cn("shrink-0", className)}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      aria-hidden="true"
    >
      <path d="M8 1.8v12.4M2.6 4.9l10.8 6.2M13.4 4.9 2.6 11.1" />
      <path d="M6.3 2.8 8 4.5l1.7-1.7M6.3 13.2 8 11.5l1.7 1.7" />
    </svg>
  );
}

function BoltIcon({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 16 16" className={cn("shrink-0", className)} aria-hidden="true">
      <path
        d="M9.4 1.5 3.6 9h3.7l-1 5.5L12.4 7H8.8l.6-5.5Z"
        fill="currentColor"
      />
    </svg>
  );
}

// ---------------------------------------------------------------------------
// Top bar standings strip
// ---------------------------------------------------------------------------

function StandingsPills({ lobby }: { lobby: RoyaleLobbyView_Serialize }) {
  return (
    <div className="flex min-w-0 flex-1 items-center justify-center gap-1.5 px-1">
      {lobby.standings.map((standing) => {
        const tooltip = [
          `${standing.name} — ${standing.heroName}`,
          `HP ${standing.hp}/${standing.maxHp} · Tier ${standing.scoutTier} · ${standing.wins}W-${standing.draws}D-${standing.losses}L${
            standing.placement ? ` · ${ordinal(standing.placement)}` : ""
          }`,
          standing.lastOpponentName
            ? `Last: ${standing.lastResult ?? "—"} vs ${standing.lastOpponentName}${
                standing.lastOpponentWasGhost ? " (Ghost)" : ""
              } · Opponent dominant tribe: ${
                standing.lastOpponentDominantTribe ?? "None"
              }`
            : "No match played yet",
          `Hero power: ${standing.heroName}`,
        ].join("\n");
        return (
          <div
            key={standing.managerId}
            title={tooltip}
            className={cn(
              "flex h-9 min-w-0 max-w-[152px] flex-1 flex-col justify-center rounded-lg border px-2",
              standing.isHuman
                ? "border-amber-300/80 bg-amber-300/[0.1] shadow-[0_0_14px_rgba(251,191,36,0.18)] ring-1 ring-amber-300/60"
                : "border-line bg-ink-950/50",
              !standing.alive ? "opacity-40" : "",
            )}
          >
            <p
              className={cn(
                "min-w-0 overflow-hidden text-ellipsis whitespace-nowrap text-[11px] font-semibold leading-none xl:text-[12px]",
                standing.isHuman ? "text-amber-50" : "text-slate-100",
              )}
            >
              {standing.isHuman ? "You" : standing.name}
            </p>
            <div className="mt-1.5 flex items-center gap-1.5">
              <HpBar
                hp={standing.hp}
                maxHp={standing.maxHp}
                className="min-w-0 flex-1"
              />
              <span className="shrink-0 text-[9px] font-bold leading-none tabnum text-faint">
                T{standing.scoutTier}
              </span>
            </div>
          </div>
        );
      })}
    </div>
  );
}

// ---------------------------------------------------------------------------
// Collectible-style shop card
// ---------------------------------------------------------------------------

function OfferCard({
  card,
  frozen,
  busy,
  affordable,
  tooltipExtra,
  onClick,
  claimLabel,
  className,
}: {
  card: RoyaleCardView_Serialize;
  frozen: boolean;
  busy: boolean;
  affordable: boolean;
  tooltipExtra?: string;
  onClick: () => void;
  claimLabel?: string;
  className?: string;
}) {
  const style = tribeStyle(card.tribe);
  const accent = card.inForm ? "#fbbf24" : style.color;
  const triple = card.tripleProgress >= 2 && !card.inForm;
  const pair = !triple && !card.inForm && card.tripleProgress === 1;
  const highTier = card.tier >= 5 && !card.inForm;
  const midTier = card.tier >= 3 && card.tier <= 4 && !card.inForm;
  const ornate = highTier && !pair && !triple;
  const hasCopyBadge = pair || triple;
  const disabled = busy || (!claimLabel && !affordable);
  const title = cardTooltip(
    card,
    claimLabel ? (tooltipExtra ?? "Free Discover pick — click to claim.") : tooltipExtra,
  );
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      title={title}
      className={cn(
        "group relative flex h-full w-full min-w-0 flex-col overflow-hidden rounded-xl border-2 bg-ink-900 p-2 text-left shadow-[0_8px_18px_rgba(0,0,0,0.35)] transition-all duration-150",
        triple
          ? "royale-triple-pulse border-amber-300/90 shadow-[0_0_26px_rgba(251,191,36,0.28)]"
          : pair
            ? "border-cyan-300/70 shadow-[0_0_16px_rgba(34,211,238,0.16)] ring-1 ring-cyan-300/20"
            : card.inForm
              ? "border-amber-300/70"
              : frozen
                ? "border-cyan-300/80"
                : highTier
                  ? "border-amber-300/75 shadow-[0_0_18px_rgba(251,191,36,0.18)] ring-1 ring-amber-200/25 hover:border-amber-200/90"
                  : midTier
                    ? "border-slate-200/55 shadow-[0_0_14px_rgba(203,213,225,0.1)] ring-1 ring-white/10 hover:border-slate-100/75"
                    : "border-slate-500/60 hover:border-slate-300/70",
        frozen &&
          "ring-2 ring-cyan-300/50 shadow-[0_0_20px_rgba(34,211,238,0.22)]",
        !claimLabel && !affordable ? "opacity-60" : "hover:-translate-y-0.5",
        className,
      )}
      style={{
        backgroundImage: `radial-gradient(120% 85% at 50% 0%, ${withAlpha(
          accent,
          "2e",
        )}, transparent 64%)`,
      }}
    >
      <span
        className="pointer-events-none absolute inset-x-0 top-0 h-[3px]"
        style={{
          background: `linear-gradient(90deg, ${accent}, ${withAlpha(
            accent,
            "22",
          )})`,
        }}
      />
      <span
        className="pointer-events-none absolute inset-0"
        style={style.pattern}
      />
      <span
        className="pointer-events-none absolute inset-y-0 left-0 w-[2px]"
        style={{
          background: `linear-gradient(180deg, ${accent}, transparent 85%)`,
        }}
      />
      <span
        className="pointer-events-none absolute right-1.5 top-1.5 opacity-[0.14]"
        style={{ color: style.color }}
      >
        <TribeIcon code={card.tribe} size={32} />
      </span>
      {ornate ? (
        <>
          <span className="pointer-events-none absolute -right-8 -top-8 h-24 w-24 rounded-full bg-amber-300/20 blur-2xl" />
          <span className="pointer-events-none absolute -bottom-8 -left-8 h-20 w-20 rounded-full bg-amber-300/10 blur-2xl" />
          <span className="pointer-events-none absolute right-1 top-1 h-3 w-3 rounded-tr border-r-2 border-t-2 border-amber-200/80" />
          <span className="pointer-events-none absolute bottom-1 left-1 h-3 w-3 rounded-bl border-b-2 border-l-2 border-amber-200/60" />
        </>
      ) : null}
      {triple ? (
        <span className="royale-card-shimmer pointer-events-none absolute inset-0" />
      ) : null}

      <div className="relative flex shrink-0 items-start gap-2">
        <div
          className="flex h-11 w-11 shrink-0 items-center justify-center rounded-lg border border-white/10 bg-ink-950/55"
          style={{
            backgroundImage: `radial-gradient(circle at 50% 30%, ${withAlpha(
              accent,
              "30",
            )}, transparent 72%)`,
          }}
        >
          <KitShirt
            tribe={card.tribe}
            primary={accent}
            trim={
              card.inForm ? "#fde68a" : nationalityTrim(card.nationality)
            }
            className="h-10 w-10 drop-shadow-[0_3px_5px_rgba(0,0,0,0.55)]"
          />
        </div>
        <div className="flex min-w-0 flex-1 items-start justify-between gap-1">
          <div className="shrink-0">
            <p className="text-[30px] font-black leading-[0.82] tracking-[-0.04em] tabnum text-white">
              {card.overall}
            </p>
            <span className="mt-1 inline-flex items-center justify-center rounded-md border border-white/20 bg-white/[0.08] px-1.5 py-0.5 text-[10px] font-bold uppercase leading-none tracking-[0.06em] text-slate-50">
              {card.position}
            </span>
          </div>
          <div className="flex min-w-0 flex-col items-end gap-1">
            <TribePill code={card.tribe} name={card.tribeName} size="xs" />
            {card.inForm ? (
              <span className="whitespace-nowrap text-[9px] font-bold uppercase leading-none text-amber-200">
                ★ In-Form
              </span>
            ) : (
              <span
                className={cn(
                  "whitespace-nowrap text-[9px] font-semibold uppercase leading-none tracking-[0.04em]",
                  highTier ? "text-amber-200/85" : "text-faint",
                )}
              >
                T{card.tier} · {card.nationality.slice(0, 3).toUpperCase()}
              </span>
            )}
          </div>
        </div>
      </div>

      <div className="relative mt-1 flex min-h-0 flex-1 flex-col items-center justify-center gap-0.5">
        <p className="w-full text-center text-[14px] font-bold leading-[1.1] tracking-[-0.01em] text-slate-50 xl:text-[15px]">
          {card.traitTag}
        </p>
        <p className="w-full whitespace-nowrap text-center text-[11px] font-medium leading-tight text-slate-400 xl:text-[12px]">
          {card.inForm ? "★ " : ""}
          {card.name}
        </p>
      </div>

      <div
        className={cn(
          "relative mt-1 flex h-7 shrink-0 items-center gap-1.5 rounded-lg border font-extrabold uppercase transition-colors",
          hasCopyBadge
            ? "justify-between px-1 text-[10px] tracking-[0.06em]"
            : "justify-center px-1.5 text-[11px] tracking-[0.09em]",
          claimLabel
            ? "border-emerald-300/60 bg-emerald-400/15 text-emerald-50"
            : affordable
              ? "border-emerald-300/55 bg-emerald-400/[0.12] text-emerald-50 shadow-[inset_0_1px_0_rgba(255,255,255,0.1),0_2px_0_rgba(0,0,0,0.35)] group-hover:border-emerald-300/85 group-hover:bg-emerald-400/25"
              : "border-line bg-ink-950/50 text-faint",
        )}
      >
        <span className="inline-flex min-w-0 items-center gap-1.5">
          <CoinIcon className="h-3.5 w-3.5" />
          <span className="whitespace-nowrap">
            {claimLabel ?? (affordable ? "BUY · 3" : "NEED 3g")}
          </span>
        </span>
        {triple ? (
          <span className="shrink-0 whitespace-nowrap rounded-full border border-amber-300/80 bg-amber-300/20 px-1 py-1 text-[8px] font-extrabold uppercase leading-none tracking-[-0.01em] text-amber-100">
            TRIPLE! · 2/3
          </span>
        ) : pair ? (
          <span className="shrink-0 whitespace-nowrap rounded-full border border-cyan-300/70 bg-cyan-400/15 px-1.5 py-1 text-[8px] font-extrabold uppercase leading-none tracking-[0.01em] text-cyan-100">
            PAIR · 1/3
          </span>
        ) : null}
      </div>
    </button>
  );
}

// ---------------------------------------------------------------------------
// Pitch tokens
// ---------------------------------------------------------------------------

function PitchNode({
  slot,
  selected,
  dragTarget,
  busy,
  onSelect,
  onSell,
  onDragStart,
  onDragEnd,
  onDragOver,
  onDrop,
}: {
  slot: RoyaleSlotView_Serialize;
  selected: boolean;
  dragTarget: boolean;
  busy: boolean;
  onSelect: () => void;
  onSell: () => void;
  onDragStart: () => void;
  onDragEnd: () => void;
  onDragOver: () => void;
  onDrop: () => void;
}) {
  const card = slot.card;
  if (!card) {
    return (
      <div
        onClick={onSelect}
        onDragOver={(event) => {
          event.preventDefault();
          onDragOver();
        }}
        onDrop={(event) => {
          event.preventDefault();
          onDrop();
        }}
        className={cn(
          "flex h-8 items-center justify-center rounded-full border border-dashed border-white/25 bg-ink-950/50 px-2 text-[9px] font-bold uppercase text-slate-400",
          selected && "border-cyan-400 ring-2 ring-cyan-400/60",
          dragTarget && "border-emerald-300 ring-2 ring-emerald-300/50",
        )}
      >
        {slot.slotPosition}
      </div>
    );
  }

  const dragProps = {
    draggable: !busy,
    onDragStart: (event: ReactDragEvent) => {
      event.dataTransfer.effectAllowed = "move";
      event.dataTransfer.setData("text/plain", `${slot.index}`);
      onDragStart();
    },
    onDragEnd: () => {
      onDragEnd();
    },
    onDragOver: (event: ReactDragEvent) => {
      event.preventDefault();
      onDragOver();
    },
    onDrop: (event: ReactDragEvent) => {
      event.preventDefault();
      onDrop();
    },
  };

  if (card.isDreg) {
    return (
      <div
        {...dragProps}
        onClick={() => {
          if (!busy) onSelect();
        }}
        title={cardTooltip(card)}
        className={cn(
          "group flex cursor-pointer items-center gap-1.5 rounded-full border border-dashed border-white/20 bg-ink-950/45 px-2.5 py-1.5 opacity-85 shadow-inner backdrop-blur-[1px] transition-all hover:opacity-100",
          selected && "border-cyan-400 opacity-100 ring-2 ring-cyan-400/60",
          dragTarget && "opacity-100 ring-2 ring-emerald-300/65",
        )}
      >
        <span className="text-[12px] font-semibold uppercase leading-none tracking-[0.03em] text-[#CBD5E1]">
          {slot.slotPosition}
        </span>
        <span className="text-[12px] font-semibold leading-none text-slate-400">·</span>
        <span className="text-[12px] font-semibold leading-none tabnum text-[#CBD5E1]">
          {card.overall}
        </span>
      </div>
    );
  }

  const style = tribeStyle(card.tribe);
  const accent = card.inForm ? "#fbbf24" : style.color;
  return (
    <div
      {...dragProps}
      onClick={() => {
        if (!busy) onSelect();
      }}
      title={cardTooltip(
        card,
        card.sellValue > 0
          ? `Sell value: ${card.sellValue} Coin(s) — hover the top-right corner to sell.`
          : undefined,
      )}
      className={cn(
        "group relative flex cursor-pointer flex-col items-center transition-transform duration-150",
        !selected && !dragTarget ? "hover:-translate-y-0.5" : "",
      )}
    >
      <div
        className={cn(
          "relative flex h-9 w-9 items-center justify-center rounded-full border-2 bg-ink-950 shadow-lg transition-shadow",
          card.inForm
            ? "border-amber-200 shadow-[0_0_18px_rgba(251,191,36,0.5)] ring-4 ring-amber-300/35"
            : selected
              ? "border-cyan-400 ring-2 ring-cyan-400/60"
              : "border-white/90",
          selected &&
            card.inForm &&
            "outline outline-2 outline-cyan-400/80 outline-offset-2",
          dragTarget && "ring-4 ring-emerald-300/65",
        )}
        style={{
          backgroundImage: `radial-gradient(circle at 50% 30%, ${withAlpha(
            accent,
            "cc",
          )}, ${withAlpha(accent, "55")})`,
        }}
      >
        <span
          className="pointer-events-none absolute inset-0 rounded-full"
          style={style.pattern}
        />
        <KitShirt
          tribe={card.tribe}
          primary={accent}
          trim={card.inForm ? "#fde68a" : nationalityTrim(card.nationality)}
          className="relative h-6 w-6 drop-shadow-[0_2px_3px_rgba(0,0,0,0.6)]"
        />
        <span className="absolute -bottom-1 -right-1.5 inline-flex h-4 min-w-[18px] items-center justify-center rounded-md border border-white/45 bg-ink-950 px-1 text-[9px] font-black leading-none tabnum text-white shadow">
          {card.overall}
        </span>
      </div>
      <div
        className={cn(
          "mt-0.5 flex max-w-[104px] items-center gap-1 rounded-md border bg-ink-950/95 px-1.5 py-0.5 shadow-lg",
          selected
            ? "border-cyan-400 ring-2 ring-cyan-400/60"
            : card.inForm
              ? "border-amber-300/75"
              : "border-white/20",
        )}
      >
        <span
          className="text-[9px] font-bold uppercase leading-none"
          style={{ color: accent }}
        >
          {slot.slotPosition}
        </span>
        <span
          className={cn(
            "whitespace-nowrap text-[12px] font-bold leading-none",
            card.inForm ? "text-amber-100" : "text-slate-50",
          )}
        >
          {surname(card.name)}
          {card.inForm ? " ★" : ""}
        </span>
      </div>
      {card.sellValue > 0 ? (
        <button
          type="button"
          onClick={(event) => {
            event.stopPropagation();
            onSell();
          }}
          className="absolute -right-2 -top-1 z-10 rounded border border-rose-400/55 bg-ink-950/95 px-1 py-0.5 text-[8px] font-semibold leading-none text-rose-300 opacity-0 shadow-lg transition-opacity group-hover:opacity-100"
          title={`Sell ${card.name} for ${card.sellValue} Coin(s)`}
        >
          +{card.sellValue}
        </button>
      ) : null}
    </div>
  );
}

// ---------------------------------------------------------------------------
// Synergy strip
// ---------------------------------------------------------------------------

function SynergyStrip({
  synergies,
}: {
  synergies: RoyaleSynergyView_Serialize[];
}) {
  return (
    <aside className="flex w-[138px] shrink-0 flex-col justify-center gap-2 rounded-xl border border-line bg-ink-900/50 p-2">
      {synergies.map((synergy) => {
        const style = tribeStyle(synergy.tribe);
        const active = synergy.level > 0;
        const next = synergy.nextThreshold ?? 6;
        const tooltip = [
          `${synergy.name} — ${synergy.count} in Starting XI`,
          synergy.activeBonus
            ? `Active: ${synergy.activeBonus}`
            : "No threshold active yet",
          ...synergy.thresholds.map(
            (threshold) =>
              `${threshold.threshold}: ${threshold.label} — ${threshold.description}`,
          ),
        ].join("\n");
        return (
          <div
            key={synergy.tribe}
            title={tooltip}
            className={cn(
              "flex h-8 items-center gap-2 rounded-lg border px-2.5 transition-colors",
              active
                ? "text-paper"
                : "border-white/10 bg-white/[0.035] text-slate-300",
            )}
            style={
              active
                ? {
                    borderColor: withAlpha(style.color, "77"),
                    backgroundColor: withAlpha(style.color, "16"),
                    boxShadow: `inset 0 0 0 1px ${withAlpha(
                      style.color,
                      "25",
                    )}, 0 0 12px ${withAlpha(style.color, "18")}`,
                  }
                : undefined
            }
          >
            <span
              className="shrink-0"
              style={{ color: active ? style.color : "#94a3b8" }}
            >
              <TribeIcon code={synergy.tribe} size={14} />
            </span>
            <span
              className={cn(
                "whitespace-nowrap text-[12px] font-semibold uppercase leading-none tracking-[0.02em] xl:text-[13px]",
                active ? "" : "text-[#CBD5E1]",
              )}
              style={active ? { color: style.color } : undefined}
            >
              {style.short}
            </span>
            <span
              className={cn(
                "ml-auto whitespace-nowrap text-[12px] font-bold leading-none tabnum",
                active ? "text-white" : "text-slate-300",
              )}
            >
              {synergy.count}/{next}
            </span>
          </div>
        );
      })}
    </aside>
  );
}

// ---------------------------------------------------------------------------
// Bench slot
// ---------------------------------------------------------------------------

function BenchSlot({
  slot,
  selected,
  dragTarget,
  busy,
  onSelect,
  onSell,
  onDragStart,
  onDragEnd,
  onDragOver,
  onDrop,
}: {
  slot: RoyaleSlotView_Serialize;
  selected: boolean;
  dragTarget: boolean;
  busy: boolean;
  onSelect: () => void;
  onSell: () => void;
  onDragStart: () => void;
  onDragEnd: () => void;
  onDragOver: () => void;
  onDrop: () => void;
}) {
  const card = slot.card;
  if (!card) {
    return (
      <div
        onClick={() => {
          if (!busy) onSelect();
        }}
        onDragOver={(event) => {
          event.preventDefault();
          onDragOver();
        }}
        onDrop={(event) => {
          event.preventDefault();
          onDrop();
        }}
        className={cn(
          "flex h-[50px] min-w-0 max-w-[190px] flex-1 cursor-pointer items-center justify-center rounded-lg border border-dashed border-white/15 bg-white/[0.02] text-[10px] font-semibold uppercase tracking-[0.14em] text-slate-300 shadow-[inset_0_1px_0_rgba(255,255,255,0.03)] transition-colors hover:border-white/25 hover:text-white",
          selected &&
            "border-cyan-400 bg-cyan-400/10 text-cyan-100 ring-2 ring-cyan-400/60",
          dragTarget && "border-emerald-300/75 bg-emerald-400/10",
        )}
      >
        Empty
      </div>
    );
  }
  const dreg = card.isDreg;
  const style = tribeStyle(card.tribe);
  const accent = card.inForm ? "#fbbf24" : style.color;
  return (
    <div
      draggable={!busy}
      onDragStart={(event) => {
        event.dataTransfer.effectAllowed = "move";
        event.dataTransfer.setData("text/plain", `${slot.index}`);
        onDragStart();
      }}
      onDragEnd={onDragEnd}
      onDragOver={(event) => {
        event.preventDefault();
        onDragOver();
      }}
      onDrop={(event) => {
        event.preventDefault();
        onDrop();
      }}
      onClick={() => {
        if (!busy) onSelect();
      }}
      title={cardTooltip(
        card,
        card.sellValue > 0 ? `Sell value: ${card.sellValue} Coin(s)` : undefined,
      )}
      className={cn(
        "group relative flex h-[50px] min-w-0 max-w-[190px] flex-1 cursor-pointer items-center gap-2 overflow-hidden rounded-lg border-2 px-2 transition-all",
        dreg
          ? "border-dashed border-slate-500/50 bg-ink-950/35 opacity-60"
          : "bg-ink-900/90 shadow-[0_4px_10px_rgba(0,0,0,0.3)] hover:-translate-y-0.5",
        selected && "border-cyan-400 ring-2 ring-cyan-400/60",
        dragTarget && "border-emerald-300 ring-2 ring-emerald-300/45",
      )}
      style={
        !dreg
          ? {
              borderColor: selected
                ? "#22d3ee"
                : card.inForm
                  ? "#fbbf24"
                  : withAlpha(accent, "aa"),
              backgroundImage: `radial-gradient(110% 90% at 15% 0%, ${withAlpha(
                accent,
                "22",
              )}, transparent 65%)`,
            }
          : undefined
      }
    >
      {!dreg ? (
        <span
          className="absolute inset-y-1.5 left-0 w-[3px] rounded-full"
          style={{ backgroundColor: accent }}
        />
      ) : null}
      <span className="shrink-0 rounded-md border border-white/15 bg-ink-950/70 px-1.5 py-0.5 text-[9px] font-bold uppercase leading-none text-slate-200">
        {card.position}
      </span>
      <span
        className={cn(
          "min-w-0 flex-1 whitespace-nowrap text-[12px] font-bold",
          dreg
            ? "text-slate-500"
            : card.inForm
              ? "text-amber-100"
              : "text-slate-50",
        )}
      >
        {dreg ? "Dreg" : surname(card.name)}
        {card.inForm && !dreg ? " ★" : ""}
      </span>
      <span className="shrink-0 text-[13px] font-black leading-none tabnum text-slate-100">
        {card.overall}
      </span>
      {!dreg && card.sellValue > 0 ? (
        <button
          type="button"
          onClick={(event) => {
            event.stopPropagation();
            onSell();
          }}
          className="absolute right-1 top-1 rounded border border-rose-400/50 bg-ink-950/95 px-1 py-0.5 text-[8px] font-semibold leading-none text-rose-300 opacity-0 transition-opacity group-hover:opacity-100"
          title={`Sell ${card.name} for ${card.sellValue} Coin(s)`}
        >
          +{card.sellValue}
        </button>
      ) : null}
    </div>
  );
}

function DiscoverModal({
  lobby,
  busy,
  onClaim,
}: {
  lobby: RoyaleLobbyView_Serialize;
  busy: boolean;
  onClaim: (choiceIndex: number) => void;
}) {
  const discover = lobby.discover;
  const [selectedIndex, setSelectedIndex] = useState(0);
  useEffect(() => {
    setSelectedIndex(0);
  }, [discover?.id]);
  if (!discover || discover.choices.length === 0) return null;
  const triple = discover.source === "triple_fusion";
  const safeIndex = Math.min(selectedIndex, discover.choices.length - 1);
  const selectedCard = discover.choices[safeIndex];
  const placementLine = describeDiscoverPlacement(lobby, selectedCard);
  const replacing = placementLine.startsWith("Replaces:");
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm">
      <div
        className={cn(
          "w-full max-w-[880px] rounded-xl border bg-ink-925 p-4 shadow-2xl",
          triple ? "border-amber-300/55" : "border-sky-400/45",
        )}
      >
        <div className="flex items-start justify-between gap-3">
          <div className="min-w-0">
            <p
              className={cn(
                "text-[9px] font-bold uppercase tracking-[0.18em]",
                triple ? "text-amber-300" : "text-sky-300",
              )}
            >
              {triple
                ? "Triple Reward · In-Form Discover"
                : "Scout Master · Discover"}
            </p>
            <h2 className="mt-0.5 text-[17px] font-semibold tracking-[-0.01em] text-paper">
              Choose one free Tier {discover.tier} player
            </h2>
            <p
              className={cn(
                "mt-1 flex items-center gap-1.5 whitespace-nowrap text-[12px] font-semibold",
                replacing ? "text-amber-200" : "text-emerald-200",
              )}
              title={placementLine}
            >
              <span
                className={cn(
                  "h-1.5 w-1.5 shrink-0 rounded-full",
                  replacing ? "bg-amber-300" : "bg-emerald-400",
                )}
              />
              {placementLine}
            </p>
          </div>
          <span className="shrink-0 rounded-md border border-line bg-ink-900 px-2 py-1 text-[10px] font-bold text-faint">
            TIER {discover.tier}
          </span>
        </div>
        <div className="mt-3 flex items-stretch justify-center gap-2.5">
          {discover.choices.map((card, index) => {
            const selected = index === safeIndex;
            return (
              <div
                key={`${card.defId}-${index}`}
                className="h-[178px] w-[198px] shrink-0"
              >
                <OfferCard
                  card={card}
                  frozen={false}
                  busy={busy}
                  affordable
                  onClick={() => setSelectedIndex(index)}
                  claimLabel={selected ? "SELECTED" : "SELECT"}
                  tooltipExtra={
                    selected
                      ? "Selected — confirm below to claim."
                      : "Click to select this Discover pick."
                  }
                  className={cn(
                    selected && "ring-2 ring-cyan-400/70",
                  )}
                />
              </div>
            );
          })}
        </div>
        <div className="mt-3 flex items-center justify-between gap-3 border-t border-line-soft pt-3">
          <div className="min-w-0">
            <p className="text-[8px] font-bold uppercase tracking-[0.14em] text-faint">
              Selected reward
            </p>
            <p className="truncate text-[12px] font-semibold text-paper">
              {selectedCard.traitTag} — {selectedCard.name}
            </p>
          </div>
          <button
            type="button"
            disabled={busy}
            onClick={() => onClaim(safeIndex)}
            className="flex h-9 min-w-[190px] shrink-0 items-center justify-center rounded-lg border-2 border-emerald-300/75 bg-emerald-400/20 px-4 text-[11px] font-extrabold uppercase tracking-[0.1em] text-emerald-50 shadow-[0_0_18px_rgba(16,185,129,0.22)] transition-colors hover:bg-emerald-400/30 disabled:opacity-55"
          >
            {busy ? "CLAIMING…" : "CONFIRM CLAIM →"}
          </button>
        </div>
      </div>
    </div>
  );
}

// ---------------------------------------------------------------------------
// Main Transfer Phase screen (strict single viewport)
// ---------------------------------------------------------------------------

export function RoyaleTransferScreen({
  lobby,
  busy,
  error,
  runLobbyAction,
  onStartMatchday,
  onExit,
}: {
  lobby: RoyaleLobbyView_Serialize;
  busy: boolean;
  error: string | null;
  runLobbyAction: (
    action: () => Promise<RoyaleLobbyView_Serialize>,
  ) => Promise<void>;
  onStartMatchday: () => Promise<void>;
  onExit: () => void;
}) {
  const [selected, setSelected] = useState<SlotRef | null>(null);
  const [dragSource, setDragSource] = useState<SlotRef | null>(null);
  const [dragOver, setDragOver] = useState<SlotRef | null>(null);
  const [dragOverShop, setDragOverShop] = useState(false);
  const [visibleNotice, setVisibleNotice] = useState<string | null>(null);

  useEffect(() => {
    if (!lobby.notice) {
      setVisibleNotice(null);
      return;
    }
    setVisibleNotice(lobby.notice);
    const timer = window.setTimeout(() => setVisibleNotice(null), 2600);
    return () => window.clearTimeout(timer);
  }, [lobby.notice]);

  const sameSlot = (a: SlotRef | null, b: SlotRef) =>
    Boolean(a && a.bench === b.bench && a.index === b.index);

  const clearSelection = () => {
    setSelected(null);
    setDragSource(null);
    setDragOver(null);
    setDragOverShop(false);
  };

  const perform = async (action: () => Promise<RoyaleLobbyView_Serialize>) => {
    clearSelection();
    await runLobbyAction(action);
  };

  const handleSlotClick = (slot: SlotRef) => {
    if (busy) return;
    if (selected && sameSlot(selected, slot)) {
      clearSelection();
      return;
    }
    if (selected) {
      const from = selected;
      clearSelection();
      void runLobbyAction(() =>
        commands.moveRoyaleCard({
          fromBench: from.bench,
          fromIndex: from.index,
          toBench: slot.bench,
          toIndex: slot.index,
        }),
      );
      return;
    }
    setSelected(slot);
  };

  const handleDrop = (target: SlotRef) => {
    const source = dragSource;
    setDragSource(null);
    setDragOver(null);
    setSelected(null);
    if (!source || sameSlot(source, target) || busy) return;
    void runLobbyAction(() =>
      commands.moveRoyaleCard({
        fromBench: source.bench,
        fromIndex: source.index,
        toBench: target.bench,
        toIndex: target.index,
      }),
    );
  };

  const handleOfferClick = (offerIndex: number) => {
    if (busy) return;
    const target = selected;
    clearSelection();
    void runLobbyAction(() =>
      commands.buyRoyaleCard({
        offerIndex,
        starterSlot: target && !target.bench ? target.index : null,
        benchSlot: target && target.bench ? target.index : null,
      }),
    );
  };

  const handleHeroPower = () => {
    if (busy) return;
    const selectedCard = selected ? cardAt(lobby, selected) : null;
    const heroId = lobby.human.hero.id;
    const youthEligible =
      selectedCard !== null &&
      !selectedCard.isDreg &&
      (selectedCard.tribe === "wonderkids" || selectedCard.age <= 21);
    const tacticianEligible =
      selectedCard !== null && !selectedCard.isDreg && !selectedCard.inForm;
    const targetCardId =
      (heroId === "youth_guru" && youthEligible) ||
      (heroId === "tactician" && tacticianEligible)
        ? selectedCard!.id
        : null;
    clearSelection();
    void runLobbyAction(() => commands.triggerRoyaleHeroPower(targetCardId));
  };

  const handleSell = (cardId: number) => {
    if (busy) return;
    clearSelection();
    void runLobbyAction(() => commands.sellRoyaleCard(cardId));
  };

  const handleClaimDiscover = (choiceIndex: number) => {
    if (busy) return;
    void runLobbyAction(() => commands.claimRoyaleDiscover(choiceIndex));
  };

  const selectedSlotLabel = useMemo(
    () => (selected ? slotLabel(selected, lobby) : null),
    [selected, lobby],
  );
  const selectedShortLabel = useMemo(() => {
    if (!selected) return null;
    if (selected.bench) return `BENCH ${selected.index + 1}`;
    const match = lobby.starters.find(
      (entry) => entry.index === selected.index,
    );
    return `XI ${match ? match.slotPosition : selected.index + 1}`;
  }, [selected, lobby]);

  const selectedCard = useMemo(
    () => (selected ? cardAt(lobby, selected) : null),
    [selected, lobby],
  );
  const selectedSellable =
    selectedCard && !selectedCard.isDreg && selectedCard.sellValue > 0
      ? selectedCard
      : null;
  const draggedCard = dragSource ? cardAt(lobby, dragSource) : null;
  const draggingSellable =
    draggedCard && !draggedCard.isDreg && draggedCard.sellValue > 0
      ? draggedCard
      : null;
  const benchCount = lobby.bench.filter((slot) => slot.card).length;
  const hero = lobby.human.hero;
  const passiveHero = hero.kind === "passive";
  const heroState = passiveHero
    ? "Passive"
    : lobby.human.heroPowerUsed
      ? "Used"
      : lobby.human.hoarderArmed
        ? "Armed"
        : `${hero.cost}g`;
  const heroDisabled =
    passiveHero ||
    busy ||
    lobby.human.heroPowerUsed ||
    !lobby.human.canTriggerHeroPower;
  const heroTooltip = `${hero.name} — ${hero.description}\n${
    passiveHero
      ? "Passive power (always on)"
      : `Cost: ${hero.cost} Coin(s) · usable once per round`
  }`;

  return (
    <div className="flex h-dvh max-h-dvh w-full flex-col overflow-hidden bg-ink-950 text-paper">
      {(error || visibleNotice) && (
        <div className="pointer-events-none fixed left-1/2 top-[58px] z-40 flex -translate-x-1/2 flex-col items-center">
          <div
            className={cn(
              "max-w-[640px] rounded-lg border px-3 py-1.5 text-center text-[12px] font-medium shadow-xl",
              error
                ? "border-rose-400/50 bg-rose-950/95 text-rose-100"
                : "border-emerald-400/35 bg-ink-900/95 text-emerald-100/90",
            )}
          >
            {error ?? visibleNotice}
          </div>
        </div>
      )}

      {/* 1. Top bar (~52px) */}
      <header className="flex h-[52px] shrink-0 items-center gap-2.5 border-b border-line bg-ink-900/95 px-3">
        <div className="flex shrink-0 items-center gap-2">
          <span
            className="flex h-8 items-center rounded-lg border border-line bg-ink-950/60 px-2.5 text-[13px] font-semibold tabnum text-slate-200"
            title={`Round ${lobby.round} — last manager standing wins`}
          >
            Round {lobby.round}
          </span>
          <span
            className="flex h-8 items-center gap-1.5 rounded-lg border border-amber-300/55 bg-amber-300/10 px-2.5 text-[13px] font-semibold text-amber-50"
            title="Coins — Buy 3 · Sell 1 · Refresh 1 · Freeze 0 · Bank cap 10"
          >
            <span className="text-[9px] font-bold uppercase tracking-[0.08em] text-amber-200/75">
              Coins
            </span>
            <span className="text-[14px] font-bold tabnum">
              {lobby.human.coins}/{lobby.human.coinCap}
            </span>
          </span>
          <span
            className="flex h-8 items-center gap-1.5 rounded-lg border border-emerald-400/45 bg-emerald-400/10 px-2.5 text-[13px] font-semibold text-emerald-50"
            title={`Health ${lobby.human.hp}/${lobby.human.maxHp} · ${lobby.human.wins}W-${lobby.human.draws}D-${lobby.human.losses}L`}
          >
            <HeartIcon className="h-3.5 w-3.5 text-emerald-300" />
            <span className="text-[14px] font-bold tabnum">
              {Math.max(0, lobby.human.hp)}
            </span>
            <span className="text-[10px] font-medium text-emerald-200/60">
              /{lobby.human.maxHp}
            </span>
          </span>
        </div>

        <StandingsPills lobby={lobby} />

        <button
          type="button"
          onClick={() => {
            void commands.abandonRoyaleLobby().catch(() => undefined);
            onExit();
          }}
          className="h-8 shrink-0 rounded-lg border border-line bg-ink-900 px-3 text-[11px] font-semibold uppercase tracking-[0.08em] text-faint transition-colors hover:border-rose-400/40 hover:text-rose-300"
        >
          Exit
        </button>
      </header>

      {/* 2. Upper zone — collectible shop row + integrated controls */}
      <section
        className="relative flex h-[clamp(168px,20vh,184px)] shrink-0 gap-2 border-b border-line px-3 py-2"
        onDragOver={(event) => {
          if (!draggingSellable) return;
          event.preventDefault();
          event.dataTransfer.dropEffect = "move";
          setDragOverShop(true);
        }}
        onDragLeave={(event) => {
          const next = event.relatedTarget as Node | null;
          if (!next || !event.currentTarget.contains(next)) {
            setDragOverShop(false);
          }
        }}
        onDrop={(event) => {
          if (!draggingSellable) return;
          event.preventDefault();
          const cardId = draggingSellable.id;
          setDragOverShop(false);
          setDragSource(null);
          setDragOver(null);
          handleSell(cardId);
        }}
      >
        <div className="flex min-h-0 min-w-0 flex-1 items-stretch justify-center gap-2 overflow-hidden">
          {lobby.shop.length === 0 ? (
            <div className="flex flex-1 items-center justify-center rounded-lg border border-dashed border-line text-[11px] text-faint">
              No offers — refresh
            </div>
          ) : (
            lobby.shop.map((offer) => (
              <div
                key={`${offer.offerIndex}-${offer.card.defId}`}
                className="flex h-full min-w-0 max-w-[242px] flex-1 items-stretch"
              >
                <OfferCard
                  card={offer.card}
                  frozen={lobby.shopFrozen}
                  busy={busy}
                  affordable={lobby.human.coins >= 3}
                  tooltipExtra={
                    selectedSlotLabel
                      ? `Click to buy into selected ${selectedSlotLabel}.`
                      : "Click to buy (auto-places into the best slot)."
                  }
                  onClick={() => handleOfferClick(offer.offerIndex)}
                />
              </div>
            ))
          )}
        </div>

        <div className="flex w-[172px] shrink-0 flex-col gap-1.5">
          {lobby.human.scoutTier >= 6 ? (
            <button
              type="button"
              disabled
              title="Scout Network is at maximum Tier 6."
              className="flex min-h-0 flex-1 items-center justify-center gap-1.5 rounded-lg border-2 border-emerald-300/40 bg-emerald-400/[0.08] px-2 text-[12px] font-bold uppercase tracking-[0.03em] text-emerald-200/85 xl:text-[13px]"
            >
              SCOUT MAX
            </button>
          ) : (
            <button
              type="button"
              disabled={busy || !lobby.human.canUpgrade}
              onClick={() => void perform(() => commands.upgradeRoyaleScout())}
              title={`Upgrade Scouting Network to Tier ${
                lobby.human.scoutTier + 1
              } for ${lobby.human.upgradeCost} Coin(s). Cost decays by 1 each round (min 0) and resets on upgrade.`}
              className={cn(
                "flex min-h-0 flex-1 items-center justify-center gap-1.5 rounded-lg border-2 px-1.5 text-[12px] font-bold uppercase tracking-[0.01em] transition-colors xl:text-[13px]",
                lobby.human.canUpgrade && !busy
                  ? "border-amber-300/75 bg-amber-400/20 text-amber-50 shadow-[0_0_18px_rgba(251,191,36,0.2)] hover:bg-amber-400/30"
                  : "cursor-not-allowed border-line bg-ink-900 text-faint",
              )}
            >
              <ArrowUpIcon className="h-3.5 w-3.5 shrink-0" />
              <span className="whitespace-nowrap">
                UPGRADE T{lobby.human.scoutTier + 1} ·{" "}
                {lobby.human.upgradeCost === 0
                  ? "FREE"
                  : `${lobby.human.upgradeCost}G`}
              </span>
            </button>
          )}
          <button
            type="button"
            disabled={busy || !lobby.canRefresh}
            onClick={() => void perform(() => commands.refreshRoyaleShop())}
            title={`Refresh transfer window for ${lobby.refreshCost} Coin(s).`}
            className={cn(
              "flex min-h-0 flex-1 items-center justify-center gap-1.5 rounded-lg border-2 px-1.5 text-[12px] font-bold uppercase tracking-[0.02em] transition-colors xl:text-[13px]",
              lobby.canRefresh && !busy
                ? "border-slate-300/35 bg-ink-800 text-slate-100 hover:border-slate-200/55 hover:bg-ink-700"
                : "cursor-not-allowed border-line bg-ink-900 text-faint",
            )}
          >
            <RefreshIcon className="h-3.5 w-3.5 shrink-0" />
            <span className="whitespace-nowrap">
              REFRESH ·{" "}
              {lobby.refreshCost === 0 ? "FREE" : `${lobby.refreshCost}G`}
            </span>
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => void perform(() => commands.toggleRoyaleFreeze())}
            title="Freeze unbought shop offers so they persist into next round (free)."
            className={cn(
              "flex min-h-0 flex-1 items-center justify-center gap-1.5 rounded-lg border-2 px-1.5 text-[12px] font-bold uppercase tracking-[0.03em] transition-colors xl:text-[13px]",
              lobby.shopFrozen
                ? "border-cyan-300/80 bg-cyan-400/15 text-cyan-50 shadow-[0_0_16px_rgba(34,211,238,0.22)] hover:bg-cyan-400/25"
                : "border-line bg-ink-850 text-muted hover:border-cyan-300/45 hover:text-cyan-100",
            )}
          >
            <SnowflakeIcon className="h-3.5 w-3.5 shrink-0" />
            <span className="whitespace-nowrap">
              {lobby.shopFrozen ? "UNFREEZE" : "FREEZE"}
            </span>
          </button>
        </div>
        {draggingSellable ? (
          <div
            className={cn(
              "pointer-events-none absolute inset-1 z-30 flex items-center justify-center rounded-lg border-2 border-dashed transition-colors",
              dragOverShop
                ? "border-amber-300/90 bg-amber-300/[0.08]"
                : "border-amber-300/45 bg-ink-950/35",
            )}
          >
            <span className="rounded-full border border-amber-300/75 bg-ink-950/90 px-4 py-1.5 text-[12px] font-bold uppercase tracking-[0.08em] text-amber-100 shadow-xl">
              Drop to Sell · +{draggingSellable.sellValue} Coin
              {draggingSellable.sellValue === 1 ? "" : "s"}
            </span>
          </div>
        ) : null}
      </section>

      {/* 3. Center zone — floodlit pitch + legible tribe pills */}
      <main className="flex min-h-0 flex-1 gap-2 overflow-hidden px-3 py-2">
        <section className="flex min-h-0 min-w-0 flex-1 flex-col rounded-xl border border-line bg-ink-900/45 p-2">
          <div className="flex h-7 shrink-0 items-center justify-between gap-2">
            <div className="inline-flex items-center gap-0.5 rounded-full border border-white/15 bg-ink-950/85 p-0.5 shadow-[0_2px_8px_rgba(0,0,0,0.35)]">
              {lobby.formations.map((formation) => (
                <button
                  key={formation}
                  type="button"
                  disabled={busy || formation === lobby.human.formation}
                  onClick={() =>
                    void perform(() =>
                      commands.setRoyaleFormation(formation),
                    )
                  }
                  className={cn(
                    "h-6 rounded-full px-2.5 text-[10px] font-bold tabnum transition-colors disabled:cursor-default xl:text-[11px]",
                    formation === lobby.human.formation
                      ? "bg-emerald-400/20 text-emerald-100 shadow-[inset_0_0_0_1px_rgba(110,231,183,0.4)]"
                      : "text-slate-300 hover:bg-white/[0.08] hover:text-white",
                  )}
                >
                  {formation}
                </button>
              ))}
            </div>
            {selected && selectedShortLabel ? (
              <button
                type="button"
                onClick={clearSelection}
                title="Clear selected target"
                className="flex h-6 items-center gap-1 rounded-full border border-cyan-400/60 bg-cyan-400/10 px-2.5 text-[9px] font-bold uppercase tracking-[0.06em] text-cyan-100 hover:bg-cyan-400/20"
              >
                TARGET {selectedShortLabel} ✕
              </button>
            ) : null}
          </div>

          <div className="royale-pitch relative mt-1 min-h-0 flex-1 overflow-hidden rounded-lg border border-emerald-200/25 shadow-[inset_0_0_40px_rgba(0,0,0,0.25)]">
            <div className="pointer-events-none absolute inset-0">
              <div className="absolute left-1/2 top-0 h-full w-px -translate-x-1/2 bg-white/20" />
              <div className="absolute left-1/2 top-1/2 h-[84px] w-[84px] -translate-x-1/2 -translate-y-1/2 rounded-full border border-white/20" />
              <div className="absolute left-1/2 top-1/2 h-1.5 w-1.5 -translate-x-1/2 -translate-y-1/2 rounded-full bg-white/35" />
              <div className="absolute inset-x-[18%] bottom-0 h-[14%] border-x border-t border-white/20">
                <span className="absolute left-1/2 top-[58%] h-1 w-1 -translate-x-1/2 rounded-full bg-white/30" />
              </div>
              <div className="absolute inset-x-[18%] top-0 h-[14%] border-x border-b border-white/20">
                <span className="absolute bottom-[58%] left-1/2 h-1 w-1 -translate-x-1/2 rounded-full bg-white/30" />
              </div>
              <div className="absolute inset-x-0 bottom-0 h-[38%] bg-gradient-to-t from-black/20 to-transparent" />
            </div>
            {lobby.starters.map((slot) => {
              const point = pitchPosition(lobby.human.formation, slot.index);
              const ref: SlotRef = { bench: false, index: slot.index };
              return (
                <div
                  key={slot.index}
                  className="absolute -translate-x-1/2"
                  style={{ left: `${point.left}%`, bottom: `${point.bottom}%` }}
                >
                  <PitchNode
                    slot={slot}
                    selected={sameSlot(selected, ref)}
                    dragTarget={
                      sameSlot(dragOver, ref) && !sameSlot(selected, ref)
                    }
                    busy={busy}
                    onSelect={() => handleSlotClick(ref)}
                    onSell={() => slot.card && handleSell(slot.card.id)}
                    onDragStart={() => {
                      setDragOverShop(false);
                      setDragSource(ref);
                    }}
                    onDragEnd={() => {
                      setDragSource(null);
                      setDragOver(null);
                      setDragOverShop(false);
                    }}
                    onDragOver={() => setDragOver(ref)}
                    onDrop={() => {
                      setDragOver(null);
                      handleDrop(ref);
                    }}
                  />
                </div>
              );
            })}
          </div>
        </section>

        <SynergyStrip synergies={lobby.synergies} />
      </main>

      {/* 4. Bottom dock (~84px) */}
      <footer className="flex h-[84px] shrink-0 items-center justify-between gap-4 border-t border-line bg-ink-925/95 px-3">
        <div className="flex min-w-0 max-w-[640px] flex-1 items-center gap-2.5">
          <p className="w-[74px] shrink-0 text-[9px] font-bold uppercase leading-tight tracking-[0.1em] text-faint">
            Bench{" "}
            <span className="whitespace-nowrap text-slate-200">
              ({benchCount}/3)
            </span>
          </p>
          <div className="flex min-w-0 flex-1 gap-2">
            {lobby.bench.map((slot) => {
              const ref: SlotRef = { bench: true, index: slot.index };
              return (
                <BenchSlot
                  key={slot.index}
                  slot={slot}
                  selected={sameSlot(selected, ref)}
                  dragTarget={
                    sameSlot(dragOver, ref) && !sameSlot(selected, ref)
                  }
                  busy={busy}
                  onSelect={() => handleSlotClick(ref)}
                  onSell={() => slot.card && handleSell(slot.card.id)}
                  onDragStart={() => {
                    setDragOverShop(false);
                    setDragSource(ref);
                  }}
                  onDragEnd={() => {
                    setDragSource(null);
                    setDragOver(null);
                    setDragOverShop(false);
                  }}
                  onDragOver={() => setDragOver(ref)}
                  onDrop={() => {
                    setDragOver(null);
                    handleDrop(ref);
                  }}
                />
              );
            })}
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-2.5">
          {selectedSellable ? (
            <button
              type="button"
              disabled={busy}
              onClick={() => handleSell(selectedSellable.id)}
              title={`Sell ${selectedSellable.name} back to the shared pool for ${selectedSellable.sellValue} Coin(s). A starter slot auto-fills with an Academy Dreg.`}
              className="flex h-[56px] shrink-0 items-center gap-2 rounded-xl border-2 border-amber-300/80 bg-amber-300/15 px-3.5 text-[12px] font-extrabold uppercase tracking-[0.08em] text-amber-50 shadow-[0_0_18px_rgba(251,191,36,0.2)] transition-colors hover:bg-amber-300/25 disabled:opacity-55"
            >
              <CoinIcon className="h-4 w-4 shrink-0" />
              <span className="whitespace-nowrap">
                SELL · +{selectedSellable.sellValue}G
              </span>
            </button>
          ) : null}
          <button
            type="button"
            disabled={heroDisabled}
            onClick={handleHeroPower}
            title={heroTooltip}
            className={cn(
              "flex h-[56px] w-[248px] shrink-0 items-center gap-2.5 rounded-xl border-2 px-3 text-left transition-colors xl:w-[264px]",
              passiveHero
                ? "cursor-default border-sky-400/35 bg-sky-400/[0.07] text-sky-50"
                : heroDisabled
                  ? "cursor-not-allowed border-line bg-ink-900/65 text-faint"
                  : "border-amber-300/60 bg-amber-300/10 text-amber-50 shadow-[0_0_16px_rgba(251,191,36,0.14)] hover:bg-amber-300/20",
            )}
          >
            <span
              className={cn(
                "flex h-8 w-8 shrink-0 items-center justify-center rounded-full border",
                passiveHero
                  ? "border-sky-300/50 bg-sky-400/15 text-sky-200"
                  : heroDisabled
                    ? "border-line bg-ink-950/60 text-faint"
                    : "border-amber-300/60 bg-amber-300/15 text-amber-200",
              )}
            >
              <BoltIcon className="h-4 w-4" />
            </span>
            <span className="min-w-0 flex-1">
              <span className="block text-[8px] font-bold uppercase leading-none tracking-[0.14em] text-faint">
                Hero Power
              </span>
              <span className="mt-1 block whitespace-nowrap text-[12px] font-semibold leading-none xl:text-[13px]">
                {hero.name}
                <span className="font-medium opacity-75"> · {heroState}</span>
              </span>
            </span>
            {!passiveHero ? (
              <span className="shrink-0 rounded-md border border-current/30 px-1.5 py-1 text-[10px] font-bold leading-none tabnum">
                {hero.cost}g
              </span>
            ) : null}
          </button>

          <button
            type="button"
            disabled={busy || !lobby.canStartMatchday}
            onClick={() => {
              clearSelection();
              void onStartMatchday();
            }}
            title="Start the matchday clash — simulate every pairing and play the highlight reel"
            className={cn(
              "flex h-[58px] w-[236px] shrink-0 items-center justify-center rounded-xl border-2 text-[15px] font-black uppercase tracking-[0.12em] transition-all duration-150 xl:w-[256px]",
              lobby.canStartMatchday && !busy
                ? "border-emerald-300/90 bg-emerald-400/25 text-emerald-50 shadow-[0_0_30px_rgba(16,185,129,0.4),inset_0_1px_0_rgba(255,255,255,0.14)] hover:-translate-y-0.5 hover:bg-emerald-400/35 hover:shadow-[0_0_38px_rgba(16,185,129,0.55)] active:translate-y-0"
                : "cursor-not-allowed border-line bg-ink-850 text-faint",
            )}
          >
            {busy ? "RESOLVING…" : "PLAY MATCH →"}
          </button>
        </div>
      </footer>

      {lobby.discover ? (
        <DiscoverModal
          lobby={lobby}
          busy={busy}
          onClaim={handleClaimDiscover}
        />
      ) : null}
    </div>
  );
}
