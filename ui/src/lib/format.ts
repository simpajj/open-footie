export function formatMoney(value: number): string {
  const absolute = Math.abs(value);
  if (absolute >= 1_000_000_000) {
    return `${value < 0 ? "-" : ""}£${(absolute / 1_000_000_000).toFixed(2)}B`;
  }
  if (absolute >= 1_000_000) {
    return `${value < 0 ? "-" : ""}£${(absolute / 1_000_000).toFixed(1)}M`;
  }
  if (absolute >= 1_000) {
    return `${value < 0 ? "-" : ""}£${Math.round(absolute / 1_000)}K`;
  }
  return `${value < 0 ? "-" : ""}£${absolute}`;
}

export function formatCompactMoney(value: number): string {
  const absolute = Math.abs(value);
  if (absolute >= 1_000_000) {
    return `${value < 0 ? "-" : ""}£${(absolute / 1_000_000).toFixed(2)}m`;
  }
  if (absolute >= 1_000) {
    return `${value < 0 ? "-" : ""}£${Math.round(absolute / 1_000)}k`;
  }
  return `${value < 0 ? "-" : ""}£${absolute}`;
}

const MONTHS = [
  "Jan",
  "Feb",
  "Mar",
  "Apr",
  "May",
  "Jun",
  "Jul",
  "Aug",
  "Sep",
  "Oct",
  "Nov",
  "Dec",
] as const;

/** Format an ISO date without letting the local timezone shift the day. */
export function formatDate(iso: string): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso);
  if (!match) return iso;
  const year = match[1];
  const month = MONTHS[Number(match[2]) - 1] ?? match[2];
  const day = match[3];
  return `${day} ${month} ${year}`;
}

export function formatShortDate(iso: string): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso);
  if (!match) return iso;
  const month = MONTHS[Number(match[2]) - 1] ?? match[2];
  return `${match[3]} ${month}`;
}

export function positionClass(group: string): string {
  switch (group) {
    case "GK":
      return "border-gold/40 bg-gold/10 text-gold";
    case "DEF":
      return "border-info/40 bg-info/10 text-info";
    case "MID":
      return "border-mint/35 bg-mint/10 text-mint";
    case "ATT":
      return "border-warn/40 bg-warn/10 text-warn";
    default:
      return "border-line bg-ink-850 text-muted";
  }
}

export function attributeClass(value: number): string {
  if (value >= 18) return "text-mint font-semibold";
  if (value >= 15) return "text-gold font-semibold";
  if (value >= 10) return "text-paper";
  return "text-faint";
}

export function attributeBarClass(value: number): string {
  if (value >= 18) return "bg-mint";
  if (value >= 15) return "bg-gold";
  if (value >= 10) return "bg-[#9fb6a6]";
  return "bg-[#3d5145]";
}

export function conditionClass(value: number): string {
  if (value >= 82) return "bg-mint";
  if (value >= 65) return "bg-[#b8d47a]";
  if (value >= 45) return "bg-gold";
  if (value >= 28) return "bg-warn";
  return "bg-danger";
}

export function conditionTextClass(value: number): string {
  if (value >= 82) return "text-mint";
  if (value >= 65) return "text-[#c6dd8c]";
  if (value >= 45) return "text-gold";
  if (value >= 28) return "text-warn";
  return "text-danger";
}

export function moraleSymbol(value: number): string {
  if (value >= 16) return "▲";
  if (value >= 12) return "●";
  if (value >= 8) return "◆";
  return "▼";
}

export function moraleClass(value: number): string {
  if (value >= 16) return "text-mint";
  if (value >= 12) return "text-[#c6dd8c]";
  if (value >= 8) return "text-gold";
  return "text-danger";
}

export function moraleLabel(value: number): string {
  if (value >= 17) return "Delighted";
  if (value >= 14) return "Confident";
  if (value >= 11) return "Okay";
  if (value >= 8) return "Uneasy";
  if (value >= 5) return "Unhappy";
  return "Furious";
}

export function ratingClass(rating: number): string {
  if (rating >= 8.2) return "text-mint font-semibold";
  if (rating >= 7.2) return "text-paper font-semibold";
  if (rating >= 6.5) return "text-gold";
  if (rating > 0) return "text-danger";
  return "text-faint";
}

export function formResultClass(result: string): string {
  switch (result) {
    case "W":
      return "border-mint/45 bg-mint/15 text-mint";
    case "D":
      return "border-line bg-ink-800 text-muted";
    case "L":
      return "border-danger/45 bg-danger/15 text-danger";
    default:
      return "border-line bg-ink-850 text-faint";
  }
}

export function sortLabel(value: number): string {
  if (value > 0) return `+${value}`;
  return String(value);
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

export function cn(...values: Array<string | false | null | undefined>): string {
  return values.filter(Boolean).join(" ");
}
