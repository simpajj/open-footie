import { useEffect, useState } from "react";

import { commands } from "../bindings";
import { cn, formatDate } from "../lib/format";
import type { CasinoRunSummary, DeleteSaveResult, SaveSummary } from "../lib/models";
import { ArrowRightIcon, FolderIcon, ShieldIcon } from "../components/icons";
import { ClubBadge } from "../components/ClubBadge";
import { EmptyState, LoadingBlock } from "../components/ui";
import {
  MODE_TAGLINE,
  MODE_TITLE,
  chaosGlyph,
  grimCopy,
  shortMatchLabel,
  torchesPhrase,
  torchesRemainingLabel,
} from "../casino/chaosTheme";
import { ChaosPortrait } from "../casino/ChaosPortrait";

type ActiveCareer = {
  clubName: string;
  managerName: string;
  seasonLabel: string;
};

export function TitleScreen({
  saves,
  loading,
  onResume,
  onNewCareer,
  onLoad,
  onDeleteSave,
  onImportWorldPack,
  onCasino,
  activeCareer,
  onResumeActive,
}: {
  saves: SaveSummary[];
  loading: boolean;
  onResume: (saveId: number) => void;
  onNewCareer: () => void;
  onLoad: (saveId: number) => void;
  onDeleteSave: (saveId: number) => Promise<DeleteSaveResult>;
  onImportWorldPack: () => void;
  onCasino: () => void;
  activeCareer: ActiveCareer | null;
  onResumeActive: () => void;
}) {
  const [showLoad, setShowLoad] = useState(false);
  const [confirmDeleteId, setConfirmDeleteId] = useState<number | null>(null);
  const [deletingId, setDeletingId] = useState<number | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [deleteError, setDeleteError] = useState<string | null>(null);
  const [casinoRun, setCasinoRun] = useState<CasinoRunSummary | null>(null);
  const latest = saves[0] ?? null;
  const careerBadge = activeCareer ? "In progress" : latest ? "Resume ready" : null;
  const careerSubtitle = activeCareer
    ? `${activeCareer.clubName} · ${activeCareer.managerName} · ${activeCareer.seasonLabel}`
    : latest
      ? `${latest.clubName} · ${latest.managerName} · ${latest.seasonLabel}`
      : "Take charge of any club · Transfers · Tactics · Matchday";

  const openCareer = () => {
    if (activeCareer) {
      onResumeActive();
    } else if (latest) {
      onResume(latest.id);
    } else {
      onNewCareer();
    }
  };

  useEffect(() => {
    let cancelled = false;
    void commands
      .casinoGetHub()
      .then((hub) => {
        if (!cancelled) {
          setCasinoRun(hub.activeRun && hub.activeRun.phase !== "run_over" ? hub.activeRun : null);
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  const removeSave = async (save: SaveSummary) => {
    if (deletingId !== null) return;
    setDeletingId(save.id);
    setDeleteError(null);
    setNotice(null);
    try {
      const result = await onDeleteSave(save.id);
      setConfirmDeleteId(null);
      setNotice(
        result.activeSaveCleared
          ? "Active save deleted. Your live career is still in memory — save again to create a new file."
          : `Deleted "${save.name}".`,
      );
    } catch (cause) {
      setDeleteError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setDeletingId(null);
    }
  };

  return (
    <div className="flex min-h-dvh flex-col bg-ink-950">
      <main className="flex flex-1 items-center justify-center px-6 py-10">
        <div className="w-full max-w-[480px]">
          <div className="mb-6 flex flex-col items-center text-center">
            <span className="flex h-14 w-14 items-center justify-center rounded-xl border border-line bg-ink-900 text-emerald-300">
              <ShieldIcon size={27} />
            </span>
            <h1 className="mt-4 text-[28px] font-semibold tracking-[-0.03em] text-paper">
              OpenFootie
            </h1>
          </div>

          <div className="rounded-xl border border-line bg-ink-900 p-2">
            {loading ? (
              <div className="px-2 py-3">
                <LoadingBlock label="Checking your saves" />
              </div>
            ) : null}

            <div className={cn("space-y-2", loading ? "mt-0" : "mt-2")}>
              <button
                type="button"
                onClick={openCareer}
                disabled={loading}
                className="group flex w-full items-center gap-3 rounded-lg border border-emerald-400/35 bg-emerald-400/[0.08] px-3 py-3 text-left transition-colors hover:bg-emerald-400/[0.13] disabled:opacity-60"
              >
                <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-emerald-400/35 bg-ink-950/60 text-emerald-300">
                  {activeCareer || latest ? (
                    <ClubBadge
                      shortName={(activeCareer?.clubName ?? latest?.clubName ?? "OFT").slice(0, 3)}
                      primaryColor="#10b981"
                      secondaryColor="#0b0f14"
                      badgeShape="heater"
                      badgePattern="halves"
                      badgeMotif="monogram"
                      size="sm"
                      title={activeCareer?.clubName ?? latest?.clubName}
                    />
                  ) : (
                    <ShieldIcon size={18} />
                  )}
                </span>
                <span className="min-w-0 flex-1">
                  <span className="flex items-center gap-2 text-[14px] font-semibold text-paper">
                    Career Mode
                    {careerBadge ? (
                      <span className="rounded border border-emerald-400/50 bg-emerald-400/15 px-1.5 py-0.5 text-[10px] font-bold uppercase tracking-[0.08em] text-emerald-200">
                        {careerBadge}
                      </span>
                    ) : null}
                  </span>
                  <span className="mt-0.5 block truncate text-[12px] leading-snug text-muted">
                    {careerSubtitle}
                  </span>
                </span>
                <ArrowRightIcon
                  size={15}
                  className="shrink-0 text-emerald-300/70 transition-colors group-hover:text-emerald-300"
                />
              </button>
              <button
                type="button"
                onClick={onCasino}
                disabled={loading}
                className="casino-launch-btn chaos-grim group relative flex w-full items-center gap-3 overflow-hidden px-3 py-3 text-left disabled:opacity-50"
              >
                <span className="chaos-title-portrait relative block h-[46px] w-[40px] shrink-0 overflow-hidden border-2 border-[#B8873D]/70 bg-[#070709] shadow-[0_2px_0_rgba(0,0,0,0.92)]">
                  <ChaosPortrait
                    subject={{
                      id: 1,
                      name: "The Condemned",
                      nation: "Abyss",
                      age: 31,
                      classId: "executioner",
                      className: "Executioner",
                      isDreg: false,
                    }}
                    className="h-full w-full"
                  />
                </span>
                <span className="min-w-0 flex-1">
                  <span className="arcade-display chaos-serif flex flex-wrap items-center gap-2 text-[14px] font-black text-[#DBA74E]">
                    {MODE_TITLE}
                    {casinoRun ? (
                      <span className="chaos-title-run-badge">
                        {shortMatchLabel(casinoRun.matchLabel)} · {torchesRemainingLabel(casinoRun.hearts)}
                      </span>
                    ) : null}
                  </span>
                  <span className="mt-0.5 block text-[12px] leading-snug text-[#A0988A]">
                    {casinoRun
                      ? `${chaosGlyph(casinoRun.archetypeIcon)} ${grimCopy(casinoRun.archetypeName)} · ${torchesPhrase(casinoRun.hearts)} · ${casinoRun.chips.toLocaleString()} Crowns${casinoRun.phase === "post_match" ? " · The Tavern open" : ""}`
                      : `${MODE_TAGLINE} · 12 Cursed Classes · 24 Relics · Endless Descent`}
                  </span>
                </span>
                <ArrowRightIcon
                  size={15}
                  className="shrink-0 text-[#B8873D] transition-colors group-hover:text-[#DBA74E]"
                />
              </button>
              <MenuButton
                label="New Career"
                icon={ShieldIcon}
                disabled={loading}
                onClick={onNewCareer}
              />
              <MenuButton
                label="Load Career"
                icon={FolderIcon}
                active={showLoad}
                disabled={loading}
                onClick={() => setShowLoad((value) => !value)}
              />
              <MenuButton
                label="Import World Pack"
                icon={FolderIcon}
                disabled={loading}
                onClick={onImportWorldPack}
              />
            </div>

            {showLoad ? (
              <div className="mt-2 rounded-lg border border-line bg-ink-950/45">
                <div className="flex items-center justify-between border-b border-line px-3 py-2">
                  <p className="text-[13px] font-semibold text-paper">Saved careers</p>
                  <span className="text-[13px] text-faint">{saves.length}</span>
                </div>
                {notice ? (
                  <p className="border-b border-line bg-emerald-400/[0.06] px-3 py-2 text-[12px] leading-relaxed text-emerald-200">
                    {notice}
                  </p>
                ) : null}
                {deleteError ? (
                  <p className="border-b border-line bg-red-400/[0.06] px-3 py-2 text-[12px] leading-relaxed text-red-300">
                    {deleteError}
                  </p>
                ) : null}
                {saves.length === 0 ? (
                  <EmptyState title="No saved careers" body="Start a new career to create your first save." />
                ) : (
                  <ul className="max-h-[280px] divide-y divide-line overflow-y-auto">
                    {saves.map((save) => (
                      <li key={save.id}>
                        <div className="flex items-center gap-2 px-3 py-2.5 hover:bg-ink-850">
                          <button
                            type="button"
                            onClick={() => onLoad(save.id)}
                            disabled={loading || deletingId !== null}
                            className="flex min-w-0 flex-1 items-center gap-3 text-left disabled:opacity-45"
                          >
                            <ClubBadge
                              shortName={save.clubName.slice(0, 3)}
                              primaryColor="#334155"
                              secondaryColor="#0b0f14"
                              badgeShape="classic_shield"
                              badgePattern="solid"
                              badgeMotif="monogram"
                              size="sm"
                            />
                            <span className="min-w-0 flex-1">
                              <span className="block truncate text-[12px] text-paper">{save.name}</span>
                              <span className="block truncate text-[13px] tabnum text-muted">
                                {save.clubName} · {save.managerName} · {formatDate(save.gameDate)}
                              </span>
                            </span>
                            {save.autoSave ? (
                              <span className="rounded border border-line px-1.5 py-0.5 text-[12px] text-faint">
                                Auto
                              </span>
                            ) : null}
                            {!save.editorEnabled ? (
                              <span className="rounded border border-red-400/25 px-1.5 py-0.5 text-[12px] text-red-300">
                                Ironman
                              </span>
                            ) : null}
                          </button>
                          <div className="flex shrink-0 items-center gap-1">
                            {confirmDeleteId === save.id ? (
                              <>
                                <button
                                  type="button"
                                  onClick={() => void removeSave(save)}
                                  disabled={deletingId === save.id}
                                  className="h-6 whitespace-nowrap rounded border border-red-400/45 bg-red-400/12 px-1.5 text-[11px] font-semibold text-red-300 hover:bg-red-400/20 disabled:opacity-45"
                                >
                                  {deletingId === save.id ? "Deleting…" : "Confirm delete?"}
                                </button>
                                <button
                                  type="button"
                                  onClick={() => setConfirmDeleteId(null)}
                                  disabled={deletingId === save.id}
                                  className="h-6 rounded border border-line bg-ink-900 px-1.5 text-[11px] text-muted hover:bg-ink-800 hover:text-paper disabled:opacity-45"
                                >
                                  Cancel
                                </button>
                              </>
                            ) : (
                              <button
                                type="button"
                                onClick={() => setConfirmDeleteId(save.id)}
                                disabled={loading || deletingId !== null}
                                className="h-6 rounded border border-line bg-ink-900 px-1.5 text-[11px] text-faint hover:border-red-400/40 hover:bg-red-400/10 hover:text-red-300 disabled:opacity-45"
                              >
                                Delete
                              </button>
                            )}
                          </div>
                        </div>
                      </li>
                    ))}
                  </ul>
                )}
              </div>
            ) : null}
          </div>
        </div>
      </main>
    </div>
  );
}

function MenuButton({
  label,
  icon: Icon,
  onClick,
  disabled = false,
  active = false,
}: {
  label: string;
  icon: typeof FolderIcon;
  onClick: () => void;
  disabled?: boolean;
  active?: boolean;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      className={cn(
        "flex h-[46px] w-full items-center gap-3 rounded-lg border px-3 text-left text-[12px] font-semibold transition-colors disabled:opacity-45",
        active
          ? "border-emerald-400/35 bg-ink-800 text-paper"
          : "border-line bg-ink-850 text-muted hover:bg-ink-800 hover:text-paper",
      )}
    >
      <Icon size={14} className="text-faint" />
      <span className="min-w-0 flex-1 truncate">{label}</span>
    </button>
  );
}
