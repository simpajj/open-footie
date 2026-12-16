import { useMemo, useState } from "react";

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
import { cn, formatDate, formatMoney, ratingClass } from "../lib/format";
import type { ScoutFocus, ScoutingReport, TransferMarket } from "../lib/models";

const POSITION_FILTERS = [
  ["all", "All positions"],
  ["GK", "Goalkeeper"],
  ["DEF", "Defence"],
  ["MID", "Midfield"],
  ["ATT", "Attack"],
] as const;

const AGE_BRACKETS = [
  ["any", "Any age"],
  ["wonderkids", "Wonderkids (U21)"],
  ["prime", "Prime (21-28)"],
  ["experienced", "Experienced (29+)"],
] as const;

const POSITION_GROUPS = [
  ["any", "Any position"],
  ["gk", "Goalkeeper"],
  ["def", "Defence"],
  ["mid", "Midfield"],
  ["att", "Attack"],
] as const;

const GRADE_RANK: Record<string, number> = { A: 0, B: 1, C: 2 };

function rangeText(low: number, high: number) {
  return low === high ? String(low) : `${low}–${high}`;
}

export function ScoutingTab({
  market,
  busy,
  error,
  shortlist,
  onNavigate,
  onToggleShortlist,
  onAction,
}: {
  market: TransferMarket | null;
  busy: string | null;
  error: string | null;
  shortlist: Set<number>;
  onNavigate: Navigate;
  onToggleShortlist: (playerId: number) => void;
  onAction: (name: string, action: () => Promise<TransferMarket>) => Promise<void>;
}) {
  const [editingScout, setEditingScout] = useState<number | null>(null);
  const [gradeFilter, setGradeFilter] = useState("all");
  const [positionFilter, setPositionFilter] = useState("all");
  const [undismissedOnly, setUndismissedOnly] = useState(true);

  const reports = useMemo(() => {
    if (!market) return [];
    return market.scoutingReports
      .filter((report) => {
        if (undismissedOnly && report.dismissed) return false;
        if (gradeFilter !== "all" && report.grade !== gradeFilter) return false;
        if (positionFilter !== "all" && report.positionGroup !== positionFilter) return false;
        return true;
      })
      .toSorted(
        (first, second) =>
          (GRADE_RANK[first.grade] ?? 9) - (GRADE_RANK[second.grade] ?? 9) ||
          second.id - first.id,
      );
  }, [market, gradeFilter, positionFilter, undismissedOnly]);

  if (!market) {
    return (
      <Panel title="Scouting" className="min-h-0 flex-1">
        <div className="p-3">
          {error ? <ErrorBlock message={error} /> : <LoadingBlock label="Loading scouting network" />}
        </div>
      </Panel>
    );
  }

  return (
    <div className="grid min-h-0 flex-1 gap-3 overflow-y-auto xl:grid-cols-[minmax(0,0.88fr)_minmax(0,1.12fr)]">
      {error ? (
        <div className="xl:col-span-2">
          <ErrorBlock message={error} />
        </div>
      ) : null}

      <Panel
        title="Assignments"
        right={
          <span className="text-[13px] tabnum text-faint">
            {market.scoutCount}/{market.scoutCap} scout slots
          </span>
        }
        bodyClassName="flex flex-col gap-2 p-2.5"
      >
        {market.scoutFocus.length === 0 ? (
          <EmptyState
            title="No scouts hired"
            body="Hire scouts in Club → Staff. Upgrade the Scouting Network to unlock more slots."
          />
        ) : (
          market.scoutFocus.map((scout) => {
            const assignment = scout.assignment;
            const editing = editingScout === scout.scoutId;
            return (
              <div
                key={scout.scoutId}
                className="rounded-md border border-line bg-ink-950 p-2.5"
              >
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <EntityLink
                        kind="staff"
                        id={scout.scoutId}
                        label={scout.scoutName}
                        onNavigate={onNavigate}
                        className="truncate text-[13px] font-medium text-paper"
                      />
                      <Badge tone="sky">{scout.regionSpecialtyName}</Badge>
                      {assignment?.paused ? <Badge tone="amber">Paused</Badge> : null}
                    </div>
                    <p className="mt-0.5 text-[13px] text-faint">
                      JA <span className={ratingClass(scout.judgingAbility)}>{scout.judgingAbility}</span>
                      {" · "}JP{" "}
                      <span className={ratingClass(scout.judgingPotential)}>
                        {scout.judgingPotential}
                      </span>
                      {assignment ? ` · ${assignment.reportsFiled} reports filed` : ""}
                    </p>
                    {assignment ? (
                      <p className="mt-1 text-[13px] text-muted">
                        {assignment.targetLeagueName ??
                          assignment.targetNationName ??
                          "Worldwide"}
                        {assignment.positionGroup !== "any"
                          ? ` · ${assignment.positionGroupLabel}`
                          : ""}
                        {assignment.ageBracket !== "any"
                          ? ` · ${assignment.ageBracketLabel}`
                          : ""}
                        {assignment.expiringContractsOnly ? " · Expiring contracts" : ""}
                        {assignment.fitsClubIdentityOnly ? " · Fits identity" : ""}
                        {assignment.paused
                          ? ""
                          : ` · next report in ${Math.max(1, assignment.daysUntilEvaluation)}d`}
                      </p>
                    ) : (
                      <p className="mt-1 text-[13px] text-faint">No focus assigned.</p>
                    )}
                  </div>
                  <div className="flex shrink-0 flex-wrap items-center gap-1.5">
                    {assignment ? (
                      <button
                        type="button"
                        disabled={busy !== null}
                        onClick={() =>
                          void onAction(`pause-${scout.scoutId}`, () =>
                            commands.pauseScoutingAssignment(
                              scout.scoutId,
                              !assignment.paused,
                            ),
                          )
                        }
                        className="h-6 rounded border border-line px-2 text-[13px] text-muted hover:border-amber-400/40 hover:text-amber-300 disabled:opacity-40"
                      >
                        {assignment.paused ? "Resume" : "Pause"}
                      </button>
                    ) : null}
                    <button
                      type="button"
                      disabled={busy !== null}
                      onClick={() =>
                        setEditingScout((value) => (value === scout.scoutId ? null : scout.scoutId))
                      }
                      className="h-6 rounded border border-emerald-400/40 bg-emerald-400/10 px-2 text-[13px] font-medium text-emerald-300 hover:bg-emerald-400/20 disabled:opacity-40"
                    >
                      {assignment ? (editing ? "Close" : "Edit") : editing ? "Close" : "Assign focus"}
                    </button>
                  </div>
                </div>
                {editing ? (
                  <AssignmentEditor
                    scout={scout}
                    market={market}
                    busy={busy}
                    onAction={onAction}
                    onSaved={() => setEditingScout(null)}
                  />
                ) : null}
              </div>
            );
          })
        )}
      </Panel>

      <Panel
        title={`Scouting reports · ${reports.length}`}
        right={
          <div className="flex flex-wrap items-center gap-1.5">
            <select
              value={gradeFilter}
              onChange={(event) => setGradeFilter(event.target.value)}
              className="h-7 rounded border border-line bg-ink-950 px-2 text-[13px] text-paper outline-none focus:border-emerald-400/40"
              aria-label="Filter by grade"
            >
              <option value="all" className="bg-ink-900">All grades</option>
              <option value="A" className="bg-ink-900">Grade A</option>
              <option value="B" className="bg-ink-900">Grade B</option>
              <option value="C" className="bg-ink-900">Grade C</option>
            </select>
            <select
              value={positionFilter}
              onChange={(event) => setPositionFilter(event.target.value)}
              className="h-7 rounded border border-line bg-ink-950 px-2 text-[13px] text-paper outline-none focus:border-emerald-400/40"
              aria-label="Filter by position"
            >
              {POSITION_FILTERS.map(([value, label]) => (
                <option key={value} value={value} className="bg-ink-900">
                  {label}
                </option>
              ))}
            </select>
            <button
              type="button"
              onClick={() => setUndismissedOnly((value) => !value)}
              className={cn(
                "h-7 rounded border px-2 text-[13px]",
                undismissedOnly
                  ? "border-emerald-400/35 bg-emerald-400/10 text-emerald-300"
                  : "border-line bg-ink-950 text-faint hover:text-muted",
              )}
            >
              Undismissed
            </button>
          </div>
        }
        bodyClassName="flex flex-col gap-2 p-2.5"
      >
        {reports.length === 0 ? (
          <EmptyState
            title="No scouting reports"
            body="Assign a scout to a nation or league and advance the calendar. Reports arrive as the network works."
          />
        ) : (
          reports.map((report) => (
            <ReportCard
              key={report.id}
              report={report}
              market={market}
              busy={busy}
              shortlisted={shortlist.has(report.playerId)}
              onNavigate={onNavigate}
              onToggleShortlist={onToggleShortlist}
              onAction={onAction}
            />
          ))
        )}
      </Panel>
    </div>
  );
}

function AssignmentEditor({
  scout,
  market,
  busy,
  onAction,
  onSaved,
}: {
  scout: ScoutFocus;
  market: TransferMarket;
  busy: string | null;
  onAction: (name: string, action: () => Promise<TransferMarket>) => Promise<void>;
  onSaved: () => void;
}) {
  const assignment = scout.assignment;
  const [targetNation, setTargetNation] = useState(
    assignment?.targetNation ? String(assignment.targetNation) : "",
  );
  const [targetLeague, setTargetLeague] = useState(
    assignment?.targetLeague ? String(assignment.targetLeague) : "",
  );
  const [positionGroup, setPositionGroup] = useState(assignment?.positionGroup ?? "any");
  const [ageBracket, setAgeBracket] = useState(assignment?.ageBracket ?? "any");
  const [expiringOnly, setExpiringOnly] = useState(assignment?.expiringContractsOnly ?? false);
  const [fitsIdentityOnly, setFitsIdentityOnly] = useState(
    assignment?.fitsClubIdentityOnly ?? false,
  );

  const leagues = useMemo(() => {
    if (!targetNation) return market.scoutingLeagues;
    return market.scoutingLeagues.filter(
      (league) => league.nationId === Number(targetNation),
    );
  }, [market.scoutingLeagues, targetNation]);

  const save = async () => {
    await onAction(`assign-${scout.scoutId}`, () =>
      commands.setScoutingAssignment({
        scoutId: scout.scoutId,
        targetNation: targetNation ? Number(targetNation) : null,
        targetLeague: targetLeague ? Number(targetLeague) : null,
        positionGroup,
        ageBracket,
        expiringContractsOnly: expiringOnly,
        fitsClubIdentityOnly: fitsIdentityOnly,
        paused: assignment?.paused ?? false,
      }),
    );
    onSaved();
  };

  return (
    <div className="mt-2.5 rounded-md border border-emerald-400/20 bg-emerald-400/[0.03] p-2.5">
      <div className="grid grid-cols-2 gap-2 lg:grid-cols-4">
        <label className="flex flex-col gap-0.5 text-[12px] text-faint">
          Nation
          <select
            value={targetNation}
            onChange={(event) => {
              const next = event.target.value;
              setTargetNation(next);
              if (next && targetLeague) {
                const league = market.scoutingLeagues.find(
                  (entry) => String(entry.id) === targetLeague,
                );
                if (league && String(league.nationId) !== next) setTargetLeague("");
              }
            }}
            className="h-7 rounded border border-line bg-ink-950 px-1.5 text-[13px] text-paper outline-none focus:border-emerald-400/40"
          >
            <option value="" className="bg-ink-900">Worldwide</option>
            {market.scoutingNations.map((nation) => (
              <option key={nation.id} value={nation.id} className="bg-ink-900">
                {nation.name}
              </option>
            ))}
          </select>
        </label>
        <label className="flex flex-col gap-0.5 text-[12px] text-faint">
          League
          <select
            value={targetLeague}
            onChange={(event) => setTargetLeague(event.target.value)}
            className="h-7 rounded border border-line bg-ink-950 px-1.5 text-[13px] text-paper outline-none focus:border-emerald-400/40"
          >
            <option value="" className="bg-ink-900">Any league</option>
            {leagues.map((league) => (
              <option key={league.id} value={league.id} className="bg-ink-900">
                {league.name} (T{league.tier})
              </option>
            ))}
          </select>
        </label>
        <label className="flex flex-col gap-0.5 text-[12px] text-faint">
          Position
          <select
            value={positionGroup}
            onChange={(event) => setPositionGroup(event.target.value)}
            className="h-7 rounded border border-line bg-ink-950 px-1.5 text-[13px] text-paper outline-none focus:border-emerald-400/40"
          >
            {POSITION_GROUPS.map(([value, label]) => (
              <option key={value} value={value} className="bg-ink-900">
                {label}
              </option>
            ))}
          </select>
        </label>
        <label className="flex flex-col gap-0.5 text-[12px] text-faint">
          Age
          <select
            value={ageBracket}
            onChange={(event) => setAgeBracket(event.target.value)}
            className="h-7 rounded border border-line bg-ink-950 px-1.5 text-[13px] text-paper outline-none focus:border-emerald-400/40"
          >
            {AGE_BRACKETS.map(([value, label]) => (
              <option key={value} value={value} className="bg-ink-900">
                {label}
              </option>
            ))}
          </select>
        </label>
      </div>
      <div className="mt-2 flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <Toggle
            label="Expiring contracts only"
            checked={expiringOnly}
            onChange={() => setExpiringOnly((value) => !value)}
          />
          <Toggle
            label="Fits club identity"
            checked={fitsIdentityOnly}
            onChange={() => setFitsIdentityOnly((value) => !value)}
          />
        </div>
        <div className="flex items-center gap-1.5">
          <button
            type="button"
            disabled={busy !== null}
            onClick={onSaved}
            className="h-7 rounded border border-line px-2.5 text-[13px] text-muted hover:text-paper disabled:opacity-40"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={busy !== null}
            onClick={() => void save()}
            className="h-7 rounded border border-emerald-400/40 bg-emerald-400/10 px-2.5 text-[13px] font-medium text-emerald-300 hover:bg-emerald-400/20 disabled:opacity-40"
          >
            {busy === `assign-${scout.scoutId}` ? "Saving…" : "Save focus"}
          </button>
        </div>
      </div>
    </div>
  );
}

function ReportCard({
  report,
  market,
  busy,
  shortlisted,
  onNavigate,
  onToggleShortlist,
  onAction,
}: {
  report: ScoutingReport;
  market: TransferMarket;
  busy: string | null;
  shortlisted: boolean;
  onNavigate: Navigate;
  onToggleShortlist: (playerId: number) => void;
  onAction: (name: string, action: () => Promise<TransferMarket>) => Promise<void>;
}) {
  const canBid = report.freeAgent || market.windowOpen;
  const gradeTone = report.grade === "A" ? "emerald" : report.grade === "B" ? "sky" : "neutral";
  const keyStats: Array<[string, keyof typeof report.attributesLow]> = [
    ["Fin", "finishing"],
    ["Pas", "passing"],
    ["Dri", "dribbling"],
    ["Tac", "tackling"],
    ["Pac", "pace"],
    ["Gk", "goalkeeping"],
  ];
  return (
    <div
      className={cn(
        "rounded-md border border-line bg-ink-950 p-2.5",
        report.dismissed && "opacity-55",
      )}
    >
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-1.5">
            <Badge tone={gradeTone}>Grade {report.grade}</Badge>
            <PositionBadge code={report.position} group={report.positionGroup} />
            <EntityLink
              kind="player"
              id={report.playerId}
              label={report.playerName}
              onNavigate={onNavigate}
              className="text-[13px] font-medium text-paper"
            />
            <span className="text-[13px] text-faint">
              {report.clubId ? (
                <EntityLink
                  kind="club"
                  id={report.clubId}
                  label={report.clubName}
                  onNavigate={onNavigate}
                  className="font-normal text-faint"
                />
              ) : (
                report.clubName
              )}{" "}
              · age {report.age} · {report.nation}
            </span>
            {report.dismissed ? <Badge tone="neutral">Dismissed</Badge> : null}
          </div>
          <p className="mt-1 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[13px]">
            <Badge tone="amber">{report.potentialBandLabel}</Badge>
            <span className="tabnum text-muted">
              CA {rangeText(report.abilityLow, report.abilityHigh)}
            </span>
            <span className="text-faint">
              Scout:{" "}
              <EntityLink
                kind="staff"
                id={report.scoutId}
                label={report.scoutName}
                onNavigate={onNavigate}
                className="font-normal text-faint"
              />{" "}
              · {formatDate(report.createdOnIso)}
            </span>
          </p>
        </div>
        <div className="shrink-0 text-right text-[13px]">
          <p className="tabnum text-paper">
            Est. fee{" "}
            <span className="text-amber-300">
              {report.freeAgent ? "Free" : formatMoney(report.estimatedFee)}
            </span>
          </p>
          <p className="tabnum text-faint">
            Est. wage {formatMoney(report.estimatedWage)}/wk · {report.suggestedRoleLabel}
          </p>
        </div>
      </div>

      <div className="mt-2 grid grid-cols-3 gap-1 rounded border border-line bg-ink-925/40 p-1.5 sm:grid-cols-6">
        {keyStats.map(([label, key]) => (
          <div key={label} className="text-center">
            <p className="text-[11px] uppercase tracking-[0.12em] text-faint">{label}</p>
            <p className="tabnum text-[13px] text-paper">
              {rangeText(report.attributesLow[key], report.attributesHigh[key])}
            </p>
          </div>
        ))}
      </div>

      <div className="mt-2 grid gap-1 text-[13px] sm:grid-cols-2">
        <ul className="flex flex-col gap-0.5">
          {report.pros.map((bullet) => (
            <li key={bullet} className="text-emerald-300/90">
              <span className="mr-1 text-emerald-400">+</span>
              {bullet}
            </li>
          ))}
        </ul>
        <ul className="flex flex-col gap-0.5">
          {report.cons.map((bullet) => (
            <li key={bullet} className="text-amber-200/85">
              <span className="mr-1 text-amber-400">−</span>
              {bullet}
            </li>
          ))}
        </ul>
      </div>

      <div className="mt-2 flex flex-wrap items-center justify-end gap-1.5 border-t border-line pt-2">
        <button
          type="button"
          onClick={() => onToggleShortlist(report.playerId)}
          className={cn(
            "h-7 rounded border px-2.5 text-[13px] font-medium",
            shortlisted
              ? "border-amber-400/40 bg-amber-400/10 text-amber-300"
              : "border-line bg-ink-850 text-muted hover:border-amber-400/40 hover:text-amber-300",
          )}
        >
          {shortlisted ? "Shortlisted" : "Shortlist"}
        </button>
        <button
          type="button"
          disabled={busy !== null || !canBid || report.dismissed}
          title={report.dismissed ? "Restore this report first" : !canBid ? "The transfer window is closed." : undefined}
          onClick={() =>
            void onAction(`bid-${report.id}`, () =>
              commands.submitTransferBid({
                playerId: report.playerId,
                fee: report.freeAgent ? 0 : report.estimatedFee,
                wage: report.estimatedWage,
                contractYears: 3,
                role: report.suggestedRole,
              }),
            )
          }
          className="h-7 rounded border border-emerald-400/40 bg-emerald-400/10 px-2.5 text-[13px] font-medium text-emerald-300 hover:bg-emerald-400/20 disabled:cursor-not-allowed disabled:opacity-40"
        >
          Make bid
        </button>
        <button
          type="button"
          disabled={busy !== null}
          onClick={() =>
            void onAction(`dismiss-${report.id}`, () =>
              commands.setScoutingReportDismissed(report.id, !report.dismissed),
            )
          }
          className="h-7 rounded border border-line px-2.5 text-[13px] text-muted hover:border-red-400/30 hover:text-red-300 disabled:opacity-40"
        >
          {report.dismissed ? "Restore" : "Dismiss"}
        </button>
      </div>
    </div>
  );
}

function Toggle({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onChange}
      className={cn(
        "inline-flex h-[23px] items-center gap-1 rounded border px-1.5 text-[13px]",
        checked
          ? "border-emerald-400/35 bg-emerald-400/10 text-emerald-300"
          : "border-line bg-ink-950 text-faint hover:text-muted",
      )}
    >
      <span className={cn("h-1.5 w-1.5 rounded-full", checked ? "bg-emerald-400" : "bg-line")} />
      {label}
    </button>
  );
}
