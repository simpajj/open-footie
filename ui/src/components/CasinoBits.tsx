import type { ReactNode } from "react";

import type { CasinoPerkBadge, CasinoPlayer } from "../lib/models";
import { cn } from "../lib/format";

export const RARITY_CLASS: Record<string, string> = {
  common: "casino-rarity-common",
  rare: "casino-rarity-rare",
  epic: "casino-rarity-epic",
  evolved: "casino-rarity-evolved",
};

export const RARITY_TEXT: Record<string, string> = {
  common: "text-slate-200",
  rare: "text-sky-300",
  epic: "text-fuchsia-300",
  evolved: "text-amber-300",
};

export function CasinoHearts({
  hearts,
  max = 3,
  className,
}: {
  hearts: number;
  max?: number;
  className?: string;
}) {
  return (
    <span
      className={cn("inline-flex items-center gap-0.5 text-[18px] leading-none", className)}
      title={`${hearts} / ${max} Hearts`}
      aria-label={`${hearts} of ${max} hearts`}
    >
      {Array.from({ length: max }, (_, index) => (
        <span
          key={index}
          className={cn(
            index < hearts
              ? "text-rose-400 drop-shadow-[0_0_6px_rgba(251,113,133,0.8)]"
              : "text-ink-700",
          )}
        >
          {index < hearts ? "♥" : "♡"}
        </span>
      ))}
    </span>
  );
}

export function CasinoChipAmount({
  value,
  delta,
  className,
}: {
  value: number;
  delta?: number;
  className?: string;
}) {
  return (
    <span className={cn("inline-flex items-baseline gap-1.5 tabnum", className)}>
      <span className="text-amber-300">🪙</span>
      <span className="font-semibold text-amber-200">{value.toLocaleString()}</span>
      {delta && delta !== 0 ? (
        <span
          className={cn(
            "text-[12px] font-semibold",
            delta > 0 ? "text-emerald-300" : "text-rose-300",
          )}
        >
          {delta > 0 ? "+" : ""}
          {delta.toLocaleString()}
        </span>
      ) : null}
    </span>
  );
}

export function PerkBadge({
  badge,
  active = false,
  compact = false,
  mini = false,
  className,
  nativeTitle = true,
}: {
  badge: CasinoPerkBadge;
  active?: boolean;
  compact?: boolean;
  mini?: boolean;
  className?: string;
  nativeTitle?: boolean;
}) {
  const rarityClass = RARITY_CLASS[badge.rarity] ?? RARITY_CLASS.common;
  return (
    <span
      title={
        nativeTitle
          ? `${badge.name} Lv ${badge.level}/${badge.maxLevel} — ${badge.levelSummary}`
          : undefined
      }
      aria-label={`${badge.name} Lv ${badge.level}/${badge.maxLevel} — ${badge.description}`}
      className={cn(
        "arcade-perk-badge relative inline-flex shrink-0 items-center rounded-md border transition-transform",
        mini ? "gap-1 px-1.5 py-0.5" : "gap-1.5 px-2 py-1",
        rarityClass,
        active && "arcade-perk-proc z-20",
        mini ? "text-[10px]" : compact ? "text-[12px]" : "text-[13px]",
        className,
      )}
    >
      <span className={mini ? "text-[12px] leading-none" : "text-[14px] leading-none"}>
        {badge.icon}
      </span>
      <span
        className={cn(
          "truncate font-bold text-paper",
          mini ? "max-w-[92px]" : "max-w-[126px]",
        )}
      >
        {badge.name}
      </span>
      <span
        className={cn(
          "arcade-display rounded bg-black/60 px-1 font-black tabnum text-[#FFD60A]",
          mini ? "text-[9px]" : "text-[10px]",
        )}
      >
        Lv {badge.level}/{badge.maxLevel}
      </span>
    </span>
  );
}

export function PositionChip({ group, position }: { group: string; position: string }) {
  const tone =
    group === "GK"
      ? "border-amber-400/35 bg-amber-400/10 text-amber-200"
      : group === "DEF"
        ? "border-sky-400/35 bg-sky-400/10 text-sky-200"
        : group === "MID"
          ? "border-emerald-400/35 bg-emerald-400/10 text-emerald-200"
          : "border-orange-400/35 bg-orange-400/10 text-orange-200";
  return (
    <span
      className={cn(
        "inline-flex h-[19px] min-w-[32px] items-center justify-center rounded border-2 px-1 text-[11px] font-black",
        tone,
      )}
      title={position}
    >
      {group}
    </span>
  );
}

export function CasinoPlayerRow({
  player,
  selected = false,
  onClick,
  right,
  className,
}: {
  player: CasinoPlayer;
  selected?: boolean;
  onClick?: () => void;
  right?: ReactNode;
  className?: string;
}) {
  const stamina = player.stamina ?? 0;
  const maxStamina = player.maxStamina ?? 100;
  const pct = Math.max(0, Math.min(100, (stamina / Math.max(1, maxStamina)) * 100));
  const Wrapper = onClick ? "button" : "div";
  return (
    <Wrapper
      type={onClick ? "button" : undefined}
      onClick={onClick}
      className={cn(
        "arcade-player-row flex w-full items-center gap-2 rounded-md border px-2 py-1.5 text-left text-[13px] transition-colors",
        selected
          ? "arcade-player-row-selected border-amber-400/70 bg-amber-400/15 text-amber-100"
          : "border-line bg-ink-900/60 text-paper hover:border-line hover:bg-ink-850",
        onClick && "cursor-pointer",
        className,
      )}
    >
      <PositionChip group={player.positionGroup} position={player.position} />
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-1.5">
          <span className="truncate font-semibold">{player.name}</span>
          {player.isU21 ? (
            <span className="rounded border border-emerald-400/35 px-1 text-[9px] font-semibold text-emerald-300">
              U21
            </span>
          ) : null}
          {player.mutationLabel ? (
            <span className="truncate rounded border border-fuchsia-400/35 bg-fuchsia-400/10 px-1 text-[9px] font-semibold text-fuchsia-200">
              {player.mutationLabel}
            </span>
          ) : null}
        </span>
        <span className="mt-0.5 flex items-center gap-2 text-[13px] text-faint">
          <span>Ovr {player.overall}</span>
          <span>Age {player.age}</span>
          <span className="inline-flex flex-1 items-center gap-1">
            <span className="h-1.5 w-16 overflow-hidden rounded-full bg-ink-800">
              <span
                className={cn(
                  "block h-full rounded-full",
                  pct >= 70 ? "bg-emerald-400" : pct >= 40 ? "bg-amber-400" : "bg-rose-500",
                )}
                style={{ width: `${pct}%` }}
              />
            </span>
            <span className="tabnum">{Math.round(stamina)}%</span>
          </span>
        </span>
      </span>
      {right}
    </Wrapper>
  );
}
