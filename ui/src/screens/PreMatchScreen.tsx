import { useEffect, useState } from "react";

import { commands } from "../bindings";
import {
  ConditionBar,
  Crest,
  ErrorBlock,
  FormPills,
  LoadingBlock,
  Panel,
  PositionBadge,
  type Navigate,
} from "../components/ui";
import { cn, formatDate, ordinal } from "../lib/format";
import type { MatchPreview, MatchPreviewPlayer, MatchPreviewSide } from "../lib/models";

/**
 * The pre-match team sheet. Kick Off is the only action that starts the clock;
 * Instant Result hides behind an inline confirmation so a stray click cannot
 * skip the match.
 */
export function PreMatchScreen({
  fixtureId,
  onNavigate,
  onFinished,
}: {
  fixtureId: number;
  onNavigate: Navigate;
  onFinished: () => void;
}) {
  const [preview, setPreview] = useState<MatchPreview | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmInstant, setConfirmInstant] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setConfirmInstant(false);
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

  const kickOff = () => {
    if (!preview || busy) return;
    onNavigate({ kind: "live", fixtureId: preview.fixtureId });
  };

  const instantResult = async () => {
    if (!preview || busy) return;
    setBusy(true);
    setError(null);
    try {
      await commands.startLiveMatch(preview.fixtureId);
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

  if (loading && !preview) {
    return (
      <Panel title="Matchday" className="h-full">
        <LoadingBlock label="Building the team sheets" />
      </Panel>
    );
  }

  if (!preview) {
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
  const userSide = userIsHome ? preview.home : preview.away;

  return (
    <div className="flex h-full min-h-0 flex-col gap-2 overflow-y-auto pr-0.5">
      {error ? <ErrorBlock message={error} /> : null}

      <Panel bodyClassName="p-0">
        <div className="grid grid-cols-[1fr_auto_1fr] items-center gap-2 px-4 py-4">
          <PreviewTeamHeader side={preview.home} align="home" />
          <div className="flex min-w-[172px] flex-col items-center gap-1 text-center">
            <p className="text-[12px] font-semibold tracking-[0.2em] text-faint">
              PRE-MATCH · KICK OFF
            </p>
            <p className="text-2xl font-semibold tracking-[0.06em] text-paper">
              {preview.home.shortName}
              <span className="mx-2 text-faint">v</span>
              {preview.away.shortName}
            </p>
            <p className="text-[12px] tracking-[0.1em] text-muted">
              {preview.leagueName.toUpperCase()} · MATCHDAY {preview.matchday}
            </p>
            <p className="text-[12px] tabnum text-faint">
              {formatDate(preview.dateIso)} · {preview.venue}
            </p>
          </div>
          <PreviewTeamHeader side={preview.away} align="away" />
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

      <div className="grid gap-2 lg:grid-cols-2">
        <XiPanel
          side={preview.home}
          isUser={userIsHome}
          eyebrow={userIsHome ? "Your XI" : "Projected XI"}
          onAdjust={userIsHome ? () => onNavigate({ kind: "squad" }) : undefined}
        />
        <XiPanel
          side={preview.away}
          isUser={!userIsHome}
          eyebrow={!userIsHome ? "Your XI" : "Projected XI"}
          onAdjust={!userIsHome ? () => onNavigate({ kind: "squad" }) : undefined}
        />
      </div>

      <Panel bodyClassName="p-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="min-w-0">
            <p className="text-[12px] font-semibold tracking-[0.14em] text-paper">
              {userSide.name.toUpperCase()}
            </p>
            <p className="mt-0.5 text-[12px] leading-relaxed text-faint">
              {userSide.formation} · {userSide.xi.length} players projected · check condition before
              kick-off.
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
              onClick={kickOff}
              disabled={busy}
              className="h-9 border border-mint/60 bg-mint/15 px-5 text-[13px] font-bold tracking-[0.16em] text-mint hover:bg-mint/25 disabled:opacity-40"
            >
              KICK OFF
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
}: {
  side: MatchPreviewSide;
  align: "home" | "away";
}) {
  return (
    <div
      className={cn(
        "flex min-w-0 items-center gap-2.5",
        align === "home" ? "justify-start text-left" : "justify-end text-right",
      )}
    >
      {align === "home" ? (
        <Crest primary={side.primaryColor} secondary={side.secondaryColor} size={40} label={side.name} />
      ) : null}
      <div className="min-w-0">
        <p className="truncate text-[15px] font-medium text-paper">{side.name}</p>
        <p className="text-[12px] tracking-[0.1em] text-faint">
          {align === "home" ? "HOME" : "AWAY"} · {side.formation}
        </p>
      </div>
      {align === "away" ? (
        <Crest primary={side.primaryColor} secondary={side.secondaryColor} size={40} label={side.name} />
      ) : null}
    </div>
  );
}

function XiPanel({
  side,
  isUser,
  eyebrow,
  onAdjust,
}: {
  side: MatchPreviewSide;
  isUser: boolean;
  eyebrow: string;
  onAdjust?: () => void;
}) {
  return (
    <Panel
      title={`${eyebrow} · ${side.name}`}
      className={cn(isUser && "border-mint/25")}
      right={
        onAdjust ? (
          <button
            type="button"
            onClick={onAdjust}
            className="h-6 border border-line bg-ink-850 px-2 text-[12px] tracking-[0.08em] text-muted hover:border-mint/40 hover:text-mint"
          >
            Squad &amp; Tactics
          </button>
        ) : (
          <span className="text-[12px] tracking-[0.08em] text-faint">{side.formation}</span>
        )
      }
      bodyClassName="p-0"
    >
      <div className="flex items-center gap-1.5 border-b border-line-soft bg-ink-900/40 px-2.5 py-1 text-[12px] tracking-[0.1em] text-faint">
        <span className="w-[30px] shrink-0">POS</span>
        <span className="min-w-0 flex-1">PLAYER</span>
        <span className="w-[64px] shrink-0 text-center">COND</span>
      </div>
      {side.xi.map((player) => (
        <XiPlayerRow key={player.id} player={player} isUser={isUser} />
      ))}
    </Panel>
  );
}

function XiPlayerRow({ player, isUser }: { player: MatchPreviewPlayer; isUser: boolean }) {
  return (
    <div className="flex h-[28px] items-center gap-1.5 border-b border-line-soft px-2.5 text-[13px] last:border-b-0">
      <PositionBadge
        code={player.position}
        group={player.positionGroup}
        className="min-w-[30px] shrink-0 px-0.5"
      />
      <span className={cn("min-w-0 flex-1 truncate font-medium", isUser ? "text-paper" : "text-paper/90")}>
        {player.name}
      </span>
      <ConditionBar
        value={Math.round(player.condition)}
        showValue={false}
        className="w-[64px] shrink-0 justify-center"
      />
    </div>
  );
}
