import { useMemo, useState } from "react";

import {
  MoraleMeter,
  Panel,
  PositionBadge,
  type Navigate,
} from "../components/ui";
import { cn, formatMoney } from "../lib/format";
import type { PlayerSummary, Squad, Tactics } from "../lib/models";

type TacticsChange = {
  formation: string;
  mentality: string;
  passing: string;
  pressing: string;
  lineup: number[] | null;
};

const LINE_Y: Record<string, number> = {
  gk: 91,
  def: 71,
  mid: 46,
  att: 20,
};

export function TacticsScreen({
  squad,
  tactics,
  saving,
  onSetTactics,
  onAutoPick,
  onNavigate,
}: {
  squad: Squad | null;
  tactics: Tactics | null;
  saving: boolean;
  onSetTactics: (change: TacticsChange) => void;
  onAutoPick: () => void;
  onNavigate: Navigate;
}) {
  const [selectedSlot, setSelectedSlot] = useState<number | null>(null);
  const [selectedBench, setSelectedBench] = useState<number | null>(null);
  const [dragSource, setDragSource] = useState<
    { kind: "slot"; index: number } | { kind: "bench"; playerId: number } | null
  >(null);

  const playerMap = useMemo(
    () => new Map<number, PlayerSummary>((squad?.players ?? []).map((player) => [player.id, player])),
    [squad?.players],
  );

  const positions = useMemo(() => {
    if (!tactics) return new Map<number, { x: number; y: number }>();
    const byLine = new Map<string, number[]>();
    for (const slot of tactics.slots) {
      const list = byLine.get(slot.line) ?? [];
      list.push(slot.index);
      byLine.set(slot.line, list);
    }
    const result = new Map<number, { x: number; y: number }>();
    for (const [line, indexes] of byLine) {
      indexes.forEach((index, position) => {
        result.set(index, {
          x: ((position + 1) / (indexes.length + 1)) * 100,
          y: LINE_Y[line] ?? 50,
        });
      });
    }
    return result;
  }, [tactics]);

  const startChange = (patch: Partial<TacticsChange>) => {
    if (!tactics) return;
    onSetTactics({
      formation: tactics.formation,
      mentality: tactics.mentality,
      passing: tactics.passing,
      pressing: tactics.pressing,
      lineup: tactics.starters,
      ...patch,
    });
  };

  const swapSlots = (first: number, second: number) => {
    if (!tactics || first === second) return;
    const lineup = [...tactics.starters];
    const firstPlayer = lineup[first];
    const secondPlayer = lineup[second];
    if (firstPlayer === undefined || secondPlayer === undefined) return;
    lineup[first] = secondPlayer;
    lineup[second] = firstPlayer;
    startChange({ lineup });
    setSelectedSlot(null);
  };

  const assignBench = (playerId: number, slotIndex: number) => {
    if (!tactics) return;
    const subject = playerMap.get(playerId);
    if (!subject || subject.injured) return;
    const lineup = [...tactics.starters];
    if (lineup.includes(playerId)) return;
    lineup[slotIndex] = playerId;
    startChange({ lineup });
    setSelectedSlot(null);
    setSelectedBench(null);
  };

  const onSlotClick = (index: number) => {
    if (!tactics) return;
    if (selectedBench !== null) {
      assignBench(selectedBench, index);
      return;
    }
    if (selectedSlot === null) {
      setSelectedSlot(index);
    } else if (selectedSlot === index) {
      setSelectedSlot(null);
    } else {
      swapSlots(selectedSlot, index);
    }
  };

  const onBenchClick = (playerId: number) => {
    const subject = playerMap.get(playerId);
    if (!subject || subject.injured) return;
    if (selectedSlot !== null) {
      assignBench(playerId, selectedSlot);
      return;
    }
    setSelectedBench((current) => (current === playerId ? null : playerId));
  };

  const dropOnSlot = (slotIndex: number) => {
    if (!dragSource) return;
    if (dragSource.kind === "slot") {
      swapSlots(dragSource.index, slotIndex);
    } else {
      assignBench(dragSource.playerId, slotIndex);
    }
    setDragSource(null);
  };

  if (!tactics || !squad) {
    return (
      <Panel title="TACTICS" className="h-full">
        <div className="flex h-full items-center justify-center text-[10px] tracking-[0.2em] text-faint">
          LOADING TACTICAL BOARD…
        </div>
      </Panel>
    );
  }

  const selectedPlayer = selectedBench !== null ? playerMap.get(selectedBench) : null;
  const selectedSlotPlayer =
    selectedSlot !== null ? playerMap.get(tactics.starters[selectedSlot] ?? -1) : null;
  const benchPlayers = tactics.bench
    .map((playerId) => playerMap.get(playerId))
    .filter((player): player is PlayerSummary => Boolean(player));

  return (
    <div className="flex h-full min-h-0 flex-col gap-2 overflow-y-auto pr-0.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h1 className="text-[13px] font-semibold tracking-[0.18em] text-paper">TACTICS</h1>
          <p className="mt-0.5 text-[10px] text-faint">
            {tactics.formation} · {tactics.mentality} · {tactics.passing} passing ·{" "}
            {tactics.pressing} pressing
          </p>
        </div>
        <div className="flex items-center gap-2">
          <span className="hidden text-[9px] tracking-[0.1em] text-faint lg:inline">
            CLICK TWO SLOTS TO SWAP · DRAG A BENCH PLAYER ONTO THE PITCH
          </span>
          <button
            type="button"
            onClick={onAutoPick}
            disabled={saving}
            className="h-7 border border-line bg-ink-850 px-2.5 text-[10px] tracking-[0.08em] text-muted hover:border-mint/40 hover:text-mint disabled:opacity-50"
          >
            AUTO PICK XI
          </button>
        </div>
      </div>

      <div className="grid gap-2 xl:grid-cols-[minmax(0,1fr)_320px]">
        <Panel
          title="STARTING XI"
          right={
            <span className="text-[9px] tracking-[0.1em] text-faint">
              {selectedSlotPlayer
                ? `${selectedSlotPlayer.name.toUpperCase()} SELECTED`
                : selectedPlayer
                  ? `${selectedPlayer.name.toUpperCase()} READY`
                  : "SELECT A SLOT"}
            </span>
          }
          bodyClassName="p-2"
        >
          <div className="relative mx-auto aspect-[5/6] w-full max-w-[620px] overflow-hidden border border-line bg-[#08130c]">
            <div className="absolute inset-0 bg-[radial-gradient(circle_at_50%_45%,rgba(120,242,173,0.06),transparent_55%)]" />
            <div className="absolute inset-x-2 inset-y-2 border border-mint/15" />
            <div className="absolute left-1/2 top-1/2 h-24 w-24 -translate-x-1/2 -translate-y-1/2 rounded-full border border-mint/15" />
            <div className="absolute left-1/2 top-1/2 h-px w-full -translate-y-1/2 bg-mint/10" />
            <div className="absolute left-1/2 top-0 h-[18%] w-[36%] -translate-x-1/2 border-x border-b border-mint/15" />
            <div className="absolute bottom-0 left-1/2 h-[18%] w-[50%] -translate-x-1/2 border-x border-t border-mint/15" />
            <div className="absolute bottom-0 left-1/2 h-[8%] w-[26%] -translate-x-1/2 border-x border-t border-mint/20" />
            <div className="absolute left-1/2 top-[7%] -translate-x-1/2 text-[9px] tracking-[0.3em] text-mint/25">
              ATTACK
            </div>
            <div className="absolute bottom-[7%] left-1/2 -translate-x-1/2 text-[9px] tracking-[0.3em] text-mint/25">
              DEFEND
            </div>

            {tactics.slots.map((slot) => {
              const position = positions.get(slot.index) ?? { x: 50, y: 50 };
              const player = slot.playerId ? playerMap.get(slot.playerId) : null;
              const isSelected = selectedSlot === slot.index;
              return (
                <button
                  key={slot.index}
                  type="button"
                  draggable
                  onDragStart={(event) => {
                    setDragSource({ kind: "slot", index: slot.index });
                    event.dataTransfer.effectAllowed = "move";
                  }}
                  onDragEnd={() => setDragSource(null)}
                  onDragOver={(event) => event.preventDefault()}
                  onDrop={(event) => {
                    event.preventDefault();
                    dropOnSlot(slot.index);
                  }}
                  onClick={() => onSlotClick(slot.index)}
                  className={cn(
                    "absolute z-10 flex w-[92px] -translate-x-1/2 -translate-y-1/2 flex-col items-center gap-0.5 border px-1 py-1 text-center transition-colors",
                    isSelected
                      ? "border-mint bg-mint/15 shadow-[0_0_0_1px_rgba(120,242,173,0.35)]"
                      : "border-line bg-ink-900/95 hover:border-mint/50",
                    selectedBench !== null && "cursor-copy",
                  )}
                  style={{ left: `${position.x}%`, top: `${position.y}%` }}
                  title={player ? `${player.name} — ${player.positionLabel}` : slot.positionLabel}
                >
                  <span className="flex items-center gap-1">
                    <PositionBadge code={slot.position} className="h-[15px] min-w-[24px] text-[8px]" />
                    {player ? (
                      <span className="max-w-[58px] truncate text-[10px] font-medium text-paper">
                        {player.name.split(" ").slice(-1)[0]}
                      </span>
                    ) : (
                      <span className="text-[9px] text-faint">EMPTY</span>
                    )}
                  </span>
                  {player ? (
                    <span className="flex w-full items-center justify-center gap-1">
                      <span className="h-[3px] flex-1 overflow-hidden bg-ink-700">
                        <span
                          className={cn(
                            "block h-full",
                            player.fitness >= 70
                              ? "bg-mint"
                              : player.fitness >= 45
                                ? "bg-gold"
                                : "bg-danger",
                          )}
                          style={{ width: `${player.fitness}%` }}
                        />
                      </span>
                      <span className="text-[8px] tabnum text-faint">{player.fitness}</span>
                    </span>
                  ) : null}
                </button>
              );
            })}
          </div>
          <div className="mt-2 flex flex-wrap items-center justify-between gap-2 text-[9px] tracking-[0.08em] text-faint">
            <span>
              {selectedSlotPlayer
                ? `${selectedSlotPlayer.name} · ${selectedSlotPlayer.position} · ${selectedSlotPlayer.fitness}% condition`
                : "DRAG OR CLICK A SLOT TO REARRANGE"}
            </span>
            <span className="text-mint/70">{saving ? "SAVING TACTICS…" : "CHANGES APPLIED IMMEDIATELY"}</span>
          </div>
        </Panel>

        <div className="flex flex-col gap-2">
          <Panel title="INSTRUCTIONS" bodyClassName="p-2">
            <InstructionGroup
              label="FORMATION"
              options={[
                ["4-4-2", "4-4-2"],
                ["4-3-3", "4-3-3"],
                ["3-5-2", "3-5-2"],
                ["4-2-3-1", "4-2-3-1"],
              ]}
              value={tactics.formation}
              disabled={saving}
              onChange={(value) => startChange({ formation: value, lineup: null })}
            />
            <InstructionGroup
              label="MENTALITY"
              options={[
                ["defensive", "Defensive"],
                ["balanced", "Balanced"],
                ["attacking", "Attacking"],
                ["overload", "Overload"],
              ]}
              value={tactics.mentality}
              disabled={saving}
              onChange={(value) => startChange({ mentality: value })}
            />
            <InstructionGroup
              label="PASSING"
              options={[
                ["short", "Short"],
                ["mixed", "Mixed"],
                ["direct", "Direct"],
              ]}
              value={tactics.passing}
              disabled={saving}
              onChange={(value) => startChange({ passing: value })}
            />
            <InstructionGroup
              label="PRESSING"
              options={[
                ["low", "Low"],
                ["normal", "Normal"],
                ["high", "High"],
              ]}
              value={tactics.pressing}
              disabled={saving}
              onChange={(value) => startChange({ pressing: value })}
            />
            <div className="mt-2 border-t border-line-soft pt-2 text-[10px] leading-relaxed text-faint">
              <p>
                {tactics.mentality === "defensive"
                  ? "Sit deeper, protect the lead, and hit the space behind."
                  : tactics.mentality === "overload"
                    ? "Commit bodies forward. Chances arrive faster, but so do counter-attacks."
                    : tactics.mentality === "attacking"
                      ? "Push the line up and turn possession into shots."
                      : "Keep the shape and take the openings that appear."}
              </p>
              <p className="mt-1">
                {tactics.pressing === "high"
                  ? "High pressing wins the ball earlier and drains stamina."
                  : tactics.pressing === "low"
                    ? "Low pressing keeps legs fresh and narrows the space in behind."
                    : "Normal pressing balances recovery and pressure."}
              </p>
            </div>
          </Panel>

          <Panel
            title={`BENCH · ${benchPlayers.length}`}
            right={
              selectedSlot !== null ? (
                <span className="text-[9px] tracking-[0.1em] text-mint">PICK FOR SLOT</span>
              ) : (
                <span className="text-[9px] tracking-[0.1em] text-faint">DRAG ONTO PITCH</span>
              )
            }
            bodyClassName="max-h-[420px] overflow-y-auto"
          >
            <ul className="divide-y divide-line-soft/60">
              {benchPlayers.map((player) => (
                <li key={player.id}>
                  <button
                    type="button"
                    draggable={!player.injured}
                    onDragStart={(event) => {
                      if (player.injured) return;
                      setDragSource({ kind: "bench", playerId: player.id });
                      event.dataTransfer.effectAllowed = "move";
                    }}
                    onDragEnd={() => setDragSource(null)}
                    onClick={() => onBenchClick(player.id)}
                    onDoubleClick={() => onNavigate({ kind: "player", playerId: player.id })}
                    className={cn(
                      "flex w-full items-center gap-2 px-2 py-1.5 text-left hover:bg-mint/[0.045]",
                      selectedBench === player.id && "bg-mint/10",
                      player.injured && "opacity-45",
                    )}
                    title={`${player.name} — double-click for profile`}
                  >
                    <PositionBadge code={player.position} group={player.positionGroup} />
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-[11px] text-paper">{player.name}</span>
                      <span className="block text-[9px] text-faint">
                        {player.positionLabel} · {formatMoney(player.value)}
                      </span>
                    </span>
                    <span className="flex flex-col items-end gap-0.5">
                      <span className="text-[10px] tabnum text-muted">{player.averageRating && player.averageRating > 0 ? player.averageRating.toFixed(1) : "—"}</span>
                      <MoraleMeter value={player.morale} />
                    </span>
                  </button>
                </li>
              ))}
              {benchPlayers.length === 0 ? (
                <li className="px-2 py-4 text-center text-[10px] text-faint">NO SUBSTITUTES</li>
              ) : null}
            </ul>
          </Panel>

          <Panel title="TACTICAL SUMMARY" bodyClassName="grid grid-cols-3">
            <Summary label="DEF" value={tactics.slots.filter((slot) => slot.line === "def").length} />
            <Summary label="MID" value={tactics.slots.filter((slot) => slot.line === "mid").length} />
            <Summary label="ATT" value={tactics.slots.filter((slot) => slot.line === "att").length} />
          </Panel>
        </div>
      </div>
    </div>
  );
}

function InstructionGroup({
  label,
  options,
  value,
  disabled,
  onChange,
}: {
  label: string;
  options: Array<[string, string]>;
  value: string;
  disabled: boolean;
  onChange: (value: string) => void;
}) {
  return (
    <div className="mb-2 last:mb-0">
      <p className="mb-1 text-[9px] tracking-[0.16em] text-faint">{label}</p>
      <div className="flex flex-wrap gap-1">
        {options.map(([key, text]) => (
          <button
            key={key}
            type="button"
            disabled={disabled}
            onClick={() => onChange(key)}
            className={cn(
              "h-[25px] border px-2 text-[10px]",
              value === key ? "segmented-active" : "segmented",
              disabled && "opacity-50",
            )}
          >
            {text}
          </button>
        ))}
      </div>
    </div>
  );
}

function Summary({ label, value }: { label: string; value: number }) {
  return (
    <div className="border-r border-line-soft px-2 py-1.5 text-center last:border-r-0">
      <p className="text-[9px] tracking-[0.12em] text-faint">{label}</p>
      <p className="mt-0.5 text-sm font-semibold tabnum text-paper">{value}</p>
    </div>
  );
}
