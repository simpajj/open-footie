import { useCallback, useEffect, useState } from "react";

import type {
  RoyaleLobbyView_Serialize,
  RoyaleMatchdayView_Serialize,
  RoyaleSetupView,
} from "../bindings";
import { commands } from "../bindings";
import { RoyaleEndScreen } from "./RoyaleEndScreen";
import { RoyaleMatchScreen } from "./RoyaleMatchScreen";
import { RoyaleSetupScreen } from "./RoyaleSetupScreen";
import { RoyaleTransferScreen } from "./RoyaleTransferScreen";
import { ROYALE_TITLE } from "./constants";

type Phase = "setup" | "transfer" | "match" | "end";

function messageOf(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

export function RoyaleApp({ onExit }: { onExit: () => void }) {
  const [phase, setPhase] = useState<Phase>("setup");
  const [setup, setSetup] = useState<RoyaleSetupView | null>(null);
  const [lobby, setLobby] = useState<RoyaleLobbyView_Serialize | null>(null);
  const [matchday, setMatchday] = useState<RoyaleMatchdayView_Serialize | null>(
    null,
  );
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const startNewLobby = useCallback(async () => {
    setBusy(true);
    setError(null);
    setPhase("setup");
    setLobby(null);
    setMatchday(null);
    try {
      const next = await commands.startRoyaleLobby(null);
      setSetup(next);
    } catch (cause) {
      setError(messageOf(cause));
    } finally {
      setBusy(false);
    }
  }, []);

  useEffect(() => {
    void startNewLobby();
  }, [startNewLobby]);

  const exitToTitle = useCallback(() => {
    void commands.abandonRoyaleLobby().catch(() => undefined);
    onExit();
  }, [onExit]);

  const pickManager = async (index: number) => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      const next = await commands.selectRoyaleManager(index);
      setLobby(next);
      setPhase("transfer");
    } catch (cause) {
      setError(messageOf(cause));
    } finally {
      setBusy(false);
    }
  };

  const runLobbyAction = async (
    action: () => Promise<RoyaleLobbyView_Serialize>,
  ) => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      const next = await action();
      setLobby(next);
    } catch (cause) {
      setError(messageOf(cause));
    } finally {
      setBusy(false);
    }
  };

  const startMatchday = async () => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      const next = await commands.startRoyaleMatchday();
      setMatchday(next);
      setLobby(next.lobby);
      setPhase("match");
    } catch (cause) {
      setError(messageOf(cause));
    } finally {
      setBusy(false);
    }
  };

  const continueFromMatchday = useCallback(() => {
    if (!matchday) return;
    setLobby(matchday.lobby);
    if (matchday.result.runFinished) {
      setPhase("end");
    } else {
      setMatchday(null);
      setPhase("transfer");
    }
  }, [matchday]);

  if (phase === "setup") {
    if (setup) {
      return (
        <RoyaleSetupScreen
          setup={setup}
          busy={busy}
          onPickHero={(index) => void pickManager(index)}
          onBack={exitToTitle}
        />
      );
    }
    return (
      <div className="flex min-h-dvh items-center justify-center bg-ink-950 px-4 text-paper">
        <div className="w-full max-w-md rounded-xl border border-line bg-ink-900 p-5 text-center">
          <p className="text-[10px] font-semibold uppercase tracking-[0.2em] text-amber-300/85">
            {ROYALE_TITLE}
          </p>
          {error ? (
            <>
              <p className="mt-2 text-[14px] font-semibold text-rose-200">
                Could not start a lobby
              </p>
              <p className="mt-1 text-[12px] text-muted">{error}</p>
              <div className="mt-4 flex justify-center gap-2">
                <button
                  type="button"
                  onClick={() => void startNewLobby()}
                  className="h-8 rounded-md border border-emerald-300/55 bg-emerald-400/15 px-3 text-[11px] font-semibold text-emerald-100"
                >
                  Retry
                </button>
                <button
                  type="button"
                  onClick={exitToTitle}
                  className="h-8 rounded-md border border-line bg-ink-900 px-3 text-[11px] text-muted hover:text-paper"
                >
                  Back to Title
                </button>
              </div>
            </>
          ) : (
            <p className="mt-3 text-[12px] text-muted">
              Rolling 5 active tribes, banning 3 and shuffling manager choices…
            </p>
          )}
        </div>
      </div>
    );
  }

  if (phase === "match" && matchday) {
    return (
      <RoyaleMatchScreen
        matchday={matchday}
        onContinue={continueFromMatchday}
      />
    );
  }

  if (phase === "end" && lobby) {
    return (
      <RoyaleEndScreen
        lobby={lobby}
        onPlayAgain={() => void startNewLobby()}
        onExit={exitToTitle}
      />
    );
  }

  if (lobby) {
    return (
      <RoyaleTransferScreen
        lobby={lobby}
        busy={busy}
        error={error}
        runLobbyAction={runLobbyAction}
        onStartMatchday={startMatchday}
        onExit={exitToTitle}
      />
    );
  }

  return (
    <div className="flex min-h-dvh items-center justify-center bg-ink-950 px-4 text-paper">
      <div className="w-full max-w-md rounded-xl border border-line bg-ink-900 p-5 text-center">
        <p className="text-[10px] font-semibold uppercase tracking-[0.2em] text-amber-300/85">
          {ROYALE_TITLE}
        </p>
        <p className="mt-3 text-[12px] text-muted">Loading lobby…</p>
      </div>
    </div>
  );
}
