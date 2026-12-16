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

function DepthCell({
  candidate,
  slotPosition,
  onNavigate,
}: {
  candidate: DepthChartCandidate | null | undefined;
  slotPosition: string;
  onNavigate: Navigate;
}) {
  if (!candidate) {
    return <span className="text-[13px] text-faint">— no option</span>;
  }
  const isRetrainingForSlot = candidate.retrainingPosition === slotPosition;
  return (
    <div className="flex min-w-0 items-start justify-between gap-2">
      <div className="flex min-w-0 flex-col gap-1">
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
        <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[12px] text-slate-300/85">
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
        {candidate.starterElsewhere || candidate.outOfPosition || isRetrainingForSlot ? (
          <div className="flex flex-wrap items-center gap-1">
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
            {isRetrainingForSlot ? (
              <Badge tone="sky" className="h-[18px] px-1.5 text-[11px]">
                Retraining → {slotPosition} ({candidate.retrainingProgress}%)
              </Badge>
            ) : null}
          </div>
        ) : null}
      </div>
      <div className="flex w-[78px] shrink-0 justify-end">
        <Badge
          tone={depthFitTone(candidate.identityTier)}
          className="h-[18px] px-1.5 text-[11px]"
        >
          {candidate.identityTier === "neutral" ? "Neutral" : candidate.identityTierLabel}
        </Badge>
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
        className="mt-auto h-7 rounded border border-emerald-400/40 bg-emerald-400/10 px-2.5 text-[12px] font-semibold text-emerald-300 hover:bg-emerald-400/20"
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
          <span className="text-[12px] text-faint">
            Primary/secondary fit only · thin slots flagged
          </span>
        }
        bodyClassName="overflow-auto"
      >
        <table className="w-full min-w-[900px] border-collapse text-left text-[13px]">
          <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
            <tr>
              <th className="h-8 w-36 px-2.5 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                Slot
              </th>
              <th className="h-8 px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                1st · Starter
              </th>
              <th className="h-8 px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                2nd · Backup
              </th>
              <th className="h-8 px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                3rd · Reserve / U19
              </th>
            </tr>
          </thead>
          <tbody>
            {analytics.depthChart.map((slot) => {
              const required = slot.slotCount > 1 ? 3 : 2;
              return (
                <tr
                  key={slot.position}
                  className={cn(
                    "border-b border-line-soft/60 last:border-b-0",
                    slot.thin &&
                      (slot.optionsCount === 0 ? "bg-red-400/[0.05]" : "bg-amber-400/[0.04]"),
                  )}
                >
                  <td className="px-2.5 py-2 align-top">
                    <div className="flex items-center gap-1.5">
                      <PositionBadge code={slot.position} className="min-w-[34px]" />
                      {slot.slotCount > 1 ? (
                        <span className="text-[12px] tabnum text-faint">×{slot.slotCount}</span>
                      ) : null}
                    </div>
                    {slot.thin ? (
                      <div className="mt-1.5 flex flex-col items-start gap-1">
                        <Badge tone={slot.optionsCount === 0 ? "red" : "amber"}>
                          {slot.optionsCount === 0
                            ? "No cover"
                            : `Thin · ${slot.optionsCount}/${required}`}
                        </Badge>
                        <p className="text-[11px] text-faint">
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
                          className="text-[12px] font-semibold text-emerald-300 hover:text-emerald-200"
                        >
                          Scout upgrades →
                        </button>
                      </div>
                    ) : (
                      <p className="mt-1 text-[12px] text-faint">
                        {slot.optionsCount} in-position option
                        {slot.optionsCount === 1 ? "" : "s"}
                      </p>
                    )}
                  </td>
                  <td className="px-2 py-2 align-top">
                    <DepthCell
                      candidate={slot.first}
                      slotPosition={slot.position}
                      onNavigate={onNavigate}
                    />
                  </td>
                  <td className="px-2 py-2 align-top">
                    <DepthCell
                      candidate={slot.second}
                      slotPosition={slot.position}
                      onNavigate={onNavigate}
                    />
                  </td>
                  <td className="px-2 py-2 align-top">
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
          <span className="text-[12px] text-faint">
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
