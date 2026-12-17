import { useEffect, useState } from "react";

import { commands } from "../bindings";
import {
  Badge,
  EntityLink,
  ErrorBlock,
  LoadingBlock,
  Metric,
  Panel,
  SectionLabel,
  type Navigate,
} from "../components/ui";
import { formatDate, formatMoney, ratingClass } from "../lib/format";
import type { StaffMember } from "../lib/models";

export function StaffScreen({
  staffId,
  onNavigate,
}: {
  staffId: number;
  onNavigate: Navigate;
}) {
  const [staff, setStaff] = useState<StaffMember | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setStaff(null);
    void commands
      .getStaff(staffId)
      .then((next) => {
        if (!cancelled) setStaff(next);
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
  }, [staffId]);

  if (loading) {
    return (
      <Panel title="Staff profile" className="h-full">
        <LoadingBlock label="Loading staff profile" />
      </Panel>
    );
  }

  if (error || !staff) {
    return (
      <Panel title="Staff profile" className="h-full">
        <div className="p-3">
          <ErrorBlock message={error ?? "Staff member not found."} />
        </div>
      </Panel>
    );
  }

  const isScout = staff.role === "scout";
  return (
    <div className="flex h-full min-h-0 flex-col gap-3 overflow-y-auto pr-0.5">
      <div className="panel flex flex-wrap items-start justify-between gap-3 p-3.5">
        <div className="min-w-0">
          <SectionLabel>Staff profile</SectionLabel>
          <div className="mt-1 flex flex-wrap items-center gap-2">
            <h1 className="truncate text-[22px] font-semibold tracking-[-0.02em] text-paper">
              {staff.name}
            </h1>
            <Badge tone="sky">{staff.roleLabel}</Badge>
            <Badge tone="neutral">{staff.nationality}</Badge>
            {staff.lineageLabel ? <Badge tone="amber">{staff.lineageLabel}</Badge> : null}
          </div>
          <p className="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1 text-[13px] text-muted">
            <span>{staff.age} years old</span>
            <span className="text-faint">·</span>
            {staff.clubId ? (
              <EntityLink
                kind="club"
                id={staff.clubId}
                label={staff.clubName}
                onNavigate={onNavigate}
                className="text-muted"
              />
            ) : (
              <span>Free agent</span>
            )}
            <span className="text-faint">·</span>
            <span>{formatMoney(staff.wageWeekly)}/wk</span>
            <span className="text-faint">·</span>
            <span>contract to {formatDate(staff.contractExpiryIso)}</span>
          </p>
        </div>
        <div className="flex items-center gap-2">
          {staff.clubId ? (
            <button
              type="button"
              onClick={() => onNavigate({ kind: "club", clubId: staff.clubId ?? 0 })}
              className="h-8 rounded-md border border-line bg-ink-850 px-2.5 text-[13px] text-muted hover:bg-ink-800 hover:text-paper"
            >
              Open club
            </button>
          ) : null}
        </div>
      </div>

      <div className="grid grid-cols-2 overflow-hidden rounded-lg border border-line bg-ink-850 sm:grid-cols-3 xl:grid-cols-5">
        <Metric
          label="Rating"
          value={<span className={ratingClass(staff.rating)}>{staff.rating}/20</span>}
          className="border-b border-r border-line"
        />
        {isScout ? (
          <>
            <Metric
              label="Judging ability"
              value={<span className={ratingClass(staff.judgingAbility)}>{staff.judgingAbility}/20</span>}
              className="border-b border-r border-line"
            />
            <Metric
              label="Judging potential"
              value={<span className={ratingClass(staff.judgingPotential)}>{staff.judgingPotential}/20</span>}
              className="border-b border-r border-line"
            />
            <Metric
              label="Region"
              value={staff.regionSpecialtyName ?? "Worldwide"}
              className="border-b border-r border-line"
            />
          </>
        ) : null}
        <Metric
          label="Compensation"
          value={staff.compensation > 0 ? formatMoney(staff.compensation) : "None"}
          className="border-b border-line"
        />
      </div>

      <div className="grid gap-3 lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
        <Panel title="Role & impact" bodyClassName="p-3.5">
          <p className="text-[13px] leading-relaxed text-muted">{staff.effectHint}</p>
          {staff.mentorClubName ? (
            <p className="mt-2 text-[12px] text-faint">
              Club lineage: <span className="text-muted">{staff.mentorClubName}</span>
            </p>
          ) : null}
          {staff.assignmentSummary ? (
            <div className="mt-3 rounded-md border border-line bg-ink-950 p-2.5">
              <p className="text-[12px] font-semibold uppercase tracking-[0.14em] text-faint">
                Scouting focus
              </p>
              <p className="mt-1 text-[13px] text-muted">{staff.assignmentSummary}</p>
            </div>
          ) : null}
        </Panel>
        <Panel title="Contract" bodyClassName="p-3.5">
          <div className="flex flex-col gap-2 text-[13px]">
            <div className="flex items-center justify-between gap-2">
              <span className="text-faint">Weekly wage</span>
              <span className="tabnum text-paper">{formatMoney(staff.wageWeekly)}</span>
            </div>
            <div className="flex items-center justify-between gap-2">
              <span className="text-faint">Contract expiry</span>
              <span className="tabnum text-paper">{formatDate(staff.contractExpiryIso)}</span>
            </div>
            <div className="flex items-center justify-between gap-2">
              <span className="text-faint">Current club</span>
              {staff.clubId ? (
                <EntityLink
                  kind="club"
                  id={staff.clubId}
                  label={staff.clubName}
                  onNavigate={onNavigate}
                  className="text-paper"
                />
              ) : (
                <span className="text-muted">Free agent</span>
              )}
            </div>
          </div>
        </Panel>
      </div>
    </div>
  );
}
