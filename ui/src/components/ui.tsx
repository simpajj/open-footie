import type { ReactNode } from "react";

import type { Route } from "../lib/history";
import {
  attributeClass,
  cn,
  conditionClass,
  conditionTextClass,
  formResultClass,
  moraleClass,
  moraleLabel,
  moraleSymbol,
  positionClass,
} from "../lib/format";

export type Navigate = (route: Route) => void;

export function Panel({
  title,
  right,
  children,
  className,
  bodyClassName,
}: {
  title?: ReactNode;
  right?: ReactNode;
  children: ReactNode;
  className?: string;
  bodyClassName?: string;
}) {
  return (
    <section className={cn("panel flex min-w-0 flex-col", className)}>
      {title ? (
        <header className="flex h-9 shrink-0 items-center justify-between gap-3 border-b border-line-soft px-3">
          <div className="min-w-0 text-[10px] font-semibold tracking-[0.18em] text-muted">
            {title}
          </div>
          {right ? <div className="flex shrink-0 items-center gap-2">{right}</div> : null}
        </header>
      ) : null}
      <div className={cn("min-h-0 flex-1", bodyClassName)}>{children}</div>
    </section>
  );
}

export function Metric({
  label,
  value,
  hint,
  tone = "text-paper",
  className,
}: {
  label: string;
  value: ReactNode;
  hint?: ReactNode;
  tone?: string;
  className?: string;
}) {
  return (
    <div className={cn("min-w-0 px-3 py-2", className)}>
      <p className="truncate text-[9px] font-medium tracking-[0.16em] text-faint">{label}</p>
      <p className={cn("mt-1 truncate text-base font-semibold tabnum", tone)}>{value}</p>
      {hint ? <p className="mt-0.5 truncate text-[10px] text-faint">{hint}</p> : null}
    </div>
  );
}

export function PositionBadge({
  code,
  group,
  className,
}: {
  code: string;
  group?: string;
  className?: string;
}) {
  const tone = positionClass(group ?? codeGroup(code));
  return (
    <span
      className={cn(
        "inline-flex h-[18px] min-w-[30px] items-center justify-center border px-1 text-[9px] font-semibold tracking-[0.04em]",
        tone,
        className,
      )}
    >
      {code}
    </span>
  );
}

function codeGroup(code: string): string {
  if (code === "GK") return "GK";
  if (["DC", "DL", "DR", "SW", "WB"].includes(code)) return "DEF";
  if (["DM", "MC", "ML", "MR", "AM", "AML", "AMR"].includes(code)) return "MID";
  return "ATT";
}

export function ConditionBar({
  value,
  showValue = true,
  className,
}: {
  value: number;
  showValue?: boolean;
  className?: string;
}) {
  return (
    <div className={cn("flex items-center gap-1.5", className)} title={`Condition ${value}%`}>
      <div className="h-[5px] w-14 overflow-hidden bg-ink-800">
        <div
          className={cn("h-full", conditionClass(value))}
          style={{ width: `${Math.max(2, Math.min(100, value))}%` }}
        />
      </div>
      {showValue ? (
        <span className={cn("w-7 text-right text-[10px] tabnum", conditionTextClass(value))}>
          {value}
        </span>
      ) : null}
    </div>
  );
}

export function MoraleMeter({
  value,
  showLabel = false,
}: {
  value: number;
  showLabel?: boolean;
}) {
  return (
    <span
      className={cn("inline-flex items-center gap-1 text-[11px]", moraleClass(value))}
      title={`Morale ${value}/20 — ${moraleLabel(value)}`}
    >
      <span className="text-[9px]">{moraleSymbol(value)}</span>
      <span className="tabnum">{value}</span>
      {showLabel ? <span className="text-[10px]">{moraleLabel(value)}</span> : null}
    </span>
  );
}

export function FormPills({
  results,
  className,
  empty = "—",
}: {
  results: string[];
  className?: string;
  empty?: string;
}) {
  if (results.length === 0) {
    return <span className={cn("text-[10px] text-faint", className)}>{empty}</span>;
  }
  return (
    <span className={cn("inline-flex items-center gap-1", className)}>
      {results.map((result, index) => (
        <span
          key={`${result}-${index}`}
          className={cn(
            "inline-flex h-[16px] w-[16px] items-center justify-center border text-[9px] font-bold",
            formResultClass(result),
          )}
        >
          {result}
        </span>
      ))}
    </span>
  );
}

export function AttributeValue({
  value,
  bar = false,
}: {
  value: number;
  bar?: boolean;
}) {
  return (
    <span className="inline-flex items-center justify-end gap-1.5">
      {bar ? (
        <span className="h-[3px] w-6 overflow-hidden bg-ink-800">
          <span
            className={cn(
              "block h-full",
              value >= 15 ? "bg-gold" : value >= 10 ? "bg-muted" : "bg-line",
            )}
            style={{ width: `${(value / 20) * 100}%` }}
          />
        </span>
      ) : null}
      <span className={cn("w-5 text-right tabnum", attributeClass(value))}>{value}</span>
    </span>
  );
}

export function EntityLink({
  kind,
  id,
  label,
  onNavigate,
  className,
  title,
}: {
  kind: "player" | "club" | "match";
  id: number;
  label: string;
  onNavigate: Navigate;
  className?: string;
  title?: string;
}) {
  return (
    <button
      type="button"
      className={cn("entity-link focus-ring max-w-full truncate", className)}
      title={title ?? label}
      onClick={(event) => {
        event.stopPropagation();
        if (kind === "player") {
          onNavigate({ kind: "player", playerId: id });
        } else if (kind === "club") {
          onNavigate({ kind: "club", clubId: id });
        } else {
          onNavigate({ kind: "match", fixtureId: id });
        }
      }}
    >
      {label}
    </button>
  );
}

export function Crest({
  primary,
  secondary,
  size = 28,
  label,
}: {
  primary: string;
  secondary: string;
  size?: number;
  label?: string;
}) {
  return (
    <span
      className="relative inline-flex shrink-0 items-center justify-center border border-line"
      style={{
        width: size,
        height: size,
        background: `linear-gradient(135deg, ${primary} 0 50%, ${secondary} 50% 100%)`,
      }}
      title={label}
    >
      <span className="absolute inset-[3px] border border-black/30" />
    </span>
  );
}

export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="inline-flex h-[17px] min-w-[17px] items-center justify-center border border-line bg-ink-850 px-1 text-[9px] text-muted">
      {children}
    </kbd>
  );
}

export function LoadingBlock({ label = "LOADING" }: { label?: string }) {
  return (
    <div className="flex h-full min-h-40 items-center justify-center">
      <span className="border border-line bg-ink-900 px-4 py-2 text-[10px] tracking-[0.2em] text-faint">
        {label}…
      </span>
    </div>
  );
}

export function EmptyState({ title, body }: { title: string; body?: string }) {
  return (
    <div className="flex h-full min-h-44 flex-col items-center justify-center gap-2 px-4 text-center">
      <p className="text-[11px] font-semibold tracking-[0.16em] text-muted">{title}</p>
      {body ? <p className="max-w-md text-[11px] leading-relaxed text-faint">{body}</p> : null}
    </div>
  );
}

export function ErrorBlock({ message }: { message: string }) {
  return (
    <div className="border border-danger/40 bg-danger/5 px-3 py-2 text-[11px] leading-relaxed text-danger">
      {message}
    </div>
  );
}


/**
 * Crisp pencil affordance used by the Player, Club, and League editor entry
 * points. It stays a text-sized icon so it never shouts over the data.
 */
export function PencilButton({
  onClick,
  label = "Edit",
  active = false,
}: {
  onClick: () => void;
  label?: string;
  active?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-label={label}
      title={label}
      className={cn(
        "inline-flex h-7 items-center gap-1.5 border px-2 text-[9px] font-semibold tracking-[0.12em]",
        active
          ? "border-gold/55 bg-gold/15 text-gold hover:bg-gold/25"
          : "border-line bg-ink-850 text-muted hover:border-gold/45 hover:text-gold",
      )}
    >
      <svg viewBox="0 0 16 16" className="h-3 w-3" aria-hidden="true">
        <path
          d="M11.7 1.9a1.6 1.6 0 0 1 2.3 2.3L5.4 12.8l-3.1 0.9 0.9-3.1 8.5-8.7Z"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.3"
          strokeLinejoin="round"
        />
        <path d="M9.8 3.9l2.3 2.3" fill="none" stroke="currentColor" strokeWidth="1.3" />
      </svg>
      {label.toUpperCase()}
    </button>
  );
}
