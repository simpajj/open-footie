/**
 * Central user-facing naming and copy layer for Chaos Mode (formerly Casino Mode).
 *
 * The simulation, persistence, DTO field names, and Tauri commands remain
 * untouched. Every string that reaches the player passes through this module so
 * the mode can be renamed in one place and backend-provided copy can be
 * re-voiced with grim bloodsport / tavern terminology.
 */

export const MODE_TITLE = "Chaos Mode";
export const MODE_TAGLINE = "Floodlights in the Abyss";
export const MODE_SUBTITLE = "Cursed relics · Dread adversaries · The abyss watching back";

export const TERMS = {
  mode: MODE_TITLE,
  currency: "Crowns",
  currencyOne: "Crown",
  lives: "Torches",
  livesOne: "Torch",
  shop: "The Tavern",
  payouts: "The Spoils",
  omenWire: "The Omen Wire",
  fury: "Fury",
  bloodMoon: "Blood Moon",
  contracts: "Tavern Contracts",
  bloodAltar: "The Blood Altar",
  relicForge: "Relic Forge",
  surgeonsTable: "Surgeon's Table",
  fieldTriage: "Field Triage",
  laudanum: "Laudanum",
  codex: "Codex",
  hallOfFame: "Hall of Fame",
} as const;

type CopyRule = [RegExp, string];

/**
 * Ordered phrase replacements applied to all player-facing copy. Longer and
 * more specific phrases must come before their shorter roots.
 */
const COPY_RULES: CopyRule[] = [
  // Mode & branded locations
  [/Casino Shop/gi, "The Tavern"],
  [/Casino Champion/gi, "Chaos Champion"],
  [/Casino Mode/gi, MODE_TITLE],
  [/RNGezus Arena/gi, "The Abyss"],
  [/RNGezus/gi, "The Omen"],
  [/RNG/gi, "OMEN"],
  [/Casino/gi, "Chaos"],

  // Shops, altars, and named stations
  [/Mystery Player Packs/gi, "Tavern Contracts"],
  [/Mystery Packs/gi, "Tavern Contracts"],
  [/Mystery Pack/gi, "Tavern Contract"],
  [/Targeted Stat Clinic/gi, "Surgeon's Table"],
  [/Stat Clinic/gi, "Surgeon's Table"],
  [/Perk Upgrade Terminal/gi, "Relic Forge"],
  [/Mutation Wheel/gi, "The Blood Altar"],
  [/Insured Spin/gi, "Warded Ritual"],
  [/Cleanse Curse/gi, "Purge Affliction"],
  [/Curse Cleansed/gi, "Affliction Purged"],
  [/CURSE CLEANSED/g, "AFFLICTION PURGED"],
  [/Medical Hearts/gi, "Laudanum"],
  [/Medical Heart/gi, "Laudanum"],
  [/Clean Sheet Vault/gi, "Clean Sheet Reliquary"],

  // Currency, lives, escalation
  [/\bChips\b/g, "Crowns"],
  [/\bchips\b/g, "crowns"],
  [/\bCHIPS\b/g, "CROWNS"],
  [/\bChip\b/g, "Crown"],
  [/\bchip\b/g, "crown"],
  [/\bCHIP\b/g, "CROWN"],
  [/\bHearts\b/g, "Torches"],
  [/\bhearts\b/g, "torches"],
  [/\bHEARTS\b/g, "TORCHES"],
  [/\bHeart\b/g, "Torch"],
  [/\bheart\b/g, "torch"],
  [/\bHEART\b/g, "TORCH"],
  [/Fever Time/gi, "Blood Moon"],
  [/FEVER TIME/g, "BLOOD MOON"],
  [/mini-Fever/gi, "Blood Moon"],
  [/Fever/gi, "Blood Moon"],
  [/FEVER/g, "BLOOD MOON"],
  [/\bCOMBO\b/g, "FURY"],
  [/\bCombo\b/g, "Fury"],
  [/\bcombo\b/g, "fury"],
  [/\bCombos\b/g, "Furies"],
  [/\bcombos\b/g, "furies"],

  // Tavern / gambling jargon
  [/Tiki-Taka Jackpot/gi, "Tiki-Taka Rite"],
  [/Aimbot Protocol/gi, "Unerring Rite"],
  [/Bronze Pack/gi, "Cutthroats"],
  [/Gold Pack/gi, "Veterans"],
  [/Mythic Pack/gi, "Accursed Legends"],
  [/Shop Reroll/gi, "Tavern Reroll"],
  [/every shop\b/gi, "every tavern visit"],
  [/Shop prices/gi, "Tavern prices"],
  [/\bShop\b/g, "Tavern"],
  [/\bshop\b/g, "tavern"],
  [/High-Rollers/gi, "High-Stakes"],
  [/High Roller/gi, "High Stakes"],
  [/high roller/gi, "high stakes"],
  [/high-roller/gi, "high-stakes"],
  [/House Edge/gi, "Abyss Edge"],
  [/The house always wins\./gi, "The abyss always collects."],
  [/House Always Wins/gi, "The Abyss Always Collects"],
  [/Jackpot/gi, "Windfall"],
  [/JACKPOT/g, "WINDFALL"],
  [/Loaded Dice/gi, "Crooked Fate"],
  [/Golden Touch/gi, "Gilded Touch"],
  [/Card Shark/gi, "Card Cutthroat"],
  [/Lucky Saves/gi, "Warded Saves"],
  [/Greed Mode/gi, "Crown Hunger"],
  [/GREED MODE/g, "CROWN HUNGER"],

  // Opponent roster flavour
  [/Neon Nomads/gi, "Ashen Nomads"],
  [/Wildcard Wanderers/gi, "Gallows Wanderers"],

  // Additional backend perk/callout phrasing
  [/HEADER NUKE/gi, "HEADER RUIN"],
  [/LUCKY SAVE/gi, "WARDED SAVE"],
  [/CASH RAIN/gi, "CROWN RAIN"],
  [/GOAL PAYOUT/gi, "CROWN TITHE"],
  [/REF BRIBED/gi, "CORRUPT OFFICIAL"],
  [/ignites the arena/gi, "ignites the abyss"],
];

/** Re-voice any player-facing string (including DTO-sourced copy). */
export function grimCopy(value: string | null | undefined): string {
  if (value === null || value === undefined) return "";
  let text = String(value);
  for (const [pattern, replacement] of COPY_RULES) {
    text = text.replace(pattern, replacement);
  }
  // Strip leftover emoji glyphs / variation selectors from backend callout titles.
  text = text.replace(/[\p{Extended_Pictographic}\uFE0F\u200D]/gu, "");
  return text.replace(/\s{2,}/g, " ").trim();
}

export function chaosError(cause: unknown): string {
  if (cause instanceof Error) return grimCopy(cause.message);
  return grimCopy(String(cause));
}

export function torchesPhrase(count: number): string {
  return `${count} Torch${count === 1 ? "" : "es"}`;
}

export function torchesRemainingLabel(count: number): string {
  return `${torchesPhrase(count)} Remaining`;
}

/** "Match 7 / 15" -> "Match 7"; leaves "Endless #2" untouched. */
export function shortMatchLabel(label: string): string {
  return grimCopy(label).replace(/\s*\/\s*15\b/, "");
}

const PACK_TITLES: Record<string, string> = {
  bronze: "Cutthroats",
  gold: "Veterans",
  mythic: "Accursed Legends",
};

const PACK_SUBTITLES: Record<string, string> = {
  bronze: "BRONZE TAVERN CONTRACT",
  gold: "GOLD TAVERN CONTRACT",
  mythic: "MYTHIC TAVERN CONTRACT",
};

const PACK_SIGILS: Record<string, string> = {
  bronze: "†",
  gold: "⚔",
  mythic: "☠",
};

export function contractTitle(tier: string): string {
  return PACK_TITLES[tier.toLowerCase()] ?? "Tavern Contract";
}

export function contractSubtitle(tier: string): string {
  return PACK_SUBTITLES[tier.toLowerCase()] ?? "SELLSWORDS";
}

export function contractSigil(tier: string): string {
  return PACK_SIGILS[tier.toLowerCase()] ?? "◆";
}

const MODIFIER_NAMES: Record<string, string> = {
  hyper_mode: "HYPER MODE",
  high_stakes: "HIGH STAKES",
  greed_mode: "CROWN HUNGER",
  chaos_overdrive: "CHAOS OVERDRIVE",
  no_safety_net: "NO SAFETY NET",
};

const MODIFIER_SIGILS: Record<string, string> = {
  hyper_mode: "‡",
  high_stakes: "☠",
  greed_mode: "♛",
  chaos_overdrive: "✦",
  no_safety_net: "†",
};

export function modifierName(id: string, fallback?: string): string {
  return grimCopy(fallback ?? MODIFIER_NAMES[id] ?? id.replaceAll("_", " ").toUpperCase());
}

export function modifierSigil(id: string): string {
  return MODIFIER_SIGILS[id] ?? "◆";
}

const GLYPH_RULES: Array<[string, string]> = [
  ["🎰", "☠"],
  ["🎡", "☠"],
  ["🎲", "✦"],
  ["💸", "♛"],
  ["💰", "♛"],
  ["🪙", "♛"],
  ["👑", "♛"],
  ["🏆", "♛"],
  ["💎", "✦"],
  ["🥳", "☠"],
  ["🎁", "†"],
  ["🧼", "†"],
  ["🧬", "✦"],
  ["🌪️", "✦"],
  ["🌪", "✦"],
  ["⚡", "‡"],
  ["🔥", "†"],
  ["🛡️", "◈"],
  ["🛡", "◈"],
  ["🧪", "✚"],
  ["💉", "✚"],
  ["🩸", "†"],
  ["🟥", "▮"],
  ["🟨", "▮"],
  ["🟣", "●"],
  ["🔫", "☠"],
  ["🦴", "✕"],
  ["🧱", "▦"],
  ["🏰", "♜"],
  ["🗼", "♜"],
  ["🫁", "◉"],
  ["🐺", "☾"],
  ["🧊", "❄"],
  ["🚀", "➤"],
  ["💥", "✦"],
  ["🎯", "◎"],
  ["🔄", "↻"],
  ["🔁", "↻"],
  ["🪑", "▣"],
  ["🔐", "▣"],
  ["🌱", "❖"],
  ["🧤", "◈"],
  ["👻", "☠"],
  ["🧛", "☠"],
  ["📣", "◈"],
  ["🥅", "□"],
  ["♾️", "∞"],
  ["♾", "∞"],
  ["💀", "☠"],
  ["🗡️", "†"],
  ["🗡", "†"],
  ["🎩", "♛"],
  ["🔗", "⛓"],
  ["🤝", "◈"],
  ["🕯️", "†"],
  ["🕯", "†"],
  ["⛓️", "⛓"],
  ["⛓", "⛓"],
  ["🎓", "✦"],
  ["🧿", "◎"],
  ["🪓", "†"],
  ["🗿", "▣"],
  ["🪆", "✚"],
  ["🐎", "➤"],
  ["🦏", "♜"],
  ["🩸", "†"],
  ["🦵", "†"],
  ["👢", "◣"],
  ["🥾", "◣"],
  ["🎽", "▤"],
  ["⌛", "◷"],
  ["📯", "♪"],
  ["🩹", "✚"],
  ["☠️", "☠"],
  ["🔔", "◉"],
  ["🎭", "◎"],
  ["📜", "▤"],
  ["⚗️", "✚"],
  ["⚗", "✚"],
  ["👑", "♛"],
  ["🫀", "◉"],
  ["🔪", "†"],
  ["📕", "▣"],
  ["🎖️", "♛"],
  ["🎖", "♛"],
  ["⚽", "●"],
  ["🐍", "✕"],
  ["😰", "◌"],
  ["🌬️", "≈"],
  ["🌬", "≈"],
  ["⚔️", "⚔"],
  ["🛡️", "🛡"],
  ["🗡️", "‡"],
  ["🪙", "♛"],
];

/** Turn backend DTO emoji icons into monochrome grim sigils. */
export function chaosGlyph(icon: string | null | undefined): string {
  if (!icon) return "";
  let out = String(icon);
  for (const [from, to] of GLYPH_RULES) {
    out = out.split(from).join(to);
  }
  out = out.replace(/[\uFE0F\u200D]/gu, "");
  return out.trim();
}
