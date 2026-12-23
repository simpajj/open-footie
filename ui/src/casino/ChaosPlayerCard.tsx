import type { CSSProperties, ReactNode } from "react";

import { cn } from "../lib/format";
import { chaosGlyph } from "./chaosTheme";
import {
  ATTRIBUTE_LABELS,
  CHAOS_CLASSES,
  normalizeClassId,
  positionCoreAttributes,
  type ChaosCardPlayer,
} from "./chaosData";
import { ChaosClassCrest, ChaosTrinketFrame, ChaosTrinketIcon, SkullGlyph } from "./ChaosIcons";
import { ChaosPortrait } from "./ChaosPortrait";

function conditionTone(pct: number): string {
  if (pct < 55) return "bg-[#C92A35]";
  if (pct < 70) return "bg-[#B8873D]";
  return "bg-[#4C8074]";
}

function cardTier(player: ChaosCardPlayer, isDreg: boolean): number {
  if (isDreg) return 0;
  const stars = player.veteranStars ?? 0;
  if (stars >= 3) return 4;
  if (stars >= 2 || player.overall >= 132) return 3;
  if (stars >= 1 || player.overall >= 118) return 2;
  return 1;
}

function surnameOf(name: string, override?: string): string {
  if (override) return override;
  const parts = name.trim().split(/\s+/);
  return parts.length > 1 ? parts[parts.length - 1]! : name;
}

function Stars({ count }: { count: number }) {
  if (count <= 0) return null;
  return (
    <span
      className="chaos-card-stars inline-flex items-center gap-px text-[13px] leading-none text-[#DBA74E]"
      title={`Veteran ${count} star${count === 1 ? "" : "s"}: +${count} to core attributes`}
      aria-label={`Veteran ${count} star${count === 1 ? "" : "s"}`}
    >
      {"★".repeat(Math.min(3, count))}
    </span>
  );
}

function ConditionBar({ pct }: { pct: number }) {
  const width = Math.max(0, Math.min(100, pct));
  return (
    <span
      className="chaos-card-bar block h-[7px] flex-1 overflow-hidden border border-black bg-[#070709]"
      title={`Condition ${Math.round(width)}%`}
    >
      <span
        className={cn("block h-full transition-[width] duration-300", conditionTone(width))}
        style={{ width: `${width}%` }}
      />
    </span>
  );
}

function StressSegments({ stress }: { stress: number }) {
  const value = Math.max(0, Math.min(100, Math.round(stress)));
  const filled = Math.ceil(value / 10);
  const tone =
    value >= 80 ? "bg-[#C92A35]" : value >= 50 ? "bg-[#B8873D]" : "bg-[#7C8D99]";
  return (
    <span
      className="chaos-stress-segments inline-flex flex-1 items-center gap-[2px]"
      title={`${value} / 100 Stress${value >= 80 ? " · Resolve Test looms at 100" : ""}`}
    >
      {Array.from({ length: 10 }, (_, index) => (
        <span
          key={index}
          className={cn(
            "h-[7px] flex-1 border border-black/80",
            index < filled ? tone : "bg-[#17151a]",
          )}
        />
      ))}
    </span>
  );
}

function ClassCrestBadge({
  player,
  compact = false,
}: {
  player: ChaosCardPlayer;
  compact?: boolean;
}) {
  const classId = normalizeClassId(player.class?.id, player.class?.name);
  const def = classId ? CHAOS_CLASSES[classId] : null;
  if (!def || !player.class) {
    return (
      <span
        className={cn(
          "chaos-class-crest chaos-class-crest-dreg inline-flex items-center gap-1 border px-1.5 py-0.5 text-[11px] font-bold uppercase tracking-[0.08em]",
          compact && "px-1 py-0",
        )}
        title="Dreg: unblooded conscript. Awaken a Class at the Blood Altar."
      >
        <ChaosClassCrest classId={null} size={compact ? 13 : 15} />
        DREG
      </span>
    );
  }
  return (
    <span
      tabIndex={0}
      className={cn(
        "chaos-class-crest group/class relative inline-flex items-center gap-1 border px-1.5 py-0.5 text-[11px] font-bold uppercase tracking-[0.06em] outline-none",
        `chaos-class-accent-${def.accent}`,
        compact && "px-1 py-0",
      )}
      title={`${def.name} — ${def.description}`}
    >
      <ChaosClassCrest
        classId={def.id}
        size={compact ? 14 : 16}
        title={def.name}
      />
      {!compact ? <span>{def.name}</span> : null}
      <span className="pointer-events-none absolute left-0 top-full z-50 mt-1 hidden w-[220px] border-2 border-[#2D2930] bg-[#0B0A0C] p-2 text-left font-sans text-[12px] font-normal normal-case tracking-normal text-[#E6DFCE] shadow-[0_5px_0_rgba(0,0,0,0.94)] group-hover/class:block group-focus/class:block">
        <span className="chaos-serif block text-[12px] font-black tracking-[0.08em] text-[#DBA74E]">
          {def.name}
        </span>
        <span className="mt-1 block leading-snug text-[#A0988A]">{player.class.description || def.description}</span>
      </span>
    </span>
  );
}

function TrinketSocket({
  player,
  onClick,
  actionLabel,
  disabled,
  compact = false,
}: {
  player: ChaosCardPlayer;
  onClick?: () => void;
  actionLabel?: string;
  disabled?: boolean;
  compact?: boolean;
}) {
  const trinket = player.trinket;
  const content = trinket ? (
    <>
      <ChaosTrinketFrame
        rarity={trinket.rarity}
        trinketId={trinket.id}
        name={trinket.name}
        size={compact ? 24 : 32}
      />
      {!compact ? (
        <span className="min-w-0 flex-1 text-left">
          <span className="block truncate text-[12px] font-bold text-[#E6DFCE]">
            {trinket.name}
          </span>
          <span className="block truncate text-[11px] text-[#A0988A]">
            {trinket.rarityLabel} relic
          </span>
        </span>
      ) : null}
    </>
  ) : (
    <>
      <span
        className={cn(
          "chaos-relic-frame chaos-relic-empty inline-flex items-center justify-center",
          compact ? "h-6 w-6" : "h-8 w-8",
        )}
      >
        <ChaosTrinketIcon trinketId={null} size={compact ? 14 : 18} />
      </span>
      {!compact ? (
        <span className="min-w-0 flex-1 text-left">
          <span className="block text-[12px] font-bold uppercase tracking-[0.08em] text-[#6E675F]">
            Empty socket
          </span>
          <span className="block text-[11px] text-[#6E675F]">
            {actionLabel ?? "No relic bound"}
          </span>
        </span>
      ) : null}
    </>
  );

  const title = trinket
    ? `${trinket.name} (${trinket.rarityLabel}) — ${trinket.description}${actionLabel ? ` · ${actionLabel}` : ""}`
    : actionLabel ?? "Empty trinket socket";

  if (!onClick) {
    return (
      <span
        className={cn(
          "chaos-trinket-socket inline-flex items-center gap-1.5 border border-[#2D2930] bg-[#0B0A0C] px-1.5 py-1",
          compact && "px-1 py-0.5",
        )}
        title={title}
      >
        {content}
      </span>
    );
  }
  return (
    <button
      type="button"
      onClick={(event) => {
        event.stopPropagation();
        onClick();
      }}
      disabled={disabled}
      title={title}
      className={cn(
        "chaos-trinket-socket inline-flex items-center gap-1.5 border border-[#2D2930] bg-[#0B0A0C] px-1.5 py-1 transition-colors hover:border-[#B8873D] disabled:opacity-50",
        compact && "px-1 py-0.5",
      )}
    >
      {content}
    </button>
  );
}

export function ChaosPlayerCard({
  player,
  variant = "full",
  selected = false,
  onClick,
  onTrinketClick,
  trinketActionLabel,
  trinketDisabled = false,
  footer,
  headerRight,
  slotCode,
  outOfPosition = false,
  crossGroup = false,
  yellowCards = 0,
  sentOff = false,
  pulse = false,
  className,
  nameOverride,
  memorial = false,
  style,
}: {
  player: ChaosCardPlayer;
  variant?: "full" | "compact" | "pitch";
  selected?: boolean;
  onClick?: () => void;
  onTrinketClick?: () => void;
  trinketActionLabel?: string;
  trinketDisabled?: boolean;
  footer?: ReactNode;
  headerRight?: ReactNode;
  slotCode?: string;
  outOfPosition?: boolean;
  crossGroup?: boolean;
  yellowCards?: number;
  sentOff?: boolean;
  pulse?: boolean;
  className?: string;
  nameOverride?: string;
  memorial?: boolean;
  style?: CSSProperties;
}) {
  const classId = normalizeClassId(player.class?.id, player.class?.name);
  const isDreg = player.isDreg ?? !classId;
  const tier = cardTier(player, isDreg);
  const stars = player.veteranStars ?? 0;
  const maxStamina = Math.max(1, player.maxStamina ?? 100);
  const staminaPct = Math.max(
    0,
    Math.min(100, ((player.stamina ?? maxStamina) / maxStamina) * 100),
  );
  const stress = Math.max(0, Math.min(100, player.stress ?? 0));
  const wound = player.wound ?? "healthy";
  const wounded = wound === "wounded";
  const battered = wound === "battered";
  const resolveState = player.resolveState ?? null;
  const quirks = player.quirks ?? [];
  const classDef = classId ? CHAOS_CLASSES[classId] : null;
  const attributes = player.attributes;
  const coreAttributes = attributes
    ? positionCoreAttributes(player.position, player.positionGroup)
    : [];
  const frameClass = `chaos-card-tier-${tier}`;

  if (variant === "pitch") {
    const combatClass = cn(
      "chaos-card-pitch relative flex h-full w-full flex-col items-center px-1 pb-1 pt-1.5 text-center leading-none",
      frameClass,
      wounded && "chaos-card-pitch-wounded",
      selected && "chaos-card-pitch-selected",
      pulse && "chaos-pitch-node-pulse",
      sentOff && "opacity-55 grayscale",
    );
    const surname = surnameOf(player.name, nameOverride);
    return (
      <span className={cn(combatClass, className)} style={style}>
        <span className="flex w-full items-center justify-between gap-0.5">
          <span className="arcade-pitch-slot">{slotCode ?? player.position}</span>
          {outOfPosition ? (
            <span
              className={cn(
                "arcade-pitch-oop",
                crossGroup ? "arcade-pitch-oop-red" : "arcade-pitch-oop-amber",
              )}
            >
              {crossGroup ? "OUT" : "OOP"}
            </span>
          ) : null}
        </span>
        <span className="relative mt-0.5 block h-[38px] w-[34px] shrink-0">
          <ChaosPortrait
            subject={{
              id: player.id,
              name: player.name,
              nation: player.nation,
              age: player.age,
              classId,
              className: player.class?.name,
              isDreg,
              scars: player.scars,
              wound,
              resolveState,
            }}
            memorial={memorial}
            showWoundBadge={false}
            className={cn(
              "chaos-pitch-portrait border border-[#0A0806] bg-black",
              wounded && "chaos-wounded-ring",
            )}
          />
          {wounded ? (
            <span className="chaos-pitch-skull absolute -right-1.5 -top-1.5 inline-flex h-4 w-4 items-center justify-center rounded-full border border-[#C92A35] bg-[#160507] text-[#F4D8D0] shadow-[0_1px_0_#000]">
              <SkullGlyph size={11} />
            </span>
          ) : null}
        </span>
        <span className="arcade-pitch-name mt-0.5 w-full truncate text-[13px] font-bold leading-tight text-[#E6DFCE]">
          {surname}
        </span>
        <span className="mt-0.5 flex w-full items-center justify-center gap-1 text-[11px] leading-none text-[#A0988A]">
          {classId ? (
            <ChaosClassCrest classId={classId} size={12} className="text-[#DBA74E]" />
          ) : (
            <ChaosClassCrest classId={null} size={12} className="text-[#6E675F]" />
          )}
          <span className="tabnum font-bold text-[#B8873D]">{player.overall}</span>
          {player.trinket ? (
            <span
              className="chaos-pitch-trinket-dot inline-block h-2 w-2 rounded-full border border-black bg-[#DBA74E]"
              title={`Relic: ${player.trinket.name}`}
            />
          ) : null}
          {typeof player.stress === "number" && player.stress >= 50 ? (
            <span
              className={cn(
                "tabnum font-bold",
                player.stress >= 80 ? "text-[#C92A35]" : "text-[#DBA74E]",
              )}
              title={`${player.stress} Stress`}
            >
              {player.stress}
            </span>
          ) : null}
        </span>
        <span className="mt-1 flex w-full flex-col gap-[3px]">
          <span
            className="flex h-[5px] w-full items-center gap-1"
            title={`Condition ${Math.round(staminaPct)}%`}
          >
            <span className="h-full flex-1 overflow-hidden border border-black bg-[#070709]">
              <span
                className={cn("block h-full", conditionTone(staminaPct))}
                style={{ width: `${staminaPct}%` }}
              />
            </span>
          </span>
          <span
            className="flex h-[5px] w-full items-center gap-[1.5px]"
            title={`${stress} / 100 Stress`}
          >
            {Array.from({ length: 10 }, (_, index) => (
              <span
                key={index}
                className={cn(
                  "h-full flex-1",
                  index < Math.ceil(stress / 10)
                    ? stress >= 80
                      ? "bg-[#C92A35]"
                      : stress >= 50
                        ? "bg-[#B8873D]"
                        : "bg-[#7C8D99]"
                    : "bg-[#1D1A20]",
                )}
              />
            ))}
          </span>
        </span>
        {battered ? (
          <span
            className="absolute -bottom-1 left-1/2 h-1 w-6 -translate-x-1/2 rounded-full bg-[#B8873D]/70"
            title="Battered"
          />
        ) : null}
        {yellowCards > 0 ? (
          <span className="mt-0.5 inline-flex items-center gap-0.5">
            {Array.from({ length: Math.min(2, yellowCards) }, (_, index) => (
              <span
                key={index}
                className="inline-block h-[9px] w-[6px] border border-[#B8873D]/80 bg-[#DBA74E]"
              />
            ))}
          </span>
        ) : null}
        {sentOff ? (
          <span className="arcade-pitch-oop arcade-pitch-oop-red absolute bottom-0 right-0">OUT</span>
        ) : null}
      </span>
    );
  }

  if (variant === "compact") {
    const content = (
      <div
        className={cn(
          "chaos-player-card chaos-player-card-compact relative flex items-center gap-2 border-2 px-2 py-1.5 text-left transition-colors",
          frameClass,
          selected && "chaos-card-selected",
          pulse && "chaos-card-pulse",
          onClick && "cursor-pointer",
          className,
        )}
        style={style}
      >
        <span className="relative block h-[48px] w-[42px] shrink-0 overflow-hidden border border-[#0A0806] bg-black">
          <ChaosPortrait
            subject={{
              id: player.id,
              name: player.name,
              nation: player.nation,
              age: player.age,
              classId,
              className: player.class?.name,
              isDreg,
              scars: player.scars,
              wound,
              resolveState,
            }}
            memorial={memorial}
            showWoundBadge={false}
          />
          {wounded ? (
            <span className="chaos-wounded-ring pointer-events-none absolute inset-0 border-2 border-[#C92A35]" />
          ) : null}
          {wounded ? (
            <span className="absolute -bottom-0.5 -right-0.5 inline-flex h-4 w-4 items-center justify-center rounded-full border border-[#C92A35] bg-[#160507] text-[#F4D8D0]">
              <SkullGlyph size={11} />
            </span>
          ) : null}
        </span>
        <span className="flex min-w-0 flex-1 flex-col gap-1">
          <span className="flex min-w-0 items-center gap-1.5">
            <span className="truncate text-[13px] font-bold text-[#E6DFCE]">
              {player.name}
            </span>
            <Stars count={stars} />
            <span className="chaos-ovr-seal ml-auto inline-flex shrink-0 items-center gap-1 border border-[#B8873D]/70 bg-[#17120A] px-1.5 py-0.5 text-[13px] font-black tabnum leading-none text-[#DBA74E]">
              {player.position} · {player.overall}
            </span>
          </span>
          <span className="flex min-w-0 flex-wrap items-center gap-1">
            <ClassCrestBadge player={player} compact />
            <span className="truncate text-[11px] text-[#A0988A]">
              {player.age ? `${player.age}y · ` : ""}
              {player.nation ?? "Abyss"}
            </span>
            {resolveState ? (
              <span
                className={cn(
                  "chaos-resolve-pill border px-1 text-[10px] font-bold uppercase",
                  resolveState === "virtuous"
                    ? "border-[#DBA74E] bg-[#DBA74E]/15 text-[#DBA74E]"
                    : "border-[#9A63BD] bg-[#71428F]/20 text-[#C9B5D8]",
                )}
              >
                {resolveState === "virtuous" ? "Virtuous" : "Afflicted"}
              </span>
            ) : null}
          </span>
          <span className="flex items-center gap-1.5">
            <ConditionBar pct={staminaPct} />
            <span className="w-9 shrink-0 text-right text-[11px] font-bold tabnum text-[#A0988A]">
              {Math.round(staminaPct)}%
            </span>
            <StressSegments stress={stress} />
            <span className="w-6 shrink-0 text-right text-[11px] font-bold tabnum text-[#A0988A]">
              {stress}
            </span>
          </span>
          {quirks.length > 0 ? (
            <span className="flex flex-wrap gap-1">
              {quirks.slice(0, 3).map((quirk) => (
                <span
                  key={quirk.id}
                  title={`${quirk.name}: ${quirk.description}`}
                  className={cn(
                    "inline-flex items-center gap-1 border px-1 py-0.5 text-[10px] font-semibold leading-none",
                    quirk.positive
                      ? "border-[#4C8074]/70 bg-[#4C8074]/12 text-[#B8D2CA]"
                      : "border-[#9E1F28]/75 bg-[#9E1F28]/15 text-[#E8C7C1]",
                  )}
                >
                  {chaosGlyph(quirk.icon) || "◆"} {quirk.name}
                </span>
              ))}
              {quirks.length > 3 ? (
                <span className="text-[10px] text-[#6E675F]">+{quirks.length - 3}</span>
              ) : null}
            </span>
          ) : null}
        </span>
        <TrinketSocket
          player={player}
          onClick={onTrinketClick}
          actionLabel={trinketActionLabel}
          disabled={trinketDisabled}
          compact
        />
      </div>
    );
    if (onClick) {
      return (
        <div
          role="button"
          tabIndex={0}
          onClick={onClick}
          onKeyDown={(event) => {
            if (event.key === "Enter" || event.key === " ") {
              event.preventDefault();
              onClick();
            }
          }}
          className="block w-full outline-none focus-visible:ring-1 focus-visible:ring-[#B8873D]"
        >
          {content}
        </div>
      );
    }
    return content;
  }

  // Full dossier card
  return (
    <article
      className={cn(
        "chaos-player-card chaos-player-card-full relative flex flex-col gap-2 border-2 p-3",
        frameClass,
        selected && "chaos-card-selected",
        pulse && "chaos-card-pulse",
        onClick && "cursor-pointer",
        className,
      )}
      style={style}
      onClick={onClick}
    >
      <span className="chaos-card-corner chaos-card-corner-tl" aria-hidden />
      <span className="chaos-card-corner chaos-card-corner-br" aria-hidden />

      <header className="flex items-start gap-2.5">
        <span className="relative block h-[86px] w-[74px] shrink-0 overflow-hidden border-2 border-[#0A0806] bg-black shadow-[0_3px_0_rgba(0,0,0,0.9)]">
          <ChaosPortrait
            subject={{
              id: player.id,
              name: player.name,
              nation: player.nation,
              age: player.age,
              classId,
              className: player.class?.name,
              isDreg,
              scars: player.scars,
              wound,
              resolveState,
            }}
            memorial={memorial}
            showWoundBadge={false}
          />
          {wounded ? (
            <span className="chaos-wounded-ring pointer-events-none absolute inset-0 border-2 border-[#C92A35]" />
          ) : null}
          {wounded ? (
            <span className="absolute bottom-1 right-1 inline-flex h-5 w-5 items-center justify-center rounded-full border border-[#C92A35] bg-[#160507] text-[#F4D8D0] shadow-[0_1px_0_#000]">
              <SkullGlyph size={13} />
            </span>
          ) : null}
        </span>
        <div className="min-w-0 flex-1">
          <div className="flex items-start justify-between gap-1.5">
            <h3 className="chaos-serif min-w-0 break-words text-[16px] font-black leading-[1.05] tracking-[0.04em] text-[#E6DFCE]">
              {player.name}
            </h3>
            {headerRight}
          </div>
          <div className="mt-1 flex flex-wrap items-center gap-1.5">
            <Stars count={stars} />
            <span className="text-[12px] text-[#A0988A]">
              {player.age ? `${player.age}y · ` : ""}
              {player.nation ?? "Abyss"}
            </span>
            {resolveState ? (
              <span
                className={cn(
                  "chaos-resolve-pill border px-1.5 py-0.5 text-[10px] font-bold uppercase tracking-[0.08em]",
                  resolveState === "virtuous"
                    ? "border-[#DBA74E] bg-[#DBA74E]/15 text-[#DBA74E]"
                    : "border-[#9A63BD] bg-[#71428F]/20 text-[#C9B5D8]",
                )}
              >
                {resolveState === "virtuous"
                  ? player.resolveLabel ?? "Virtuous"
                  : player.resolveLabel ?? "Afflicted"}
              </span>
            ) : null}
          </div>
          <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
            <span className="chaos-ovr-seal inline-flex items-center gap-1 border border-[#B8873D]/70 bg-[#17120A] px-2 py-0.5 text-[13px] font-black leading-none text-[#DBA74E] shadow-[0_2px_0_#000]">
              <span className="text-[11px] font-bold tracking-[0.08em] text-[#B8873D]">
                {player.position}
              </span>
              <span className="h-3 w-px bg-[#4A3b24]" />
              <span className="tabnum">{player.overall}</span>
              <span className="text-[9px] font-bold uppercase text-[#A0988A]">OVR</span>
            </span>
            <ClassCrestBadge player={player} />
          </div>
        </div>
      </header>

      {wound !== "healthy" ? (
        <div
          className={cn(
            "flex items-center gap-1.5 border px-2 py-1 text-[12px] font-bold uppercase tracking-[0.06em]",
            wounded
              ? "chaos-wounded-strip border-[#C92A35] bg-[#2A0B0E] text-[#F4D8D0]"
              : "border-[#B8873D]/70 bg-[#241B0C] text-[#DBA74E]",
          )}
        >
          {wounded ? <SkullGlyph size={14} /> : null}
          {wounded ? "Death's Door · one severe hit will claim them" : "Battered · bruised but standing"}
        </div>
      ) : null}

      <div className="grid gap-1.5">
        <div className="flex items-center gap-2">
          <span className="w-[68px] shrink-0 text-[10px] font-bold uppercase tracking-[0.04em] text-[#6E675F]">
            Condition
          </span>
          <ConditionBar pct={staminaPct} />
          <span className="w-10 shrink-0 text-right text-[13px] font-bold tabnum text-[#E6DFCE]">
            {Math.round(staminaPct)}%
          </span>
        </div>
        <div className="flex items-center gap-2">
          <span className="w-[68px] shrink-0 text-[10px] font-bold uppercase tracking-[0.04em] text-[#6E675F]">
            Stress
          </span>
          <StressSegments stress={stress} />
          <span
            className={cn(
              "w-10 shrink-0 text-right text-[13px] font-bold tabnum",
              stress >= 80 ? "text-[#C92A35]" : stress >= 50 ? "text-[#DBA74E]" : "text-[#E6DFCE]",
            )}
          >
            {stress}
          </span>
        </div>
      </div>

      {quirks.length > 0 ? (
        <div className="flex flex-wrap gap-1">
          {quirks.map((quirk) => (
            <span
              key={quirk.id}
              title={`${quirk.name}: ${quirk.description}`}
              className={cn(
                "inline-flex items-center gap-1 border px-1.5 py-0.5 text-[11px] font-semibold leading-tight",
                quirk.positive
                  ? "border-[#4C8074]/70 bg-[#4C8074]/12 text-[#B8D2CA]"
                  : "border-[#9E1F28]/75 bg-[#9E1F28]/15 text-[#E8C7C1]",
              )}
            >
              <span className="text-[12px] leading-none">{chaosGlyph(quirk.icon) || "◆"}</span>
              {quirk.name}
            </span>
          ))}
        </div>
      ) : null}

      <TrinketSocket
        player={player}
        onClick={onTrinketClick}
        actionLabel={trinketActionLabel}
        disabled={trinketDisabled}
      />

      {attributes && coreAttributes.length > 0 ? (
        <div className="grid grid-cols-4 gap-1">
          {coreAttributes.map((attr) => (
            <span
              key={attr}
              className={cn(
                "chaos-attr-cell flex flex-col items-center justify-center border border-[#2D2930] bg-[#0B0A0C] px-1 py-1",
                attr === "goalkeeping" && "border-[#B8873D]/40",
              )}
              title={`${ATTRIBUTE_LABELS[attr]} (${attr})`}
            >
              <span className="text-[10px] font-bold uppercase tracking-[0.08em] text-[#6E675F]">
                {ATTRIBUTE_LABELS[attr]}
              </span>
              <span
                className={cn(
                  "text-[13px] font-black tabnum leading-tight",
                  attributes[attr] >= 16
                    ? "text-[#DBA74E]"
                    : attributes[attr] >= 12
                      ? "text-[#E6DFCE]"
                      : "text-[#9E9689]",
                )}
              >
                {attributes[attr]}
              </span>
            </span>
          ))}
        </div>
      ) : classDef ? (
        <p className="chaos-class-hint border border-[#2D2930] bg-[#0B0A0C] px-2 py-1 text-[12px] leading-snug text-[#A0988A]">
          <span className="font-bold text-[#DBA74E]">{classDef.name}:</span>{" "}
          {player.class?.description ?? classDef.description}
        </p>
      ) : null}

      {footer ? <div className="mt-1 flex flex-wrap items-center gap-2">{footer}</div> : null}
      {battered ? (
        <span className="chaos-card-batter-mark pointer-events-none absolute inset-0" aria-hidden />
      ) : null}
    </article>
  );
}
