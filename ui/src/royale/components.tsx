import type { DragEvent as ReactDragEvent, ReactNode } from "react";

import type {
  RoyaleCardView_Serialize,
  RoyaleHeroView,
  RoyaleSlotView_Serialize,
  RoyaleThresholdView,
} from "../bindings";
import { cn } from "../lib/format";
import { tribeStyle, withAlpha } from "./constants";

const TIER_STYLES: Record<number, string> = {
  1: "border-slate-500/50 bg-slate-500/15 text-slate-200",
  2: "border-sky-400/50 bg-sky-400/10 text-sky-200",
  3: "border-emerald-400/50 bg-emerald-400/10 text-emerald-200",
  4: "border-amber-400/50 bg-amber-400/10 text-amber-200",
  5: "border-orange-400/55 bg-orange-400/10 text-orange-200",
  6: "border-rose-400/55 bg-rose-400/10 text-rose-200",
};

export function TribePill({
  code,
  name,
  size = "sm",
}: {
  code: string | null | undefined;
  name?: string | null;
  size?: "xs" | "sm";
}) {
  const style = tribeStyle(code);
  const label = size === "xs" ? style.short : (name ?? style.label);
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 rounded border font-semibold uppercase tracking-[0.06em]",
        size === "xs" ? "px-1.5 py-0.5 text-[10px]" : "px-1.5 py-0.5 text-[10px]",
      )}
      style={{
        color: style.color,
        borderColor: withAlpha(style.color, "55"),
        backgroundColor: withAlpha(style.color, "14"),
      }}
      title={name ?? style.label}
    >
      <span
        className="h-1.5 w-1.5 rounded-full"
        style={{ backgroundColor: style.color }}
      />
      {label}
    </span>
  );
}

export function TierBadge({ tier, inForm }: { tier: number; inForm?: boolean }) {
  if (inForm) {
    return (
      <span className="inline-flex items-center gap-1 rounded border border-amber-300/70 bg-amber-300/20 px-1.5 py-0.5 text-[10px] font-bold uppercase tracking-[0.08em] text-amber-100 shadow-[0_0_14px_rgba(251,191,36,0.35)]">
        ★ In-Form
      </span>
    );
  }
  return (
    <span
      className={cn(
        "inline-flex items-center rounded border px-1.5 py-0.5 text-[10px] font-bold uppercase tracking-[0.06em]",
        TIER_STYLES[tier] ?? TIER_STYLES[1],
      )}
    >
      T{tier}
    </span>
  );
}

export function HpBar({
  hp,
  maxHp,
  className,
}: {
  hp: number;
  maxHp: number;
  className?: string;
}) {
  const pct = Math.max(0, Math.min(100, (hp / Math.max(1, maxHp)) * 100));
  const tone =
    pct > 60 ? "bg-emerald-400" : pct > 30 ? "bg-amber-400" : "bg-rose-500";
  return (
    <div className={cn("h-1.5 overflow-hidden rounded-full bg-ink-800", className)}>
      <div
        className={cn("h-full rounded-full transition-[width] duration-300", tone)}
        style={{ width: `${pct}%` }}
      />
    </div>
  );
}

function KeyAttributeStrip({ card }: { card: RoyaleCardView_Serialize }) {
  return (
    <div className="grid grid-cols-4 gap-1">
      {card.keyAttributes.map((attribute) => (
        <div
          key={attribute.label}
          className="rounded border border-line-soft bg-ink-950/55 px-1.5 py-1 text-center"
        >
          <p className="truncate text-[9px] uppercase tracking-[0.05em] text-faint">
            {attribute.label}
          </p>
          <p
            className={cn(
              "mt-0.5 text-[13px] font-semibold tabnum leading-none",
              attribute.value >= 17
                ? "text-emerald-300"
                : attribute.value >= 14
                  ? "text-amber-300"
                  : attribute.value >= 10
                    ? "text-paper"
                    : "text-muted",
            )}
          >
            {attribute.value}
          </p>
        </div>
      ))}
    </div>
  );
}

export function ShopCard({
  card,
  selectedSlotLabel,
  glow,
  disabled,
  onClick,
  footer,
  headerRight,
}: {
  card: RoyaleCardView_Serialize;
  selectedSlotLabel?: string | null;
  glow?: boolean;
  disabled?: boolean;
  onClick?: () => void;
  footer?: ReactNode;
  headerRight?: ReactNode;
}) {
  const style = tribeStyle(card.tribe);
  const triple = card.tripleProgress >= 2 && !card.inForm;
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      className={cn(
        "group relative flex w-full flex-col gap-2 overflow-hidden rounded-lg border bg-ink-900/90 p-2.5 text-left transition-all",
        "hover:-translate-y-0.5 hover:border-line disabled:cursor-not-allowed disabled:opacity-55 disabled:hover:translate-y-0",
        triple || glow
          ? "border-amber-300/75 shadow-[0_0_22px_rgba(251,191,36,0.28)]"
          : "border-line",
      )}
      style={{
        boxShadow:
          triple || glow
            ? "0 0 24px rgba(251,191,36,0.26), inset 0 0 0 1px rgba(251,191,36,0.28)"
            : undefined,
      }}
    >
      <span
        className="pointer-events-none absolute inset-x-0 top-0 h-[2px] opacity-75"
        style={{
          background: `linear-gradient(90deg, transparent, ${style.color}, transparent)`,
        }}
      />
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="flex items-center gap-1.5">
            <TierBadge tier={card.tier} inForm={card.inForm} />
            {card.growthLevel > 0 ? (
              <span className="rounded border border-violet-400/45 bg-violet-400/10 px-1 py-0.5 text-[9px] font-semibold text-violet-200">
                +{card.growthLevel} growth
              </span>
            ) : null}
          </div>
          <p className="mt-1.5 flex items-center gap-1 truncate text-[14px] font-semibold leading-tight text-paper">
            {card.name}
            {card.inForm ? (
              <span className="text-amber-300">★</span>
            ) : null}
          </p>
          <p className="mt-0.5 truncate text-[11px] text-muted">
            <span className="font-semibold text-slate-200">{card.position}</span>{" "}
            · {card.positionLabel}
            {card.secondaryPositions.length > 0
              ? ` · ${card.secondaryPositions.join("/")}`
              : ""}
          </p>
        </div>
        <div className="flex shrink-0 flex-col items-end gap-1">
          {headerRight}
          <span className="flex h-9 w-9 items-center justify-center rounded-md border border-line bg-ink-950/70 text-[16px] font-bold tabnum text-paper">
            {card.overall}
          </span>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-1.5">
        <TribePill code={card.tribe} name={card.tribeName} size="xs" />
        <span className="rounded border border-line bg-ink-950/50 px-1.5 py-0.5 text-[9px] uppercase tracking-[0.06em] text-faint">
          {card.nationality} · {card.age}y
        </span>
        {triple ? (
          <span className="royale-triple-pulse ml-auto inline-flex items-center gap-1 rounded border border-amber-300/75 bg-amber-300/20 px-1.5 py-0.5 text-[9px] font-extrabold uppercase tracking-[0.08em] text-amber-100">
            2/3 TRIPLE!
          </span>
        ) : card.tripleProgress === 1 && !card.inForm ? (
          <span className="ml-auto rounded border border-amber-300/35 bg-amber-300/10 px-1.5 py-0.5 text-[9px] font-semibold text-amber-200/80">
            1/3
          </span>
        ) : null}
      </div>

      <KeyAttributeStrip card={card} />

      <div className="rounded-md border border-line-soft bg-ink-950/45 px-2 py-1.5">
        <p className="text-[10px] font-semibold uppercase tracking-[0.08em] text-faint">
          {card.traitTag}
        </p>
        <p className="mt-0.5 text-[11px] leading-snug text-muted">{card.passive}</p>
      </div>

      {selectedSlotLabel ? (
        <p className="text-[10px] font-medium text-amber-200/85">
          Click to place into {selectedSlotLabel}
        </p>
      ) : null}
      {footer}
    </button>
  );
}

export function OwnedSlotCard({
  slot,
  selected,
  isDragTarget,
  showSell,
  onSelect,
  onSell,
  onDragStart,
  onDragOver,
  onDrop,
  compact,
}: {
  slot: RoyaleSlotView_Serialize;
  selected: boolean;
  isDragTarget?: boolean;
  showSell?: boolean;
  onSelect?: () => void;
  onSell?: () => void;
  onDragStart?: () => void;
  onDragOver?: (event: ReactDragEvent) => void;
  onDrop?: (event: ReactDragEvent) => void;
  compact?: boolean;
}) {
  const card = slot.card;
  if (!card) {
    return (
      <div
        onClick={onSelect}
        onDragOver={onDragOver}
        onDrop={onDrop}
        className={cn(
          "flex items-center justify-center rounded-lg border border-dashed border-line bg-ink-950/35 text-center text-[10px] uppercase tracking-[0.08em] text-faint transition-colors",
          compact ? "min-h-[46px] px-2" : "min-h-[64px] px-2",
          selected ? "border-amber-300/70 bg-amber-300/10 text-amber-200" : "",
          isDragTarget ? "border-emerald-300/70 bg-emerald-400/10" : "",
        )}
      >
        {slot.slotLabel}
      </div>
    );
  }
  const style = tribeStyle(card.tribe);
  const isDreg = card.isDreg;
  return (
    <div
      draggable
      onDragStart={(event) => {
        event.dataTransfer.effectAllowed = "move";
        event.dataTransfer.setData("text/plain", `${slot.index}`);
        onDragStart?.();
      }}
      onDragOver={onDragOver}
      onDrop={onDrop}
      onClick={onSelect}
      className={cn(
        "group relative cursor-pointer rounded-lg border bg-ink-900/95 transition-all",
        compact ? "px-2 py-1.5" : "px-2 py-2",
        card.inForm
          ? "border-amber-300/60 shadow-[0_0_14px_rgba(251,191,36,0.16)]"
          : "border-line hover:border-line hover:bg-ink-850",
        selected
          ? "border-amber-300/90 ring-2 ring-amber-300/40"
          : "",
        isDragTarget ? "border-emerald-300/80 bg-emerald-400/10" : "",
        isDreg ? "opacity-75" : "",
      )}
      title={`${card.name} · ${card.position} · Overall ${card.overall}`}
    >
      <span
        className="pointer-events-none absolute inset-y-1 left-0 w-[2px] rounded-full opacity-70"
        style={{ backgroundColor: isDreg ? "#475569" : style.color }}
      />
      <div className="flex items-center gap-1.5 pl-1">
        <span
          className={cn(
            "shrink-0 rounded border px-1 py-0.5 text-[9px] font-bold uppercase",
            "border-line bg-ink-950/70 text-slate-300",
          )}
        >
          {compact ? card.position : slot.slotPosition}
        </span>
        <span
          className={cn(
            "min-w-0 flex-1 truncate text-[11px] font-semibold",
            card.inForm ? "text-amber-100" : "text-paper",
          )}
        >
          {card.name}
          {card.inForm ? " ★" : ""}
        </span>
        <span className="shrink-0 text-[11px] font-bold tabnum text-slate-200">
          {card.overall}
        </span>
      </div>
      {!compact ? (
        <div className="mt-1 flex items-center justify-between gap-1 pl-1">
          <div className="flex min-w-0 items-center gap-1">
            {!isDreg ? (
              <TribePill code={card.tribe} name={card.tribeName} size="xs" />
            ) : (
              <span className="text-[9px] uppercase tracking-[0.05em] text-faint">
                Dreg
              </span>
            )}
            {card.growthLevel > 0 ? (
              <span className="text-[9px] font-semibold text-violet-300">
                +{card.growthLevel}
              </span>
            ) : null}
          </div>
          {showSell && card.sellValue > 0 ? (
            <button
              type="button"
              onClick={(event) => {
                event.stopPropagation();
                onSell?.();
              }}
              className="shrink-0 rounded border border-line bg-ink-950/70 px-1.5 py-0.5 text-[9px] font-semibold text-faint transition-colors hover:border-rose-400/50 hover:text-rose-300"
              title={`Sell ${card.name} for ${card.sellValue} Coin(s)`}
            >
              Sell +{card.sellValue}
            </button>
          ) : null}
        </div>
      ) : null}
      {!compact && !isDreg ? (
        <div className="mt-1 flex items-center gap-1 pl-1 text-[9px] text-faint">
          <span className="truncate">{card.traitTag}</span>
        </div>
      ) : null}
      {compact && showSell && card.sellValue > 0 && !isDreg ? (
        <button
          type="button"
          onClick={(event) => {
            event.stopPropagation();
            onSell?.();
          }}
          className="absolute -top-1.5 right-1 opacity-0 transition-opacity group-hover:opacity-100 rounded border border-rose-400/45 bg-ink-950 px-1 py-0.5 text-[8px] font-semibold text-rose-300 shadow-lg"
          title={`Sell ${card.name} for ${card.sellValue} Coin(s)`}
        >
          Sell +{card.sellValue}
        </button>
      ) : null}
    </div>
  );
}

export function ThresholdRow({
  thresholds,
  compact,
}: {
  thresholds: RoyaleThresholdView[];
  compact?: boolean;
}) {
  return (
    <div className={cn("space-y-1.5", compact ? "text-[10px]" : "text-[11px]")}>
      {thresholds.map((threshold) => (
        <div
          key={threshold.threshold}
          className={cn(
            "flex items-start gap-2 rounded border px-2 py-1.5",
            threshold.active
              ? "border-emerald-400/35 bg-emerald-400/[0.08]"
              : "border-line-soft bg-ink-950/35",
          )}
        >
          <span
            className={cn(
              "mt-[1px] inline-flex h-5 w-5 shrink-0 items-center justify-center rounded-full border text-[10px] font-bold tabnum",
              threshold.active
                ? "border-emerald-300/70 bg-emerald-400/20 text-emerald-100"
                : "border-line bg-ink-800 text-faint",
            )}
          >
            {threshold.threshold}
          </span>
          <div className="min-w-0">
            <p
              className={cn(
                "font-semibold",
                threshold.active ? "text-emerald-100" : "text-muted",
              )}
            >
              {threshold.label}
            </p>
            <p className="mt-0.5 leading-snug text-faint">{threshold.description}</p>
          </div>
        </div>
      ))}
    </div>
  );
}

export function HeroPowerPanel({
  hero,
  coins,
  canTrigger,
  used,
  armed,
  busy,
  onClick,
}: {
  hero: RoyaleHeroView;
  coins: number;
  canTrigger: boolean;
  used: boolean;
  armed?: boolean;
  busy?: boolean;
  onClick?: () => void;
}) {
  const passive = hero.kind === "passive";
  const disabled = passive || !canTrigger || busy || used;
  return (
    <div className="flex h-full flex-col rounded-lg border border-line bg-ink-900/80 p-3">
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <p className="text-[10px] font-semibold uppercase tracking-[0.14em] text-faint">
            Manager Power
          </p>
          <p className="mt-0.5 truncate text-[13px] font-semibold text-paper">
            {hero.name}
          </p>
          <p className="text-[10px] text-faint">{hero.epithet}</p>
        </div>
        <span
          className={cn(
            "shrink-0 rounded border px-1.5 py-0.5 text-[9px] font-bold uppercase tracking-[0.08em]",
            passive
              ? "border-sky-400/40 bg-sky-400/10 text-sky-200"
              : "border-amber-400/45 bg-amber-400/10 text-amber-200",
          )}
        >
          {passive ? "Passive" : `${hero.cost} Coin${hero.cost === 1 ? "" : "s"}`}
        </span>
      </div>
      <p className="mt-2 flex-1 text-[11px] leading-snug text-muted">
        {hero.description}
      </p>
      {armed ? (
        <p className="mt-1.5 text-[10px] font-semibold uppercase tracking-[0.06em] text-amber-200">
          Armed — next sale earns 2 Coins
        </p>
      ) : null}
      {!passive ? (
        <button
          type="button"
          onClick={onClick}
          disabled={disabled}
          className={cn(
            "mt-2.5 h-8 w-full rounded-md border text-[11px] font-semibold uppercase tracking-[0.08em] transition-colors",
            disabled
              ? "cursor-not-allowed border-line bg-ink-850 text-faint"
              : "border-amber-300/60 bg-amber-300/15 text-amber-100 hover:bg-amber-300/25",
          )}
        >
          {used
            ? "Used this round"
            : canTrigger
              ? `Trigger (${hero.cost} Coin${hero.cost === 1 ? "" : "s"})`
              : `Need ${hero.cost} Coin${hero.cost === 1 ? "" : "s"}`}
        </button>
      ) : (
        <div className="mt-2.5 flex h-8 items-center justify-center rounded-md border border-line bg-ink-850 text-[10px] uppercase tracking-[0.08em] text-faint">
          Always active
        </div>
      )}
      <p className="mt-1.5 text-[10px] text-faint">Your bank: {coins} Coins</p>
    </div>
  );
}
