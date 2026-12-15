import { useId, type ReactNode, type SVGProps } from "react";

import type { BadgeMotifView, BadgePatternView, BadgeShapeView } from "../bindings";
import {
  contrastSafeForeground,
  contrastSafePatternColor,
  haloColorFor,
} from "../lib/colors";

export type ClubBadgeSize = "xs" | "sm" | "md" | "lg";

export const CLUB_BADGE_SIZES: Record<ClubBadgeSize, number> = {
  xs: 18,
  sm: 28,
  md: 40,
  lg: 64,
};

export type ClubBadgeProps = {
  shortName?: string;
  primaryColor: string;
  secondaryColor: string;
  badgeShape: BadgeShapeView;
  badgePattern: BadgePatternView;
  badgeMotif: BadgeMotifView;
  badgeEstablished?: number | null;
  badgeText?: string | null;
  size?: ClubBadgeSize;
  className?: string;
  title?: string;
};

const SHAPE_PATHS: Record<Exclude<BadgeShapeView, "roundel">, string> = {
  heater: "M10 8 H54 V31 C54 44 45 53 32 59 C19 53 10 44 10 31 Z",
  modern_crest:
    "M13 7 H51 Q56 7 56 12 V34 Q56 49 32 59 Q8 49 8 34 V12 Q8 7 13 7 Z",
  pointed: "M32 4 L55 13 V33 L32 60 L9 33 V13 Z",
  classic_shield: "M11 7 H53 V31 Q53 47 32 58 Q11 47 11 31 Z",
};

function shapePath(shape: BadgeShapeView): string {
  return shape === "roundel" ? "M32 5 A27 27 0 1 1 31.99 5 Z" : SHAPE_PATHS[shape];
}

function ShapeOutline({
  shape,
  fill,
  stroke,
  strokeWidth,
  strokeLinejoin,
}: {
  shape: BadgeShapeView;
  fill?: string;
  stroke?: string;
  strokeWidth?: number;
  strokeLinejoin?: SVGProps<SVGPathElement>["strokeLinejoin"];
}) {
  if (shape === "roundel") {
    return (
      <circle
        cx="32"
        cy="32"
        r="27"
        fill={fill}
        stroke={stroke}
        strokeWidth={strokeWidth}
      />
    );
  }
  return (
    <path
      d={shapePath(shape)}
      fill={fill}
      stroke={stroke}
      strokeWidth={strokeWidth}
      strokeLinejoin={strokeLinejoin}
    />
  );
}

function PatternLayer({
  pattern,
  patternColor,
}: {
  pattern: BadgePatternView;
  patternColor: string;
}) {
  switch (pattern) {
    case "solid":
      return null;
    case "halves":
      return <rect x="32" y="0" width="32" height="64" fill={patternColor} />;
    case "vertical_stripes":
      return (
        <>
          <rect x="11" y="0" width="8" height="64" fill={patternColor} />
          <rect x="28" y="0" width="8" height="64" fill={patternColor} />
          <rect x="45" y="0" width="8" height="64" fill={patternColor} />
        </>
      );
    case "sash":
      return <path d="M-8 45 L45 -8 H59 L6 59 Z" fill={patternColor} />;
    case "quarters":
      return (
        <>
          <rect x="32" y="0" width="32" height="32" fill={patternColor} />
          <rect x="0" y="32" width="32" height="32" fill={patternColor} />
        </>
      );
    case "chevron":
      return <path d="M2 17 L32 38 L62 17 V30 L32 51 L2 30 Z" fill={patternColor} />;
    default:
      return null;
  }
}

function starPath(): string {
  const points: string[] = [];
  for (let index = 0; index < 10; index += 1) {
    const radius = index % 2 === 0 ? 11.5 : 5;
    const angle = (Math.PI / 5) * index - Math.PI / 2;
    points.push(
      `${(32 + Math.cos(angle) * radius).toFixed(2)} ${(32 + Math.sin(angle) * radius).toFixed(2)}`,
    );
  }
  return `M${points.join(" L")} Z`;
}

function LineMotif({
  paths,
  foreground,
  halo,
}: {
  paths: string[];
  foreground: string;
  halo: string;
}) {
  return (
    <>
      <g fill="none" stroke={halo} strokeWidth="3.5" strokeLinecap="round" strokeLinejoin="round">
        {paths.map((path) => (
          <path key={`halo-${path}`} d={path} />
        ))}
      </g>
      <g
        fill="none"
        stroke={foreground}
        strokeWidth="1.9"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        {paths.map((path) => (
          <path key={path} d={path} />
        ))}
      </g>
    </>
  );
}

function FilledMotif({
  children,
  foreground,
  halo,
  strokeWidth = 1.25,
}: {
  children: ReactNode;
  foreground: string;
  halo: string;
  strokeWidth?: number;
}) {
  return (
    <g
      fill={foreground}
      stroke={halo}
      strokeWidth={strokeWidth}
      strokeLinejoin="round"
      style={{ paintOrder: "stroke" }}
    >
      {children}
    </g>
  );
}

function Motif({
  motif,
  shortName,
  foreground,
  halo,
}: {
  motif: BadgeMotifView;
  shortName?: string;
  foreground: string;
  halo: string;
}) {
  switch (motif) {
    case "monogram": {
      const label = (shortName ?? "").trim().toUpperCase().slice(0, 3);
      if (!label) return null;
      return (
        <text
          x="32"
          y="33.5"
          textAnchor="middle"
          dominantBaseline="central"
          fill={foreground}
          fontSize={label.length <= 2 ? 26 : 21}
          fontWeight="800"
          letterSpacing="-0.8"
          fontFamily="ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif"
          stroke={halo}
          strokeWidth="1.4"
          strokeLinejoin="round"
          style={{ paintOrder: "stroke" }}
        >
          {label}
        </text>
      );
    }
    case "star":
      return (
        <FilledMotif foreground={foreground} halo={halo} strokeWidth={1.4}>
          <path d={starPath()} />
        </FilledMotif>
      );
    case "crown":
      return (
        <FilledMotif foreground={foreground} halo={halo}>
          <path d="M19 22 L25 30 L32 18 L39 30 L45 22 L42 42 H22 Z" />
          <rect x="22" y="44" width="20" height="4" rx="1.5" />
          <circle cx="19" cy="20.5" r="2.2" />
          <circle cx="32" cy="16.5" r="2.2" />
          <circle cx="45" cy="20.5" r="2.2" />
        </FilledMotif>
      );
    case "ball":
      return (
        <g>
          <circle cx="32" cy="34" r="11" fill={foreground} stroke={halo} strokeWidth="1.4" />
          <path
            d="M32 26 L37 30 L35 36 H29 L27 30 Z M32 26 V22 M37 30 L42 29 M35 36 L38 41 M29 36 L26 41 M27 30 L22 29"
            fill="none"
            stroke={halo}
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeLinejoin="round"
            opacity="0.9"
          />
        </g>
      );
    case "laurel":
      return (
        <LineMotif
          foreground={foreground}
          halo={halo}
          paths={[
            "M20 43 C15 34 17 23 25 17",
            "M44 43 C49 34 47 23 39 17",
            "M18 36 L13 33 M18 30 L13 27 M20 24 L16 20 M22 19 L19 14",
            "M46 36 L51 33 M46 30 L51 27 M44 24 L48 20 M42 19 L45 14",
          ]}
        />
      );
    case "lion":
      return (
        <>
          <FilledMotif foreground={foreground} halo={halo} strokeWidth={1.15}>
            <path d="M32 15 L36 18 L41 17 L43 22 L48 25 L46 30 L48 35 L43 38 L41 44 L36 43 L32 47 L28 43 L23 44 L21 38 L16 35 L18 30 L16 25 L21 22 L23 17 L28 18 Z" />
          </FilledMotif>
          <ellipse cx="32" cy="32" rx="8.2" ry="9.8" fill={halo} />
          <g fill={foreground}>
            <circle cx="28.7" cy="30.4" r="1.35" />
            <circle cx="35.3" cy="30.4" r="1.35" />
            <path d="M32 33.3 L34.1 36 H29.9 Z" />
          </g>
          <path
            d="M32 37 V39.5 M29.4 39 Q32 41 34.6 39"
            fill="none"
            stroke={foreground}
            strokeWidth="1.05"
            strokeLinecap="round"
          />
        </>
      );
    case "eagle":
      return (
        <>
          <FilledMotif foreground={foreground} halo={halo} strokeWidth={1.2}>
            <path d="M32 18 C34.6 18 36.5 20 36.5 23 L45 18 L55 20 L48 28 L54 32 L43 33 L39 38 L36 35 L34.5 43 L32 49 L29.5 43 L28 35 L25 38 L21 33 L10 32 L16 28 L9 20 L19 18 L27.5 23 C27.5 20 29.4 18 32 18 Z" />
          </FilledMotif>
          <path
            d="M32 23 V39 M27 28 L32 31 L37 28"
            fill="none"
            stroke={halo}
            strokeWidth="1.1"
            strokeLinecap="round"
            opacity="0.85"
          />
        </>
      );
    case "stag":
      return (
        <>
          <FilledMotif foreground={foreground} halo={halo} strokeWidth={1.15}>
            <path d="M27 28 C27 22 37 22 37 28 L35.5 36 C34.5 40 32 44 32 47 C32 44 29.5 40 28.5 36 Z" />
            <path d="M27 27 L23 24 L24.5 20 L28 22 Z" />
            <path d="M37 27 L41 24 L39.5 20 L36 22 Z" />
          </FilledMotif>
          <LineMotif
            foreground={foreground}
            halo={halo}
            paths={[
              "M28 25 C23 23 22 18 23 13 M24 21 L19 19 M22 17 L20 12 M20 24 L16 24",
              "M36 25 C41 23 42 18 41 13 M40 21 L45 19 M42 17 L44 12 M44 24 L48 24",
            ]}
          />
          <circle cx="29.8" cy="29.2" r="1.2" fill={halo} />
          <circle cx="34.2" cy="29.2" r="1.2" fill={halo} />
          <path d="M30.8 37.5 L32 39 L33.2 37.5 Z" fill={halo} />
        </>
      );
    case "anchor":
      return (
        <>
          <LineMotif
            foreground={foreground}
            halo={halo}
            paths={[
              "M32 22 V47",
              "M22 28 H42",
              "M16 38 C16 46 23 50 32 50 C41 50 48 46 48 38",
              "M16 38 L12 42 M16 38 L20 43 M48 38 L52 42 M48 38 L44 43",
            ]}
          />
          <circle
            cx="32"
            cy="17"
            r="4.2"
            fill="none"
            stroke={halo}
            strokeWidth="3.5"
          />
          <circle
            cx="32"
            cy="17"
            r="4.2"
            fill="none"
            stroke={foreground}
            strokeWidth="1.9"
          />
        </>
      );
    case "oak":
      return (
        <>
          <FilledMotif foreground={foreground} halo={halo} strokeWidth={1.15}>
            <path d="M23 22 C19 24 17 29 20 33 C17 38 21 43 27 43 C27 48 37 48 37 43 C43 43 47 38 44 33 C47 29 45 24 41 22 C40 17 34 15 32 18 C30 15 24 17 23 22 Z" />
            <path d="M30 41 L29 50 H35 L34 41 Z" />
          </FilledMotif>
          <path
            d="M32 22 V41 M32 29 L26 25 M32 34 L38 30 M32 39 L27 36"
            fill="none"
            stroke={halo}
            strokeWidth="1.1"
            strokeLinecap="round"
            opacity="0.85"
          />
        </>
      );
    case "none":
    default:
      return null;
  }
}

type BadgeTextMetrics = {
  inscriptionY: number;
  inscriptionWidth: number;
  establishedY: number;
  establishedWidth: number;
  motifScale: number;
  motifCenterY: number;
};

const BADGE_TEXT_METRICS: Record<BadgeShapeView, BadgeTextMetrics> = {
  heater: {
    inscriptionY: 18,
    inscriptionWidth: 34,
    establishedY: 48.8,
    establishedWidth: 23,
    motifScale: 0.78,
    motifCenterY: 31.5,
  },
  modern_crest: {
    inscriptionY: 18,
    inscriptionWidth: 37,
    establishedY: 48.8,
    establishedWidth: 24,
    motifScale: 0.78,
    motifCenterY: 31.5,
  },
  roundel: {
    inscriptionY: 18,
    inscriptionWidth: 40,
    establishedY: 51.5,
    establishedWidth: 32,
    motifScale: 0.8,
    motifCenterY: 32,
  },
  pointed: {
    inscriptionY: 18,
    inscriptionWidth: 34,
    establishedY: 45.5,
    establishedWidth: 19.5,
    motifScale: 0.62,
    motifCenterY: 31.5,
  },
  classic_shield: {
    inscriptionY: 18,
    inscriptionWidth: 33,
    establishedY: 48,
    establishedWidth: 22,
    motifScale: 0.78,
    motifCenterY: 31.5,
  },
};

function fittedFontSize(
  text: string,
  maxWidth: number,
  baseSize: number,
  widthFactor: number,
): number {
  const characters = Math.max(1, text.length);
  return Math.min(baseSize, maxWidth / (characters * widthFactor));
}

export function ClubBadge({
  shortName,
  primaryColor,
  secondaryColor,
  badgeShape,
  badgePattern,
  badgeMotif,
  badgeEstablished = null,
  badgeText = null,
  size = "sm",
  className,
  title,
}: ClubBadgeProps) {
  const rawId = useId();
  const unique = rawId.replace(/[^a-zA-Z0-9_-]/g, "");
  const clipId = `badge-clip-${unique}`;
  const arcId = `badge-arc-${unique}`;
  const pixels = CLUB_BADGE_SIZES[size];
  const patternColor = contrastSafePatternColor(primaryColor, secondaryColor);
  const foreground = contrastSafeForeground(primaryColor, patternColor);
  const halo = haloColorFor(foreground);
  const outline = shapePath(badgeShape);
  const showDetails = pixels >= 40;
  const inscription =
    showDetails && badgeText ? badgeText.trim().toUpperCase().slice(0, 20) : "";
  const establishedLabel =
    showDetails && badgeEstablished && badgeEstablished > 0
      ? `EST. ${badgeEstablished}`
      : "";
  const metrics = BADGE_TEXT_METRICS[badgeShape];
  const hasLabels = Boolean(inscription || establishedLabel);
  const inscriptionSize = fittedFontSize(
    inscription,
    metrics.inscriptionWidth,
    6.1,
    0.66,
  );
  const establishedSize = fittedFontSize(
    establishedLabel,
    metrics.establishedWidth,
    5.1,
    0.58,
  );
  const motifScale = showDetails ? (hasLabels ? metrics.motifScale : 0.86) : 1;
  const motifCenterY = hasLabels ? metrics.motifCenterY : 32;
  const motifTransform =
    showDetails || hasLabels
      ? `translate(32 ${motifCenterY}) scale(${motifScale}) translate(-32 -32)`
      : undefined;

  return (
    <svg
      viewBox="0 0 64 64"
      width={pixels}
      height={pixels}
      className={className}
      role={title ? "img" : undefined}
      aria-label={title}
      aria-hidden={title ? undefined : true}
      style={{ flexShrink: 0, display: "inline-block" }}
    >
      {title ? <title>{title}</title> : null}
      <defs>
        {badgeShape === "roundel" ? (
          <clipPath id={clipId}>
            <circle cx="32" cy="32" r="27" />
          </clipPath>
        ) : (
          <clipPath id={clipId}>
            <path d={outline} />
          </clipPath>
        )}
        <path id={arcId} d="M 14 36 A 18 18 0 0 1 50 36" />
      </defs>
      <ShapeOutline
        shape={badgeShape}
        fill={primaryColor}
        stroke="rgba(0,0,0,0.55)"
        strokeWidth={2}
      />
      <g clipPath={`url(#${clipId})`}>
        <PatternLayer pattern={badgePattern} patternColor={patternColor} />
        <g transform={motifTransform}>
          <Motif
            motif={badgeMotif}
            shortName={shortName}
            foreground={foreground}
            halo={halo}
          />
        </g>
        {inscription ? (
          badgeShape === "roundel" ? (
            <text
              fill={foreground}
              stroke={halo}
              strokeWidth="1.05"
              strokeLinejoin="round"
              style={{ paintOrder: "stroke" }}
              fontSize={inscriptionSize}
              fontWeight="800"
              letterSpacing="0.45"
              fontFamily="ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif"
            >
              <textPath href={`#${arcId}`} startOffset="50%" textAnchor="middle">
                {inscription}
              </textPath>
            </text>
          ) : (
            <text
              x="32"
              y={metrics.inscriptionY}
              textAnchor="middle"
              fill={foreground}
              stroke={halo}
              strokeWidth="1.05"
              strokeLinejoin="round"
              style={{ paintOrder: "stroke" }}
              fontSize={inscriptionSize}
              fontWeight="800"
              letterSpacing="0.25"
              fontFamily="ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif"
            >
              {inscription}
            </text>
          )
        ) : null}
        {establishedLabel ? (
          <text
            x="32"
            y={metrics.establishedY}
            textAnchor="middle"
            fill={foreground}
            stroke={halo}
            strokeWidth="0.95"
            strokeLinejoin="round"
            style={{ paintOrder: "stroke" }}
            fontSize={establishedSize}
            fontWeight="800"
            letterSpacing="0.15"
            fontFamily="ui-sans-serif, system-ui, -apple-system, 'Segoe UI', sans-serif"
          >
            {establishedLabel}
          </text>
        ) : null}
      </g>
      <ShapeOutline
        shape={badgeShape}
        fill="none"
        stroke="rgba(255,255,255,0.32)"
        strokeWidth={1.1}
        strokeLinejoin="round"
      />
    </svg>
  );
}
