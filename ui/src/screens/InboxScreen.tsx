import { useState } from "react";

import type { InboxItem } from "../lib/models";
import { cn, formatDate } from "../lib/format";
import { EmptyState, EntityLink, LoadingBlock, Panel, type Navigate } from "../components/ui";

const KIND_LABEL: Record<InboxItem["kind"], string> = {
  match_report: "MATCH",
  league_roundup: "ROUND-UP",
  wonderkid_debut: "DEBUT",
  injury_report: "INJURY",
  board_update: "BOARD",
  transfer_bid: "TRANSFER",
  transfer_news: "TRANSFER",
  scouting_report: "SCOUT",
  season_review: "SEASON",
  season_awards: "AWARDS",
};

const KIND_TONE: Record<InboxItem["kind"], string> = {
  match_report: "border-mint/35 bg-mint/10 text-mint",
  league_roundup: "border-info/35 bg-info/10 text-info",
  wonderkid_debut: "border-gold/35 bg-gold/10 text-gold",
  injury_report: "border-danger/35 bg-danger/10 text-danger",
  board_update: "border-line bg-ink-800 text-muted",
  transfer_bid: "border-warn/35 bg-warn/10 text-warn",
  transfer_news: "border-warn/35 bg-warn/10 text-warn",
  scouting_report: "border-info/35 bg-info/10 text-info",
  season_review: "border-gold/35 bg-gold/10 text-gold",
  season_awards: "border-gold/35 bg-gold/10 text-gold",
};

export function InboxScreen({
  inbox,
  loading,
  unread,
  onNavigate,
  onMarkRead,
  onMarkAllRead,
}: {
  inbox: InboxItem[];
  loading: boolean;
  unread: number;
  onNavigate: Navigate;
  onMarkRead: (itemId: number) => void;
  onMarkAllRead: () => void;
}) {
  const [unreadOnly, setUnreadOnly] = useState(false);
  const visible = unreadOnly ? inbox.filter((item) => !item.read) : inbox;

  return (
    <div className="flex h-full min-h-0 flex-col gap-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h1 className="text-[13px] font-semibold tracking-[0.18em] text-paper">INBOX</h1>
          <p className="mt-0.5 text-[10px] text-faint">
            {inbox.length} stories · {unread} unread
          </p>
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => setUnreadOnly((value) => !value)}
            className={cn(
              "h-7 border px-2 text-[10px] tracking-[0.12em]",
              unreadOnly ? "segmented-active" : "segmented",
            )}
          >
            UNREAD ONLY
          </button>
          <button
            type="button"
            onClick={onMarkAllRead}
            disabled={unread === 0}
            className="h-7 border border-line bg-ink-850 px-2 text-[10px] tracking-[0.12em] text-muted hover:border-mint/40 hover:text-mint disabled:opacity-40"
          >
            MARK ALL READ
          </button>
        </div>
      </div>

      <Panel className="min-h-0 flex-1" bodyClassName="min-h-0 overflow-y-auto">
        {loading ? (
          <LoadingBlock label="FETCHING INBOX" />
        ) : visible.length === 0 ? (
          <EmptyState
            title={unreadOnly ? "NO UNREAD STORIES" : "THE INBOX IS EMPTY"}
            body={
              unreadOnly
                ? "Switch off the unread filter to see the archive."
                : "Press Continue. Match reports, injuries, board notes, and bids will land here."
            }
          />
        ) : (
          <ul className="divide-y divide-line-soft">
            {visible.map((item) => (
              <li key={item.id}>
                <article
                  className={cn(
                    "group cursor-pointer px-3 py-2.5 transition-colors hover:bg-mint/[0.035]",
                    !item.read && "bg-mint/[0.025]",
                  )}
                  onClick={() => {
                    if (!item.read) onMarkRead(item.id);
                  }}
                >
                  <div className="flex flex-wrap items-center gap-2">
                    <span
                      className={cn(
                        "inline-flex h-[18px] items-center border px-1.5 text-[9px] font-semibold tracking-[0.08em]",
                        KIND_TONE[item.kind],
                      )}
                    >
                      {KIND_LABEL[item.kind]}
                    </span>
                    <span className="text-[10px] tabnum text-faint">{formatDate(item.date)}</span>
                    {!item.read ? (
                      <span className="h-1.5 w-1.5 rounded-full bg-mint" title="Unread" />
                    ) : null}
                    <span className="ml-auto text-[9px] tracking-[0.12em] text-faint opacity-0 group-hover:opacity-100">
                      CLICK TO MARK READ
                    </span>
                  </div>
                  <h2
                    className={cn(
                      "mt-1.5 text-[13px] leading-snug",
                      item.read ? "text-muted" : "font-semibold text-paper",
                    )}
                  >
                    {item.headline}
                  </h2>
                  <div className="mt-1 space-y-0.5">
                    {item.body.map((line, index) => (
                      <p key={index} className="text-[11px] leading-relaxed text-faint">
                        {line}
                      </p>
                    ))}
                  </div>
                  {item.entities.length > 0 ? (
                    <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 border-t border-line-soft pt-2">
                      {item.entities.map((entity) => (
                        <span
                          key={`${entity.kind}-${entity.id}-${entity.label}`}
                          className="inline-flex items-center gap-1 text-[10px] text-faint"
                        >
                          <span className="text-[8px] tracking-[0.1em]">
                            {entity.kind === "match" ? "REPORT" : entity.kind.toUpperCase()}
                          </span>
                          <EntityLink
                            kind={entity.kind}
                            id={entity.id}
                            label={entity.label}
                            onNavigate={onNavigate}
                            className="text-[11px]"
                          />
                        </span>
                      ))}
                    </div>
                  ) : null}
                </article>
              </li>
            ))}
          </ul>
        )}
      </Panel>
    </div>
  );
}
