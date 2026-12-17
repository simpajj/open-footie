import { useCallback, useEffect, useMemo, useState } from "react";

import { commands } from "../bindings";
import type { FacilityEditorRequest, StaffEditorRequest } from "../bindings";
import { ClubBadge } from "../components/ClubBadge";
import { ClubRecordsPanel } from "../components/ClubRecordsPanel";
import { SeasonWrappedScrapbook } from "../components/SeasonWrappedScrapbook";
import { ClubKit } from "../components/ClubKit";
import {
  Badge,
  ConditionBar,
  EditorActions,
  EmptyState,
  EntityLink,
  ErrorBlock,
  LoadingBlock,
  Metric,
  MoraleMeter,
  Panel,
  PencilButton,
  PositionBadge,
  SavedPill,
  Segmented,
  SectionLabel,
  dirtyFieldClass,
  type Navigate,
} from "../components/ui";
import { cn, formatDate, formatMoney, ordinal, ratingClass } from "../lib/format";
import type { Club, ClubOperations, FacilityCard, StaffMember } from "../lib/models";
import { AnalyticsTab } from "./AnalyticsTab";
import { FinancesScreen } from "./FinancesScreen";
import { IdentityTab } from "./IdentityTab";

type Tab = "profile" | "identity" | "analytics" | "facilities" | "staff" | "finances";
type StaffRole = StaffMember["role"];

const TABS: Array<{ value: Tab; label: string }> = [
  { value: "profile", label: "Profile" },
  { value: "identity", label: "Identity" },
  { value: "analytics", label: "Analytics" },
  { value: "facilities", label: "Facilities" },
  { value: "staff", label: "Staff" },
  { value: "finances", label: "Finances" },
];

const ROLE_FILTERS: Array<{ value: "all" | StaffRole; label: string }> = [
  { value: "all", label: "All roles" },
  { value: "assistant_manager", label: "Assistant" },
  { value: "first_team_coach", label: "Coach" },
  { value: "goalkeeping_coach", label: "GK Coach" },
  { value: "head_of_youth", label: "Youth Chief" },
  { value: "scout", label: "Scout" },
];

const ROLE_LABELS: Record<StaffRole, string> = {
  assistant_manager: "Assistant Manager",
  first_team_coach: "First Team Coach",
  goalkeeping_coach: "Goalkeeping Coach",
  head_of_youth: "Head of Youth",
  scout: "Scout",
};

const KIT_PATTERN_LABELS: Record<Club["homeKitPattern"], string> = {
  solid: "Solid",
  stripes: "Stripes",
  hoops: "Hoops",
  sash: "Sash",
  halves: "Halves",
  contrast_sleeves: "Contrast sleeves",
};

const BADGE_SHAPE_LABELS: Record<Club["badgeShape"], string> = {
  heater: "Heater",
  modern_crest: "Modern crest",
  roundel: "Roundel",
  pointed: "Pointed",
  classic_shield: "Classic shield",
};

const BADGE_PATTERN_LABELS: Record<Club["badgePattern"], string> = {
  solid: "Solid",
  halves: "Halves",
  vertical_stripes: "Vertical stripes",
  sash: "Sash",
  quarters: "Quarters",
  chevron: "Chevron",
};

const BADGE_MOTIF_LABELS: Record<Club["badgeMotif"], string> = {
  monogram: "Monogram",
  star: "Star",
  crown: "Crown",
  ball: "Ball",
  laurel: "Laurel",
  lion: "Lion",
  eagle: "Eagle",
  stag: "Stag",
  anchor: "Anchor",
  oak: "Oak",
  none: "None",
};

export function ClubOperationsScreen({
  club,
  loading,
  editorEnabled,
  initialTab = "profile",
  initialAnalyticsTab,
  onTabChange,
  onAnalyticsTabChange,
  onNavigate,
  onClubUpdated,
}: {
  club: Club | null;
  loading: boolean;
  editorEnabled: boolean;
  initialTab?: Tab;
  initialAnalyticsTab?: "audit" | "contracts";
  onTabChange?: (tab: Tab) => void;
  onAnalyticsTabChange?: (tab: "audit" | "contracts") => void;
  onNavigate: Navigate;
  onClubUpdated: () => void;
}) {
  const [tab, setTab] = useState<Tab>(initialTab);
  const [operations, setOperations] = useState<ClubOperations | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [levelsEditorOpen, setLevelsEditorOpen] = useState(false);
  const [savedNotice, setSavedNotice] = useState(false);

  useEffect(() => {
    setTab(initialTab);
    setLevelsEditorOpen(false);
  }, [initialTab]);

  useEffect(() => {
    if (!savedNotice) return;
    const timer = window.setTimeout(() => setSavedNotice(false), 2400);
    return () => window.clearTimeout(timer);
  }, [savedNotice]);

  useEffect(() => {
    if (!levelsEditorOpen) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        setLevelsEditorOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [levelsEditorOpen]);

  const refresh = useCallback(async () => {
    if (!club) return;
    try {
      setOperations(await commands.getClubOperations(club.id));
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  }, [club?.id]);

  useEffect(() => {
    setOperations(null);
    void refresh();
  }, [refresh]);

  const changed = (next: ClubOperations) => {
    setOperations(next);
    onClubUpdated();
  };

  const upgrade = async (track: FacilityCard["track"]) => {
    if (busy) return;
    setBusy(`upgrade-${track}`);
    try {
      changed(await commands.startFacilityUpgrade({ track }));
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  const hire = async (staffId: number) => {
    if (busy) return;
    setBusy(`hire-${staffId}`);
    try {
      changed(await commands.hireStaff({ staffId }));
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  const release = async (staffId: number) => {
    if (busy) return;
    setBusy(`release-${staffId}`);
    try {
      changed(await commands.releaseStaff(staffId));
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  if (!club) {
    return (
      <Panel title="Club" className="h-full">
        {loading ? <LoadingBlock label="Loading club" /> : <LoadingBlock label="No club data" />}
      </Panel>
    );
  }

  const displayClub: Club = operations
    ? {
        ...club,
        balance: operations.balance,
        reputation: operations.reputation,
        stadiumCapacity: operations.stadiumCapacity,
        stadiumName: operations.stadiumName,
        weeklyWageSpend: operations.totalWageWeekly,
      }
    : club;

  return (
    <div className="flex h-full min-h-0 flex-col gap-3 overflow-y-auto pr-0.5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex min-w-0 items-center gap-3">
          <ClubBadge
            shortName={club.shortName}
            primaryColor={club.primaryColor}
            secondaryColor={club.secondaryColor}
            badgeShape={club.badgeShape}
            badgePattern={club.badgePattern}
            badgeMotif={club.badgeMotif}
            badgeEstablished={club.badgeEstablished}
            badgeText={club.badgeText}
            size="md"
            title={club.name}
          />
          <div className="min-w-0">
            <SectionLabel>Club operations</SectionLabel>
            <h1 className="mt-0.5 truncate text-[22px] font-semibold tracking-[-0.02em] text-paper">
              {club.name}
            </h1>
            <p className="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1 text-[13px] text-muted">
              <span>
                {club.leagueName} ·{" "}
                {club.leaguePosition ? `${ordinal(club.leaguePosition)} in the table` : "unplaced"} ·{" "}
                {operations?.stadiumName ?? club.stadiumName} (
                {(operations?.stadiumCapacity ?? club.stadiumCapacity).toLocaleString("en-GB")})
              </span>
              <span
                title={`${club.identity.presetLabel} — In possession: ${club.identity.inPossession} Out of possession: ${club.identity.outOfPossession}`}
                className="inline-flex h-[20px] items-center rounded border border-sky-400/30 bg-sky-400/10 px-1.5 text-[12px] font-semibold text-sky-300"
              >
                {club.identity.presetLabel} · {club.identity.squadEthosLabel}
              </span>
              {club.charter ? (
                <span
                  title={club.charter.tooltip}
                  className="inline-flex h-[20px] items-center rounded border border-amber-400/35 bg-amber-400/10 px-1.5 text-[12px] font-semibold text-amber-300"
                >
                  Charter · {club.charter.label}
                </span>
              ) : null}
            </p>
          </div>
        </div>
        <div className="flex items-center gap-2">
          {savedNotice ? <SavedPill /> : null}
          <Segmented
            options={TABS}
            value={tab}
            onChange={(next) => {
              setTab(next);
              setLevelsEditorOpen(false);
              onTabChange?.(next);
            }}
          />
          {editorEnabled && tab === "facilities" ? (
            <PencilButton
              label={levelsEditorOpen ? "Close editor" : "Edit facilities"}
              active={levelsEditorOpen}
              onClick={() => setLevelsEditorOpen((value) => !value)}
            />
          ) : null}
        </div>
      </div>

      {error ? <ErrorBlock message={error} /> : null}

      {!operations ? (
        <Panel title="Club operations" className="min-h-[280px]">
          <LoadingBlock label="Loading facilities and staff" />
        </Panel>
      ) : tab === "profile" ? (
        <ProfileTab club={displayClub} operations={operations} onNavigate={onNavigate} />
      ) : tab === "identity" ? (
        <IdentityTab
          clubId={displayClub.id}
          onNavigate={onNavigate}
          onClubUpdated={onClubUpdated}
        />
      ) : tab === "analytics" ? (
        <AnalyticsTab
          clubId={displayClub.id}
          initialSubView={initialAnalyticsTab}
          onSubViewChange={onAnalyticsTabChange}
          onNavigate={onNavigate}
        />
      ) : tab === "finances" ? (
        <FinancesScreen club={displayClub} loading={loading} onNavigate={onNavigate} embedded />
      ) : tab === "staff" ? (
        <StaffTab
          operations={operations}
          editorEnabled={editorEnabled}
          busy={busy}
          onHire={hire}
          onRelease={release}
          onChanged={changed}
          onSaved={() => setSavedNotice(true)}
          onNavigate={onNavigate}
        />
      ) : (
        <FacilitiesTab
          operations={operations}
          editorEnabled={editorEnabled}
          editorOpen={levelsEditorOpen}
          onCloseEditor={() => setLevelsEditorOpen(false)}
          busy={busy}
          onUpgrade={upgrade}
          onChanged={changed}
          onSaved={() => setSavedNotice(true)}
        />
      )}
    </div>
  );
}

function ProfileTab({
  club,
  operations,
  onNavigate,
}: {
  club: Club;
  operations: ClubOperations;
  onNavigate: Navigate;
}) {
  const players = [...club.players].sort((first, second) => {
    const firstStarter = first.starter ? 0 : 1;
    const secondStarter = second.starter ? 0 : 1;
    return firstStarter - secondStarter || (second.currentAbility - first.currentAbility);
  });
  return (
    <div className="flex flex-col gap-3">
      {club.chapterReadout ? (
        <div className="flex flex-wrap items-center gap-2 rounded-lg border border-amber-400/25 bg-amber-400/[0.05] px-3 py-2 text-[12px] text-amber-200">
          <span className="font-semibold uppercase tracking-[0.12em] text-amber-300">Board chapter</span>
          <span>{club.chapterReadout.replace(/^Board Chapter · /, "")}</span>
        </div>
      ) : null}
      <div className="grid grid-cols-2 overflow-hidden rounded-lg border border-line bg-ink-850 md:grid-cols-4 xl:grid-cols-8">
        <Metric label="Balance" value={formatMoney(club.balance)} tone="text-emerald-300" className="border-b border-r border-line" />
        <Metric label="Squad value" value={formatMoney(club.squadValue)} tone="text-amber-300" className="border-b border-r border-line" />
        <Metric label="Weekly wages" value={formatMoney(club.weeklyWageSpend)} className="border-b border-r border-line" />
        <Metric label="Wage budget" value={formatMoney(club.wageBudget)} className="border-b border-r border-line" />
        <Metric label="Reputation" value={`${club.reputation}/20`} className="border-b border-r border-line" />
        <Metric label="Stadium" value={club.stadiumCapacity.toLocaleString("en-GB")} hint={club.stadiumName} className="border-b border-r border-line" />
        <Metric label="Academy" value={operations.academySize} hint={`Level ${operations.youthLevel}/10`} className="border-b border-r border-line" />
        <Metric label="Squad" value={players.length} hint={`Average age ${(club.averageAge ?? 0).toFixed(1)}`} className="border-b border-line" />
      </div>

      <ClubRecordsPanel club={club} onNavigate={onNavigate} />

      <SeasonWrappedScrapbook onNavigate={onNavigate} />

      <Panel title="Matchday identity" bodyClassName="flex flex-wrap items-center justify-between gap-4 p-4">
        <div className="flex items-center gap-5">
          <div className="flex flex-col items-center gap-1.5">
            <ClubKit
              primaryColor={club.primaryColor}
              secondaryColor={club.secondaryColor}
              pattern={club.homeKitPattern}
              size="lg"
              label={`${club.name} home kit`}
            />
            <span className="text-[12px] font-semibold uppercase tracking-[0.12em] text-muted">Home</span>
            <span className="text-[12px] text-faint">{KIT_PATTERN_LABELS[club.homeKitPattern]}</span>
          </div>
          <div className="flex flex-col items-center gap-1.5">
            <ClubKit
              primaryColor={club.awayPrimaryColor}
              secondaryColor={club.awaySecondaryColor}
              pattern={club.awayKitPattern}
              size="lg"
              label={`${club.name} away kit`}
            />
            <span className="text-[12px] font-semibold uppercase tracking-[0.12em] text-muted">Away</span>
            <span className="text-[12px] text-faint">{KIT_PATTERN_LABELS[club.awayKitPattern]}</span>
          </div>
        </div>
        <div className="flex min-w-0 items-center gap-3">
          <ClubBadge
            shortName={club.shortName}
            primaryColor={club.primaryColor}
            secondaryColor={club.secondaryColor}
            badgeShape={club.badgeShape}
            badgePattern={club.badgePattern}
            badgeMotif={club.badgeMotif}
            badgeEstablished={club.badgeEstablished}
            badgeText={club.badgeText}
            size="lg"
            title={`${club.name} badge`}
          />
          <div className="min-w-0">
            <p className="text-[12px] font-semibold uppercase tracking-[0.14em] text-faint">Club badge</p>
            <p className="mt-0.5 truncate text-[13px] text-paper">
              {BADGE_SHAPE_LABELS[club.badgeShape]} · {BADGE_PATTERN_LABELS[club.badgePattern]}
            </p>
            <p className="truncate text-[12px] text-muted">
              Motif: {BADGE_MOTIF_LABELS[club.badgeMotif]}
              {club.badgeText ? ` · “${club.badgeText}”` : ""}
              {club.badgeEstablished ? ` · Est. ${club.badgeEstablished}` : ""}
            </p>
          </div>
        </div>
      </Panel>

      <Panel
        title={`Squad snapshot · ${players.length}`}
        right={
          <button
            type="button"
            onClick={() => onNavigate({ kind: "squad" })}
            className="h-6 rounded border border-emerald-400/35 bg-emerald-400/10 px-2 text-[12px] font-medium text-emerald-300 hover:bg-emerald-400/18"
          >
            Open Squad & Tactics
          </button>
        }
        bodyClassName="overflow-auto"
      >
        {players.length === 0 ? (
          <EmptyState title="No players" body="This club has no senior squad registered." />
        ) : (
          <table className="w-full min-w-[760px] border-collapse text-left text-[13px]">
            <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
              <tr>
                <th className="h-8 w-10 px-2 text-center text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">#</th>
                <th className="h-8 px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Player</th>
                <th className="h-8 w-12 px-1 text-center text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Pos</th>
                <th className="h-8 w-10 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Age</th>
                <th className="h-8 w-[82px] px-1 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Cond</th>
                <th className="h-8 w-12 px-1 text-center text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Mor</th>
                <th className="h-8 w-10 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Apps</th>
                <th className="h-8 w-10 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Gls</th>
                <th className="h-8 w-12 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Avg</th>
              </tr>
            </thead>
            <tbody>
              {players.map((player) => (
                <tr
                  key={player.id}
                  className={cn(
                    "h-[30px] cursor-pointer border-b border-line-soft/60 hover:bg-mint/[0.045]",
                    player.starter && "bg-mint/[0.03]",
                  )}
                  onClick={() => onNavigate({ kind: "player", playerId: player.id })}
                >
                  <td className={cn("px-2 text-center tabnum", player.starter ? "border-l-2 border-l-mint text-mint" : "text-faint")}>
                    {player.squadNumber ?? "—"}
                  </td>
                  <td className="max-w-52 px-2">
                    <EntityLink
                      kind="player"
                      id={player.id}
                      label={player.name}
                      onNavigate={onNavigate}
                      className="block truncate text-paper"
                    />
                  </td>
                  <td className="px-1 text-center">
                    <PositionBadge code={player.position} group={player.positionGroup} />
                  </td>
                  <td className="px-1 text-right tabnum text-muted">{player.age}</td>
                  <td className="px-1">
                    <ConditionBar value={player.fitness} />
                  </td>
                  <td className="px-1 text-center">
                    <MoraleMeter value={player.morale} />
                  </td>
                  <td className="px-1 text-right tabnum text-muted">{player.apps}</td>
                  <td className="px-1 text-right tabnum text-paper">{player.goals}</td>
                  <td className={cn("px-1 text-right tabnum", ratingClass(player.averageRating ?? 0))}>
                    {player.averageRating && player.averageRating > 0
                      ? player.averageRating.toFixed(2)
                      : "—"}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Panel>
    </div>
  );
}

function FacilitiesTab({
  operations,
  editorEnabled,
  editorOpen,
  onCloseEditor,
  busy,
  onUpgrade,
  onChanged,
  onSaved,
}: {
  operations: ClubOperations;
  editorEnabled: boolean;
  editorOpen: boolean;
  onCloseEditor: () => void;
  busy: string | null;
  onUpgrade: (track: FacilityCard["track"]) => void;
  onChanged: (next: ClubOperations) => void;
  onSaved: () => void;
}) {
  const [trainingLevel, setTrainingLevel] = useState(operations.trainingLevel);
  const [youthLevel, setYouthLevel] = useState(operations.youthLevel);
  const [scoutingLevel, setScoutingLevel] = useState(operations.scoutingLevel);
  const [stadiumCapacity, setStadiumCapacity] = useState(operations.stadiumCapacity);
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);

  const trainingDirty = trainingLevel !== operations.trainingLevel;
  const youthDirty = youthLevel !== operations.youthLevel;
  const scoutingDirty = scoutingLevel !== operations.scoutingLevel;
  const stadiumDirty = stadiumCapacity !== operations.stadiumCapacity;
  const dirty = trainingDirty || youthDirty || scoutingDirty || stadiumDirty;

  useEffect(() => {
    setTrainingLevel(operations.trainingLevel);
    setYouthLevel(operations.youthLevel);
    setScoutingLevel(operations.scoutingLevel);
    setStadiumCapacity(operations.stadiumCapacity);
  }, [
    operations.trainingLevel,
    operations.youthLevel,
    operations.scoutingLevel,
    operations.stadiumCapacity,
  ]);

  useEffect(() => {
    if (editorOpen) return;
    setTrainingLevel(operations.trainingLevel);
    setYouthLevel(operations.youthLevel);
    setScoutingLevel(operations.scoutingLevel);
    setStadiumCapacity(operations.stadiumCapacity);
    setSaveError(null);
  }, [
    editorOpen,
    operations.trainingLevel,
    operations.youthLevel,
    operations.scoutingLevel,
    operations.stadiumCapacity,
  ]);

  useEffect(() => {
    if (!saved) return;
    const timer = window.setTimeout(() => setSaved(false), 2400);
    return () => window.clearTimeout(timer);
  }, [saved]);

  const saveLevels = async (closeAfter: boolean) => {
    if (!dirty || saving) return;
    setSaving(true);
    setSaveError(null);
    try {
      const request: FacilityEditorRequest = {
        clubId: operations.clubId,
        trainingLevel,
        youthLevel,
        scoutingLevel,
        stadiumCapacity,
      };
      const next = await commands.updateFacilityLevels(request);
      onChanged(next);
      setTrainingLevel(next.trainingLevel);
      setYouthLevel(next.youthLevel);
      setScoutingLevel(next.scoutingLevel);
      setStadiumCapacity(next.stadiumCapacity);
      setSaved(true);
      onSaved();
      if (closeAfter) onCloseEditor();
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="flex flex-col gap-3">
      <div className="grid grid-cols-2 overflow-hidden rounded-lg border border-line bg-ink-850 md:grid-cols-4 xl:grid-cols-7">
        <Metric label="Cash balance" value={formatMoney(operations.balance)} tone="text-emerald-300" className="border-b border-r border-line" />
        <Metric label="Training" value={`Level ${operations.trainingLevel}`} hint="Development & recovery" className="border-b border-r border-line" />
        <Metric label="Academy" value={`Level ${operations.youthLevel}`} hint={`${operations.academySize} prospects`} className="border-b border-r border-line" />
        <Metric label="Scouting" value={`Level ${operations.scoutingLevel}/5`} hint={`${operations.scoutCount}/${operations.scoutCap} scouts`} className="border-b border-r border-line" />
        <Metric label="Stadium" value={operations.stadiumCapacity.toLocaleString("en-GB")} hint={`Tier ${operations.stadiumLevel}/10`} className="border-b border-r border-line" />
        <Metric label="Facility upkeep" value={formatMoney(operations.facilityUpkeepWeekly)} hint="per week" className="border-b border-r border-line" />
        <Metric label="Staff wages" value={formatMoney(operations.staffWageWeekly)} hint="per week" className="border-b border-line" />
      </div>

      {editorEnabled && editorOpen ? (
        <Panel title="Facility editor" bodyClassName="p-3.5">
          {saveError ? <ErrorBlock message={saveError} /> : null}
          <div className="flex flex-col gap-2">
            <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
              <label className="flex flex-col gap-1 text-[13px] text-faint">
                Training level (1–{operations.maxFacilityLevel})
                <input
                  type="number"
                  min={1}
                  max={operations.maxFacilityLevel}
                  value={trainingLevel}
                  onChange={(event) => setTrainingLevel(Number(event.target.value))}
                  className={cn(
                    "h-8 rounded-md border px-2 text-[13px] text-paper outline-none focus:border-amber-400/50",
                    dirtyFieldClass(trainingDirty),
                  )}
                />
              </label>
              <label className="flex flex-col gap-1 text-[13px] text-faint">
                Youth level (1–{operations.maxFacilityLevel})
                <input
                  type="number"
                  min={1}
                  max={operations.maxFacilityLevel}
                  value={youthLevel}
                  onChange={(event) => setYouthLevel(Number(event.target.value))}
                  className={cn(
                    "h-8 rounded-md border px-2 text-[13px] text-paper outline-none focus:border-amber-400/50",
                    dirtyFieldClass(youthDirty),
                  )}
                />
              </label>
              <label className="flex flex-col gap-1 text-[13px] text-faint">
                Scouting level (1–5)
                <input
                  type="number"
                  min={1}
                  max={5}
                  value={scoutingLevel}
                  onChange={(event) => setScoutingLevel(Number(event.target.value))}
                  className={cn(
                    "h-8 rounded-md border px-2 text-[13px] text-paper outline-none focus:border-amber-400/50",
                    dirtyFieldClass(scoutingDirty),
                  )}
                />
              </label>
              <label className="flex flex-col gap-1 text-[13px] text-faint">
                Stadium capacity (1–100,000)
                <input
                  type="number"
                  min={1}
                  max={100000}
                  value={stadiumCapacity}
                  onChange={(event) => setStadiumCapacity(Number(event.target.value))}
                  className={cn(
                    "h-8 rounded-md border px-2 text-[13px] text-paper outline-none focus:border-amber-400/50",
                    dirtyFieldClass(stadiumDirty),
                  )}
                />
              </label>
            </div>
            <EditorActions
              dirty={dirty}
              saving={saving}
              saved={saved}
              hint="Facility levels and stadium capacity are saved with the career."
              onSave={() => void saveLevels(false)}
              onSaveClose={() => void saveLevels(true)}
              onCancel={onCloseEditor}
            />
          </div>
        </Panel>
      ) : null}

      <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-4">
        {operations.facilities.map((card) => (
          <FacilityPanel
            key={card.track}
            card={card}
            busy={busy === `upgrade-${card.track}`}
            onUpgrade={() => onUpgrade(card.track)}
          />
        ))}
      </div>
    </div>
  );
}

function FacilityPanel({
  card,
  busy,
  onUpgrade,
}: {
  card: FacilityCard;
  busy: boolean;
  onUpgrade: () => void;
}) {
  const startedDays = card.project ? Math.max(1, card.durationDays - card.project.daysRemaining) : 0;
  const barPercent = card.project
    ? Math.max(2, Math.min(100, (startedDays / Math.max(1, card.durationDays)) * 100))
    : 0;

  return (
    <Panel
      title={card.label}
      right={
        <span className="text-[13px] tabnum text-muted">
          {card.level}/{card.maxLevel}
        </span>
      }
      bodyClassName="flex flex-col gap-2.5 p-3.5"
    >
      <div className="flex items-center gap-1.5">
        {Array.from({ length: card.maxLevel }, (_, index) => (
          <span
            key={index}
            className={cn(
              "h-1.5 flex-1 rounded-full",
              index < card.level ? "bg-emerald-500/80" : "bg-ink-800",
            )}
          />
        ))}
      </div>
      <p className="text-[13px] leading-relaxed text-muted">{card.effect}</p>
      <div className="flex items-center justify-between text-[13px] text-faint">
        <span>Upkeep {formatMoney(card.upkeepWeekly)}/wk</span>
        <Badge
          tone={
            card.level / card.maxLevel >= 0.8
              ? "emerald"
              : card.level / card.maxLevel >= 0.5
                ? "sky"
                : "neutral"
          }
        >
          {card.level / card.maxLevel >= 0.8
            ? "Elite"
            : card.level / card.maxLevel >= 0.5
              ? "Strong"
              : "Developing"}
        </Badge>
      </div>

      {card.project ? (
        <div className="mt-1 rounded-md border border-line bg-ink-950 p-2.5">
          <div className="flex items-center justify-between gap-2 text-[13px]">
            <span className="font-medium text-amber-300">Under construction</span>
            <span className="tabnum text-faint">{card.project.daysRemaining} days left</span>
          </div>
          <div className="mt-1.5 h-1.5 overflow-hidden rounded-full bg-ink-800">
            <div className="h-full rounded-full bg-amber-400/80" style={{ width: `${barPercent}%` }} />
          </div>
          <p className="mt-1.5 text-[13px] text-faint">
            {card.track === "stadium"
              ? `+${card.project.addedSeats.toLocaleString("en-GB")} seats`
              : `Level ${card.level} → ${card.project.targetLevel}`}{" "}
            · completes {formatDate(card.project.completionDateIso)}
          </p>
        </div>
      ) : card.atMax ? (
        <p className="mt-1 rounded-md border border-line bg-ink-950 px-2.5 py-2 text-[13px] text-emerald-300">
          Maximum level reached.
        </p>
      ) : (
        <div className="mt-1">
          <div className="flex items-center justify-between gap-2 text-[13px]">
            <span className="text-muted">
              {card.track === "stadium"
                ? `+${card.addedSeats.toLocaleString("en-GB")} seats`
                : `To level ${card.nextLevel}`}
            </span>
            <span className="tabnum text-paper">{formatMoney(card.cost)}</span>
          </div>
          <div className="mt-1 flex items-center justify-between gap-2 text-[13px] text-faint">
            <span>{card.durationDays} days</span>
            <button
              type="button"
              disabled={busy || !card.canAfford}
              onClick={onUpgrade}
              className="h-7 rounded-md border border-emerald-400/40 bg-emerald-400/10 px-2.5 text-[13px] font-medium text-emerald-300 hover:bg-emerald-400/20 disabled:opacity-40"
            >
              {busy ? "Starting…" : card.canAfford ? "Start upgrade" : "Not enough cash"}
            </button>
          </div>
        </div>
      )}
    </Panel>
  );
}

function StaffTab({
  operations,
  editorEnabled,
  busy,
  onHire,
  onRelease,
  onChanged,
  onSaved,
  onNavigate,
}: {
  operations: ClubOperations;
  editorEnabled: boolean;
  busy: string | null;
  onHire: (staffId: number) => void;
  onRelease: (staffId: number) => void;
  onChanged: (next: ClubOperations) => void;
  onSaved: () => void;
  onNavigate: Navigate;
}) {
  const [query, setQuery] = useState("");
  const [roleFilter, setRoleFilter] = useState<"all" | StaffRole>("all");
  const [editing, setEditing] = useState<number | null>(null);

  const activeByRole = useMemo(() => {
    const map = new Map<StaffRole, StaffMember>();
    for (const member of operations.staff) {
      if (member.role === "scout") continue;
      if (!map.has(member.role)) map.set(member.role, member);
    }
    return map;
  }, [operations.staff]);

  const scouts = useMemo(
    () =>
      operations.staff
        .filter((member) => member.role === "scout")
        .toSorted((first, second) => second.judgingAbility - first.judgingAbility),
    [operations.staff],
  );

  const scoutCapReached = operations.scoutCount >= operations.scoutCap;

  const available = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return operations.availableStaff.filter((member) => {
      if (roleFilter !== "all" && member.role !== roleFilter) return false;
      if (!needle) return true;
      return (
        member.name.toLowerCase().includes(needle) ||
        member.clubName.toLowerCase().includes(needle) ||
        member.nationality.toLowerCase().includes(needle)
      );
    });
  }, [operations.availableStaff, query, roleFilter]);

  const staffPanelProps = (member: StaffMember) => ({
    member,
    editorEnabled,
    busy,
    editing: editing === member.id,
    onEditToggle: () => setEditing((value) => (value === member.id ? null : member.id)),
    onRelease: () => onRelease(member.id),
    onChanged,
    onSaved,
    onNavigate,
  });

  return (
    <div className="grid gap-3 xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
      <div className="flex flex-col gap-3">
        <div className="grid grid-cols-2 overflow-hidden rounded-lg border border-line bg-ink-850">
          <Metric label="Staff wages" value={formatMoney(operations.staffWageWeekly)} hint="per week" className="border-b border-r border-line" />
          <Metric label="Total wages" value={formatMoney(operations.totalWageWeekly)} hint="players + staff" className="border-b border-line" />
        </div>
        {(["assistant_manager", "first_team_coach", "goalkeeping_coach", "head_of_youth"] as StaffRole[]).map(
          (role) => {
            const member = activeByRole.get(role);
            if (member) {
              return <StaffPanel key={role} roleLabel={ROLE_LABELS[role]} {...staffPanelProps(member)} />;
            }
            return (
              <Panel
                key={role}
                title={ROLE_LABELS[role]}
                right={<Badge tone="red">Vacant</Badge>}
                bodyClassName="p-3"
              >
                <p className="text-[13px] text-muted">
                  No {ROLE_LABELS[role].toLowerCase()} employed. Hire one from the market on the right.
                </p>
              </Panel>
            );
          },
        )}

        <div className="flex flex-col gap-3">
          <SectionLabel
            right={
              <span className="text-[13px] text-faint">
                Network level {operations.scoutingLevel}/5
              </span>
            }
          >
            Scouting Team ({operations.scoutCount} / {operations.scoutCap})
          </SectionLabel>
          {scouts.length === 0 ? (
            <Panel
              title="Scout"
              right={<Badge tone="red">Vacant</Badge>}
              bodyClassName="p-3"
            >
              <p className="text-[13px] text-muted">
                No scouts employed. Hire scouts from the market or upgrade the Scouting Network.
              </p>
            </Panel>
          ) : (
            scouts.map((member) => (
              <StaffPanel key={member.id} roleLabel="Scout" {...staffPanelProps(member)} />
            ))
          )}
        </div>
      </div>

      <div className="relative min-h-0">
        <Panel
          title="Hire staff"
          right={<span className="text-[13px] tabnum text-faint">{available.length} available</span>}
          className="min-h-0 max-h-[560px] xl:absolute xl:inset-0 xl:max-h-none"
          bodyClassName="flex min-h-0 flex-1 flex-col"
        >
        <div className="flex flex-wrap items-center gap-2 border-b border-line p-2.5">
          <input
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="Search name, club, nationality…"
            className="h-7 min-w-[180px] flex-1 rounded border border-line bg-ink-950 px-2 text-[13px] text-paper outline-none placeholder:text-faint focus:border-emerald-400/40"
          />
          <select
            value={roleFilter}
            onChange={(event) => setRoleFilter(event.target.value as "all" | StaffRole)}
            className="h-7 rounded border border-line bg-ink-950 px-2 text-[13px] text-paper outline-none focus:border-emerald-400/40"
          >
            {ROLE_FILTERS.map((option) => (
              <option key={option.value} value={option.value}>
                {option.label}
              </option>
            ))}
          </select>
        </div>
        {available.length === 0 ? (
          <EmptyState title="No staff match" body="Clear the search or widen the role filter." />
        ) : (
          <div className="min-h-0 flex-1 overflow-auto">
            {available.map((member) => (
              <div
                key={member.id}
                className="flex items-center gap-2 border-b border-line/60 px-2.5 py-2 last:border-b-0 hover:bg-ink-800/40"
              >
                <div className={cn("flex h-8 w-8 shrink-0 items-center justify-center rounded border text-[13px] font-semibold tabnum", ratingClass(member.rating))}>
                  {member.rating}
                </div>
                <div className="min-w-0 flex-1">
                  <EntityLink
                    kind="staff"
                    id={member.id}
                    label={member.name}
                    onNavigate={onNavigate}
                    className="block truncate text-[13px] font-medium text-paper"
                  />
                  <p className="truncate text-[13px] text-faint">
                    {member.roleLabel} ·{" "}
                    {member.clubId ? (
                      <EntityLink
                        kind="club"
                        id={member.clubId}
                        label={member.clubName}
                        onNavigate={onNavigate}
                        className="font-normal text-faint"
                      />
                    ) : (
                      member.clubName
                    )}
                    {member.clubId ? ` · compensation ${formatMoney(member.compensation)}` : ""}
                  </p>
                  <p className="truncate text-[13px] text-faint">
                    {member.role === "scout" ? (
                      <>
                        JA <span className={ratingClass(member.judgingAbility)}>{member.judgingAbility}</span>/20 · JP{" "}
                        <span className={ratingClass(member.judgingPotential)}>{member.judgingPotential}</span>/20 ·{" "}
                        {member.regionSpecialtyName ?? "No region"}
                      </>
                    ) : (
                      <>
                        Rating <span className={ratingClass(member.rating)}>{member.rating}</span>/20 ·{" "}
                        {member.nationality}
                      </>
                    )}
                  </p>
                </div>
                <div className="shrink-0 text-right">
                  <p className="text-[13px] tabnum text-muted">{formatMoney(member.wageWeekly)}/wk</p>
                  {(() => {
                    const capBlocked = member.role === "scout" && scoutCapReached;
                    const disabled = busy === `hire-${member.id}` || capBlocked;
                    return (
                      <button
                        type="button"
                        disabled={disabled}
                        title={
                          capBlocked
                            ? `Scouting Network is full (${operations.scoutCount}/${operations.scoutCap}). Upgrade Scouting Network to hire more scouts.`
                            : undefined
                        }
                        onClick={() => onHire(member.id)}
                        className="mt-1 h-6 rounded border border-emerald-400/40 bg-emerald-400/10 px-2 text-[13px] font-medium text-emerald-300 hover:bg-emerald-400/20 disabled:cursor-not-allowed disabled:opacity-40"
                      >
                        {busy === `hire-${member.id}`
                          ? "Signing…"
                          : capBlocked
                            ? "Cap full"
                            : "Hire"}
                      </button>
                    );
                  })()}
                </div>
              </div>
            ))}
          </div>
        )}
        </Panel>
      </div>
    </div>
  );
}

function StaffPanel({
  member,
  roleLabel,
  editorEnabled,
  busy,
  editing,
  onEditToggle,
  onRelease,
  onChanged,
  onSaved,
  onNavigate,
}: {
  member: StaffMember;
  roleLabel: string;
  editorEnabled: boolean;
  busy: string | null;
  editing: boolean;
  onEditToggle: () => void;
  onRelease: () => void;
  onChanged: (next: ClubOperations) => void;
  onSaved: () => void;
  onNavigate: Navigate;
}) {
  const isScout = member.role === "scout";
  const description = isScout
    ? member.assignmentSummary ?? "No assignment — set focus in Transfers → Scouting"
    : member.effectHint;
  return (
    <Panel
      title={roleLabel}
      right={
        <span className={cn("text-[13px] font-semibold tabnum", ratingClass(member.rating))}>
          {member.rating}/20
        </span>
      }
      bodyClassName="p-3"
    >
      <div className="flex flex-col gap-2">
        <div className="flex items-start justify-between gap-2">
          <div className="min-w-0">
            <EntityLink
              kind="staff"
              id={member.id}
              label={member.name}
              onNavigate={onNavigate}
              className="block truncate text-[12px] font-medium text-paper"
            />
            <p className="text-[13px] text-faint">
              {member.nationality} · age {member.age} · {formatMoney(member.wageWeekly)}/wk · to{" "}
              {formatDate(member.contractExpiryIso)}
            </p>
            <p className="mt-1 flex flex-wrap items-center gap-x-2 text-[13px] text-faint">
              {isScout ? (
                <>
                  <span>
                    JA{" "}
                    <span className={cn("tabnum", ratingClass(member.judgingAbility))}>
                      {member.judgingAbility}
                    </span>
                    /20
                  </span>
                  <span>
                    JP{" "}
                    <span className={cn("tabnum", ratingClass(member.judgingPotential))}>
                      {member.judgingPotential}
                    </span>
                    /20
                  </span>
                  <span>Region {member.regionSpecialtyName ?? "Worldwide"}</span>
                </>
              ) : (
                <span>
                  Rating{" "}
                  <span className={cn("tabnum", ratingClass(member.rating))}>
                    {member.rating}
                  </span>
                  /20
                </span>
              )}
            </p>
          </div>
          <div className="flex shrink-0 items-center gap-1.5">
            {editorEnabled ? (
              <button
                type="button"
                onClick={onEditToggle}
                className="h-6 rounded border border-line px-2 text-[13px] text-muted hover:border-amber-400/40 hover:text-amber-300"
              >
                Edit
              </button>
            ) : null}
            <button
              type="button"
              disabled={busy === `release-${member.id}`}
              onClick={onRelease}
              className="h-6 rounded border border-red-400/30 px-2 text-[13px] text-red-300 hover:bg-red-400/10 disabled:opacity-40"
            >
              Release
            </button>
          </div>
        </div>
        <p className="text-[13px] leading-relaxed text-muted">{description}</p>
        {editorEnabled && editing ? (
          <StaffEditor
            key={member.id}
            member={member}
            onSaved={onChanged}
            onNotifySaved={onSaved}
            onClose={onEditToggle}
          />
        ) : null}
      </div>
    </Panel>
  );
}

function StaffEditor({
  member,
  onSaved,
  onNotifySaved,
  onClose,
}: {
  member: StaffMember;
  onSaved: (next: ClubOperations) => void;
  onNotifySaved: () => void;
  onClose: () => void;
}) {
  const [name, setName] = useState(member.name);
  const [rating, setRating] = useState(member.rating);
  const [wage, setWage] = useState(member.wageWeekly);
  const [expires, setExpires] = useState(member.contractExpiryIso);
  const [baseline, setBaseline] = useState({
    name: member.name,
    rating: member.rating,
    wage: member.wageWeekly,
    expires: member.contractExpiryIso,
  });
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const nameDirty = name !== baseline.name;
  const ratingDirty = rating !== baseline.rating;
  const wageDirty = wage !== baseline.wage;
  const expiresDirty = expires !== baseline.expires;
  const dirty = nameDirty || ratingDirty || wageDirty || expiresDirty;

  useEffect(() => {
    if (!saved) return;
    const timer = window.setTimeout(() => setSaved(false), 2400);
    return () => window.clearTimeout(timer);
  }, [saved]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onClose]);

  const cancel = () => {
    setName(baseline.name);
    setRating(baseline.rating);
    setWage(baseline.wage);
    setExpires(baseline.expires);
    setError(null);
    onClose();
  };

  const save = async (closeAfter: boolean) => {
    if (!dirty || saving) return;
    setSaving(true);
    setError(null);
    try {
      const request: StaffEditorRequest = {
        staffId: member.id,
        name,
        age: member.age,
        nationalityId: member.nationalityId,
        role: member.role,
        rating,
        wageWeekly: wage,
        contractExpiresIso: expires,
        clubId: member.clubId,
      };
      const next = await commands.updateStaff(request);
      onSaved(next);
      setBaseline({ name, rating, wage, expires });
      setSaved(true);
      onNotifySaved();
      if (closeAfter) onClose();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="rounded-md border border-amber-400/25 bg-amber-400/[0.04] p-2">
      {error ? <ErrorBlock message={error} /> : null}
      <div className="grid gap-2 sm:grid-cols-2">
        <label className="flex flex-col gap-1 text-[12px] text-faint">
          Name
          <input
            value={name}
            onChange={(event) => setName(event.target.value)}
            className={cn(
              "h-7 rounded border px-2 text-[13px] text-paper outline-none focus:border-amber-400/50",
              dirtyFieldClass(nameDirty),
            )}
          />
        </label>
        <label className="flex flex-col gap-1 text-[12px] text-faint">
          Rating (1–20)
          <input
            type="number"
            min={1}
            max={20}
            value={rating}
            onChange={(event) => setRating(Number(event.target.value))}
            className={cn(
              "h-7 rounded border px-2 text-[13px] text-paper outline-none focus:border-amber-400/50",
              dirtyFieldClass(ratingDirty),
            )}
          />
        </label>
        <label className="flex flex-col gap-1 text-[12px] text-faint">
          Weekly wage
          <input
            type="number"
            min={1}
            value={wage}
            onChange={(event) => setWage(Number(event.target.value))}
            className={cn(
              "h-7 rounded border px-2 text-[13px] text-paper outline-none focus:border-amber-400/50",
              dirtyFieldClass(wageDirty),
            )}
          />
        </label>
        <label className="flex flex-col gap-1 text-[12px] text-faint">
          Contract expiry
          <input
            type="date"
            value={expires}
            onChange={(event) => setExpires(event.target.value)}
            className={cn(
              "h-7 rounded border px-2 text-[13px] text-paper outline-none focus:border-amber-400/50",
              dirtyFieldClass(expiresDirty),
            )}
          />
        </label>
      </div>
      <div className="mt-2">
        <EditorActions
          dirty={dirty}
          saving={saving}
          saved={saved}
          onSave={() => void save(false)}
          onSaveClose={() => void save(true)}
          onCancel={cancel}
        />
      </div>
    </div>
  );
}
