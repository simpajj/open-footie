import { useEffect, useState } from "react";

import { commands } from "../bindings";
import {
  Badge,
  EmptyState,
  EntityLink,
  ErrorBlock,
  LoadingBlock,
  Panel,
  PositionBadge,
  type Navigate,
} from "../components/ui";
import { cn } from "../lib/format";
import type {
  ClubAnalytics,
  DepthChartCandidate,
  DepthChartSlot,
  RecruitmentPriority,
} from "../lib/models";

function scoreTone(score: number): string {
  if (score >= 75) return "text-emerald-300";
  if (score >= 62) return "text-sky-300";
  if (score >= 50) return "text-amber-300";
  return "text-red-300";
}

function depthFitTone(tier: DepthChartCandidate["identityTier"]): "emerald" | "sky" | "neutral" {
  if (tier === "strong_fit") return "emerald";
  if (tier === "good_fit") return "sky";
  return "neutral";
}

function potentialTier(potential: number): string {
  if (potential >= 160) return "Elite";
  if (potential >= 135) return "High";
  if (potential >= 115) return "Promising";
  return "Development";
}

function depthSignalClass(candidate: DepthChartCandidate): string {
  if (candidate.isAcademy) return "text-sky-300";
  const rating = candidate.averageRating ?? 0;
  if (candidate.apps > 0 && rating > 0) {
    if (rating >= 7.2) return "text-emerald-300";
    if (rating >= 6.5) return "text-amber-300";
    return "text-red-300";
  }
  if (candidate.form >= 14) return "text-emerald-300";
  if (candidate.form >= 10) return "text-amber-300";
  return "text-red-300";
}

function qualitySignal(candidate: DepthChartCandidate): string {
  if (candidate.isAcademy) {
    return `Scout: ${potentialTier(candidate.potential)} · Pot ${candidate.potential}`;
  }
  const rating = candidate.averageRating ?? 0;
  if (candidate.apps > 0 && rating > 0) {
    return `Avg ${rating.toFixed(2)}`;
  }
  return `Form ${candidate.form}`;
}

type DepthStatus = "emerald" | "amber" | "red";

function depthStatus(slot: DepthChartSlot): DepthStatus {
  const candidates = [slot.first, slot.second, slot.third].filter(
    Boolean,
  ) as DepthChartCandidate[];
  if (!slot.first || slot.optionsCount === 0 || slot.first.outOfPosition) return "red";
  if (
    slot.thin ||
    candidates.some((candidate) => candidate.starterElsewhere || candidate.outOfPosition)
  ) {
    return "amber";
  }
  return "emerald";
}

function depthStatusLabel(status: DepthStatus): string {
  if (status === "emerald") return "Solid depth — 2+ natural/secondary options";
  if (status === "amber") return "Thin or relying on a starter borrowed from another slot";
  return "Critical gap — no natural/secondary option";
}

function DepthCell({
  candidate,
  slotPosition,
  onNavigate,
  starter = false,
}: {
  candidate: DepthChartCandidate | null | undefined;
  slotPosition: string;
  onNavigate: Navigate;
  starter?: boolean;
}) {
  if (!candidate) {
    return (
      <div
        className={cn(
          "flex min-h-[72px] items-center rounded-md border border-dashed px-2.5 py-2 text-[13px] text-faint",
          starter ? "border-steel-400/25 bg-steel-400/[0.025]" : "border-line/70 bg-ink-950/30",
        )}
      >
        — no option
      </div>
    );
  }
  const isRetrainingForSlot = candidate.retrainingPosition === slotPosition;
  return (
    <div
      className={cn(
        "flex min-w-0 flex-col gap-1.5 rounded-md border p-2 transition-colors",
        starter
          ? "border-steel-400/35 bg-steel-400/[0.06] shadow-[inset_2px_0_0_0_rgba(116,168,213,0.55)]"
          : "border-line/80 bg-ink-900/60",
      )}
    >
      <div className="flex min-w-0 items-start justify-between gap-2">
        <div className="flex min-w-0 flex-wrap items-center gap-1.5">
          <EntityLink
            kind="player"
            id={candidate.playerId}
            label={candidate.name}
            onNavigate={onNavigate}
            className="truncate text-paper"
          />
          {candidate.isAcademy ? (
            <span className="rounded border border-sky-400/25 bg-sky-400/10 px-1 text-[11px] font-semibold text-sky-300">
              U19
            </span>
          ) : null}
        </div>
        {candidate.identityTier === "neutral" ? null : candidate.outOfPosition ? (
          <Badge
            tone="neutral"
            className="h-[18px] shrink-0 px-1.5 text-[11px] opacity-75"
            title="Club identity fit is muted while covering out of position"
          >
            {candidate.identityTierLabel}
          </Badge>
        ) : (
          <Badge
            tone={depthFitTone(candidate.identityTier)}
            className="h-[18px] shrink-0 px-1.5 text-[11px]"
          >
            {candidate.identityTierLabel}
          </Badge>
        )}
      </div>
      <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[12px] text-muted">
        <span>{candidate.position}</span>
        <span>
          {candidate.isNatural
            ? "Natural"
            : candidate.isSecondary
              ? "Secondary"
              : "Out of pos"}
        </span>
        <span>Age {candidate.age}</span>
        <span>Exp {candidate.contractExpiryYear}</span>
      </div>
      <div className="flex flex-wrap items-center gap-1.5">
        <span
          className={cn(
            "rounded border border-line/70 bg-ink-950/60 px-1.5 py-0.5 text-[11px] font-medium tabnum",
            depthSignalClass(candidate),
          )}
        >
          {qualitySignal(candidate)}
        </span>
        {candidate.starterElsewhere ? (
          <Badge tone="amber" className="h-[18px] px-1.5 text-[11px]">
            Starter at {candidate.starterElsewhere}
          </Badge>
        ) : null}
        {candidate.outOfPosition ? (
          <Badge tone="red" className="h-[18px] px-1.5 text-[11px]">
            Out of pos
          </Badge>
        ) : null}
        {candidate.sharedCover ? (
          <Badge tone="sky" className="h-[18px] px-1.5 text-[11px]">
            Shared cover
          </Badge>
        ) : null}
        {isRetrainingForSlot ? (
          <Badge tone="sky" className="h-[18px] px-1.5 text-[11px]">
            Retraining → {slotPosition} ({candidate.retrainingProgress}%)
          </Badge>
        ) : null}
      </div>
    </div>
  );
}

function PriorityCard({
  priority,
  onScout,
}: {
  priority: RecruitmentPriority;
  onScout: () => void;
}) {
  return (
    <div className="flex flex-col gap-2 rounded-md border border-amber-400/25 bg-amber-400/[0.04] px-2.5 py-2">
      <div>
        <div className="flex items-center justify-between gap-2">
          <span className="text-[12px] font-semibold uppercase tracking-[0.1em] text-amber-300">
            {priority.group}
          </span>
          <span className={cn("text-[12px] font-semibold tabnum", scoreTone(priority.fitRating))}>
            {priority.fitRating}% fit
          </span>
        </div>
        <p className="mt-1 text-[13px] font-semibold leading-snug text-paper">{priority.headline}</p>
        <p className="mt-1 text-[12px] leading-relaxed text-muted">{priority.detail}</p>
      </div>
      <button
        type="button"
        onClick={onScout}
        className="mt-auto h-7 rounded border border-steel-400/40 bg-steel-400/10 px-2.5 text-[12px] font-semibold text-steel-200 hover:bg-steel-400/20"
      >
        Scout upgrades
      </button>
    </div>
  );
}

export function SquadDepthTab({
  clubId,
  onNavigate,
}: {
  clubId: number;
  onNavigate: Navigate;
}) {
  const [analytics, setAnalytics] = useState<ClubAnalytics | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setAnalytics(null);
    void commands
      .getClubAnalytics(clubId)
      .then((next) => {
        if (!cancelled) setAnalytics(next);
      })
      .catch((cause: unknown) => {
        if (!cancelled) setError(cause instanceof Error ? cause.message : String(cause));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [clubId]);

  if (loading) {
    return (
      <Panel title="Squad depth" className="min-h-[280px]">
        <LoadingBlock label="Building positional depth chart" />
      </Panel>
    );
  }

  if (error || !analytics) {
    return (
      <Panel title="Squad depth" className="min-h-[280px]">
        <div className="p-3">
          <ErrorBlock message={error ?? "No depth data available for this club."} />
        </div>
      </Panel>
    );
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-auto">
      <Panel
        title={`Positional Depth Chart · ${analytics.depthFormation}`}
        right={
          <span className="text-[12px] text-muted">
            Primary/secondary fit only · thin slots flagged
          </span>
        }
      >
        <table className="w-full min-w-[1020px] border-collapse text-left text-[13px]">
          <thead className="sticky top-0 z-20 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
            <tr>
              <th className="h-8 w-40 px-2.5 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                Slot
              </th>
              <th className="h-8 border-l-2 border-l-steel-400/50 bg-steel-400/[0.06] px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-steel-100">
                1st · Starter
              </th>
              <th className="h-8 border-l border-line/70 px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                2nd · Backup
              </th>
              <th className="h-8 border-l border-line/70 px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                3rd · Reserve / U19
              </th>
            </tr>
          </thead>
          <tbody>
            {analytics.depthChart.map((slot) => {
              const required = slot.slotCount > 1 ? 3 : 2;
              const status = depthStatus(slot);
              const slotLabel =
                slot.slotCount > 1 ? `${slot.position} ${slot.slotNumber}` : slot.position;
              return (
                <tr
                  key={`${slot.position}-${slot.slotNumber}`}
                  className={cn(
                    "border-b border-line-soft/60 last:border-b-0",
                    slot.thin &&
                      (slot.optionsCount === 0 ? "bg-red-400/[0.04]" : "bg-amber-400/[0.03]"),
                  )}
                >
                  <td className="px-2.5 py-2 align-top">
                    <div className="flex items-center gap-1.5">
                      <span
                        title={depthStatusLabel(status)}
                        aria-label={depthStatusLabel(status)}
                        className={cn(
                          "inline-block h-2.5 w-2.5 shrink-0 rounded-full",
                          status === "emerald" &&
                            "bg-emerald-400 shadow-[0_0_6px_rgba(52,211,153,0.55)]",
                          status === "amber" && "bg-amber-400 shadow-[0_0_6px_rgba(251,191,36,0.5)]",
                          status === "red" && "bg-red-400 shadow-[0_0_6px_rgba(248,113,113,0.55)]",
                        )}
                      />
                      <PositionBadge
                        code={slotLabel}
                        className="min-w-[34px] whitespace-nowrap px-1.5"
                      />
                    </div>
                    {slot.thin ? (
                      <div className="mt-1.5 flex flex-col items-start gap-1">
                        <Badge tone={slot.optionsCount === 0 ? "red" : "amber"}>
                          {slot.optionsCount === 0
                            ? "No cover"
                            : `Thin · ${slot.optionsCount}/${required}`}
                        </Badge>
                        <p className="text-[11px] text-muted">
                          {slot.optionsCount} in-position option
                          {slot.optionsCount === 1 ? "" : "s"}
                        </p>
                        <button
                          type="button"
                          onClick={() =>
                            onNavigate({
                              kind: "search",
                              tab: "search",
                              position: slot.position,
                              fitsIdentity: true,
                            })
                          }
                          className="text-[12px] font-semibold text-steel-300 hover:text-steel-200"
                        >
                          Scout upgrades →
                        </button>
                      </div>
                    ) : (
                      <p className="mt-1 text-[12px] text-muted">
                        {slot.optionsCount} in-position option
                        {slot.optionsCount === 1 ? "" : "s"}
                      </p>
                    )}
                  </td>
                  <td className="border-l-2 border-l-steel-400/45 bg-steel-400/[0.035] px-2 py-2 align-top">
                    <DepthCell
                      candidate={slot.first}
                      slotPosition={slot.position}
                      onNavigate={onNavigate}
                      starter
                    />
                  </td>
                  <td className="border-l border-line/70 px-2 py-2 align-top">
                    <DepthCell
                      candidate={slot.second}
                      slotPosition={slot.position}
                      onNavigate={onNavigate}
                    />
                  </td>
                  <td className="border-l border-line/70 px-2 py-2 align-top">
                    <DepthCell
                      candidate={slot.third}
                      slotPosition={slot.position}
                      onNavigate={onNavigate}
                    />
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </Panel>

      <Panel
        title="Recruitment Priorities"
        right={
          <span className="text-[12px] text-muted">
            {analytics.presetLabel} · {analytics.priorities.length} focus areas
          </span>
        }
        bodyClassName="p-3"
      >
        {analytics.priorities.length > 0 ? (
          <div className="grid gap-2.5 lg:grid-cols-3">
            {analytics.priorities.map((priority) => (
              <PriorityCard
                key={priority.group}
                priority={priority}
                onScout={() =>
                  onNavigate({
                    kind: "search",
                    tab: "search",
                    position: priority.group,
                    fitsIdentity: true,
                  })
                }
              />
            ))}
          </div>
        ) : (
          <EmptyState
            title="No urgent priorities"
            body="The squad covers the active identity's key units well."
          />
        )}
      </Panel>
    </div>
  );
}
