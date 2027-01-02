import type { CSSProperties } from "react";

export type TribeIconKind =
  | "slashes"
  | "passing"
  | "chevrons"
  | "pillars"
  | "hazard"
  | "star"
  | "brick"
  | "wing"
  | "neutral";

export type KitPatternKind =
  | "sash"
  | "pinstripes"
  | "chevron"
  | "center_stripe"
  | "yoke"
  | "star_fade"
  | "hoops"
  | "side_panels"
  | "plain";

export type TribeTheme = {
  code: string;
  short: string;
  label: string;
  /** Primary tribe accent (border, pill, icon, kit base). */
  color: string;
  /** Supporting accent for kit panels, patterns, and two-tone tribes. */
  secondaryColor: string;
  icon: TribeIconKind;
  kit: KitPatternKind;
  /** Low-opacity pure-CSS background pattern for cards. */
  pattern: CSSProperties;
};

function rgba(hex: string, alpha: number): string {
  const value = hex.replace("#", "");
  const r = Number.parseInt(value.slice(0, 2), 16);
  const g = Number.parseInt(value.slice(2, 4), 16);
  const b = Number.parseInt(value.slice(4, 6), 16);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

function patternFor(
  code: string,
  color: string,
  secondary: string,
): CSSProperties {
  const c = (alpha: number) => rgba(color, alpha);
  const s = (alpha: number) => rgba(secondary, alpha);
  switch (code) {
    case "gegenpress":
      return {
        backgroundImage: `repeating-linear-gradient(115deg, transparent 0 9px, ${c(
          0.1,
        )} 9px 12px, transparent 12px 25px), repeating-linear-gradient(115deg, transparent 0 19px, ${c(
          0.05,
        )} 19px 20px, transparent 20px 33px)`,
      };
    case "tiki_taka":
      return {
        backgroundImage: `radial-gradient(circle at 4px 4px, ${c(
          0.12,
        )} 1.4px, transparent 1.7px), linear-gradient(45deg, transparent 46%, ${c(
          0.055,
        )} 47% 53%, transparent 54%), linear-gradient(-45deg, transparent 46%, ${c(
          0.055,
        )} 47% 53%, transparent 54%)`,
        backgroundSize: "18px 18px",
      };
    case "counter_punchers":
      return {
        backgroundImage: `linear-gradient(135deg, transparent 0 42%, ${c(
          0.1,
        )} 42% 52%, transparent 52% 72%, ${c(
          0.055,
        )} 72% 82%, transparent 82%), linear-gradient(45deg, transparent 0 42%, ${c(
          0.075,
        )} 42% 52%, transparent 52% 72%, ${c(
          0.045,
        )} 72% 82%, transparent 82%)`,
        backgroundSize: "28px 18px",
      };
    case "set_piece_giants":
      return {
        backgroundImage: `repeating-linear-gradient(90deg, transparent 0 13px, ${c(
          0.09,
        )} 13px 21px, transparent 21px 34px), repeating-linear-gradient(90deg, transparent 0 4px, ${c(
          0.05,
        )} 4px 5px, transparent 5px 34px)`,
      };
    case "shithousers":
      return {
        backgroundImage: `repeating-linear-gradient(135deg, ${c(
          0.085,
        )} 0 7px, transparent 7px 17px, ${c(
          0.04,
        )} 17px 20px, transparent 20px 30px)`,
      };
    case "wonderkids":
      return {
        backgroundImage: `radial-gradient(circle at 50% 76%, ${c(
          0.16,
        )}, transparent 58%), repeating-conic-gradient(from 0deg at 50% 76%, ${c(
          0.065,
        )} 0deg 6deg, transparent 6deg 18deg)`,
      };
    case "catenaccio":
      return {
        backgroundImage: `linear-gradient(${c(
          0.085,
        )} 1px, transparent 1px), linear-gradient(90deg, ${c(
          0.085,
        )} 1px, transparent 1px), linear-gradient(90deg, transparent 0 21px, ${c(
          0.045,
        )} 21px 22px, transparent 22px 44px)`,
        backgroundSize: "44px 22px",
        backgroundPosition: "0 0, 0 0, 0 11px",
      };
    case "wing_play":
      return {
        backgroundImage: `repeating-radial-gradient(circle at 0% 50%, transparent 0 22px, ${c(
          0.09,
        )} 22px 25px, transparent 25px 38px), repeating-radial-gradient(circle at 100% 50%, transparent 0 22px, ${s(
          0.08,
        )} 22px 25px, transparent 25px 40px)`,
      };
    case "neutral":
    default:
      return {
        backgroundImage: `linear-gradient(145deg, ${c(
          0.08,
        )}, transparent 55%), linear-gradient(180deg, rgba(255,255,255,0.025), transparent)`,
      };
  }
}

function theme(
  code: string,
  short: string,
  label: string,
  color: string,
  secondaryColor: string,
  icon: TribeIconKind,
  kit: KitPatternKind,
): TribeTheme {
  return {
    code,
    short,
    label,
    color,
    secondaryColor,
    icon,
    kit,
    pattern: patternFor(code, color, secondaryColor),
  };
}

/** Central visual identity table for the 8 Tactical Tribes plus Neutral. */
export const TRIBE_THEMES: Record<string, TribeTheme> = {
  gegenpress: theme(
    "gegenpress",
    "GEG",
    "Gegenpress",
    "#14b8a6",
    "#5eead4",
    "slashes",
    "sash",
  ),
  tiki_taka: theme(
    "tiki_taka",
    "TIK",
    "Tiki-Taka",
    "#38bdf8",
    "#7dd3fc",
    "passing",
    "pinstripes",
  ),
  counter_punchers: theme(
    "counter_punchers",
    "CNT",
    "Counter-Punchers",
    "#f59e0b",
    "#fde68a",
    "chevrons",
    "chevron",
  ),
  set_piece_giants: theme(
    "set_piece_giants",
    "SPG",
    "Set-Piece Giants",
    "#c9854f",
    "#f0b27a",
    "pillars",
    "center_stripe",
  ),
  shithousers: theme(
    "shithousers",
    "SHIT",
    "Shithousers",
    "#ef4444",
    "#fca5a5",
    "hazard",
    "yoke",
  ),
  wonderkids: theme(
    "wonderkids",
    "WON",
    "Wonderkids",
    "#a78bfa",
    "#d8b4fe",
    "star",
    "star_fade",
  ),
  catenaccio: theme(
    "catenaccio",
    "CAT",
    "Catenaccio",
    "#94a3b8",
    "#cbd5e1",
    "brick",
    "hoops",
  ),
  wing_play: theme(
    "wing_play",
    "WNG",
    "Wing Play",
    "#22d3ee",
    "#a3e635",
    "wing",
    "side_panels",
  ),
  neutral: theme(
    "neutral",
    "NEU",
    "Neutral",
    "#8a94a3",
    "#cbd5e1",
    "neutral",
    "plain",
  ),
};

const THEME_BY_LABEL: Record<string, TribeTheme> = Object.fromEntries(
  Object.values(TRIBE_THEMES).map((entry) => [entry.label, entry]),
);

export function tribeTheme(codeOrName: string | null | undefined): TribeTheme {
  if (!codeOrName) return TRIBE_THEMES.neutral;
  return (
    TRIBE_THEMES[codeOrName] ?? THEME_BY_LABEL[codeOrName] ?? TRIBE_THEMES.neutral
  );
}

export function tribeCodeFromName(name: string | null | undefined): string | null {
  if (!name) return null;
  return THEME_BY_LABEL[name]?.code ?? null;
}
