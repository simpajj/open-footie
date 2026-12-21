import { useEffect, useMemo, useRef, useState } from "react";

import { commands } from "../bindings";
import { ClubBadge } from "../components/ClubBadge";
import { ClubKit } from "../components/ClubKit";
import {
  Badge,
  ConditionBar,
  ErrorBlock,
  FormPills,
  LoadingBlock,
  EntityLink,
  Panel,
  PositionBadge,
  type Navigate,
} from "../components/ui";
import { cn, formatDate, ordinal } from "../lib/format";
import { autoPickLineup, formationSlots, sortPlayersByPosition } from "../lib/formation";
import { familiarity } from "../lib/player";
import type {
  EnemyIntent,
  LiveMatch,
  MatchPreview,
  MatchPreviewPlayer,
  MatchPreviewSide,
} from "../lib/models";

type JitTactics = {
  formation: string;
  mentality: string;
  passing: string;
  pressing: string;
  marking: string;
};

type SwapSelection = {
  id: number;
  starter: boolean;
};

const FORMATIONS = ["4-4-2", "4-3-3", "3-5-2", "4-2-3-1"];
const MENTALITIES = [
  { value: "defensive", label: "Defensive" },
  { value: "balanced", label: "Balanced" },
  { value: "attacking", label: "Attacking" },
  { value: "overload", label: "Overload" },
];
const PASSING = [
  { value: "short", label: "Short" },
  { value: "mixed", label: "Mixed" },
  { value: "direct", label: "Direct" },
];
const PRESSING = [
  { value: "low", label: "Low" },
  { value: "normal", label: "Normal" },
  { value: "high", label: "High" },
];
const MARKING = [
  { value: "zonal", label: "Zonal" },
  { value: "mixed", label: "Mixed" },
  { value: "man_marking", label: "Man-Marking" },
];

/**
 * The pre-match team sheet. Kick Off starts the live clock with match-only
 * lineup and tactics adjustments; the saved Squad & Tactics defaults are left
 * untouched. Instant Result hides behind an inline confirmation.
 */
export function PreMatchScreen({
  fixtureId,
  onNavigate,
  onFinished,
  onMatchStarted,
}: {
  fixtureId: number;
  onNavigate: Navigate;
  onFinished: () => void;
  onMatchStarted?: (match: LiveMatch) => void;
}) {
  const [preview, setPreview] = useState<MatchPreview | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmInstant, setConfirmInstant] = useState(false);
  const [lineup, setLineup] = useState<number[]>([]);
  const [tactics, setTactics] = useState<JitTactics | null>(null);
  const [selectedSwap, setSelectedSwap] = useState<SwapSelection | null>(null);
  const kickOffRef = useRef<() => void>(() => undefined);

  useEffect(() => {
    let cancelled = false;
    setPreview(null);
    setLoading(true);
    setError(null);
    setConfirmInstant(false);
    setLineup([]);
    setTactics(null);
    setSelectedSwap(null);
    void commands
      .getMatchPreview(fixtureId)
      .then((next) => {
        if (!cancelled) setPreview(next);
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
  }, [fixtureId]);

  const previewSide = preview
    ? preview.userSide === "home"
      ? preview.home
      : preview.away
    : null;

  const defaultLineup = useMemo(
    () => (previewSide ? previewSide.xi.map((player) => player.id) : []),
    [previewSide],
  );
  const defaultTactics = useMemo<JitTactics | null>(
    () =>
      previewSide
        ? {
            formation: previewSide.formation,
            mentality: previewSide.mentality,
            passing: previewSide.passing,
            pressing: previewSide.pressing,
            marking: previewSide.marking,
          }
        : null,
    [previewSide],
  );

  useEffect(() => {
    if (!previewSide || !defaultTactics || defaultLineup.length !== 11) return;
    setLineup(defaultLineup);
    setTactics(defaultTactics);
    setSelectedSwap(null);
  }, [previewSide, defaultLineup, defaultTactics]);

  const playerById = useMemo(() => {
    const map = new Map<number, MatchPreviewPlayer>();
    if (!previewSide) return map;
    for (const player of [...previewSide.xi, ...previewSide.bench]) {
      map.set(player.id, player);
    }
    return map;
  }, [previewSide]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.code !== "Space" || event.repeat || confirmInstant) return;
      const target = event.target as HTMLElement | null;
      const typing =
        target instanceof HTMLInputElement ||
        target instanceof HTMLTextAreaElement ||
        target instanceof HTMLSelectElement ||
        target?.isContentEditable === true;
      if (typing || target?.closest("button, [role='button']")) return;
      event.preventDefault();
      kickOffRef.current();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [confirmInstant]);

  if (loading && !preview) {
    return (
      <Panel title="Matchday" className="h-full">
        <LoadingBlock label="Building the team sheets" />
      </Panel>
    );
  }

  if (!preview || !previewSide || !defaultTactics) {
    return (
      <Panel title="Matchday" className="h-full">
        <div className="p-4">
          <ErrorBlock message={error ?? "The match preview could not be loaded."} />
          <button
            type="button"
            onClick={() => onNavigate({ kind: "fixtures" })}
            className="mt-3 h-7 border border-line bg-ink-850 px-3 text-[12px] tracking-[0.1em] text-muted hover:border-mint/40 hover:text-mint"
          >
            BACK TO FIXTURES
          </button>
        </div>
      </Panel>
    );
  }

  const userIsHome = preview.userSide === "home";
  const effectiveLineup = lineup.length === 11 ? lineup : defaultLineup;
  const effectiveTactics = tactics ?? defaultTactics;
  const lineupModified =
    effectiveLineup.length !== defaultLineup.length ||
    effectiveLineup.some((playerId, index) => playerId !== defaultLineup[index]);
  const tacticsModified =
    effectiveTactics.formation !== defaultTactics.formation ||
    effectiveTactics.mentality !== defaultTactics.mentality ||
    effectiveTactics.passing !== defaultTactics.passing ||
    effectiveTactics.pressing !== defaultTactics.pressing ||
    effectiveTactics.marking !== defaultTactics.marking;
  const modified = lineupModified || tacticsModified;

  const starters = effectiveLineup
    .map((playerId) => playerById.get(playerId))
    .filter((player): player is MatchPreviewPlayer => Boolean(player));
  const starterIds = new Set(effectiveLineup);
  const bench = sortPlayersByPosition(
    [...previewSide.xi, ...previewSide.bench].filter((player) => !starterIds.has(player.id)),
  );

  const selectPlayer = (playerId: number, starter: boolean) => {
    if (busy) return;
    const player = playerById.get(playerId);
    if (!player || player.injured) return;
    if (!selectedSwap) {
      setSelectedSwap({ id: playerId, starter });
      return;
    }
    if (selectedSwap.id === playerId) {
      setSelectedSwap(null);
      return;
    }
    if (selectedSwap.starter === starter) {
      setSelectedSwap({ id: playerId, starter });
      return;
    }
    const next = [...effectiveLineup];
    if (selectedSwap.starter) {
      const index = next.indexOf(selectedSwap.id);
      if (index < 0) return;
      next[index] = playerId;
    } else {
      const index = next.indexOf(playerId);
      if (index < 0) return;
      next[index] = selectedSwap.id;
    }
    setLineup(next);
    setSelectedSwap(null);
  };

  const updateTactics = (patch: Partial<JitTactics>) => {
    if (busy) return;
    if (patch.formation && patch.formation !== effectiveTactics.formation) {
      const squad = [...previewSide.xi, ...previewSide.bench];
      const nextLineup = autoPickLineup(squad, patch.formation);
      if (nextLineup.length === 11) {
        setLineup(nextLineup);
        setSelectedSwap(null);
      }
    }
    setTactics((current) => ({ ...(current ?? defaultTactics), ...patch }));
  };

  const resetJit = () => {
    setLineup([...defaultLineup]);
    setTactics({ ...defaultTactics });
    setSelectedSwap(null);
  };

  const buildRequest = () => ({
    fixtureId: preview.fixtureId,
    tactics: tacticsModified ? effectiveTactics : null,
    lineup: lineupModified ? effectiveLineup : null,
  });

  const kickOff = async () => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      const match = await commands.startLiveMatch(buildRequest());
      onMatchStarted?.(match);
      onNavigate({ kind: "live", fixtureId: preview.fixtureId });
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(false);
    }
  };
  kickOffRef.current = () => {
    void kickOff();
  };

  const instantResult = async () => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      await commands.startLiveMatch(buildRequest());
      await commands.instantResultLiveMatch();
      onFinished();
      onNavigate({ kind: "match", fixtureId: preview.fixtureId });
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      setConfirmInstant(false);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex h-full min-h-0 flex-col gap-2 overflow-y-auto pr-0.5">
      {error ? <ErrorBlock message={error} /> : null}

      <Panel bodyClassName="p-0">
        <div className="grid grid-cols-[1fr_auto_1fr] items-center gap-2 px-4 py-4">
          <PreviewTeamHeader
            side={preview.home}
            align="home"
            formation={userIsHome ? effectiveTactics.formation : preview.home.formation}
            onNavigate={onNavigate}
          />
          <div className="flex min-w-[172px] flex-col items-center gap-1 text-center">
            <p className="text-[12px] font-semibold tracking-[0.2em] text-faint">
              PRE-MATCH · KICK OFF
            </p>
            <p className="text-2xl font-semibold tracking-[0.06em] text-paper">
              <EntityLink
                kind="club"
                id={preview.home.clubId}
                label={preview.home.shortName}
                onNavigate={onNavigate}
                className="font-semibold"
              />
              <span className="mx-2 text-faint">v</span>
              <EntityLink
                kind="club"
                id={preview.away.clubId}
                label={preview.away.shortName}
                onNavigate={onNavigate}
                className="font-semibold"
              />
            </p>
            <p className="text-[12px] tracking-[0.1em] text-muted">
              {preview.leagueName.toUpperCase()} · MATCHDAY {preview.matchday}
            </p>
            <p className="text-[12px] tabnum text-faint">
              {formatDate(preview.dateIso)} · {preview.venue}
            </p>
            {preview.stakes.length > 0 ? (
              <div className="mt-0.5 flex max-w-[360px] flex-col items-center gap-1">
                <div className="flex flex-wrap items-center justify-center gap-1">
                  {preview.stakes.slice(0, 2).map((stake) => (
                    <Badge
                      key={stake.kind}
                      tone={
                        stake.kind === "derby" || stake.kind === "rivalry"
                          ? "amber"
                          : stake.kind === "title_six_pointer" || stake.kind === "promotion_battle"
                            ? "emerald"
                            : stake.kind === "relegation_six_pointer"
                              ? "red"
                              : "sky"
                      }
                      className="h-[19px] px-1.5 text-[11px] uppercase tracking-[0.06em]"
                    >
                      {stake.label}
                    </Badge>
                  ))}
                </div>
                <p className="text-[12px] leading-snug text-muted">{preview.stakes[0].note}</p>
              </div>
            ) : null}
          </div>
          <PreviewTeamHeader
            side={preview.away}
            align="away"
            formation={userIsHome ? preview.away.formation : effectiveTactics.formation}
            onNavigate={onNavigate}
          />
        </div>
        <div className="grid grid-cols-1 gap-1 border-t border-line-soft px-4 py-1.5 sm:grid-cols-2">
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-[12px] tracking-[0.1em] text-faint">LAST 5</span>
            <FormPills results={preview.home.form} />
            <span className="ml-auto text-[12px] tabnum text-muted">
              {preview.home.leaguePosition
                ? `${ordinal(preview.home.leaguePosition)} in the table`
                : "No table position"}
            </span>
          </div>
          <div className="flex flex-wrap items-center justify-end gap-2">
            <span className="text-[12px] tabnum text-muted">
              {preview.away.leaguePosition
                ? `${ordinal(preview.away.leaguePosition)} in the table`
                : "No table position"}
            </span>
            <FormPills results={preview.away.form} />
            <span className="text-[12px] tracking-[0.1em] text-faint">LAST 5</span>
          </div>
        </div>
      </Panel>

      <div
        className={cn(
          "grid gap-2",
          userIsHome
            ? "lg:grid-cols-[minmax(0,1.35fr)_minmax(0,0.65fr)]"
            : "lg:grid-cols-[minmax(0,0.65fr)_minmax(0,1.35fr)]",
        )}
      >
        {userIsHome ? (
          <>
            <UserXiPanel
              side={previewSide}
              starters={starters}
              bench={bench}
              enemyIntent={preview.enemyIntent ?? []}
              tactics={effectiveTactics}
              modified={modified}
              selectedSwap={selectedSwap}
              onSelect={selectPlayer}
              onTacticsChange={updateTactics}
              onReset={resetJit}
              onNavigate={onNavigate}
            />
            <XiPanel side={preview.away} eyebrow="Projected XI" onNavigate={onNavigate} />
          </>
        ) : (
          <>
            <XiPanel side={preview.home} eyebrow="Projected XI" onNavigate={onNavigate} />
            <UserXiPanel
              side={previewSide}
              starters={starters}
              bench={bench}
              enemyIntent={preview.enemyIntent ?? []}
              tactics={effectiveTactics}
              modified={modified}
              selectedSwap={selectedSwap}
              onSelect={selectPlayer}
              onTacticsChange={updateTactics}
              onReset={resetJit}
              onNavigate={onNavigate}
            />
          </>
        )}
      </div>

      <Panel bodyClassName="p-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="min-w-0">
            <p className="text-[12px] font-semibold uppercase tracking-[0.14em] text-paper">
              <EntityLink
                kind="club"
                id={previewSide.clubId}
                label={previewSide.name}
                onNavigate={onNavigate}
                className="font-semibold"
              />
            </p>
            <p className="mt-0.5 text-[12px] leading-relaxed text-faint">
              {effectiveTactics.formation} · {effectiveLineup.length} players projected · check
              condition before kick-off.
              {modified ? " Match-only adjustments will not change Squad & Tactics defaults." : ""}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => setConfirmInstant(true)}
              disabled={busy}
              className="h-8 border border-line bg-ink-850 px-3 text-[12px] tracking-[0.1em] text-muted hover:border-warn/40 hover:text-warn disabled:opacity-40"
            >
              Instant Result
            </button>
            <button
              type="button"
              onClick={() => void kickOff()}
              disabled={busy}
              className="h-9 border border-mint/60 bg-mint/15 px-5 text-[13px] font-bold tracking-[0.16em] text-mint hover:bg-mint/25 disabled:opacity-40"
            >
              {busy ? "STARTING…" : "KICK OFF"}
            </button>
          </div>
        </div>

        {confirmInstant ? (
          <div className="mt-2 flex flex-wrap items-center justify-between gap-2 border border-warn/35 bg-warn/[0.07] px-3 py-2">
            <div>
              <p className="text-[13px] font-semibold text-warn">Confirm Instant Result?</p>
              <p className="mt-0.5 text-[12px] text-muted">
                The whole match will be simulated without a live clock. This cannot be undone.
              </p>
            </div>
            <div className="flex gap-2">
              <button
                type="button"
                onClick={() => setConfirmInstant(false)}
                disabled={busy}
                className="h-7 border border-line bg-ink-850 px-3 text-[12px] tracking-[0.08em] text-muted hover:text-paper disabled:opacity-40"
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={() => void instantResult()}
                disabled={busy}
                className="h-7 border border-warn/50 bg-warn/15 px-3 text-[12px] font-semibold tracking-[0.08em] text-warn hover:bg-warn/25 disabled:opacity-40"
              >
                {busy ? "Simulating…" : "Confirm Instant Result"}
              </button>
            </div>
          </div>
        ) : null}
      </Panel>
    </div>
  );
}

function PreviewTeamHeader({
  side,
  align,
  formation,
  onNavigate,
}: {
  side: MatchPreviewSide;
  align: "home" | "away";
  formation: string;
  onNavigate: Navigate;
}) {
  return (
    <div
      className={cn(
        "flex min-w-0 items-center gap-2.5",
        align === "home" ? "justify-start text-left" : "justify-end text-right",
      )}
    >
      {align === "home" ? (
        <span className="flex shrink-0 items-center gap-2">
          <ClubBadge
            shortName={side.shortName}
            primaryColor={side.primaryColor}
            secondaryColor={side.secondaryColor}
            badgeShape={side.badgeShape}
            badgePattern={side.badgePattern}
            badgeMotif={side.badgeMotif}
            badgeEstablished={side.badgeEstablished}
            badgeText={side.badgeText}
            size="md"
            title={side.name}
          />
          <ClubKit
            primaryColor={side.primaryColor}
            secondaryColor={side.secondaryColor}
            pattern={side.homeKitPattern}
            size="sm"
            label={`${side.name} kit`}
          />
        </span>
      ) : null}
      <div className="min-w-0">
        <EntityLink
          kind="club"
          id={side.clubId}
          label={side.name}
          onNavigate={onNavigate}
          className="block max-w-full truncate text-[15px] font-medium text-paper"
        />
        <p className="text-[12px] tracking-[0.1em] text-faint">
          {align === "home" ? "HOME" : "AWAY"} · {formation}
        </p>
        {side.manager ? (
          <div className="mt-1 max-w-[260px] text-[12px] leading-snug">
            <p className="truncate text-muted">
              <span className="text-faint">Manager · </span>
              {side.manager.name} · {side.manager.preferredIdentityLabel}
            </p>
            <p className="truncate text-emerald-300/90">
              You vs. {side.manager.name} ·{" "}
              {side.manager.headToHead
                ? `${side.manager.headToHead.wins}W ${side.manager.headToHead.draws}D ${side.manager.headToHead.losses}L`
                : "0W 0D 0L"}
            </p>
            {side.manager.protegeTag ? (
              <p className="mt-0.5 inline-flex h-[19px] max-w-full items-center truncate rounded border border-amber-400/35 bg-amber-400/10 px-1.5 text-[11px] font-semibold text-amber-300">
                {side.manager.protegeTag}
              </p>
            ) : null}
          </div>
        ) : null}
      </div>
      {align === "away" ? (
        <span className="flex shrink-0 items-center gap-2">
          <ClubKit
            primaryColor={side.primaryColor}
            secondaryColor={side.secondaryColor}
            pattern={side.homeKitPattern}
            size="sm"
            label={`${side.name} kit`}
          />
          <ClubBadge
            shortName={side.shortName}
            primaryColor={side.primaryColor}
            secondaryColor={side.secondaryColor}
            badgeShape={side.badgeShape}
            badgePattern={side.badgePattern}
            badgeMotif={side.badgeMotif}
            badgeEstablished={side.badgeEstablished}
            badgeText={side.badgeText}
            size="md"
            title={side.name}
          />
        </span>
      ) : null}
    </div>
  );
}

function XiPanel({
  side,
  eyebrow,
  onNavigate,
}: {
  side: MatchPreviewSide;
  eyebrow: string;
  onNavigate: Navigate;
}) {
  return (
    <Panel
      title={
        <span className="inline-flex min-w-0 items-center gap-1.5">
          <span>{eyebrow} ·</span>
          <EntityLink
            kind="club"
            id={side.clubId}
            label={side.name}
            onNavigate={onNavigate}
            className="truncate font-semibold"
          />
        </span>
      }
      right={<span className="text-[12px] tracking-[0.08em] text-faint">{side.formation}</span>}
      bodyClassName="p-0"
    >
      <div className="flex items-center gap-1.5 border-b border-line-soft bg-ink-900/40 px-2.5 py-1 text-[12px] tracking-[0.1em] text-faint">
        <span className="w-[30px] shrink-0">POS</span>
        <span className="min-w-0 flex-1">PLAYER</span>
        <span className="w-[92px] shrink-0 text-center">COND</span>
      </div>
      {side.xi.map((player, index) => (
        <XiPlayerRow
          key={player.id}
          player={player}
          assignedPosition={formationSlots(side.formation)[index]?.position}
          onNavigate={onNavigate}
        />
      ))}
    </Panel>
  );
}

function XiPlayerRow({
  player,
  assignedPosition,
  onNavigate,
}: {
  player: MatchPreviewPlayer;
  assignedPosition?: string;
  onNavigate: Navigate;
}) {
  return (
    <div className="flex h-[34px] items-center gap-1.5 border-b border-line-soft px-2.5 text-[13px] last:border-b-0">
      <PositionBadge
        code={player.position}
        group={player.positionGroup}
        className="min-w-[30px] shrink-0 px-0.5"
      />
      <AssignedSlotChip assigned={assignedPosition} natural={player.position} />
      <EntityLink
        kind="player"
        id={player.id}
        label={player.name}
        onNavigate={onNavigate}
        className="min-w-0 flex-1 truncate font-medium text-paper"
      />
      <ConditionBar value={Math.round(player.condition)} className="w-[92px] shrink-0" />
    </div>
  );
}

function AssignedSlotChip({ assigned, natural }: { assigned?: string; natural: string }) {
  if (!assigned || assigned === natural) return null;
  const fit = familiarity(assigned, natural);
  return (
    <span
      title={`Assigned slot: ${assigned} · natural position: ${natural}`}
      className={cn(
        "inline-flex h-[19px] min-w-[34px] shrink-0 items-center justify-center rounded border px-1 text-[11px] font-semibold tabnum",
        fit === "accomplished"
          ? "border-amber-400/35 bg-amber-400/10 text-amber-300"
          : "border-red-400/35 bg-red-400/10 text-red-300",
      )}
    >
      → {assigned}
    </span>
  );
}

function UserXiPanel({
  side,
  starters,
  bench,
  enemyIntent,
  tactics,
  modified,
  selectedSwap,
  onSelect,
  onTacticsChange,
  onReset,
  onNavigate,
}: {
  side: MatchPreviewSide;
  starters: MatchPreviewPlayer[];
  bench: MatchPreviewPlayer[];
  enemyIntent: EnemyIntent[];
  tactics: JitTactics;
  modified: boolean;
  selectedSwap: SwapSelection | null;
  onSelect: (playerId: number, starter: boolean) => void;
  onTacticsChange: (patch: Partial<JitTactics>) => void;
  onReset: () => void;
  onNavigate: Navigate;
}) {
  const selectedName = selectedSwap
    ? [...starters, ...bench].find((player) => player.id === selectedSwap.id)?.name
    : null;
  return (
    <Panel
      title={
        <span className="inline-flex min-w-0 items-center gap-1.5">
          <span>Your XI ·</span>
          <EntityLink
            kind="club"
            id={side.clubId}
            label={side.name}
            onNavigate={onNavigate}
            className="truncate font-semibold"
          />
        </span>
      }
      className="border-mint/25"
      right={
        <div className="flex items-center gap-2">
          <span
            title="Lineup and tactics changes here apply only to this match"
            className={cn(
              "inline-flex h-[22px] items-center rounded border px-2 text-[12px] font-semibold",
              modified
                ? "border-amber-400/40 bg-amber-400/10 text-amber-300"
                : "border-line bg-ink-900 text-muted",
            )}
          >
            Match-only adjustments
          </span>
          {modified ? (
            <button
              type="button"
              onClick={onReset}
              className="h-[26px] border border-line bg-ink-850 px-2 text-[12px] tracking-[0.04em] text-muted hover:border-mint/40 hover:text-mint"
            >
              Reset to Default
            </button>
          ) : null}
        </div>
      }
      bodyClassName="p-0"
    >
      {enemyIntent.length > 0 ? (
        <div className="border-b border-line-soft bg-ink-900/50 px-2 py-2">
          <div className="mb-1.5 flex items-center gap-2">
            <span className="text-[10px] font-semibold uppercase tracking-[0.14em] text-faint">
              Enemy Intent
            </span>
            <span className="text-[11px] text-faint">Read the opponent before kick-off</span>
          </div>
          <div className="grid gap-1.5 sm:grid-cols-2 xl:grid-cols-3">
            {enemyIntent.slice(0, 3).map((intent) => (
              <div
                key={intent.kind}
                className={cn(
                  "rounded-md border px-2 py-1.5",
                  intent.tone === "danger"
                    ? "border-red-400/35 bg-red-400/[0.06]"
                    : intent.tone === "opportunity"
                      ? "border-emerald-400/35 bg-emerald-400/[0.06]"
                      : "border-steel-400/30 bg-steel-400/[0.05]",
                )}
              >
                <p
                  className={cn(
                    "text-[12px] font-semibold uppercase tracking-[0.06em]",
                    intent.tone === "danger"
                      ? "text-red-200"
                      : intent.tone === "opportunity"
                        ? "text-emerald-200"
                        : "text-steel-200",
                  )}
                >
                  {intent.title}
                </p>
                <p className="mt-0.5 text-[12px] leading-snug text-muted">{intent.note}</p>
              </div>
            ))}
          </div>
        </div>
      ) : null}
      <div className="grid gap-2 border-b border-line-soft bg-ink-900/40 p-2 sm:grid-cols-2 xl:grid-cols-5">
        <JitSelect
          label="Formation"
          value={tactics.formation}
          options={FORMATIONS.map((value) => ({ value, label: value }))}
          onChange={(value) => onTacticsChange({ formation: value })}
        />
        <JitSelect
          label="Mentality"
          value={tactics.mentality}
          options={MENTALITIES}
          onChange={(value) => onTacticsChange({ mentality: value })}
        />
        <JitSelect
          label="Passing"
          value={tactics.passing}
          options={PASSING}
          onChange={(value) => onTacticsChange({ passing: value })}
        />
        <JitSelect
          label="Pressing"
          value={tactics.pressing}
          options={PRESSING}
          onChange={(value) => onTacticsChange({ pressing: value })}
        />
        <JitSelect
          label="Marking"
          title="Zonal: holds shape vs. Short passing · Mixed: balanced zonal base with key-runner tracking · Man-Marking: disrupts Direct play & runners, higher stamina & card risk"
          value={tactics.marking}
          options={MARKING}
          onChange={(value) => onTacticsChange({ marking: value })}
        />
      </div>

      {selectedSwap ? (
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-amber-400/40 bg-amber-400/12 px-2.5 py-2 text-[13px]">
          <p className="min-w-0 text-amber-200">
            Selected:{" "}
            {selectedName ? (
              <EntityLink
                kind="player"
                id={selectedSwap.id}
                label={selectedName}
                onNavigate={onNavigate}
                className="font-semibold text-amber-100"
              />
            ) : (
              <span className="font-semibold">Player</span>
            )}{" "}
            ({selectedSwap.starter ? "starter" : "bench"}) — click a{" "}
            {selectedSwap.starter ? "bench/reserve player" : "starter"} to swap.
          </p>
          <button
            type="button"
            onClick={() => onSelect(selectedSwap.id, selectedSwap.starter)}
            className="h-7 border border-amber-400/55 bg-ink-900/60 px-2.5 text-[12px] font-semibold text-amber-200 hover:bg-amber-400/20"
          >
            Cancel
          </button>
        </div>
      ) : (
        <p className="border-b border-line-soft px-2.5 py-1.5 text-[12px] text-muted">
          Click a starter, then a bench or reserve player to swap. Adjustments apply only to this
          match.
        </p>
      )}

      <div className="grid gap-2 p-2 md:grid-cols-2">
        <div className="min-w-0 overflow-hidden rounded-md border border-line/70">
          <div className="flex items-center justify-between border-b border-line bg-ink-900/60 px-2.5 py-1.5 text-[12px] font-semibold uppercase tracking-[0.1em] text-mint">
            <span>Starting XI</span>
            <span className="tabnum text-faint">{starters.length}</span>
          </div>
          {starters.map((player, index) => (
            <SwapPlayerRow
              key={player.id}
              player={player}
              assignedPosition={formationSlots(tactics.formation)[index]?.position}
              selected={selectedSwap?.starter === true && selectedSwap.id === player.id}
              eligible={selectedSwap?.starter === false}
              onClick={() => onSelect(player.id, true)}
              onNavigate={onNavigate}
            />
          ))}
        </div>

        <div className="min-w-0 overflow-hidden rounded-md border border-line/70">
          <div className="flex items-center justify-between border-b border-line bg-ink-900/60 px-2.5 py-1.5 text-[12px] font-semibold uppercase tracking-[0.1em] text-faint">
            <span>Bench &amp; Reserves</span>
            <span className="tabnum">{bench.length}</span>
          </div>
          {bench.length === 0 ? (
            <p className="px-2.5 py-2 text-[13px] text-muted">No other players available.</p>
          ) : (
            bench.map((player) => (
              <SwapPlayerRow
                key={player.id}
                player={player}
                selected={selectedSwap?.starter === false && selectedSwap.id === player.id}
                eligible={selectedSwap?.starter === true && !player.injured}
                onClick={() => onSelect(player.id, false)}
                onNavigate={onNavigate}
              />
            ))
          )}
        </div>
      </div>
    </Panel>
  );
}

function JitSelect({
  label,
  title,
  value,
  options,
  onChange,
}: {
  label: string;
  title?: string;
  value: string;
  options: Array<{ value: string; label: string }>;
  onChange: (value: string) => void;
}) {
  return (
    <label title={title} className="flex min-w-0 flex-col gap-1 text-[12px] text-faint">
      <span className="uppercase tracking-[0.08em]">{label}</span>
      <select
        value={value}
        onChange={(event) => onChange(event.target.value)}
        className="h-8 min-w-0 rounded border border-line bg-ink-950 px-2 text-[13px] text-paper outline-none focus:border-mint/50"
      >
        {options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
    </label>
  );
}

function SwapPlayerRow({
  player,
  assignedPosition,
  selected,
  eligible,
  onClick,
  onNavigate,
}: {
  player: MatchPreviewPlayer;
  assignedPosition?: string;
  selected: boolean;
  eligible: boolean;
  onClick: () => void;
  onNavigate: Navigate;
}) {
  return (
    <div
      role="button"
      tabIndex={player.injured ? -1 : 0}
      onClick={() => {
        if (!player.injured) onClick();
      }}
      onKeyDown={(event) => {
        if (!player.injured && (event.key === "Enter" || event.key === " ")) {
          event.preventDefault();
          onClick();
        }
      }}
      title={`${player.name} · ${player.position}${player.injured ? " · injured" : ""}`}
      className={cn(
        "flex h-[38px] w-full items-center gap-1.5 border-b border-line-soft px-2.5 text-left text-[13px] last:border-b-0 transition-colors",
        player.injured && "cursor-not-allowed opacity-45",
        selected
          ? "bg-amber-400/16 shadow-[inset_2px_0_0_#fbbf24]"
          : eligible
            ? "bg-mint/[0.06] hover:bg-mint/12"
            : "hover:bg-ink-800/60",
      )}
    >
      <PositionBadge
        code={player.position}
        group={player.positionGroup}
        className="min-w-[30px] shrink-0 px-0.5"
      />
      <AssignedSlotChip assigned={assignedPosition} natural={player.position} />
      <span className={cn("min-w-0 flex-1 truncate font-medium", selected ? "text-amber-100" : "text-paper")}>
        <EntityLink
          kind="player"
          id={player.id}
          label={player.name}
          onNavigate={onNavigate}
          className={selected ? "font-medium text-amber-100" : "font-medium text-paper"}
        />
        {player.injured ? <span className="ml-1.5 text-[12px] font-semibold text-red-300">INJ</span> : null}
      </span>
      <span className="hidden shrink-0 text-[12px] uppercase tracking-[0.06em] text-faint sm:inline">
        {player.position}
      </span>
      <ConditionBar
        value={Math.round(player.condition)}
        showValue
        className="shrink-0"
      />
    </div>
  );
}
