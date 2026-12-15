import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { commands } from "../bindings";
import type { WorldSearchResult } from "../lib/models";
import type { Route } from "../lib/history";
import {
  CalendarIcon,
  CloseIcon,
  InboxIcon,
  MenuIcon,
  SearchIcon,
  SquadIcon,
  TableIcon,
  TransferIcon,
  WalletIcon,
} from "./icons";
import { Kbd, type Navigate } from "./ui";
import { cn } from "../lib/format";

type ActionItem = {
  key: string;
  label: string;
  detail: string;
  route: Route;
  icon: typeof InboxIcon;
};

const ACTIONS: ActionItem[] = [
  { key: "inbox", label: "Inbox", detail: "Board notes, match reports, and bids", route: { kind: "inbox" }, icon: InboxIcon },
  { key: "squad", label: "Squad & Tactics", detail: "Lineup, formation, and instructions", route: { kind: "squad" }, icon: SquadIcon },
  { key: "league", label: "League Table", detail: "Standings, form, and division leaders", route: { kind: "league" }, icon: TableIcon },
  { key: "fixtures", label: "Fixtures", detail: "My club schedule and league matchdays", route: { kind: "fixtures" }, icon: CalendarIcon },
  { key: "transfers", label: "Transfers", detail: "Player search, shortlist, transfer centre, and scouting", route: { kind: "search" }, icon: TransferIcon },
  { key: "club_identity", label: "Club Identity", detail: "Style map, alignment, perks, and history", route: { kind: "club_ops", tab: "identity" }, icon: WalletIcon },
  { key: "club_ops", label: "Club", detail: "Facilities, staff, and finances", route: { kind: "club_ops", tab: "facilities" }, icon: WalletIcon },
  { key: "menu", label: "Game Menu", detail: "Save, load, and export", route: { kind: "menu" }, icon: MenuIcon },
];

type PaletteEntry =
  | { type: "action"; key: string; action: ActionItem }
  | { type: "world"; key: string; result: WorldSearchResult };

export function CommandPalette({
  open,
  onClose,
  onNavigate,
}: {
  open: boolean;
  onClose: () => void;
  onNavigate: Navigate;
}) {
  const [query, setQuery] = useState("");
  const [world, setWorld] = useState<WorldSearchResult[]>([]);
  const [loading, setLoading] = useState(false);
  const [active, setActive] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const requestSeq = useRef(0);

  useEffect(() => {
    if (!open) return;
    setQuery("");
    setWorld([]);
    setActive(0);
    const timer = window.setTimeout(() => inputRef.current?.focus(), 10);
    return () => window.clearTimeout(timer);
  }, [open]);

  useEffect(() => {
    if (!open || query.trim() === "") {
      setWorld([]);
      setLoading(false);
      return;
    }
    const seq = ++requestSeq.current;
    setLoading(true);
    const timer = window.setTimeout(() => {
      void commands
        .searchWorld(query.trim(), 18)
        .then((next) => {
          if (seq !== requestSeq.current) return;
          setWorld(next);
          setActive(0);
        })
        .catch(() => {
          if (seq === requestSeq.current) setWorld([]);
        })
        .finally(() => {
          if (seq === requestSeq.current) setLoading(false);
        });
    }, 120);
    return () => window.clearTimeout(timer);
  }, [open, query]);

  const actions = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return ACTIONS;
    return ACTIONS.filter(
      (action) =>
        action.label.toLowerCase().includes(needle) ||
        action.detail.toLowerCase().includes(needle),
    );
  }, [query]);

  const entries = useMemo<PaletteEntry[]>(() => {
    const list: PaletteEntry[] = actions.map((action) => ({
      type: "action",
      key: `action-${action.key}`,
      action,
    }));
    for (const result of world) {
      list.push({ type: "world", key: `world-${result.kind}-${result.id}`, result });
    }
    return list;
  }, [actions, world]);

  useEffect(() => {
    if (!open) return;
    const key = entries[active]?.key;
    if (!key) return;
    document.getElementById(key)?.scrollIntoView({ block: "nearest" });
  }, [active, entries, open]);

  const activate = useCallback(
    (entry: PaletteEntry | undefined) => {
      if (!entry) return;
      onClose();
      if (entry.type === "action") {
        onNavigate(entry.action.route);
        return;
      }
      const result = entry.result;
      if (result.kind === "player") {
        onNavigate({ kind: "player", playerId: result.id });
      } else if (result.kind === "club") {
        onNavigate({ kind: "club", clubId: result.id });
      } else {
        onNavigate({ kind: "league", leagueId: result.id });
      }
    },
    [onClose, onNavigate],
  );

  if (!open) return null;

  return (
    <div
      className="backdrop-in fixed inset-0 z-[70] flex items-start justify-center bg-black/60 px-4 pt-[11vh] backdrop-blur-[2px]"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
      role="presentation"
    >
      <div
        className="palette-in flex max-h-[72dvh] w-full max-w-[640px] flex-col overflow-hidden rounded-xl border border-white/10 bg-ink-900 shadow-[0_30px_90px_rgba(0,0,0,0.65)]"
        role="dialog"
        aria-modal="true"
        aria-label="Command palette"
      >
        <div className="flex h-[54px] shrink-0 items-center gap-3 border-b border-line px-4">
          <SearchIcon size={18} className="shrink-0 text-faint" />
          <input
            ref={inputRef}
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setActive(0);
            }}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                event.preventDefault();
                onClose();
                return;
              }
              if (event.key === "ArrowDown") {
                event.preventDefault();
                setActive((value) => (entries.length === 0 ? 0 : (value + 1) % entries.length));
                return;
              }
              if (event.key === "ArrowUp") {
                event.preventDefault();
                setActive((value) =>
                  entries.length === 0 ? 0 : (value - 1 + entries.length) % entries.length,
                );
                return;
              }
              if (event.key === "Enter") {
                event.preventDefault();
                activate(entries[active]);
              }
            }}
            placeholder="Search players, clubs, leagues, or jump to a screen…"
            className="min-w-0 flex-1 bg-transparent text-[14px] text-paper outline-none placeholder:text-faint"
            aria-label="Search"
            aria-controls="command-results"
            aria-activedescendant={entries[active] ? entries[active].key : undefined}
          />
          <button
            type="button"
            onClick={onClose}
            className="inline-flex h-7 w-7 items-center justify-center rounded-md border border-line text-faint hover:bg-ink-800 hover:text-paper"
            aria-label="Close command palette"
          >
            <CloseIcon size={13} />
          </button>
        </div>

        <div id="command-results" className="min-h-0 flex-1 overflow-y-auto p-1.5">
          {entries.length === 0 ? (
            <div className="flex flex-col items-center justify-center gap-1 py-12 text-center">
              <p className="text-[13px] font-medium text-paper">No matches</p>
              <p className="text-[13px] text-muted">Try a player surname, club name, or division.</p>
            </div>
          ) : (
            <ul className="space-y-0.5">
              {entries.map((entry, index) => {
                const isAction = entry.type === "action";
                const previous = entries[index - 1];
                const section =
                  index === 0
                    ? isAction
                      ? "Screens"
                      : "World"
                    : isAction && previous?.type !== "action"
                      ? "Screens"
                      : !isAction && previous?.type === "action"
                        ? "World"
                        : null;
                const Icon = entry.type === "action" ? entry.action.icon : null;
                const actionItem = entry.type === "action" ? entry.action : null;
                const worldItem = entry.type === "world" ? entry.result : null;
                return (
                  <li key={entry.key}>
                    {section ? (
                      <p className="px-2.5 pb-1 pt-2 text-[12px] font-semibold uppercase tracking-[0.16em] text-faint">
                        {section}
                      </p>
                    ) : null}
                    <button
                      type="button"
                      id={entry.key}
                      onMouseEnter={() => setActive(index)}
                      onClick={() => activate(entry)}
                      className={cn(
                        "flex w-full items-center gap-3 rounded-lg px-2.5 py-2 text-left",
                        active === index ? "bg-ink-800" : "hover:bg-ink-850",
                      )}
                    >
                      <span
                        className={cn(
                          "flex h-7 w-7 shrink-0 items-center justify-center rounded-md border",
                          active === index
                            ? "border-emerald-400/30 bg-emerald-400/10 text-emerald-300"
                            : "border-line bg-ink-850 text-muted",
                        )}
                      >
                        {Icon ? (
                          <Icon size={14} />
                        ) : (
                          <span className="text-[12px] font-semibold">{worldItem?.badge}</span>
                        )}
                      </span>
                      <span className="min-w-0 flex-1">
                        <span className="block truncate text-[12px] text-paper">
                          {actionItem ? actionItem.label : worldItem?.label}
                        </span>
                        <span className="block truncate text-[13px] text-muted">
                          {actionItem ? actionItem.detail : worldItem?.sublabel}
                        </span>
                      </span>
                      {worldItem ? (
                        <span className="shrink-0 rounded border border-line bg-ink-800 px-1.5 py-0.5 text-[12px] uppercase tracking-[0.08em] text-faint">
                          {worldItem.kind}
                        </span>
                      ) : null}
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </div>

        <div className="flex h-9 shrink-0 items-center justify-between border-t border-line px-3 text-[13px] text-faint">
          <span className="flex items-center gap-3">
            <span className="flex items-center gap-1">
              <Kbd>↑</Kbd>
              <Kbd>↓</Kbd> navigate
            </span>
            <span className="flex items-center gap-1">
              <Kbd>↵</Kbd> open
            </span>
            <span className="flex items-center gap-1">
              <Kbd>esc</Kbd> close
            </span>
          </span>
          {loading ? <span>Searching…</span> : <span>{world.length} world results</span>}
        </div>
      </div>
    </div>
  );
}
