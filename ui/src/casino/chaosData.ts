import type {
  CasinoArchetype,
  CasinoBloodBond,
  CasinoFallen,
  CasinoPlayer,
  CasinoTrinket,
  LivePlayer,
} from "../lib/models";

export type CasinoAttributes = CasinoPlayer["attributes"];

export type ChaosClassMeta = {
  id: string;
  name: string;
  group: "GK" | "DEF" | "MID" | "ATT";
  glyph: string;
  accent: "steel" | "brass" | "crimson" | "amethyst" | "verdigris";
  description: string;
};

export const CHAOS_CLASSES: Record<string, ChaosClassMeta> = {
  ironclad: {
    id: "ironclad",
    name: "Ironclad",
    group: "GK",
    glyph: "◈",
    accent: "steel",
    description: "Saves clear -6 Stress from the backline and briefly boosts DEF Marking.",
  },
  hex_keeper: {
    id: "hex_keeper",
    name: "Hex-Keeper",
    group: "GK",
    glyph: "◎",
    accent: "amethyst",
    description:
      "Slashes opponent 1v1 and penalty finishing and hexes missed shots.",
  },
  butcher: {
    id: "butcher",
    name: "Butcher",
    group: "DEF",
    glyph: "†",
    accent: "crimson",
    description:
      "Bone-crunching tackles shred target stamina and raise knock chance; slight foul uptick.",
  },
  sentinel: {
    id: "sentinel",
    name: "Sentinel",
    group: "DEF",
    glyph: "◈",
    accent: "steel",
    description:
      "Blocks shots and intercepts lethal blows aimed at adjacent Wounded teammates.",
  },
  marauder: {
    id: "marauder",
    name: "Marauder",
    group: "DEF",
    glyph: "☾",
    accent: "brass",
    description: "Overlapping transition bursts boost wing and cross xG.",
  },
  puppeteer: {
    id: "puppeteer",
    name: "Puppeteer",
    group: "MID",
    glyph: "✚",
    accent: "amethyst",
    description:
      "Key passes grant the shooter +3 Finishing and Composure on that chance.",
  },
  flagellant: {
    id: "flagellant",
    name: "Flagellant",
    group: "MID",
    glyph: "⛓",
    accent: "crimson",
    description:
      "Burns extra stamina each tick to dominate midfield and thrives at 50+ Stress.",
  },
  saboteur: {
    id: "saboteur",
    name: "Saboteur",
    group: "MID",
    glyph: "‡",
    accent: "verdigris",
    description:
      "Baits fouls and cards while pushing rival stars into errors.",
  },
  executioner: {
    id: "executioner",
    name: "Executioner",
    group: "ATT",
    glyph: "⚔",
    accent: "crimson",
    description:
      "Heavy bonus xG against fatigued (<60% stamina) or shaken defences.",
  },
  highwayman: {
    id: "highwayman",
    name: "Highwayman",
    group: "ATT",
    glyph: "➤",
    accent: "steel",
    description: "Lethal pace and ruthless counter-attack conversion.",
  },
  juggernaut: {
    id: "juggernaut",
    name: "Juggernaut",
    group: "ATT",
    glyph: "♜",
    accent: "brass",
    description:
      "Dominant aerial and set-piece conversion with knockdown assists.",
  },
  vessel: {
    id: "vessel",
    name: "Vessel",
    group: "ATT",
    glyph: "✦",
    accent: "amethyst",
    description:
      "Fragile prodigy. Gains +1 to two key attributes after every match survived on the pitch.",
  },
};

const CLASS_BY_NAME: Record<string, string> = Object.fromEntries(
  Object.values(CHAOS_CLASSES).map((entry) => [entry.name.toLowerCase(), entry.id]),
);

/** Accept a backend code or display name and return a canonical class id. */
export function normalizeClassId(
  input: string | null | undefined,
  fallbackName?: string | null,
): string | null {
  if (input) {
    const key = input.toLowerCase().trim().replace(/[\s-]+/g, "_");
    if (CHAOS_CLASSES[key]) return key;
    const byName = CLASS_BY_NAME[input.toLowerCase().trim()];
    if (byName) return byName;
  }
  if (fallbackName) {
    const byName = CLASS_BY_NAME[fallbackName.toLowerCase().trim()];
    if (byName) return byName;
  }
  return null;
}

export function classMeta(input: string | null | undefined): ChaosClassMeta | null {
  const id = normalizeClassId(input);
  return id ? CHAOS_CLASSES[id] ?? null : null;
}

export const DREG_CREST = {
  id: "dreg",
  name: "Dreg",
  group: "DREG",
  glyph: "✕",
  accent: "steel" as const,
  description: "Unblooded conscript. Dregs carry no Class until awakened at the Blood Altar.",
};

export const BOND_BONUS: Record<
  string,
  { short: string; exact: string; tone: "brass" | "crimson" | "amethyst" | "verdigris" }
> = {
  guillotine: {
    short: "+6% team xG",
    exact: "+6% team xG and sharper key-pass executions",
    tone: "brass",
  },
  iron_abattoir: {
    short: "+8% defence",
    exact: "+8% defence, harder tackles, and stronger shot blocks",
    tone: "crimson",
  },
  gallows_cross: {
    short: "+8% crossing xG",
    exact: "+8% crossing and set-piece xG, with dominant headers",
    tone: "brass",
  },
  inquisition: {
    short: "+5% control · +15% foul pressure",
    exact: "+5% team control and +15% opponent foul and card pressure",
    tone: "amethyst",
  },
  sworn_brethren: {
    short: "+4% ATK/DEF · +5% Virtue",
    exact: "+4% attack and defence, +5% Virtue, -10% Stress gain",
    tone: "verdigris",
  },
};

export function bondBonus(kind: string): { short: string; exact: string; tone: string } {
  return (
    BOND_BONUS[kind] ?? {
      short: "Blood link active",
      exact: "Adjacent sworn allies harden one another under the floodlights",
      tone: "brass",
    }
  );
}

export type GuildCaptain = {
  name: string;
  age: number;
  classId: string;
  trinketId: string;
};

export const GUILD_CAPTAINS: Record<string, GuildCaptain> = {
  penal_legion: {
    name: "Verek Chain-Born",
    age: 29,
    classId: "butcher",
    trinketId: "iron_shinpads",
  },
  fallen_academy: {
    name: "Elowen Ashquill",
    age: 27,
    classId: "puppeteer",
    trinketId: "pocket_watch",
  },
  iron_brotherhood: {
    name: "Bastion Ironvow",
    age: 31,
    classId: "sentinel",
    trinketId: "gravekeepers_bell",
  },
  blood_cult: {
    name: "Mirelle Bloodhymn",
    age: 26,
    classId: "flagellant",
    trinketId: "bloodied_bandage",
  },
  gilded_mercenaries: {
    name: "Castor Giltblade",
    age: 28,
    classId: "highwayman",
    trinketId: "lucky_boots",
  },
  watchmen: {
    name: "Sable Nightward",
    age: 33,
    classId: "ironclad",
    trinketId: "brass_whistle",
  },
};

const CAPTAIN_BY_CLASS: Record<string, GuildCaptain> = Object.fromEntries(
  Object.values(GUILD_CAPTAINS).map((captain) => [captain.classId, captain]),
);

export function guildCaptain(archetype: CasinoArchetype): GuildCaptain {
  const known = GUILD_CAPTAINS[archetype.id];
  if (known) return known;
  // Legacy guild ids: match the starter class to its canonical guild captain.
  const classId = normalizeClassId(archetype.starterClass, archetype.starterClassName);
  if (classId && CAPTAIN_BY_CLASS[classId]) return CAPTAIN_BY_CLASS[classId]!;
  return {
    name: `${archetype.name} Captain`,
    age: 28,
    classId: classId ?? "butcher",
    trinketId: archetype.starterTrinket,
  };
}

export function guildCaptainId(archetypeId: string): number {
  let total = 7000;
  for (let index = 0; index < archetypeId.length; index += 1) {
    total = total * 31 + archetypeId.charCodeAt(index);
  }
  return (total % 9000) + 1000;
}

const TRINKET_ID_BY_NAME: Record<string, string> = {
  "Iron Shinpads": "iron_shinpads",
  "Lucky Boots": "lucky_boots",
  "Leather Gloves": "leather_gloves",
  "Rusted Cleats": "rusted_cleats",
  Bandolier: "bandolier",
  "Pocket Watch": "pocket_watch",
  "Brass Whistle": "brass_whistle",
  "Ragged Charm": "ragged_charm",
  "Bloodied Bandage": "bloodied_bandage",
  "Cursed Cleats": "cursed_cleats",
  "Gravekeeper's Bell": "gravekeepers_bell",
  "Jester's Mask": "jesters_mask",
  "Warden's Ledger": "wardens_ledger",
  "Bone Dice": "bone_dice",
  "Reliquary Flask": "reliquary_flask",
  "Executioner's Hood": "executioners_hood",
  "Crown of Thorns": "crown_of_thorns",
  "Heart of the Pitch": "heart_of_the_pitch",
  "Guillotine Blade": "guillotine_blade",
  "Martyr's Chains": "martyrs_chains",
  "Wolfsblood Vial": "wolfsblood_vial",
  "Saint's Vertebrae": "saints_vertebrae",
  "Abyssal Ledger": "abyssal_ledger",
  "Torchbearer's Ember": "torchbearers_ember",
};

export function trinketIdFromName(name: string | null | undefined): string | null {
  if (!name) return null;
  if (TRINKET_ID_BY_NAME[name]) return TRINKET_ID_BY_NAME[name]!;
  const lowered = name.toLowerCase();
  for (const [label, id] of Object.entries(TRINKET_ID_BY_NAME)) {
    if (label.toLowerCase() === lowered) return id;
  }
  return null;
}

export type AttrKey = keyof CasinoAttributes;

export const ATTRIBUTE_LABELS: Record<AttrKey, string> = {
  finishing: "FIN",
  passing: "PAS",
  dribbling: "DRI",
  tackling: "TAC",
  marking: "MAR",
  crossing: "CRO",
  goalkeeping: "GK",
  decisions: "DEC",
  vision: "VIS",
  composure: "COM",
  workRate: "WOR",
  leadership: "LEA",
  pace: "PAC",
  stamina: "STA",
  strength: "STR",
};

const POSITION_CORE_ATTRIBUTES: Record<string, AttrKey[]> = {
  GK: ["goalkeeping", "decisions", "composure", "leadership"],
  DC: ["tackling", "marking", "strength", "decisions"],
  DL: ["tackling", "crossing", "pace", "marking"],
  DR: ["tackling", "crossing", "pace", "marking"],
  WBL: ["crossing", "pace", "stamina", "tackling"],
  WBR: ["crossing", "pace", "stamina", "tackling"],
  DM: ["tackling", "marking", "passing", "strength"],
  MC: ["passing", "vision", "stamina", "decisions"],
  AM: ["passing", "vision", "dribbling", "composure"],
  AML: ["pace", "dribbling", "crossing", "finishing"],
  AMR: ["pace", "dribbling", "crossing", "finishing"],
  LW: ["pace", "dribbling", "crossing", "finishing"],
  RW: ["pace", "dribbling", "crossing", "finishing"],
  ST: ["finishing", "pace", "composure", "strength"],
};

export function positionCoreAttributes(
  position: string | null | undefined,
  group?: string | null,
): AttrKey[] {
  const code = (position ?? "").toUpperCase();
  if (POSITION_CORE_ATTRIBUTES[code]) return POSITION_CORE_ATTRIBUTES[code]!;
  if (group === "GK") return POSITION_CORE_ATTRIBUTES.GK!;
  if (group === "DEF") return POSITION_CORE_ATTRIBUTES.DC!;
  if (group === "MID") return POSITION_CORE_ATTRIBUTES.MC!;
  if (group === "ATT") return POSITION_CORE_ATTRIBUTES.ST!;
  return ["finishing", "passing", "pace", "composure"];
}

export type PortraitSubjectLike = {
  id: number;
  name: string;
  nation?: string | null;
  age?: number | null;
  classId?: string | null;
  className?: string | null;
  isDreg?: boolean;
  scars?: number;
  wound?: string | null;
  resolveState?: string | null;
};

export function portraitSubjectFromPlayer(player: CasinoPlayer): PortraitSubjectLike {
  return {
    id: player.id,
    name: player.name,
    nation: player.nation,
    age: player.age,
    classId: normalizeClassId(player.class?.id, player.class?.name),
    className: player.class?.name ?? null,
    isDreg: player.isDreg,
    scars: player.scars,
    wound: player.wound,
    resolveState: player.resolveState,
  };
}

export function portraitSubjectFromLive(player: LivePlayer): PortraitSubjectLike {
  const classId = normalizeClassId(player.chaosClass);
  return {
    id: player.id,
    name: player.name,
    nation: "Abyss",
    age: 27,
    classId,
    className: player.chaosClass,
    isDreg: !classId,
    scars: 0,
    wound: player.chaosWound ?? "healthy",
    resolveState: null,
  };
}

export function portraitSubjectFromFallen(fallen: CasinoFallen): PortraitSubjectLike {
  const classId = normalizeClassId(fallen.className);
  return {
    id: fallen.playerId,
    name: fallen.name,
    nation: "Abyss",
    age: 27,
    classId,
    className: fallen.className,
    isDreg: !classId,
    scars: Math.max(1, fallen.veteranStars + 1),
    wound: "healthy",
    resolveState: null,
  };
}

export type ChaosCardPlayer = {
  id: number;
  name: string;
  age?: number | null;
  nation?: string | null;
  position: string;
  positionLabel?: string | null;
  positionGroup?: string | null;
  overall: number;
  stamina?: number | null;
  maxStamina?: number | null;
  isStarter?: boolean;
  isDreg?: boolean;
  class?: {
    id: string;
    name: string;
    icon?: string | null;
    group?: string | null;
    description: string;
  } | null;
  quirks?: Array<{
    id: string;
    name: string;
    icon?: string | null;
    description: string;
    positive: boolean;
  }>;
  trinket?: CasinoTrinket | null;
  veteranStars?: number;
  stress?: number;
  resolveState?: string | null;
  resolveLabel?: string | null;
  wound?: string | null;
  woundLabel?: string | null;
  scars?: number;
  matchesSurvived?: number;
  attributes?: CasinoAttributes;
};

export function livePlayerToCardPlayer(player: LivePlayer): ChaosCardPlayer {
  const classId = normalizeClassId(player.chaosClass);
  const meta = classId ? CHAOS_CLASSES[classId] : null;
  return {
    id: player.id,
    name: player.name,
    age: 27,
    nation: "Abyss",
    position: player.position,
    positionLabel: player.positionLabel,
    positionGroup: player.positionGroup,
    overall: player.overall ?? 0,
    stamina: player.stamina ?? 0,
    maxStamina: 100,
    isStarter: player.onPitch,
    isDreg: !classId,
    class: meta
      ? {
          id: meta.id,
          name: meta.name,
          icon: meta.glyph,
          group: meta.group,
          description: meta.description,
        }
      : null,
    quirks: [],
    trinket: player.chaosTrinket
      ? {
          id: trinketIdFromName(player.chaosTrinket) ?? "ragged_charm",
          name: player.chaosTrinket,
          icon: "◈",
          rarity: "rare",
          rarityLabel: "Equipped",
          description: "Carried into the dark.",
          crownBonusPct: null,
          virtueBonus: null,
          stressGainMult: null,
        }
      : null,
    veteranStars: 0,
    stress: player.chaosStress ?? 0,
    resolveState: null,
    resolveLabel: null,
    wound: player.chaosWound ?? "healthy",
    woundLabel: player.chaosWound ?? "Healthy",
    scars: 0,
    matchesSurvived: 0,
    attributes: undefined,
  };
}

export function bondLines(bond: CasinoBloodBond): number[][] {
  const slots = bond.slotIndices;
  if (slots.length < 2) return [];
  if (bond.kind === "sworn_brethren") {
    const ordered = [...slots].sort((a, b) => a - b);
    const lines: number[][] = [];
    for (let index = 0; index < ordered.length - 1; index += 1) {
      lines.push([ordered[index]!, ordered[index + 1]!]);
    }
    return lines;
  }
  if (slots.length === 2) return [[slots[0]!, slots[1]!]];
  return [];
}

export function tierLabel(tier: number): string {
  switch (tier) {
    case 0:
      return "RUSTED IRON";
    case 1:
      return "FORGED STEEL";
    case 2:
      return "TEMPERED STEEL";
    case 3:
      return "TARNISHED BRASS";
    default:
      return "ABYSSAL RELIC";
  }
}
