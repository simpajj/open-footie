import type { ReactNode } from "react";

import type { CasinoPlayer } from "../lib/models";
import { cn } from "../lib/format";
import { chaosGlyph } from "../casino/chaosTheme";
import { ChaosClassCrest, ChaosTrinketIcon, CrownGlyph, SkullGlyph, TorchGlyph } from "../casino/ChaosIcons";

export const RARITY_CLASS: Record<string, string> = {
  common: "border-[#4D4550] bg-[#151419]",
  rare: "border-[#B8873D]/75 bg-[#1D170D]",
  boss: "border-[#9E1F28] bg-[#211018]",
};

export const RARITY_TEXT: Record<string, string> = {
  common: "text-[#9E9689]",
  rare: "text-[#DBA74E]",
  boss: "text-[#C9B5D8]",
};

export function TorchEmblem({ lit, className }: { lit: boolean; className?: string }) {
  return (
    <span
      aria-hidden
      className={cn(
        "inline-flex h-[18px] w-[14px] items-center justify-center",
        lit ? "text-[#DBA74E]" : "text-[#4A444E]",
        className,
      )}
    >
      <TorchGlyph lit={lit} size={14} />
    </span>
  );
}

export function CrownEmblem({ className, large = false }: { className?: string; large?: boolean }) {
  return (
    <span
      aria-hidden
      className={cn(
        "inline-flex shrink-0 items-center justify-center text-[#DBA74E]",
        className,
      )}
    >
      <CrownGlyph size={large ? 20 : 14} />
    </span>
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
      className={cn("inline-flex items-center gap-0.5", className)}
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
      className={cn("inline-flex items-baseline gap-1 tabnum", className)}
      title={`${value.toLocaleString()} Crowns`}
    >
      <CrownEmblem className="translate-y-[1px]" />
      <span className="font-semibold text-[#DBA74E]">{value.toLocaleString()}</span>
      {delta && delta !== 0 ? (
        <span className={cn("text-[13px]", delta > 0 ? "text-[#4C8074]" : "text-[#C92A35]")}>
          {delta > 0 ? "+" : ""}
          {delta.toLocaleString()}
        </span>
      ) : null}
    </span>
  );
}

export function PositionChip({ group, position }: { group: string; position: string }) {
  const tone =
    group === "GK"
      ? "border-[#B8873D]/55 bg-[#B8873D]/12 text-[#DBA74E]"
      : group === "DEF"
        ? "border-[#7C8D99]/55 bg-[#7C8D99]/12 text-[#C6D0D5]"
        : group === "MID"
          ? "border-[#4C8074]/60 bg-[#4C8074]/14 text-[#B8D2CA]"
          : "border-[#9E1F28]/65 bg-[#9E1F28]/16 text-[#EAD3CD]";
  return (
    <span className={cn("inline-flex items-center rounded border px-1.5 py-0.5 text-[10px] font-bold", tone)}>
      {position}
    </span>
  );
}

export function WoundBadge({ wound }: { wound: string }) {
  if (wound === "healthy") return null;
  const wounded = wound === "wounded";
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 rounded border px-1.5 py-0.5 text-[10px] font-black uppercase tracking-[0.04em]",
        wounded
          ? "chaos-wounded-strip border-[#C92A35] bg-[#9E1F28]/30 text-[#F4D8D0]"
          : "border-[#B8873D]/60 bg-[#B8873D]/15 text-[#DBA74E]",
      )}
      title={wounded ? "Death's Door: another severe hit claims this player" : "Battered"}
    >
      {wounded ? <SkullGlyph size={11} /> : null}
      {wounded ? "Death's Door" : "Battered"}
    </span>
  );
}

export function StressBar({ stress, wound }: { stress: number; wound: string }) {
  const value = Math.max(0, Math.min(100, Math.round(stress)));
  const tone =
    wound === "wounded"
      ? "bg-[#C92A35]"
      : value >= 80
        ? "bg-[#C92A35]"
        : value >= 50
          ? "bg-[#B8873D]"
          : "bg-[#7C8D99]";
  return (
    <span className="inline-flex items-center gap-1.5" title={`${value} / 100 Stress`}>
      <span className="flex h-[7px] w-14 items-center gap-[2px]">
        {Array.from({ length: 10 }, (_, index) => (
          <span
            key={index}
            className={cn(
              "h-full flex-1 border border-black/70",
              index < Math.ceil(value / 10) ? tone : "bg-[#17151a]",
            )}
          />
        ))}
      </span>
      <span className="text-[13px] font-semibold tabnum text-[#A0988A]">{value}</span>
    </span>
  );
}

export function PlayerBadges({ player }: { player: CasinoPlayer }) {
  return (
    <span className="flex flex-wrap items-center gap-1">
      {player.class ? (
        <span
          className="inline-flex items-center gap-1 rounded border border-[#B8873D]/50 bg-[#B8873D]/10 px-1.5 py-0.5 text-[11px] font-bold uppercase tracking-[0.04em] text-[#DBA74E]"
          title={player.class.description}
        >
          <ChaosClassCrest classId={player.class.id} size={13} />
          {player.class.name}
        </span>
      ) : (
        <span className="inline-flex items-center gap-1 rounded border border-[#4A444E] px-1.5 py-0.5 text-[11px] font-bold uppercase tracking-[0.04em] text-[#6E675F]">
          DREG
        </span>
      )}
      {player.trinket ? (
        <span
          className="inline-flex items-center gap-1 rounded border border-[#4C8074]/60 bg-[#0E1A18] px-1.5 py-0.5 text-[11px] font-semibold text-[#C6D9D2]"
          title={player.trinket.description}
        >
          <ChaosTrinketIcon trinketId={player.trinket.id} size={13} />
          {player.trinket.name}
        </span>
      ) : null}
      {player.quirks.map((quirk) => (
        <span
          key={quirk.id}
          title={`${quirk.name}: ${quirk.description}`}
          className={cn(
            "inline-flex items-center rounded border px-1 py-0.5 text-[10px]",
            quirk.positive
              ? "border-[#4C8074]/60 bg-[#4C8074]/10 text-[#C6D9D2]"
              : "border-[#C92A35]/50 bg-[#9E1F28]/15 text-[#EAD3CD]",
          )}
        >
          {chaosGlyph(quirk.icon) || quirk.name.slice(0, 1)}
        </span>
      ))}
      {player.veteranStars > 0 ? (
        <span
          className="text-[13px] text-[#DBA74E]"
          title={`Veteran ${player.veteranStars} star(s): +${player.veteranStars} to core attributes`}
        >
          {"★".repeat(player.veteranStars)}
        </span>
      ) : null}
    </span>
  );
}

export function CasinoPlayerRow({
  player,
  right,
  onClick,
  selected = false,
  compact = false,
}: {
  player: CasinoPlayer;
  right?: ReactNode;
  onClick?: () => void;
  selected?: boolean;
  compact?: boolean;
}) {
  const content = (
    <>
      <span className="flex min-w-0 flex-1 flex-col gap-1 text-left">
        <span className="flex flex-wrap items-center gap-1.5">
          <PositionChip group={player.positionGroup} position={player.position} />
          <span className="truncate text-[13px] font-bold text-paper">{player.name}</span>
          <span className="rounded border border-[#B8873D]/50 bg-black/50 px-1 py-0.5 text-[13px] font-bold tabnum text-[#DBA74E]">
            {player.overall}
          </span>
          <WoundBadge wound={player.wound} />
          <span className="text-[11px] tabnum text-muted">
            {player.age}y · {player.nation}
          </span>
        </span>
        {!compact ? (
          <span className="flex flex-wrap items-center gap-1.5">
            <PlayerBadges player={player} />
            <StressBar stress={player.stress} wound={player.wound} />
            <span className="text-[11px] tabnum text-muted">
              STA {Math.round(player.stamina ?? 0)}% · {player.scars} scar{player.scars === 1 ? "" : "s"}
            </span>
          </span>
        ) : null}
      </span>
      {right ? <span className="shrink-0">{right}</span> : null}
    </>
  );
  const className = cn(
    "flex w-full items-center gap-2 rounded-md border px-2.5 py-1.5 transition-colors",
    selected
      ? "border-[#B8873D] bg-[#241B0C]"
      : "border-[#2D2930] bg-[#111014] hover:border-[#4D4550]",
    onClick && "cursor-pointer",
  );
  if (onClick) {
    return (
      <button type="button" onClick={onClick} className={className}>
        {content}
      </button>
    );
  }
  return <div className={className}>{content}</div>;
}
