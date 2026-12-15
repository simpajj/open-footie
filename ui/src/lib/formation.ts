import { familiarity } from "./player";

export type FormationCode = "4-4-2" | "4-3-3" | "3-5-2" | "4-2-3-1";
export type FormationLine = "gk" | "def" | "mid" | "att";

export type FormationSlotDef = {
  index: number;
  position: string;
  line: FormationLine;
  lane: number;
};

export type PositionedFormationSlot = FormationSlotDef & {
  x: number;
  y: number;
};

export const FORMATION_CODES: readonly FormationCode[] = [
  "4-4-2",
  "4-3-3",
  "3-5-2",
  "4-2-3-1",
];

type SlotSeed = Omit<FormationSlotDef, "index">;

const SLOTS: Record<FormationCode, SlotSeed[]> = {
  "4-4-2": [
    { position: "GK", line: "gk", lane: 1 },
    { position: "DL", line: "def", lane: 0 },
    { position: "DC", line: "def", lane: 1 },
    { position: "DC", line: "def", lane: 1 },
    { position: "DR", line: "def", lane: 2 },
    { position: "AML", line: "mid", lane: 0 },
    { position: "MC", line: "mid", lane: 1 },
    { position: "MC", line: "mid", lane: 1 },
    { position: "AMR", line: "mid", lane: 2 },
    { position: "ST", line: "att", lane: 1 },
    { position: "ST", line: "att", lane: 1 },
  ],
  "4-3-3": [
    { position: "GK", line: "gk", lane: 1 },
    { position: "DL", line: "def", lane: 0 },
    { position: "DC", line: "def", lane: 1 },
    { position: "DC", line: "def", lane: 1 },
    { position: "DR", line: "def", lane: 2 },
    { position: "MC", line: "mid", lane: 1 },
    { position: "MC", line: "mid", lane: 1 },
    { position: "AM", line: "mid", lane: 1 },
    { position: "AML", line: "att", lane: 0 },
    { position: "ST", line: "att", lane: 1 },
    { position: "AMR", line: "att", lane: 2 },
  ],
  "3-5-2": [
    { position: "GK", line: "gk", lane: 1 },
    { position: "DC", line: "def", lane: 1 },
    { position: "DC", line: "def", lane: 1 },
    { position: "DC", line: "def", lane: 1 },
    { position: "DL", line: "mid", lane: 0 },
    { position: "DR", line: "mid", lane: 2 },
    { position: "MC", line: "mid", lane: 1 },
    { position: "MC", line: "mid", lane: 1 },
    { position: "AM", line: "mid", lane: 1 },
    { position: "ST", line: "att", lane: 1 },
    { position: "ST", line: "att", lane: 1 },
  ],
  "4-2-3-1": [
    { position: "GK", line: "gk", lane: 1 },
    { position: "DL", line: "def", lane: 0 },
    { position: "DC", line: "def", lane: 1 },
    { position: "DC", line: "def", lane: 1 },
    { position: "DR", line: "def", lane: 2 },
    { position: "DM", line: "mid", lane: 1 },
    { position: "DM", line: "mid", lane: 1 },
    { position: "AML", line: "mid", lane: 0 },
    { position: "AM", line: "mid", lane: 1 },
    { position: "AMR", line: "mid", lane: 2 },
    { position: "ST", line: "att", lane: 1 },
  ],
};

export function formationSlots(formation: string): FormationSlotDef[] {
  const code = (FORMATION_CODES as readonly string[]).includes(formation)
    ? (formation as FormationCode)
    : "4-4-2";
  return SLOTS[code].map((slot, index) => ({ ...slot, index }));
}

function slotY(slot: FormationSlotDef, hasAttackingMid: boolean): number {
  if (slot.line === "gk") return 86;
  if (slot.line === "def") return 66;
  if (slot.line === "att") {
    return slot.position === "ST" ? 20 : 27;
  }
  if (slot.position === "DM") return 54;
  if (slot.position === "AM") return 36;
  if (slot.position === "AML" || slot.position === "AMR") {
    return hasAttackingMid ? 42 : 48;
  }
  return 48;
}

export function positionedFormation(formation: string): PositionedFormationSlot[] {
  const slots = formationSlots(formation);
  const hasAttackingMid = slots.some((slot) => slot.line === "mid" && slot.position === "AM");
  const buckets = new Map<string, FormationSlotDef[]>();
  for (const slot of slots) {
    const y = slotY(slot, hasAttackingMid);
    const key = `${slot.line}:${y}`;
    const list = buckets.get(key) ?? [];
    list.push(slot);
    buckets.set(key, list);
  }
  const positions = new Map<number, { x: number; y: number }>();
  for (const lineSlots of buckets.values()) {
    const sorted = [...lineSlots].sort(
      (first, second) => first.lane - second.lane || first.index - second.index,
    );
    sorted.forEach((slot, index) => {
      const x =
        sorted.length >= 4
          ? 12 + (index * 76) / Math.max(1, sorted.length - 1)
          : ((index + 1) / (sorted.length + 1)) * 100;
      positions.set(slot.index, { x, y: slotY(slot, hasAttackingMid) });
    });
  }
  return slots.map((slot) => ({
    ...slot,
    ...(positions.get(slot.index) ?? { x: 50, y: 50 }),
  }));
}

export type AssignedFormationSlot<T> = {
  slot: PositionedFormationSlot;
  player: T | null;
};

/**
 * Assign live players to formation slots by natural-position fit. The match
 * engine keeps lineup membership separate from formation, so this keeps the
 * touchline pitch honest after formation changes or substitutions.
 */
export function assignPlayersToFormation<T extends { position: string }>(
  players: T[],
  formation: string,
): Array<AssignedFormationSlot<T>> {
  const slots = positionedFormation(formation);
  const available = [...players];
  return slots.map((slot) => {
    let bestIndex = -1;
    let bestScore = -1;
    available.forEach((player, index) => {
      const fit = familiarity(slot.position, player.position);
      const fitScore = fit === "natural" ? 3 : fit === "accomplished" ? 2 : 1;
      const exactBonus = player.position === slot.position ? 0.5 : 0;
      const score = fitScore + exactBonus;
      if (score > bestScore) {
        bestScore = score;
        bestIndex = index;
      }
    });
    const player = bestIndex >= 0 ? available.splice(bestIndex, 1)[0] ?? null : null;
    return { slot, player };
  });
}

const POSITION_ORDER: Record<string, number> = {
  GK: 0,
  SW: 9,
  DL: 10,
  DC: 11,
  DR: 12,
  WB: 13,
  DM: 20,
  ML: 21,
  MC: 22,
  MR: 23,
  AM: 24,
  AML: 25,
  AMR: 26,
  ST: 30,
};

export function positionOrder(position: string): number {
  if (position in POSITION_ORDER) return POSITION_ORDER[position]!;
  if (["GK"].includes(position)) return 0;
  if (["DC", "DL", "DR", "SW", "WB"].includes(position)) return 10;
  if (["DM", "MC", "ML", "MR", "AM", "AML", "AMR"].includes(position)) return 20;
  return 30;
}

/** Sort a team list `GK -> DEF -> MID -> ATT`, never alphabetically. */
export function sortPlayersByPosition<T extends { position: string; name: string }>(
  players: T[],
): T[] {
  return [...players].sort(
    (first, second) =>
      positionOrder(first.position) - positionOrder(second.position) ||
      first.position.localeCompare(second.position) ||
      first.name.localeCompare(second.name),
  );
}
