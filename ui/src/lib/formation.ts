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

export type LayoutPitchSlot = {
  index: number;
  position: string;
  line: string;
  lane: number;
};

function pitchRowKey(slot: LayoutPitchSlot, hasAttackingMid: boolean): number {
  if (slot.line === "gk") return 0;
  if (slot.line === "def") return 1;
  if (slot.line === "mid") {
    if (slot.position === "DM") return 2;
    if (slot.position === "AM") return 3;
    if ((slot.position === "AML" || slot.position === "AMR") && hasAttackingMid) return 3;
    return 2;
  }
  return 4;
}

/**
 * Shared safe-area coordinate layout for First Team and Touchline pitches.
 * Coordinates are percentages inside a padded inner pitch layer, so every
 * formation row keeps a consistent gap and edge cards stay inside the frame.
 */
export function layoutPitchSlots<T extends LayoutPitchSlot>(
  slots: T[],
): Map<number, { x: number; y: number }> {
  const hasAttackingMid = slots.some(
    (slot) => slot.line === "mid" && slot.position === "AM",
  );
  const rowKeys = [
    ...new Set(slots.map((slot) => pitchRowKey(slot, hasAttackingMid))),
  ].sort((first, second) => first - second);
  const bottom = 88;
  const top = 15;
  const rowY = new Map(
    rowKeys.map((key, index) => [
      key,
      rowKeys.length <= 1
        ? 50
        : bottom - (index / (rowKeys.length - 1)) * (bottom - top),
    ]),
  );
  const buckets = new Map<number, T[]>();
  for (const slot of slots) {
    const key = pitchRowKey(slot, hasAttackingMid);
    const list = buckets.get(key) ?? [];
    list.push(slot);
    buckets.set(key, list);
  }
  const positions = new Map<number, { x: number; y: number }>();
  for (const [key, lineSlots] of buckets) {
    const y = rowY.get(key) ?? 50;
    const sorted = [...lineSlots].sort(
      (first, second) => first.lane - second.lane || first.index - second.index,
    );
    sorted.forEach((slot, index) => {
      const x =
        sorted.length >= 4
          ? 10 + (index * 80) / Math.max(1, sorted.length - 1)
          : sorted.length === 3
            ? 16 + (index * 68) / 2
            : ((index + 1) / (sorted.length + 1)) * 100;
      positions.set(slot.index, { x, y });
    });
  }
  return positions;
}

export function positionedFormation(formation: string): PositionedFormationSlot[] {
  const slots = formationSlots(formation);
  const positions = layoutPitchSlots(slots);
  return slots.map((slot) => ({
    ...slot,
    ...(positions.get(slot.index) ?? { x: 50, y: 50 }),
  }));
}

function formationGroup(code: string): "GK" | "DEF" | "MID" | "ATT" {
  if (code === "GK") return "GK";
  if (["DC", "DL", "DR"].includes(code)) return "DEF";
  if (["DM", "MC", "AM"].includes(code)) return "MID";
  return "ATT";
}

/** Mirrors the match engine's positional fit table for formation slots. */
export function positionalFit(slotPosition: string, playerPosition: string): number {
  if (slotPosition === playerPosition) return 1;
  const expected = formationGroup(slotPosition);
  const actual = formationGroup(playerPosition);
  const base = (() => {
    if (expected === "GK" || actual === "GK") return 0;
    if (expected === "DEF" && actual === "DEF") return 0.72;
    if (expected === "DEF" && actual === "MID") return 0.52;
    if (expected === "DEF" && actual === "ATT") return 0.12;
    if (expected === "MID" && actual === "DEF") return 0.58;
    if (expected === "MID" && actual === "MID") return 0.78;
    if (expected === "MID" && actual === "ATT") return 0.6;
    if (expected === "ATT" && actual === "DEF") return 0.08;
    if (expected === "ATT" && actual === "MID") return 0.56;
    if (expected === "ATT" && actual === "ATT") return 0.8;
    return 0;
  })();
  const bump = (() => {
    const pair = `${slotPosition}:${playerPosition}`;
    if (pair === "DL:DR" || pair === "DR:DL") return 0.14;
    if (pair === "DL:AML" || pair === "DR:AMR") return 0.1;
    if (pair === "DM:DC" || pair === "DC:DM") return 0.16;
    if (pair === "MC:AM" || pair === "AM:MC") return 0.12;
    if (pair === "AML:AM" || pair === "AMR:AM") return 0.08;
    if (pair === "ST:AM") return 0.1;
    return 0;
  })();
  return Math.min(1, base + bump);
}

export type AutoPickPlayer = {
  id: number;
  position: string;
  injured?: boolean;
  currentAbility?: number;
  form?: number;
  morale?: number;
  condition?: number;
};

/**
 * Greedy best-fit XI for a formation, matching the engine's selection shape:
 * positional fit first, then ability, form, morale, and condition.
 */
export function autoPickLineup(players: AutoPickPlayer[], formation: string): number[] {
  const slots = formationSlots(formation);
  const used = new Set<number>();
  const lineup: number[] = [];
  for (const slot of slots) {
    let best: AutoPickPlayer | null = null;
    let bestScore = -1;
    for (const player of players) {
      if (used.has(player.id)) continue;
      const fit = positionalFit(slot.position, player.position);
      if (fit <= 0) continue;
      const ability = Math.max(1, Math.min(200, player.currentAbility ?? 100)) / 200;
      const form = player.form ?? 10;
      const morale = player.morale ?? 10;
      const condition = Math.max(0, Math.min(100, player.condition ?? 100));
      const formFactor = 0.9 + form / 100 + (morale - 10) / 200;
      const fitnessFactor = 0.85 + (condition / 100) * 0.15;
      const injuryFactor = player.injured ? 0.001 : 1;
      const score = (0.4 + 0.6 * ability) * fit * formFactor * fitnessFactor * injuryFactor;
      if (score > bestScore) {
        bestScore = score;
        best = player;
      }
    }
    if (!best) {
      best =
        players.find((player) => !used.has(player.id) && !player.injured) ??
        players.find((player) => !used.has(player.id)) ??
        null;
    }
    if (best) {
      used.add(best.id);
      lineup.push(best.id);
    }
  }
  return lineup;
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
