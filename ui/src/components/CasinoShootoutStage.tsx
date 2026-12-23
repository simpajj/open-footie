import { useEffect, useRef, useState } from "react";

import { sfx } from "../audio/sfx";
import { SfxControls } from "./SfxControls";
import type { CasinoPenaltyKick, CasinoShootout, LiveMatch } from "../lib/models";
import { casinoShootoutLine } from "../lib/casinoCommentary";
import { cn } from "../lib/format";
import { grimCopy } from "../casino/chaosTheme";

function outcomeLabel(kick: CasinoPenaltyKick): string {
  switch (kick.outcome) {
    case "goal":
      return "SCORED!!";
    case "saved":
      return "SAVED!!";
    case "woodwork":
      return "CLANG!! OFF THE POST!";
    default:
      return "MISSED!!";
  }
}

function outcomeTone(kick: CasinoPenaltyKick): string {
  switch (kick.outcome) {
    case "goal":
      return "text-[#DBA74E]";
    case "saved":
      return "text-[#7C8D99]";
    case "woodwork":
      return "text-[#DBA74E]";
    default:
      return "text-[#C92A35]";
  }
}

function pipClass(kick: CasinoPenaltyKick | undefined): string {
  if (!kick) return "";
  if (kick.outcome === "goal") return "arcade-pip arcade-pip-goal";
  if (kick.outcome === "woodwork") return "arcade-pip arcade-pip-post";
  return "arcade-pip arcade-pip-miss";
}

function pipGlyph(kick: CasinoPenaltyKick | undefined): string {
  if (!kick) return "·";
  return kick.outcome === "goal" ? "●" : "✕";
}

export function CasinoShootoutStage({
  live,
  detail,
  busy,
  onContinue,
}: {
  live: LiveMatch;
  detail: CasinoShootout;
  busy: boolean;
  onContinue: () => void;
}) {
  const kicks = detail.kicks;
  const [autoPlay, setAutoPlay] = useState(true);
  const [revealed, setRevealed] = useState(0);
  const [aiming, setAiming] = useState(kicks.length > 0);
  const [shaking, setShaking] = useState(false);
  const shakeTimer = useRef<number | null>(null);
  const playedRevealRef = useRef(0);

  const lastKick = revealed > 0 ? kicks[revealed - 1] : null;
  const upcomingKick = revealed < kicks.length ? kicks[revealed] : null;
  const activeKick = aiming && upcomingKick ? upcomingKick : lastKick;
  const finished = revealed >= kicks.length && !aiming;
  const homeTeam = live.home;
  const awayTeam = live.away;
  const winnerTeam = detail.winner === "home" ? homeTeam : awayTeam;

  useEffect(() => {
    if (!autoPlay || revealed >= kicks.length) return;
    if (aiming) {
      const timer = window.setTimeout(() => {
        setRevealed((value) => value + 1);
        setAiming(false);
      }, 900);
      return () => window.clearTimeout(timer);
    }
    const timer = window.setTimeout(() => {
      if (revealed < kicks.length) setAiming(true);
    }, 1150);
    return () => window.clearTimeout(timer);
  }, [autoPlay, aiming, kicks.length, revealed]);

  useEffect(() => {
    if (!aiming || revealed >= kicks.length) return;
    sfx.casinoShootoutRunup();
  }, [aiming, revealed, kicks.length]);

  useEffect(() => {
    if (revealed <= 0 || playedRevealRef.current === revealed) return;
    playedRevealRef.current = revealed;
    const kick = kicks[revealed - 1];
    if (kick) sfx.casinoShootoutResult(kick.outcome);
  }, [revealed, kicks]);

  useEffect(() => {
    if (revealed === 0) return;
    setShaking(false);
    const raf = window.requestAnimationFrame(() => setShaking(true));
    if (shakeTimer.current !== null) window.clearTimeout(shakeTimer.current);
    shakeTimer.current = window.setTimeout(() => setShaking(false), 520);
    return () => {
      window.cancelAnimationFrame(raf);
      if (shakeTimer.current !== null) {
        window.clearTimeout(shakeTimer.current);
        shakeTimer.current = null;
      }
    };
  }, [revealed]);

  const nextKick = () => {
    if (revealed >= kicks.length) return;
    setAutoPlay(false);
    setRevealed((value) => value + 1);
    setAiming(false);
  };

  const skipToResult = () => {
    setAutoPlay(false);
    setAiming(false);
    setRevealed(kicks.length);
  };

  const homeKicks = kicks.slice(0, revealed).filter((kick) => kick.side === "home");
  const awayKicks = kicks.slice(0, revealed).filter((kick) => kick.side === "away");
  const scoreHome = lastKick?.homeScoreAfter ?? 0;
  const scoreAway = lastKick?.awayScoreAfter ?? 0;
  const suddenDeathActive =
    detail.suddenDeath &&
    (revealed >= 10 || kicks.slice(0, revealed).some((kick) => kick.isSuddenDeath));
  const activeIsAiming = aiming && upcomingKick !== null;
  const progressKick = activeKick ?? null;
  const commentary = progressKick
    ? casinoShootoutLine(progressKick, homeTeam, awayTeam, activeIsAiming)
    : "The abyss holds its breath. The first kick awaits...";

  return (
    <div
      className={cn(
        "chaos-grim arcade-shootout-stage mx-auto flex min-h-full w-full max-w-[1520px] flex-col gap-3",
        shaking && "arcade-screen-shake",
      )}
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <p className="arcade-display text-[13px] font-black tracking-[0.2em] text-[#7C8D99]">
            {grimCopy(live.home.name)} vs {grimCopy(live.away.name)} · {live.minute}&apos; FULL TIME
          </p>
          <h1 className="arcade-shootout-title mt-1">PENALTY SHOOTOUT!</h1>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <SfxControls variant="casino" />
          <button
            type="button"
            onClick={() => setAutoPlay((value) => !value)}
            aria-pressed={autoPlay}
            className={cn("arcade-toggle", autoPlay && "arcade-toggle-on")}
          >
            <span className="arcade-toggle-dot" />
            AUTO-PLAY {autoPlay ? "ON" : "OFF"}
          </button>
          <button
            type="button"
            onClick={nextKick}
            disabled={revealed >= kicks.length}
            className="arcade-btn arcade-btn-cyan h-9 px-4 text-[13px]"
          >
            NEXT KICK
          </button>
          <button
            type="button"
            onClick={skipToResult}
            disabled={finished}
            className="arcade-btn arcade-btn-dark h-9 px-4 text-[13px]"
          >
            SKIP TO RESULT
          </button>
        </div>
      </div>

      <section className="arcade-shootout-scoreboard">
        <div className="min-w-0">
          <p className="arcade-display truncate text-[20px] font-black text-[#DBA74E]">
            {grimCopy(homeTeam.name)}
          </p>
          <div className="arcade-shootout-pips">
            {Array.from({ length: 5 }, (_, index) => {
              const kick = homeKicks[index];
              return (
                <span key={index} className={kick ? pipClass(kick) : "arcade-pip"}>
                  {pipGlyph(kick)}
                </span>
              );
            })}
            {homeKicks.slice(5).map((kick, index) => (
              <span key={`sd-${index}`} className={pipClass(kick)}>
                {pipGlyph(kick)}
              </span>
            ))}
          </div>
        </div>
        <div className="text-center">
          <p className="arcade-shootout-score">
            {scoreHome}
            <span className="mx-3 text-[#C92A35]">–</span>
            {scoreAway}
          </p>
          <p className="arcade-display text-[12px] font-black tracking-[0.14em] text-[#7C8D99]">
            PENALTY RECKONING
          </p>
        </div>
        <div className="min-w-0 text-right">
          <p className="arcade-display truncate text-[20px] font-black text-[#7C8D99]">
            {grimCopy(awayTeam.name)}
          </p>
          <div className="arcade-shootout-pips justify-end">
            {Array.from({ length: 5 }, (_, index) => {
              const kick = awayKicks[index];
              return (
                <span key={index} className={kick ? pipClass(kick) : "arcade-pip"}>
                  {pipGlyph(kick)}
                </span>
              );
            })}
            {awayKicks.slice(5).map((kick, index) => (
              <span key={`sd-${index}`} className={pipClass(kick)}>
                {pipGlyph(kick)}
              </span>
            ))}
          </div>
        </div>
      </section>

      {suddenDeathActive ? (
        <div className="arcade-sudden-death">
          <div className="arcade-sudden-inner">SUDDEN DEATH</div>
        </div>
      ) : null}

      <section className="arcade-kick-matchup">
        {progressKick ? (
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="min-w-0 flex-1">
              <p className="arcade-display text-[13px] font-black tracking-[0.12em] text-[#C92A35]">
                {progressKick.isSuddenDeath
                  ? `SUDDEN DEATH · ROUND ${progressKick.round}`
                  : `ROUND ${progressKick.round} · ${progressKick.side === "home" ? "HOME" : "AWAY"} KICK`}
              </p>
              <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1">
                <span className="arcade-display text-[22px] font-black text-paper">
                  {grimCopy(progressKick.kickerName)}
                </span>
                <span className="arcade-display text-[14px] font-black text-[#DBA74E]">VS</span>
                <span className="arcade-display text-[18px] font-black text-[#7C8D99]">
                  {grimCopy(progressKick.keeperName)}
                </span>
              </div>
              <p className="mt-1 text-[15px] font-semibold leading-snug text-[#E6DFCE]">
                {commentary}
              </p>
            </div>
            {progressKick.perkProc ? (
              <span
                key={`${progressKick.round}-${progressKick.perkProc}`}
                className="arcade-perk-proc arcade-display arcade-on-bright inline-flex items-center rounded border border-[#0A0806] bg-[#B8873D] px-3 py-1.5 text-[14px] font-black shadow-[0_3px_0_#000]"
              >
                {grimCopy(progressKick.perkProc)}
              </span>
            ) : null}
          </div>
        ) : null}
        <div className="arcade-tension-track mt-3">
          {activeIsAiming ? (
            <div
              key={`tension-${revealed}`}
              className="arcade-tension-fill"
            />
          ) : (
            <div
              className="h-full"
              style={{
                width: "100%",
                background:
                  progressKick?.outcome === "goal"
                    ? "linear-gradient(90deg,#4C8074,#DBA74E)"
                    : "linear-gradient(90deg,#9E1F28,#C92A35)",
              }}
            />
          )}
        </div>
        {activeIsAiming ? (
          <p className="arcade-display mt-2 text-center text-[12px] font-black tracking-[0.18em] text-[#DBA74E]">
            THE ABYSS HOLDS ITS BREATH… KICK {revealed + 1} OF {kicks.length}
          </p>
        ) : null}
      </section>

      {!activeIsAiming && lastKick ? (
        <section
          key={`result-${revealed}`}
          className="pointer-events-none flex min-h-[160px] flex-col items-center justify-center gap-2"
        >
          <p
            className={cn(
              "arcade-shootout-callout arcade-callout-big text-[clamp(34px,6vw,74px)]",
              outcomeTone(lastKick),
            )}
          >
            {outcomeLabel(lastKick)}
          </p>
          <p className="arcade-display text-[15px] font-black text-paper">
            {grimCopy(lastKick.kickerName)} ({lastKick.side === "home" ? homeTeam.shortName : awayTeam.shortName})
            {" · "}
            {scoreHome}–{scoreAway}
          </p>
        </section>
      ) : null}

      {finished ? (
        <section className="arcade-winner-banner">
          <p className="arcade-display chaos-serif text-[14px] font-black tracking-[0.18em] text-[#DBA74E]">
            ♛ SHOOTOUT VICTOR
          </p>
          <p className="arcade-display chaos-serif mt-1 text-[38px] font-black leading-none">
            {grimCopy(winnerTeam.name)}
          </p>
          <p className="arcade-display mt-1 text-[18px] font-black">
            {detail.homePenalties}–{detail.awayPenalties} ON PENALTIES
          </p>
          <button
            type="button"
            onClick={onContinue}
            disabled={busy}
            className="arcade-btn arcade-btn-gold mt-4 h-12 px-6 text-[15px]"
          >
            {busy ? "WEIGHING THE CROWNS…" : "CONTINUE TO THE SPOILS →"}
          </button>
        </section>
      ) : null}

      {finished ? (
        <p className="arcade-display text-center text-[12px] font-black tracking-[0.12em] text-[#6E675F]">
          CONTROLS: AUTO-PLAY / NEXT KICK / SKIP TO RESULT · SHOOTOUT COMPLETE
        </p>
      ) : null}
    </div>
  );
}
