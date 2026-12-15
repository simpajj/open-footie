import { useEffect, useState } from "react";

import { commands } from "../bindings";
import {
  Badge,
  ErrorBlock,
  LoadingBlock,
  Metric,
  Panel,
  SavedPill,
  SectionLabel,
  type Navigate,
} from "../components/ui";
import { AXIS_META, type AxisKey } from "../components/identity";
import { cn, ordinal } from "../lib/format";
import type {
  ClubIdentity,
  ClubIdentityHistory,
  IdentityPreset,
  SquadEthos,
  TacticalAxes,
} from "../lib/models";

type Draft = {
  preset: IdentityPreset;
  axes: TacticalAxes;
  squadEthos: SquadEthos;
};

function draftFrom(view: ClubIdentity): Draft {
  return {
    preset: view.preset,
    axes: { ...view.axes },
    squadEthos: view.squadEthos,
  };
}

function alignmentTone(score: number): string {
  if (score >= 75) return "text-emerald-300";
  if (score >= 65) return "text-sky-300";
  if (score >= 50) return "text-amber-300";
  return "text-red-300";
}

export function IdentityTab({
  clubId,
  onNavigate,
  onClubUpdated,
}: {
  clubId: number;
  onNavigate: Navigate;
  onClubUpdated?: () => void;
}) {
  const [view, setView] = useState<ClubIdentity | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setView(null);
    setDraft(null);
    void commands
      .getClubIdentity(clubId)
      .then((next) => {
        if (cancelled) return;
        setView(next);
        setDraft(draftFrom(next));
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

  useEffect(() => {
    if (!saved) return;
    const timer = window.setTimeout(() => setSaved(false), 2400);
    return () => window.clearTimeout(timer);
  }, [saved]);

  const dirty = view !== null && draft !== null && JSON.stringify(draft) !== JSON.stringify(draftFrom(view));

  const choosePreset = (preset: ClubIdentity["presets"][number]) => {
    setDraft((current) => {
      if (!current) return current;
      if (preset.id === "custom") {
        return { ...current, preset: "custom" };
      }
      return { ...current, preset: preset.id, axes: { ...preset.axes } };
    });
  };

  const setAxis = (key: AxisKey, value: number) => {
    setDraft((current) => {
      if (!current) return current;
      return {
        ...current,
        preset: "custom",
        axes: { ...current.axes, [key]: Math.max(0, Math.min(100, Math.round(value))) },
      };
    });
  };

  const save = async () => {
    if (!draft || !dirty || saving) return;
    setSaving(true);
    setError(null);
    try {
      const next = await commands.updateClubIdentity({
        clubId,
        preset: draft.preset,
        axes: draft.axes,
        squadEthos: draft.squadEthos,
      });
      setView(next);
      setDraft(draftFrom(next));
      setSaved(true);
      onClubUpdated?.();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  if (loading) {
    return (
      <Panel title="Club identity" className="min-h-[280px]">
        <LoadingBlock label="Measuring club identity" />
      </Panel>
    );
  }

  if (error && !view) {
    return (
      <Panel title="Club identity" className="min-h-[280px]">
        <div className="p-3">
          <ErrorBlock message={error} />
        </div>
      </Panel>
    );
  }

  if (!view || !draft) return null;
  const actual = view.actual;
  const gaps = AXIS_META.map((axis) => ({
    axis,
    gap: Math.abs(actual.axes[axis.key] - view.axes[axis.key]),
    actual: actual.axes[axis.key],
    target: view.axes[axis.key],
  })).sort((first, second) => second.gap - first.gap);
  const biggestGap = gaps[0] ?? null;

  return (
    <div className="flex flex-col gap-3">
      <div className="grid grid-cols-2 overflow-hidden rounded-lg border border-line bg-ink-850 md:grid-cols-3 xl:grid-cols-6">
        <Metric
          label="Alignment"
          value={actual.matches > 0 ? `${actual.alignmentScore}%` : "—"}
          hint={actual.matches > 0 ? `${actual.matches} league matches` : "Awaiting first match"}
          tone={alignmentTone(actual.alignmentScore)}
          className="border-b border-r border-line"
        />
        <Metric
          label="Tactical style"
          value={actual.matches > 0 ? `${actual.tacticalAlignment}%` : "—"}
          hint="Actual vs intended axes"
          className="border-b border-r border-line"
        />
        <Metric
          label="Squad ethos"
          value={actual.matches > 0 ? `${actual.ethosAlignment}%` : "—"}
          hint={view.squadEthosLabel}
          className="border-b border-r border-line"
        />
        <Metric
          label="Average XI age"
          value={actual.matches > 0 ? (actual.averageXiAge ?? 0).toFixed(1) : "—"}
          hint="Rolling this season"
          className="border-b border-r border-line"
        />
        <Metric
          label="U23 minutes"
          value={actual.matches > 0 ? `${(actual.u23MinutesPercent ?? 0).toFixed(1)}%` : "—"}
          hint="Share of first-team minutes"
          className="border-b border-r border-line"
        />
        <Metric
          label="Identity perk"
          value={actual.perkActive ? "Active" : "Locked"}
          hint={
            actual.perkActive
              ? "Morale +1 step · Strong Fit bonus"
              : `${actual.matches}/5 matches · ${actual.alignmentScore}% / 75%`
          }
          tone={actual.perkActive ? "text-emerald-300" : "text-muted"}
          className="border-b border-line"
        />
      </div>

      {error ? <ErrorBlock message={error} /> : null}

      <div className="grid gap-3 xl:grid-cols-[minmax(0,0.92fr)_minmax(0,1.08fr)]">
        <Panel
          title="Style map"
          right={
            <span className="flex items-center gap-2 text-[12px] text-faint">
              <span className="inline-flex items-center gap-1">
                <span className="h-1.5 w-3 rounded-full bg-emerald-400" />
                Intended
              </span>
              {actual.matches > 0 ? (
                <span className="inline-flex items-center gap-1">
                  <span className="h-1.5 w-3 rounded-full bg-amber-400" />
                  Actual
                </span>
              ) : (
                <span className="text-faint">Actual: —</span>
              )}
            </span>
          }
          bodyClassName="p-3"
        >
          <div className="grid gap-3 md:grid-cols-[minmax(220px,0.9fr)_minmax(0,1.1fr)]">
            <StyleRadar
              target={view.axes}
              actual={actual.axes}
              hasActual={actual.matches > 0}
            />
            <div className="flex flex-col justify-center gap-2.5">
              {AXIS_META.map((axis) => {
                const target = view.axes[axis.key];
                const current = actual.axes[axis.key];
                return (
                  <div key={axis.key}>
                    <div className="flex items-baseline justify-between gap-2 text-[12px]">
                      <span className="font-medium text-paper">{axis.label}</span>
                      <span className="tabnum text-faint">
                        <span className="text-emerald-300">{target}</span>
                        <span className="mx-1">/</span>
                        <span className={actual.matches > 0 ? "text-amber-300" : "text-faint"}>
                          {actual.matches > 0 ? current : "—"}
                        </span>
                      </span>
                    </div>
                    <div className="relative mt-1 h-2.5 overflow-hidden rounded-full bg-ink-900">
                      <div
                        className="absolute inset-y-0 left-0 rounded-full border border-emerald-400/50 bg-emerald-400/15"
                        style={{ width: `${target}%` }}
                      />
                      {actual.matches > 0 ? (
                        <div
                          className="absolute inset-y-[3px] left-0 rounded-full bg-amber-400/80"
                          style={{ width: `${Math.max(2, current)}%` }}
                        />
                      ) : null}
                    </div>
                    <div className="mt-0.5 flex justify-between text-[11px] text-faint">
                      <span>{axis.left}</span>
                      <span>{axis.right}</span>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        </Panel>

        <Panel title="Identity pulse" bodyClassName="p-3">
          <div className="flex flex-wrap items-start justify-between gap-3">
            <div>
              <SectionLabel>Current target</SectionLabel>
              <div className="mt-1 flex flex-wrap items-center gap-2">
                <span className="text-[18px] font-semibold text-paper">{view.presetLabel}</span>
                <Badge tone="sky">{view.squadEthosLabel}</Badge>
              </div>
              <p className="mt-2 max-w-xl text-[13px] leading-relaxed text-muted">
                <span className="text-faint">In possession:</span> {view.inPossession}
              </p>
              <p className="mt-1 max-w-xl text-[13px] leading-relaxed text-muted">
                <span className="text-faint">Out of possession:</span> {view.outOfPossession}
              </p>
            </div>
            <div className="rounded-md border border-line bg-ink-950 px-3 py-2 text-right">
              <p className="text-[12px] uppercase tracking-[0.12em] text-faint">Alignment</p>
              <p className={cn("text-[26px] font-semibold tabnum leading-none", alignmentTone(actual.alignmentScore))}>
                {actual.matches > 0 ? `${actual.alignmentScore}%` : "—"}
              </p>
            </div>
          </div>

          <div className="mt-3 grid gap-2 border-t border-line pt-3 sm:grid-cols-2">
            <div className="rounded-md border border-line bg-ink-950 px-3 py-2">
              <div className="flex items-center justify-between gap-2">
                <span className="text-[13px] font-medium text-paper">{view.perk.label}</span>
                <Badge tone={view.perk.active ? "emerald" : "neutral"}>
                  {view.perk.active ? "Active" : "Locked"}
                </Badge>
              </div>
              <p className="mt-1 text-[13px] leading-relaxed text-muted">{view.perk.description}</p>
              <p className="mt-1 text-[12px] text-faint">
                Requires {view.perk.matchesRequired}+ league matches and {view.perk.alignmentThreshold}% alignment.
              </p>
            </div>
            <div className="rounded-md border border-line bg-ink-950 px-3 py-2">
              <p className="text-[13px] font-medium text-paper">Biggest gap</p>
              {actual.matches === 0 ? (
                <p className="mt-1 text-[13px] text-faint">
                  Play league matches to establish an actual pitch style.
                </p>
              ) : biggestGap && biggestGap.gap > 0 ? (
                <p className="mt-1 text-[13px] leading-relaxed text-muted">
                  <span className="text-paper">{biggestGap.axis.label}</span> is{" "}
                  <span className="tabnum text-amber-300">{biggestGap.actual}</span> against a target of{" "}
                  <span className="tabnum text-emerald-300">{biggestGap.target}</span>.
                </p>
              ) : (
                <p className="mt-1 text-[13px] text-emerald-300">
                  Every axis is on target. Keep the style going.
                </p>
              )}
            </div>
          </div>
        </Panel>
      </div>

      <Panel
        title="Identity setup"
        right={
          <div className="flex items-center gap-2">
            {saved ? <SavedPill /> : null}
            {dirty ? (
              <button
                type="button"
                onClick={() => setDraft(draftFrom(view))}
                className="h-7 rounded-md border border-line bg-ink-850 px-2.5 text-[13px] text-muted hover:bg-ink-800 hover:text-paper"
              >
                Discard
              </button>
            ) : null}
            <button
              type="button"
              disabled={!dirty || saving}
              onClick={() => void save()}
              className="h-7 rounded-md border border-emerald-400/45 bg-emerald-400/12 px-3 text-[13px] font-semibold text-emerald-300 hover:bg-emerald-400/20 disabled:opacity-40"
            >
              {saving ? "Saving…" : "Save identity"}
            </button>
          </div>
        }
        bodyClassName="flex flex-col gap-3 p-3"
      >
        <div>
          <SectionLabel>Preset picker</SectionLabel>
          <div className="mt-1.5 grid gap-2 sm:grid-cols-2 xl:grid-cols-3">
            {view.presets.map((preset) => {
              const active = draft.preset === preset.id;
              return (
                <button
                  key={preset.id}
                  type="button"
                  onClick={() => choosePreset(preset)}
                  className={cn(
                    "rounded-md border px-2.5 py-2 text-left transition-colors",
                    active
                      ? "border-emerald-400/50 bg-emerald-400/[0.09]"
                      : "border-line bg-ink-950 hover:border-emerald-400/30 hover:bg-ink-900",
                  )}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className={cn("text-[13px] font-semibold", active ? "text-emerald-200" : "text-paper")}>
                      {preset.label}
                    </span>
                    {active ? <span className="h-1.5 w-1.5 rounded-full bg-emerald-400" /> : null}
                  </div>
                  <p className="mt-1 text-[12px] leading-snug text-muted">
                    <span className="text-faint">In:</span> {preset.inPossession}
                  </p>
                  <p className="mt-0.5 text-[12px] leading-snug text-muted">
                    <span className="text-faint">Out:</span> {preset.outOfPossession}
                  </p>
                </button>
              );
            })}
          </div>
        </div>

        <div className="rounded-md border border-line bg-ink-950 p-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <SectionLabel>Custom axes</SectionLabel>
            <span className="text-[12px] text-faint">
              Drag any axis to fine-tune; editing switches the preset to Custom.
            </span>
          </div>
          <div className="mt-2 grid gap-2 md:grid-cols-2">
            {AXIS_META.map((axis) => (
              <label
                key={axis.key}
                className="flex flex-col gap-1 rounded border border-line bg-ink-900 px-2 py-1.5"
              >
                <span className="flex items-center justify-between gap-2 text-[12px]">
                  <span className="font-medium text-paper">{axis.label}</span>
                  <span className="tabnum text-amber-300">{draft.axes[axis.key]}</span>
                </span>
                <input
                  type="range"
                  min={0}
                  max={100}
                  value={draft.axes[axis.key]}
                  onChange={(event) => setAxis(axis.key, Number(event.target.value))}
                  className="w-full accent-emerald-400"
                />
                <span className="flex justify-between text-[11px] text-faint">
                  <span>{axis.left}</span>
                  <span>{axis.right}</span>
                </span>
              </label>
            ))}
          </div>
        </div>

        <div>
          <SectionLabel>Squad ethos</SectionLabel>
          <div className="mt-1.5 grid gap-2 sm:grid-cols-3">
            {view.ethosOptions.map((ethos) => {
              const active = draft.squadEthos === ethos.id;
              return (
                <button
                  key={ethos.id}
                  type="button"
                  onClick={() =>
                    setDraft((current) => (current ? { ...current, squadEthos: ethos.id } : current))
                  }
                  className={cn(
                    "rounded-md border px-2.5 py-2 text-left transition-colors",
                    active
                      ? "border-emerald-400/50 bg-emerald-400/[0.09]"
                      : "border-line bg-ink-950 hover:border-emerald-400/30 hover:bg-ink-900",
                  )}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className={cn("text-[13px] font-semibold", active ? "text-emerald-200" : "text-paper")}>
                      {ethos.label}
                    </span>
                    {active ? <span className="h-1.5 w-1.5 rounded-full bg-emerald-400" /> : null}
                  </div>
                  <p className="mt-1 text-[12px] leading-snug text-muted">{ethos.description}</p>
                </button>
              );
            })}
          </div>
        </div>
      </Panel>

      {view.history.length > 0 ? (
        <Panel title="Year-over-year identity trend" bodyClassName="p-3">
          <div className="grid gap-3 lg:grid-cols-[260px_minmax(0,1fr)]">
            <div className="rounded-md border border-line bg-ink-950 p-2.5">
              <div className="flex items-baseline justify-between">
                <span className="text-[12px] uppercase tracking-[0.12em] text-faint">Alignment</span>
                <span className="text-[12px] tabnum text-muted">
                  {view.history[0]?.seasonLabel} → {view.history[view.history.length - 1]?.seasonLabel}
                </span>
              </div>
              <TrendSparkline history={view.history} />
              <div className="mt-1 flex justify-between text-[11px] tabnum text-faint">
                {view.history.map((entry) => (
                  <span key={entry.seasonStartYear}>{entry.alignmentScore}%</span>
                ))}
              </div>
            </div>
            <div className="overflow-x-auto">
              <table className="w-full min-w-[560px] border-collapse text-left text-[13px]">
                <thead>
                  <tr className="border-b border-line text-[12px] uppercase tracking-[0.1em] text-faint">
                    <th className="py-1.5 pr-2 font-semibold">Season</th>
                    <th className="py-1.5 pr-2 font-semibold">Preset</th>
                    <th className="py-1.5 pr-2 font-semibold">Ethos</th>
                    <th className="py-1.5 pr-2 text-right font-semibold">Alignment</th>
                    <th className="py-1.5 pr-2 font-semibold">Target → Actual</th>
                    <th className="py-1.5 text-right font-semibold">Position</th>
                  </tr>
                </thead>
                <tbody>
                  {view.history.map((entry) => (
                    <tr key={entry.seasonStartYear} className="border-b border-line-soft/60">
                      <td className="py-1.5 pr-2 tabnum text-muted">{entry.seasonLabel}</td>
                      <td className="py-1.5 pr-2 text-paper">{entry.presetLabel}</td>
                      <td className="py-1.5 pr-2 text-muted">{entry.squadEthosLabel}</td>
                      <td className={cn("py-1.5 pr-2 text-right tabnum font-semibold", alignmentTone(entry.alignmentScore))}>
                        {entry.alignmentScore}%
                      </td>
                      <td className="py-1.5 pr-2 text-[12px] tabnum text-muted">
                        <span className="text-emerald-300">
                          {entry.targetAxes.possession}/{entry.targetAxes.pressing}/{entry.targetAxes.tempo}/
                          {entry.targetAxes.attackingRisk}
                        </span>
                        <span className="mx-1 text-faint">→</span>
                        <span className="text-amber-300">
                          {entry.actualAxes.possession}/{entry.actualAxes.pressing}/{entry.actualAxes.tempo}/
                          {entry.actualAxes.attackingRisk}
                        </span>
                      </td>
                      <td className="py-1.5 text-right tabnum text-muted">
                        {entry.leaguePosition ? ordinal(entry.leaguePosition) : "—"}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </Panel>
      ) : null}

      <div className="flex justify-end">
        <button
          type="button"
          onClick={() => onNavigate({ kind: "squad" })}
          className="h-6 rounded border border-line bg-ink-850 px-2 text-[12px] text-muted hover:border-emerald-400/35 hover:text-emerald-300"
        >
          Open tactics
        </button>
      </div>
    </div>
  );
}

function StyleRadar({
  target,
  actual,
  hasActual,
}: {
  target: TacticalAxes;
  actual: TacticalAxes;
  hasActual: boolean;
}) {
  const center = { x: 130, y: 118 };
  const radius = 76;
  const axes: Array<{ key: AxisKey; label: string; angle: number }> = [
    { key: "possession", label: "Pos", angle: -Math.PI / 2 },
    { key: "pressing", label: "Press", angle: 0 },
    { key: "tempo", label: "Tempo", angle: Math.PI / 2 },
    { key: "attackingRisk", label: "Risk", angle: Math.PI },
  ];
  const point = (value: number, angle: number, scale = 1) => {
    const length = (Math.max(0, Math.min(100, value)) / 100) * radius * scale;
    return {
      x: center.x + Math.cos(angle) * length,
      y: center.y + Math.sin(angle) * length,
    };
  };
  const polygon = (values: TacticalAxes) =>
    axes
      .map((axis) => {
        const p = point(values[axis.key], axis.angle);
        return `${p.x.toFixed(1)},${p.y.toFixed(1)}`;
      })
      .join(" ");
  const ring = (scale: number) =>
    axes
      .map((axis) => {
        const p = point(100, axis.angle, scale);
        return `${p.x.toFixed(1)},${p.y.toFixed(1)}`;
      })
      .join(" ");

  return (
    <svg viewBox="0 0 260 240" className="mx-auto h-auto w-full max-w-[300px]" role="img" aria-label="Style map radar">
      {[0.25, 0.5, 0.75, 1].map((scale) => (
        <polygon
          key={scale}
          points={ring(scale)}
          fill="none"
          stroke="rgba(255,255,255,0.08)"
          strokeWidth={1}
        />
      ))}
      {axes.map((axis) => {
        const end = point(100, axis.angle);
        return (
          <line
            key={axis.key}
            x1={center.x}
            y1={center.y}
            x2={end.x}
            y2={end.y}
            stroke="rgba(255,255,255,0.08)"
            strokeWidth={1}
          />
        );
      })}
      <polygon
        points={polygon(target)}
        fill="rgba(16,185,129,0.12)"
        stroke="var(--color-mint)"
        strokeWidth={1.6}
      />
      {hasActual ? (
        <polygon
          points={polygon(actual)}
          fill="rgba(245,158,11,0.12)"
          stroke="var(--color-gold)"
          strokeWidth={1.6}
        />
      ) : null}
      <text x={130} y={20} textAnchor="middle" className="fill-faint text-[10px]">
        Possession
      </text>
      <text x={238} y={121} textAnchor="end" className="fill-faint text-[10px]">
        Pressing
      </text>
      <text x={130} y={228} textAnchor="middle" className="fill-faint text-[10px]">
        Tempo
      </text>
      <text x={24} y={121} textAnchor="start" className="fill-faint text-[10px]">
        Attacking risk
      </text>
      {hasActual
        ? axes.map((axis) => {
            const p = point(actual[axis.key], axis.angle);
            return <circle key={axis.key} cx={p.x} cy={p.y} r={2.3} fill="var(--color-gold)" />;
          })
        : null}
    </svg>
  );
}

function TrendSparkline({ history }: { history: ClubIdentityHistory[] }) {
  const width = 232;
  const height = 48;
  const padding = 5;
  const count = history.length;
  const coordinates = history.map((entry, index) => {
    const x =
      count <= 1
        ? width / 2
        : padding + (index / (count - 1)) * (width - padding * 2);
    const y =
      height - padding - (Math.max(0, Math.min(100, entry.alignmentScore)) / 100) * (height - padding * 2);
    return { x, y, score: entry.alignmentScore };
  });
  return (
    <svg viewBox={`0 0 ${width} ${height}`} className="mt-2 h-12 w-full" role="img" aria-label="Identity alignment trend">
      <line x1={padding} y1={height - padding} x2={width - padding} y2={height - padding} stroke="rgba(255,255,255,0.08)" />
      <line
        x1={padding}
        y1={height - padding - 0.75 * (height - padding * 2)}
        x2={width - padding}
        y2={height - padding - 0.75 * (height - padding * 2)}
        stroke="rgba(16,185,129,0.25)"
        strokeDasharray="3 3"
      />
      {coordinates.length > 1 ? (
        <polyline
          fill="none"
          stroke="var(--color-mint)"
          strokeWidth={1.8}
          points={coordinates.map((point) => `${point.x.toFixed(1)},${point.y.toFixed(1)}`).join(" ")}
        />
      ) : null}
      {coordinates.map((point, index) => (
        <circle
          key={index}
          cx={point.x}
          cy={point.y}
          r={2.5}
          fill={point.score >= 75 ? "var(--color-mint)" : point.score >= 65 ? "var(--color-info)" : "var(--color-gold)"}
        />
      ))}
    </svg>
  );
}
