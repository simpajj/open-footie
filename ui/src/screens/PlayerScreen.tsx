import { useEffect, useMemo, useState } from "react";

import { commands } from "../bindings";
import type {
  ForceTransferRequest_Deserialize,
  PlayerEditorRequest_Deserialize,
} from "../bindings";
import {
  AttributeValue,
  ConditionBar,
  Crest,
  EntityLink,
  ErrorBlock,
  Kbd,
  LoadingBlock,
  Metric,
  MoraleMeter,
  Panel,
  PencilButton,
  PositionBadge,
  type Navigate,
} from "../components/ui";
import {
  attributeClass,
  cn,
  formatDate,
  formatMoney,
  moraleLabel,
  ratingClass,
} from "../lib/format";
import type { Attributes, PlayerProfile, WorldOptions } from "../lib/models";

const TECHNICAL: Array<[keyof Attributes, string]> = [
  ["finishing", "Finishing"],
  ["passing", "Passing"],
  ["dribbling", "Dribbling"],
  ["tackling", "Tackling"],
  ["marking", "Marking"],
  ["crossing", "Crossing"],
  ["goalkeeping", "Goalkeeping"],
];

const MENTAL: Array<[keyof Attributes, string]> = [
  ["decisions", "Decisions"],
  ["vision", "Vision"],
  ["composure", "Composure"],
  ["workRate", "Work rate"],
  ["leadership", "Leadership"],
];

const PHYSICAL: Array<[keyof Attributes, string]> = [
  ["pace", "Pace"],
  ["stamina", "Stamina"],
  ["strength", "Strength"],
];

const POSITIONS: Array<[string, string]> = [
  ["GK", "Goalkeeper"],
  ["DC", "Centre-back"],
  ["DL", "Left-back"],
  ["DR", "Right-back"],
  ["DM", "Defensive midfielder"],
  ["MC", "Central midfielder"],
  ["AM", "Attacking midfielder"],
  ["AML", "Left winger"],
  ["AMR", "Right winger"],
  ["ST", "Striker"],
];

const ARCHETYPES: Array<[string, string]> = [
  ["wonderkid", "Wonderkid"],
  ["cult_hero", "Cult hero"],
  ["poacher", "Poacher"],
  ["free_agent_bargain", "Free agent bargain"],
  ["academy_graduate", "Academy graduate"],
  ["star", "Star"],
  ["squad_player", "Squad player"],
];

type EditorState = {
  name: string;
  age: number;
  nationId: number;
  position: string;
  squadNumber: string;
  wage: number;
  contractExpiresIso: string;
  archetype: string;
  attributes: Attributes;
  currentAbility: number;
  potential: number;
  consistency: number;
  injuryProneness: number;
  morale: number;
  form: number;
  fitness: number;
};

function editorState(profile: PlayerProfile): EditorState {
  return {
    name: profile.player.name,
    age: profile.player.age,
    nationId: profile.player.nationId,
    position: profile.player.position,
    squadNumber: profile.player.squadNumber === null ? "" : String(profile.player.squadNumber),
    wage: profile.player.wage,
    contractExpiresIso: profile.player.contractExpires,
    archetype: profile.archetype,
    attributes: { ...profile.player.attributes },
    currentAbility: profile.player.currentAbility,
    potential: profile.player.potential,
    consistency: profile.consistency,
    injuryProneness: profile.injuryProneness,
    morale: profile.player.morale,
    form: profile.player.form,
    fitness: profile.player.fitness,
  };
}

function NumberField({
  label,
  value,
  min,
  max,
  onChange,
  onCommit,
  width = "w-16",
}: {
  label: string;
  value: number | string;
  min: number;
  max?: number;
  onChange: (value: string) => void;
  onCommit?: () => void;
  width?: string;
}) {
  return (
    <label className="flex items-center justify-between gap-2 text-[9px] tracking-[0.04em] text-faint">
      <span className="truncate">{label}</span>
      <input
        type="number"
        min={min}
        max={max}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && onCommit) {
            event.preventDefault();
            onCommit();
          }
        }}
        className={`${width} border border-line bg-ink-950 px-1 py-0.5 text-right tabnum text-[10px] text-paper outline-none focus:border-gold/50`}
      />
    </label>
  );
}

function AttributePanel({
  title,
  fields,
  values,
  low,
  high,
  exact,
}: {
  title: string;
  fields: Array<[keyof Attributes, string]>;
  values: Attributes;
  low: Attributes;
  high: Attributes;
  exact: boolean;
}) {
  return (
    <Panel title={title} bodyClassName="py-1">
      <div className="divide-y divide-line-soft/70">
        {fields.map(([key, label]) => (
          <div key={key} className="flex h-[25px] items-center justify-between gap-3 px-2.5">
            <span className="text-[10px] text-muted">{label}</span>
            {exact ? (
              <AttributeValue value={values[key]} bar />
            ) : (
              <span className="tabnum text-[10px] text-faint">
                {low[key]}–{high[key]}
              </span>
            )}
          </div>
        ))}
      </div>
    </Panel>
  );
}

export function PlayerScreen({
  playerId,
  editorEnabled,
  shortlist,
  onToggleShortlist,
  onNavigate,
  onPlayerUpdated,
}: {
  playerId: number;
  editorEnabled: boolean;
  shortlist: Set<number>;
  onToggleShortlist: (playerId: number) => void;
  onNavigate: Navigate;
  onPlayerUpdated: () => void;
}) {
  const [profile, setProfile] = useState<PlayerProfile | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [editor, setEditor] = useState<EditorState | null>(null);
  const [editorOpen, setEditorOpen] = useState(false);
  const [forceOpen, setForceOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [quickBusy, setQuickBusy] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [worldOptions, setWorldOptions] = useState<WorldOptions | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setProfile(null);
    setEditor(null);
    void commands
      .getPlayer(playerId)
      .then((next) => {
        if (cancelled) return;
        setProfile(next);
        setEditor(editorState(next));
      })
      .catch((cause: unknown) => {
        if (cancelled) return;
        setError(cause instanceof Error ? cause.message : String(cause));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [playerId]);

  useEffect(() => {
    if (!editorEnabled) return;
    let cancelled = false;
    void commands
      .getWorldOptions()
      .then((next) => {
        if (!cancelled) setWorldOptions(next);
      })
      .catch((cause: unknown) => {
        if (!cancelled) setSaveError(cause instanceof Error ? cause.message : String(cause));
      });
    return () => {
      cancelled = true;
    };
  }, [editorEnabled]);

  const isShortlisted = shortlist.has(playerId);

  if (loading) {
    return (
      <Panel title="PLAYER PROFILE" className="h-full">
        <LoadingBlock label="LOADING PLAYER" />
      </Panel>
    );
  }

  if (error || !profile) {
    return (
      <Panel title="PLAYER PROFILE" className="h-full">
        <div className="p-3">
          <ErrorBlock message={error ?? "Player not found."} />
        </div>
      </Panel>
    );
  }

  const player = profile.player;
  const attributes = player.attributes;
  const attributesLow = player.attributesLow;
  const attributesHigh = player.attributesHigh;

  const saveEditor = async () => {
    if (!editor) return;
    setSaving(true);
    setSaveError(null);
    try {
      const request: PlayerEditorRequest_Deserialize = {
        playerId,
        name: editor.name,
        age: editor.age,
        nationId: editor.nationId,
        position: editor.position,
        squadNumber: editor.squadNumber.trim() === "" ? null : Number(editor.squadNumber),
        wage: editor.wage,
        contractExpiresIso: editor.contractExpiresIso,
        morale: editor.morale,
        form: editor.form,
        fitness: editor.fitness,
        attributes: editor.attributes,
        currentAbility: editor.currentAbility,
        potential: editor.potential,
        consistency: editor.consistency,
        injuryProneness: editor.injuryProneness,
        archetype: editor.archetype,
      };
      const next = await commands.updatePlayer(request);
      setProfile(next);
      setEditor(editorState(next));
      onPlayerUpdated();
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  const quickAction = async (
    name: string,
    action: () => Promise<PlayerProfile>,
  ) => {
    setQuickBusy(name);
    setSaveError(null);
    try {
      const next = await action();
      setProfile(next);
      setEditor(editorState(next));
      onPlayerUpdated();
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setQuickBusy(null);
    }
  };

  return (
    <div className="flex h-full min-h-0 flex-col gap-2 overflow-y-auto pr-0.5">
      <div className="flex flex-wrap items-start justify-between gap-3 border border-line bg-ink-900 px-3 py-2.5">
        <div className="flex min-w-0 items-center gap-3">
          <div className="flex h-12 w-12 shrink-0 items-center justify-center border border-line bg-ink-850">
            <PositionBadge code={player.position} group={player.positionGroup} className="h-6 min-w-9 text-[11px]" />
          </div>
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <h1 className="truncate text-lg font-semibold tracking-[0.02em] text-paper">
                {player.name}
              </h1>
              {player.injured ? (
                <span className="inline-flex h-[18px] items-center border border-danger/45 bg-danger/10 px-1.5 text-[9px] font-semibold tracking-[0.08em] text-danger">
                  INJURED
                </span>
              ) : null}
              {!player.injured && player.fitness < 60 ? (
                <span className="inline-flex h-[18px] items-center border border-warn/45 bg-warn/10 px-1.5 text-[9px] font-semibold tracking-[0.08em] text-warn">
                  TIRED
                </span>
              ) : null}
              <span
                className={cn(
                  "inline-flex h-[18px] items-center border px-1.5 text-[9px] font-semibold tracking-[0.08em]",
                  player.scouted
                    ? "border-mint/35 bg-mint/10 text-mint"
                    : player.scoutStatus === "scouting"
                      ? "border-info/35 bg-info/10 text-info"
                      : "border-warn/40 bg-warn/10 text-warn",
                )}
              >
                {player.scouted
                  ? "FULLY SCOUTED"
                  : player.scoutStatus === "scouting"
                    ? `SCOUTING · ${player.scoutingDaysRemaining ?? 0}D`
                    : "ATTRIBUTE RANGES"}
              </span>
            </div>
            <p className="mt-0.5 text-[10px] text-faint">
              {player.positionLabel} · {player.age} years · {player.nation}
              {player.clubId ? (
                <>
                  {" · "}
                  <EntityLink
                    kind="club"
                    id={player.clubId}
                    label={player.clubName}
                    onNavigate={onNavigate}
                  />
                </>
              ) : (
                " · Free agent"
              )}
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {editorEnabled ? (
            <>
              <span className="inline-flex h-7 items-center border border-gold/40 bg-gold/10 px-2 text-[9px] font-semibold tracking-[0.12em] text-gold">
                EDITOR · CA {player.currentAbility} / PA {player.potential}
              </span>
              <PencilButton
                label={editorOpen ? "Close editor" : "Edit player"}
                active={editorOpen}
                onClick={() => setEditorOpen((value) => !value)}
              />
            </>
          ) : null}
          <button
            type="button"
            onClick={() => onToggleShortlist(player.id)}
            className={cn(
              "h-7 border px-2.5 text-[10px] font-semibold tracking-[0.08em]",
              isShortlisted
                ? "border-gold/50 bg-gold/15 text-gold hover:bg-gold/20"
                : "border-line bg-ink-850 text-muted hover:border-gold/40 hover:text-gold",
            )}
          >
            {isShortlisted ? "★ ON SHORTLIST" : "☆ ADD TO SHORTLIST"}
          </button>
          <button
            type="button"
            onClick={() => onNavigate({ kind: "squad" })}
            className="h-7 border border-line bg-ink-850 px-2.5 text-[10px] tracking-[0.08em] text-muted hover:border-mint/40 hover:text-mint"
          >
            SQUAD <Kbd>ALT+←</Kbd>
          </button>
        </div>
      </div>

      {profile.injury ? (
        <div className="flex flex-wrap items-center justify-between gap-2 border border-danger/40 bg-danger/5 px-3 py-1.5 text-[11px] text-danger">
          <span>
            {profile.injury.label.toUpperCase()} · out for {profile.injury.daysRemaining} days
          </span>
          <span className="text-[9px] tracking-[0.12em] text-danger/70">
            CONDITION SUPPRESSED TO 55
          </span>
        </div>
      ) : null}

      <div className="grid shrink-0 grid-cols-2 border border-line bg-ink-900 md:grid-cols-4 xl:grid-cols-8">
        <Metric label="VALUE" value={formatMoney(player.value)} tone="text-gold" />
        <Metric label="WAGE" value={`${formatMoney(player.wage)}/w`} />
        <Metric label="CONTRACT" value={formatDate(player.contractExpires)} />
        <Metric label="SQUAD NO" value={player.squadNumber ?? "—"} />
        <Metric label="CONDITION" value={`${player.fitness}%`} tone="text-mint" />
        <Metric label="MORALE" value={moraleLabel(player.morale)} />
        <Metric label="FORM" value={`${player.form}/20`} />
        <Metric
          label="AVG RATING"
          value={player.averageRating && player.averageRating > 0 ? player.averageRating.toFixed(2) : "—"}
          tone={ratingClass(player.averageRating ?? 0)}
        />
      </div>

      <div className="grid gap-2 xl:grid-cols-[minmax(0,0.9fr)_minmax(0,2fr)]">
        <div className="flex flex-col gap-2">
          <Panel title="SEASON STATS" bodyClassName="grid grid-cols-3">
            <Metric label="APPS" value={player.apps} className="border-b border-r border-line-soft" />
            <Metric label="STARTS" value={player.starts} className="border-b border-r border-line-soft" />
            <Metric label="MINUTES" value={player.minutes} className="border-b border-line-soft" />
            <Metric label="GOALS" value={player.goals} tone="text-mint" className="border-r border-line-soft" />
            <Metric label="ASSISTS" value={player.assists} className="border-r border-line-soft" />
            <Metric
              label="AVG RATING"
              value={player.averageRating && player.averageRating > 0 ? player.averageRating.toFixed(2) : "—"}
              tone={ratingClass(player.averageRating ?? 0)}
            />
          </Panel>

          <Panel title="CONTRACT & STATUS" bodyClassName="py-1 text-[11px]">
            <div className="flex h-7 items-center justify-between border-b border-line-soft px-2.5">
              <span className="text-faint">Club</span>
              {profile.club ? (
                <EntityLink
                  kind="club"
                  id={profile.club.id}
                  label={profile.club.name}
                  onNavigate={onNavigate}
                  className="text-paper"
                />
              ) : (
                <span className="text-muted">Free agent</span>
              )}
            </div>
            <div className="flex h-7 items-center justify-between border-b border-line-soft px-2.5">
              <span className="text-faint">League</span>
              <span className="text-muted">{profile.club?.leagueName ?? "—"}</span>
            </div>
            <div className="flex h-7 items-center justify-between border-b border-line-soft px-2.5">
              <span className="text-faint">Club position</span>
              <span className="text-muted">
                {profile.club?.position ? `${profile.club.position}` : "—"}
              </span>
            </div>
            <div className="flex h-7 items-center justify-between border-b border-line-soft px-2.5">
              <span className="text-faint">Weekly wage</span>
              <span className="tabnum text-paper">{formatMoney(profile.contract.wage)}</span>
            </div>
            <div className="flex h-7 items-center justify-between border-b border-line-soft px-2.5">
              <span className="text-faint">Contract expires</span>
              <span className="tabnum text-paper">{formatDate(profile.contract.expires)}</span>
            </div>
            <div className="flex h-7 items-center justify-between border-b border-line-soft px-2.5">
              <span className="text-faint">Condition</span>
              <ConditionBar value={player.fitness} />
            </div>
            <div className="flex h-7 items-center justify-between border-b border-line-soft px-2.5">
              <span className="text-faint">Morale</span>
              <MoraleMeter value={player.morale} showLabel />
            </div>
            <div className="flex h-7 items-center justify-between px-2.5">
              <span className="text-faint">Archetype</span>
              <span className="text-muted">{profile.archetype.replaceAll("_", " ")}</span>
            </div>
          </Panel>

          <Panel title="SCOUT NOTES" bodyClassName="p-2.5">
            <p className="text-[11px] leading-relaxed text-muted">
              {player.positionGroup === "GK"
                ? "Goalkeeping and decisions carry the most weight for this role."
                : player.positionGroup === "DEF"
                  ? "Tackling, marking, and strength define the defensive ceiling."
                  : player.positionGroup === "MID"
                    ? "Passing, vision, and stamina decide how the midfield ticks."
                    : "Finishing, dribbling, and pace turn territory into goals."}
            </p>
            <div className="mt-2 flex flex-wrap items-center gap-2 text-[10px] text-faint">
              <span>POTENTIAL</span>
              <span className={cn("tabnum", attributeClass(Math.round(player.potential / 10)))}>
                {editorEnabled
                  ? player.potential
                  : player.scouted
                    ? player.potential
                    : `${player.abilityLow}–${player.abilityHigh} estimated`}
              </span>
              <span className="ml-auto">
                CONSISTENCY {editorEnabled ? profile.consistency : "—"} · INJURY PRONE{" "}
                {editorEnabled ? profile.injuryProneness : "—"}
              </span>
            </div>
          </Panel>
        </div>

        <div className="grid gap-2 md:grid-cols-3">
          <AttributePanel
            title="TECHNICAL"
            fields={TECHNICAL}
            values={attributes}
            low={attributesLow}
            high={attributesHigh}
            exact={player.scouted}
          />
          <AttributePanel
            title="MENTAL"
            fields={MENTAL}
            values={attributes}
            low={attributesLow}
            high={attributesHigh}
            exact={player.scouted}
          />
          <AttributePanel
            title="PHYSICAL"
            fields={PHYSICAL}
            values={attributes}
            low={attributesLow}
            high={attributesHigh}
            exact={player.scouted}
          />
          <Panel title="ATTRIBUTE KEY" className="md:col-span-3" bodyClassName="flex flex-wrap items-center gap-4 px-2.5 py-2 text-[9px]">
            <span className="flex items-center gap-1.5">
              <span className="h-2 w-2 bg-[#3d5145]" /> <span className="text-faint">1–9</span>
              <span className="text-muted">Limited</span>
            </span>
            <span className="flex items-center gap-1.5">
              <span className="h-2 w-2 bg-[#9fb6a6]" /> <span className="text-paper">10–14</span>
              <span className="text-muted">Solid</span>
            </span>
            <span className="flex items-center gap-1.5">
              <span className="h-2 w-2 bg-gold" /> <span className="text-gold">15–17</span>
              <span className="text-muted">Excellent</span>
            </span>
            <span className="flex items-center gap-1.5">
              <span className="h-2 w-2 bg-mint" /> <span className="text-mint">18–20</span>
              <span className="text-muted">Elite</span>
            </span>
          </Panel>
        </div>
      </div>

      {editorEnabled && editor && editorOpen ? (
        <Panel
          title="IN-GAME EDITOR · PLAYER"
          right={
            <span className="text-[9px] tracking-[0.12em] text-gold">
              TRANSACTIONAL SQLITE WRITE
            </span>
          }
          bodyClassName="flex flex-col gap-2 p-2.5"
        >
          {saveError ? <ErrorBlock message={saveError} /> : null}

          <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint">
              NAME
              <input
                value={editor.name}
                onChange={(event) =>
                  setEditor((current) =>
                    current ? { ...current, name: event.target.value } : current,
                  )
                }
                className="h-7 border border-line bg-ink-950 px-2 text-[11px] tracking-normal text-paper outline-none focus:border-gold/50"
              />
            </label>
            <NumberField
              label="AGE"
              value={editor.age}
              min={14}
              max={50}
              width="w-20"
              onChange={(value) =>
                setEditor((current) =>
                  current ? { ...current, age: Number(value) } : current,
                )
              }
            />
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint">
              NATION
              <select
                value={editor.nationId}
                onChange={(event) =>
                  setEditor((current) =>
                    current ? { ...current, nationId: Number(event.target.value) } : current,
                  )
                }
                className="h-7 border border-line bg-ink-950 px-1 text-[10px] text-paper outline-none focus:border-gold/50"
              >
                {(worldOptions?.nations ?? []).map((nation) => (
                  <option key={nation.id} value={nation.id}>
                    {nation.name} ({nation.code})
                  </option>
                ))}
                {!worldOptions?.nations.some((nation) => nation.id === editor.nationId) ? (
                  <option value={editor.nationId}>{player.nation}</option>
                ) : null}
              </select>
            </label>
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint">
              POSITION
              <select
                value={editor.position}
                onChange={(event) =>
                  setEditor((current) =>
                    current ? { ...current, position: event.target.value } : current,
                  )
                }
                className="h-7 border border-line bg-ink-950 px-1 text-[10px] text-paper outline-none focus:border-gold/50"
              >
                {POSITIONS.map(([code, label]) => (
                  <option key={code} value={code}>
                    {code} · {label}
                  </option>
                ))}
              </select>
            </label>
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint">
              SQUAD NO
              <input
                value={editor.squadNumber}
                onChange={(event) =>
                  setEditor((current) =>
                    current ? { ...current, squadNumber: event.target.value } : current,
                  )
                }
                placeholder="auto"
                className="h-7 border border-line bg-ink-950 px-2 text-right tabnum text-[11px] text-paper outline-none focus:border-gold/50"
              />
            </label>
            <NumberField
              label="WAGE / WEEK"
              value={editor.wage}
              min={1}
              width="w-24"
              onChange={(value) =>
                setEditor((current) =>
                  current ? { ...current, wage: Number(value) } : current,
                )
              }
            />
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint">
              CONTRACT EXPIRES
              <input
                type="date"
                value={editor.contractExpiresIso}
                onChange={(event) =>
                  setEditor((current) =>
                    current
                      ? { ...current, contractExpiresIso: event.target.value }
                      : current,
                  )
                }
                className="h-7 border border-line bg-ink-950 px-1 text-[10px] tabnum text-paper outline-none focus:border-gold/50"
              />
            </label>
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint">
              ARCHETYPE
              <select
                value={editor.archetype}
                onChange={(event) =>
                  setEditor((current) =>
                    current ? { ...current, archetype: event.target.value } : current,
                  )
                }
                className="h-7 border border-line bg-ink-950 px-1 text-[10px] text-paper outline-none focus:border-gold/50"
              >
                {ARCHETYPES.map(([code, label]) => (
                  <option key={code} value={code}>
                    {label}
                  </option>
                ))}
              </select>
            </label>
          </div>

          <div className="flex flex-wrap items-center gap-2 border-y border-line-soft py-2">
            <button
              type="button"
              onClick={() => void quickAction("heal", () => commands.healPlayerInjury(playerId))}
              disabled={quickBusy !== null}
              className="h-7 border border-mint/40 bg-mint/10 px-2.5 text-[9px] font-semibold tracking-[0.08em] text-mint hover:bg-mint/20 disabled:opacity-50"
            >
              {quickBusy === "heal" ? "HEALING…" : "HEAL INJURY"}
            </button>
            <button
              type="button"
              onClick={() =>
                void quickAction("fitness", () => commands.restorePlayerFitness(playerId))
              }
              disabled={quickBusy !== null}
              className="h-7 border border-mint/40 bg-mint/10 px-2.5 text-[9px] font-semibold tracking-[0.08em] text-mint hover:bg-mint/20 disabled:opacity-50"
            >
              {quickBusy === "fitness" ? "RESTORING…" : "100% FITNESS"}
            </button>
            <button
              type="button"
              onClick={() =>
                void quickAction("morale", () =>
                  commands.setPlayerMorale({ playerId, morale: 20 }),
                )
              }
              disabled={quickBusy !== null}
              className="h-7 border border-gold/40 bg-gold/10 px-2.5 text-[9px] font-semibold tracking-[0.08em] text-gold hover:bg-gold/20 disabled:opacity-50"
            >
              {quickBusy === "morale" ? "MAXING…" : "MAX MORALE"}
            </button>
            <button
              type="button"
              onClick={() => setForceOpen(true)}
              disabled={quickBusy !== null}
              className="h-7 border border-danger/40 bg-danger/10 px-2.5 text-[9px] font-semibold tracking-[0.08em] text-danger hover:bg-danger/20 disabled:opacity-50"
            >
              FORCE TRANSFER
            </button>
            <span className="ml-auto text-[9px] text-faint">
              Presets write immediately. The form below applies all fields together.
            </span>
          </div>

          <div className="grid gap-2 md:grid-cols-3">
            {[
              ["TECHNICAL", TECHNICAL],
              ["MENTAL", MENTAL],
              ["PHYSICAL", PHYSICAL],
            ].map(([title, fields]) => (
              <div key={title as string} className="border border-line bg-ink-950 px-2 py-1.5">
                <p className="mb-1 text-[9px] font-semibold tracking-[0.14em] text-muted">
                  {title as string}
                </p>
                <div className="space-y-1">
                  {(fields as Array<[keyof Attributes, string]>).map(([key, label]) => (
                    <NumberField
                      key={key}
                      label={label}
                      value={editor.attributes[key]}
                      min={1}
                      max={20}
                      width="w-10"
                      onChange={(value) =>
                        setEditor((current) =>
                          current
                            ? {
                                ...current,
                                attributes: {
                                  ...current.attributes,
                                  [key]: Number(value),
                                },
                              }
                            : current,
                        )
                      }
                      onCommit={() => void saveEditor()}
                    />
                  ))}
                </div>
              </div>
            ))}
          </div>

          <div className="border border-gold/30 bg-gold/[0.035] px-2 py-1.5">
            <p className="mb-1.5 text-[9px] font-semibold tracking-[0.14em] text-gold">
              HIDDEN / POTENTIAL
            </p>
            <div className="grid gap-x-4 gap-y-1 sm:grid-cols-2 lg:grid-cols-4">
              <NumberField
                label="CURRENT ABILITY"
                value={editor.currentAbility}
                min={1}
                max={200}
                onChange={(value) =>
                  setEditor((current) =>
                    current ? { ...current, currentAbility: Number(value) } : current,
                  )
                }
                onCommit={() => void saveEditor()}
              />
              <NumberField
                label="POTENTIAL"
                value={editor.potential}
                min={1}
                max={200}
                onChange={(value) =>
                  setEditor((current) =>
                    current ? { ...current, potential: Number(value) } : current,
                  )
                }
                onCommit={() => void saveEditor()}
              />
              <NumberField
                label="CONSISTENCY"
                value={editor.consistency}
                min={1}
                max={20}
                onChange={(value) =>
                  setEditor((current) =>
                    current ? { ...current, consistency: Number(value) } : current,
                  )
                }
                onCommit={() => void saveEditor()}
              />
              <NumberField
                label="INJURY PRONENESS"
                value={editor.injuryProneness}
                min={1}
                max={20}
                onChange={(value) =>
                  setEditor((current) =>
                    current ? { ...current, injuryProneness: Number(value) } : current,
                  )
                }
                onCommit={() => void saveEditor()}
              />
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2">
            <p className="text-[9px] leading-relaxed text-faint">
              Market value is derived from ability, age, and club reputation; edit CA/PA and
              attributes to move it. Press Enter in a numeric field to apply.
            </p>
            <button
              type="button"
              onClick={() => void saveEditor()}
              disabled={saving}
              className="h-7 border border-gold/50 bg-gold/15 px-3 text-[10px] font-semibold tracking-[0.1em] text-gold hover:bg-gold/25 disabled:opacity-50"
            >
              {saving ? "SAVING…" : "APPLY CHANGES"}
            </button>
          </div>
        </Panel>
      ) : null}

      {editorEnabled && editorOpen ? (
        <div className="flex items-center gap-2 pb-1 text-[9px] tracking-[0.12em] text-faint">
          <Crest primary="#f2c75c" secondary="#0c120e" size={14} />
          EDITOR ACTIVE — HIDDEN NUMBERS VISIBLE. EVERY SAVE IS TRANSACTIONAL.
        </div>
      ) : null}

      {forceOpen && profile && editorEnabled ? (
        <ForceTransferModal
          player={profile.player}
          options={worldOptions}
          onClose={() => setForceOpen(false)}
          onDone={(next) => {
            setProfile(next);
            setEditor(editorState(next));
            setForceOpen(false);
            onPlayerUpdated();
          }}
        />
      ) : null}
      {editorEnabled ? (
        <div className="flex items-center gap-2 pb-1 text-[9px] tracking-[0.12em] text-faint">
          <Crest primary="#f2c75c" secondary="#0c120e" size={14} />
          EDITOR ACTIVE — HIDDEN NUMBERS VISIBLE. TOGGLE IT OFF IN THE SIDEBAR TO RETURN TO SCOUT VIEW.
        </div>
      ) : null}
    </div>
  );
}

function ForceTransferModal({
  player,
  options,
  onClose,
  onDone,
}: {
  player: PlayerProfile["player"];
  options: WorldOptions | null;
  onClose: () => void;
  onDone: (profile: PlayerProfile) => void;
}) {
  const [query, setQuery] = useState("");
  const [clubId, setClubId] = useState("");
  const [fee, setFee] = useState("0");
  const [wage, setWage] = useState("");
  const [expires, setExpires] = useState("");
  const [squadNumber, setSquadNumber] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const clubs = useMemo(() => {
    const needle = query.trim().toLowerCase();
    const all = options?.clubs ?? [];
    if (!needle) return all;
    return all.filter(
      (club) =>
        club.name.toLowerCase().includes(needle) ||
        club.shortName.toLowerCase().includes(needle) ||
        club.leagueName.toLowerCase().includes(needle) ||
        club.nation.toLowerCase().includes(needle),
    );
  }, [options, query]);

  const confirm = async () => {
    setBusy(true);
    setError(null);
    try {
      const feeValue = Number(fee);
      if (!Number.isFinite(feeValue) || feeValue < 0) {
        throw new Error("Fee must be zero or a positive number.");
      }
      const request: ForceTransferRequest_Deserialize = {
        playerId: player.id,
        toClubId: clubId === "" ? null : Number(clubId),
        fee: Math.trunc(feeValue),
        wage: wage.trim() === "" ? null : Number(wage),
        contractExpiresIso: expires.trim() === "" ? null : expires,
        squadNumber: squadNumber.trim() === "" ? null : Number(squadNumber),
      };
      const next = await commands.forceTransferPlayer(request);
      onDone(next);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-ink-950/80 p-4">
      <div className="flex max-h-[90dvh] w-full max-w-2xl flex-col border border-line bg-ink-900 shadow-2xl">
        <div className="flex items-center justify-between border-b border-line px-3 py-2">
          <div>
            <p className="text-[10px] font-semibold tracking-[0.16em] text-gold">FORCE TRANSFER</p>
            <p className="mt-0.5 text-[10px] text-faint">
              {player.name} · {player.clubName} · {player.positionLabel}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="h-7 w-7 border border-line bg-ink-850 text-[13px] text-muted hover:border-danger/40 hover:text-danger"
            aria-label="Close"
          >
            ×
          </button>
        </div>

        <div className="flex min-h-0 flex-col gap-2 overflow-y-auto p-2.5">
          {error ? <ErrorBlock message={error} /> : null}
          <div className="grid gap-2 sm:grid-cols-2">
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.12em] text-faint">
              SEARCH CLUBS
              <input
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder="Name, short code, league, nation"
                className="h-7 border border-line bg-ink-950 px-2 text-[10px] tracking-normal text-paper outline-none placeholder:text-faint focus:border-gold/50"
              />
            </label>
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.12em] text-faint">
              DESTINATION
              <select
                value={clubId}
                onChange={(event) => setClubId(event.target.value)}
                className="h-7 border border-line bg-ink-950 px-1 text-[10px] tracking-normal text-paper outline-none focus:border-gold/50"
              >
                <option value="">Release to Free Agents</option>
                {clubs.map((club) => (
                  <option key={club.id} value={club.id}>
                    {club.name} ({club.shortName}) · {club.leagueName}
                  </option>
                ))}
              </select>
            </label>
          </div>

          <div className="grid gap-2 sm:grid-cols-4">
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.12em] text-faint">
              FEE (0 = FREE)
              <input
                type="number"
                min={0}
                value={fee}
                onChange={(event) => setFee(event.target.value)}
                className="h-7 border border-line bg-ink-950 px-2 text-right tabnum text-[10px] text-paper outline-none focus:border-gold/50"
              />
            </label>
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.12em] text-faint">
              NEW WAGE
              <input
                type="number"
                min={1}
                value={wage}
                onChange={(event) => setWage(event.target.value)}
                placeholder="keep"
                className="h-7 border border-line bg-ink-950 px-2 text-right tabnum text-[10px] text-paper outline-none placeholder:text-faint focus:border-gold/50"
              />
            </label>
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.12em] text-faint">
              CONTRACT UNTIL
              <input
                type="date"
                value={expires}
                onChange={(event) => setExpires(event.target.value)}
                className="h-7 border border-line bg-ink-950 px-1 text-[10px] tabnum text-paper outline-none focus:border-gold/50"
              />
            </label>
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.12em] text-faint">
              SQUAD NO
              <input
                type="number"
                min={1}
                max={99}
                value={squadNumber}
                onChange={(event) => setSquadNumber(event.target.value)}
                placeholder="auto"
                className="h-7 border border-line bg-ink-950 px-2 text-right tabnum text-[10px] text-paper outline-none placeholder:text-faint focus:border-gold/50"
              />
            </label>
          </div>

          <p className="text-[9px] leading-relaxed text-faint">
            The move is immediate. The old club&apos;s starting XI is cleared if it no longer
            contains eleven valid players, and both squads stay simulatable.
          </p>

          <div className="flex items-center justify-between gap-2 border-t border-line-soft pt-2">
            <span className="text-[10px] text-faint">
              {clubId === "" ? "Destination: free agency" : "Destination: selected club"}
            </span>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={onClose}
                className="h-7 border border-line bg-ink-850 px-2.5 text-[10px] tracking-[0.08em] text-muted hover:text-paper"
              >
                CANCEL
              </button>
              <button
                type="button"
                onClick={() => void confirm()}
                disabled={busy}
                className="h-7 border border-danger/50 bg-danger/15 px-3 text-[10px] font-semibold tracking-[0.1em] text-danger hover:bg-danger/25 disabled:opacity-50"
              >
                {busy ? "MOVING…" : "CONFIRM TRANSFER"}
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
