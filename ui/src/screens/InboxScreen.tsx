import { useEffect, useMemo, useState } from "react";

import { commands } from "../bindings";
import { ClubBadge } from "../components/ClubBadge";
import { cn, formatDate } from "../lib/format";
import type { InboxItem } from "../lib/models";
import {
  CheckIcon,
  InboxIcon,
  TransferIcon,
  WalletIcon,
  SquadIcon,
  CalendarIcon,
  TrophyIcon,
  AlertIcon,
} from "../components/icons";
import {
  Badge,
  EmptyState,
  EntityLink,
  LinkifiedText,
  LoadingBlock,
  Panel,
  type Navigate,
} from "../components/ui";

type Category = "all" | "board" | "match" | "transfer" | "injury" | "scout" | "season";

const CATEGORY_LABEL: Record<Category, string> = {
  all: "All",
  board: "Board",
  match: "Match",
  transfer: "Transfer",
  injury: "Injury",
  scout: "Scout",
  season: "Season",
};

const KIND_LABEL: Record<InboxItem["kind"], string> = {
  match_report: "Match report",
  league_roundup: "Round-up",
  wonderkid_debut: "Debut",
  injury_report: "Injury",
  board_update: "Board",
  transfer_bid: "Bid",
  transfer_news: "Transfer",
  scouting_report: "Scout",
  season_review: "Season",
  season_awards: "Awards",
  monthly_awards: "Awards",
  facility_update: "Facility",
  academy_update: "Academy",
  staff_news: "Staff",
  identity_review: "Identity",
  sponsor_offer: "Sponsor",
  cup_roundup: "Cup",
  club_record: "Record",
  match_milestones: "Milestones",
  matchday_preview: "Matchday",
  player_development: "Development",
  manager_news: "Manager",
  world_news: "World",
  iconic_number: "Heritage",
  job_offer: "Job offer",
  tactical_trend: "Tactical trend",
  federation_directive: "Federation",
  board_chapter_offer: "Board chapter",
};

const KIND_TONE: Record<InboxItem["kind"], "neutral" | "emerald" | "amber" | "red" | "sky" | "orange"> = {
  match_report: "emerald",
  league_roundup: "sky",
  wonderkid_debut: "amber",
  injury_report: "red",
  board_update: "neutral",
  transfer_bid: "amber",
  transfer_news: "orange",
  scouting_report: "sky",
  season_review: "neutral",
  season_awards: "amber",
  monthly_awards: "amber",
  facility_update: "sky",
  academy_update: "emerald",
  staff_news: "neutral",
  identity_review: "emerald",
  sponsor_offer: "amber",
  cup_roundup: "sky",
  club_record: "amber",
  match_milestones: "amber",
  matchday_preview: "sky",
  player_development: "emerald",
  manager_news: "amber",
  world_news: "orange",
  iconic_number: "amber",
  job_offer: "amber",
  tactical_trend: "sky",
  federation_directive: "amber",
  board_chapter_offer: "amber",
};

function isTypingTarget(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLSelectElement ||
    (target instanceof HTMLElement && target.isContentEditable)
  );
}

function categoryOf(kind: InboxItem["kind"]): Category {
  switch (kind) {
    case "board_update":
      return "board";
    case "match_report":
    case "league_roundup":
    case "match_milestones":
    case "matchday_preview":
      return "match";
    case "transfer_bid":
    case "transfer_news":
      return "transfer";
    case "injury_report":
      return "injury";
    case "scouting_report":
    case "wonderkid_debut":
      return "scout";
    case "season_review":
    case "season_awards":
    case "monthly_awards":
      return "season";
    case "facility_update":
    case "academy_update":
    case "staff_news":
      return "board";
    case "identity_review":
    case "player_development":
      return "board";
    case "sponsor_offer":
      return "board";
    case "cup_roundup":
      return "match";
    case "club_record":
      return "board";
    case "manager_news":
    case "world_news":
    case "iconic_number":
    case "job_offer":
    case "tactical_trend":
    case "federation_directive":
    case "board_chapter_offer":
      return "board";
  }
}

function actionFor(item: InboxItem, onNavigate: Navigate) {
  const player = item.entities.find((entity) => entity.kind === "player");
  const match = item.entities.find((entity) => entity.kind === "match");
  const club = item.entities.find((entity) => entity.kind === "club");
  const category = categoryOf(item.kind);
  if (item.kind === "matchday_preview" && match) {
    return {
      label: "Open pre-match",
      icon: CalendarIcon,
      run: () => onNavigate({ kind: "pre_match", fixtureId: match.id }),
    };
  }
  if (item.kind === "club_record") {
    if (player) {
      return {
        label: "Open player profile",
        icon: SquadIcon,
        run: () => onNavigate({ kind: "player", playerId: player.id }),
      };
    }
    if (club) {
      return {
        label: "Open club",
        icon: WalletIcon,
        run: () => onNavigate({ kind: "club", clubId: club.id }),
      };
    }
  }
  if (category === "transfer") {
    return {
      label: "Open Transfer Centre",
      icon: TransferIcon,
      run: () => onNavigate({ kind: "search", tab: "centre" }),
    };
  }
  if (category === "match") {
    return match
      ? {
          label: "Open match report",
          icon: CalendarIcon,
          run: () => onNavigate({ kind: "match", fixtureId: match.id }),
        }
      : {
          label: "View fixtures",
          icon: CalendarIcon,
          run: () => onNavigate({ kind: "fixtures" }),
        };
  }
  if (item.kind === "iconic_number" && club) {
    return {
      label: "Open club history",
      icon: WalletIcon,
      run: () => onNavigate({ kind: "club", clubId: club.id, tab: "museum" }),
    };
  }
  if (item.kind === "job_offer" && club) {
    return {
      label: "Open club",
      icon: WalletIcon,
      run: () => onNavigate({ kind: "club", clubId: club.id }),
    };
  }
  if (item.kind === "identity_review") {
    return {
      label: "Open club identity",
      icon: WalletIcon,
      run: () => onNavigate({ kind: "club_ops", tab: "identity" }),
    };
  }
  if (item.kind === "sponsor_offer") {
    return {
      label: "Review sponsor offers",
      icon: WalletIcon,
      run: () => onNavigate({ kind: "club_ops", tab: "finances" }),
    };
  }
  if (item.kind === "board_chapter_offer") {
    return {
      label: "Open club overview",
      icon: WalletIcon,
      run: () => onNavigate({ kind: "club", clubId: club?.id ?? 0 }),
    };
  }
  if (item.kind === "manager_news" || item.kind === "world_news") {
    if (club) {
      return {
        label: "Open club",
        icon: WalletIcon,
        run: () => onNavigate({ kind: "club", clubId: club.id }),
      };
    }
    return {
      label: "Open inbox",
      icon: InboxIcon,
      run: () => undefined,
    };
  }
  if (category === "board") {
    return {
      label: "View club finances",
      icon: WalletIcon,
      run: () => onNavigate({ kind: "club_ops", tab: "finances" }),
    };
  }
  if (category === "injury") {
    return { label: "Open squad", icon: SquadIcon, run: () => onNavigate({ kind: "squad" }) };
  }
  if (category === "season") {
    return {
      label: "View league table",
      icon: TrophyIcon,
      run: () => onNavigate({ kind: "league" }),
    };
  }
  return player
    ? {
        label: "Open player profile",
        icon: SquadIcon,
        run: () => onNavigate({ kind: "player", playerId: player.id }),
      }
    : { label: "Open squad", icon: SquadIcon, run: () => onNavigate({ kind: "squad" }) };
}

export function InboxScreen({
  inbox,
  loading,
  unread,
  onNavigate,
  onMarkRead,
  onMarkAllRead,
  onChapterSelected,
}: {
  inbox: InboxItem[];
  loading: boolean;
  unread: number;
  onNavigate: Navigate;
  onMarkRead: (itemId: number) => void;
  onMarkAllRead: () => void;
  onChapterSelected?: () => void;
}) {
  const [category, setCategory] = useState<Category>("all");
  const [unreadOnly, setUnreadOnly] = useState(false);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [chapterState, setChapterState] = useState<
    Awaited<ReturnType<typeof commands.getBoardChapters>> | null
  >(null);
  const [chapterBusy, setChapterBusy] = useState<string | null>(null);

  const counts = useMemo(() => {
    const result: Record<Category, number> = {
      all: inbox.length,
      board: 0,
      match: 0,
      transfer: 0,
      injury: 0,
      scout: 0,
      season: 0,
    };
    for (const item of inbox) {
      result[categoryOf(item.kind)] += 1;
    }
    return result;
  }, [inbox]);

  const visible = useMemo(() => {
    return inbox.filter((item) => {
      if (unreadOnly && item.read) return false;
      if (category !== "all" && categoryOf(item.kind) !== category) return false;
      return true;
    });
  }, [inbox, category, unreadOnly]);

  useEffect(() => {
    if (visible.length === 0) {
      setSelectedId(null);
      return;
    }
    if (!visible.some((item) => item.id === selectedId)) {
      // The list is newest-first. Open the earliest unread story (the bottom
      // unread row) so a backlog is read from the start instead of the latest.
      const firstUnread = [...visible].reverse().find((item) => !item.read);
      const first = firstUnread ?? visible[0];
      setSelectedId(first?.id ?? null);
      // Opening the inbox on a fresh story counts as reading it. The unread
      // filter is excluded so marking one cannot cascade through the list.
      if (!unreadOnly && first && !first.read) onMarkRead(first.id);
    }
  }, [visible, selectedId, unreadOnly, onMarkRead]);

  const selected = visible.find((item) => item.id === selectedId) ?? null;
  const action = selected ? actionFor(selected, onNavigate) : null;
  const ActionIcon = action?.icon ?? InboxIcon;
  const selectedLinks = (selected?.entities ?? []).map((entity) => ({
    kind: entity.kind,
    id: entity.id,
    label: entity.label,
    aliases: entity.clubShortName ? [entity.clubShortName] : undefined,
  }));

  const selectedIsChapterOffer = selected?.kind === "board_chapter_offer";
  useEffect(() => {
    if (!selectedIsChapterOffer) {
      setChapterState(null);
      return;
    }
    let cancelled = false;
    void commands
      .getBoardChapters()
      .then((next) => {
        if (!cancelled) setChapterState(next);
      })
      .catch(() => {
        if (!cancelled) setChapterState(null);
      });
    return () => {
      cancelled = true;
    };
  }, [selectedIsChapterOffer, selectedId]);

  const selectChapter = async (kind: string) => {
    if (chapterBusy) return;
    setChapterBusy(kind);
    try {
      const next = await commands.selectBoardChapter(kind);
      setChapterState(next);
      if (selected) onMarkRead(selected.id);
      onChapterSelected?.();
    } finally {
      setChapterBusy(null);
    }
  };

  const select = (item: InboxItem) => {
    setSelectedId(item.id);
    if (!item.read) onMarkRead(item.id);
  };

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.code !== "Space" || event.repeat) return;
      if (isTypingTarget(event.target)) return;
      const unread = visible.filter((item) => !item.read);
      if (unread.length === 0) return;
      event.preventDefault();
      if (unreadOnly) {
        // In the unread-only list, reading the current story removes it and the
        // list effect promotes the next oldest unread story automatically.
        if (selected && !selected.read) select(selected);
        return;
      }
      const currentIndex = visible.findIndex((item) => item.id === selectedId);
      // Newest-first list: move to the nearest unread story above the current
      // one, wrapping back to the oldest unread story at the top.
      const newer =
        currentIndex > 0 ? visible.slice(0, currentIndex).filter((item) => !item.read) : [];
      const next = newer.length > 0 ? newer[newer.length - 1] : unread[unread.length - 1];
      if (next) select(next);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [onMarkRead, selected, selectedId, unreadOnly, visible]);

  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-[22px] font-semibold tracking-[-0.02em] text-paper">Inbox</h1>
          <p className="mt-1 text-[13px] tabnum text-muted">
            {unread} unread · {inbox.length} total
          </p>
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => setUnreadOnly((value) => !value)}
            className={cn(
              "h-8 rounded-md border px-2.5 text-[13px]",
              unreadOnly
                ? "border-emerald-400/40 bg-emerald-400/10 text-emerald-300"
                : "border-line bg-ink-850 text-muted hover:bg-ink-800 hover:text-paper",
            )}
          >
            Unread only
          </button>
          <button
            type="button"
            onClick={onMarkAllRead}
            disabled={unread === 0}
            className="inline-flex h-8 items-center gap-1.5 rounded-md border border-line bg-ink-850 px-2.5 text-[13px] text-muted hover:bg-ink-800 hover:text-paper disabled:opacity-40"
          >
            <CheckIcon size={13} />
            Mark all read
          </button>
        </div>
      </div>

      <div className="grid min-h-0 flex-1 gap-3 lg:grid-cols-[minmax(280px,0.72fr)_minmax(0,1.28fr)]">
        <Panel className="min-h-0" bodyClassName="flex min-h-0 flex-col">
          <div className="shrink-0 border-b border-line p-2">
          <div className="flex flex-wrap items-center gap-1.5">
            {(Object.keys(CATEGORY_LABEL) as Category[]).map((entry) => (
              <button
                key={entry}
                type="button"
                onClick={() => setCategory(entry)}
                className={cn(
                  "inline-flex h-7 items-center gap-1.5 rounded-full border px-2.5 text-[13px] font-medium",
                  category === entry
                    ? "border-emerald-400/40 bg-emerald-400/10 text-emerald-300"
                    : "border-line bg-ink-900 text-muted hover:bg-ink-800 hover:text-paper",
                )}
              >
                {CATEGORY_LABEL[entry]}
                <span className={cn("text-[12px] tabnum", category === entry ? "text-emerald-300/70" : "text-faint")}>
                  {counts[entry]}
                </span>
              </button>
            ))}
          </div>
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto">
          {loading ? (
            <LoadingBlock label="Loading inbox" />
          ) : visible.length === 0 ? (
            <EmptyState
              title={unreadOnly ? "No unread stories" : "No stories in this view"}
              body={
                unreadOnly
                  ? "Switch off the unread filter to see the archive."
                  : "Press Continue. Match reports, injuries, board notes, and bids will land here."
              }
            />
          ) : (
            <ul className="divide-y divide-line">
              {visible.map((item) => {
                const active = item.id === selectedId;
                const clubEntity = item.entities.find(
                  (entity) => entity.kind === "club" && entity.clubVisual,
                );
                return (
                  <li key={item.id}>
                    <button
                      type="button"
                      onClick={() => select(item)}
                      className={cn(
                        "w-full px-3 py-2.5 text-left transition-colors",
                        active ? "bg-emerald-400/[0.07]" : "hover:bg-ink-800/60",
                      )}
                    >
                      <div className="flex items-center gap-2">
                        {clubEntity?.clubVisual ? (
                          <ClubBadge
                            shortName={clubEntity.clubShortName ?? clubEntity.label.slice(0, 3)}
                            primaryColor={clubEntity.clubVisual.primaryColor}
                            secondaryColor={clubEntity.clubVisual.secondaryColor}
                            badgeShape={clubEntity.clubVisual.badgeShape}
                            badgePattern={clubEntity.clubVisual.badgePattern}
                            badgeMotif={clubEntity.clubVisual.badgeMotif}
                            badgeEstablished={clubEntity.clubVisual.badgeEstablished}
                            badgeText={clubEntity.clubVisual.badgeText}
                            size="xs"
                            title={clubEntity.label}
                          />
                        ) : null}
                        <Badge tone={KIND_TONE[item.kind]}>{KIND_LABEL[item.kind]}</Badge>
                        <span className="text-[13px] tabnum text-faint">{formatDate(item.date)}</span>
                        {!item.read ? (
                          <span className="ml-auto h-1.5 w-1.5 rounded-full bg-emerald-400" title="Unread" />
                        ) : null}
                      </div>
                      <p
                        className={cn(
                          "mt-1.5 line-clamp-2 text-[14px] font-medium leading-snug",
                          item.read ? "text-muted" : "text-paper",
                        )}
                      >
                        {item.headline}
                      </p>
                      {item.body[0] ? (
                        <p className="mt-1 line-clamp-1 text-[13px] leading-relaxed text-muted">
                          {item.body[0]}
                        </p>
                      ) : null}
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
          </div>
        </Panel>

        <Panel
          className="min-h-0"
          bodyClassName="min-h-0 overflow-y-auto"
          title={selected ? KIND_LABEL[selected.kind] : "Story"}
          right={
            selected ? (
              <span className="text-[13px] tabnum text-faint">{formatDate(selected.date)}</span>
            ) : null
          }
        >
          {selected ? (
            <article className="flex h-full flex-col p-4">
              <div className="flex flex-wrap items-center gap-2">
                <Badge tone={KIND_TONE[selected.kind]}>{KIND_LABEL[selected.kind]}</Badge>
                {!selected.read ? <Badge tone="emerald">Unread</Badge> : null}
                <span className="text-[13px] tabnum text-faint">{formatDate(selected.date)}</span>
              </div>
              <h2 className="mt-3 text-[20px] font-semibold leading-snug tracking-[-0.01em] text-paper">
                <LinkifiedText
                  text={selected.headline}
                  entities={selectedLinks}
                  onNavigate={onNavigate}
                />
              </h2>
              <div className="mt-3 space-y-2 text-[14px] leading-relaxed text-muted">
                {selected.body.map((line, index) => (
                  <p key={index}>
                    <LinkifiedText
                      text={line}
                      entities={selectedLinks}
                      onNavigate={onNavigate}
                    />
                  </p>
                ))}
              </div>

              {selectedIsChapterOffer ? (
                <div className="mt-4 rounded-lg border border-amber-400/30 bg-amber-400/[0.05] p-3">
                  <p className="text-[12px] font-semibold uppercase tracking-[0.14em] text-amber-300">
                    Choose your three-year chapter
                  </p>
                  {!chapterState ? (
                    <LoadingBlock label="Loading chapter offers" />
                  ) : chapterState.pendingOffers.length === 0 ? (
                    <p className="mt-2 text-[13px] text-muted">
                      You already have an active chapter or no offer is pending.
                    </p>
                  ) : (
                    <div className="mt-2 grid gap-2 md:grid-cols-3">
                      {chapterState.pendingOffers.map((offer) => (
                        <div
                          key={offer.kind}
                          className="flex flex-col gap-1.5 rounded-md border border-line bg-ink-900 p-3"
                        >
                          <p className="text-[13px] font-semibold text-paper">{offer.title}</p>
                          <p className="text-[12px] leading-relaxed text-muted">
                            {offer.targetSummary}
                          </p>
                          <p className="text-[12px] leading-relaxed text-emerald-300/90">
                            {offer.rewardSummary}
                          </p>
                          <button
                            type="button"
                            disabled={chapterBusy !== null}
                            onClick={() => void selectChapter(offer.kind)}
                            className="mt-auto h-7 rounded border border-emerald-400/45 bg-emerald-400/15 px-2 text-[12px] font-semibold text-emerald-200 hover:bg-emerald-400/25 disabled:opacity-50"
                          >
                            {chapterBusy === offer.kind ? "Selecting…" : "Select chapter"}
                          </button>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              ) : null}

              {selected.entities.length > 0 ? (
                <div className="mt-4 rounded-lg border border-line bg-ink-950/60 p-3">
                  <p className="text-[12px] font-semibold uppercase tracking-[0.14em] text-faint">
                    Linked
                  </p>
                  <div className="mt-1.5 flex flex-wrap items-center gap-x-4 gap-y-1.5">
                    {selected.entities.map((entity) => (
                      <span
                        key={`${entity.kind}-${entity.id}-${entity.label}`}
                        className="inline-flex items-center gap-1.5 text-[13px] text-muted"
                      >
                        {entity.clubVisual ? (
                          <ClubBadge
                            shortName={entity.clubShortName ?? entity.label.slice(0, 3)}
                            primaryColor={entity.clubVisual.primaryColor}
                            secondaryColor={entity.clubVisual.secondaryColor}
                            badgeShape={entity.clubVisual.badgeShape}
                            badgePattern={entity.clubVisual.badgePattern}
                            badgeMotif={entity.clubVisual.badgeMotif}
                            badgeEstablished={entity.clubVisual.badgeEstablished}
                            badgeText={entity.clubVisual.badgeText}
                            size="xs"
                            title={entity.label}
                          />
                        ) : null}
                        <span className="rounded border border-line bg-ink-800 px-1 py-0.5 text-[12px] uppercase tracking-[0.06em] text-faint">
                          {entity.kind}
                        </span>
                        <EntityLink
                          kind={entity.kind}
                          id={entity.id}
                          label={entity.label}
                          onNavigate={onNavigate}
                          className="text-[13px] text-paper"
                        />
                      </span>
                    ))}
                  </div>
                </div>
              ) : null}

              <div className="mt-auto flex flex-wrap items-center gap-2 border-t border-line pt-3">
                {action ? (
                  <button
                    type="button"
                    onClick={action.run}
                    className="inline-flex h-8 items-center gap-2 rounded-md border border-emerald-400/35 bg-emerald-400/10 px-3 text-[13px] font-medium text-emerald-300 hover:bg-emerald-400/18"
                  >
                    <ActionIcon size={13} />
                    {action.label}
                  </button>
                ) : null}
                {selected.kind === "transfer_bid" ? (
                  <span className="inline-flex items-center gap-1.5 text-[13px] text-amber-300/90">
                    <AlertIcon size={12} />
                    A decision may be waiting in the Transfer Centre.
                  </span>
                ) : null}
              </div>
            </article>
          ) : (
            <EmptyState title="Select a story" body="The full report opens here with linked players, clubs, and matches." />
          )}
        </Panel>
      </div>
    </div>
  );
}
