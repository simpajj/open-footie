import { ClubBadge } from "./ClubBadge";
import { Badge } from "./ui";
import { formatDate } from "../lib/format";
import type { JobOffer } from "../lib/models";

export function JobOfferBanner({
  offers,
  busyId,
  onRespond,
}: {
  offers: JobOffer[];
  busyId: number | null;
  onRespond: (offerId: number, accept: boolean) => void;
}) {
  if (offers.length === 0) return null;
  return (
    <div className="flex shrink-0 flex-col gap-1.5 border-b border-amber-400/25 bg-amber-400/[0.05] px-4 py-2">
      <div className="flex items-center gap-2">
        <span className="text-[12px] font-semibold uppercase tracking-[0.14em] text-amber-300">
          Job offers
        </span>
        <span className="text-[12px] text-faint">
          {offers.length} board{offers.length === 1 ? "" : "s"} want to talk
        </span>
      </div>
      <div className="grid gap-2 lg:grid-cols-2">
        {offers.map((offer) => (
          <div
            key={offer.id}
            className="flex flex-wrap items-center gap-2.5 border border-amber-400/30 bg-ink-900/90 px-2.5 py-2"
          >
            <ClubBadge
              shortName={offer.clubShortName}
              primaryColor={offer.clubVisual.primaryColor}
              secondaryColor={offer.clubVisual.secondaryColor}
              badgeShape={offer.clubVisual.badgeShape}
              badgePattern={offer.clubVisual.badgePattern}
              badgeMotif={offer.clubVisual.badgeMotif}
              badgeEstablished={offer.clubVisual.badgeEstablished}
              badgeText={offer.clubVisual.badgeText}
              size="sm"
              title={offer.clubName}
            />
            <div className="min-w-0 flex-1">
              <div className="flex flex-wrap items-center gap-1.5">
                <span className="truncate text-[13px] font-semibold text-paper">
                  {offer.clubName}
                </span>
                <Badge tone="amber" className="h-[18px] px-1.5 text-[11px]">
                  {offer.storylineHookLabel}
                </Badge>
                <span className="text-[12px] text-faint">
                  {offer.windowLabel} · expires {formatDate(offer.expiresOnIso)}
                </span>
              </div>
              <p className="mt-0.5 text-[12px] leading-snug text-muted">{offer.narrative}</p>
            </div>
            <div className="flex shrink-0 items-center gap-1.5">
              <button
                type="button"
                disabled={busyId !== null}
                onClick={() => onRespond(offer.id, false)}
                className="h-7 border border-line bg-ink-850 px-2 text-[12px] text-muted hover:border-red-400/40 hover:text-red-300 disabled:opacity-40"
              >
                Decline
              </button>
              <button
                type="button"
                disabled={busyId !== null}
                onClick={() => onRespond(offer.id, true)}
                className="h-7 border border-amber-400/45 bg-amber-400/15 px-2.5 text-[12px] font-semibold text-amber-200 hover:bg-amber-400/25 disabled:opacity-40"
              >
                {busyId === offer.id ? "Talking…" : "Accept"}
              </button>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
