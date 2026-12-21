import type { ReactNode } from "react";

import type { Route } from "../lib/history";
import { EntityHoverCard } from "./EntityHoverCard";
import { CheckIcon } from "./icons";
import {
  attributeBarClass,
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
        <header className="flex h-[38px] shrink-0 items-center justify-between gap-3 border-b border-line px-3.5">
          <div className="min-w-0 truncate text-[13px] font-semibold tracking-[0.01em] text-paper">
            {title}
          </div>
          {right ? <div className="flex shrink-0 items-center gap-2">{right}</div> : null}
        </header>
      ) : null}
      <div className={cn("min-h-0 flex-1", bodyClassName)}>{children}</div>
    </section>
  );
}

export function PageHeader({
  eyebrow,
  title,
  subtitle,
  actions,
}: {
  eyebrow?: string;
  title: string;
  subtitle?: ReactNode;
  actions?: ReactNode;
}) {
  return (
    <div className="flex flex-wrap items-end justify-between gap-3">
      <div className="min-w-0">
        {eyebrow ? (
          <p className="text-[12px] font-semibold uppercase tracking-[0.16em] text-faint">
            {eyebrow}
          </p>
        ) : null}
        <h1 className="mt-0.5 truncate text-[20px] font-semibold leading-tight tracking-[-0.015em] text-paper">
          {title}
        </h1>
        {subtitle ? (
          <div className="mt-1 text-[13px] leading-relaxed text-muted">{subtitle}</div>
        ) : null}
      </div>
      {actions ? <div className="flex shrink-0 flex-wrap items-center gap-2">{actions}</div> : null}
    </div>
  );
}

export function SectionLabel({
  children,
  right,
  className,
}: {
  children: ReactNode;
  right?: ReactNode;
  className?: string;
}) {
  return (
    <div className={cn("flex items-center justify-between gap-2", className)}>
      <span className="text-[12px] font-semibold uppercase tracking-[0.15em] text-faint">
        {children}
      </span>
      {right}
    </div>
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
    <div className={cn("min-w-0 px-3.5 py-2.5", className)}>
      <p className="truncate text-[12px] font-medium uppercase tracking-[0.14em] text-faint">
        {label}
      </p>
      <p className={cn("mt-1 truncate text-[16px] font-semibold tabnum leading-none", tone)}>
        {value}
      </p>
      {hint ? <p className="mt-1 truncate text-[13px] text-faint">{hint}</p> : null}
    </div>
  );
}

export function Badge({
  children,
  tone = "neutral",
  className,
  title,
}: {
  children: ReactNode;
  tone?: "neutral" | "emerald" | "amber" | "red" | "sky" | "orange";
  className?: string;
  title?: string;
}) {
  const tones: Record<string, string> = {
    neutral: "border-line bg-ink-800 text-muted",
    emerald: "border-emerald-400/30 bg-emerald-400/10 text-emerald-300",
    amber: "border-amber-400/30 bg-amber-400/10 text-amber-300",
    red: "border-red-400/30 bg-red-400/10 text-red-300",
    sky: "border-sky-400/25 bg-sky-400/10 text-sky-300",
    orange: "border-orange-400/30 bg-orange-400/10 text-orange-300",
  };
  return (
    <span
      title={title}
      className={cn(
        "inline-flex h-[22px] items-center gap-1 whitespace-nowrap rounded border px-2 text-[12px] font-semibold",
        tones[tone],
        className,
      )}
    >
      {children}
    </span>
  );
}

export function PositionBadge({
  code,
  group,
  className,
  title,
}: {
  code: string;
  group?: string;
  className?: string;
  title?: string;
}) {
  const tone = positionClass(group ?? codeGroup(code));
  return (
    <span
      title={title}
      className={cn(
        "inline-flex h-[21px] min-w-[32px] items-center justify-center rounded border px-1 text-[12px] font-semibold tabnum",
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
    <div className={cn("flex items-center gap-2", className)} title={`Condition ${value}%`}>
      <div className="h-[4px] w-14 overflow-hidden rounded-full bg-ink-700">
        <div
          className={cn("h-full rounded-full", conditionClass(value))}
          style={{ width: `${Math.max(3, Math.min(100, value))}%` }}
        />
      </div>
      {showValue ? (
        <span className={cn("w-7 text-right text-[13px] tabnum", conditionTextClass(value))}>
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
      className={cn("inline-flex items-center gap-1 text-[13px]", moraleClass(value))}
      title={`Morale ${value}/20 — ${moraleLabel(value)}`}
    >
      <span className="text-[12px]">{moraleSymbol(value)}</span>
      <span className="tabnum">{value}</span>
      {showLabel ? <span className="text-[13px] text-muted">{moraleLabel(value)}</span> : null}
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
    return <span className={cn("text-[13px] text-faint", className)}>{empty}</span>;
  }
  return (
    <span className={cn("inline-flex items-center gap-1", className)}>
      {results.map((result, index) => (
        <span
          key={`${result}-${index}`}
          className={cn(
            "inline-flex h-[20px] w-[20px] items-center justify-center rounded border text-[12px] font-semibold",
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
  highlight = false,
}: {
  value: number;
  bar?: boolean;
  highlight?: boolean;
}) {
  return (
    <span className="inline-flex items-center justify-end gap-1.5">
      {highlight ? (
        <span className="h-1 w-1 rounded-full bg-emerald-400/80" title="Key attribute" />
      ) : null}
      {bar ? (
        <span className="h-[3px] w-8 overflow-hidden rounded-full bg-ink-700">
          <span
            className={cn("block h-full rounded-full", attributeBarClass(value))}
            style={{ width: `${(value / 20) * 100}%` }}
          />
        </span>
      ) : null}
      <span className={cn("w-5 text-right tabnum", attributeClass(value))}>{value}</span>
    </span>
  );
}

export type LinkKind = "player" | "club" | "match" | "staff";

export type LinkEntity = {
  kind: LinkKind;
  id: number;
  label: string;
  aliases?: string[];
};

export function EntityLink({
  kind,
  id,
  label,
  onNavigate,
  className,
  title,
}: {
  kind: LinkKind;
  id: number;
  label: string;
  onNavigate: Navigate;
  className?: string;
  title?: string;
}) {
  const button = (
    <button
      type="button"
      className={cn("entity-link focus-ring max-w-full truncate font-medium", className)}
      title={title ?? label}
      onClick={(event) => {
        event.stopPropagation();
        if (kind === "player") {
          onNavigate({ kind: "player", playerId: id });
        } else if (kind === "club") {
          onNavigate({ kind: "club", clubId: id });
        } else if (kind === "staff") {
          onNavigate({ kind: "staff", staffId: id });
        } else {
          onNavigate({ kind: "match", fixtureId: id });
        }
      }}
    >
      {label}
    </button>
  );
  if (kind === "player" || kind === "club") {
    return (
      <EntityHoverCard kind={kind} id={id} onNavigate={onNavigate}>
        {button}
      </EntityHoverCard>
    );
  }
  return button;
}

function escapeRegExp(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/// Render prose with clickable mentions for a supplied entity list. Longest
/// aliases win, so a full club name is preferred over its short code.
export function LinkifiedText({
  text,
  entities,
  onNavigate,
  className,
}: {
  text: string;
  entities: LinkEntity[];
  onNavigate: Navigate;
  className?: string;
}) {
  const candidates = entities
    .flatMap((entity) =>
      [entity.label, ...(entity.aliases ?? [])]
        .filter((alias) => alias.trim().length > 0)
        .map((alias) => ({ alias, entity })),
    )
    .sort((first, second) => second.alias.length - first.alias.length);
  if (candidates.length === 0) {
    return <span className={className}>{text}</span>;
  }
  const pattern = new RegExp(
    candidates.map((candidate) => escapeRegExp(candidate.alias)).join("|"),
    "g",
  );
  const parts: ReactNode[] = [];
  let cursor = 0;
  let match: RegExpExecArray | null = pattern.exec(text);
  let key = 0;
  while (match) {
    if (match.index > cursor) {
      parts.push(text.slice(cursor, match.index));
    }
    const candidate = candidates.find((entry) => entry.alias === match?.[0]);
    if (candidate) {
      parts.push(
        <EntityLink
          key={`link-${key++}`}
          kind={candidate.entity.kind}
          id={candidate.entity.id}
          label={match[0]}
          onNavigate={onNavigate}
          className="font-medium"
        />,
      );
    } else {
      parts.push(match[0]);
    }
    cursor = match.index + match[0].length;
    match = pattern.exec(text);
  }
  if (cursor < text.length) {
    parts.push(text.slice(cursor));
  }
  return <span className={className}>{parts}</span>;
}

export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="inline-flex h-[18px] min-w-[18px] items-center justify-center rounded border border-line bg-ink-800 px-1 text-[12px] font-medium text-muted">
      {children}
    </kbd>
  );
}

export function LoadingBlock({ label = "Loading" }: { label?: string }) {
  return (
    <div className="flex h-full min-h-40 items-center justify-center">
      <div className="flex items-center gap-2.5 text-[13px] text-muted">
        <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-emerald-400" />
        {label}…
      </div>
    </div>
  );
}

export function EmptyState({ title, body }: { title: string; body?: string }) {
  return (
    <div className="flex h-full min-h-44 flex-col items-center justify-center gap-2 px-4 text-center">
      <p className="text-[13px] font-semibold text-paper">{title}</p>
      {body ? <p className="max-w-md text-[13px] leading-relaxed text-muted">{body}</p> : null}
    </div>
  );
}

export function ErrorBlock({ message }: { message: string }) {
  return (
    <div className="rounded-md border border-red-400/30 bg-red-400/[0.06] px-3 py-2 text-[13px] leading-relaxed text-red-300">
      {message}
    </div>
  );
}

export function Segmented<T extends string>({
  options,
  value,
  onChange,
  disabled = false,
  className,
}: {
  options: Array<{ value: T; label: string }>;
  value: T;
  onChange: (value: T) => void;
  disabled?: boolean;
  className?: string;
}) {
  return (
    <div className={cn("inline-flex items-center", className)}>
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          disabled={disabled}
          onClick={() => onChange(option.value)}
          className={cn(
            "-ml-px h-7 border px-2.5 text-[13px] font-medium first:ml-0 first:rounded-l-md last:rounded-r-md",
            value === option.value ? "segmented-active relative z-10" : "segmented",
            disabled && "opacity-45",
          )}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

export function IconButton({
  children,
  onClick,
  label,
  disabled = false,
  className,
}: {
  children: ReactNode;
  onClick: () => void;
  label: string;
  disabled?: boolean;
  className?: string;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      aria-label={label}
      title={label}
      className={cn(
        "inline-flex h-8 w-8 items-center justify-center rounded-md border border-line bg-ink-850 text-muted transition-colors hover:bg-ink-800 hover:text-paper disabled:opacity-30",
        className,
      )}
    >
      {children}
    </button>
  );
}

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
        "inline-flex h-7 items-center gap-1.5 rounded-md border px-2 text-[13px] font-medium",
        active
          ? "border-amber-400/45 bg-amber-400/10 text-amber-300 hover:bg-amber-400/15"
          : "border-line bg-ink-850 text-muted hover:bg-ink-800 hover:text-amber-300",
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
      {label}
    </button>
  );
}

/** Small, consistent empty affordance for tables that must keep their layout. */
export function TableEmptyRow({
  colSpan,
  message,
}: {
  colSpan: number;
  message: string;
}) {
  return (
    <tr>
      <td colSpan={colSpan} className="px-3 py-8 text-center text-[13px] text-muted">
        {message}
      </td>
    </tr>
  );
}


/** Subtle visual cue for a field whose draft value differs from its baseline. */
export function dirtyFieldClass(dirty: boolean): string {
  return dirty
    ? "border-amber-400/60 bg-amber-400/[0.06]"
    : "border-line bg-ink-950";
}

export function SavedPill({ message = "Saved" }: { message?: string }) {
  return (
    <span
      role="status"
      className="inline-flex h-[22px] items-center gap-1 rounded-full border border-emerald-400/35 bg-emerald-400/10 px-2 text-[12px] font-semibold text-emerald-300"
    >
      <CheckIcon size={11} />
      {message}
    </span>
  );
}

export function EditorActions({
  dirty,
  saving,
  saved,
  hint,
  onSave,
  onSaveClose,
  onCancel,
}: {
  dirty: boolean;
  saving: boolean;
  saved?: boolean;
  hint?: string;
  onSave: () => void;
  onSaveClose: () => void;
  onCancel: () => void;
}) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-2 border-t border-line-soft pt-2">
      <div className="flex min-h-[22px] items-center gap-2 text-[13px] text-faint">
        {hint ? <span>{hint}</span> : null}
        {saved ? <SavedPill /> : null}
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <button
          type="button"
          onClick={onCancel}
          className="h-7 rounded-md border border-line bg-ink-850 px-2.5 text-[13px] text-muted hover:bg-ink-800 hover:text-paper"
        >
          Cancel
        </button>
        <button
          type="button"
          onClick={onSave}
          disabled={saving || !dirty}
          className="h-7 rounded-md border border-amber-400/40 bg-amber-400/10 px-2.5 text-[13px] font-medium text-amber-300 hover:bg-amber-400/20 disabled:opacity-40"
        >
          {saving ? "Saving…" : "Apply changes"}
        </button>
        <button
          type="button"
          onClick={onSaveClose}
          disabled={saving || !dirty}
          className="h-7 rounded-md border border-amber-400/45 bg-amber-400/12 px-2.5 text-[13px] font-semibold text-amber-300 hover:bg-amber-400/20 disabled:opacity-40"
        >
          {saving ? "Saving…" : "Save & Close"}
        </button>
      </div>
    </div>
  );
}
