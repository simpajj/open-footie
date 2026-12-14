import { useCallback, useEffect, useState } from "react";

import { commands } from "../bindings";
import { ErrorBlock, LoadingBlock, Panel, type Navigate } from "../components/ui";
import { formatDate } from "../lib/format";
import type { AppStatus, SaveSummary } from "../lib/models";

export function MenuScreen({
  status,
  editorEnabled,
  onNavigate,
  onRefresh,
}: {
  status: AppStatus;
  editorEnabled: boolean;
  onNavigate: Navigate;
  onRefresh: () => Promise<void>;
}) {
  const [saves, setSaves] = useState<SaveSummary[] | null>(null);
  const [saveName, setSaveName] = useState("Career");
  const [exportDir, setExportDir] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);

  const loadSaves = useCallback(async () => {
    try {
      setSaves(await commands.listSaves());
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  }, []);

  useEffect(() => {
    void loadSaves();
  }, [loadSaves]);

  const save = async () => {
    if (!saveName.trim()) {
      setError("Enter a save name.");
      return;
    }
    setBusy("save");
    setError(null);
    setMessage(null);
    try {
      const summary = await commands.saveGame(saveName.trim());
      setMessage(`Saved to "${summary.name}".`);
      await loadSaves();
      await onRefresh();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  const load = async (saveId: number) => {
    setBusy(`load-${saveId}`);
    setError(null);
    setMessage(null);
    try {
      await commands.loadGame(saveId);
      await onRefresh();
      onNavigate({ kind: "squad" });
      setMessage("Career loaded.");
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  const exportPack = async () => {
    if (!exportDir.trim()) {
      setError("Enter an output directory for the five JSON files.");
      return;
    }
    setBusy("export");
    setError(null);
    setMessage(null);
    try {
      const report = await commands.exportCurrentWorldPack({ outDir: exportDir.trim() });
      setMessage(
        `Exported ${report.worldName} to ${report.outDir} (${report.clubs} clubs, ${report.players} players).`,
      );
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="flex h-full min-h-0 flex-col gap-2 overflow-y-auto pr-0.5">
      <div className="flex items-center justify-between border border-line bg-ink-900 px-3 py-2.5">
        <div>
          <h1 className="text-[13px] font-semibold tracking-[0.18em] text-paper">GAME MENU</h1>
          <p className="mt-0.5 text-[10px] text-faint">
            Save slots, Ironman status, world-pack export, and starting a new career.
          </p>
        </div>
        <button
          type="button"
          onClick={() => onNavigate({ kind: "new_game" })}
          className="h-7 border border-mint/50 bg-mint/15 px-2.5 text-[10px] font-semibold tracking-[0.1em] text-mint hover:bg-mint/25"
        >
          NEW GAME
        </button>
      </div>

      {error ? <ErrorBlock message={error} /> : null}
      {message ? (
        <div className="border border-mint/35 bg-mint/[0.05] px-3 py-1.5 text-[10px] text-mint">
          {message}
        </div>
      ) : null}

      <div className="grid gap-2 lg:grid-cols-2">
        <Panel title="EDITOR LOCK" bodyClassName="p-2.5">
          <div className="flex items-center justify-between gap-3">
            <div>
              <p className="text-[11px] font-semibold text-paper">
                {editorEnabled ? "In-Game Editor enabled" : "Ironman — editor locked"}
              </p>
              <p className="mt-1 text-[10px] leading-relaxed text-faint">
                {editorEnabled
                  ? "This save allows God Mode edits. The lock is fixed when the career is created."
                  : "This save was created with the editor disabled. Editor panels are hidden and Rust rejects editor commands."}
              </p>
            </div>
            <span
              className={`inline-flex h-7 items-center border px-2 text-[9px] font-semibold tracking-[0.12em] ${
                editorEnabled
                  ? "border-gold/45 bg-gold/10 text-gold"
                  : "border-danger/40 bg-danger/10 text-danger"
              }`}
            >
              {editorEnabled ? "EDITOR ON" : "IRONMAN"}
            </span>
          </div>
        </Panel>

        <Panel title="SAVE CURRENT CAREER" bodyClassName="flex flex-col gap-2 p-2.5">
          <input
            value={saveName}
            onChange={(event) => setSaveName(event.target.value)}
            placeholder="Save name"
            className="h-8 border border-line bg-ink-950 px-2 text-[11px] text-paper outline-none placeholder:text-faint focus:border-mint/50"
          />
          <div className="flex items-center justify-between">
            <p className="text-[9px] text-faint">
              {status.engine.clubName} · {status.engine.date} · SQLite
            </p>
            <button
              type="button"
              onClick={() => void save()}
              disabled={busy === "save"}
              className="h-7 border border-mint/50 bg-mint/10 px-2.5 text-[10px] font-semibold tracking-[0.1em] text-mint hover:bg-mint/20 disabled:opacity-50"
            >
              {busy === "save" ? "SAVING…" : "SAVE"}
            </button>
          </div>
        </Panel>
      </div>

      <Panel title={`SAVE SLOTS · ${saves?.length ?? 0}`} bodyClassName="max-h-72 overflow-auto">
        {saves === null ? (
          <LoadingBlock label="LOADING SAVES" />
        ) : saves.length === 0 ? (
          <p className="p-3 text-[10px] text-faint">No SQLite save slots yet.</p>
        ) : (
          <table className="w-full min-w-[640px] border-collapse text-left text-[11px]">
            <thead className="sticky top-0 z-10 bg-ink-850">
              <tr>
                {["SAVE", "CLUB", "SEASON", "DATE", "EDITOR", ""].map((label) => (
                  <th
                    key={label}
                    className="h-8 px-2 text-[9px] font-medium tracking-[0.12em] text-faint"
                  >
                    {label}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {saves.map((save) => (
                <tr key={save.id} className="h-[30px] border-b border-line-soft/60">
                  <td className="px-2 text-paper">
                    {save.name}
                    {save.autoSave ? <span className="ml-2 text-[9px] text-faint">AUTO</span> : null}
                  </td>
                  <td className="px-2 text-muted">{save.clubName}</td>
                  <td className="px-2 tabnum text-muted">{save.seasonLabel}</td>
                  <td className="px-2 tabnum text-muted">{formatDate(save.gameDate)}</td>
                  <td className="px-2 text-[9px]">
                    <span className={save.editorEnabled ? "text-gold" : "text-danger"}>
                      {save.editorEnabled ? "ON" : "LOCKED"}
                    </span>
                  </td>
                  <td className="px-2 text-right">
                    <button
                      type="button"
                      onClick={() => void load(save.id)}
                      disabled={busy === `load-${save.id}`}
                      className="h-6 border border-line bg-ink-900 px-2 text-[9px] tracking-[0.1em] text-muted hover:border-mint/40 hover:text-mint disabled:opacity-50"
                    >
                      {busy === `load-${save.id}` ? "LOADING…" : "LOAD"}
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Panel>

      <Panel title="EXPORT WORLD PACK" bodyClassName="flex flex-col gap-2 p-2.5">
        <p className="text-[10px] leading-relaxed text-faint">
          Writes manifest.json plus nations, leagues, clubs, and players JSON. The current in-memory
          career is exported, so unsaved editor changes are included.
        </p>
        <div className="flex flex-col gap-2 sm:flex-row">
          <input
            value={exportDir}
            onChange={(event) => setExportDir(event.target.value)}
            placeholder="/path/to/output/world-pack"
            className="h-8 min-w-0 flex-1 border border-line bg-ink-950 px-2 text-[11px] text-paper outline-none placeholder:text-faint focus:border-mint/50"
          />
          <button
            type="button"
            onClick={() => void exportPack()}
            disabled={busy === "export"}
            className="h-8 border border-gold/50 bg-gold/10 px-3 text-[10px] font-semibold tracking-[0.12em] text-gold hover:bg-gold/20 disabled:opacity-50"
          >
            {busy === "export" ? "EXPORTING…" : "EXPORT WORLD PACK"}
          </button>
        </div>
      </Panel>
    </div>
  );
}
