export type Position =
  | "GK"
  | "DC"
  | "DL"
  | "DR"
  | "DM"
  | "MC"
  | "ML"
  | "MR"
  | "AM"
  | "ST";

export type Player = {
  id: number;
  name: string;
  position: Position;
  age: number;
  /** Current ability, 1-200. */
  ca: number;
  /** Potential ability, 1-200. */
  pa: number;
  /** Form, 1-10. */
  form: number;
  /** Estimated value in pounds. */
  value: number;
};

const FIRST_NAMES = [
  "Alan",
  "Andrei",
  "Ben",
  "Callum",
  "Danny",
  "Darren",
  "Diego",
  "Emre",
  "Ewan",
  "Fabio",
  "Gareth",
  "Hugo",
  "Iain",
  "Jamie",
  "Jonas",
  "Kai",
  "Lars",
  "Liam",
  "Marco",
  "Mateo",
  "Niall",
  "Noah",
  "Owen",
  "Rafael",
  "Rory",
  "Sam",
  "Sergio",
  "Theo",
  "Tomas",
  "Victor",
];

const LAST_NAMES = [
  "Abbott",
  "Almeida",
  "Bennett",
  "Bianchi",
  "Campbell",
  "Costa",
  "Doyle",
  "Duarte",
  "Ellis",
  "Fischer",
  "Gallagher",
  "Hansen",
  "Hughes",
  "Jensen",
  "Keller",
  "Larsen",
  "Lindqvist",
  "Marsh",
  "Moretti",
  "Novak",
  "Okafor",
  "Pereira",
  "Quinn",
  "Ramos",
  "Rossi",
  "Santos",
  "Sinclair",
  "Sorensen",
  "Vega",
  "Walsh",
];

const POSITION_PLAN: Position[] = [
  "GK",
  "GK",
  "DR",
  "DR",
  "DC",
  "DC",
  "DC",
  "DC",
  "DL",
  "DL",
  "DM",
  "DM",
  "MC",
  "MC",
  "MC",
  "MR",
  "ML",
  "AM",
  "ST",
  "ST",
];

/** Mulberry32: small deterministic PRNG so the grid is stable across reloads. */
function createRng(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4_294_967_296;
  };
}

function estimatedValue(ca: number, age: number): number {
  const peakAge = 25;
  const ageFactor = Math.max(0.35, 1 - Math.abs(age - peakAge) * 0.055);
  const raw = Math.pow(Math.max(ca - 60, 1), 2) * 720 * ageFactor;
  return Math.round(raw / 5_000) * 5_000;
}

/** 80 players across a full squad and reserves, stable for a given seed. */
export function createSquad(count = 80, seed = 0x00f0_017e): Player[] {
  const rng = createRng(seed);
  const players: Player[] = [];
  const usedNames = new Set<string>();

  while (players.length < count) {
    const firstName = FIRST_NAMES[Math.floor(rng() * FIRST_NAMES.length)];
    const lastName = LAST_NAMES[Math.floor(rng() * LAST_NAMES.length)];
    const name = `${firstName} ${lastName}`;
    if (usedNames.has(name)) {
      continue;
    }
    usedNames.add(name);

    const id = players.length + 1;
    const position = POSITION_PLAN[(id - 1) % POSITION_PLAN.length];
    const age = 17 + Math.floor(rng() * 20);
    const ca = 72 + Math.floor(rng() * 95);
    const pa = Math.min(200, ca + Math.floor(rng() * 42));
    const form = 2 + Math.floor(rng() * 9);

    players.push({
      id,
      name,
      position,
      age,
      ca,
      pa,
      form,
      value: estimatedValue(ca, age),
    });
  }

  return players;
}

export function formatMoney(value: number): string {
  if (value >= 1_000_000) {
    return `£${(value / 1_000_000).toFixed(1)}M`;
  }
  if (value >= 1_000) {
    return `£${Math.round(value / 1_000)}K`;
  }
  return `£${value}`;
}
