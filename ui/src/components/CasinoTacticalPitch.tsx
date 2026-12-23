import { cn } from "../lib/format";

export type FormationSlotLayout = {
  index: number;
  code: string;
  label: string;
  x: number;
  y: number;
};

const LAYOUTS: Record<string, FormationSlotLayout[]> = {
  "4-4-2": [
    { index: 0, code: "GK", label: "Goalkeeper", x: 50, y: 90 },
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
    { index: 0, code: "GK", label: "Goalkeeper", x: 50, y: 90 },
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
    { index: 0, code: "GK", label: "Goalkeeper", x: 50, y: 90 },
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
    { index: 0, code: "GK", label: "Goalkeeper", x: 50, y: 90 },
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
  return LAYOUTS[formation] ?? LAYOUTS["4-4-2"];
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
  classIcon?: string | null;
  classLabel?: string | null;
  wound?: string | null;
  stress?: number | null;
  trinketIcon?: string | null;
  yellowCards?: number;
  sentOff?: boolean;
};

export function CasinoTacticalPitch({
  formation,
  players,
  selectedSlotIndex = null,
  selectedPlayerId = null,
  onSelectSlot,
  onSelectPlayer,
  className,
}: {
  formation: string;
  players: TacticalPitchPlayer[];
  selectedSlotIndex?: number | null;
  selectedPlayerId?: number | null;
  onSelectSlot?: (slotIndex: number) => void;
  onSelectPlayer?: (slotIndex: number, playerId: number) => void;
  className?: string;
}) {
  const slots = getFormationSlots(formation);
  return (
    <div className={cn("arcade-pitch", className)}>
      <div className="arcade-pitch-halfway" />
      <div className="arcade-pitch-circle" />
      <div className="arcade-pitch-box arcade-pitch-box-top" />
      <div className="arcade-pitch-box arcade-pitch-box-bottom" />
      <div className="arcade-pitch-formation arcade-display">{formation}</div>
      {slots.map((slot) => {
        const player = players.find((entry) => entry.slotIndex === slot.index) ?? null;
        const outOfPosition = player !== null && player.naturalPosition !== slot.code;
        const crossGroup =
          outOfPosition &&
          positionGroupOf(player.naturalPosition) !== positionGroupOf(slot.code);
        const selected =
          selectedSlotIndex === slot.index ||
          (player !== null && selectedPlayerId === player.id);
        const staminaPct = player
          ? Math.max(
              0,
              Math.min(
                100,
                ((player.stamina ?? 0) / Math.max(1, player.maxStamina ?? 100)) * 100,
              ),
            )
          : 0;
        return (
          <button
            key={slot.index}
            type="button"
            className={cn(
              "arcade-pitch-node",
              selected && "arcade-pitch-node-selected",
              !player && "arcade-pitch-node-empty",
            )}
            style={{ left: `${slot.x}%`, top: `${slot.y}%` }}
            title={
              player
                ? `${slot.code} · ${player.name} · OVR ${player.overall}${
                    outOfPosition ? ` · natural ${player.naturalPosition}` : ""
                  }`
                : `${slot.code} · Empty slot`
            }
            onClick={() => {
              onSelectSlot?.(slot.index);
              if (player) onSelectPlayer?.(slot.index, player.id);
            }}
          >
            <span className="flex items-center justify-between gap-1">
              <span className="arcade-pitch-slot">{slot.code}</span>
              {outOfPosition && player ? (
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
            {player ? (
              <>
                <span className="arcade-pitch-name">{player.name}</span>
                <span className="mt-0.5 flex items-center justify-between gap-1">
                  <span className="arcade-pitch-ovr">{player.overall}</span>
                  <span className="arcade-pitch-bar">
                    <span
                      className={cn(
                        "block h-full",
                        player.wound === "wounded"
                          ? "bg-[#C92A35]"
                          : staminaPct >= 65
                            ? "bg-[#4C8074]"
                            : staminaPct >= 40
                              ? "bg-[#B8873D]"
                              : "bg-[#C92A35]",
                      )}
                      style={{ width: `${staminaPct}%` }}
                    />
                  </span>
                </span>
                <span className="mt-1 flex min-h-[16px] flex-wrap items-center justify-center gap-1 text-[10px]">
                  {player.classIcon ? (
                    <span title={player.classLabel ?? undefined}>{player.classIcon}</span>
                  ) : null}
                  {player.trinketIcon ? <span>{player.trinketIcon}</span> : null}
                  {player.wound === "wounded" ? <span title="Death's Door">☠</span> : null}
                  {player.wound === "battered" ? <span title="Battered">🩹</span> : null}
                  {typeof player.stress === "number" && player.stress >= 50 ? (
                    <span className={player.stress >= 80 ? "text-[#C92A35]" : "text-[#B8873D]"}>
                      {player.stress}
                    </span>
                  ) : null}
                  {(player.yellowCards ?? 0) > 0 ? (
                    <span className="inline-flex items-center gap-0.5">
                      {Array.from({ length: Math.min(2, player.yellowCards ?? 0) }, (_, index) => (
                        <span
                          key={index}
                          className="inline-block h-[11px] w-[8px] border border-[#B8873D]/80 bg-[#DBA74E]"
                        />
                      ))}
                    </span>
                  ) : null}
                  {player.sentOff ? (
                    <span className="arcade-pitch-oop arcade-pitch-oop-red">OUT</span>
                  ) : null}
                </span>
              </>
            ) : (
              <span className="arcade-pitch-empty-label">EMPTY</span>
            )}
          </button>
        );
      })}
    </div>
  );
}
