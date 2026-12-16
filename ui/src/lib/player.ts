import type {
  Attributes,
  PlayerSummary,
  PositionFamiliarity,
  Squad,
} from "./models";

export type Familiarity = "natural" | "accomplished" | "out";

const EXACT_KEYS: Record<string, Array<keyof Attributes>> = {
  GK: ["goalkeeping", "decisions", "composure", "strength", "leadership"],
  DC: ["tackling", "marking", "strength", "decisions", "pace"],
  DL: ["tackling", "marking", "crossing", "stamina", "pace"],
  DR: ["tackling", "marking", "crossing", "stamina", "pace"],
  DM: ["tackling", "marking", "passing", "decisions", "stamina"],
  MC: ["passing", "vision", "decisions", "stamina", "workRate"],
  AM: ["passing", "vision", "dribbling", "composure", "decisions"],
  AML: ["dribbling", "crossing", "pace", "finishing", "composure"],
  AMR: ["dribbling", "crossing", "pace", "finishing", "composure"],
  ST: ["finishing", "composure", "dribbling", "pace", "strength"],
};

const GROUP_KEYS: Record<string, Array<keyof Attributes>> = {
  GK: EXACT_KEYS.GK!,
  DEF: ["tackling", "marking", "strength", "decisions", "pace"],
  MID: ["passing", "vision", "stamina", "decisions", "workRate"],
  ATT: ["finishing", "dribbling", "pace", "composure", "crossing"],
};

export const ATTRIBUTE_LABELS: Record<keyof Attributes, string> = {
  finishing: "Finishing",
  passing: "Passing",
  dribbling: "Dribbling",
  tackling: "Tackling",
  marking: "Marking",
  crossing: "Crossing",
  goalkeeping: "Goalkeeping",
  decisions: "Decisions",
  vision: "Vision",
  composure: "Composure",
  workRate: "Work rate",
  leadership: "Leadership",
  pace: "Pace",
  stamina: "Stamina",
  strength: "Strength",
};

/** The four or five attributes that matter most for a primary position. */
export function keyAttributes(player: PlayerSummary): Array<keyof Attributes> {
  return EXACT_KEYS[player.position] ?? GROUP_KEYS[player.positionGroup] ?? GROUP_KEYS.MID!;
}

export function isKeyAttribute(player: PlayerSummary, key: keyof Attributes): boolean {
  return keyAttributes(player).includes(key);
}

/** Deterministic presentation data. It never feeds simulation or contracts. */
export function preferredFoot(player: PlayerSummary): "Left" | "Right" | "Either" {
  if (player.id % 17 === 0) return "Either";
  const leftSide = player.position === "DL" || player.position === "AML" || player.position === "DM";
  const rightSide = player.position === "DR" || player.position === "AMR";
  if (leftSide && player.id % 3 !== 0) return "Left";
  if (rightSide && player.id % 4 === 0) return "Left";
  return player.id % 5 === 0 ? "Left" : "Right";
}

export function secondaryPositions(player: PlayerSummary): string[] {
  return player.secondaryPositions ?? [];
}

/** Look up the backend-computed familiarity for a player in a formation slot. */
export function familiarityForSlot(
  player: PlayerSummary,
  slotPosition: string,
): PositionFamiliarity | null {
  return player.familiarityProfile?.find((entry) => entry.slot === slotPosition) ?? null;
}

export function familiarityRingForTier(tier: string | null | undefined): string {
  if (tier === "natural") return "border-emerald-400/80";
  if (tier === "secondary" || tier === "adjacent") return "border-amber-400/80";
  return "border-red-400/80";
}

export function familiarityPillTone(
  tier: string | null | undefined,
): "emerald" | "amber" | "red" {
  if (tier === "natural") return "emerald";
  if (tier === "secondary" || tier === "adjacent") return "amber";
  return "red";
}

export function squadRole(player: PlayerSummary, squad: Squad | null): string {
  if (!squad) {
    if (player.age <= 21 && player.currentAbility < 110) return "Prospect";
    if (player.currentAbility >= 150) return "Key player";
    if (player.currentAbility >= 125) return "First team";
    if (player.currentAbility >= 95) return "Rotation";
    return "Backup";
  }
  const teammates = [...squad.players].sort(
    (first, second) => second.currentAbility - first.currentAbility,
  );
  const rank = teammates.findIndex((entry) => entry.id === player.id);
  if (player.starter) {
    return rank < 3 ? "Key player" : "First team";
  }
  if (player.age <= 21 && rank >= 8) return "Prospect";
  if (rank < 11) return "First team";
  if (rank < 16) return "Rotation";
  return "Backup";
}

export function lastFiveRatings(player: PlayerSummary): number[] {
  const count = Math.min(5, player.apps);
  if (count <= 0) return [];
  const averageRating = player.averageRating ?? 0;
  const average =
    averageRating > 0 ? averageRating : 6.1 + (player.form - 10) * 0.05;
  let hash = (player.id * 2654435761) >>> 0;
  const ratings: number[] = [];
  for (let index = 0; index < count; index += 1) {
    hash = (hash * 1664525 + 1013904223) >>> 0;
    const spread = ((hash % 150) / 100 - 0.62) * 1.25;
    const formTilt = (player.form - 10) * 0.035 * (index / Math.max(1, count - 1));
    const value = Math.min(10, Math.max(3.2, average + spread + formTilt));
    ratings.push(Math.round(value * 10) / 10);
  }
  return ratings;
}

const ADJACENT = new Set([
  "DL:AML",
  "AML:DL",
  "DR:AMR",
  "AMR:DR",
  "DC:DM",
  "DM:DC",
  "MC:AM",
  "AM:MC",
  "AM:ST",
  "ST:AM",
  "DM:MC",
  "MC:DM",
  "MC:AML",
  "AML:MC",
  "MC:AMR",
  "AMR:MC",
  "DM:AM",
  "AM:DM",
]);

export function familiarity(slotPosition: string, playerPosition: string): Familiarity {
  if (slotPosition === playerPosition) return "natural";
  if (ADJACENT.has(`${playerPosition}:${slotPosition}`)) return "accomplished";
  const groupOf = (code: string) => {
    if (code === "GK") return "GK";
    if (["DC", "DL", "DR"].includes(code)) return "DEF";
    if (["DM", "MC", "AM"].includes(code)) return "MID";
    return "ATT";
  };
  const slotGroup = groupOf(slotPosition);
  const playerGroup = groupOf(playerPosition);
  if (slotGroup === playerGroup) return "accomplished";
  if (slotGroup === "GK" || playerGroup === "GK") return "out";
  if (
    (slotGroup === "DEF" && playerGroup === "MID") ||
    (slotGroup === "MID" && playerGroup === "DEF") ||
    (slotGroup === "MID" && playerGroup === "ATT") ||
    (slotGroup === "ATT" && playerGroup === "MID")
  ) {
    return "accomplished";
  }
  return "out";
}

export function familiarityLabel(value: Familiarity): string {
  switch (value) {
    case "natural":
      return "Natural";
    case "accomplished":
      return "Accomplished";
    default:
      return "Out of position";
  }
}

export function familiarityRing(value: Familiarity): string {
  switch (value) {
    case "natural":
      return "border-emerald-400/80";
    case "accomplished":
      return "border-amber-400/80";
    default:
      return "border-red-400/80";
  }
}

export function compatibilityScore(
  slotPosition: string,
  player: PlayerSummary,
): number {
  const familiarity = familiarityForSlot(player, slotPosition);
  return (familiarity?.multiplier ?? 0) * 1000 + player.currentAbility;
}
