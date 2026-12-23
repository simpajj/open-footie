import { cn } from "../lib/format";
import type { CasinoBloodBond } from "../lib/models";
import { ChaosPlayerCard } from "../casino/ChaosPlayerCard";
import { bondBonus, bondLines, type ChaosCardPlayer } from "../casino/chaosData";

export type FormationSlotLayout = {
  index: number;
  code: string;
  label: string;
  x: number;
  y: number;
};

const LAYOUTS: Record<string, FormationSlotLayout[]> = {
  "4-4-2": [
    { index: 0, code: "GK", label: "Goalkeeper", x: 50, y: 88 },
    { index: 1, code: "DL", label: "Left-back", x: 12, y: 72 },
    { index: 2, code: "DC", label: "Centre-back", x: 36, y: 74 },
    { index: 3, code: "DC", label: "Centre-back", x: 64, y: 74 },
    { index: 4, code: "DR", label: "Right-back", x: 88, y: 72 },
    { index: 5, code: "AML", label: "Left winger", x: 12, y: 49 },
    { index: 6, code: "MC", label: "Central midfielder", x: 36, y: 51 },
    { index: 7, code: "MC", label: "Central midfielder", x: 64, y: 51 },
    { index: 8, code: "AMR", label: "Right winger", x: 88, y: 49 },
    { index: 9, code: "ST", label: "Striker", x: 38, y: 22 },
    { index: 10, code: "ST", label: "Striker", x: 62, y: 22 },
  ],
  "4-3-3": [
    { index: 0, code: "GK", label: "Goalkeeper", x: 50, y: 88 },
    { index: 1, code: "DL", label: "Left-back", x: 12, y: 72 },
    { index: 2, code: "DC", label: "Centre-back", x: 36, y: 74 },
    { index: 3, code: "DC", label: "Centre-back", x: 64, y: 74 },
    { index: 4, code: "DR", label: "Right-back", x: 88, y: 72 },
    { index: 5, code: "MC", label: "Central midfielder", x: 30, y: 53 },
    { index: 6, code: "MC", label: "Central midfielder", x: 70, y: 53 },
    { index: 7, code: "AM", label: "Attacking midfielder", x: 50, y: 40 },
    { index: 8, code: "AML", label: "Left winger", x: 12, y: 25 },
    { index: 9, code: "ST", label: "Striker", x: 50, y: 15 },
    { index: 10, code: "AMR", label: "Right winger", x: 88, y: 25 },
  ],
  "3-5-2": [
    { index: 0, code: "GK", label: "Goalkeeper", x: 50, y: 88 },
    { index: 1, code: "DC", label: "Centre-back", x: 28, y: 74 },
    { index: 2, code: "DC", label: "Centre-back", x: 50, y: 77 },
    { index: 3, code: "DC", label: "Centre-back", x: 72, y: 74 },
    { index: 4, code: "DL", label: "Left wing-back", x: 10, y: 47 },
    { index: 5, code: "DR", label: "Right wing-back", x: 90, y: 47 },
    { index: 6, code: "MC", label: "Central midfielder", x: 36, y: 52 },
    { index: 7, code: "MC", label: "Central midfielder", x: 64, y: 52 },
    { index: 8, code: "AM", label: "Attacking midfielder", x: 50, y: 37 },
    { index: 9, code: "ST", label: "Striker", x: 38, y: 18 },
    { index: 10, code: "ST", label: "Striker", x: 62, y: 18 },
  ],
  "4-2-3-1": [
    { index: 0, code: "GK", label: "Goalkeeper", x: 50, y: 88 },
    { index: 1, code: "DL", label: "Left-back", x: 12, y: 72 },
    { index: 2, code: "DC", label: "Centre-back", x: 36, y: 74 },
    { index: 3, code: "DC", label: "Centre-back", x: 64, y: 74 },
    { index: 4, code: "DR", label: "Right-back", x: 88, y: 72 },
    { index: 5, code: "DM", label: "Defensive midfielder", x: 36, y: 54 },
    { index: 6, code: "DM", label: "Defensive midfielder", x: 64, y: 54 },
    { index: 7, code: "AML", label: "Left winger", x: 12, y: 34 },
    { index: 8, code: "AM", label: "Attacking midfielder", x: 50, y: 35 },
    { index: 9, code: "AMR", label: "Right winger", x: 88, y: 34 },
    { index: 10, code: "ST", label: "Striker", x: 50, y: 15 },
  ],
};

export function getFormationSlots(formation: string): FormationSlotLayout[] {
  return LAYOUTS[formation] ?? LAYOUTS["4-4-2"]!;
}

function positionGroupOf(code: string): "GK" | "DEF" | "MID" | "ATT" {
  if (code === "GK") return "GK";
  if (code === "DL" || code === "DR" || code === "DC") return "DEF";
  if (code === "DM" || code === "MC" || code === "AM") return "MID";
  return "ATT";
}

export type TacticalPitchPlayer = {
  id: number;
  slotIndex: number;
  name: string;
  overall: number;
  stamina: number;
  maxStamina?: number;
  naturalPosition: string;
  slotPosition: string;
  age?: number | null;
  nation?: string | null;
  classId?: string | null;
  classIcon?: string | null;
  classLabel?: string | null;
  isDreg?: boolean;
  wound?: string | null;
  stress?: number | null;
  scars?: number;
  resolveState?: string | null;
  trinketId?: string | null;
  trinketIcon?: string | null;
  trinketName?: string | null;
  trinketRarity?: string | null;
  quirks?: ChaosCardPlayer["quirks"];
  attributes?: ChaosCardPlayer["attributes"];
  yellowCards?: number;
  sentOff?: boolean;
  pulse?: boolean;
};

const BOND_COLORS: Record<string, string> = {
  brass: "#B8873D",
  crimson: "#C92A35",
  amethyst: "#9A63BD",
  verdigris: "#4C8074",
};

export function CasinoTacticalPitch({
  formation,
  players,
  bonds = [],
  selectedSlotIndex = null,
  selectedPlayerId = null,
  onSelectSlot,
  onSelectPlayer,
  className,
  compact = false,
}: {
  formation: string;
  players: TacticalPitchPlayer[];
  bonds?: CasinoBloodBond[];
  selectedSlotIndex?: number | null;
  selectedPlayerId?: number | null;
  onSelectSlot?: (slotIndex: number) => void;
  onSelectPlayer?: (slotIndex: number, playerId: number) => void;
  className?: string;
  compact?: boolean;
}) {
  const slots = getFormationSlots(formation);
  const slotByIndex = new Map(slots.map((slot) => [slot.index, slot]));

  const renderedBonds = bonds
    .map((bond) => {
      const lines = bondLines(bond)
        .map(([a, b]) => {
          const first = slotByIndex.get(a);
          const second = slotByIndex.get(b);
          if (!first || !second) return null;
          return {
            x1: first.x,
            y1: first.y,
            x2: second.x,
            y2: second.y,
          };
        })
        .filter((line): line is { x1: number; y1: number; x2: number; y2: number } => line !== null);
      const slotPoints = bond.slotIndices
        .map((index) => slotByIndex.get(index))
        .filter((slot): slot is FormationSlotLayout => slot !== undefined);
      const midpoint =
        slotPoints.length > 0
          ? {
              x: slotPoints.reduce((total, slot) => total + slot.x, 0) / slotPoints.length,
              y: slotPoints.reduce((total, slot) => total + slot.y, 0) / slotPoints.length,
            }
          : { x: 50, y: 50 };
      return { bond, lines, midpoint, bonus: bondBonus(bond.kind) };
    })
    .filter((entry) => entry.lines.length > 0);

  return (
    <div
      className={cn(
        "arcade-pitch relative",
        compact && "arcade-pitch-compact",
        className,
      )}
    >
      <div className="arcade-pitch-halfway" />
      <div className="arcade-pitch-circle" />
      <div className="arcade-pitch-box arcade-pitch-box-top" />
      <div className="arcade-pitch-box arcade-pitch-box-bottom" />
      <div className="arcade-pitch-formation arcade-display">{formation}</div>

      {renderedBonds.length > 0 ? (
        <svg
          className="arcade-pitch-bonds pointer-events-none absolute inset-0 z-[1] h-full w-full"
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
          aria-hidden
        >
          {renderedBonds.map(({ bond, lines, bonus }) => {
            const color = BOND_COLORS[bonus.tone] ?? BOND_COLORS.brass;
            return (
              <g key={bond.kind}>
                {lines.map((line, index) => (
                  <g key={`${bond.kind}-${index}`}>
                    <line
                      x1={line.x1}
                      y1={line.y1}
                      x2={line.x2}
                      y2={line.y2}
                      stroke={color}
                      strokeOpacity="0.22"
                      strokeWidth="7"
                      strokeLinecap="round"
                      vectorEffect="non-scaling-stroke"
                    />
                    <line
                      className="chaos-bond-line"
                      x1={line.x1}
                      y1={line.y1}
                      x2={line.x2}
                      y2={line.y2}
                      stroke={color}
                      strokeOpacity="0.78"
                      strokeWidth="1.7"
                      strokeDasharray="5 4"
                      strokeLinecap="round"
                      vectorEffect="non-scaling-stroke"
                    />
                  </g>
                ))}
              </g>
            );
          })}
        </svg>
      ) : null}

      {renderedBonds.map(({ bond, midpoint, bonus }) => {
        const color = BOND_COLORS[bonus.tone] ?? BOND_COLORS.brass;
        return (
          <span
            key={`crest-${bond.kind}`}
            tabIndex={0}
            className={cn(
              "chaos-bond-crest group/bond absolute z-[5] inline-flex items-center gap-1 border px-1.5 py-0.5 text-[10px] font-black uppercase tracking-[0.06em] shadow-[0_2px_0_#000] outline-none",
              `chaos-bond-tone-${bonus.tone}`,
            )}
            style={{
              left: `${midpoint.x}%`,
              top: `${midpoint.y}%`,
              borderColor: color,
              color,
              backgroundColor: "#0B0A0C",
            }}
            title={`${bond.name} — ${bonus.exact}`}
          >
            <svg width={11} height={11} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden>
              <path d="M9.5 14.5 14.5 9.5M8 16l-2 2a3.5 3.5 0 0 0 5 5l2-2M16 8l2-2a3.5 3.5 0 0 0-5-5l-2 2" strokeLinecap="round" />
            </svg>
            <span className="whitespace-nowrap">{bond.name}</span>
            <span
              className="chaos-bond-tooltip pointer-events-none absolute bottom-full left-1/2 z-50 mb-1.5 hidden w-[230px] -translate-x-1/2 border-2 border-[#2D2930] bg-[#0B0A0C] p-2 text-left font-sans text-[12px] font-normal normal-case tracking-normal text-[#E6DFCE] shadow-[0_5px_0_rgba(0,0,0,0.94)] group-hover/bond:block group-focus/bond:block"
            >
              <span className="chaos-serif block text-[13px] font-black tracking-[0.08em] text-[#DBA74E]">
                {bond.name}
              </span>
              <span className="mt-1 block text-[12px] leading-snug text-[#A0988A]">
                {bond.description}
              </span>
              <span className="mt-1.5 block text-[12px] font-bold text-[#E6DFCE]">
                Match bonus: {bonus.exact}
              </span>
            </span>
          </span>
        );
      })}

      {slots.map((slot) => {
        const player = players.find((entry) => entry.slotIndex === slot.index) ?? null;
        const outOfPosition = player !== null && player.naturalPosition !== slot.code;
        const crossGroup =
          outOfPosition &&
          positionGroupOf(player.naturalPosition) !== positionGroupOf(slot.code);
        const selected =
          selectedSlotIndex === slot.index ||
          (player !== null && selectedPlayerId === player.id);
        return (
          <button
            key={slot.index}
            type="button"
            className={cn(
              "arcade-pitch-node",
              selected && "arcade-pitch-node-selected",
              !player && "arcade-pitch-node-empty",
              player?.wound === "wounded" && "arcade-pitch-node-wounded",
            )}
            style={{ left: `${slot.x}%`, top: `${slot.y}%` }}
            title={
              player
                ? `${slot.code} · ${player.name} · OVR ${player.overall}${
                    outOfPosition ? ` · natural ${player.naturalPosition}` : ""
                  }${player.wound === "wounded" ? " · DEATH'S DOOR" : ""}`
                : `${slot.code} · Empty slot`
            }
            onClick={() => {
              onSelectSlot?.(slot.index);
              if (player) onSelectPlayer?.(slot.index, player.id);
            }}
          >
            {player ? (
              <ChaosPlayerCard
                variant="pitch"
                player={{
                  id: player.id,
                  name: player.name,
                  age: player.age ?? 27,
                  nation: player.nation ?? "Abyss",
                  position: player.naturalPosition,
                  positionLabel: slot.label,
                  positionGroup: positionGroupOf(player.naturalPosition),
                  overall: player.overall,
                  stamina: player.stamina,
                  maxStamina: player.maxStamina ?? 100,
                  isDreg: player.isDreg ?? !player.classId,
                  class: player.classId || player.classLabel
                    ? {
                        id: player.classId ?? "dreg",
                        name: player.classLabel ?? "Dreg",
                        icon: player.classIcon ?? null,
                        description: "",
                      }
                    : null,
                  quirks: player.quirks ?? [],
                  trinket: player.trinketName
                    ? {
                        id: player.trinketId ?? `pitch-${player.trinketId ?? player.id}`,
                        name: player.trinketName,
                        icon: player.trinketIcon ?? "",
                        rarity: player.trinketRarity ?? "common",
                        rarityLabel: player.trinketRarity ?? "Common",
                        description: "",
                        crownBonusPct: null,
                        virtueBonus: null,
                        stressGainMult: null,
                      }
                    : null,
                  veteranStars: 0,
                  stress: player.stress ?? 0,
                  resolveState: player.resolveState ?? null,
                  wound: player.wound ?? "healthy",
                  scars: player.scars ?? 0,
                  attributes: player.attributes,
                }}
                slotCode={slot.code}
                outOfPosition={outOfPosition}
                crossGroup={crossGroup}
                selected={selected}
                yellowCards={player.yellowCards ?? 0}
                sentOff={player.sentOff ?? false}
                pulse={player.pulse ?? false}
              />
            ) : (
              <span className="arcade-pitch-empty-label">EMPTY</span>
            )}
          </button>
        );
      })}
    </div>
  );
}
