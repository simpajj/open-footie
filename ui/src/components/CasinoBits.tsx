import type { ReactNode } from "react";

import type { CasinoPerkBadge, CasinoPlayer } from "../lib/models";
import { cn } from "../lib/format";
import { chaosGlyph, grimCopy } from "../casino/chaosTheme";

export const RARITY_CLASS: Record<string, string> = {
  common: "casino-rarity-common",
  rare: "casino-rarity-rare",
  epic: "casino-rarity-epic",
  evolved: "casino-rarity-evolved",
};

export const RARITY_TEXT: Record<string, string> = {
  common: "text-[#C9C1B0]",
  rare: "text-[#7C8D99]",
  epic: "text-[#9A63BD]",
  evolved: "text-[#DBA74E]",
};

export function TorchEmblem({
  lit,
  className,
}: {
  lit: boolean;
  className?: string;
}) {
  return (
    <svg
      viewBox="0 0 20 24"
      aria-hidden
      className={cn("chaos-torch-svg", lit ? "chaos-torch-lit" : "chaos-torch-dead", className)}
    >
      {lit ? (
        <path
          className="chaos-torch-flame"
          fill="currentColor"
          d="M10 1.4c2.6 3 4.2 5.2 4.2 7.6 0 2.4-1.9 4.1-4.2 4.1S5.8 11.4 5.8 9c0-2.4 1.6-4.6 4.2-7.6Zm0 3.9c-1 .1-1.6 1.2-1.5 2.3.1 1 .7 1.7 1.5 1.7s1.4-.7 1.5-1.7c.1-1.1-.5-2.2-1.5-2.3Z"
        />
      ) : (
        <path
          className="chaos-iron-crack"
          d="M10 2.6 11.4 6 10 8.2 8.6 6 10 2.6ZM8.7 10.4 10 12.6l1.3-2.2M10 12.6v2.2"
        />
      )}
      <path
        className="chaos-torch-cup"
        d="M4.6 14.2h10.8l-1.4 4.9H6L4.6 14.2Zm2 5.5h6.8l-1 3H7.6l-1-3Z"
      />
    </svg>
  );
}

export function CrownEmblem({
  className,
  large = false,
}: {
  className?: string;
  large?: boolean;
}) {
  return (
    <svg
      viewBox="0 0 16 12"
      aria-hidden
      className={cn(
        "chaos-crown-mark inline-block shrink-0",
        large ? "h-[22px] w-[28px]" : "h-[11px] w-[14px]",
        className,
      )}
    >
      <path
        fill="currentColor"
        d="M1.2 10.4h13.6L13.3 3.7l-3 2.5L8 1.7 5.7 6.2l-3-2.5-1.5 6.7Zm0 .9v1h13.6v-1H1.2Z"
      />
    </svg>
  );
}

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
      className={cn("inline-flex items-center gap-1 leading-none", className)}
      title={`${hearts} / ${max} Torches burning`}
      aria-label={`${hearts} of ${max} torches burning`}
    >
      {Array.from({ length: max }, (_, index) => (
        <TorchEmblem key={index} lit={index < hearts} />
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
    <span
      className={cn("inline-flex items-baseline gap-1.5 tabnum", className)}
      title={`${value.toLocaleString()} Crowns`}
    >
      <CrownEmblem />
      <span className="font-semibold text-[#DBA74E]">{value.toLocaleString()}</span>
      {delta && delta !== 0 ? (
        <span
          className={cn(
            "text-[12px] font-semibold",
            delta > 0 ? "text-[#7C8D99]" : "text-[#C92A35]",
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
  const name = grimCopy(badge.name);
  const description = grimCopy(badge.description);
  const levelSummary = grimCopy(badge.levelSummary);
  return (
    <span
      title={
        nativeTitle
          ? `${name} Lv ${badge.level}/${badge.maxLevel} — ${levelSummary}`
          : undefined
      }
      aria-label={`${name} Lv ${badge.level}/${badge.maxLevel} — ${description}`}
      className={cn(
        "arcade-perk-badge relative inline-flex shrink-0 items-center rounded-md border transition-transform",
        mini ? "gap-1 px-1.5 py-0.5" : "gap-1.5 px-2 py-1",
        rarityClass,
        active && "arcade-perk-proc z-20",
        mini ? "text-[11px]" : compact ? "text-[12px]" : "text-[13px]",
        className,
      )}
    >
      <span className={mini ? "text-[12px] leading-none" : "text-[14px] leading-none"}>
        {chaosGlyph(badge.icon)}
      </span>
      <span
        className={cn(
          "truncate font-bold text-[#E6DFCE]",
          mini ? "max-w-[92px]" : "max-w-[126px]",
        )}
      >
        {name}
      </span>
      <span
        className={cn(
          "rounded bg-black/60 px-1 font-bold tabnum text-[#DBA74E]",
          mini ? "text-[10px]" : "text-[10px]",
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
      ? "border-[#B8873D]/50 bg-[#B8873D]/12 text-[#DBA74E]"
      : group === "DEF"
        ? "border-[#7C8D99]/55 bg-[#7C8D99]/12 text-[#C6D0D5]"
        : group === "MID"
          ? "border-[#4C8074]/60 bg-[#4C8074]/14 text-[#CBDDD6]"
          : "border-[#9E1F28]/65 bg-[#9E1F28]/16 text-[#EAD3CD]";
  return (
    <span
      className={cn(
        "inline-flex h-[19px] min-w-[32px] items-center justify-center rounded border px-1 text-[11px] font-bold",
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
  const mutationLabel = grimCopy(player.mutationLabel);
  const Wrapper = onClick ? "button" : "div";
  return (
    <Wrapper
      type={onClick ? "button" : undefined}
      onClick={onClick}
      className={cn(
        "arcade-player-row flex w-full items-center gap-2 rounded-md border px-2 py-1.5 text-left text-[13px] transition-colors",
        selected
          ? "arcade-player-row-selected border-[#B8873D]/70 bg-[#B8873D]/12 text-[#E6DFCE]"
          : "border-[#2D2930] bg-[#0D0C0F] text-[#E6DFCE] hover:border-[#7C8D99]/45 hover:bg-[#151418]",
        onClick && "cursor-pointer",
        className,
      )}
    >
      <PositionChip group={player.positionGroup} position={player.position} />
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-1.5">
          <span className="truncate font-semibold">{player.name}</span>
          {player.isU21 ? (
            <span className="rounded border border-[#4C8074]/50 px-1 text-[10px] font-semibold text-[#9FB8B0]">
              U21
            </span>
          ) : null}
          {mutationLabel ? (
            <span className="truncate rounded border border-[#71428F]/70 bg-[#71428F]/20 px-1 text-[10px] font-semibold text-[#C9B5D8]">
              {mutationLabel}
            </span>
          ) : null}
        </span>
        <span className="mt-0.5 flex items-center gap-2 text-[13px] text-[#A0988A]">
          <span>Ovr {player.overall}</span>
          <span>Age {player.age}</span>
          <span className="inline-flex flex-1 items-center gap-1">
            <span className="h-1.5 w-16 overflow-hidden rounded-full bg-[#1C1A1F]">
              <span
                className={cn(
                  "block h-full rounded-full",
                  pct >= 70
                    ? "bg-[#4C8074]"
                    : pct >= 40
                      ? "bg-[#B8873D]"
                      : "bg-[#C92A35]",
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
