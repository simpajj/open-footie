import type { FederationDirectiveView } from "../bindings";

export function FederationBadge({
  directive,
  inlineSummary = false,
}: {
  directive: FederationDirectiveView;
  inlineSummary?: boolean;
}) {
  return (
    <span
      title={`${directive.headline} — ${directive.effectSummary} (${directive.seasonRange})`}
      className="inline-flex max-w-full flex-wrap items-center gap-x-1.5 gap-y-0.5 rounded-full border border-violet-400/30 bg-violet-400/10 px-2 py-0.5 text-[12px] text-violet-200"
    >
      <span className="font-semibold uppercase tracking-[0.10em] text-violet-300/90">
        Federation era
      </span>
      <span className="font-semibold text-paper">{directive.kindLabel}</span>
      <span className="text-violet-300/70">· {directive.seasonRange}</span>
      {inlineSummary ? (
        <span className="text-muted">— {directive.effectSummary}</span>
      ) : null}
    </span>
  );
}
