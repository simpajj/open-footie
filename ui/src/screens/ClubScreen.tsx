import { useEffect, useState } from "react";

import { commands } from "../bindings";
import type { ClubEditorRequest } from "../bindings";
import {
  ConditionBar,
  Crest,
  EntityLink,
  ErrorBlock,
  LoadingBlock,
  Metric,
  MoraleMeter,
  Panel,
  PencilButton,
  PositionBadge,
  type Navigate,
} from "../components/ui";
import { cn, formatDate, formatMoney, ratingClass } from "../lib/format";
import type { Club } from "../lib/models";

type ClubEditorState = {
  name: string;
  shortName: string;
  reputation: number;
  balance: number;
  wageBudget: number;
  stadiumName: string;
  stadiumCapacity: number;
  primaryColor: string;
  secondaryColor: string;
};

function clubEditorState(club: Club): ClubEditorState {
  return {
    name: club.name,
    shortName: club.shortName,
    reputation: club.reputation,
    balance: club.balance,
    wageBudget: club.wageBudget,
    stadiumName: club.stadiumName,
    stadiumCapacity: club.stadiumCapacity,
    primaryColor: club.primaryColor,
    secondaryColor: club.secondaryColor,
  };
}

export function ClubScreen({
  clubId,
  editorEnabled,
  onNavigate,
  onClubUpdated,
}: {
  clubId: number;
  editorEnabled: boolean;
  onNavigate: Navigate;
  onClubUpdated: () => void;
}) {
  const [club, setClub] = useState<Club | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [editor, setEditor] = useState<ClubEditorState | null>(null);
  const [editorOpen, setEditorOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setClub(null);
    void commands
      .getClub(clubId)
      .then((next) => {
        if (!cancelled) {
          setClub(next);
          setEditor(clubEditorState(next));
        }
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

  if (loading) {
    return (
      <Panel title="CLUB" className="h-full">
        <LoadingBlock label="LOADING CLUB" />
      </Panel>
    );
  }

  if (error || !club) {
    return (
      <Panel title="CLUB" className="h-full">
        <div className="p-3">
          <ErrorBlock message={error ?? "Club not found."} />
        </div>
      </Panel>
    );
  }

  const starters = new Set(club.players.filter((player) => player.starter).map((player) => player.id));

  const saveEditor = async () => {
    if (!editor) return;
    setSaving(true);
    setSaveError(null);
    try {
      const request: ClubEditorRequest = { clubId, ...editor };
      const next = await commands.updateClub(request);
      setClub(next);
      setEditor(clubEditorState(next));
      onClubUpdated();
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="flex h-full min-h-0 flex-col gap-2 overflow-y-auto pr-0.5">
      <div className="flex flex-wrap items-center justify-between gap-3 border border-line bg-ink-900 px-3 py-2.5">
        <div className="flex min-w-0 items-center gap-3">
          <Crest
            primary={club.primaryColor}
            secondary={club.secondaryColor}
            size={48}
            label={club.name}
          />
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <h1 className="truncate text-lg font-semibold text-paper">{club.name}</h1>
              {club.isUserClub ? (
                <span className="inline-flex h-[17px] items-center border border-mint/40 bg-mint/10 px-1.5 text-[8px] font-semibold tracking-[0.1em] text-mint">
                  YOUR CLUB
                </span>
              ) : null}
            </div>
            <p className="mt-0.5 text-[10px] text-faint">
              {club.nation} · {club.leagueName} ·{" "}
              {club.leaguePosition ? `position ${club.leaguePosition}` : "unplaced"} · reputation{" "}
              {club.reputation}/20
            </p>
          </div>
        </div>
        <div className="flex items-center gap-2">
          {editorEnabled ? (
            <PencilButton
              label={editorOpen ? "Close editor" : "Edit club"}
              active={editorOpen}
              onClick={() => setEditorOpen((value) => !value)}
            />
          ) : null}
          <button
            type="button"
            onClick={() => onNavigate({ kind: "fixtures" })}
            className="h-7 border border-line bg-ink-850 px-2.5 text-[10px] tracking-[0.08em] text-muted hover:border-mint/40 hover:text-mint"
          >
            FIXTURES
          </button>
          <button
            type="button"
            onClick={() => onNavigate({ kind: "league" })}
            className="h-7 border border-line bg-ink-850 px-2.5 text-[10px] tracking-[0.08em] text-muted hover:border-mint/40 hover:text-mint"
          >
            LEAGUE TABLE
          </button>
        </div>
      </div>

      <div className="grid grid-cols-2 border border-line bg-ink-900 md:grid-cols-3 xl:grid-cols-6">
        <Metric label="BALANCE" value={formatMoney(club.balance)} tone="text-mint" className="border-b border-r border-line-soft" />
        <Metric label="SQUAD VALUE" value={formatMoney(club.squadValue)} tone="text-gold" className="border-b border-r border-line-soft" />
        <Metric label="WEEKLY WAGES" value={formatMoney(club.weeklyWageSpend)} className="border-b border-r border-line-soft" />
        <Metric label="WAGE BUDGET" value={formatMoney(club.wageBudget)} className="border-b border-r border-line-soft" />
        <Metric label="AVG AGE" value={(club.averageAge ?? 0).toFixed(1)} className="border-b border-r border-line-soft" />
        <Metric label="STADIUM" value={club.stadiumCapacity.toLocaleString("en-GB")} hint={club.stadiumName} className="border-b border-line-soft" />
      </div>

      {editorEnabled && editor && editorOpen ? (
        <Panel
          title="IN-GAME EDITOR · CLUB"
          right={<span className="text-[9px] tracking-[0.12em] text-gold">TRANSACTIONAL SQLITE WRITE</span>}
          bodyClassName="flex flex-col gap-2 p-2.5"
        >
          {saveError ? <ErrorBlock message={saveError} /> : null}
          <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint">
              CLUB NAME
              <input
                value={editor.name}
                onChange={(event) =>
                  setEditor((current) => (current ? { ...current, name: event.target.value } : current))
                }
                className="h-7 border border-line bg-ink-950 px-2 text-[11px] tracking-normal text-paper outline-none focus:border-gold/50"
              />
            </label>
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint">
              SHORT NAME
              <input
                value={editor.shortName}
                maxLength={5}
                onChange={(event) =>
                  setEditor((current) => (current ? { ...current, shortName: event.target.value } : current))
                }
                className="h-7 border border-line bg-ink-950 px-2 text-[11px] tracking-normal text-paper outline-none focus:border-gold/50"
              />
            </label>
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint">
              REPUTATION (1-20)
              <input
                type="number"
                min={1}
                max={20}
                value={editor.reputation}
                onChange={(event) =>
                  setEditor((current) => (current ? { ...current, reputation: Number(event.target.value) } : current))
                }
                className="h-7 border border-line bg-ink-950 px-2 text-right tabnum text-[11px] text-paper outline-none focus:border-gold/50"
              />
            </label>
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint">
              BALANCE
              <input
                type="number"
                min={0}
                value={editor.balance}
                onChange={(event) =>
                  setEditor((current) => (current ? { ...current, balance: Number(event.target.value) } : current))
                }
                className="h-7 border border-line bg-ink-950 px-2 text-right tabnum text-[11px] text-paper outline-none focus:border-gold/50"
              />
            </label>
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint">
              WEEKLY WAGE BUDGET
              <input
                type="number"
                min={1}
                value={editor.wageBudget}
                onChange={(event) =>
                  setEditor((current) => (current ? { ...current, wageBudget: Number(event.target.value) } : current))
                }
                className="h-7 border border-line bg-ink-950 px-2 text-right tabnum text-[11px] text-paper outline-none focus:border-gold/50"
              />
            </label>
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint">
              STADIUM NAME
              <input
                value={editor.stadiumName}
                onChange={(event) =>
                  setEditor((current) => (current ? { ...current, stadiumName: event.target.value } : current))
                }
                className="h-7 border border-line bg-ink-950 px-2 text-[11px] tracking-normal text-paper outline-none focus:border-gold/50"
              />
            </label>
            <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint">
              CAPACITY
              <input
                type="number"
                min={1}
                value={editor.stadiumCapacity}
                onChange={(event) =>
                  setEditor((current) => (current ? { ...current, stadiumCapacity: Number(event.target.value) } : current))
                }
                className="h-7 border border-line bg-ink-950 px-2 text-right tabnum text-[11px] text-paper outline-none focus:border-gold/50"
              />
            </label>
            <div className="grid grid-cols-2 gap-2">
              <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint">
                PRIMARY
                <span className="flex items-center gap-1">
                  <input
                    type="color"
                    value={editor.primaryColor}
                    onChange={(event) =>
                      setEditor((current) => (current ? { ...current, primaryColor: event.target.value.toUpperCase() } : current))
                    }
                    className="h-7 w-7 border border-line bg-ink-950 p-0.5"
                  />
                  <input
                    value={editor.primaryColor}
                    onChange={(event) =>
                      setEditor((current) => (current ? { ...current, primaryColor: event.target.value } : current))
                    }
                    className="h-7 min-w-0 flex-1 border border-line bg-ink-950 px-1 text-[10px] tabnum text-paper outline-none focus:border-gold/50"
                  />
                </span>
              </label>
              <label className="flex flex-col gap-1 text-[9px] tracking-[0.1em] text-faint">
                SECONDARY
                <span className="flex items-center gap-1">
                  <input
                    type="color"
                    value={editor.secondaryColor}
                    onChange={(event) =>
                      setEditor((current) => (current ? { ...current, secondaryColor: event.target.value.toUpperCase() } : current))
                    }
                    className="h-7 w-7 border border-line bg-ink-950 p-0.5"
                  />
                  <input
                    value={editor.secondaryColor}
                    onChange={(event) =>
                      setEditor((current) => (current ? { ...current, secondaryColor: event.target.value } : current))
                    }
                    className="h-7 min-w-0 flex-1 border border-line bg-ink-950 px-1 text-[10px] tabnum text-paper outline-none focus:border-gold/50"
                  />
                </span>
              </label>
            </div>
          </div>
          <div className="flex flex-wrap items-center justify-between gap-2 border-t border-line-soft pt-2">
            <p className="text-[9px] leading-relaxed text-faint">
              Balance is the club&apos;s spendable cash. The schema has no separate transfer-budget column.
              Colours must be #RRGGBB; names must not be blank.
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

      <Panel
        title={`SQUAD · ${club.players.length}`}
        right={<span className="text-[9px] text-faint">{club.leagueName.toUpperCase()}</span>}
        className="min-h-0"
        bodyClassName="overflow-auto"
      >
        <table className="w-full min-w-[900px] border-collapse text-left text-[11px]">
          <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
            <tr>
              <th className="h-8 w-10 px-2 text-center text-[9px] font-medium tracking-[0.12em] text-faint">#</th>
              <th className="h-8 px-2 text-[9px] font-medium tracking-[0.12em] text-faint">PLAYER</th>
              <th className="h-8 px-2 text-center text-[9px] font-medium tracking-[0.12em] text-faint">POS</th>
              <th className="h-8 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">AGE</th>
              <th className="h-8 px-2 text-[9px] font-medium tracking-[0.12em] text-faint">CONDITION</th>
              <th className="h-8 px-2 text-center text-[9px] font-medium tracking-[0.12em] text-faint">MORALE</th>
              <th className="h-8 px-2 text-center text-[9px] font-medium tracking-[0.12em] text-faint">FORM</th>
              <th className="h-8 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">APPS</th>
              <th className="h-8 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">GLS</th>
              <th className="h-8 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">RAT</th>
              <th className="h-8 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">VALUE</th>
              <th className="h-8 px-2 text-right text-[9px] font-medium tracking-[0.12em] text-faint">CONTRACT</th>
            </tr>
          </thead>
          <tbody>
            {club.players.map((player) => (
              <tr
                key={player.id}
                className={cn(
                  "h-[30px] cursor-pointer border-b border-line-soft/60 hover:bg-mint/[0.045]",
                  starters.has(player.id) && "bg-mint/[0.03]",
                )}
                onClick={() => onNavigate({ kind: "player", playerId: player.id })}
              >
                <td className={cn("px-2 text-center text-[10px] tabnum", starters.has(player.id) ? "border-l-2 border-l-mint text-mint" : "text-faint")}>
                  {player.squadNumber ?? "—"}
                </td>
                <td className="max-w-52 px-2">
                  <EntityLink
                    kind="player"
                    id={player.id}
                    label={player.name}
                    onNavigate={onNavigate}
                    className="block truncate"
                  />
                </td>
                <td className="px-2 text-center">
                  <PositionBadge code={player.position} group={player.positionGroup} />
                </td>
                <td className="px-2 text-right tabnum text-muted">{player.age}</td>
                <td className="px-2">
                  <ConditionBar value={player.fitness} />
                </td>
                <td className="px-2 text-center">
                  <MoraleMeter value={player.morale} />
                </td>
                <td className="px-2 text-center tabnum text-muted">{player.form}</td>
                <td className="px-2 text-right tabnum text-muted">{player.apps}</td>
                <td className="px-2 text-right tabnum text-paper">{player.goals}</td>
                <td className={cn("px-2 text-right tabnum", ratingClass(player.averageRating ?? 0))}>
                  {player.averageRating && player.averageRating > 0 ? player.averageRating.toFixed(2) : "—"}
                </td>
                <td className="px-2 text-right tabnum text-gold">{formatMoney(player.value)}</td>
                <td className="px-2 text-right text-[10px] tabnum text-faint">
                  {formatDate(player.contractExpires)}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </Panel>
    </div>
  );
}
