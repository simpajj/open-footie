import { SeasonWrappedCard } from "./SeasonWrappedCard";
import type { Navigate } from "./ui";
import type { SeasonWrapped } from "../lib/models";

export function SeasonWrappedModal({
  summary,
  onNavigate,
  onClose,
}: {
  summary: SeasonWrapped;
  onNavigate: Navigate;
  onClose: () => void;
}) {
  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center overflow-y-auto bg-black/75 p-3 backdrop-blur-[2px] sm:p-5"
      role="dialog"
      aria-modal="true"
      aria-label={`Season Wrapped ${summary.seasonLabel}`}
    >
      <div className="w-full max-w-[920px] border border-line bg-ink-900 p-4 shadow-2xl sm:p-5">
        <SeasonWrappedCard
          summary={summary}
          onNavigate={onNavigate}
          showContinue
          onContinue={onClose}
        />
      </div>
    </div>
  );
}
