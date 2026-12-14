import { useEffect, useState } from "react";

import { commands } from "../bindings";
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
import type { Attributes, PlayerProfile } from "../lib/models";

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

const EDITABLE: Array<[keyof Attributes, string]> = [...TECHNICAL, ...MENTAL, ...PHYSICAL];

type EditorState = {
  attributes: Attributes;
  currentAbility: number;
  potential: number;
  morale: number;
  form: number;
  fitness: number;
};

function editorState(profile: PlayerProfile): EditorState {
  return {
    attributes: { ...profile.player.attributes },
    currentAbility: profile.player.currentAbility,
    potential: profile.player.potential,
    morale: profile.player.morale,
    form: profile.player.form,
    fitness: profile.player.fitness,
  };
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
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);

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
      const next = await commands.updatePlayer({
        playerId,
        attributes: editor.attributes,
        currentAbility: editor.currentAbility,
        potential: editor.potential,
        morale: editor.morale,
        form: editor.form,
        fitness: editor.fitness,
      });
      setProfile(next);
      setEditor(editorState(next));
      onPlayerUpdated();
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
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
            <span className="inline-flex h-7 items-center border border-gold/40 bg-gold/10 px-2 text-[9px] font-semibold tracking-[0.12em] text-gold">
              EDITOR · CA {player.currentAbility} / PA {player.potential}
            </span>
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

      {editorEnabled && editor ? (
        <Panel
          title="IN-GAME EDITOR · PLAYER"
          right={
            <span className="text-[9px] tracking-[0.12em] text-gold">
              WRITES TO THE LIVE CAREER
            </span>
          }
          bodyClassName="p-2.5"
        >
          {saveError ? (
            <div className="mb-2">
              <ErrorBlock message={saveError} />
            </div>
          ) : null}
          <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
            <label className="flex items-center justify-between gap-2 border border-line bg-ink-950 px-2 py-1.5 text-[10px] text-faint">
              CA
              <input
                type="number"
                min={1}
                max={200}
                value={editor.currentAbility}
                onChange={(event) =>
                  setEditor((current) =>
                    current
                      ? { ...current, currentAbility: Number(event.target.value) }
                      : current,
                  )
                }
                className="w-16 bg-transparent text-right tabnum text-paper outline-none"
              />
            </label>
            <label className="flex items-center justify-between gap-2 border border-line bg-ink-950 px-2 py-1.5 text-[10px] text-faint">
              PA
              <input
                type="number"
                min={1}
                max={200}
                value={editor.potential}
                onChange={(event) =>
                  setEditor((current) =>
                    current ? { ...current, potential: Number(event.target.value) } : current,
                  )
                }
                className="w-16 bg-transparent text-right tabnum text-paper outline-none"
              />
            </label>
            <label className="flex items-center justify-between gap-2 border border-line bg-ink-950 px-2 py-1.5 text-[10px] text-faint">
              MORALE
              <input
                type="number"
                min={1}
                max={20}
                value={editor.morale}
                onChange={(event) =>
                  setEditor((current) =>
                    current ? { ...current, morale: Number(event.target.value) } : current,
                  )
                }
                className="w-16 bg-transparent text-right tabnum text-paper outline-none"
              />
            </label>
            <label className="flex items-center justify-between gap-2 border border-line bg-ink-950 px-2 py-1.5 text-[10px] text-faint">
              FITNESS
              <input
                type="number"
                min={0}
                max={100}
                value={editor.fitness}
                onChange={(event) =>
                  setEditor((current) =>
                    current ? { ...current, fitness: Number(event.target.value) } : current,
                  )
                }
                className="w-16 bg-transparent text-right tabnum text-paper outline-none"
              />
            </label>
          </div>
          <div className="mt-2 grid grid-cols-3 gap-x-3 gap-y-1 sm:grid-cols-5 lg:grid-cols-8">
            {EDITABLE.map(([key, label]) => (
              <label key={key} className="flex items-center justify-between gap-1 text-[9px] text-faint">
                <span className="truncate">{label}</span>
                <input
                  type="number"
                  min={1}
                  max={20}
                  value={editor.attributes[key]}
                  onChange={(event) =>
                    setEditor((current) =>
                      current
                        ? {
                            ...current,
                            attributes: {
                              ...current.attributes,
                              [key]: Number(event.target.value),
                            },
                          }
                        : current,
                    )
                  }
                  className="w-9 border border-line bg-ink-950 px-0.5 py-0.5 text-right tabnum text-[10px] text-paper outline-none focus:border-gold/50"
                />
              </label>
            ))}
          </div>
          <div className="mt-2 flex items-center justify-between gap-2">
            <p className="text-[9px] text-faint">
              Potential cannot be lower than current ability. Changes apply to the next match.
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

      {editorEnabled ? (
        <div className="flex items-center gap-2 pb-1 text-[9px] tracking-[0.12em] text-faint">
          <Crest primary="#f2c75c" secondary="#0c120e" size={14} />
          EDITOR ACTIVE — HIDDEN NUMBERS VISIBLE. TOGGLE IT OFF IN THE SIDEBAR TO RETURN TO SCOUT VIEW.
        </div>
      ) : null}
    </div>
  );
}
