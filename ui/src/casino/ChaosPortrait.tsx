import { memo, useId } from "react";

import { cn } from "../lib/format";
import { normalizeClassId, type PortraitSubjectLike } from "./chaosData";

type SkinPalette = {
  base: string;
  mid: string;
  light: string;
  deep: string;
  shadow: string;
  rim: string;
};

const SKIN_PALETTES: SkinPalette[] = [
  { base: "#7c5f4d", mid: "#9a7d67", light: "#c9ab91", deep: "#392a24", shadow: "#0b0809", rim: "#e3cbb0" },
  { base: "#6d5548", mid: "#8a6e5c", light: "#b69680", deep: "#2f231f", shadow: "#090707", rim: "#d4b79d" },
  { base: "#94745c", mid: "#b39278", light: "#dcbfa3", deep: "#463329", shadow: "#0d0a0a", rim: "#efd7bb" },
  { base: "#59483f", mid: "#735f53", light: "#a08877", deep: "#241c19", shadow: "#080606", rim: "#c7ad99" },
  { base: "#806252", mid: "#a0826d", light: "#caa992", deep: "#3b2a23", shadow: "#0b0808", rim: "#e0c4aa" },
];

const STONE_PALETTE: SkinPalette = {
  base: "#4b4944",
  mid: "#615e57",
  light: "#8a857b",
  deep: "#1c1b19",
  shadow: "#080807",
  rim: "#a8a296",
};

const HAIR_COLORS = ["#0c0a0c", "#17100d", "#241813", "#2e241f", "#3d342e", "#544b42"];

const FACE_SHAPES = [
  "M35 33 Q60 20 85 33 L86 66 Q83 90 60 102 Q37 90 34 66 Z",
  "M38 31 Q60 20 82 31 L83 66 Q79 92 60 103 Q41 92 37 66 Z",
  "M42 34 Q60 24 78 34 L78 64 Q75 86 60 104 Q45 86 42 64 Z",
  "M33 33 Q60 18 87 33 L89 68 Q85 88 60 98 Q35 88 31 68 Z",
  "M40 35 Q60 23 80 35 L83 63 Q81 89 62 107 Q38 89 37 63 Z",
  "M37 29 Q60 21 83 29 L85 61 Q86 85 68 97 Q60 102 52 97 Q34 85 35 61 Z",
  "M35 34 Q60 20 85 34 L88 70 Q79 97 60 102 Q41 97 32 70 Z",
  "M42 32 Q60 21 78 32 L80 66 Q76 91 60 100 Q44 91 40 66 Z",
  "M36 31 Q60 20 84 31 L86 66 Q82 86 69 98 Q60 105 51 98 Q38 86 34 66 Z",
];

const HAIR_STYLES: Array<{ back: string; front?: string }> = [
  // 0 — bald / shaved to the bone
  { back: "" },
  // 1 — cropped
  {
    back: "M34 45 C34 25 46 18 60 18 C74 18 86 25 86 45 C80 34 72 30 60 30 C48 30 40 34 34 45 Z",
  },
  // 2 — flat top
  {
    back: "M33 42 C33 22 48 15 60 15 C74 15 87 22 87 42 L82 31 H38 Z",
    front: "M36 39 C44 29 76 29 84 39 C76 33 44 33 36 39 Z",
  },
  // 3 — swept back
  {
    back: "M32 44 C30 25 44 15 60 15 C78 15 90 26 88 46 C82 30 68 27 52 30 C44 32 37 37 32 44 Z",
    front: "M38 42 C46 30 68 27 84 34 C72 31 56 33 44 39 Z",
  },
  // 4 — windswept
  {
    back: "M33 46 C30 26 42 14 62 14 C80 14 92 24 94 40 C86 33 78 32 72 36 C76 28 66 25 58 28 C48 31 38 36 33 46 Z M86 27 99 21 92 34 Z M33 46 20 40 29 51 Z",
  },
  // 5 — long mane
  {
    back: "M34 44 C34 22 46 14 60 14 C74 14 86 22 86 44 L92 86 C84 78 80 66 80 52 C72 38 48 38 40 52 C40 66 36 78 28 86 Z",
    front: "M38 43 C46 32 74 32 82 43 C72 37 48 37 38 43 Z",
  },
  // 6 — shaggy mop
  {
    back: "M33 47 C30 26 44 13 60 13 C76 13 90 26 87 47 C84 38 80 41 77 35 C72 42 67 34 62 38 C57 31 51 39 46 35 C42 42 37 38 33 47 Z",
    front: "M39 41 C46 34 53 32 60 33 C67 32 74 34 81 41 C72 37 48 37 39 41 Z",
  },
  // 7 — tied topknot
  {
    back: "M34 45 C34 24 46 17 60 17 C74 17 86 24 86 45 C80 32 70 28 60 28 C50 28 40 32 34 45 Z M52 10 C52 4 68 4 68 10 C68 16 52 16 52 10 Z",
    front: "M40 41 C48 33 72 33 80 41 C70 36 50 36 40 41 Z",
  },
  // 8 — ragged shoulder-length
  {
    back: "M35 42 C33 22 47 13 60 13 C73 13 87 22 85 42 C88 54 92 68 88 82 C84 72 82 60 80 54 C76 40 44 40 40 54 C38 60 36 72 32 82 C28 68 32 54 35 42 Z",
    front: "M39 42 C48 34 72 34 81 42 C71 37 49 37 39 42 Z",
  },
  // 9 — receding
  {
    back: "M35 46 C35 30 43 22 52 20 C50 26 50 30 54 33 C58 28 62 28 66 33 C70 29 70 25 68 20 C77 22 85 30 85 46 C79 34 70 30 60 30 C50 30 41 34 35 46 Z",
  },
  // 10 — wild curls
  {
    back: "M32 44 C28 34 34 24 42 21 C44 12 54 10 58 16 C64 9 74 12 74 21 C84 21 90 32 87 44 C84 36 78 38 76 33 C72 40 66 33 63 38 C58 30 52 38 48 33 C44 40 37 36 32 44 Z",
    front: "M40 41 C46 35 53 36 58 39 C63 35 70 35 79 41 C70 38 63 38 58 42 C53 38 47 38 40 41 Z",
  },
  // 11 — cropped crest
  {
    back: "M36 44 C36 30 40 24 44 22 L46 12 L52 18 L58 8 L64 18 L70 12 L72 22 C78 24 84 30 84 44 C78 33 70 29 60 29 C50 29 42 33 36 44 Z",
  },
];

type BeardStyle =
  | "none"
  | "stubble"
  | "full"
  | "long"
  | "goatee"
  | "mustache"
  | "handlebar"
  | "chops"
  | "chinstrap"
  | "stubble_mustache"
  | "forked";

const BEARD_STYLES: BeardStyle[] = [
  "none",
  "stubble",
  "full",
  "long",
  "goatee",
  "mustache",
  "handlebar",
  "chops",
  "chinstrap",
  "stubble_mustache",
  "forked",
  "full",
];

class DeterministicRng {
  private state: number;

  constructor(seed: number) {
    this.state = seed >>> 0;
  }

  next(): number {
    this.state = (this.state + 0x6d2b79f5) >>> 0;
    let t = this.state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  }

  int(min: number, max: number): number {
    return Math.floor(this.next() * (max - min + 1)) + min;
  }
}

function hashSubject(value: string): number {
  let hash = 0x811c9dc5;
  for (let index = 0; index < value.length; index += 1) {
    hash ^= value.charCodeAt(index);
    hash = Math.imul(hash, 0x01000193);
  }
  return hash >>> 0;
}

function Beard({
  style,
  hairColor,
  rimColor,
}: {
  style: BeardStyle;
  hairColor: string;
  rimColor: string;
}) {
  if (style === "none") return null;
  if (style === "stubble" || style === "stubble_mustache") {
    return (
      <>
        <path
          d="M36 69 Q60 82 84 69 Q82 95 60 103 Q38 95 36 69 Z"
          fill={hairColor}
          opacity={0.34}
        />
        {style === "stubble_mustache" ? (
          <path
            d="M46 77 Q60 72 74 77 Q67 81 60 79 Q53 81 46 77 Z"
            fill={hairColor}
            opacity={0.82}
          />
        ) : null}
      </>
    );
  }
  if (style === "mustache") {
    return (
      <path
        d="M46 77 Q60 71 74 77 Q68 82 60 79 Q52 82 46 77 Z"
        fill={hairColor}
        stroke={rimColor}
        strokeOpacity={0.16}
        strokeWidth={0.5}
      />
    );
  }
  if (style === "handlebar") {
    return (
      <path
        d="M45 77 Q60 71 75 77 Q81 76 86 80 Q77 83 72 79 Q66 81 60 79 Q54 81 48 79 Q43 83 34 80 Q39 76 45 77 Z"
        fill={hairColor}
        stroke={rimColor}
        strokeOpacity={0.18}
        strokeWidth={0.5}
      />
    );
  }
  if (style === "goatee") {
    return (
      <>
        <path d="M52 82 Q60 78 68 82 L66 98 Q60 105 54 98 Z" fill={hairColor} />
        <path d="M47 76 Q60 71 73 76 Q67 80 60 78 Q53 80 47 76 Z" fill={hairColor} />
      </>
    );
  }
  if (style === "chops") {
    return (
      <>
        <path
          d="M35 57 C36 71 39 84 46 89 C49 79 47 68 45 61 Z"
          fill={hairColor}
          stroke={rimColor}
          strokeOpacity={0.14}
          strokeWidth={0.5}
        />
        <path
          d="M85 57 C84 71 81 84 74 89 C71 79 73 68 75 61 Z"
          fill={hairColor}
          stroke={rimColor}
          strokeOpacity={0.14}
          strokeWidth={0.5}
        />
      </>
    );
  }
  if (style === "chinstrap") {
    return (
      <path
        d="M36 63 C34 86 46 99 60 104 C74 99 86 86 84 63 C82 78 76 87 60 92 C44 87 38 78 36 63 Z"
        fill={hairColor}
        opacity={0.94}
      />
    );
  }
  if (style === "long" || style === "forked") {
    return (
      <>
        <path
          d={
            style === "long"
              ? "M39 66 C37 86 44 99 52 107 C56 116 58 123 60 129 C62 123 64 116 68 107 C76 99 83 86 81 66 C77 77 69 75 64 73 C62 76 58 76 56 73 C51 75 43 77 39 66 Z"
              : "M40 66 C38 84 45 97 53 104 L51 118 L60 109 L69 118 L67 104 C75 97 82 84 80 66 C76 77 68 75 64 73 C62 76 58 76 56 73 C52 75 44 77 40 66 Z"
          }
          fill={hairColor}
          stroke={rimColor}
          strokeOpacity={0.14}
          strokeWidth={0.6}
        />
        <path
          d="M46 77 Q60 71 74 77 Q67 82 60 79 Q53 82 46 77 Z"
          fill={hairColor}
        />
      </>
    );
  }
  // full short beard
  return (
    <>
      <path
        d="M35 60 C35 78 40 94 60 103 C80 94 85 78 85 60 C82 70 78 74 74 73 C70 78 66 77 64 74 C62 72 58 72 56 74 C54 77 50 78 46 73 C42 74 38 70 35 60 Z"
        fill={hairColor}
        stroke={rimColor}
        strokeOpacity={0.14}
        strokeWidth={0.6}
      />
      <path
        d="M47 77 Q60 71 73 77 Q66 82 60 79 Q54 82 47 77 Z"
        fill={hairColor}
      />
    </>
  );
}

function ChaosPortraitBase({
  subject,
  className,
  size,
  memorial = false,
  showState = true,
  showWoundBadge = true,
}: {
  subject: PortraitSubjectLike;
  className?: string;
  size?: number;
  memorial?: boolean;
  showState?: boolean;
  showWoundBadge?: boolean;
}) {
  const rawId = useId();
  const uid = rawId.replace(/[^a-zA-Z0-9]/g, "");
  const classId = normalizeClassId(subject.classId, subject.className);
  const isDreg = Boolean(subject.isDreg && !classId);
  const age = subject.age ?? 26;
  const scars = Math.max(0, subject.scars ?? 0);
  const key = [
    subject.id,
    subject.name,
    subject.nation ?? "",
    age,
    classId ?? "dreg",
    isDreg ? 1 : 0,
  ].join("|");
  const seed = hashSubject(key);
  const rng = new DeterministicRng(seed);
  const facePath = FACE_SHAPES[rng.int(0, FACE_SHAPES.length - 1)]!;
  const hair = HAIR_STYLES[rng.int(0, HAIR_STYLES.length - 1)]!;
  const beard = BEARD_STYLES[rng.int(0, BEARD_STYLES.length - 1)]!;
  const skin = memorial ? STONE_PALETTE : SKIN_PALETTES[rng.int(0, SKIN_PALETTES.length - 1)]!;
  const hairBase = HAIR_COLORS[rng.int(0, HAIR_COLORS.length - 1)]!;
  const hairColor = memorial
    ? "#353431"
    : age >= 36
      ? "#6d665d"
      : age >= 31
        ? "#4a423b"
        : hairBase;
  const lightLeft = rng.next() > 0.5;
  const tilt = (rng.next() - 0.5) * 3.4;
  const offsetX = (rng.next() - 0.5) * 2.2;
  const eyeGlint =
    !memorial &&
    showState &&
    (subject.resolveState === "virtuous" ||
      classId === "hex_keeper" ||
      classId === "vessel");
  const glintColor =
    subject.resolveState === "virtuous"
      ? "#F2D48A"
      : classId === "vessel"
        ? "#B587D8"
        : "#9A63BD";
  const wounded = !memorial && showState && subject.wound === "wounded";
  const battered = !memorial && showState && subject.wound === "battered";
  const virtuous = !memorial && showState && subject.resolveState === "virtuous";
  const afflicted = !memorial && showState && subject.resolveState === "afflicted";

  const litX = lightLeft ? 42 : 78;
  const skinGradientId = `skin-${uid}`;
  const clothGradientId = `cloth-${uid}`;
  const bgGradientId = `bg-${uid}`;
  const haloGradientId = `halo-${uid}`;
  const woundGradientId = `wound-${uid}`;
  const vignetteGradientId = `vignette-${uid}`;
  const faceClipId = `face-${uid}`;
  const canvasClipId = `canvas-${uid}`;

  const accentColor =
    classId === "vessel" || classId === "hex_keeper" || classId === "puppeteer"
      ? "#71428F"
      : classId === "butcher" || classId === "executioner" || classId === "flagellant"
        ? "#9E1F28"
        : classId === "ironclad" || classId === "sentinel" || classId === "highwayman"
          ? "#7C8D99"
          : "#B8873D";
  const clothBase =
    classId === "ironclad" || classId === "sentinel"
      ? "#242a30"
      : classId === "hex_keeper" || classId === "puppeteer" || classId === "saboteur"
        ? "#171320"
        : classId === "flagellant"
          ? "#6f6658"
          : classId === "marauder" || classId === "executioner"
            ? "#20191a"
            : "#231d1a";
  const metal = "#6b747c";
  const metalDark = "#343a40";
  const metalLight = "#9ba6ae";
  const leather = "#3a281c";
  const linen = "#9b8e79";
  const blood = "#9E1F28";

  const isHooded = classId === "hex_keeper" || classId === "executioner" || classId === "saboteur";

  const renderBackAttire = () => {
    if (memorial) {
      return (
        <path
          d="M16 140 C20 118 36 110 60 110 C84 110 100 118 104 140 Z"
          fill="#2d2c29"
          stroke="#1a1917"
          strokeWidth="1"
        />
      );
    }
    switch (classId) {
      case "ironclad":
        return (
          <>
            <path
              d="M10 140 C12 114 30 104 60 104 C90 104 108 114 110 140 Z"
              fill={`url(#${clothGradientId})`}
              stroke="#1a1d20"
              strokeWidth="1.2"
            />
            <path
              d="M22 118 C28 108 40 104 46 104 L44 114 C36 115 28 120 24 127 Z"
              fill={metalDark}
              stroke="#101214"
              strokeWidth="0.8"
            />
            <path
              d="M98 118 C92 108 80 104 74 104 L76 114 C84 115 92 120 96 127 Z"
              fill={metalDark}
              stroke="#101214"
              strokeWidth="0.8"
            />
          </>
        );
      case "hex_keeper":
        return (
          <>
            <path
              d="M18 140 C22 120 38 112 60 112 C82 112 98 120 102 140 Z"
              fill="#130f19"
              stroke="#0b080e"
              strokeWidth="1"
            />
            <path
              d="M30 92 C24 54 36 20 60 14 C84 20 96 54 90 92 C82 74 78 62 76 52 C74 42 68 36 60 36 C52 36 46 42 44 52 C42 62 38 74 30 92 Z"
              fill="#1b1524"
              stroke="#0d0a12"
              strokeWidth="1.1"
            />
          </>
        );
      case "executioner":
        return (
          <>
            <path
              d="M16 140 C18 104 26 58 44 30 C50 18 54 12 60 12 C66 12 70 18 76 30 C94 58 102 104 104 140 Z"
              fill="#171419"
              stroke="#0b090c"
              strokeWidth="1.2"
            />
            <path
              d="M26 118 C30 90 36 60 48 38 M94 118 C90 90 84 60 72 38"
              stroke="#2d2830"
              strokeWidth="1"
              strokeLinecap="round"
            />
          </>
        );
      case "saboteur":
        return (
          <>
            <path
              d="M18 140 C22 120 38 112 60 112 C82 112 98 120 102 140 Z"
              fill="#14131a"
              stroke="#09080d"
              strokeWidth="1"
            />
            <path
              d="M29 90 C25 52 37 20 60 15 C83 20 95 52 91 90 C83 74 78 62 72 52 C66 44 54 44 48 52 C42 62 37 74 29 90 Z"
              fill="#1a1920"
              stroke="#0b0a0e"
              strokeWidth="1.1"
            />
          </>
        );
      case "marauder":
        return (
          <>
            <path
              d="M8 140 C12 108 34 100 60 100 C86 100 108 108 112 140 Z"
              fill="#241d1b"
              stroke="#0f0c0b"
              strokeWidth="1.2"
            />
            <path
              d="M10 140 C8 126 14 116 22 112 L18 132 Z M110 140 C112 126 106 116 98 112 L102 132 Z"
              fill="#1a1413"
            />
          </>
        );
      case "puppeteer":
        return (
          <>
            <path
              d="M16 140 C20 112 36 102 60 102 C84 102 100 112 104 140 Z"
              fill="#120f18"
              stroke="#08060c"
              strokeWidth="1.2"
            />
            <path
              d="M36 118 L24 72 L46 94 L48 116 Z"
              fill="#1b1524"
              stroke="#71428F"
              strokeOpacity="0.5"
              strokeWidth="1"
            />
            <path
              d="M84 118 L96 72 L74 94 L72 116 Z"
              fill="#1b1524"
              stroke="#71428F"
              strokeOpacity="0.5"
              strokeWidth="1"
            />
          </>
        );
      case "flagellant":
        return (
          <path
            d="M18 140 C22 118 36 110 60 110 C84 110 98 118 102 140 Z"
            fill="#5c5549"
            stroke="#1e1b16"
            strokeWidth="1.1"
          />
        );
      case "juggernaut":
        return (
          <path
            d="M4 140 C8 112 30 100 60 100 C90 100 112 112 116 140 Z"
            fill="#1d1714"
            stroke="#0b0807"
            strokeWidth="1.3"
          />
        );
      case "sentinel":
        return (
          <path
            d="M14 140 C18 114 34 106 60 106 C86 106 102 114 106 140 Z"
            fill="#1e2328"
            stroke="#0c0e11"
            strokeWidth="1.1"
          />
        );
      case "highwayman":
        return (
          <>
            <path
              d="M12 140 C16 112 34 104 60 104 C86 104 104 112 108 140 Z"
              fill="#1a1d22"
              stroke="#0b0c0f"
              strokeWidth="1.2"
            />
            <path
              d="M34 116 L20 80 L44 96 L48 118 Z"
              fill="#232830"
              stroke="#0e1013"
              strokeWidth="1"
            />
            <path
              d="M86 116 L100 80 L76 96 L72 118 Z"
              fill="#232830"
              stroke="#0e1013"
              strokeWidth="1"
            />
          </>
        );
      case "butcher":
        return (
          <>
            <path
              d="M16 140 C18 116 36 108 60 108 C84 108 102 116 104 140 Z"
              fill="#1c1512"
              stroke="#0c0807"
              strokeWidth="1.2"
            />
            <path
              d="M30 110 L44 108 L42 120 L28 122 Z M90 110 L76 108 L78 120 L92 122 Z"
              fill={leather}
              stroke="#120c08"
              strokeWidth="0.8"
            />
          </>
        );
      case "vessel":
        return (
          <>
            <path
              d="M22 140 C26 118 40 112 60 112 C80 112 94 118 98 140 Z"
              fill="#17141c"
              stroke="#09070c"
              strokeWidth="1"
            />
            <path
              d="M36 108 L44 100 L52 112 L68 112 L76 100 L84 108 L76 118 L44 118 Z"
              fill="#2a2233"
              opacity="0.7"
            />
          </>
        );
      case "dreg":
      default:
        return (
          <>
            <path
              d="M22 140 C24 118 38 110 60 110 C82 110 96 118 98 140 Z"
              fill="#2c2823"
              stroke="#100e0c"
              strokeWidth="1.1"
            />
            <path
              d="M35 111 L43 121 L49 112 L56 123 L62 113 L69 122 L76 112 L82 120 L86 111"
              fill="none"
              stroke="#4d4539"
              strokeWidth="1.4"
              strokeLinejoin="round"
            />
            <path
              d="M52 128 L66 128 L68 136 L50 136 Z"
              fill="#191512"
              stroke="#3d342b"
              strokeWidth="0.8"
            />
          </>
        );
    }
  };

  const renderFrontAttire = () => {
    if (memorial) {
      return (
        <>
          <path
            d="M34 116 Q60 128 86 116 L88 124 Q60 138 32 124 Z"
            fill="#252421"
            stroke="#151412"
            strokeWidth="0.9"
          />
          <path
            d="M22 140 C24 130 32 124 40 122 M98 140 C96 130 88 124 80 122"
            stroke="#1c1b19"
            strokeWidth="1"
            fill="none"
          />
        </>
      );
    }
    switch (classId) {
      case "ironclad":
        return (
          <>
            <path
              d="M38 106 Q60 124 82 106 L86 116 Q60 136 34 116 Z"
              fill={metalDark}
              stroke="#0e1012"
              strokeWidth="1.1"
            />
            <path
              d="M45 111 Q60 121 75 111"
              stroke={metalLight}
              strokeOpacity="0.55"
              strokeWidth="1"
              fill="none"
            />
            <circle cx="42" cy="116" r="1.4" fill={metalLight} opacity="0.8" />
            <circle cx="78" cy="116" r="1.4" fill={metalLight} opacity="0.8" />
            <circle cx="60" cy="124" r="1.5" fill={metalLight} opacity="0.75" />
            <path
              d="M26 120 L34 116 L36 126 L28 130 Z"
              fill={metal}
              stroke="#111315"
              strokeWidth="0.8"
            />
            <path
              d="M94 120 L86 116 L84 126 L92 130 Z"
              fill={metal}
              stroke="#111315"
              strokeWidth="0.8"
            />
          </>
        );
      case "hex_keeper":
        return (
          <>
            <path
              d="M35 64 C31 44 40 22 60 20 C80 22 89 44 85 64"
              fill="none"
              stroke="#2f2740"
              strokeWidth="3"
              strokeLinecap="round"
            />
            <path
              d="M35 64 C31 44 40 22 60 20 C80 22 89 44 85 64"
              fill="none"
              stroke="#5b4377"
              strokeOpacity="0.55"
              strokeWidth="1"
              strokeLinecap="round"
            />
            <path
              d="M42 118 Q60 128 78 118 L75 137 L45 137 Z"
              fill="#201a2b"
              stroke="#0d0a13"
              strokeWidth="0.9"
            />
            <path
              d="M40 112 Q60 130 80 112"
              fill="none"
              stroke="#8a6a3a"
              strokeWidth="1.1"
            />
            <path
              d="M60 126 L65 132 L60 139 L55 132 Z"
              fill="#3a2d4d"
              stroke="#B8873D"
              strokeWidth="1"
            />
            <circle cx="60" cy="132" r="1.3" fill="#B8873D" />
          </>
        );
      case "butcher":
        return (
          <>
            <path
              d="M32 108 L44 110 L74 136 L62 138 Z"
              fill={leather}
              stroke="#120c08"
              strokeWidth="1"
            />
            <path
              d="M62 110 L72 108 L92 130 L82 134 Z"
              fill="#261b14"
              stroke="#120c08"
              strokeWidth="0.8"
            />
            <rect
              x="58"
              y="122"
              width="10"
              height="8"
              rx="1"
              fill={metalDark}
              stroke="#0b0c0d"
              strokeWidth="0.8"
              transform="rotate(42 63 126)"
            />
            <circle cx="63" cy="126" r="1.2" fill={metalLight} opacity="0.8" />
            <path
              d="M42 116 L44 138 M78 114 L76 138"
              stroke="#4f3a29"
              strokeWidth="1.1"
            />
          </>
        );
      case "sentinel":
        return (
          <>
            <path
              d="M38 118 L30 94 L44 100 L48 120 Z"
              fill="#262d33"
              stroke={metal}
              strokeWidth="1.1"
            />
            <path
              d="M82 118 L90 94 L76 100 L72 120 Z"
              fill="#262d33"
              stroke={metal}
              strokeWidth="1.1"
            />
            <path
              d="M33 40 Q60 31 87 40 L86 46 Q60 37 34 46 Z"
              fill={metal}
              stroke="#111418"
              strokeWidth="0.9"
            />
            <circle cx="60" cy="39" r="1.5" fill={metalLight} stroke="#111418" strokeWidth="0.6" />
            <circle cx="42" cy="41" r="1.2" fill={metalDark} />
            <circle cx="78" cy="41" r="1.2" fill={metalDark} />
          </>
        );
      case "marauder":
        return (
          <>
            <path
              d="M34 108 Q60 126 86 108 L90 118 Q72 136 60 130 Q48 136 30 118 Z"
              fill="#3b322d"
              stroke="#120f0d"
              strokeWidth="1"
            />
            <path
              d="M34 112 Q60 128 86 112"
              fill="none"
              stroke="#6f625a"
              strokeOpacity="0.55"
              strokeWidth="0.9"
            />
            <path
              d="M84 118 L96 126 L90 130 L82 123 Z"
              fill="#2a2320"
              stroke="#120f0d"
              strokeWidth="0.8"
            />
            <path
              d="M44 60 L49 69 L47 73"
              stroke="#9E1F28"
              strokeWidth="2.4"
              strokeLinecap="round"
              fill="none"
              opacity="0.85"
            />
            <path
              d="M71 60 L76 69 L74 73"
              stroke="#9E1F28"
              strokeWidth="2.4"
              strokeLinecap="round"
              fill="none"
              opacity="0.85"
            />
            <path
              d="M41 62 L45 70 M79 62 L75 70"
              stroke="#0b0808"
              strokeWidth="1.2"
              opacity="0.75"
            />
          </>
        );
      case "puppeteer":
        return (
          <>
            <path
              d="M42 114 L38 96 L48 106 L60 112 L72 106 L82 96 L78 114 L60 122 Z"
              fill="#211a2c"
              stroke="#71428F"
              strokeOpacity="0.6"
              strokeWidth="0.9"
            />
            <path
              d="M52 118 L60 128 L68 118 L64 112 L56 112 Z"
              fill="#d6cbb6"
              opacity="0.75"
            />
            <circle cx="60" cy="124" r="1.8" fill="#9A63BD" stroke="#120e18" strokeWidth="0.7" />
            <path
              d="M40 118 L30 138 M80 118 L90 138"
              stroke="#3b2a47"
              strokeWidth="1"
            />
          </>
        );
      case "flagellant":
        return (
          <>
            <path
              d="M36 108 Q60 124 84 108 L88 116 Q60 136 32 116 Z"
              fill={linen}
              stroke="#2a251d"
              strokeWidth="0.9"
            />
            <path
              d="M38 116 Q60 130 82 116 L80 126 Q60 138 40 126 Z"
              fill="#80735f"
              stroke="#2a251d"
              strokeWidth="0.8"
            />
            <path
              d="M46 119 C50 121 52 124 50 127 M66 117 C62 120 62 123 65 126"
              stroke={blood}
              strokeWidth="2"
              strokeLinecap="round"
              opacity="0.8"
            />
            <path
              d="M44 112 L52 120 M56 110 L64 122 M68 111 L76 119"
              stroke="#cabb9f"
              strokeWidth="0.9"
              opacity="0.65"
            />
            <path
              d="M56 128 L60 124 L64 128"
              stroke="#3a2d24"
              strokeWidth="0.9"
              fill="none"
            />
          </>
        );
      case "saboteur":
        return (
          <>
            <path
              d="M36 67 Q60 78 84 67 L82 84 Q60 97 38 84 Z"
              fill="#24212c"
              stroke="#0c0a11"
              strokeWidth="1"
            />
            <path
              d="M36 67 Q60 78 84 67"
              stroke="#4b4659"
              strokeWidth="0.9"
              fill="none"
            />
            <path
              d="M34 109 L66 112 L64 120 L32 117 Z"
              fill="#201c24"
              stroke="#0d0b10"
              strokeWidth="0.8"
            />
            <path
              d="M58 110 L76 134"
              stroke="#57505f"
              strokeWidth="1.4"
            />
            <path
              d="M72 124 L82 132 L76 138 L68 130 Z"
              fill={metalDark}
              stroke="#0b0c0d"
              strokeWidth="0.8"
            />
            <path
              d="M76 128 L86 122"
              stroke={metalLight}
              strokeWidth="1.4"
              strokeLinecap="round"
            />
          </>
        );
      case "executioner":
        return (
          <>
            <path
              d="M30 88 C26 54 38 20 60 16 C82 20 94 54 90 88 L82 88 C82 58 76 37 60 35 C44 37 38 58 38 88 Z"
              fill="#211c23"
              stroke="#0c0a0d"
              strokeWidth="1.2"
            />
            <path
              d="M33 78 C31 52 40 26 60 22 C80 26 89 52 87 78"
              fill="none"
              stroke="#3d3541"
              strokeWidth="1"
              strokeDasharray="3 2.2"
            />
            <path
              d="M40 120 Q60 132 80 120 L84 140 L36 140 Z"
              fill="#1d181f"
              stroke="#0b090c"
              strokeWidth="1"
            />
            <path
              d="M50 134 L58 130 L60 136 L52 140 Z M70 134 L62 130 L60 136 L68 140 Z"
              stroke="#3a303b"
              strokeWidth="0.9"
              fill="none"
            />
          </>
        );
      case "highwayman":
        return (
          <>
            <path
              d="M34 106 Q60 126 86 106 L89 118 Q72 138 60 131 Q48 138 31 118 Z"
              fill="#4b2025"
              stroke="#160a0c"
              strokeWidth="1"
            />
            <path
              d="M34 112 Q60 129 86 112"
              fill="none"
              stroke="#8a4a4f"
              strokeOpacity="0.55"
              strokeWidth="0.9"
            />
            <path
              d="M84 116 L95 121 L91 128 L81 122 Z"
              fill="#3d1a1e"
              stroke="#160a0c"
              strokeWidth="0.8"
            />
            <path
              d="M60 131 L54 140 M60 131 L66 140"
              stroke="#2b1215"
              strokeWidth="1.3"
            />
          </>
        );
      case "juggernaut":
        return (
          <>
            <path
              d="M38 87 Q60 108 82 87 L84 96 Q73 113 60 116 Q47 113 36 96 Z"
              fill={metalDark}
              stroke="#0e1012"
              strokeWidth="1.1"
            />
            <path
              d="M43 92 Q60 105 77 92"
              fill="none"
              stroke={metalLight}
              strokeOpacity="0.55"
              strokeWidth="1"
            />
            <circle cx="45" cy="96" r="1.3" fill={metalLight} opacity="0.8" />
            <circle cx="75" cy="96" r="1.3" fill={metalLight} opacity="0.8" />
            <circle cx="60" cy="110" r="1.5" fill={metalLight} opacity="0.75" />
            <path
              d="M37 36 Q60 27 83 36 L82 43 Q60 35 38 43 Z"
              fill={metalDark}
              stroke="#0e1012"
              strokeWidth="1"
            />
            <path
              d="M41 38 Q60 31 79 38"
              fill="none"
              stroke={metalLight}
              strokeOpacity="0.5"
              strokeWidth="0.8"
            />
          </>
        );
      case "vessel":
        return (
          <>
            <path
              d="M60 36 L64 42 L60 49 L56 42 Z"
              fill="#2b1d38"
              stroke="#9A63BD"
              strokeWidth="1.2"
            />
            <circle cx="60" cy="42" r="1.5" fill="#D3A7EE" />
            <path
              d="M60 49 L60 55 M52 44 L47 48 M68 44 L73 48"
              stroke="#71428F"
              strokeWidth="0.9"
              strokeLinecap="round"
              opacity="0.8"
            />
            <path
              d="M46 100 C48 106 50 110 46 116 M74 100 C72 106 70 110 74 116"
              stroke="#71428F"
              strokeWidth="0.9"
              strokeLinecap="round"
              opacity="0.65"
              fill="none"
            />
          </>
        );
      case "dreg":
      default:
        return (
          <>
            <path
              d="M38 112 L44 122 L50 113 L56 124 L62 114 L68 123 L74 113 L82 120"
              fill="none"
              stroke="#5b5143"
              strokeWidth="1.3"
              strokeLinejoin="round"
            />
            <path
              d="M48 126 L72 126 M50 131 L70 131"
              stroke="#433a2f"
              strokeWidth="1"
              strokeDasharray="2 2"
            />
          </>
        );
    }
  };

  return (
    <svg
      viewBox="0 0 120 140"
      width={size}
      height={size ? Math.round((size * 140) / 120) : undefined}
      preserveAspectRatio="xMidYMid slice"
      role="img"
      aria-label={`${subject.name}${memorial ? " memorial relief" : " portrait"}`}
      data-portrait-key={key}
      className={cn(
        "chaos-portrait block",
        size ? "shrink-0" : "h-full w-full",
        memorial && "chaos-portrait-memorial",
        wounded && "chaos-portrait-wounded",
        battered && "chaos-portrait-battered",
        virtuous && "chaos-portrait-virtuous",
        afflicted && "chaos-portrait-afflicted",
        className,
      )}
      style={size ? undefined : { aspectRatio: "120 / 140" }}
    >
      <defs>
        <radialGradient id={bgGradientId} cx="50%" cy="34%" r="78%">
          <stop offset="0%" stopColor={memorial ? "#393733" : accentColor} stopOpacity={memorial ? 1 : 0.22} />
          <stop offset="48%" stopColor="#121013" />
          <stop offset="100%" stopColor="#060507" />
        </radialGradient>
        <linearGradient
          id={skinGradientId}
          x1={lightLeft ? "0%" : "100%"}
          y1="10%"
          x2={lightLeft ? "100%" : "0%"}
          y2="95%"
        >
          <stop offset="0%" stopColor={skin.light} />
          <stop offset="34%" stopColor={skin.mid} />
          <stop offset="72%" stopColor={skin.base} />
          <stop offset="100%" stopColor={skin.deep} />
        </linearGradient>
        <linearGradient id={clothGradientId} x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stopColor="#3a3f44" />
          <stop offset="52%" stopColor={clothBase} />
          <stop offset="100%" stopColor="#101114" />
        </linearGradient>
        <radialGradient id={haloGradientId} cx="50%" cy="42%" r="54%">
          <stop offset="0%" stopColor="#F5D48E" stopOpacity="0.72" />
          <stop offset="42%" stopColor="#DBA74E" stopOpacity="0.32" />
          <stop offset="74%" stopColor="#B8873D" stopOpacity="0.12" />
          <stop offset="100%" stopColor="#B8873D" stopOpacity="0" />
        </radialGradient>
        <radialGradient id={woundGradientId} cx="50%" cy="46%" r="68%">
          <stop offset="0%" stopColor="#9E1F28" stopOpacity="0" />
          <stop offset="58%" stopColor="#9E1F28" stopOpacity="0.08" />
          <stop offset="82%" stopColor="#C92A35" stopOpacity="0.44" />
          <stop offset="100%" stopColor="#7A0F16" stopOpacity="0.88" />
        </radialGradient>
        <radialGradient id={vignetteGradientId} cx="50%" cy="42%" r="72%">
          <stop offset="0%" stopColor="#000000" stopOpacity="0" />
          <stop offset="66%" stopColor="#000000" stopOpacity="0" />
          <stop offset="100%" stopColor="#000000" stopOpacity={memorial ? 0.62 : 0.78} />
        </radialGradient>
        <clipPath id={faceClipId}>
          <path d={facePath} />
        </clipPath>
        <clipPath id={canvasClipId}>
          <rect width="120" height="140" />
        </clipPath>
      </defs>

      <rect width="120" height="140" fill={`url(#${bgGradientId})`} />

      {virtuous ? (
        <g className="chaos-portrait-halo">
          <circle cx={inlineCenter(litX)} cy="52" r="58" fill={`url(#${haloGradientId})`} />
          <circle
            cx="60"
            cy="52"
            r="47"
            fill="none"
            stroke="#DBA74E"
            strokeOpacity="0.5"
            strokeWidth="1.1"
            strokeDasharray="4 3"
          />
          <path
            d="M60 2v8M18 18l6 6M102 18l-6 6M6 52h8M106 52h8"
            stroke="#F1D08D"
            strokeOpacity="0.55"
            strokeWidth="1.2"
            strokeLinecap="round"
          />
        </g>
      ) : null}

      {afflicted ? (
        <g className="chaos-portrait-tendrils" opacity="0.8">
          <path
            d="M26 128 C12 112 14 92 22 78 C16 94 22 106 32 114 Z"
            fill="#080609"
            stroke="#71428F"
            strokeOpacity="0.55"
            strokeWidth="0.9"
          />
          <path
            d="M94 128 C108 112 106 92 98 78 C104 94 98 106 88 114 Z"
            fill="#080609"
            stroke="#71428F"
            strokeOpacity="0.55"
            strokeWidth="0.9"
          />
          <path
            d="M34 24 C24 14 20 26 26 34 C20 28 28 18 38 26 Z"
            fill="#71428F"
            opacity="0.55"
          />
          <path
            d="M86 24 C96 14 100 26 94 34 C100 28 92 18 82 26 Z"
            fill="#71428F"
            opacity="0.55"
          />
          <path
            d="M60 4 65 12 60 19 55 12 Z"
            fill="#9A63BD"
            opacity="0.32"
          />
        </g>
      ) : null}

      {wounded ? (
        <rect
          className="chaos-portrait-wound-ring"
          x="3"
          y="3"
          width="114"
          height="134"
          rx="3"
          fill="none"
          stroke="#C92A35"
          strokeWidth="3"
          opacity="0.9"
        />
      ) : null}

      <g transform={`rotate(${tilt.toFixed(2)} 60 78) translate(${offsetX.toFixed(2)} 0)`}>
        {renderBackAttire()}

        {!isHooded && hair.back ? (
          <path
            d={hair.back}
            fill={hairColor}
            stroke={skin.rim}
            strokeOpacity={0.12}
            strokeWidth="0.7"
          />
        ) : null}

        {isHooded && hair.back && classId !== "executioner" ? (
          <path d={hair.back} fill={hairColor} opacity="0.8" />
        ) : null}
        {isHooded && classId === "executioner" && hair.back ? (
          <path d={hair.back} fill={hairColor} opacity="0.35" />
        ) : null}

        {/* Neck and dark gorget shadow */}
        <path
          d="M48 94 L72 94 L74 113 Q60 119 46 113 Z"
          fill={skin.deep}
          stroke={skin.shadow}
          strokeWidth="0.9"
        />
        <path
          d={lightLeft ? "M50 100 L56 100 L55 114 L48 112 Z" : "M64 100 L70 100 L72 112 L65 114 Z"}
          fill={skin.mid}
          opacity="0.45"
        />

        {/* Ears */}
        <path
          d="M34 53 C30 51 29 60 32 66 C34 69 36 68 37 65 Z"
          fill={skin.base}
          stroke={skin.shadow}
          strokeWidth="0.9"
        />
        <path
          d="M86 53 C90 51 91 60 88 66 C86 69 84 68 83 65 Z"
          fill={skin.base}
          stroke={skin.shadow}
          strokeWidth="0.9"
        />

        {/* Face base */}
        <path d={facePath} fill={`url(#${skinGradientId})`} stroke={skin.shadow} strokeWidth="1.1" />

        <g clipPath={`url(#${faceClipId})`}>
          {/* Deep shadow across the brow and eye sockets (Darkest Dungeon shadowed brow) */}
          <path
            d="M20 12 H100 V58 C90 54 86 62 78 59 C72 57 68 65 60 59 C52 65 48 57 42 59 C34 62 30 54 20 58 Z"
            fill="#060507"
            opacity="0.92"
          />
          <path
            d={
              lightLeft
                ? "M66 20 H102 V104 H78 C86 82 88 62 82 48 C78 36 72 28 66 20 Z"
                : "M18 20 H54 C48 28 42 36 38 48 C32 62 34 82 42 104 H18 Z"
            }
            fill={skin.shadow}
            opacity="0.58"
          />
          <path
            d="M20 42 C32 34 50 31 60 31 C70 31 88 34 100 42 L100 20 H20 Z"
            fill="#050406"
            opacity="0.45"
          />

          {/* Brow ridge / forehead rim */}
          <path
            d={lightLeft ? "M35 37 C43 32 51 31 58 32" : "M62 32 C69 31 77 32 85 37"}
            fill="none"
            stroke={skin.rim}
            strokeOpacity="0.35"
            strokeWidth="1.4"
            strokeLinecap="round"
          />

          {/* Eye sockets: no bright whites, only deep pits or a single grim glint */}
          <path
            d="M41 51 C45 47 53 47 57 51 C54 56 45 56 41 51 Z"
            fill="#040305"
            opacity="0.95"
          />
          <path
            d="M63 51 C67 47 75 47 79 51 C75 56 66 56 63 51 Z"
            fill="#040305"
            opacity="0.95"
          />
          {eyeGlint ? (
            <>
              <ellipse
                cx={lightLeft ? 50 : 70}
                cy="51.5"
                rx="2.1"
                ry="0.75"
                fill={glintColor}
                opacity="0.72"
              />
              <ellipse
                cx={lightLeft ? 70 : 50}
                cy="51.5"
                rx="1.4"
                ry="0.55"
                fill={glintColor}
                opacity="0.38"
              />
            </>
          ) : (
            <>
              <path
                d={lightLeft ? "M45 51.5 C48 50 52 50 55 51.5" : "M65 51.5 C68 50 72 50 75 51.5"}
                fill="none"
                stroke="#241915"
                strokeOpacity="0.5"
                strokeWidth="0.8"
              />
            </>
          )}

          {/* Nose bridge and tip carved by rim light */}
          <path
            d={lightLeft ? "M59 48 L57 69 L61 74" : "M61 48 L63 69 L59 74"}
            fill="none"
            stroke={skin.light}
            strokeOpacity="0.68"
            strokeWidth="1.35"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
          <path
            d="M58 48 L57 68 L54 72 M64 54 L65 70"
            fill="none"
            stroke={skin.shadow}
            strokeWidth="1.4"
            strokeLinecap="round"
            opacity="0.85"
          />
          <path
            d="M55 72 Q60 76 65 72"
            fill="none"
            stroke={skin.shadow}
            strokeWidth="1.2"
            strokeLinecap="round"
          />

          {/* Cheekbone and jaw rim light on the lit side */}
          <path
            d={
              lightLeft
                ? "M38 60 C42 64 46 69 47 76 C44 80 40 78 37 72 Z"
                : "M82 60 C78 64 74 69 73 76 C76 80 80 78 83 72 Z"
            }
            fill={skin.rim}
            fillOpacity="0.24"
          />
          <path
            d={
              lightLeft
                ? "M38 60 C43 65 45 71 45 77"
                : "M82 60 C77 65 75 71 75 77"
            }
            fill="none"
            stroke={skin.rim}
            strokeOpacity="0.55"
            strokeWidth="1.15"
            strokeLinecap="round"
          />
          <path
            d={
              lightLeft
                ? "M37 72 C39 83 46 92 55 98"
                : "M83 72 C81 83 74 92 65 98"
            }
            fill="none"
            stroke={skin.rim}
            strokeOpacity="0.48"
            strokeWidth="1.5"
            strokeLinecap="round"
          />
          <path
            d={lightLeft ? "M44 86 C48 91 53 95 58 97" : "M76 86 C72 91 67 95 62 97"}
            fill="none"
            stroke={skin.shadow}
            strokeOpacity="0.55"
            strokeWidth="1.1"
            strokeLinecap="round"
          />

          {/* Grim mouth */}
          <path
            d="M50 82 Q60 79 70 82 Q65 86 60 85 Q55 86 50 82 Z"
            fill={skin.shadow}
            opacity="0.68"
          />
          <path
            d="M49 83 Q60 80 71 83"
            fill="none"
            stroke="#150b0b"
            strokeWidth="1.5"
            strokeLinecap="round"
          />
          <path
            d="M53 87 Q60 90 67 87"
            fill="none"
            stroke={skin.light}
            strokeOpacity="0.28"
            strokeWidth="0.9"
            strokeLinecap="round"
          />

          {/* Weathering: veteran age lines */}
          {age >= 29 ? (
            <g
              fill="none"
              stroke={skin.shadow}
              strokeOpacity="0.42"
              strokeLinecap="round"
            >
              <path d="M48 35 Q60 33 72 35" strokeWidth="0.8" />
              <path d="M50 38 Q60 36.5 70 38" strokeWidth="0.65" />
              <path d={lightLeft ? "M39 56 L34 58 M39 59 L35 62" : "M81 56 L86 58 M81 59 L85 62"} strokeWidth="0.7" />
              <path d="M46 76 L42 83 M74 76 L78 83" strokeWidth="0.8" />
            </g>
          ) : null}
          {age >= 34 ? (
            <g
              fill="none"
              stroke={skin.shadow}
              strokeOpacity="0.4"
              strokeLinecap="round"
            >
              <path d="M46 30 Q60 28 74 30" strokeWidth="0.7" />
              <path d="M44 89 Q48 93 54 96" strokeWidth="0.9" />
              <path d="M76 89 Q72 93 66 96" strokeWidth="0.9" />
            </g>
          ) : null}

          {/* Class-specific facial marks */}
          {classId === "butcher" ? (
            <path
              d="M68 35 L78 55"
              stroke="#7c1a21"
              strokeWidth="1.5"
              strokeLinecap="round"
              opacity="0.85"
            />
          ) : null}

          <Beard style={beard} hairColor={hairColor} rimColor={skin.rim} />

          {/* Battle scars: permanent slashes / stitched brow bandage */}
          {scars >= 1 ? (
            <g>
              <path
                d="M73 60 L67 76 L69 78"
                fill="none"
                stroke="#8b1d24"
                strokeWidth="1.5"
                strokeLinecap="round"
                opacity="0.9"
              />
              <path
                d="M76 59 L70 76"
                fill="none"
                stroke="#e0c3aa"
                strokeWidth="0.55"
                strokeLinecap="round"
                opacity="0.4"
              />
            </g>
          ) : null}
          {scars >= 2 ? (
            <g>
              <path
                d="M40 37 Q60 32 82 40 L83 47 Q60 39 40 44 Z"
                fill="#b7a98f"
                stroke="#3b3227"
                strokeWidth="0.8"
                opacity="0.92"
              />
              <path
                d="M46 35 L48 45 M54 34 L56 44 M62 36 L64 44 M70 38 L72 45 M78 40 L80 45"
                stroke="#2e251c"
                strokeWidth="0.8"
                opacity="0.85"
              />
              <path
                d="M45 64 L51 79"
                stroke="#7d1a21"
                strokeWidth="1.3"
                strokeLinecap="round"
                opacity="0.85"
              />
            </g>
          ) : null}
          {scars >= 3 ? (
            <g>
              <path
                d="M45 64 L51 79 M48 62 L54 77"
                stroke="#6f151c"
                strokeWidth="1"
                strokeLinecap="round"
                opacity="0.9"
              />
              <path
                d="M72 68 L68 82"
                stroke="#8b1d24"
                strokeWidth="1.2"
                strokeLinecap="round"
                opacity="0.8"
              />
              <path
                d="M58 86 L62 88 M58 88 L62 86"
                stroke="#7d1a21"
                strokeWidth="0.9"
                strokeLinecap="round"
              />
            </g>
          ) : null}
          {scars >= 4 ? (
            <g>
              <path
                d="M43 56 L49 84"
                stroke="#6a1218"
                strokeWidth="1.7"
                strokeLinecap="round"
                opacity="0.9"
              />
              <path
                d="M47 56 L53 84"
                stroke="#d6b59b"
                strokeWidth="0.5"
                strokeLinecap="round"
                opacity="0.35"
              />
            </g>
          ) : null}

          {/* Battered grime and bruise shading */}
          {battered ? (
            <g>
              <path
                d="M40 68 C46 72 48 80 44 88 C38 84 36 76 40 68 Z"
                fill="#4a3f2b"
                opacity="0.45"
              />
              <path
                d="M77 62 C82 67 82 75 78 80 C73 76 73 68 77 62 Z"
                fill="#382b3d"
                opacity="0.45"
              />
              <path
                d="M48 86 Q60 93 72 84 Q66 95 56 96 Z"
                fill="#19140f"
                opacity="0.32"
              />
            </g>
          ) : null}

          {/* Vessel amethyst veins crawl across the cheek */}
          {classId === "vessel" && !memorial ? (
            <g
              fill="none"
              stroke="#9A63BD"
              strokeWidth="0.8"
              strokeLinecap="round"
              opacity={virtuous ? 0.95 : 0.7}
            >
              <path d="M42 62 L47 67 L45 72" />
              <path d="M78 62 L73 67 L75 72" />
              <path d="M60 42 L60 47" />
            </g>
          ) : null}

          {hair.front && !isHooded ? (
            <path d={hair.front} fill={hairColor} opacity="0.96" />
          ) : null}
          {isHooded && hair.front && classId !== "executioner" && classId !== "saboteur" ? (
            <path d={hair.front} fill={hairColor} opacity="0.5" />
          ) : null}
        </g>

        {renderFrontAttire()}
      </g>

      {memorial ? (
        <g
          fill="none"
          stroke="#171614"
          strokeWidth="0.9"
          strokeLinecap="round"
          opacity="0.75"
        >
          <path d="M14 18 L24 26 L20 34 L30 40" />
          <path d="M104 88 L96 96 L100 106 L92 114" />
          <path d="M70 126 L78 132" />
          <path d="M24 128 L30 120" />
        </g>
      ) : null}

      {wounded ? <rect width="120" height="140" fill={`url(#${woundGradientId})`} /> : null}
      {wounded && showWoundBadge ? (
        <>
          <g transform="translate(88 8)">
            <rect
              x="-1"
              y="-1"
              width="26"
              height="26"
              rx="2"
              fill="#0b0607"
              stroke="#C92A35"
              strokeWidth="1.2"
              opacity="0.92"
            />
            <g transform="translate(2 2) scale(0.9)" fill="none" stroke="#F4D8D0">
              <path
                d="M12 2.5c4.6 0 7.8 3 7.8 7.4 0 2.7-1.2 4.5-2.8 5.8v2.6c0 1-.8 1.8-1.8 1.8h-1.1v-2.4h-1.4V20H11v-2.4H9.6V20H8.8c-1 0-1.8-.8-1.8-1.8v-2.6C5.4 14.4 4.2 12.6 4.2 9.9 4.2 5.5 7.4 2.5 12 2.5Z"
                fill="#9E1F28"
                fillOpacity="0.4"
                strokeWidth="1.5"
                strokeLinejoin="round"
              />
              <path
                d="M8.6 10.2c.6-.7 1.7-.7 2.3 0M13.1 10.2c.6-.7 1.7-.7 2.3 0M12 5v4.2l1.6 1.6M10.6 14.7v1.8M13.4 14.7v1.8"
                strokeWidth="1.4"
                strokeLinecap="round"
              />
              <path
                d="m14.5 2.8-1.1 2.4 1.4 1.5-1 2"
                strokeWidth="1.2"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            </g>
          </g>
        </>
      ) : null}

      <rect
        width="120"
        height="140"
        fill={`url(#${vignetteGradientId})`}
        pointerEvents="none"
      />
      <g clipPath={`url(#${canvasClipId})`} pointerEvents="none">
        {memorial ? (
          <path
            d="M0 0 H120 V12 Q60 20 0 12 Z"
            fill="#000000"
            opacity="0.35"
          />
        ) : null}
      </g>
    </svg>
  );
}

function inlineCenter(litX: number): number {
  return litX === 42 ? 48 : 72;
}

function sameSubject(first: PortraitSubjectLike, second: PortraitSubjectLike): boolean {
  return (
    first.id === second.id &&
    first.name === second.name &&
    first.nation === second.nation &&
    first.age === second.age &&
    first.classId === second.classId &&
    first.className === second.className &&
    first.isDreg === second.isDreg &&
    first.scars === second.scars &&
    first.wound === second.wound &&
    first.resolveState === second.resolveState
  );
}

export const ChaosPortrait = memo(
  ChaosPortraitBase,
  (previous, next) =>
    previous.memorial === next.memorial &&
    previous.showState === next.showState &&
    previous.showWoundBadge === next.showWoundBadge &&
    previous.size === next.size &&
    previous.className === next.className &&
    sameSubject(previous.subject, next.subject),
);
