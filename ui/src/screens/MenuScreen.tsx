import { useCallback, useEffect, useState } from "react";

import { commands } from "../bindings";
import { FolderIcon } from "../components/icons";
import {
  Badge,
  EmptyState,
  ErrorBlock,
  LoadingBlock,
  Panel,
  SectionLabel,
  type Navigate,
} from "../components/ui";
import { formatDate } from "../lib/format";
import type { AppStatus, DeleteSaveResult, SaveSummary } from "../lib/models";

export function MenuScreen({
  status,
  editorEnabled,
  onNavigate,
  onBackToTitle,
  onRefresh,
  onCareerLoaded,
  onDeleteSave,
}: {
  status: AppStatus;
  editorEnabled: boolean;
  onNavigate: Navigate;
  onBackToTitle: () => void;
  onRefresh: () => Promise<void>;
  onCareerLoaded: () => void;
  onDeleteSave: (saveId: number) => Promise<DeleteSaveResult>;
}) {
  const [saves, setSaves] = useState<SaveSummary[] | null>(null);
  const [confirmDeleteId, setConfirmDeleteId] = useState<number | null>(null);
  const [saveName, setSaveName] = useState("My career");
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
      setError("Enter a name for this save.");
      return;
    }
    setBusy("save");
    setError(null);
    setMessage(null);
    try {
      const summary = await commands.saveGame(saveName.trim());
      setMessage(`Saved as "${summary.name}".`);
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
      onCareerLoaded();
      setMessage("Career loaded.");
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  const deleteSave = async (save: SaveSummary) => {
    if (busy) return;
    setBusy(`delete-${save.id}`);
    setError(null);
    setMessage(null);
    try {
      const result = await onDeleteSave(save.id);
      setConfirmDeleteId(null);
      await loadSaves();
      await onRefresh();
      setMessage(
        result.activeSaveCleared
          ? "Active save deleted. Your live career is still in memory — use Save again to create a new file."
          : `Deleted "${save.name}".`,
      );
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(null);
    }
  };

  const browseExportDir = async () => {
    try {
      const folder = await commands.pickDirectory("Choose where to export the world pack");
      if (folder) setExportDir(folder);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  };

  const exportPack = async () => {
    if (!exportDir.trim()) {
      setError("Choose an output folder for the world pack.");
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
    <div className="flex h-full min-h-0 flex-col gap-3 overflow-y-auto pr-0.5">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <SectionLabel>Game menu</SectionLabel>
          <h1 className="mt-0.5 text-[22px] font-semibold tracking-[-0.02em] text-paper">
            {status.engine.clubName}
          </h1>
          <p className="mt-1 text-[13px] tabnum text-muted">
            {status.engine.managerName} · {status.engine.season} · {formatDate(status.engine.dateIso)}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={onBackToTitle}
            className="h-8 rounded-md border border-line bg-ink-850 px-3 text-[13px] text-muted hover:bg-ink-800 hover:text-paper"
          >
            ← Back to Title
          </button>
          <button
            type="button"
            onClick={() => onNavigate({ kind: "new_game" })}
            className="h-8 rounded-md border border-steel-400/45 bg-steel-400/12 px-3 text-[13px] font-medium text-steel-200 hover:bg-steel-400/20"
          >
            New career
          </button>
        </div>
      </div>

      {error ? <ErrorBlock message={error} /> : null}
      {message ? (
        <div className="rounded-md border border-emerald-400/25 bg-emerald-400/[0.06] px-3 py-2 text-[13px] text-emerald-200">
          {message}
        </div>
      ) : null}

      <div className="grid gap-3 lg:grid-cols-2">
        <Panel title="Career rules" bodyClassName="p-3.5">
          <div className="flex items-start justify-between gap-3">
            <div>
              <p className="text-[12px] font-medium text-paper">
                {editorEnabled ? "In-game editor available" : "Ironman career"}
              </p>
              <p className="mt-1 text-[13px] leading-relaxed text-muted">
                {editorEnabled
                  ? "This career allows editor changes. The setting is fixed for the life of the save."
                  : "The editor was disabled when this career began. It cannot be re-enabled."}
              </p>
            </div>
            <Badge tone={editorEnabled ? "amber" : "red"}>
              {editorEnabled ? "Editor on" : "Ironman"}
            </Badge>
          </div>
        </Panel>

        <Panel title="Save career" bodyClassName="flex flex-col gap-2 p-3">
          <div className="flex flex-col gap-2 sm:flex-row">
            <input
              value={saveName}
              onChange={(event) => setSaveName(event.target.value)}
              placeholder="Save name"
              className="h-9 min-w-0 flex-1 rounded-md border border-line bg-ink-950 px-2.5 text-[12px] text-paper outline-none placeholder:text-faint focus:border-steel-400/50"
            />
            <button
              type="button"
              onClick={() => void save()}
              disabled={busy === "save"}
              className="h-9 rounded-md border border-steel-400/40 bg-steel-400/12 px-3 text-[13px] font-medium text-steel-200 hover:bg-steel-400/20 disabled:opacity-45"
            >
              {busy === "save" ? "Saving…" : "Save"}
            </button>
          </div>
          <p className="text-[13px] tabnum text-faint">
            {status.engine.clubName} · {formatDate(status.engine.dateIso)} ·{" "}
            {editorEnabled ? "Editor on" : "Ironman"}
          </p>
        </Panel>
      </div>

      <Panel
        title={`Saved careers · ${saves?.length ?? 0}`}
        right={
          <button
            type="button"
            onClick={() => void loadSaves()}
            className="text-[13px] text-faint hover:text-paper"
          >
            Refresh
          </button>
        }
        bodyClassName="max-h-72 overflow-auto"
      >
        {saves === null ? (
          <LoadingBlock label="Loading saves" />
        ) : saves.length === 0 ? (
          <EmptyState title="No saved careers" body="Save this career to keep a permanent slot." />
        ) : (
          <table className="w-full min-w-[640px] border-collapse text-left text-[13px]">
            <thead className="sticky top-0 z-10 bg-ink-850">
              <tr>
                {["Save", "Club", "Season", "Date", "Rules", ""].map((label) => (
                  <th
                    key={label}
                    className="h-8 px-2 text-[12px] font-medium uppercase tracking-[0.12em] text-faint"
                  >
                    {label}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {saves.map((save) => (
                <tr key={save.id} className="h-[31px] border-b border-line/60 hover:bg-ink-800/40">
                  <td className="px-2 text-paper">
                    {save.name}
                    {save.autoSave ? (
                      <span className="ml-2 rounded border border-line px-1 py-0.5 text-[12px] text-faint">
                        Auto
                      </span>
                    ) : null}
                  </td>
                  <td className="px-2 text-muted">{save.clubName}</td>
                  <td className="px-2 tabnum text-muted">{save.seasonLabel}</td>
                  <td className="px-2 tabnum text-muted">{formatDate(save.gameDate)}</td>
                  <td className="px-2 text-[13px]">
                    <span className={save.editorEnabled ? "text-amber-300" : "text-red-300"}>
                      {save.editorEnabled ? "Editor" : "Ironman"}
                    </span>
                  </td>
                  <td className="px-2 text-right">
                    <div className="flex items-center justify-end gap-1.5">
                      {confirmDeleteId === save.id ? (
                        <>
                          <button
                            type="button"
                            onClick={() => void deleteSave(save)}
                            disabled={busy === `delete-${save.id}`}
                            className="h-7 whitespace-nowrap rounded border border-red-400/45 bg-red-400/12 px-2 text-[12px] font-semibold text-red-300 hover:bg-red-400/20 disabled:opacity-45"
                          >
                            {busy === `delete-${save.id}` ? "Deleting…" : "Confirm delete?"}
                          </button>
                          <button
                            type="button"
                            onClick={() => setConfirmDeleteId(null)}
                            disabled={busy === `delete-${save.id}`}
                            className="h-7 rounded border border-line bg-ink-900 px-2 text-[12px] text-muted hover:bg-ink-800 hover:text-paper disabled:opacity-45"
                          >
                            Cancel
                          </button>
                        </>
                      ) : (
                        <>
                          <button
                            type="button"
                            onClick={() => void load(save.id)}
                            disabled={busy === `load-${save.id}`}
                            className="h-7 rounded border border-line bg-ink-900 px-2 text-[13px] text-muted hover:bg-ink-800 hover:text-paper disabled:opacity-45"
                          >
                            {busy === `load-${save.id}` ? "Loading…" : "Load"}
                          </button>
                          <button
                            type="button"
                            onClick={() => setConfirmDeleteId(save.id)}
                            disabled={busy !== null}
                            className="h-7 rounded border border-line bg-ink-900 px-2 text-[12px] text-faint hover:border-red-400/40 hover:bg-red-400/10 hover:text-red-300 disabled:opacity-45"
                          >
                            Delete
                          </button>
                        </>
                      )}
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Panel>

      <Panel title="Export world pack" bodyClassName="flex flex-col gap-2 p-3">
        <p className="text-[13px] leading-relaxed text-muted">
          Save this world as a portable folder with nations, leagues, clubs, and players.
          Use it to start a new career from the same universe.
        </p>
        <div className="flex flex-col gap-2 sm:flex-row">
          <input
            value={exportDir}
            onChange={(event) => setExportDir(event.target.value)}
            placeholder="Output folder for the world pack"
            className="h-9 min-w-0 flex-1 rounded-md border border-line bg-ink-950 px-2.5 text-[12px] text-paper outline-none placeholder:text-faint focus:border-steel-400/50"
          />
          <button
            type="button"
            onClick={() => void browseExportDir()}
            className="inline-flex h-9 items-center justify-center gap-2 rounded-md border border-line bg-ink-850 px-3 text-[13px] text-muted hover:bg-ink-800 hover:text-paper"
          >
            <FolderIcon size={13} />
            Browse
          </button>
          <button
            type="button"
            onClick={() => void exportPack()}
            disabled={busy === "export"}
            className="h-9 rounded-md border border-amber-400/40 bg-amber-400/10 px-3 text-[13px] font-medium text-amber-300 hover:bg-amber-400/18 disabled:opacity-45"
          >
            {busy === "export" ? "Exporting…" : "Export"}
          </button>
        </div>
      </Panel>
    </div>
  );
}
