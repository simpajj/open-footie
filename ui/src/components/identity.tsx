import { cn } from "../lib/format";
import type { IdentityFit } from "../lib/models";

export function IdentityFitBadge({
  fit,
  className,
  showNeutral = false,
}: {
  fit: IdentityFit | null | undefined;
  className?: string;
  showNeutral?: boolean;
}) {
  if (!fit) return null;
  if (fit.tier === "neutral" && !showNeutral) return null;
  const tone =
    fit.tier === "strong_fit"
      ? "border-emerald-400/35 bg-emerald-400/10 text-emerald-300"
      : fit.tier === "good_fit"
        ? "border-sky-400/30 bg-sky-400/10 text-sky-300"
        : "border-line bg-ink-800 text-muted";
  const title =
    fit.reasons.length > 0 ? `${fit.tierLabel} — ${fit.reasons.join(" · ")}` : fit.tierLabel;
  return (
    <span
      title={title}
      className={cn(
        "inline-flex h-[20px] shrink-0 items-center whitespace-nowrap rounded border px-1.5 text-[12px] font-semibold",
        tone,
        className,
      )}
    >
      {fit.tierLabel}
    </span>
  );
}

export const AXIS_META = [
  {
    key: "possession",
    label: "Possession",
    left: "Direct / transitional",
    right: "Territorial control",
  },
  {
    key: "pressing",
    label: "Pressing",
    left: "Deep compact block",
    right: "Aggressive high press",
  },
  {
    key: "tempo",
    label: "Tempo",
    left: "Patient / structured",
    right: "Relentless / vertical",
  },
  {
    key: "attackingRisk",
    label: "Attacking risk",
    left: "Measured / pragmatic",
    right: "Front-foot / aggressive",
  },
] as const;

export type AxisKey = (typeof AXIS_META)[number]["key"];
