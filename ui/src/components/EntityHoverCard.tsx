import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";

import { commands } from "../bindings";
import type { Route } from "../lib/history";
import { cn, formatDate, formatMoney, ordinal } from "../lib/format";
import { SYNERGY_REQUIREMENTS, type SynergyKind } from "../lib/synergy";
import type { ClubPreview, PlayerPreview } from "../lib/models";
import { ClubBadge } from "./ClubBadge";
import { LockIcon } from "./icons";

export type HoverCardActions = {
  shortlistedIds: Set<number>;
  toggleShortlist: (playerId: number) => void;
};

export const HoverCardContext = createContext<HoverCardActions | null>(null);

export type SynergyHoverData = {
  kind: string;
  name: string;
  effect: string;
  tier: string;
  tierLabel: string;
  bonusPercent: number;
  startsTogether: number;
  startsRemaining?: number;
  playerAName: string;
  playerBName: string;
};

type BaseProps = {
  children: ReactNode;
  className?: string;
};

export type EntityHoverCardProps =
  | (BaseProps & {
      kind: "player";
      id: number;
      onNavigate?: (route: Route) => void;
    })
  | (BaseProps & {
      kind: "club";
      id: number;
      onNavigate?: (route: Route) => void;
    })
  | (BaseProps & {
      kind: "synergy";
      synergy: SynergyHoverData;
      onNavigate?: (route: Route) => void;
    });

type Coords = { left: number; top?: number; bottom?: number };

const OPEN_DELAY_MS = 350;
const LOCK_DELAY_MS = 600;
const CLOSE_DELAY_MS = 140;
const CARD_WIDTH = 320;

function FormPill({ result }: { result: string }) {
  const tone =
    result === "W"
      ? "border-emerald-400/30 bg-emerald-400/12 text-emerald-300"
      : result === "L"
        ? "border-red-400/30 bg-red-400/12 text-red-300"
        : "border-line bg-ink-800 text-muted";
  return (
    <span
      className={cn(
        "inline-flex h-[19px] w-[19px] items-center justify-center rounded border text-[11px] font-semibold",
        tone,
      )}
    >
      {result}
    </span>
  );
}

function LockIndicator({ locked }: { locked: boolean }) {
  return (
    <span
      title={
        locked
          ? "Locked open · move away or press Esc to close"
          : "Keep hovering to lock this card open"
      }
      className="inline-flex h-4 w-4 shrink-0 items-center justify-center"
    >
      {locked ? (
        <LockIcon size={11} className="text-emerald-300" />
      ) : (
        <svg viewBox="0 0 16 16" className="h-3.5 w-3.5 text-steel-300" aria-hidden="true">
          <circle
            cx="8"
            cy="8"
            r="6"
            fill="none"
            stroke="currentColor"
            strokeOpacity="0.25"
            strokeWidth="1.5"
          />
          <circle
            cx="8"
            cy="8"
            r="6"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.5"
            pathLength={100}
            className="hover-lock-ring"
          />
        </svg>
      )}
    </span>
  );
}

function CardShell({
  children,
  locked,
  coords,
  cardRef,
  onMouseEnter,
  onMouseLeave,
}: {
  children: ReactNode;
  locked: boolean;
  coords: Coords;
  cardRef: React.RefObject<HTMLDivElement | null>;
  onMouseEnter: () => void;
  onMouseLeave: () => void;
}) {
  return createPortal(
    <div
      ref={cardRef}
      role="dialog"
      aria-label="Entity preview"
      onMouseEnter={onMouseEnter}
      onMouseLeave={onMouseLeave}
      style={{
        position: "fixed",
        left: coords.left,
        top: coords.top,
        bottom: coords.bottom,
        width: CARD_WIDTH,
        zIndex: 90,
      }}
      className="backdrop-in rounded-lg border border-line bg-ink-900/98 p-3 text-paper shadow-[0_18px_50px_rgba(0,0,0,0.6)] ring-1 ring-black/40 backdrop-blur-sm"
    >
      <div className="pointer-events-none absolute right-2.5 top-2.5">
        <LockIndicator locked={locked} />
      </div>
      {children}
    </div>,
    document.body,
  );
}

function PlayerPreviewBody({
  preview,
  loading,
  error,
  onOpen,
  onToggleShortlist,
  shortlisted,
}: {
  preview: PlayerPreview | null;
  loading: boolean;
  error: string | null;
  onOpen?: () => void;
  onToggleShortlist?: () => void;
  shortlisted?: boolean;
}) {
  if (error) {
    return <p className="pr-6 text-[12px] text-red-300">{error}</p>;
  }
  if (!preview) {
    return (
      <p className="flex items-center gap-2 pr-6 text-[12px] text-muted">
        <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-emerald-400" />
        {loading ? "Loading player…" : "Player preview"}
      </p>
    );
  }
  const secondary = preview.secondaryPositions.length
    ? ` · ${preview.secondaryPositions.join(", ")}`
    : "";
  return (
    <div className="flex flex-col gap-2">
      <div className="pr-5">
        <p className="truncate text-[13px] font-semibold leading-tight text-paper">
          {preview.name}
        </p>
        <p className="mt-0.5 flex min-w-0 items-center gap-1.5 text-[12px] text-muted">
          <span className="truncate">{preview.clubName}</span>
          {preview.injured ? (
            <span className="shrink-0 rounded border border-red-400/35 bg-red-400/10 px-1 text-[10px] font-semibold text-red-300">
              INJ
            </span>
          ) : null}
        </p>
      </div>
      <div className="flex flex-col gap-1.5 rounded-md border border-line-soft bg-ink-950/50 px-2.5 py-2 text-[12px]">
        <PreviewStat label="Position" value={`${preview.position}${secondary}`} />
        <PreviewStat label="Age" value={String(preview.age)} />
        <PreviewStat
          label="Assistant rating"
          value={`${(preview.starRating ?? 0).toFixed(1)} ★`}
          valueClass="text-amber-300"
        />
        <PreviewStat
          label="Condition"
          value={`${preview.condition}%`}
          valueClass={
            preview.condition >= 80
              ? "text-emerald-300"
              : preview.condition >= 60
                ? "text-lime-300"
                : preview.condition >= 45
                  ? "text-amber-300"
                  : "text-red-300"
          }
        />
        <PreviewStat label="Form" value={`${preview.form}/20`} />
        <div className="border-t border-line-soft pt-1.5">
          <PreviewStat
            label="Market value"
            value={formatMoney(preview.marketValue)}
            valueClass="text-amber-300"
          />
        </div>
        <div className="flex items-baseline justify-between gap-2 border-t border-line-soft pt-1.5">
          <span className="whitespace-nowrap text-[11px] uppercase tracking-[0.08em] text-faint">
            Contract
          </span>
          <span className="whitespace-nowrap tabnum text-[12px] text-paper">
            {formatDate(preview.contractExpiresIso)}
          </span>
        </div>
      </div>
      {onOpen || onToggleShortlist ? (
        <div className="flex items-center gap-1.5">
          {onOpen ? (
            <button
              type="button"
              onClick={onOpen}
              className="h-7 flex-1 rounded-md border border-steel-400/40 bg-steel-400/12 px-2 text-[12px] font-medium text-steel-100 hover:bg-steel-400/20"
            >
              Open Profile
            </button>
          ) : null}
          {onToggleShortlist ? (
            <button
              type="button"
              onClick={onToggleShortlist}
              className={cn(
                "h-7 rounded-md border px-2.5 text-[12px] font-medium",
                shortlisted
                  ? "border-amber-400/45 bg-amber-400/12 text-amber-200"
                  : "border-line bg-ink-850 text-muted hover:border-amber-400/40 hover:text-amber-300",
              )}
            >
              {shortlisted ? "Shortlisted" : "Shortlist"}
            </button>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}

function ClubPreviewBody({
  preview,
  loading,
  error,
  onOpen,
}: {
  preview: ClubPreview | null;
  loading: boolean;
  error: string | null;
  onOpen?: () => void;
}) {
  if (error) {
    return <p className="pr-6 text-[12px] text-red-300">{error}</p>;
  }
  if (!preview) {
    return (
      <p className="flex items-center gap-2 pr-6 text-[12px] text-muted">
        <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-emerald-400" />
        {loading ? "Loading club…" : "Club preview"}
      </p>
    );
  }
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center gap-2.5 pr-5">
        <ClubBadge
          shortName={preview.shortName}
          primaryColor={preview.primaryColor}
          secondaryColor={preview.secondaryColor}
          badgeShape={preview.badgeShape}
          badgePattern={preview.badgePattern}
          badgeMotif={preview.badgeMotif}
          badgeEstablished={preview.badgeEstablished}
          badgeText={preview.badgeText}
          size="md"
          title={preview.name}
        />
        <div className="min-w-0">
          <p className="truncate text-[13px] font-semibold leading-tight text-paper">
            {preview.name}
          </p>
          <p className="mt-0.5 truncate text-[12px] text-muted">
            {preview.leagueName} · Tier {preview.leagueTier}
          </p>
        </div>
      </div>
      <div className="grid grid-cols-2 gap-x-3 gap-y-1.5 rounded-md border border-line-soft bg-ink-950/50 px-2.5 py-2 text-[12px]">
        <PreviewStat
          label="League position"
          value={preview.position ? ordinal(preview.position) : "—"}
        />
        <PreviewStat label="Reputation" value={`${preview.reputation}/20`} />
        <div className="col-span-2 flex items-center justify-between gap-2">
          <span className="text-[11px] uppercase tracking-[0.08em] text-faint">Last 5</span>
          <span className="inline-flex items-center gap-1">
            {preview.form.length > 0 ? (
              preview.form.map((result, index) => <FormPill key={index} result={result} />)
            ) : (
              <span className="text-[12px] text-faint">—</span>
            )}
          </span>
        </div>
        <div className="col-span-2 border-t border-line-soft pt-1.5">
          <span className="rounded border border-amber-400/30 bg-amber-400/10 px-1.5 py-0.5 text-[11px] font-semibold text-amber-200">
            {preview.identityPresetLabel}
          </span>
          <span className="ml-1.5 text-[11px] text-faint">
            {preview.identityEthosLabel}
          </span>
        </div>
      </div>
      {onOpen ? (
        <button
          type="button"
          onClick={onOpen}
          className="h-7 w-full rounded-md border border-steel-400/40 bg-steel-400/12 px-2 text-[12px] font-medium text-steel-100 hover:bg-steel-400/20"
        >
          Open Club
        </button>
      ) : null}
    </div>
  );
}

function SynergyPreviewBody({ synergy }: { synergy: SynergyHoverData }) {
  const near = synergy.startsRemaining !== undefined;
  const requirement =
    SYNERGY_REQUIREMENTS[synergy.kind as SynergyKind] ?? "Attribute fit between both players.";
  return (
    <div className="flex flex-col gap-2">
      <div className="pr-5">
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="text-[13px] font-semibold leading-tight text-paper">
            {synergy.name}
          </span>
          <span
            className={cn(
              "rounded border px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-[0.06em]",
              synergy.tier === "iconic"
                ? "border-emerald-300/50 bg-emerald-400/15 text-emerald-200"
                : near
                  ? "border-amber-400/35 bg-amber-400/10 text-amber-300"
                  : "border-emerald-400/35 bg-emerald-400/10 text-emerald-300",
            )}
          >
            {synergy.tierLabel}
          </span>
        </div>
        <p className="mt-0.5 text-[12px] text-muted">
          {synergy.playerAName} + {synergy.playerBName} · {synergy.startsTogether} starts
          together
        </p>
      </div>
      <div className="flex flex-col gap-1.5 rounded-md border border-line-soft bg-ink-950/50 px-2.5 py-2 text-[12px]">
        <div>
          <p className="text-[11px] uppercase tracking-[0.08em] text-faint">Attribute fit</p>
          <p className="mt-0.5 leading-snug text-muted">{requirement}</p>
        </div>
        <div className="border-t border-line-soft pt-1.5">
          <p className="text-[11px] uppercase tracking-[0.08em] text-faint">Pitch bonus</p>
          <p className={cn("mt-0.5 leading-snug", near ? "text-amber-200" : "text-emerald-300")}>
            {synergy.effect}
          </p>
          {near ? (
            <p className="mt-1 text-[11px] font-medium text-amber-300">
              {synergy.startsRemaining} more start{synergy.startsRemaining === 1 ? "" : "s"}{" "}
              together to unlock {synergy.name}
            </p>
          ) : null}
        </div>
      </div>
    </div>
  );
}

function PreviewStat({
  label,
  value,
  valueClass,
}: {
  label: string;
  value: string;
  valueClass?: string;
}) {
  return (
    <div className="flex min-w-0 items-baseline justify-between gap-2">
      <span className="shrink-0 whitespace-nowrap text-[11px] uppercase tracking-[0.08em] text-faint">
        {label}
      </span>
      <span className={cn("whitespace-nowrap text-right tabnum text-paper", valueClass)}>
        {value}
      </span>
    </div>
  );
}

export function EntityHoverCard(props: EntityHoverCardProps) {
  const { children, className, kind } = props;
  const actions = useContext(HoverCardContext);
  const triggerRef = useRef<HTMLSpanElement>(null);
  const cardRef = useRef<HTMLDivElement>(null);
  const enterTimerRef = useRef<number | null>(null);
  const lockTimerRef = useRef<number | null>(null);
  const closeTimerRef = useRef<number | null>(null);
  const inTriggerRef = useRef(false);
  const inCardRef = useRef(false);
  const openRef = useRef(false);
  const [open, setOpen] = useState(false);
  const [locked, setLocked] = useState(false);
  const [coords, setCoords] = useState<Coords>({ left: 8, top: 8 });
  const [playerPreview, setPlayerPreview] = useState<PlayerPreview | null>(null);
  const [clubPreview, setClubPreview] = useState<ClubPreview | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const entityId = kind === "player" || kind === "club" ? props.id : null;

  const clearTimer = (ref: React.MutableRefObject<number | null>) => {
    if (ref.current !== null) {
      window.clearTimeout(ref.current);
      ref.current = null;
    }
  };

  const clearAllTimers = useCallback(() => {
    clearTimer(enterTimerRef);
    clearTimer(lockTimerRef);
    clearTimer(closeTimerRef);
  }, []);

  const closeCard = useCallback(() => {
    clearTimer(enterTimerRef);
    clearTimer(lockTimerRef);
    clearTimer(closeTimerRef);
    inTriggerRef.current = false;
    inCardRef.current = false;
    openRef.current = false;
    setOpen(false);
    setLocked(false);
  }, []);

  useEffect(() => () => clearAllTimers(), [clearAllTimers]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        closeCard();
      }
    };
    const onScrollOrResize = () => closeCard();
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("resize", onScrollOrResize);
    window.addEventListener("scroll", onScrollOrResize, true);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("resize", onScrollOrResize);
      window.removeEventListener("scroll", onScrollOrResize, true);
    };
  }, [open, closeCard]);

  const fetchPreview = useCallback(() => {
    if (kind === "synergy" || entityId === null) return;
    setLoading(true);
    setError(null);
    if (kind === "player") {
      void commands
        .getPlayerPreview(entityId)
        .then((preview) => {
          setPlayerPreview(preview);
          setError(null);
        })
        .catch((cause: unknown) =>
          setError(cause instanceof Error ? cause.message : String(cause)),
        )
        .finally(() => setLoading(false));
    } else {
      void commands
        .getClubPreview(entityId)
        .then((preview) => {
          setClubPreview(preview);
          setError(null);
        })
        .catch((cause: unknown) =>
          setError(cause instanceof Error ? cause.message : String(cause)),
        )
        .finally(() => setLoading(false));
    }
  }, [entityId, kind]);

  const openCard = useCallback(() => {
    const trigger = triggerRef.current;
    if (!trigger) return;
    const rect = trigger.getBoundingClientRect();
    const left = Math.min(
      Math.max(8, rect.left),
      Math.max(8, window.innerWidth - CARD_WIDTH - 8),
    );
    const estimatedHeight = kind === "synergy" ? 200 : 290;
    const below = window.innerHeight - rect.bottom >= estimatedHeight || rect.top < estimatedHeight;
    setCoords(
      below
        ? { left, top: rect.bottom + 8 }
        : { left, bottom: window.innerHeight - rect.top + 8 },
    );
    openRef.current = true;
    setOpen(true);
  }, [kind]);

  const scheduleClose = useCallback(() => {
    clearTimer(closeTimerRef);
    closeTimerRef.current = window.setTimeout(() => {
      if (!inTriggerRef.current && !inCardRef.current) closeCard();
    }, CLOSE_DELAY_MS);
  }, [closeCard]);

  const handleTriggerEnter = () => {
    clearTimer(closeTimerRef);
    inTriggerRef.current = true;
    if (kind !== "synergy") fetchPreview();
    if (!openRef.current) {
      clearTimer(enterTimerRef);
      enterTimerRef.current = window.setTimeout(() => {
        openCard();
      }, OPEN_DELAY_MS);
    }
    if (!locked) {
      clearTimer(lockTimerRef);
      lockTimerRef.current = window.setTimeout(() => {
        if (openRef.current) setLocked(true);
      }, LOCK_DELAY_MS);
    }
  };

  const handleTriggerLeave = () => {
    inTriggerRef.current = false;
    clearTimer(enterTimerRef);
    if (!locked) clearTimer(lockTimerRef);
    if (openRef.current) scheduleClose();
  };

  const handleCardEnter = () => {
    inCardRef.current = true;
    clearTimer(closeTimerRef);
    clearTimer(enterTimerRef);
    clearTimer(lockTimerRef);
    if (openRef.current) setLocked(true);
  };

  const handleCardLeave = () => {
    inCardRef.current = false;
    scheduleClose();
  };

  const closeAndNavigate = (route: Route) => {
    closeCard();
    if (kind !== "synergy") props.onNavigate?.(route);
  };

  let body: ReactNode = null;
  if (kind === "player") {
    const shortlisted = actions?.shortlistedIds.has(props.id) ?? false;
    body = (
      <PlayerPreviewBody
        preview={playerPreview}
        loading={loading}
        error={error}
        onOpen={
          props.onNavigate
            ? () => closeAndNavigate({ kind: "player", playerId: props.id })
            : undefined
        }
        onToggleShortlist={
          actions
            ? () => {
                actions.toggleShortlist(props.id);
              }
            : undefined
        }
        shortlisted={shortlisted}
      />
    );
  } else if (kind === "club") {
    body = (
      <ClubPreviewBody
        preview={clubPreview}
        loading={loading}
        error={error}
        onOpen={
          props.onNavigate
            ? () => closeAndNavigate({ kind: "club", clubId: props.id })
            : undefined
        }
      />
    );
  } else {
    body = <SynergyPreviewBody synergy={props.synergy} />;
  }

  return (
    <span
      ref={triggerRef}
      className={cn("relative inline-flex min-w-0 max-w-full align-baseline", className)}
      onMouseEnter={handleTriggerEnter}
      onMouseLeave={handleTriggerLeave}
    >
      {children}
      {open ? (
        <CardShell
          locked={locked}
          coords={coords}
          cardRef={cardRef}
          onMouseEnter={handleCardEnter}
          onMouseLeave={handleCardLeave}
        >
          {body}
        </CardShell>
      ) : null}
    </span>
  );
}
