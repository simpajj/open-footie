import type { Attributes, PlayerSummary } from "./models";

export type SynergyKind =
  | "overlapping_flank"
  | "telepathic_link"
  | "brick_wall"
  | "midfield_engine"
  | "strike_partnership";

export const SYNERGY_LABELS: Record<SynergyKind, string> = {
  overlapping_flank: "Overlapping Flank",
  telepathic_link: "Telepathic Link",
  brick_wall: "Brick Wall",
  midfield_engine: "Midfield Engine",
  strike_partnership: "Strike Partnership",
};

export const SYNERGY_REQUIREMENTS: Record<SynergyKind, string> = {
  overlapping_flank:
    "Full-back: Pace 12+, Stamina 12+ · Wide player: Crossing 12+, Dribbling 12+",
  telepathic_link:
    "Midfielder: Vision 12+, Passing 12+ · Forward: Pace 12+, Finishing 12+",
  brick_wall: "Both centre-backs: Marking 12+, Composure 12+",
  midfield_engine: "Both midfielders: Work Rate 12+, Stamina 12+, Passing 12+",
  strike_partnership:
    "One striker: Finishing 12+, Strength 12+ · One striker: Pace 12+, Vision 12+",
};

export type EvaluatedSynergy = {
  kind: SynergyKind;
  name: string;
  slotA: number;
  slotB: number;
  playerA: number;
  playerB: number;
};

function qualifiesFlank(fullback: Attributes, wide: Attributes): boolean {
  return (
    fullback.pace >= 12 &&
    fullback.stamina >= 12 &&
    wide.crossing >= 12 &&
    wide.dribbling >= 12
  );
}

function qualifiesTelepathic(midfielder: Attributes, striker: Attributes): boolean {
  return (
    midfielder.vision >= 12 &&
    midfielder.passing >= 12 &&
    striker.pace >= 12 &&
    striker.finishing >= 12
  );
}

function qualifiesBrickWall(first: Attributes, second: Attributes): boolean {
  return (
    first.marking >= 12 &&
    first.composure >= 12 &&
    second.marking >= 12 &&
    second.composure >= 12
  );
}

function qualifiesMidfieldEngine(first: Attributes, second: Attributes): boolean {
  const engine = (attributes: Attributes) =>
    attributes.workRate >= 12 && attributes.stamina >= 12 && attributes.passing >= 12;
  return engine(first) && engine(second);
}

function qualifiesStrikePartnership(first: Attributes, second: Attributes): boolean {
  const finisher = (attributes: Attributes) =>
    attributes.finishing >= 12 && attributes.strength >= 12;
  const runner = (attributes: Attributes) =>
    attributes.pace >= 12 && attributes.vision >= 12;
  return (
    (finisher(first) && runner(second)) || (runner(first) && finisher(second))
  );
}

function pairKind(firstPosition: string, secondPosition: string): SynergyKind | null {
  if (
    (firstPosition === "DL" && secondPosition === "AML") ||
    (firstPosition === "DR" && secondPosition === "AMR")
  ) {
    return "overlapping_flank";
  }
  if (
    ((firstPosition === "MC" || firstPosition === "AM") && secondPosition === "ST") ||
    (firstPosition === "ST" && (secondPosition === "MC" || secondPosition === "AM"))
  ) {
    return "telepathic_link";
  }
  if (firstPosition === "DC" && secondPosition === "DC") {
    return "brick_wall";
  }
  if (
    (firstPosition === "MC" && secondPosition === "MC") ||
    (firstPosition === "DM" && secondPosition === "MC") ||
    (firstPosition === "MC" && secondPosition === "DM")
  ) {
    return "midfield_engine";
  }
  if (firstPosition === "ST" && secondPosition === "ST") {
    return "strike_partnership";
  }
  return null;
}

/** Mirror sim-core's qualifying synergy rules for instant hover what-ifs. */
export function evaluateSynergies(
  slotPositions: string[],
  lineup: Array<PlayerSummary | null>,
): EvaluatedSynergy[] {
  const result: EvaluatedSynergy[] = [];
  for (let first = 0; first < slotPositions.length; first += 1) {
    const firstPlayer = lineup[first];
    if (!firstPlayer) continue;
    for (let second = first + 1; second < slotPositions.length; second += 1) {
      const secondPlayer = lineup[second];
      if (!secondPlayer) continue;
      const kind = pairKind(slotPositions[first]!, slotPositions[second]!);
      if (!kind) continue;
      const firstAttrs = firstPlayer.attributes;
      const secondAttrs = secondPlayer.attributes;
      let qualifies = false;
      switch (kind) {
        case "overlapping_flank":
          qualifies = qualifiesFlank(firstAttrs, secondAttrs);
          break;
        case "telepathic_link":
          qualifies =
            (slotPositions[first] === "MC" || slotPositions[first] === "AM") &&
            slotPositions[second] === "ST"
              ? qualifiesTelepathic(firstAttrs, secondAttrs)
              : qualifiesTelepathic(secondAttrs, firstAttrs);
          break;
        case "brick_wall":
          qualifies = qualifiesBrickWall(firstAttrs, secondAttrs);
          break;
        case "midfield_engine":
          qualifies = qualifiesMidfieldEngine(firstAttrs, secondAttrs);
          break;
        case "strike_partnership":
          qualifies = qualifiesStrikePartnership(firstAttrs, secondAttrs);
          break;
      }
      if (!qualifies) continue;
      result.push({
        kind,
        name: SYNERGY_LABELS[kind],
        slotA: first,
        slotB: second,
        playerA: firstPlayer.id,
        playerB: secondPlayer.id,
      });
    }
  }
  return result;
}

export type SynergyDelta = {
  text: string;
  tone: "positive" | "negative" | "mixed" | "neutral";
};

function kindCounts(synergies: EvaluatedSynergy[]): Map<SynergyKind, number> {
  const counts = new Map<SynergyKind, number>();
  for (const synergy of synergies) {
    counts.set(synergy.kind, (counts.get(synergy.kind) ?? 0) + 1);
  }
  return counts;
}

export function describeSynergyDelta(
  current: EvaluatedSynergy[],
  hypothetical: EvaluatedSynergy[],
): SynergyDelta {
  const before = kindCounts(current);
  const after = kindCounts(hypothetical);
  const added: SynergyKind[] = [];
  const broken: SynergyKind[] = [];
  for (const synergy of hypothetical) {
    const have = before.get(synergy.kind) ?? 0;
    const now = after.get(synergy.kind) ?? 0;
    if (now > have && !added.includes(synergy.kind)) added.push(synergy.kind);
  }
  for (const synergy of current) {
    const have = before.get(synergy.kind) ?? 0;
    const now = after.get(synergy.kind) ?? 0;
    if (now < have && !broken.includes(synergy.kind)) broken.push(synergy.kind);
  }
  if (added.length === 0 && broken.length === 0) {
    return { text: "No synergy change", tone: "neutral" };
  }
  const addedText =
    added.length === 1
      ? `+1 Synergy: ${SYNERGY_LABELS[added[0]!]}`
      : `+${added.length} Synergies: ${added.map((kind) => SYNERGY_LABELS[kind]).join(", ")}`;
  const brokenText =
    broken.length === 1
      ? `Breaks: ${SYNERGY_LABELS[broken[0]!]}`
      : `Breaks: ${broken.map((kind) => SYNERGY_LABELS[kind]).join(", ")}`;
  if (added.length > 0 && broken.length === 0) {
    return { text: addedText, tone: "positive" };
  }
  if (broken.length > 0 && added.length === 0) {
    return { text: brokenText, tone: "negative" };
  }
  return { text: `${brokenText} · ${addedText}`, tone: "mixed" };
}

/** Short label for a player-attribute row in the what-if preview. */
export function familiarityDeltaLabel(
  tier: string | null | undefined,
  multiplier: number | null | undefined,
): { label: string; percent: number; tone: "natural" | "secondary" | "out" } {
  const percent = Math.round((multiplier ?? 1) * 100);
  if (tier === "natural") {
    return { label: `Natural ${percent}%`, percent, tone: "natural" };
  }
  if (tier === "secondary") {
    return { label: `Secondary ${percent}%`, percent, tone: "secondary" };
  }
  if (tier === "adjacent") {
    return { label: `Adjacent ${percent}%`, percent, tone: "secondary" };
  }
  return { label: `Out of pos ${percent}%`, percent, tone: "out" };
}
