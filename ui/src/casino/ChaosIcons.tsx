import { cn } from "../lib/format";
import { normalizeClassId } from "./chaosData";

/** Hand-carved monochrome class crest. Accepts a backend class code or name. */
export function ChaosClassCrest({
  classId,
  className,
  size = 18,
  title,
}: {
  classId: string | null | undefined;
  className?: string;
  size?: number;
  title?: string;
}) {
  const id = normalizeClassId(classId);
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.6}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden={title ? undefined : true}
      role={title ? "img" : undefined}
      className={cn("shrink-0", className)}
    >
      {title ? <title>{title}</title> : null}
      {id === "ironclad" ? (
        <>
          <path d="M12 3 19 6v6c0 4.2-2.8 7.3-7 9-4.2-1.7-7-4.8-7-9V6l7-3Z" />
          <path d="M12 7v9M8.8 10.5h6.4" />
          <circle cx="12" cy="12" r="1" fill="currentColor" stroke="none" />
        </>
      ) : null}
      {id === "hex_keeper" ? (
        <>
          <path d="M12 3 20 12l-8 9-8-9 8-9Z" />
          <path d="M12 8.2c2.4 0 4.1 1.5 5.2 3.8-1.1 2.3-2.8 3.8-5.2 3.8S7.9 14.3 6.8 12C7.9 9.7 9.6 8.2 12 8.2Z" />
          <circle cx="12" cy="12" r="1.7" fill="currentColor" stroke="none" />
          <path d="M12 4.5v2M12 17.5v2" />
        </>
      ) : null}
      {id === "butcher" ? (
        <>
          <path d="M5 18.5 15.5 8l3.5-3.5c1 .4 1.6 1 2 2L17.5 10l-7 7" />
          <path d="M6.5 14.5 9 17l-3 2.5L3.5 17 6.5 14.5Z" />
          <path d="M16.5 5.5c1 .6 1.8 1.4 2.5 2.4" />
        </>
      ) : null}
      {id === "sentinel" ? (
        <>
          <path d="M6 20V8l6-4 6 4v12" />
          <path d="M6 11h12M6 15h12M10 20v-5h4v5" />
          <path d="M9 8h6" />
        </>
      ) : null}
      {id === "marauder" ? (
        <>
          <path d="M4 18c3-1 5.5-3.2 7-6.5C12.5 8 14.5 5.5 18 4c-.6 3-2.2 5.4-4.5 7.2" />
          <path d="M7 7.5 10 9l-2.5 2.5M11.5 13.5 15 14l-1.5 3" />
          <path d="M4 20h12" />
        </>
      ) : null}
      {id === "puppeteer" ? (
        <>
          <path d="M12 3v6M4 7l8-3 8 3" />
          <path d="M9 12h6l-1 4-2 1.5L10 16l-1-4Z" />
          <path d="M10 12 7 18M14 12l3 6M12 18v3" />
          <circle cx="12" cy="7" r="1.4" fill="currentColor" stroke="none" />
        </>
      ) : null}
      {id === "flagellant" ? (
        <>
          <path d="M5 6c3 3 4 7 3 12M19 6c-3 3-4 7-3 12" />
          <path d="M8 5l4 5 4-5M12 10v9" />
          <circle cx="12" cy="12" r="1.2" fill="currentColor" stroke="none" />
          <path d="M10 20c.8-1.2 1.5-1.2 2.2 0 .8 1.2 1.6 1.2 2.4 0" />
        </>
      ) : null}
      {id === "saboteur" ? (
        <>
          <path d="M4 19 16 7l3-3 1 1-3 3-7.5 12" />
          <path d="M6.5 16.5 8 18M4 20l3-1.5M17 5l2 2" />
          <path d="M7 12c2-1 4-1 6 0" />
        </>
      ) : null}
      {id === "executioner" ? (
        <>
          <path d="M7 20c0-6 1.8-10.8 5-14 3.2 3.2 5 8 5 14" />
          <path d="M9.5 12c1.6-1.4 3.4-1.4 5 0" />
          <path d="M4 5 8 7M20 5l-4 2M10 20h4" />
        </>
      ) : null}
      {id === "highwayman" ? (
        <>
          <path d="M4 15c2-2 4.5-3 7-3h5l3 2-2 2h-4" />
          <path d="M7 15l3-6 3 1-1 5M5 17l-1 3h5l1-3" />
          <circle cx="17" cy="14.5" r="1" fill="currentColor" stroke="none" />
        </>
      ) : null}
      {id === "juggernaut" ? (
        <>
          <path d="M5 9 3.5 4.5 8 7c2.6-1.2 5.4-1.2 8 0l4.5-2.5L19 9v4c0 4-3 6.5-7 8-4-1.5-7-4-7-8V9Z" />
          <path d="M8 11h3M13 11h3M10 15h4" />
        </>
      ) : null}
      {id === "vessel" ? (
        <>
          <path d="M12 3c2.8 3.2 4.8 5.8 4.8 8.6A4.8 4.8 0 0 1 12 16.4a4.8 4.8 0 0 1-4.8-4.8C7.2 8.8 9.2 6.2 12 3Z" />
          <path d="M12 9.5v4M10 11.5h4" />
          <path d="M8 20c1.2-1.3 2.4-2 4-2s2.8.7 4 2" />
        </>
      ) : null}
      {!id ? (
        <>
          <path d="M5 5h14v14H5Z" />
          <path d="m5 12 14-7M5 19 19 5" />
          <path d="M9 9h6v6H9Z" />
        </>
      ) : null}
    </svg>
  );
}

/** Custom inline-SVG relic art for all 24 Trinkets. */
export function ChaosTrinketIcon({
  trinketId,
  className,
  size = 22,
  title,
}: {
  trinketId: string | null | undefined;
  className?: string;
  size?: number;
  title?: string;
}) {
  const id = (trinketId ?? "").toLowerCase();
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden={title ? undefined : true}
      role={title ? "img" : undefined}
      className={cn("shrink-0", className)}
    >
      {title ? <title>{title}</title> : null}
      {id === "iron_shinpads" ? (
        <>
          <path d="M8 4h8v10l-2 5H10l-2-5V4Z" />
          <path d="M8 9h8M8 13h8M12 4v14" />
        </>
      ) : null}
      {id === "lucky_boots" ? (
        <>
          <path d="M7 4h7v8l4 3v4H7V4Z" />
          <path d="M7 15h11M10 7h4" />
        </>
      ) : null}
      {id === "leather_gloves" ? (
        <>
          <path d="M8 20V9l2-4 2 2V4l2 2 2-1v8l-2 3v4H8Z" />
          <path d="M10 12h5" />
        </>
      ) : null}
      {id === "rusted_cleats" ? (
        <>
          <path d="M7 5h7v7l5 3v3H7V5Z" />
          <path d="M9 21v-3M13 21v-3M17 21v-3M7 12h4" />
        </>
      ) : null}
      {id === "bandolier" ? (
        <>
          <path d="M5 5 19 19" />
          <path d="m6 8 3 3-2 1-3-3 2-1ZM11 13l3 3-2 1-3-3 2-1ZM16 18l2 2" />
        </>
      ) : null}
      {id === "pocket_watch" ? (
        <>
          <circle cx="12" cy="13" r="6" />
          <path d="M12 9.5V13l2.5 1.5M10 4h4M12 4v3" />
        </>
      ) : null}
      {id === "brass_whistle" ? (
        <>
          <path d="M4 11h9l2-3h4l1 3v3h-8l-2 3H6l-2-3v-3Z" />
          <circle cx="8" cy="12.5" r="1.4" />
          <path d="M15 11a2 2 0 0 1 0 3" />
        </>
      ) : null}
      {id === "ragged_charm" ? (
        <>
          <path d="M12 3 16 7v2a4 4 0 0 1-8 0V7l4-4Z" />
          <path d="M12 13v8M9 18l3 3 3-3" />
          <circle cx="12" cy="8.5" r="1" fill="currentColor" stroke="none" />
        </>
      ) : null}
      {id === "bloodied_bandage" ? (
        <>
          <path d="M4 8 16 4l4 4-12 4-4-4Z" />
          <path d="m8 12 4 4 8-3M11 6l2.5 2.5" />
          <path d="M15 13c1.5 1 1.5 2 0 3" />
        </>
      ) : null}
      {id === "cursed_cleats" ? (
        <>
          <path d="M6 5h8v7l5 3v3H6V5Z" />
          <path d="M10 9h4M12 7v4M8 21v-3M12 21v-3M16 21v-3" />
          <circle cx="17" cy="6" r="2.2" />
        </>
      ) : null}
      {id === "gravekeepers_bell" ? (
        <>
          <path d="M7 17c1-1.5 1-4 2-6 1-2 2-3 3-3s2 1 3 3c1 2 1 4.5 2 6H7Z" />
          <path d="M12 8V4M9 20h6M12 17v3" />
        </>
      ) : null}
      {id === "jesters_mask" ? (
        <>
          <path d="M5 7c2-2 5-2 7 0 2-2 5-2 7 0v5c0 4-3 7-7 8-4-1-7-4-7-8V7Z" />
          <path d="M8.5 10.5c.8-.8 2-.8 2.8 0M12.7 10.5c.8-.8 2-.8 2.8 0M9 15c2 1.5 4 1.5 6 0" />
        </>
      ) : null}
      {id === "wardens_ledger" ? (
        <>
          <path d="M5 5h12a2 2 0 0 1 2 2v12H7a2 2 0 0 1-2-2V5Z" />
          <path d="M5 17a2 2 0 0 1 2-2h12M8 8h7M8 11h5" />
        </>
      ) : null}
      {id === "bone_dice" ? (
        <>
          <path d="M5 5h11a3 3 0 0 1 3 3v11H8a3 3 0 0 1-3-3V5Z" />
          <circle cx="9" cy="9" r="1" fill="currentColor" stroke="none" />
          <circle cx="15" cy="9" r="1" fill="currentColor" stroke="none" />
          <circle cx="12" cy="12" r="1" fill="currentColor" stroke="none" />
          <circle cx="9" cy="15" r="1" fill="currentColor" stroke="none" />
          <circle cx="15" cy="15" r="1" fill="currentColor" stroke="none" />
        </>
      ) : null}
      {id === "reliquary_flask" ? (
        <>
          <path d="M9 3h6M10 6v4l-4 7a3 3 0 0 0 2.6 4.5h6.8A3 3 0 0 0 18 17l-4-7V6" />
          <path d="M8 15h8M12 12v5" />
        </>
      ) : null}
      {id === "executioners_hood" ? (
        <>
          <path d="M6 20c0-7 2.2-12 6-15 3.8 3 6 8 6 15" />
          <path d="M9.5 11c1.5-1.2 3.5-1.2 5 0M10 16h4" />
          <path d="M8 20h8" />
        </>
      ) : null}
      {id === "crown_of_thorns" ? (
        <>
          <path d="M4 17 5.5 8l4 4L12 5l2.5 7 4-4L20 17H4Z" />
          <path d="M6 20h12M9 12l1.5 2M15 12l-1.5 2" />
        </>
      ) : null}
      {id === "heart_of_the_pitch" ? (
        <>
          <path d="M12 20s-7-4.2-7-9.2A3.8 3.8 0 0 1 12 8a3.8 3.8 0 0 1 7 2.8C19 15.8 12 20 12 20Z" />
          <path d="M12 8V4l2-1M9 13h6M12 10v6" />
        </>
      ) : null}
      {id === "guillotine_blade" ? (
        <>
          <path d="M5 4h14v5L5 16V4Z" />
          <path d="M5 16l7 4 7-4M9 9l6 2" />
          <path d="M12 4v3" />
        </>
      ) : null}
      {id === "martyrs_chains" ? (
        <>
          <ellipse cx="7" cy="8" rx="3" ry="4" />
          <ellipse cx="12" cy="12" rx="3" ry="4" />
          <ellipse cx="17" cy="16" rx="3" ry="4" />
          <path d="M8.5 11.5 10.5 9M13.5 15.5l2-2.5" />
        </>
      ) : null}
      {id === "wolfsblood_vial" ? (
        <>
          <path d="M9 3h6M10 6v4l-3.5 6.5A3 3 0 0 0 9.2 21h5.6a3 3 0 0 0 2.7-4.5L14 10V6" />
          <path d="M8 16c2-1.5 3-3 4-5 1 2 2 3.5 4 5" />
          <circle cx="12" cy="15" r="1" fill="currentColor" stroke="none" />
        </>
      ) : null}
      {id === "saints_vertebrae" ? (
        <>
          <path d="M12 3v18" />
          <path d="M8 6h8M7 10h10M8 14h8M9 18h6" />
          <path d="M10 6v4M14 10v4M10 14v4" />
        </>
      ) : null}
      {id === "abyssal_ledger" ? (
        <>
          <path d="M12 5c-2-1.5-4.5-1.5-7-1v14c2.5-.5 5-.5 7 1 2-1.5 4.5-1.5 7-1V4c-2.5-.5-5-.5-7 1Z" />
          <path d="M12 5v14" />
          <path d="M8 9c1.5 0 2.4.8 3 2-.6 1.2-1.5 2-3 2-1-1-1-3 0-4Z" />
          <circle cx="9.5" cy="11" r=".7" fill="currentColor" stroke="none" />
        </>
      ) : null}
      {id === "torchbearers_ember" ? (
        <>
          <path d="M12 3c1 3 3.5 4.2 3.5 7.5A3.5 3.5 0 0 1 12 14a3.5 3.5 0 0 1-3.5-3.5C8.5 7.2 11 6 12 3Z" />
          <path d="M9 15h6l-1 6H10l-1-6Z" />
          <path d="M12 8c.8 1 1 2 0 3" />
        </>
      ) : null}
      {![
        "iron_shinpads",
        "lucky_boots",
        "leather_gloves",
        "rusted_cleats",
        "bandolier",
        "pocket_watch",
        "brass_whistle",
        "ragged_charm",
        "bloodied_bandage",
        "cursed_cleats",
        "gravekeepers_bell",
        "jesters_mask",
        "wardens_ledger",
        "bone_dice",
        "reliquary_flask",
        "executioners_hood",
        "crown_of_thorns",
        "heart_of_the_pitch",
        "guillotine_blade",
        "martyrs_chains",
        "wolfsblood_vial",
        "saints_vertebrae",
        "abyssal_ledger",
        "torchbearers_ember",
      ].includes(id) ? (
        <>
          <path d="M12 3 19 9l-3 11H8L5 9l7-6Z" />
          <path d="M12 8v8M9 11h6" />
        </>
      ) : null}
    </svg>
  );
}

export function ChaosTrinketFrame({
  rarity,
  trinketId,
  name,
  size = 34,
  className,
}: {
  rarity: string;
  trinketId: string | null | undefined;
  name?: string;
  size?: number;
  className?: string;
}) {
  const rarityKey = rarity.toLowerCase();
  return (
    <span
      title={name}
      className={cn(
        "chaos-relic-frame inline-flex items-center justify-center",
        rarityKey === "boss"
          ? "chaos-relic-boss"
          : rarityKey === "rare"
            ? "chaos-relic-rare"
            : "chaos-relic-common",
        className,
      )}
      style={{ width: size, height: size }}
    >
      <ChaosTrinketIcon
        trinketId={trinketId}
        size={Math.round(size * 0.66)}
        title={name}
      />
    </span>
  );
}

export function TorchGlyph({
  lit,
  size = 18,
  className,
}: {
  lit: boolean;
  size?: number;
  className?: string;
}) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 20 24"
      fill="none"
      className={cn(
        "shrink-0",
        lit ? "chaos-torch-lit text-[#DBA74E]" : "text-[#4A444E]",
        className,
      )}
      aria-hidden
    >
      {lit ? (
        <path
          className="chaos-torch-flame"
          d="M10 1.5c1.6 3.2 3.8 4.8 3.8 8.2A3.8 3.8 0 0 1 10 13.6a3.8 3.8 0 0 1-3.8-3.9c0-2.4 1.4-3.2 2.2-5.1.5 1 1.2 1.5 1.6 2.2.3-1.6.5-3.4 0-5.3Z"
          fill="currentColor"
        />
      ) : (
        <path
          d="M6.5 15h7l-1.2 6.5H7.7L6.5 15Z"
          fill="#1C1A1F"
          stroke="#3A343D"
          strokeWidth="1"
        />
      )}
      <path
        d="M6.5 13h7l2 9h-11l2-9ZM8.5 13V6h3v7"
        fill={lit ? "#3A2B17" : "#1C1A1F"}
        stroke={lit ? "#B8873D" : "#3A343D"}
        strokeWidth="1.1"
        strokeLinejoin="round"
      />
      {!lit ? (
        <path
          d="M9 17.5 10.5 20M12.5 16l-1 3.5"
          stroke="#5B535C"
          strokeWidth="1"
          strokeLinecap="round"
        />
      ) : null}
    </svg>
  );
}

export function CrownGlyph({
  size = 14,
  className,
}: {
  size?: number;
  className?: string;
}) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      className={cn("shrink-0", className)}
      aria-hidden
    >
      <path
        d="M3 18 4.5 8l4.2 4L12 4l3.3 8 4.2-4L21 18H3Z"
        fill="currentColor"
        fillOpacity="0.22"
        stroke="currentColor"
        strokeWidth="1.7"
        strokeLinejoin="round"
      />
      <path d="M4 21h16" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" />
      <circle cx="12" cy="12" r="1.2" fill="currentColor" />
    </svg>
  );
}

export function SkullGlyph({
  size = 16,
  className,
  cracked = true,
}: {
  size?: number;
  className?: string;
  cracked?: boolean;
}) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      className={cn("shrink-0", className)}
      aria-hidden
    >
      <path
        d="M12 2.5c4.6 0 7.8 3 7.8 7.4 0 2.7-1.2 4.5-2.8 5.8v2.6c0 1-.8 1.8-1.8 1.8h-1.1v-2.4h-1.4V20H11v-2.3H9.6v2.4H8.8c-1 0-1.8-.8-1.8-1.8v-2.6C5.4 14.4 4.2 12.6 4.2 9.9 4.2 5.5 7.4 2.5 12 2.5Z"
        fill="currentColor"
        fillOpacity="0.16"
        stroke="currentColor"
        strokeWidth="1.5"
        strokeLinejoin="round"
      />
      <path
        d="M8.6 10.2c.6-.7 1.7-.7 2.3 0M13.1 10.2c.6-.7 1.7-.7 2.3 0M12 5v4.2l1.6 1.6M10.6 14.7v1.8M13.4 14.7v1.8"
        stroke="currentColor"
        strokeWidth="1.4"
        strokeLinecap="round"
      />
      {cracked ? (
        <path
          d="m14.5 2.8-1.1 2.4 1.4 1.5-1 2"
          stroke="currentColor"
          strokeWidth="1.2"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      ) : null}
    </svg>
  );
}

export function PadlockGlyph({
  locked,
  size = 15,
  className,
}: {
  locked: boolean;
  size?: number;
  className?: string;
}) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
      className={cn("shrink-0", className)}
      aria-hidden
    >
      <rect x="4.5" y="10.5" width="15" height="10" rx="1.5" />
      <path d={locked ? "M8 10.5V7.5a4 4 0 0 1 8 0v3" : "M8 10.5V7.5a4 4 0 0 1 7.4-2"} />
      <circle cx="12" cy="15.5" r="1.4" fill="currentColor" stroke="none" />
      {locked ? <path d="M12 16.8v1.8" /> : null}
    </svg>
  );
}
