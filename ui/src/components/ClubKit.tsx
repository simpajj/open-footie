import { useId } from "react";

import type { KitPatternView } from "../bindings";
import { contrastSafeForeground, contrastRatio } from "../lib/colors";

export type ClubKitSize = "sm" | "md" | "lg";

export const CLUB_KIT_SIZES: Record<ClubKitSize, number> = {
  sm: 34,
  md: 52,
  lg: 72,
};

export type ClubKitProps = {
  primaryColor: string;
  secondaryColor: string;
  pattern: KitPatternView;
  size?: ClubKitSize;
  label?: string;
  className?: string;
};

const SHIRT_PATH =
  "M23 8 L14 12 L6 24 L13.5 31.5 L19 26.5 V57 H45 V26.5 L50.5 31.5 L58 24 L50 12 L41 8 C38.5 12.5 35.5 14.5 32 14.5 C28.5 14.5 25.5 12.5 23 8 Z";

const LEFT_SLEEVE_PATH =
  "M6 24 L14 12 L23 8 L21.5 17 L18.5 27 L13.5 31.5 Z";
const RIGHT_SLEEVE_PATH =
  "M58 24 L50 12 L41 8 L42.5 17 L45.5 27 L50.5 31.5 Z";

function Pattern({
  pattern,
  secondaryColor,
}: {
  pattern: KitPatternView;
  secondaryColor: string;
}) {
  switch (pattern) {
    case "solid":
      return null;
    case "stripes":
      return (
        <>
          <rect x="14" y="0" width="7" height="64" fill={secondaryColor} />
          <rect x="29" y="0" width="7" height="64" fill={secondaryColor} />
          <rect x="44" y="0" width="7" height="64" fill={secondaryColor} />
        </>
      );
    case "hoops":
      return (
        <>
          <rect x="0" y="15" width="64" height="7" fill={secondaryColor} />
          <rect x="0" y="29" width="64" height="7" fill={secondaryColor} />
          <rect x="0" y="43" width="64" height="7" fill={secondaryColor} />
        </>
      );
    case "sash":
      return <path d="M4 44 L44 4 H58 L18 58 H4 Z" fill={secondaryColor} />;
    case "halves":
      return <rect x="32" y="0" width="32" height="64" fill={secondaryColor} />;
    case "contrast_sleeves":
      return (
        <>
          <path d={LEFT_SLEEVE_PATH} fill={secondaryColor} />
          <path d={RIGHT_SLEEVE_PATH} fill={secondaryColor} />
        </>
      );
    default:
      return null;
  }
}

export function ClubKit({
  primaryColor,
  secondaryColor,
  pattern,
  size = "md",
  label,
  className,
}: ClubKitProps) {
  const rawId = useId();
  const clipId = `kit-clip-${rawId.replace(/[^a-zA-Z0-9_-]/g, "")}`;
  const pixels = CLUB_KIT_SIZES[size];
  const trim =
    contrastRatio(primaryColor, secondaryColor) >= 1.9
      ? secondaryColor
      : contrastSafeForeground(primaryColor, secondaryColor);

  return (
    <svg
      viewBox="0 0 64 64"
      width={pixels}
      height={pixels}
      className={className}
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      style={{ flexShrink: 0, display: "inline-block" }}
    >
      {label ? <title>{label}</title> : null}
      <defs>
        <clipPath id={clipId}>
          <path d={SHIRT_PATH} />
        </clipPath>
      </defs>
      <path d={SHIRT_PATH} fill={primaryColor} />
      <g clipPath={`url(#${clipId})`}>
        <Pattern pattern={pattern} secondaryColor={secondaryColor} />
        <path
          d="M23 8 C25.5 12.5 28.5 14.5 32 14.5 C35.5 14.5 38.5 12.5 41 8"
          fill="none"
          stroke={trim}
          strokeWidth="3"
          strokeLinecap="round"
        />
        <path
          d="M6.5 24 L13.5 31.5 M57.5 24 L50.5 31.5"
          fill="none"
          stroke={trim}
          strokeWidth="2.2"
          strokeLinecap="round"
        />
      </g>
      <path
        d={SHIRT_PATH}
        fill="none"
        stroke="rgba(0,0,0,0.5)"
        strokeWidth="1.7"
        strokeLinejoin="round"
      />
      <path
        d={SHIRT_PATH}
        fill="none"
        stroke="rgba(255,255,255,0.26)"
        strokeWidth="0.9"
        strokeLinejoin="round"
      />
      <path
        d="M27 10 C28 11.5 30 12.3 32 12.3 C34 12.3 36 11.5 37 10"
        fill="none"
        stroke="rgba(0,0,0,0.35)"
        strokeWidth="1"
        strokeLinecap="round"
      />
    </svg>
  );
}
