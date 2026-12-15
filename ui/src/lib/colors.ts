export function parseHexColor(value: string): [number, number, number] | null {
  const match = /^#?([0-9a-f]{6})$/i.exec(value.trim());
  if (!match) return null;
  const digits = match[1]!;
  return [
    Number.parseInt(digits.slice(0, 2), 16),
    Number.parseInt(digits.slice(2, 4), 16),
    Number.parseInt(digits.slice(4, 6), 16),
  ];
}

function channelLuminance(channel: number): number {
  const value = channel / 255;
  return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
}

export function relativeLuminance(color: string): number {
  const rgb = parseHexColor(color);
  if (!rgb) return 0;
  return (
    0.2126 * channelLuminance(rgb[0]) +
    0.7152 * channelLuminance(rgb[1]) +
    0.0722 * channelLuminance(rgb[2])
  );
}

export function contrastRatio(first: string, second: string): number {
  const firstLuminance = relativeLuminance(first);
  const secondLuminance = relativeLuminance(second);
  const lighter = Math.max(firstLuminance, secondLuminance);
  const darker = Math.min(firstLuminance, secondLuminance);
  return (lighter + 0.05) / (darker + 0.05);
}

/** Pick black or white for maximum legibility on a single background. */
export function readableTextColor(background: string): string {
  return relativeLuminance(background) > 0.36 ? "#111827" : "#F8FAFC";
}

/**
 * Pick a motif/trim foreground that stays visible over both the primary and
 * secondary base colours, preferring the club's secondary colour when it is
 * contrast-safe enough.
 */
export function contrastSafeForeground(primary: string, secondary: string): string {
  const candidates = [secondary, "#FFFFFF", "#111827"];
  let best = candidates[1]!;
  let bestScore = -1;
  for (const candidate of candidates) {
    const score = Math.min(contrastRatio(candidate, primary), contrastRatio(candidate, secondary));
    if (score > bestScore + 0.05) {
      best = candidate;
      bestScore = score;
    }
  }
  if (bestScore >= 2.6) return best;
  return readableTextColor(primary);
}

export function mixHexColor(first: string, second: string, amount: number): string {
  const a = parseHexColor(first);
  const b = parseHexColor(second);
  if (!a || !b) return first;
  const t = Math.max(0, Math.min(1, amount));
  const channels = a.map((value, index) =>
    Math.round(value + (b[index]! - value) * t)
      .toString(16)
      .padStart(2, "0"),
  );
  return `#${channels.join("").toUpperCase()}`;
}

/**
 * Keep the club's secondary colour for badge patterns when it is visible, and
 * otherwise lift or darken it until it separates cleanly from the primary base.
 */
export function contrastSafePatternColor(
  background: string,
  preferred: string,
  minimumRatio = 2.2,
): string {
  if (contrastRatio(preferred, background) >= minimumRatio) return preferred;
  const candidates = [
    preferred,
    mixHexColor(preferred, "#FFFFFF", 0.45),
    mixHexColor(preferred, "#FFFFFF", 0.7),
    mixHexColor(preferred, "#000000", 0.35),
    mixHexColor(preferred, "#000000", 0.6),
    "#FFFFFF",
    "#111827",
  ];
  let best = "#FFFFFF";
  let bestRatio = contrastRatio(best, background);
  for (const candidate of candidates) {
    const ratio = contrastRatio(candidate, background);
    if (ratio > bestRatio) {
      best = candidate;
      bestRatio = ratio;
    }
  }
  return best;
}

/** Opposite light/dark ink used as a halo around a motif. */
export function haloColorFor(foreground: string): string {
  return relativeLuminance(foreground) > 0.36 ? "#111827" : "#F8FAFC";
}
