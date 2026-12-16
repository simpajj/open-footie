import { useEffect, useMemo, useState } from "react";

import { commands } from "../bindings";
import { CheckIcon } from "../components/icons";
import {
  Badge,
  ConditionBar,
  EmptyState,
  EntityLink,
  ErrorBlock,
  LoadingBlock,
  Metric,
  MoraleMeter,
  Panel,
  PositionBadge,
  Segmented,
  type Navigate,
} from "../components/ui";
import { cn, formatCompactMoney, formatDate, formatMoney, ratingClass } from "../lib/format";
import type { AcademySquad, Club, PlayerSummary, Squad, Tactics } from "../lib/models";
import {
  compatibilityScore,
  familiarityForSlot,
  familiarityRingForTier,
  squadRole,
} from "../lib/player";
import { SquadDepthTab } from "./SquadDepthTab";

type TacticsChange = {
  formation: string;
  mentality: string;
  passing: string;
  pressing: string;
  marking: string;
  lineup: number[] | null;
};

type ColumnView = "readiness" | "contracts";
type SquadViewTab = "first" | "depth" | "academy";
type GroupFilter = "ALL" | "GK" | "DEF" | "MID" | "ATT";
type DragSource =
  | { kind: "slot"; index: number }
  | { kind: "player"; playerId: number }
  | null;

const GROUP_FILTERS: Array<{ value: GroupFilter; label: string }> = [
  { value: "ALL", label: "All" },
  { value: "GK", label: "GK" },
  { value: "DEF", label: "DEF" },
  { value: "MID", label: "MID" },
  { value: "ATT", label: "ATT" },
];

const FORMATIONS = ["4-4-2", "4-3-3", "3-5-2", "4-2-3-1"].map((value) => ({
  value,
  label: value,
}));

type Synergy = Tactics["synergies"][number];

function synergyKey(synergy: Synergy): string {
  return `${synergy.kind}:${synergy.playerA}:${synergy.playerB}`;
}

function synergyTitle(synergy: Synergy): string {
  return `${synergy.name} · ${synergy.tierLabel} · ${synergy.startsTogether} starts together — ${synergy.effect}`;
}

function slotY(slot: Tactics["slots"][number], hasAttackingMid: boolean): number {
  if (slot.line === "gk") return 91;
  if (slot.line === "def") return 72;
  if (slot.line === "att") {
    return slot.position === "ST" ? 18 : 26;
  }
  if (slot.position === "DM") return 59;
  if (slot.position === "AM") return 38;
  if (slot.position === "AML" || slot.position === "AMR") {
    return hasAttackingMid ? 44 : 50;
  }
  return 50;
}

function pitchPositions(tactics: Tactics): Map<number, { x: number; y: number }> {
  const hasAttackingMid = tactics.slots.some((slot) => slot.position === "AM");
  const buckets = new Map<string, Array<Tactics["slots"][number]>>();
  for (const slot of tactics.slots) {
    const y = slotY(slot, hasAttackingMid);
    const key = `${slot.line}:${y}`;
    const list = buckets.get(key) ?? [];
    list.push(slot);
    buckets.set(key, list);
  }
  const positions = new Map<number, { x: number; y: number }>();
  for (const slots of buckets.values()) {
    const sorted = [...slots].sort(
      (first, second) => first.lane - second.lane || first.index - second.index,
    );
    sorted.forEach((slot, index) => {
      const x = ((index + 1) / (sorted.length + 1)) * 100;
      positions.set(slot.index, { x, y: slotY(slot, hasAttackingMid) });
    });
  }
  return positions;
}

function PlayerShirt({
  club,
  selected,
  familiarityTier,
}: {
  club: Club | null;
  selected: boolean;
  familiarityTier: string | null;
}) {
  return (
    <span
      className={cn(
        "relative flex h-[34px] w-[34px] items-center justify-center rounded-full border-[3px] bg-ink-900 shadow-[0_2px_10px_rgba(0,0,0,0.45)]",
        familiarityTier ? familiarityRingForTier(familiarityTier) : "border-white/10",
        selected && "outline outline-2 outline-white/80 outline-offset-1",
      )}
    >
      <svg viewBox="0 0 32 32" className="h-5 w-5" aria-hidden="true">
        <path
          d="M10 4 5 8l2.5 5 2.5-1v15h12V12l2.5 1L27 8l-5-4-3 2h-6l-3-2Z"
          fill={club?.primaryColor ?? "#10b981"}
          stroke="rgba(0,0,0,0.4)"
          strokeWidth="0.8"
        />
        <path d="M12 6h8" stroke={club?.secondaryColor ?? "#0b0f14"} strokeWidth="2" />
      </svg>
    </span>
  );
}

export function SquadScreen({
  squad,
  tactics,
  club,
  loading,
  saving,
  onNavigate,
  onSetTactics,
  onAutoPick,
  onSetCaptains,
  onSquadChanged,
  editorEnabled,
  initialView,
  onViewChange,
}: {
  squad: Squad | null;
  tactics: Tactics | null;
  club: Club | null;
  loading: boolean;
  saving: boolean;
  onNavigate: Navigate;
  onSetTactics: (change: TacticsChange) => void;
  onAutoPick: () => void;
  onSetCaptains: (captainId: number | null, viceCaptainId: number | null) => void | Promise<void>;
  onSquadChanged: () => void | Promise<void>;
  editorEnabled: boolean;
  initialView?: SquadViewTab;
  onViewChange?: (view: SquadViewTab) => void;
}) {
  const [view, setView] = useState<SquadViewTab>(initialView ?? "first");
  const [academy, setAcademy] = useState<AcademySquad | null>(null);
  const [academyError, setAcademyError] = useState<string | null>(null);
  const [academyBusy, setAcademyBusy] = useState<string | null>(null);
  const [bulkBusy, setBulkBusy] = useState<string | null>(null);
  const [bulkError, setBulkError] = useState<string | null>(null);
  const [bulkToast, setBulkToast] = useState<string | null>(null);
  const [selectedSlot, setSelectedSlot] = useState<number | null>(null);
  const [selectedPlayerId, setSelectedPlayerId] = useState<number | null>(null);
  const [columnView, setColumnView] = useState<ColumnView>("readiness");
  const [groupFilter, setGroupFilter] = useState<GroupFilter>("ALL");
  const [dragSource, setDragSource] = useState<DragSource>(null);
  const [dropSlot, setDropSlot] = useState<number | null>(null);
  const [hoveredSynergyKey, setHoveredSynergyKey] = useState<string | null>(null);

  const playerMap = useMemo(
    () => new Map<number, PlayerSummary>((squad?.players ?? []).map((player) => [player.id, player])),
    [squad?.players],
  );
  const roleById = useMemo(
    () =>
      new Map<number, string>(
        (squad?.players ?? []).map((player) => [player.id, squadRole(player, squad)]),
      ),
    [squad],
  );

  const positions = useMemo(() => (tactics ? pitchPositions(tactics) : new Map()), [tactics]);
  const synergies = tactics?.synergies ?? [];
  const hoveredSynergy = synergies.find((synergy) => synergyKey(synergy) === hoveredSynergyKey) ?? null;

  const selectedPlayer =
    selectedPlayerId !== null ? playerMap.get(selectedPlayerId) ?? null : null;
  const selectedSlotDefinition =
    selectedSlot !== null ? tactics?.slots.find((slot) => slot.index === selectedSlot) ?? null : null;

  const starters = useMemo(
    () =>
      (tactics?.starters ?? [])
        .map((playerId) => playerMap.get(playerId))
        .filter((player): player is PlayerSummary => Boolean(player)),
    [tactics?.starters, playerMap],
  );
  const nonStarters = useMemo(() => {
    const starterIds = new Set(tactics?.starters ?? []);
    return (tactics?.bench ?? [])
      .filter((playerId) => !starterIds.has(playerId))
      .map((playerId) => playerMap.get(playerId))
      .filter((player): player is PlayerSummary => Boolean(player));
  }, [tactics?.bench, tactics?.starters, playerMap]);

  const substitutes = nonStarters.slice(0, 7);
  const reserves = nonStarters.slice(7);

  const groups = useMemo(
    () => [
      { key: "starters", label: "Starting XI", players: starters, tone: "emerald" },
      { key: "subs", label: "Substitutes", players: substitutes, tone: "amber" },
      { key: "reserves", label: "Reserves", players: reserves, tone: "slate" },
    ],
    [starters, substitutes, reserves],
  );

  const refreshAcademy = useMemo(
    () => async () => {
      try {
        setAcademy(await commands.getAcademySquad());
        setAcademyError(null);
      } catch (cause) {
        setAcademyError(cause instanceof Error ? cause.message : String(cause));
      }
    },
    [],
  );

  useEffect(() => {
    setView(initialView ?? "first");
  }, [initialView]);

  useEffect(() => {
    if (view === "academy" && academy === null) void refreshAcademy();
  }, [view, academy, refreshAcademy]);

  useEffect(() => {
    if (!bulkToast) return;
    const timer = window.setTimeout(() => setBulkToast(null), 2400);
    return () => window.clearTimeout(timer);
  }, [bulkToast]);

  const runBulkAction = async (
    action: "restore_stamina" | "max_morale" | "heal_injuries",
    label: string,
  ) => {
    if (bulkBusy) return;
    setBulkBusy(action);
    setBulkError(null);
    setBulkToast(null);
    try {
      const scope = view === "academy" ? "academy" : "first_team";
      const result = await commands.bulkEditSquad({ action, scope });
      if (scope === "academy") {
        await refreshAcademy();
      } else {
        await onSquadChanged();
        if (academy !== null) await refreshAcademy();
      }
      setBulkToast(
        result.affected > 0
          ? `${label} · ${result.affected} player${result.affected === 1 ? "" : "s"} updated`
          : `${label} · no changes needed`,
      );
    } catch (cause) {
      setBulkError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBulkBusy(null);
    }
  };

  const promote = async (playerId: number) => {
    setAcademyBusy(`promote-${playerId}`);
    try {
      setAcademy(await commands.promoteAcademyPlayer(playerId));
      setAcademyError(null);
      onSquadChanged();
    } catch (cause) {
      setAcademyError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setAcademyBusy(null);
    }
  };

  const release = async (playerId: number) => {
    setAcademyBusy(`release-${playerId}`);
    try {
      setAcademy(await commands.releaseAcademyPlayer(playerId));
      setAcademyError(null);
    } catch (cause) {
      setAcademyError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setAcademyBusy(null);
    }
  };

  if (!squad || !tactics) {
    return (
      <Panel title="Squad" className="h-full">
        {loading ? <LoadingBlock label="Loading squad" /> : <LoadingBlock label="No squad data" />}
      </Panel>
    );
  }

  const startChange = (patch: Partial<TacticsChange>) => {
    onSetTactics({
      formation: tactics.formation,
      mentality: tactics.mentality,
      passing: tactics.passing,
      pressing: tactics.pressing,
      marking: tactics.marking,
      lineup: tactics.starters,
      ...patch,
    });
  };

  const changeCaptain = (playerId: number) => {
    const currentCaptain = squad.captainId ?? null;
    const currentVice = squad.viceCaptainId ?? null;
    const nextVice = currentVice === playerId ? currentCaptain : currentVice;
    void Promise.resolve(onSetCaptains(playerId, nextVice)).catch(() => undefined);
  };

  const changeViceCaptain = (playerId: number) => {
    const currentCaptain = squad.captainId ?? null;
    const currentVice = squad.viceCaptainId ?? null;
    const nextCaptain = currentCaptain === playerId ? currentVice : currentCaptain;
    void Promise.resolve(onSetCaptains(nextCaptain, playerId)).catch(() => undefined);
  };

  const swapSlots = (first: number, second: number) => {
    if (saving || first === second) return;
    const lineup = [...tactics.starters];
    const firstPlayer = lineup[first];
    const secondPlayer = lineup[second];
    if (firstPlayer === undefined || secondPlayer === undefined) return;
    lineup[first] = secondPlayer;
    lineup[second] = firstPlayer;
    startChange({ lineup });
    setSelectedSlot(null);
    setSelectedPlayerId(null);
  };

  const assignPlayer = (playerId: number, slotIndex: number) => {
    if (saving) return;
    const player = playerMap.get(playerId);
    if (!player || player.injured) return;
    const lineup = [...tactics.starters];
    const existingSlot = lineup.indexOf(playerId);
    if (existingSlot === slotIndex) {
      setSelectedSlot(null);
      setSelectedPlayerId(null);
      return;
    }
    if (existingSlot >= 0) {
      const replaced = lineup[slotIndex];
      if (replaced === undefined) return;
      lineup[slotIndex] = playerId;
      lineup[existingSlot] = replaced;
    } else {
      if (lineup[slotIndex] === undefined) return;
      lineup[slotIndex] = playerId;
    }
    startChange({ lineup });
    setSelectedSlot(null);
    setSelectedPlayerId(null);
  };

  const onSlotClick = (index: number) => {
    if (selectedPlayerId !== null) {
      assignPlayer(selectedPlayerId, index);
      return;
    }
    if (selectedSlot === index) {
      setSelectedSlot(null);
      return;
    }
    if (selectedSlot !== null) {
      swapSlots(selectedSlot, index);
      return;
    }
    setSelectedSlot(index);
  };

  const onPlayerClick = (player: PlayerSummary) => {
    if (selectedSlot !== null) {
      assignPlayer(player.id, selectedSlot);
      return;
    }
    if (selectedPlayerId === player.id) {
      setSelectedPlayerId(null);
      return;
    }
    setSelectedPlayerId(player.id);
    const slot = tactics.slots.find((entry) => entry.playerId === player.id);
    if (slot) setSelectedSlot(slot.index);
  };

  const dropOnSlot = (slotIndex: number) => {
    if (!dragSource) return;
    if (dragSource.kind === "slot") swapSlots(dragSource.index, slotIndex);
    else assignPlayer(dragSource.playerId, slotIndex);
    setDragSource(null);
    setDropSlot(null);
  };

  const slotPlayer = (index: number) => {
    const slot = tactics.slots.find((entry) => entry.index === index);
    return slot?.playerId ? playerMap.get(slot.playerId) ?? null : null;
  };

  const compatibleIds = useMemo(() => {
    if (selectedSlotDefinition === null) return new Set<number>();
    return new Set(
      squad.players
        .filter((player) => {
          if (player.injured) return false;
          const familiarity = familiarityForSlot(player, selectedSlotDefinition.position);
          return familiarity?.tier !== "unfamiliar";
        })
        .map((player) => player.id),
    );
  }, [selectedSlotDefinition, squad.players]);

  const orderedForSlot = useMemo(() => {
    if (selectedSlotDefinition === null) return [];
    return [...squad.players]
      .filter((player) => !player.injured)
      .sort(
        (first, second) =>
          compatibilityScore(selectedSlotDefinition.position, second) -
          compatibilityScore(selectedSlotDefinition.position, first),
      )
      .slice(0, 4);
  }, [selectedSlotDefinition, squad.players]);

  const starterSlotByPlayerId = useMemo(
    () =>
      new Map(
        tactics.slots
          .filter((slot) => slot.playerId !== null)
          .map((slot) => [slot.playerId as number, slot]),
      ),
    [tactics.slots],
  );

  const outOfPositionStarters = useMemo(
    () =>
      tactics.slots
        .filter(
          (slot) =>
            slot.playerId !== null &&
            slot.familiarityTier !== null &&
            slot.familiarityTier !== "natural" &&
            slot.familiarityTier !== "secondary",
        )
        .map((slot) => {
          const player = slot.playerId === null ? null : playerMap.get(slot.playerId);
          const natural = slot.playerPosition ?? player?.position ?? "—";
          const percent = Math.round((slot.familiarityMultiplier ?? 1) * 100);
          return `${player?.name ?? "Player"} (${natural} at ${slot.position} · ${percent}%)`;
        }),
    [playerMap, tactics.slots],
  );

  const starterAlerts = useMemo(() => {
    const injured: string[] = [];
    const tired: string[] = [];
    for (const slot of tactics.slots) {
      if (slot.playerId === null) continue;
      const player = playerMap.get(slot.playerId);
      if (!player) continue;
      if (player.injured) {
        injured.push(player.name);
      } else if (player.fitness < 70) {
        tired.push(`${player.name} (${player.fitness}%)`);
      }
    }
    return { injured, tired };
  }, [playerMap, tactics.slots]);

  const conditionLabel =
    selectedSlotDefinition !== null ? (
      <>
        Assigning {selectedSlotDefinition.positionLabel}
        {selectedPlayer ? (
          <>
            {" "}·{" "}
            <EntityLink
              kind="player"
              id={selectedPlayer.id}
              label={selectedPlayer.name}
              onNavigate={onNavigate}
              className="font-medium text-paper"
            />
          </>
        ) : null}
      </>
    ) : selectedPlayer ? (
      <>
        <EntityLink
          kind="player"
          id={selectedPlayer.id}
          label={selectedPlayer.name}
          onNavigate={onNavigate}
          className="font-medium text-paper"
        />{" "}
        ready
      </>
    ) : null;

  return (
    <div className="flex h-full min-h-0 flex-col gap-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <Segmented
          options={[
            { value: "first", label: "First Team" },
            { value: "depth", label: "Squad Depth" },
            { value: "academy", label: "Academy" },
          ]}
          value={view}
          onChange={(next) => {
            setView(next);
            onViewChange?.(next);
          }}
        />
        <div className="flex flex-wrap items-center gap-2">
          {editorEnabled && view !== "depth" ? (
            <div className="inline-flex items-center gap-1 rounded-md border border-amber-400/20 bg-amber-400/[0.04] px-1 py-0.5">
              <span className="px-1 text-[11px] font-semibold uppercase tracking-[0.12em] text-amber-300/80">
                Editor
              </span>
              <button
                type="button"
                disabled={bulkBusy !== null}
                onClick={() => void runBulkAction("restore_stamina", "Restore stamina")}
                className="h-6 rounded border border-emerald-400/35 bg-emerald-400/10 px-1.5 text-[12px] font-medium text-emerald-300 hover:bg-emerald-400/18 disabled:opacity-40"
              >
                {bulkBusy === "restore_stamina" ? "Restoring…" : "Restore Stamina"}
              </button>
              <button
                type="button"
                disabled={bulkBusy !== null}
                onClick={() => void runBulkAction("max_morale", "Max morale")}
                className="h-6 rounded border border-amber-400/35 bg-amber-400/10 px-1.5 text-[12px] font-medium text-amber-300 hover:bg-amber-400/18 disabled:opacity-40"
              >
                {bulkBusy === "max_morale" ? "Applying…" : "Max Morale"}
              </button>
              <button
                type="button"
                disabled={bulkBusy !== null}
                onClick={() => void runBulkAction("heal_injuries", "Heal all injuries")}
                className="h-6 rounded border border-sky-400/35 bg-sky-400/10 px-1.5 text-[12px] font-medium text-sky-300 hover:bg-sky-400/18 disabled:opacity-40"
              >
                {bulkBusy === "heal_injuries" ? "Healing…" : "Heal Injuries"}
              </button>
            </div>
          ) : null}
          <span className="text-[13px] text-faint">
            {view === "first"
              ? `${squad.players.length} senior players`
              : view === "depth"
                ? `${squad.formation} shape · positional cover`
                : `${academy?.players.length ?? 0} prospects · ${academy?.matches ?? 0} youth matches`}
          </span>
        </div>
      </div>
      {bulkError ? <ErrorBlock message={bulkError} /> : null}

      {view === "depth" ? (
        <SquadDepthTab clubId={squad.clubId} onNavigate={onNavigate} />
      ) : view === "academy" ? (
        <AcademyView
          academy={academy}
          loading={academy === null && academyError === null}
          error={academyError}
          busy={academyBusy}
          seniorCount={squad.players.length}
          editorEnabled={editorEnabled}
          onNavigate={onNavigate}
          onPromote={promote}
          onRelease={release}
          onReload={() => void refreshAcademy()}
        />
      ) : (
      <div className="grid min-h-0 flex-1 gap-3 xl:grid-cols-[minmax(0,0.84fr)_minmax(0,1.16fr)]">
        <section className="flex min-h-0 flex-col gap-2">
          <div className="panel p-2.5">
            <div className="grid grid-cols-2 gap-2 sm:grid-cols-3 xl:grid-cols-5">
              <TacticsSelect
                label="Formation"
                value={tactics.formation}
                options={FORMATIONS}
                disabled={saving}
                onChange={(value) => startChange({ formation: value, lineup: null })}
              />
              <TacticsSelect
                label="Mentality"
                value={tactics.mentality}
                options={[
                  { value: "defensive", label: "Defensive" },
                  { value: "balanced", label: "Balanced" },
                  { value: "attacking", label: "Attacking" },
                  { value: "overload", label: "Overload" },
                ]}
                disabled={saving}
                onChange={(value) => startChange({ mentality: value })}
              />
              <TacticsSelect
                label="Passing"
                value={tactics.passing}
                options={[
                  { value: "short", label: "Short" },
                  { value: "mixed", label: "Mixed" },
                  { value: "direct", label: "Direct" },
                ]}
                disabled={saving}
                onChange={(value) => startChange({ passing: value })}
              />
              <TacticsSelect
                label="Pressing"
                value={tactics.pressing}
                options={[
                  { value: "low", label: "Low" },
                  { value: "normal", label: "Normal" },
                  { value: "high", label: "High" },
                ]}
                disabled={saving}
                onChange={(value) => startChange({ pressing: value })}
              />
              <TacticsSelect
                label="Marking"
                title="Zonal: holds shape vs. Short passing · Mixed: balanced zonal base with key-runner tracking · Man-Marking: disrupts Direct play & runners, higher stamina & card risk"
                value={tactics.marking}
                options={[
                  { value: "zonal", label: "Zonal" },
                  { value: "mixed", label: "Mixed" },
                  { value: "man_marking", label: "Man-Marking" },
                ]}
                disabled={saving}
                onChange={(value) => startChange({ marking: value })}
              />
            </div>
            <div className="mt-2 flex flex-wrap items-center justify-between gap-2 border-t border-line pt-2">
              <span className="text-[13px] text-faint">
                {saving ? "Saving changes…" : `${tactics.formation} · ${tactics.mentality}`}
              </span>
              <div className="flex flex-wrap items-center gap-1.5">
                <label className="flex items-center gap-1 text-[12px] text-faint">
                  <span className="font-semibold text-amber-300">C</span>
                  <select
                    value={squad.captainId ?? ""}
                    disabled={saving}
                    onChange={(event) => {
                      const id = Number(event.target.value);
                      if (Number.isFinite(id) && id > 0) changeCaptain(id);
                    }}
                    className="h-7 max-w-[110px] rounded border border-line bg-ink-950 px-1.5 text-[12px] text-paper outline-none focus:border-amber-400/40 disabled:opacity-45"
                  >
                    {squad.players.map((player) => (
                      <option key={player.id} value={player.id} className="bg-ink-900">
                        {player.name}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="flex items-center gap-1 text-[12px] text-faint">
                  <span className="font-semibold text-sky-300">VC</span>
                  <select
                    value={squad.viceCaptainId ?? ""}
                    disabled={saving}
                    onChange={(event) => {
                      const id = Number(event.target.value);
                      if (Number.isFinite(id) && id > 0) changeViceCaptain(id);
                    }}
                    className="h-7 max-w-[110px] rounded border border-line bg-ink-950 px-1.5 text-[12px] text-paper outline-none focus:border-sky-400/40 disabled:opacity-45"
                  >
                    {squad.players.map((player) => (
                      <option key={player.id} value={player.id} className="bg-ink-900">
                        {player.name}
                      </option>
                    ))}
                  </select>
                </label>
                <button
                  type="button"
                  onClick={onAutoPick}
                  disabled={saving}
                  className="h-7 rounded-md border border-emerald-400/35 bg-emerald-400/10 px-2.5 text-[13px] font-medium text-emerald-300 hover:bg-emerald-400/18 disabled:opacity-45"
                >
                  Auto-pick XI
                </button>
              </div>
            </div>
          </div>

          <div className="panel flex min-h-0 flex-1 flex-col overflow-hidden">
            <div className="flex min-h-[180px] flex-1 flex-col gap-2 p-2.5">
              <div className="flex items-center justify-between">
                <span className="text-[12px] font-semibold uppercase tracking-[0.14em] text-faint">
                  Starting XI
                </span>
                <span className="max-w-[60%] truncate text-[13px] text-faint">
                  {conditionLabel ?? `${squad.formation} shape`}
                </span>
              </div>
              <div className="relative mx-auto aspect-[5/6] max-h-full min-h-[300px] w-full max-w-[560px] overflow-hidden rounded-lg border border-emerald-400/12 bg-ink-950">
                <div className="absolute inset-x-2 inset-y-2 rounded border border-emerald-400/14" />
                <div className="absolute left-1/2 top-1/2 h-20 w-20 -translate-x-1/2 -translate-y-1/2 rounded-full border border-emerald-400/12" />
                <div className="absolute left-1/2 top-1/2 h-px w-full -translate-y-1/2 bg-emerald-400/[0.08]" />
                <div className="absolute left-1/2 top-0 h-[15%] w-[34%] -translate-x-1/2 border-x border-b border-emerald-400/12" />
                <div className="absolute bottom-0 left-1/2 h-[15%] w-[48%] -translate-x-1/2 border-x border-t border-emerald-400/12" />
                <div className="absolute bottom-0 left-1/2 h-[7%] w-[24%] -translate-x-1/2 border-x border-t border-emerald-400/18" />

                {synergies.length > 0 ? (
                  <svg
                    className="pointer-events-none absolute inset-0 h-full w-full overflow-visible"
                    viewBox="0 0 100 100"
                    preserveAspectRatio="none"
                    aria-hidden="true"
                  >
                    {synergies.map((synergy) => {
                      const first = positions.get(synergy.slotA);
                      const second = positions.get(synergy.slotB);
                      if (!first || !second) return null;
                      const developing = synergy.tier === "developing";
                      const iconic = synergy.tier === "iconic";
                      const key = synergyKey(synergy);
                      return (
                        <g key={key}>
                          <line
                            x1={first.x}
                            y1={first.y}
                            x2={second.x}
                            y2={second.y}
                            stroke={developing ? "rgba(148,163,184,0.55)" : iconic ? "#6ee7b7" : "#34d399"}
                            strokeWidth={developing ? 0.38 : iconic ? 0.72 : 0.55}
                            strokeDasharray={developing ? "2 2" : undefined}
                            strokeLinecap="round"
                            opacity={developing ? 0.55 : 0.8}
                            className="pointer-events-none"
                          >
                            <title>{synergyTitle(synergy)}</title>
                          </line>
                          <line
                            x1={first.x}
                            y1={first.y}
                            x2={second.x}
                            y2={second.y}
                            stroke="transparent"
                            strokeWidth={3}
                            style={{ pointerEvents: "stroke" }}
                            className="cursor-help"
                            onMouseEnter={() => setHoveredSynergyKey(key)}
                            onMouseLeave={() => setHoveredSynergyKey((value) => (value === key ? null : value))}
                          >
                            <title>{synergyTitle(synergy)}</title>
                          </line>
                        </g>
                      );
                    })}
                  </svg>
                ) : null}

                {hoveredSynergy ? (
                  <div className="pointer-events-none absolute left-1/2 top-2 z-30 w-[78%] -translate-x-1/2 rounded-md border border-emerald-400/35 bg-ink-950/95 px-2 py-1 text-center text-[12px] leading-snug text-paper shadow-lg">
                    <span className="font-semibold text-emerald-300">{hoveredSynergy.name}</span>
                    <span className="text-faint">
                      {" "}· {hoveredSynergy.tierLabel} · {hoveredSynergy.startsTogether} starts
                    </span>
                    <div className="text-[11px] text-muted">{hoveredSynergy.effect}</div>
                  </div>
                ) : null}

                {tactics.slots.map((slot) => {
                  const position = positions.get(slot.index) ?? { x: 50, y: 50 };
                  const player = slotPlayer(slot.index);
                  const isSelected = selectedSlot === slot.index;
                  const isDropTarget = dropSlot === slot.index;
                  const familiarityTier = player ? slot.familiarityTier : null;
                  const naturalPosition = slot.playerPosition ?? player?.position ?? null;
                  const secondaryText = slot.secondaryPositions.length
                    ? slot.secondaryPositions.join(", ")
                    : "None";
                  const familiarityPercent = Math.round((slot.familiarityMultiplier ?? 1) * 100);
                  const needsBadge =
                    Boolean(player) &&
                    familiarityTier !== null &&
                    familiarityTier !== "natural";
                  return (
                    <div
                      key={slot.index}
                      role="button"
                      tabIndex={0}
                      draggable={Boolean(player)}
                      onKeyDown={(event) => {
                        if (event.key === "Enter" || event.key === " ") {
                          event.preventDefault();
                          onSlotClick(slot.index);
                        }
                      }}
                      onDragStart={(event) => {
                        if (!player) return;
                        setDragSource({ kind: "slot", index: slot.index });
                        event.dataTransfer.effectAllowed = "move";
                      }}
                      onDragEnd={() => {
                        setDragSource(null);
                        setDropSlot(null);
                      }}
                      onDragOver={(event) => {
                        event.preventDefault();
                        setDropSlot(slot.index);
                      }}
                      onDragLeave={() => setDropSlot((value) => (value === slot.index ? null : value))}
                      onDrop={(event) => {
                        event.preventDefault();
                        dropOnSlot(slot.index);
                      }}
                      onMouseEnter={() => {
                        if (!player) return;
                        const linked = synergies.find(
                          (synergy) => synergy.playerA === player.id || synergy.playerB === player.id,
                        );
                        setHoveredSynergyKey(linked ? synergyKey(linked) : null);
                      }}
                      onMouseLeave={() => setHoveredSynergyKey(null)}
                      onClick={() => onSlotClick(slot.index)}
                      className={cn(
                        "absolute z-10 flex w-[108px] -translate-x-1/2 -translate-y-1/2 flex-col items-center gap-0.5 rounded-lg border px-1.5 py-1.5 text-center transition-colors",
                        isDropTarget
                          ? "border-white/60 bg-white/10"
                          : isSelected
                            ? "border-emerald-300/70 bg-emerald-400/12"
                            : "border-white/[0.06] bg-ink-900/90 hover:border-emerald-400/35",
                      )}
                      style={{ left: `${position.x}%`, top: `${position.y}%` }}
                      title={
                        player
                          ? `${player.name} · Natural ${naturalPosition ?? player.position} · Secondary ${secondaryText} · ${slot.familiarityTierLabel ?? "Natural"} (${familiarityPercent}%)${player.isCaptain ? " · Captain" : player.isViceCaptain ? " · Vice-captain" : ""}${synergies.filter((synergy) => synergy.playerA === player.id || synergy.playerB === player.id).map((synergy) => ` · ${synergyTitle(synergy)}`).join("")}`
                          : `${slot.positionLabel} · empty`
                      }
                    >
                      <PlayerShirt
                        club={club}
                        selected={isSelected}
                        familiarityTier={familiarityTier}
                      />
                      {!player ? (
                        <span className="absolute inset-0 flex items-center justify-center rounded-full text-[13px] text-faint">
                          +
                        </span>
                      ) : null}
                      <span className="flex w-full min-w-0 items-center justify-center gap-1">
                        <PositionBadge
                          code={slot.position}
                          className="h-[18px] min-w-[26px] shrink-0 rounded-sm px-1 text-[12px]"
                        />
                        {player ? (
                          <>
                            <EntityLink
                              kind="player"
                              id={player.id}
                              label={player.name.split(" ").slice(-1)[0] ?? player.name}
                              onNavigate={onNavigate}
                              className="min-w-0 flex-1 truncate text-[12px] font-medium text-paper"
                            />
                            {player.isCaptain ? (
                              <span
                                title="Club captain"
                                className="inline-flex h-[15px] shrink-0 items-center rounded border border-amber-400/40 bg-amber-400/15 px-1 text-[10px] font-semibold leading-none text-amber-300"
                              >
                                C
                              </span>
                            ) : player.isViceCaptain ? (
                              <span
                                title="Vice-captain"
                                className="inline-flex h-[15px] shrink-0 items-center rounded border border-sky-400/40 bg-sky-400/15 px-1 text-[10px] font-semibold leading-none text-sky-300"
                              >
                                VC
                              </span>
                            ) : null}
                          </>
                        ) : (
                          <span className="min-w-0 flex-1 truncate text-[12px] font-medium text-paper">
                            Empty
                          </span>
                        )}
                      </span>
                      {needsBadge ? (
                        <span
                          title={`Natural ${naturalPosition ?? "—"} · Secondary ${secondaryText} · ${slot.familiarityTierLabel ?? "Unfamiliar"} (${familiarityPercent}%)`}
                          className={cn(
                            "inline-flex h-[16px] max-w-full items-center justify-center rounded border px-1 text-[10px] font-semibold leading-none",
                            familiarityTier === "unfamiliar"
                              ? "border-red-400/35 bg-red-400/12 text-red-300"
                              : "border-amber-400/35 bg-amber-400/12 text-amber-300",
                          )}
                        >
                          {familiarityTier === "unfamiliar"
                            ? "Out of pos"
                            : `${naturalPosition ?? "—"} → ${slot.position}`}
                        </span>
                      ) : null}
                      {player ? (
                        <>
                          <span className="flex w-full items-center gap-1">
                            <span className="h-[3px] flex-1 overflow-hidden rounded-full bg-ink-700">
                              <span
                                className={cn(
                                  "block h-full rounded-full",
                                  player.fitness >= 80
                                    ? "bg-emerald-500"
                                    : player.fitness >= 60
                                      ? "bg-lime-400"
                                      : player.fitness >= 45
                                        ? "bg-amber-400"
                                        : "bg-red-500",
                                )}
                                style={{ width: `${Math.max(3, player.fitness)}%` }}
                              />
                            </span>
                            <span className="text-[11px] tabnum text-faint">
                              {player.fitness}%
                            </span>
                          </span>
                          <span className="flex items-center gap-1">
                            <span className="text-[11px] text-faint">Form</span>
                            <span
                              title={`Form ${player.form}/20`}
                              className={cn(
                                "inline-flex h-[18px] min-w-[20px] items-center justify-center rounded-sm border px-1 text-[12px] font-semibold tabnum",
                                player.form >= 15
                                  ? "border-emerald-400/30 bg-emerald-400/10 text-emerald-300"
                                  : player.form >= 10
                                    ? "border-amber-400/30 bg-amber-400/10 text-amber-300"
                                    : "border-red-400/30 bg-red-400/10 text-red-300",
                              )}
                            >
                              {player.form}
                            </span>
                          </span>
                        </>
                      ) : null}
                    </div>
                  );
                })}
              </div>
              {selectedSlotDefinition ? (
                <div className="shrink-0 rounded-md border border-emerald-400/20 bg-emerald-400/[0.05] px-2.5 py-1.5">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[13px] text-emerald-200/90">
                      Best available for {selectedSlotDefinition.positionLabel}
                    </span>
                    <span className="text-[12px] text-faint">Click to assign</span>
                  </div>
                  <div className="mt-1 flex flex-wrap gap-1">
                    {orderedForSlot.map((player) => (
                      <div
                        key={player.id}
                        role="button"
                        tabIndex={0}
                        onClick={() => assignPlayer(player.id, selectedSlotDefinition.index)}
                        onKeyDown={(event) => {
                          if (event.key === "Enter" || event.key === " ") {
                            event.preventDefault();
                            assignPlayer(player.id, selectedSlotDefinition.index);
                          }
                        }}
                        className="inline-flex items-center gap-1.5 rounded border border-line bg-ink-900 px-1.5 py-0.5 text-[13px] text-muted hover:border-emerald-400/30 hover:text-paper"
                      >
                        <EntityLink
                          kind="player"
                          id={player.id}
                          label={player.name.split(" ").slice(-1)[0] ?? player.name}
                          onNavigate={onNavigate}
                          className="font-medium text-paper"
                        />
                        <span className="tabnum">{player.currentAbility}</span>
                      </div>
                    ))}
                  </div>
                </div>
              ) : null}
            </div>
          </div>

          <Panel title="Lineup Summary & Alerts" bodyClassName="px-2.5 py-2">
            <div className="flex flex-col gap-1.5 text-[12px]">
              {outOfPositionStarters.length > 0 ? (
                <p className="text-amber-300">
                  <span className="font-semibold">
                    {outOfPositionStarters.length} out of position:
                  </span>{" "}
                  {outOfPositionStarters.join(", ")}
                </p>
              ) : (
                <p className="text-emerald-300">Every starter is natural or comfortable in their slot.</p>
              )}
              {starterAlerts.injured.length > 0 ? (
                <p className="text-red-300">
                  <span className="font-semibold">Injured starter:</span>{" "}
                  {starterAlerts.injured.join(", ")}
                </p>
              ) : null}
              {starterAlerts.tired.length > 0 ? (
                <p className="text-amber-300">
                  <span className="font-semibold">Low condition:</span>{" "}
                  {starterAlerts.tired.join(", ")}
                </p>
              ) : null}
              {starterAlerts.injured.length === 0 && starterAlerts.tired.length === 0 ? (
                <p className="text-muted">No injury or condition alerts in the starting XI.</p>
              ) : null}
              {synergies.length > 0 ? (
                <div className="border-t border-line pt-1.5">
                  <span className="text-[11px] font-semibold uppercase tracking-[0.12em] text-faint">
                    Pitch Synergies
                  </span>
                  <div className="mt-1 flex flex-col gap-0.5">
                    {synergies.slice(0, 6).map((synergy) => (
                      <button
                        key={synergyKey(synergy)}
                        type="button"
                        onMouseEnter={() => setHoveredSynergyKey(synergyKey(synergy))}
                        onMouseLeave={() => setHoveredSynergyKey(null)}
                        title={synergyTitle(synergy)}
                        className={cn(
                          "flex w-full items-center justify-between gap-2 rounded px-1 py-0.5 text-left text-[12px]",
                          synergy.tier === "developing"
                            ? "text-faint hover:bg-white/[0.03]"
                            : "text-emerald-300 hover:bg-emerald-400/[0.06]",
                        )}
                      >
                        <span className="truncate">
                          <span className="font-medium">{synergy.name}</span>
                          <span className="text-faint">
                            {" "}· {synergy.playerAName.split(" ").slice(-1)[0]} +{" "}
                            {synergy.playerBName.split(" ").slice(-1)[0]}
                          </span>
                        </span>
                        <span className="shrink-0 tabnum text-[11px] text-faint">
                          {synergy.tierLabel} · {synergy.startsTogether}st
                        </span>
                      </button>
                    ))}
                  </div>
                </div>
              ) : null}
              <p
                className={cn(
                  "border-t border-line pt-1.5 font-medium",
                  tactics.tacticalFitScore >= 75
                    ? "text-emerald-300"
                    : tactics.tacticalFitScore >= 58
                      ? "text-amber-300"
                      : "text-red-300",
                )}
              >
                Tactical fit: {tactics.tacticalFitScore}% · {tactics.tacticalFitLabel}
              </p>
            </div>
          </Panel>
        </section>

        <section className="panel flex min-h-0 flex-col overflow-hidden">
          <div className="flex shrink-0 flex-wrap items-center gap-2 border-b border-line px-3 py-2">
            <Segmented options={GROUP_FILTERS} value={groupFilter} onChange={setGroupFilter} />
            <div className="ml-auto flex items-center gap-2">
              {selectedSlot !== null || selectedPlayerId !== null ? (
                <button
                  type="button"
                  onClick={() => {
                    setSelectedSlot(null);
                    setSelectedPlayerId(null);
                  }}
                  className="h-7 rounded-md border border-line px-2 text-[13px] text-muted hover:bg-ink-800 hover:text-paper"
                >
                  Clear
                </button>
              ) : null}
              <Segmented
                options={[
                  { value: "readiness", label: "Match readiness" },
                  { value: "contracts", label: "Contracts & value" },
                ]}
                value={columnView}
                onChange={setColumnView}
              />
            </div>
          </div>
          <div className="min-h-0 flex-1 overflow-auto">
            <table className="w-full min-w-[500px] border-collapse text-left text-[13px]">
              <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
                <tr>
                  <th className="h-8 w-[52px] px-1 text-center text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                    Slot
                  </th>
                  <th className="h-8 min-w-[130px] px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                    Player
                  </th>
                  <th className="h-8 w-[128px] px-1 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                    Pos
                  </th>
                  {columnView === "readiness" ? (
                    <>
                      <th className="h-8 w-9 px-1 text-center text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                        Age
                      </th>
                      <th className="h-8 w-[78px] px-1 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                        Cond
                      </th>
                      <th className="h-8 w-9 px-1 text-center text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                        Mor
                      </th>
                      <th className="h-8 w-10 px-1 text-center text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                        Form
                      </th>
                      <th className="h-8 w-11 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                        Avg
                      </th>
                    </>
                  ) : (
                    <>
                      <th className="h-8 w-[72px] px-1 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                        Role
                      </th>
                      <th className="h-8 w-[66px] px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                        Wage
                      </th>
                      <th className="h-8 w-[72px] px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                        Expires
                      </th>
                      <th className="h-8 w-[64px] px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">
                        Value
                      </th>
                    </>
                  )}
                </tr>
              </thead>
              <tbody>
                {groups.map((group) => {
                  const filtered =
                    groupFilter === "ALL"
                      ? group.players
                      : group.players.filter((player) => player.positionGroup === groupFilter);
                  return (
                    <GroupRows
                      key={group.key}
                      groupKey={group.key as "starters" | "subs" | "reserves"}
                      label={group.label}
                      count={filtered.length}
                      tone={group.tone}
                      players={filtered}
                      columnView={columnView}
                      selectedSlot={selectedSlotDefinition}
                      selectedPlayerId={selectedPlayerId}
                      compatibleIds={compatibleIds}
                      starterSlots={starterSlotByPlayerId}
                      roleById={roleById}
                      form={squad.formation}
                      onNavigate={onNavigate}
                      onPlayerClick={onPlayerClick}
                      onDragStart={(playerId) => setDragSource({ kind: "player", playerId })}
                      onDragEnd={() => setDragSource(null)}
                      emptyMessage={
                        group.players.length === 0
                          ? group.key === "reserves"
                            ? "No reserve players"
                            : "No players"
                          : "No players match this filter"
                      }
                    />
                  );
                })}
              </tbody>
            </table>
          </div>
          <div className="flex shrink-0 items-center justify-between gap-2 border-t border-line px-3 py-1.5 text-[13px] text-faint">
            <span>
              {squad.players.length} players · {formatCompactMoney(squad.weeklyWageSpend)} p/w
            </span>
            <span>
              {squad.leagueName}
              {squad.leaguePosition ? ` · ${squad.leaguePosition}` : ""}
            </span>
          </div>
        </section>
      </div>
      )}
      {bulkToast ? (
        <div
          role="status"
          className="pointer-events-none fixed bottom-4 right-4 z-40 inline-flex items-center gap-2 rounded-md border border-emerald-400/40 bg-ink-900 px-3 py-2 text-[13px] font-medium text-emerald-200 shadow-xl"
        >
          <CheckIcon size={13} />
          {bulkToast}
        </div>
      ) : null}
    </div>
  );
}

function TrendMarker({ total }: { total: number }) {
  if (total >= 2) {
    return (
      <span
        title={`+${total} attribute points this season`}
        className="shrink-0 text-[12px] font-semibold leading-none text-emerald-400"
      >
        ↑
      </span>
    );
  }
  if (total <= -2) {
    return (
      <span
        title={`${total} attribute points this season`}
        className="shrink-0 text-[12px] font-semibold leading-none text-rose-300/85"
      >
        ↓
      </span>
    );
  }
  return null;
}

function academyAssessment(potential: number): { label: string; tone: "neutral" | "emerald" | "amber" | "red" | "sky" | "orange" } {
  if (potential >= 170) return { label: "Elite prospect", tone: "emerald" };
  if (potential >= 140) return { label: "Strong prospect", tone: "sky" };
  if (potential >= 110) return { label: "Promising", tone: "amber" };
  return { label: "Squad filler", tone: "neutral" };
}

function AcademyView({
  academy,
  loading,
  error,
  busy,
  seniorCount,
  editorEnabled,
  onNavigate,
  onPromote,
  onRelease,
  onReload,
}: {
  academy: AcademySquad | null;
  loading: boolean;
  error: string | null;
  busy: string | null;
  seniorCount: number;
  editorEnabled: boolean;
  onNavigate: Navigate;
  onPromote: (playerId: number) => void;
  onRelease: (playerId: number) => void;
  onReload: () => void;
}) {
  if (error) {
    return (
      <Panel title="Academy" className="min-h-[280px]">
        <div className="p-3">
          <p className="mb-2 text-[13px] text-red-300">{error}</p>
          <button
            type="button"
            onClick={onReload}
            className="h-7 rounded border border-line px-2.5 text-[13px] text-muted hover:bg-ink-800"
          >
            Retry
          </button>
        </div>
      </Panel>
    );
  }
  if (!academy || loading) {
    return (
      <Panel title="Academy" className="min-h-[280px]">
        <LoadingBlock label="Loading academy" />
      </Panel>
    );
  }

  return (
    <div className="panel flex min-h-0 flex-1 flex-col overflow-hidden">
      <div className="grid shrink-0 grid-cols-2 border-b border-line md:grid-cols-4 xl:grid-cols-6">
        <Metric label="Prospects" value={academy.players.length} hint={`${academy.matches} youth matches`} className="border-b border-r border-line" />
        <Metric label="Youth goals" value={academy.goals} hint="this season" className="border-b border-r border-line" />
        <Metric label="Average age" value={(academy.averageAge ?? 0).toFixed(1)} className="border-b border-r border-line" />
        <Metric label="Youth level" value={`${academy.youthLevel}/10`} hint={`Development x${(academy.developmentFactor ?? 1).toFixed(2)}`} className="border-b border-r border-line" />
        <Metric label="Head of Youth" value={academy.headOfYouthRating > 0 ? `${academy.headOfYouthRating}/20` : "Vacant"} className="border-b border-r border-line" />
        <Metric label="Senior squad" value={seniorCount} hint="soft cap 28" className="border-b border-line" />
      </div>
      <div className="min-h-0 flex-1 overflow-auto">
        {academy.players.length === 0 ? (
          <EmptyState title="No academy prospects" body="The annual intake arrives each summer. Release or promote players to make room." />
        ) : (
          <table className="w-full min-w-[720px] border-collapse text-left text-[13px]">
            <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
              <tr>
                <th className="h-8 min-w-[150px] px-2.5 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Player</th>
                <th className="h-8 w-12 px-1 text-center text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Pos</th>
                <th className="h-8 w-10 px-1 text-center text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Age</th>
                {editorEnabled ? (
                  <>
                    <th className="h-8 w-12 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">CA</th>
                    <th className="h-8 w-12 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">PA</th>
                  </>
                ) : null}
                <th className="h-8 min-w-[120px] px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Scout assessment</th>
                <th className="h-8 w-11 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Apps</th>
                <th className="h-8 w-11 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Gls</th>
                <th className="h-8 w-12 px-1 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Avg</th>
                <th className="h-8 w-[128px] px-2 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Actions</th>
              </tr>
            </thead>
            <tbody>
              {academy.players.map((player) => {
                const assessment = academyAssessment(player.potential);
                return (
                  <tr key={player.id} className="h-[34px] border-b border-line/60 hover:bg-ink-800/60">
                    <td className="max-w-56 px-2.5">
                      <div className="flex min-w-0 items-center gap-1.5">
                        <EntityLink
                          kind="player"
                          id={player.id}
                          label={player.name}
                          onNavigate={onNavigate}
                          className="truncate text-paper"
                        />
                        <TrendMarker total={player.attributeChangeTotal} />
                      </div>
                    </td>
                    <td className="px-1 text-center">
                      <PositionBadge code={player.position} group={player.positionGroup} />
                    </td>
                    <td className="px-1 text-center tabnum text-muted">{player.age}</td>
                    {editorEnabled ? (
                      <>
                        <td className="px-1 text-right tabnum text-muted">{player.currentAbility}</td>
                        <td className="px-1 text-right tabnum text-paper">{player.potential}</td>
                      </>
                    ) : null}
                    <td className="px-2">
                      <Badge tone={assessment.tone}>{assessment.label}</Badge>
                    </td>
                    <td className="px-1 text-right tabnum text-muted">{player.youthApps}</td>
                    <td className="px-1 text-right tabnum text-muted">{player.youthGoals}</td>
                    <td className="px-1 text-right tabnum text-muted">
                      {(player.youthAverageRating ?? 0) > 0 ? (player.youthAverageRating ?? 0).toFixed(2) : "—"}
                    </td>
                    <td className="px-2 text-right">
                      <div className="flex items-center justify-end gap-1">
                        <button
                          type="button"
                          disabled={busy !== null || seniorCount >= 28}
                          onClick={() => onPromote(player.id)}
                          title={seniorCount >= 28 ? "Senior squad is at the 28-player soft cap" : "Promote to first team"}
                          className="h-6 rounded border border-emerald-400/40 bg-emerald-400/10 px-2 text-[13px] font-medium text-emerald-300 hover:bg-emerald-400/20 disabled:opacity-35"
                        >
                          {busy === `promote-${player.id}` ? "…" : "Promote"}
                        </button>
                        <button
                          type="button"
                          disabled={busy !== null}
                          onClick={() => onRelease(player.id)}
                          className="h-6 rounded border border-red-400/30 px-2 text-[13px] text-red-300 hover:bg-red-400/10 disabled:opacity-35"
                        >
                          {busy === `release-${player.id}` ? "…" : "Release"}
                        </button>
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}
      </div>
      <div className="flex shrink-0 items-center justify-between gap-2 border-t border-line px-3 py-1.5 text-[13px] text-faint">
        <span>Players turn 20 at the season rollover.</span>
        <EntityLink
          kind="club"
          id={academy.clubId}
          label={academy.clubName}
          onNavigate={onNavigate}
          className="font-normal text-faint"
        />
      </div>
    </div>
  );
}

function GroupRows({
  groupKey,
  label,
  count,
  tone,
  players,
  columnView,
  selectedSlot,
  selectedPlayerId,
  compatibleIds,
  starterSlots,
  roleById,
  form,
  onNavigate,
  onPlayerClick,
  onDragStart,
  onDragEnd,
  emptyMessage,
}: {
  groupKey: "starters" | "subs" | "reserves";
  label: string;
  count: number;
  tone: string;
  players: PlayerSummary[];
  columnView: ColumnView;
  selectedSlot: Tactics["slots"][number] | null;
  selectedPlayerId: number | null;
  compatibleIds: Set<number>;
  starterSlots: Map<number, Tactics["slots"][number]>;
  roleById: Map<number, string>;
  form: string;
  onNavigate: Navigate;
  onPlayerClick: (player: PlayerSummary) => void;
  onDragStart: (playerId: number) => void;
  onDragEnd: () => void;
  emptyMessage: string;
}) {
  const columns = columnView === "readiness" ? 8 : 7;
  return (
    <>
      <tr>
        <td
          colSpan={columns}
          className="h-7 border-y border-line bg-ink-950/45 px-2 text-[12px] font-semibold uppercase tracking-[0.16em] text-faint"
        >
          <span className="flex items-center gap-2">
            <span
              className={cn(
                "h-1.5 w-1.5 rounded-full",
                tone === "emerald"
                  ? "bg-emerald-400"
                  : tone === "amber"
                    ? "bg-amber-400"
                    : "bg-slate-500",
              )}
            />
            {label}
            <span className="font-normal normal-case tracking-normal text-faint/80">
              {count} · {form}
            </span>
          </span>
        </td>
      </tr>
      {players.length === 0 ? (
        <tr>
          <td colSpan={columns} className="px-3 py-4 text-center text-[13px] text-faint">
            {emptyMessage}
          </td>
        </tr>
      ) : (
        players.map((player) => {
          const selectedSlotFamiliarity = selectedSlot
            ? familiarityForSlot(player, selectedSlot.position)
            : null;
          const compatible = selectedSlot ? compatibleIds.has(player.id) : false;
          const selected = selectedPlayerId === player.id;
          const starterSlot = starterSlots.get(player.id);
          const playedTier = starterSlot?.familiarityTier ?? null;
          const outOfPositionStarter =
            groupKey === "starters" &&
            playedTier !== null &&
            playedTier !== "natural" &&
            playedTier !== "secondary";
          const unfamiliarStarter = outOfPositionStarter && playedTier === "unfamiliar";
          const playedSlotCode =
            groupKey === "starters"
              ? starterSlot?.position ?? "—"
              : groupKey === "subs"
                ? "SUB"
                : "RES";
          const rowTone = selected
            ? "bg-emerald-400/12"
            : selectedSlotFamiliarity?.tier === "natural"
              ? "bg-emerald-400/[0.08] hover:bg-emerald-400/[0.12]"
              : selectedSlotFamiliarity?.tier === "secondary"
                ? "bg-amber-400/[0.075] hover:bg-amber-400/[0.11]"
                : unfamiliarStarter
                  ? "bg-red-400/[0.065] hover:bg-red-400/[0.10]"
                  : outOfPositionStarter
                    ? "bg-amber-400/[0.05] hover:bg-amber-400/[0.085]"
                    : compatible
                      ? "bg-emerald-400/[0.04] hover:bg-emerald-400/[0.075]"
                      : "hover:bg-ink-800/60";
          return (
            <tr
              key={player.id}
              draggable={!player.injured}
              onDragStart={() => onDragStart(player.id)}
              onDragEnd={onDragEnd}
              onClick={() => onPlayerClick(player)}
              className={cn(
                "h-[30px] cursor-pointer border-b border-line-soft/60 transition-colors",
                rowTone,
                player.injured && "opacity-55",
              )}
            >
              <td className="px-1 text-center">
                {groupKey === "starters" ? (
                  <PositionBadge
                    code={playedSlotCode}
                    className="h-[20px] min-w-[30px] px-1 text-[11px]"
                    title={`Played slot ${playedSlotCode}`}
                  />
                ) : (
                  <span
                    title={groupKey === "subs" ? "Substitute" : "Reserve"}
                    className={cn(
                      "inline-flex h-[20px] min-w-[30px] items-center justify-center rounded border px-1 text-[11px] font-semibold",
                      groupKey === "subs"
                        ? "border-amber-400/30 bg-amber-400/10 text-amber-300"
                        : "border-line bg-ink-800 text-faint",
                    )}
                  >
                    {playedSlotCode}
                  </span>
                )}
              </td>
              <td className="max-w-[190px] px-2">
                <div className="flex min-w-0 items-center gap-1.5">
                  <EntityLink
                    kind="player"
                    id={player.id}
                    label={player.name}
                    onNavigate={onNavigate}
                    className="truncate text-paper"
                  />
                  <TrendMarker total={player.attributeChangeTotal} />
                  {player.isCaptain ? (
                    <span
                      title="Club captain"
                      className="inline-flex h-[18px] shrink-0 items-center rounded border border-amber-400/40 bg-amber-400/12 px-1 text-[11px] font-semibold text-amber-300"
                    >
                      C
                    </span>
                  ) : player.isViceCaptain ? (
                    <span
                      title="Vice-captain"
                      className="inline-flex h-[18px] shrink-0 items-center rounded border border-sky-400/40 bg-sky-400/12 px-1 text-[11px] font-semibold text-sky-300"
                    >
                      VC
                    </span>
                  ) : null}
                  {player.injured ? (
                    <span className="inline-flex h-[20px] items-center rounded-sm border border-red-400/30 bg-red-400/10 px-1.5 text-[12px] font-semibold text-red-300">
                      INJ
                    </span>
                  ) : null}
                  {player.retrainingPosition ? (
                    <span
                      title={`Retraining to ${player.retrainingPosition} · ${player.retrainingProgress}%`}
                      className="inline-flex h-[18px] shrink-0 items-center rounded border border-sky-400/30 bg-sky-400/10 px-1 text-[11px] font-semibold tabnum text-sky-300"
                    >
                      → {player.retrainingPosition} {player.retrainingProgress}%
                    </span>
                  ) : null}
                  {compatible ? (
                    <span
                      className={cn(
                        "h-1.5 w-1.5 shrink-0 rounded-full",
                        selectedSlotFamiliarity?.tier === "natural"
                          ? "bg-emerald-400"
                          : selectedSlotFamiliarity?.tier === "secondary"
                            ? "bg-amber-400"
                            : "bg-emerald-400/60",
                      )}
                      title="Fits this slot"
                    />
                  ) : null}
                </div>
              </td>
              <td className="w-[128px] max-w-[128px] px-1">
                <div className="flex min-w-0 items-center gap-1 whitespace-nowrap">
                  <PositionBadge
                    code={player.position}
                    group={player.positionGroup}
                    className="h-[21px] min-w-[28px] shrink-0 px-1 text-[12px]"
                    title={`Natural ${player.position}`}
                  />
                  {player.secondaryPositions.length > 0 ? (
                    <span className="truncate text-[11px] text-faint">
                      {player.secondaryPositions.join(", ")}
                    </span>
                  ) : null}
                </div>
              </td>
              {columnView === "readiness" ? (
                <>
                  <td className="px-1 text-center tabnum text-muted">{player.age}</td>
                  <td className="px-1">
                    <ConditionBar value={player.fitness} />
                  </td>
                  <td className="px-1 text-center">
                    <MoraleMeter value={player.morale} />
                  </td>
                  <td className="px-1 text-center tabnum text-muted">{player.form}</td>
                  <td
                    className={cn(
                      "px-1 text-right tabnum",
                      ratingClass(player.averageRating ?? 0),
                    )}
                  >
                    {player.averageRating && player.averageRating > 0
                      ? player.averageRating.toFixed(2)
                      : "—"}
                  </td>
                </>
              ) : (
                <>
                  <td className="px-1 text-[13px] text-muted">
                    {roleById.get(player.id) ?? "Squad player"}
                  </td>
                  <td className="px-1 text-right tabnum text-paper">{formatMoney(player.wage)}</td>
                  <td className="px-1 text-right text-[13px] tabnum text-faint">
                    {formatDate(player.contractExpires)}
                  </td>
                  <td className="px-1 text-right tabnum text-amber-300">
                    {formatMoney(player.value)}
                  </td>
                </>
              )}
            </tr>
          );
        })
      )}
    </>
  );
}

function TacticsSelect({
  label,
  title,
  value,
  options,
  disabled,
  onChange,
}: {
  label: string;
  title?: string;
  value: string;
  options: Array<{ value: string; label: string }>;
  disabled: boolean;
  onChange: (value: string) => void;
}) {
  return (
    <label title={title} className="flex min-w-0 flex-col gap-1">
      <span className="text-[13px] text-faint">{label}</span>
      <select
        value={value}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value)}
        className="h-8 w-full rounded-md border border-line bg-ink-950 px-1.5 text-[13px] text-paper outline-none focus:border-emerald-400/40 disabled:opacity-45"
      >
        {options.map((option) => (
          <option key={option.value} value={option.value} className="bg-ink-900">
            {option.label}
          </option>
        ))}
      </select>
    </label>
  );
}
