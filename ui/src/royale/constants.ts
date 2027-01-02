import {
  TRIBE_THEMES,
  tribeCodeFromName,
  tribeTheme,
  type TribeTheme,
} from "./tribeThemes";

/** Display string for the standalone auto-battler mode. Rename here + sim-core GAME_TITLE. */
export const ROYALE_TITLE = "Draft Royale";

export { TRIBE_THEMES, tribeCodeFromName, tribeTheme };
export type { TribeTheme };
export type TribeStyle = TribeTheme;

/** Backwards-compatible theme lookup used by Draft Royale UI components. */
export const TRIBE_STYLES = TRIBE_THEMES;

export function tribeStyle(code: string | null | undefined): TribeStyle {
  return tribeTheme(code);
}

export type PitchPoint = { left: number; bottom: number };

/** Absolute coordinates (% of pitch) for each formation's 11 slots, index-aligned to `Formation::slots()`. */
export const PITCH_POSITIONS: Record<string, PitchPoint[]> = {
  "4-4-2": [
    { left: 50, bottom: 5 },
    { left: 11, bottom: 23 },
    { left: 37, bottom: 24 },
    { left: 63, bottom: 24 },
    { left: 89, bottom: 23 },
    { left: 12, bottom: 48 },
    { left: 37, bottom: 51 },
    { left: 63, bottom: 51 },
    { left: 88, bottom: 48 },
    { left: 36, bottom: 76 },
    { left: 64, bottom: 76 },
  ],
  "4-3-3": [
    { left: 50, bottom: 5 },
    { left: 11, bottom: 23 },
    { left: 37, bottom: 24 },
    { left: 63, bottom: 24 },
    { left: 89, bottom: 23 },
    { left: 30, bottom: 44 },
    { left: 66, bottom: 44 },
    { left: 50, bottom: 57 },
    { left: 13, bottom: 75 },
    { left: 50, bottom: 77 },
    { left: 87, bottom: 75 },
  ],
  "3-5-2": [
    { left: 50, bottom: 5 },
    { left: 26, bottom: 24 },
    { left: 50, bottom: 22 },
    { left: 74, bottom: 24 },
    { left: 9, bottom: 50 },
    { left: 91, bottom: 50 },
    { left: 33, bottom: 47 },
    { left: 67, bottom: 47 },
    { left: 50, bottom: 61 },
    { left: 37, bottom: 76 },
    { left: 63, bottom: 76 },
  ],
  "4-2-3-1": [
    { left: 50, bottom: 5 },
    { left: 11, bottom: 23 },
    { left: 37, bottom: 24 },
    { left: 63, bottom: 24 },
    { left: 89, bottom: 23 },
    { left: 34, bottom: 43 },
    { left: 66, bottom: 43 },
    { left: 12, bottom: 60 },
    { left: 50, bottom: 61 },
    { left: 88, bottom: 60 },
    { left: 50, bottom: 78 },
  ],
};

export function pitchPosition(formation: string, slotIndex: number): PitchPoint {
  const layout = PITCH_POSITIONS[formation] ?? PITCH_POSITIONS["4-4-2"];
  return layout[slotIndex] ?? { left: 50, bottom: 50 };
}

export function ordinal(value: number): string {
  const remainder = value % 100;
  if (remainder >= 11 && remainder <= 13) return `${value}th`;
  switch (value % 10) {
    case 1:
      return `${value}st`;
    case 2:
      return `${value}nd`;
    case 3:
      return `${value}rd`;
    default:
      return `${value}th`;
  }
}

export function withAlpha(hex: string, alpha: string): string {
  // Accepts #RRGGBB and appends an alpha suffix.
  return /^#[0-9a-fA-F]{6}$/.test(hex) ? `${hex}${alpha}` : hex;
}
