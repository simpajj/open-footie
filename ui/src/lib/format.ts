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
  if (absolute >= 1_000_000_000) {
    return `${value < 0 ? "-" : ""}£${(absolute / 1_000_000_000).toFixed(1)}b`;
  }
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

export function formatWeekday(iso: string): string {
  const date = new Date(`${iso.slice(0, 10)}T12:00:00`);
  if (Number.isNaN(date.getTime())) return "";
  return ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][date.getDay()] ?? "";
}

export function positionClass(group: string): string {
  switch (group) {
    case "GK":
      return "border-amber-400/30 bg-amber-400/10 text-amber-300";
    case "DEF":
      return "border-sky-400/25 bg-sky-400/10 text-sky-300";
    case "MID":
      return "border-emerald-400/25 bg-emerald-400/10 text-emerald-300";
    case "ATT":
      return "border-orange-400/25 bg-orange-400/10 text-orange-300";
    default:
      return "border-line bg-ink-800 text-muted";
  }
}

/** 1–9 muted, 10–13 off-white, 14–16 amber, 17–20 emerald. */
export function attributeClass(value: number): string {
  if (value >= 17) return "text-emerald-500 font-semibold";
  if (value >= 14) return "text-amber-500 font-medium";
  if (value >= 10) return "text-slate-200";
  return "text-slate-500";
}

export function attributeBarClass(value: number): string {
  if (value >= 17) return "bg-emerald-500";
  if (value >= 14) return "bg-amber-500";
  if (value >= 10) return "bg-slate-300";
  return "bg-slate-500/60";
}

export function attributeTier(value: number): 1 | 2 | 3 | 4 {
  if (value >= 17) return 4;
  if (value >= 14) return 3;
  if (value >= 10) return 2;
  return 1;
}

export function conditionClass(value: number): string {
  if (value >= 80) return "bg-emerald-500";
  if (value >= 62) return "bg-lime-400";
  if (value >= 45) return "bg-amber-400";
  if (value >= 28) return "bg-orange-500";
  return "bg-red-500";
}

export function conditionTextClass(value: number): string {
  if (value >= 80) return "text-emerald-400";
  if (value >= 62) return "text-lime-300";
  if (value >= 45) return "text-amber-400";
  if (value >= 28) return "text-orange-400";
  return "text-red-400";
}

export function moraleSymbol(value: number): string {
  if (value >= 16) return "▲";
  if (value >= 12) return "●";
  if (value >= 8) return "◆";
  return "▼";
}

export function moraleClass(value: number): string {
  if (value >= 16) return "text-emerald-400";
  if (value >= 12) return "text-lime-300";
  if (value >= 8) return "text-amber-400";
  return "text-red-400";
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
  if (rating >= 8.2) return "text-emerald-400 font-semibold";
  if (rating >= 7.2) return "text-slate-100 font-medium";
  if (rating >= 6.5) return "text-amber-400";
  if (rating > 0) return "text-red-400";
  return "text-faint";
}

export function formValueClass(value: number): string {
  if (value >= 15) return "border-emerald-400/30 bg-emerald-400/10 text-emerald-300";
  if (value >= 10) return "border-amber-400/30 bg-amber-400/10 text-amber-300";
  return "border-red-400/30 bg-red-400/10 text-red-300";
}

export function formResultClass(result: string): string {
  switch (result) {
    case "W":
      return "border-emerald-400/30 bg-emerald-400/12 text-emerald-300";
    case "D":
      return "border-line bg-ink-800 text-muted";
    case "L":
      return "border-red-400/30 bg-red-400/12 text-red-300";
    default:
      return "border-line bg-ink-800 text-faint";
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

export function daysBetween(fromIso: string, toIso: string): number {
  const from = new Date(`${fromIso.slice(0, 10)}T00:00:00Z`).getTime();
  const to = new Date(`${toIso.slice(0, 10)}T00:00:00Z`).getTime();
  if (Number.isNaN(from) || Number.isNaN(to)) return 0;
  return Math.max(0, Math.round((to - from) / 86_400_000));
}

export function cn(...values: Array<string | false | null | undefined>): string {
  return values.filter(Boolean).join(" ");
}
