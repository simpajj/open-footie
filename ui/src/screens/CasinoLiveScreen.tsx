import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { commands, events } from "../bindings";
import { CasinoChipAmount, CasinoHearts } from "../components/CasinoBits";
import { ErrorBlock, LoadingBlock } from "../components/ui";
import type { CasinoRunView, ChaosCalloutEvent, LiveMatch, LivePlayer } from "../lib/models";
import { cn } from "../lib/format";

const MENTALITIES = ["defensive", "balanced", "attacking", "overload"];
const PASSING = ["short", "mixed", "direct"];
const PRESSING = ["low", "normal", "high"];
const MARKING = ["zonal", "mixed", "man_marking"];

function calloutTone(kind: string): string {
  switch (kind) {
    case "resolve_virtue":
      return "border-[#B8873D] bg-[#241B0C] text-[#DBA74E]";
    case "resolve_affliction":
    case "claimed":
      return "border-[#C92A35] bg-[#2A0E12] text-[#F4D8D0]";
    case "wound":
      return "border-[#C92A35]/70 bg-[#201014] text-[#EAD3CD]";
    case "blood_bond":
      return "border-[#4C8074] bg-[#0E1A18] text-[#7FC8B8]";
    case "class_proc":
      return "border-[#7C8D99]/70 bg-[#14161A] text-[#C6D0D5]";
    default:
      return "border-[#2D2930] bg-[#111014] text-[#A0988A]";
  }
}

export function CasinoLiveScreen({
  onBackToHub,
  onFinished,
}: {
  onBackToHub: () => void;
  onFinished: (view: CasinoRunView) => void;
}) {
  const [live, setLive] = useState<LiveMatch | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [playing, setPlaying] = useState(false);
  const [speed, setSpeed] = useState<1 | 5>(1);
  const [flash, setFlash] = useState<ChaosCalloutEvent | null>(null);
  const [selectedOff, setSelectedOff] = useState<number | null>(null);
  const [selectedOn, setSelectedOn] = useState<number | null>(null);
  const flashTimer = useRef<number | null>(null);

  const load = useCallback(async () => {
    try {
      const existing = await commands.casinoGetLiveMatchState();
      if (existing) {
        setLive(existing);
      } else {
        const started = await commands.casinoStartLiveMatch();
        setLive(started);
      }
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    void events.casinoChaosCallout
      .listen((event) => {
        setFlash(event.payload);
        if (flashTimer.current) window.clearTimeout(flashTimer.current);
        flashTimer.current = window.setTimeout(() => setFlash(null), 2600);
      })
      .then((off) => {
        unlisten = off;
      });
    return () => {
      unlisten?.();
      if (flashTimer.current) window.clearTimeout(flashTimer.current);
    };
  }, []);

  const step = useCallback(
    async (minutes: number) => {
      if (!live || live.finished || busy) return;
      setBusy("step");
      try {
        const next = await commands.casinoStepLiveMatch(minutes);
        setLive(next);
        setError(null);
        if (next.finished || next.paused) setPlaying(false);
      } catch (cause) {
        const message = cause instanceof Error ? cause.message : String(cause);
        if (!message.includes("paused")) setError(message);
        setPlaying(false);
      } finally {
        setBusy(null);
      }
    },
    [live, busy],
  );

  useEffect(() => {
    if (!playing || !live || live.finished) return;
    const timer = window.setInterval(() => {
      void step(speed);
    }, speed === 1 ? 520 : 760);
    return () => window.clearInterval(timer);
  }, [playing, live, speed, step]);

  const pause = async () => {
    if (!live || busy) return;
    setPlaying(false);
    try {
      setLive(await commands.casinoPauseLiveMatch());
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  };

  const resume = async () => {
    if (!live || live.finished || busy) return;
    setBusy("resume");
    try {
      const next = await commands.casinoResumeLiveMatch();
      setLive(next);
      setPlaying(true);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  const instant = async () => {
    if (!live || busy) return;
    setPlaying(false);
    setBusy("instant");
    try {
      setLive(await commands.casinoInstantResultLiveMatch());
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  const continueToCamp = async () => {
    if (busy) return;
    setBusy("finish");
    try {
      onFinished(await commands.casinoFinishMatch());
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      setBusy(null);
    }
  };

  const changeTactics = async (change: Partial<{ mentality: string; passing: string; pressing: string; marking: string }>) => {
    if (!live || busy) return;
    setBusy("tactics");
    try {
      setLive(
        await commands.casinoSetLiveTactics({
          formation: live.userTactics.formation,
          mentality: change.mentality ?? live.userTactics.mentality,
          passing: change.passing ?? live.userTactics.passing,
          pressing: change.pressing ?? live.userTactics.pressing,
          marking: change.marking ?? live.userTactics.marking,
        }),
      );
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  const substitute = async () => {
    if (!live || selectedOff === null || selectedOn === null || busy) return;
    setBusy("sub");
    try {
      setLive(
        await commands.casinoSubstituteLive({
          playerOff: selectedOff,
          playerOn: selectedOn,
        }),
      );
      setSelectedOff(null);
      setSelectedOn(null);
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  const userTeam = useMemo(() => {
    if (!live) return null;
    return live.userSide === "away" ? live.away : live.home;
  }, [live]);
  const opponentTeam = useMemo(() => {
    if (!live) return null;
    return live.userSide === "away" ? live.home : live.away;
  }, [live]);

  const overlay = live?.casino ?? null;
  const callouts = overlay?.callouts ?? [];
  const recentEvents = live ? live.events.slice(-40).reverse() : [];

  if (loading && !live) {
    return (
      <div className="mx-auto w-full max-w-[1520px] px-3 py-4 lg:px-6">
        <LoadingBlock label="Entering the abyss" />
      </div>
    );
  }
  if (!live || !userTeam || !opponentTeam) {
    return (
      <div className="mx-auto w-full max-w-[1520px] px-3 py-4 lg:px-6">
        <ErrorBlock message={error ?? "Live Chaos match could not load."} />
        <button type="button" onClick={onBackToHub} className="arcade-btn arcade-btn-dark mt-3 h-9 px-3 text-[12px]">
          ← Hub
        </button>
      </div>
    );
  }

  return (
    <div className="mx-auto flex h-full min-h-0 w-full max-w-[1520px] flex-col gap-3 overflow-y-auto px-3 py-3 text-paper sm:px-4 lg:px-6">
      <div className="flex flex-wrap items-center gap-3">
        <div className="arcade-chip h-9 gap-2 px-3">
          <CasinoHearts hearts={overlay?.hearts ?? 0} />
          <span className="h-4 w-px bg-line" />
          <CasinoChipAmount value={overlay?.chips ?? 0} />
        </div>
        <div className="ml-auto flex flex-wrap gap-2">
          {!live.finished ? (
            <>
              {playing ? (
                <button type="button" onClick={() => void pause()} className="arcade-btn arcade-btn-dark h-10 px-4 text-[13px]">
                  ⏸ Pause
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => void resume()}
                  disabled={busy !== null}
                  className="arcade-btn arcade-btn-green h-10 px-5 text-[14px]"
                >
                  ▶ Play
                </button>
              )}
              <button
                type="button"
                onClick={() => void step(1)}
                disabled={busy !== null || live.paused || live.finished}
                className="arcade-btn arcade-btn-dark h-10 px-3 text-[12px]"
              >
                +1'
              </button>
              <button
                type="button"
                onClick={() => void step(5)}
                disabled={busy !== null || live.paused || live.finished}
                className="arcade-btn arcade-btn-dark h-10 px-3 text-[12px]"
              >
                +5'
              </button>
              <button
                type="button"
                onClick={() => setSpeed((current) => (current === 1 ? 5 : 1))}
                className="arcade-btn arcade-btn-dark h-10 px-3 text-[12px]"
              >
                Speed x{speed}
              </button>
              <button type="button" onClick={() => void instant()} disabled={busy !== null} className="arcade-btn arcade-btn-dark h-10 px-3 text-[12px]">
                Instant
              </button>
            </>
          ) : (
            <button type="button" onClick={() => void continueToCamp()} disabled={busy !== null} className="arcade-btn arcade-btn-gold h-10 px-5 text-[14px]">
              {busy === "finish" ? "Entering camp…" : "Continue to Spoils"}
            </button>
          )}
        </div>
      </div>

      {error ? <ErrorBlock message={error} /> : null}

      <section className="arcade-panel p-4">
        <div className="flex flex-wrap items-center justify-center gap-4 text-center">
          <div className="min-w-[160px]">
            <p className="text-[12px] uppercase tracking-[0.12em] text-muted">{userTeam.name}</p>
            <p className="arcade-display text-[36px] font-black text-[#DBA74E]">{userTeam.score}</p>
          </div>
          <div>
            <p className="arcade-display text-[22px] font-black text-paper">{live.minute}'</p>
            <p className="text-[12px] text-[#A0988A]">
              {live.finished ? "FULL TIME" : live.paused ? "PAUSED" : playing ? "LIVE" : "READY"}
              {overlay?.isBoss ? " · BOSS" : ""}
            </p>
            {overlay?.bossTitle ? (
              <p className="text-[11px] font-bold text-[#C92A35]">{overlay.bossTitle}</p>
            ) : null}
          </div>
          <div className="min-w-[160px]">
            <p className="text-[12px] uppercase tracking-[0.12em] text-muted">{opponentTeam.name}</p>
            <p className="arcade-display text-[36px] font-black text-[#7C8D99]">{opponentTeam.score}</p>
          </div>
        </div>
        {overlay ? (
          <div className="mt-3 flex flex-wrap items-center justify-center gap-2 text-[11px] text-[#A0988A]">
            <span className="arcade-chip">Resolve Tests <b className="text-[#DBA74E]">{overlay.resolveTests}</b></span>
            <span className="arcade-chip">Virtues <b className="text-[#7FC8B8]">{overlay.virtues}</b></span>
            <span className="arcade-chip">Afflictions <b className="text-[#C92A35]">{overlay.afflictions}</b></span>
            <span className="arcade-chip">Claimed <b className="text-[#C92A35]">{overlay.claims}</b></span>
            {overlay.bloodBonds.map((bond) => (
              <span key={bond.kind} className="arcade-chip border-[#4C8074]/60 text-[#7FC8B8]">
                🔗 {bond.name}
              </span>
            ))}
          </div>
        ) : null}
      </section>

      {flash ? (
        <div className={cn("rounded-md border-2 px-3 py-2 shadow-lg", calloutTone(flash.kind))}>
          <p className="text-[13px] font-black">
            {flash.minute}' · {flash.title}
          </p>
          <p className="text-[12px]">{flash.subtitle}</p>
        </div>
      ) : null}

      {live.shootoutDetail ? (
        <section className="arcade-panel p-3">
          <div className="arcade-panel-strip">
            <span>PENALTY SHOOTOUT</span>
            <span className="text-[11px]">
              {live.shootoutDetail.homePenalties} – {live.shootoutDetail.awayPenalties}
            </span>
          </div>
          <div className="mt-2 grid gap-1 text-[12px] sm:grid-cols-2">
            {live.shootoutDetail.kicks.map((kick, index) => (
              <div key={index} className="flex items-center justify-between rounded border border-[#242128] px-2 py-1">
                <span>
                  R{kick.round} · {kick.kickerName} vs {kick.keeperName}
                </span>
                <span className={kick.outcome === "goal" ? "text-[#DBA74E]" : "text-[#C92A35]"}>
                  {kick.outcome.toUpperCase()}
                  {kick.perkProc ? ` · ${kick.perkProc}` : ""}
                </span>
              </div>
            ))}
          </div>
        </section>
      ) : null}

      <section className="grid gap-3 xl:grid-cols-[minmax(0,1.1fr)_minmax(0,1fr)]">
        <div className="arcade-panel p-3">
          <div className="arcade-panel-strip arcade-panel-strip-cyan">
            <span>LIVE CALLOUTS ({callouts.length})</span>
            <span className="text-[11px]">CLASS · RESOLVE · WOUNDS · CLAIMS</span>
          </div>
          <div className="mt-2 flex max-h-[520px] flex-col gap-1.5 overflow-y-auto pr-1">
            {callouts.length === 0 ? (
              <p className="text-[12px] text-faint">The abyss is quiet… for now.</p>
            ) : (
              [...callouts].reverse().map((callout) => (
                <div key={callout.id} className={cn("rounded border px-2.5 py-1.5", calloutTone(callout.kind))}>
                  <p className="text-[12px] font-bold">
                    {callout.minute}' · {callout.title}
                  </p>
                  <p className="text-[11px] opacity-90">{callout.subtitle}</p>
                  {callout.playerName ? (
                    <p className="text-[10px] opacity-70">
                      {callout.playerName}
                      {callout.className ? ` · ${callout.className}` : ""}
                      {callout.bondName ? ` · ${callout.bondName}` : ""}
                    </p>
                  ) : null}
                </div>
              ))
            )}
          </div>
        </div>

        <div className="flex flex-col gap-3">
          <div className="arcade-panel p-3">
            <div className="arcade-panel-strip">
              <span>MATCH FEED</span>
              <span className="text-[11px]">{live.events.length} events</span>
            </div>
            <div className="mt-2 flex max-h-[230px] flex-col gap-1 overflow-y-auto text-[12px]">
              {recentEvents.map((event) => (
                <div key={event.id} className="flex gap-2 rounded border border-[#1E1B21] px-2 py-1">
                  <span className="w-7 shrink-0 tabnum text-faint">{event.minute}'</span>
                  <span className="text-[#A0988A]">
                    {event.kind.replace(/_/g, " ")}
                    {event.actorName ? ` · ${event.actorName}` : ""}
                    {event.partnerName ? ` → ${event.partnerName}` : ""}
                    {event.scoreHome !== null && event.scoreAway !== null
                      ? ` (${event.scoreHome}-${event.scoreAway})`
                      : ""}
                  </span>
                </div>
              ))}
            </div>
          </div>

          <div className="arcade-panel p-3">
            <div className="arcade-panel-strip arcade-panel-strip-magenta">
              <span>TOUCHLINE · {userTeam.name.toUpperCase()}</span>
              <span className="text-[11px]">SUBS LEFT {live.substitutionsLeft}</span>
            </div>
            <div className="mt-2 grid gap-2 md:grid-cols-2">
              {(["mentality", "passing", "pressing", "marking"] as const).map((key) => {
                const options =
                  key === "mentality"
                    ? MENTALITIES
                    : key === "passing"
                      ? PASSING
                      : key === "pressing"
                        ? PRESSING
                        : MARKING;
                return (
                  <div key={key}>
                    <p className="text-[10px] font-bold uppercase tracking-[0.1em] text-faint">{key}</p>
                    <div className="mt-1 flex flex-wrap gap-1">
                      {options.map((option) => (
                        <button
                          key={option}
                          type="button"
                          disabled={busy !== null || live.finished}
                          onClick={() => void changeTactics({ [key]: option })}
                          className={cn(
                            "arcade-pill",
                            live.userTactics[key] === option && "arcade-pill-active",
                          )}
                        >
                          {option.replace("_", " ")}
                        </button>
                      ))}
                    </div>
                  </div>
                );
              })}
            </div>

            {live.paused && !live.finished ? (
              <div className="mt-3 border-t border-[#2D2930] pt-3">
                <p className="text-[11px] font-bold text-[#DBA74E]">PAUSED SUBSTITUTION</p>
                <div className="mt-1.5 grid gap-2 sm:grid-cols-2">
                  <div className="flex max-h-[150px] flex-col gap-1 overflow-y-auto">
                    {userTeam.players
                      .filter((player) => player.onPitch)
                      .map((player) => (
                        <PlayerPick
                          key={player.id}
                          player={player}
                          selected={selectedOff === player.id}
                          onClick={() => setSelectedOff(player.id)}
                        />
                      ))}
                  </div>
                  <div className="flex max-h-[150px] flex-col gap-1 overflow-y-auto">
                    {userTeam.players
                      .filter((player) => player.onBench)
                      .map((player) => (
                        <PlayerPick
                          key={player.id}
                          player={player}
                          selected={selectedOn === player.id}
                          onClick={() => setSelectedOn(player.id)}
                        />
                      ))}
                  </div>
                </div>
                <button
                  type="button"
                  disabled={selectedOff === null || selectedOn === null || busy !== null}
                  onClick={() => void substitute()}
                  className="arcade-btn arcade-btn-gold mt-2 h-9 px-4 text-[12px]"
                >
                  Substitute
                </button>
              </div>
            ) : null}
          </div>
        </div>
      </section>

      <section className="grid gap-3 lg:grid-cols-2">
        {[userTeam, opponentTeam].map((team) => (
          <div key={team.clubId} className="arcade-panel p-3">
            <div className="arcade-panel-strip">
              <span>{team.name}</span>
              <span className="text-[11px]">
                {team.isUser ? "YOUR SQUAD" : "ADVERSARY"} · {team.players.filter((p) => p.onPitch).length} ON PITCH
              </span>
            </div>
            <div className="mt-2 grid gap-1.5 sm:grid-cols-2">
              {team.players
                .filter((player) => player.onPitch || player.onBench)
                .sort((a, b) => Number(b.onPitch) - Number(a.onPitch))
                .map((player) => (
                  <div
                    key={player.id}
                    className={cn(
                      "rounded border px-2 py-1.5 text-[12px]",
                      player.onPitch
                        ? "border-[#3A353E] bg-[#151317]"
                        : "border-[#201D23] bg-[#0D0C0F] opacity-70",
                    )}
                  >
                    <div className="flex items-center justify-between gap-1">
                      <span className="truncate font-semibold text-paper">
                        {player.position} {player.name}
                      </span>
                      <span className="tabnum text-[#DBA74E]">{player.overall ?? "—"}</span>
                    </div>
                    <div className="mt-1 flex flex-wrap items-center gap-1 text-[10px] text-[#A0988A]">
                      {player.chaosClass ? <span>{player.chaosClass}</span> : null}
                      {player.chaosTrinket ? <span>· {player.chaosTrinket}</span> : null}
                      {player.chaosWound && player.chaosWound !== "healthy" ? (
                        <span className={player.chaosWound === "wounded" ? "text-[#C92A35]" : "text-[#DBA74E]"}>
                          · {player.chaosWound === "wounded" ? "Death's Door" : "Battered"}
                        </span>
                      ) : null}
                      <span>· STA {Math.round(player.stamina ?? 0)}%</span>
                      {typeof player.chaosStress === "number" ? (
                        <span className={player.chaosStress >= 80 ? "text-[#C92A35]" : ""}>
                          · STR {player.chaosStress}
                        </span>
                      ) : null}
                    </div>
                  </div>
                ))}
            </div>
          </div>
        ))}
      </section>
    </div>
  );
}

function PlayerPick({
  player,
  selected,
  onClick,
}: {
  player: LivePlayer;
  selected: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cn(
        "rounded border px-2 py-1 text-left text-[11px]",
        selected
          ? "border-[#B8873D] bg-[#241B0C] text-paper"
          : "border-[#2D2930] bg-[#111014] text-[#A0988A]",
      )}
    >
      {player.position} {player.name} · {Math.round(player.stamina ?? 0)}%
    </button>
  );
}
