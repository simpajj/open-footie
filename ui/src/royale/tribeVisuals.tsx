import { useId } from "react";

import { cn } from "../lib/format";
import { tribeTheme, type KitPatternKind, type TribeTheme } from "./tribeThemes";

/** Tiny geometric tribe glyph used in pills and as a card watermark. */
export function TribeIcon({
  code,
  size = 14,
  className,
}: {
  code: string | null | undefined;
  size?: number;
  className?: string;
}) {
  const theme = tribeTheme(code);
  const props = {
    width: size,
    height: size,
    viewBox: "0 0 16 16",
    className: cn("shrink-0", className),
    "aria-hidden": true as const,
  };
  switch (theme.icon) {
    case "slashes":
      return (
        <svg
          {...props}
          fill="none"
          stroke="currentColor"
          strokeWidth="1.8"
          strokeLinecap="round"
        >
          <path d="M2.6 12.6 6.6 3.4M7 13.3 11 4.1M11.3 14 15 5.6" />
        </svg>
      );
    case "passing":
      return (
        <svg
          {...props}
          fill="none"
          stroke="currentColor"
          strokeWidth="1.4"
          strokeLinecap="round"
        >
          <circle cx="3.2" cy="12" r="1.4" fill="currentColor" stroke="none" />
          <circle cx="8" cy="3.4" r="1.4" fill="currentColor" stroke="none" />
          <circle cx="12.8" cy="11.4" r="1.4" fill="currentColor" stroke="none" />
          <path d="M4.2 11 7.4 4.6M8.7 4.5l3.1 5.6M4.4 12.1l7.1-.5" strokeOpacity="0.8" />
        </svg>
      );
    case "chevrons":
      return (
        <svg
          {...props}
          fill="none"
          stroke="currentColor"
          strokeWidth="1.9"
          strokeLinecap="round"
          strokeLinejoin="round"
        >
          <path d="M2.5 3.6 7 8l-4.5 4.4M8 3.6 12.5 8 8 12.4M13.2 3.8 15 8l-1.8 4.2" />
        </svg>
      );
    case "pillars":
      return (
        <svg {...props} fill="currentColor">
          <rect x="2.4" y="3.4" width="2.1" height="9.4" rx="0.6" />
          <rect x="6.9" y="2.2" width="2.2" height="11.8" rx="0.6" />
          <rect x="11.5" y="3.4" width="2.1" height="9.4" rx="0.6" />
          <rect x="1.8" y="2.1" width="12.4" height="1.2" rx="0.4" opacity="0.75" />
        </svg>
      );
    case "hazard":
      return (
        <svg
          {...props}
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
          strokeLinejoin="round"
          strokeLinecap="round"
        >
          <path d="M8 1.8 14.4 13H1.6L8 1.8Z" />
          <path d="M8 6v3.4M8 11.4v.5" />
        </svg>
      );
    case "star":
      return (
        <svg {...props} fill="currentColor">
          <path d="M8 1.4 9.8 6.2 14.6 8 9.8 9.8 8 14.6 6.2 9.8 1.4 8 6.2 6.2Z" />
          <circle cx="12.6" cy="3.2" r="1" opacity="0.8" />
        </svg>
      );
    case "brick":
      return (
        <svg
          {...props}
          fill="none"
          stroke="currentColor"
          strokeWidth="1.35"
          strokeLinejoin="round"
        >
          <rect x="1.8" y="2.8" width="12.4" height="10.4" rx="1" />
          <path d="M1.8 6.3h12.4M1.8 9.8h12.4M5.7 2.9v3.4M10.3 6.3v3.5M5.7 9.8v3.3M10.3 9.8v3.3" />
        </svg>
      );
    case "wing":
      return (
        <svg
          {...props}
          fill="none"
          stroke="currentColor"
          strokeWidth="1.7"
          strokeLinecap="round"
        >
          <path d="M1.6 11.6C4.4 5.3 10 3.8 14.4 7.1" />
          <path d="M2.6 14c3.2-4.4 7.4-5.5 11.4-3.2" strokeOpacity="0.72" />
        </svg>
      );
    case "neutral":
    default:
      return (
        <svg
          {...props}
          fill="none"
          stroke="currentColor"
          strokeWidth="1.5"
        >
          <circle cx="8" cy="8" r="4.6" />
          <circle cx="8" cy="8" r="1.3" fill="currentColor" stroke="none" />
        </svg>
      );
  }
}

function KitPatternArt({
  kit,
  theme,
  trim,
  fadeId,
}: {
  kit: KitPatternKind;
  theme: TribeTheme;
  trim: string;
  fadeId: string;
}) {
  switch (kit) {
    case "sash":
      return (
        <>
          <path
            d="M-2 21 36 -2 54 0 8 37Z"
            fill={theme.secondaryColor}
            fillOpacity="0.82"
          />
          <path
            d="M10 49 56 6 64 16 24 58Z"
            fill="#ffffff"
            fillOpacity="0.13"
          />
        </>
      );
    case "pinstripes":
      return (
        <>
          {[11, 18, 25, 32, 39, 46, 53].map((x) => (
            <line
              key={x}
              x1={x}
              y1="6"
              x2={x}
              y2="60"
              stroke={trim}
              strokeOpacity="0.58"
              strokeWidth="1.25"
            />
          ))}
        </>
      );
    case "chevron":
      return (
        <>
          <path
            d="M8 26 32 45 56 26 56 36 32 55 8 36Z"
            fill={theme.secondaryColor}
            fillOpacity="0.86"
          />
          <path
            d="M9 19 32 37 55 19"
            fill="none"
            stroke={trim}
            strokeOpacity="0.65"
            strokeWidth="2"
          />
        </>
      );
    case "center_stripe":
      return (
        <>
          <rect
            x="26.5"
            y="6"
            width="11"
            height="56"
            fill={theme.secondaryColor}
            fillOpacity="0.86"
          />
          <rect x="23.5" y="6" width="1.5" height="56" fill={trim} fillOpacity="0.5" />
          <rect x="39" y="6" width="1.5" height="56" fill={trim} fillOpacity="0.5" />
        </>
      );
    case "yoke":
      return (
        <>
          <path
            d="M4 16 20 8C25 16 39 16 44 8L60 16 54 28C45 22 19 22 10 28Z"
            fill="#0b0f14"
            fillOpacity="0.74"
          />
          <path
            d="M10 24C21 18 43 18 54 24"
            fill="none"
            stroke={trim}
            strokeOpacity="0.65"
            strokeWidth="1.5"
          />
        </>
      );
    case "star_fade":
      return (
        <>
          <rect x="4" y="8" width="56" height="54" fill={`url(#${fadeId})`} />
          <path
            d="M32 22.5 34.7 29.2 41.8 29.7 36.3 34.4 38 41.3 32 37.6 26 41.3 27.7 34.4 22.2 29.7 29.3 29.2Z"
            fill={trim}
            fillOpacity="0.92"
          />
        </>
      );
    case "hoops":
      return (
        <>
          <rect
            x="4"
            y="17"
            width="56"
            height="6"
            fill={theme.secondaryColor}
            fillOpacity="0.58"
          />
          <rect
            x="4"
            y="29.5"
            width="56"
            height="6"
            fill={theme.secondaryColor}
            fillOpacity="0.58"
          />
          <rect
            x="4"
            y="42"
            width="56"
            height="6"
            fill={theme.secondaryColor}
            fillOpacity="0.58"
          />
        </>
      );
    case "side_panels":
      return (
        <>
          <path
            d="M2 24 14 10 25 15 25 60 8 60 2 38Z"
            fill={theme.secondaryColor}
            fillOpacity="0.9"
          />
          <path
            d="M62 24 50 10 44 15 44 60 56 60 62 38Z"
            fill={theme.secondaryColor}
            fillOpacity="0.42"
          />
          <path
            d="M19.5 17V59"
            stroke="#ffffff"
            strokeOpacity="0.28"
            strokeWidth="1.2"
          />
        </>
      );
    case "plain":
    default:
      return (
        <path
          d="M20 36h24"
          stroke={trim}
          strokeOpacity="0.32"
          strokeWidth="1.5"
        />
      );
  }
}

const SHIRT_PATH =
  "M21 9 9 17 4 31l12 5 2-8v28h28V28l2 8 12-5-5-14-12-8c-4 7-18 7-22 0Z";

/** Jersey/kit SVG with unique per-tribe pattern artwork. */
export function KitShirt({
  tribe,
  primary,
  trim,
  className,
}: {
  tribe: string | null | undefined;
  primary: string;
  trim: string;
  className?: string;
}) {
  const theme = tribeTheme(tribe);
  const id = useId().replace(/[^a-zA-Z0-9_-]/g, "");
  const clipId = `${id}-kit-clip`;
  const fadeId = `${id}-kit-fade`;
  return (
    <svg
      viewBox="0 0 64 64"
      className={cn("shrink-0", className)}
      aria-hidden="true"
    >
      <defs>
        <clipPath id={clipId}>
          <path d={SHIRT_PATH} />
        </clipPath>
        <linearGradient id={fadeId} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor={theme.secondaryColor} stopOpacity="0.38" />
          <stop offset="1" stopColor={primary} stopOpacity="0" />
        </linearGradient>
      </defs>
      <path d={SHIRT_PATH} fill={primary} />
      <g clipPath={`url(#${clipId})`}>
        <KitPatternArt kit={theme.kit} theme={theme} trim={trim} fadeId={fadeId} />
      </g>
      <path
        d={SHIRT_PATH}
        fill="none"
        stroke="rgba(255,255,255,0.9)"
        strokeWidth="2.2"
        strokeLinejoin="round"
      />
      <path
        d="M24 10.5 32 22l8-11.5"
        fill="none"
        stroke={trim}
        strokeWidth="3"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path
        d="m11 18 7 3M53 18l-7 3"
        stroke={trim}
        strokeWidth="2"
        strokeOpacity="0.75"
        strokeLinecap="round"
      />
    </svg>
  );
}
