import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";

import {
  getSfxSettings,
  playTestCue,
  setSfxMuted,
  setSfxVolume,
  subscribeSfx,
  unlockSfx,
  type SfxTestCue,
} from "../audio/sfx";
import { cn } from "../lib/format";

function SpeakerIcon({ muted }: { muted: boolean }) {
  return (
    <svg
      width={15}
      height={15}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden
    >
      <path d="M4 9.5h3.2L12 5.5v13l-4.8-4H4Z" />
      {muted ? (
        <path d="m16 9.5 4.5 5M20.5 9.5l-4.5 5" />
      ) : (
        <>
          <path d="M15.5 9a4.2 4.2 0 0 1 0 6" />
          <path d="M18.2 6.5a8 8 0 0 1 0 11" />
        </>
      )}
    </svg>
  );
}

const TEST_CUES: Array<{ cue: SfxTestCue; label: string }> = [
  { cue: "goal", label: "Goal" },
  { cue: "conceded", label: "Conceded" },
  { cue: "save", label: "Save" },
  { cue: "woodwork", label: "Woodwork" },
  { cue: "card", label: "Card" },
  { cue: "whistle", label: "Whistle" },
  { cue: "combo", label: "Combo x8" },
  { cue: "fever", label: "Fever" },
];

export function SfxControls({
  variant = "career",
  className,
}: {
  variant?: "career" | "casino";
  className?: string;
}) {
  const settings = useSyncExternalStore(
    subscribeSfx,
    getSfxSettings,
    getSfxSettings,
  );
  const muted = settings.muted;
  const volume = settings.volume;
  const casino = variant === "casino";
  const [testOpen, setTestOpen] = useState(false);
  const [popoverPos, setPopoverPos] = useState<{ top: number; right: number } | null>(
    null,
  );
  const testButtonRef = useRef<HTMLButtonElement>(null);
  const popoverRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!testOpen) return;
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as Node | null;
      if (!target) return;
      if (popoverRef.current?.contains(target)) return;
      if (testButtonRef.current?.contains(target)) return;
      setTestOpen(false);
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setTestOpen(false);
    };
    window.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown, true);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [testOpen]);

  const toggleMute = () => {
    const next = !muted;
    setSfxMuted(next);
    if (!next) unlockSfx();
  };

  const toggleTestPopover = () => {
    if (!testOpen) {
      const rect = testButtonRef.current?.getBoundingClientRect();
      if (rect) {
        setPopoverPos({
          top: rect.bottom + 8,
          right: Math.max(8, window.innerWidth - rect.right),
        });
      }
    }
    setTestOpen((open) => !open);
  };

  return (
    <div
      className={cn("flex items-center gap-1.5", className)}
      title={`Sound effects ${muted ? "muted" : `${Math.round(volume * 100)}%`}`}
      onPointerDown={() => {
        if (!muted) unlockSfx();
      }}
    >
      <button
        type="button"
        onClick={toggleMute}
        aria-label={muted ? "Unmute sound effects" : "Mute sound effects"}
        aria-pressed={muted}
        title={muted ? "Unmute SFX" : "Mute SFX"}
        className={cn(
          casino
            ? cn(
                "arcade-btn flex h-8 w-8 items-center justify-center p-0",
                muted ? "arcade-btn-dark" : "arcade-btn-cyan",
              )
            : "flex h-8 w-8 shrink-0 items-center justify-center rounded border border-line bg-ink-850 text-muted transition-colors hover:border-mint/40 hover:text-mint",
        )}
      >
        <SpeakerIcon muted={muted} />
      </button>
      <input
        type="range"
        min={0}
        max={1}
        step={0.05}
        value={volume}
        onChange={(event) => setSfxVolume(Number(event.target.value))}
        aria-label="Sound effects volume"
        title="SFX volume"
        className={cn(
          "cursor-pointer",
          casino
            ? "w-16 accent-[#DBA74E]"
            : "w-14 accent-[var(--color-mint)]",
          muted && "opacity-50",
        )}
      />
      <button
        ref={testButtonRef}
        type="button"
        onClick={toggleTestPopover}
        aria-expanded={testOpen}
        aria-haspopup="dialog"
        title="Test sound effects"
        className={cn(
          casino
            ? "arcade-btn arcade-btn-dark h-8 shrink-0 px-2 text-[11px]"
            : "flex h-8 shrink-0 items-center rounded border border-line bg-ink-850 px-2 text-[12px] text-muted transition-colors hover:border-mint/40 hover:text-mint",
        )}
      >
        {casino ? "Test tones" : "🔊 Test"}
      </button>
      {testOpen && popoverPos && typeof document !== "undefined"
        ? createPortal(
            <div
              ref={popoverRef}
              role="dialog"
              aria-label="Test sound effects"
              style={{
                position: "fixed",
                top: popoverPos.top,
                right: popoverPos.right,
                zIndex: 120,
              }}
              className={cn(
                "w-[236px] rounded-md border p-2 shadow-2xl",
                casino
                  ? "border-[#2D2930] bg-[#121114] text-[#E6DFCE] shadow-[0_6px_0_rgba(0,0,0,0.92)]"
                  : "border-line bg-ink-900 text-paper",
              )}
            >
              <div
                className={cn(
                  "mb-2 flex items-center justify-between text-[11px] font-semibold uppercase tracking-[0.1em]",
                  casino ? "text-[#7C8D99]" : "text-faint",
                )}
              >
                <span>{casino ? "Test sounds" : "🔊 Test sounds"}</span>
                <button
                  type="button"
                  onClick={() => setTestOpen(false)}
                  aria-label="Close sound test"
                  className={cn(
                    "h-5 w-5 rounded text-[14px] leading-none",
                    casino
                      ? "text-[#A0988A] hover:bg-[#1E1B21] hover:text-[#E6DFCE]"
                      : "text-muted hover:bg-ink-800 hover:text-paper",
                  )}
                >
                  ×
                </button>
              </div>
              <div className="grid grid-cols-2 gap-1.5">
                {TEST_CUES.map((entry) => (
                  <button
                    key={entry.cue}
                    type="button"
                    onClick={() =>
                      playTestCue(entry.cue, casino ? "casino" : "career")
                    }
                    className={cn(
                      casino
                        ? "h-8 rounded border border-[#2D2930] bg-[#1A181D] px-2 text-[11px] font-black uppercase tracking-[0.04em] text-[#E6DFCE] shadow-[0_2px_0_#000] transition-colors hover:border-[#B8873D]/60 hover:bg-[#242128] hover:text-[#DBA74E]"
                        : "h-8 rounded border border-line bg-ink-850 px-2 text-[12px] text-paper transition-colors hover:border-mint/40 hover:text-mint",
                    )}
                  >
                    {casino
                      ? entry.cue === "combo"
                        ? "Anvil Clink"
                        : entry.cue === "fever"
                          ? "Blood Moon"
                          : entry.label
                      : entry.label}
                  </button>
                ))}
              </div>
            </div>,
            document.body,
          )
        : null}
    </div>
  );
}
