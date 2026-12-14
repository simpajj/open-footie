import { useEffect, useMemo, useState } from "react";

import { commands } from "../bindings";
import { ErrorBlock, LoadingBlock, Panel, type Navigate } from "../components/ui";
import { cn } from "../lib/format";
import type { ClubOption, WorldOptions, WorldPackIssue, WorldPackPreview } from "../lib/models";

type Mode = "procedural" | "pack";

function clubGroups(clubs: ClubOption[]): Map<string, ClubOption[]> {
  const groups = new Map<string, ClubOption[]>();
  for (const club of clubs) {
    const key = `${club.nation} · ${club.leagueName}`;
    const group = groups.get(key) ?? [];
    group.push(club);
    groups.set(key, group);
  }
  return groups;
}

function groupIssues(issues: WorldPackIssue[]): Map<string, Map<string, WorldPackIssue[]>> {
  const byFile = new Map<string, Map<string, WorldPackIssue[]>>();
  for (const issue of issues) {
    const entity = issue.entityId ?? "(file)";
    const file = byFile.get(issue.file) ?? new Map<string, WorldPackIssue[]>();
    const entries = file.get(entity) ?? [];
    entries.push(issue);
    file.set(entity, entries);
    byFile.set(issue.file, file);
  }
  return byFile;
}

function ClubSelect({
  clubs,
  value,
  onChange,
  id,
}: {
  clubs: ClubOption[];
  value: number;
  onChange: (clubId: number) => void;
  id: string;
}) {
  const groups = useMemo(() => clubGroups(clubs), [clubs]);
  return (
    <select
      id={id}
      value={value}
      onChange={(event) => onChange(Number(event.target.value))}
      className="h-8 w-full border border-line bg-ink-950 px-2 text-[11px] text-paper outline-none focus:border-mint/50"
    >
      {[...groups.entries()].map(([group, entries]) => (
        <optgroup key={group} label={group}>
          {entries.map((club) => (
            <option key={club.id} value={club.id}>
              {club.name} ({club.shortName}) · rep {club.reputation}
            </option>
          ))}
        </optgroup>
      ))}
    </select>
  );
}

export function NewGameScreen({
  onStarted,
  onNavigate,
  defaultClubId,
}: {
  onStarted: () => Promise<void>;
  onNavigate: Navigate;
  defaultClubId: number;
}) {
  const [mode, setMode] = useState<Mode>("procedural");
  const [options, setOptions] = useState<WorldOptions | null>(null);
  const [loadingOptions, setLoadingOptions] = useState(true);
  const [managerName, setManagerName] = useState("A. Newman");
  const [seed, setSeed] = useState(42);
  const [seasonStartYear, setSeasonStartYear] = useState(2025);
  const [clubId, setClubId] = useState(defaultClubId);
  const [editorEnabled, setEditorEnabled] = useState(true);

  const [packDir, setPackDir] = useState("");
  const [allowAutofill, setAllowAutofill] = useState(true);
  const [preview, setPreview] = useState<WorldPackPreview | null>(null);
  const [packClubId, setPackClubId] = useState(0);
  const [validating, setValidating] = useState(false);
  const [starting, setStarting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLoadingOptions(true);
    void commands
      .getWorldOptions()
      .then((next) => {
        if (cancelled) return;
        setOptions(next);
        if (!next.clubs.some((club) => club.id === defaultClubId)) {
          setClubId(next.clubs[0]?.id ?? 1);
        }
      })
      .catch((cause: unknown) => {
        if (!cancelled) setError(cause instanceof Error ? cause.message : String(cause));
      })
      .finally(() => {
        if (!cancelled) setLoadingOptions(false);
      });
    return () => {
      cancelled = true;
    };
  }, [defaultClubId]);

  const validatePack = async () => {
    if (!packDir.trim()) {
      setError("Enter the folder that contains manifest.json and the four entity files.");
      return;
    }
    setValidating(true);
    setError(null);
    try {
      const next = await commands.inspectWorldPack({
        packDir: packDir.trim(),
        allowAutofill,
      });
      setPreview(next);
      setPackClubId(next.clubOptions[0]?.id ?? 0);
    } catch (cause) {
      setPreview(null);
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setValidating(false);
    }
  };

  const start = async () => {
    if (!managerName.trim()) {
      setError("A manager name is required.");
      return;
    }
    setStarting(true);
    setError(null);
    try {
      if (mode === "procedural") {
        await commands.newGame({
          managerName: managerName.trim(),
          clubId,
          seed,
          seasonStartYear,
          editorEnabled,
        });
      } else {
        if (!preview?.valid || packClubId === 0) {
          setError("Validate a world pack and choose a club first.");
          return;
        }
        await commands.newGameFromWorldPack({
          packDir: packDir.trim(),
          managerName: managerName.trim(),
          clubId: packClubId,
          allowAutofill,
          editorEnabled,
        });
      }
      await onStarted();
      onNavigate({ kind: "squad" });
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setStarting(false);
    }
  };

  const issues = useMemo(
    () => (preview && !preview.valid ? groupIssues(preview.issues) : null),
    [preview],
  );

  return (
    <div className="flex h-full min-h-0 flex-col gap-2 overflow-y-auto pr-0.5">
      <div className="flex items-center justify-between border border-line bg-ink-900 px-3 py-2.5">
        <div>
          <h1 className="text-[13px] font-semibold tracking-[0.18em] text-paper">NEW CAREER</h1>
          <p className="mt-0.5 text-[10px] text-faint">
            Choose a generated world or start from a versioned five-file world pack.
          </p>
        </div>
        <button
          type="button"
          onClick={() => onNavigate({ kind: "squad" })}
          className="h-7 border border-line bg-ink-850 px-2.5 text-[10px] tracking-[0.08em] text-muted hover:border-mint/40 hover:text-mint"
        >
          CANCEL
        </button>
      </div>

      {error ? <ErrorBlock message={error} /> : null}

      <Panel title="WORLD SOURCE" bodyClassName="p-2.5">
        <div className="grid gap-2 sm:grid-cols-2">
          <button
            type="button"
            onClick={() => setMode("procedural")}
            className={cn(
              "border px-3 py-2 text-left",
              mode === "procedural"
                ? "border-mint/50 bg-mint/10"
                : "border-line bg-ink-950 hover:border-mint/30",
            )}
          >
            <p className={cn("text-[11px] font-semibold", mode === "procedural" ? "text-mint" : "text-paper")}>
              PROCEDURAL WORLD
            </p>
            <p className="mt-0.5 text-[10px] text-faint">
              120 clubs, three nations, deterministic seed. The standard openfootie universe.
            </p>
          </button>
          <button
            type="button"
            onClick={() => setMode("pack")}
            className={cn(
              "border px-3 py-2 text-left",
              mode === "pack"
                ? "border-mint/50 bg-mint/10"
                : "border-line bg-ink-950 hover:border-mint/30",
            )}
          >
            <p className={cn("text-[11px] font-semibold", mode === "pack" ? "text-mint" : "text-paper")}>
              IMPORT WORLD PACK (FOLDER)
            </p>
            <p className="mt-0.5 text-[10px] text-faint">
              manifest.json + nations, leagues, clubs, and players. Validation is strict.
            </p>
          </button>
        </div>
      </Panel>

      {mode === "procedural" ? (
        <Panel title="CAREER & CLUB" bodyClassName="p-2.5">
          {loadingOptions ? (
            <LoadingBlock label="LOADING CLUBS" />
          ) : !options ? (
            <ErrorBlock message="Could not load the club list." />
          ) : (
            <div className="grid gap-2 sm:grid-cols-2 xl:grid-cols-4">
              <label className="flex flex-col gap-1 text-[9px] tracking-[0.12em] text-faint">
                MANAGER
                <input
                  value={managerName}
                  onChange={(event) => setManagerName(event.target.value)}
                  className="h-8 border border-line bg-ink-950 px-2 text-[11px] tracking-normal text-paper outline-none focus:border-mint/50"
                />
              </label>
              <label className="flex flex-col gap-1 text-[9px] tracking-[0.12em] text-faint">
                SEED
                <input
                  type="number"
                  value={seed}
                  onChange={(event) => setSeed(Number(event.target.value))}
                  className="h-8 border border-line bg-ink-950 px-2 text-[11px] tabnum tracking-normal text-paper outline-none focus:border-mint/50"
                />
              </label>
              <label className="flex flex-col gap-1 text-[9px] tracking-[0.12em] text-faint">
                SEASON START
                <input
                  type="number"
                  min={1900}
                  max={9999}
                  value={seasonStartYear}
                  onChange={(event) => setSeasonStartYear(Number(event.target.value))}
                  className="h-8 border border-line bg-ink-950 px-2 text-[11px] tabnum tracking-normal text-paper outline-none focus:border-mint/50"
                />
              </label>
              <label className="flex flex-col gap-1 text-[9px] tracking-[0.12em] text-faint">
                YOUR CLUB
                <ClubSelect clubs={options.clubs} value={clubId} onChange={setClubId} id="new-game-club" />
              </label>
            </div>
          )}
        </Panel>
      ) : (
        <Panel title="WORLD PACK FOLDER" bodyClassName="flex flex-col gap-2 p-2.5">
          <div className="flex flex-col gap-2 sm:flex-row">
            <input
              value={packDir}
              onChange={(event) => {
                setPackDir(event.target.value);
                setPreview(null);
              }}
              placeholder="/path/to/world-pack"
              className="h-8 min-w-0 flex-1 border border-line bg-ink-950 px-2 text-[11px] text-paper outline-none placeholder:text-faint focus:border-mint/50"
            />
            <button
              type="button"
              onClick={() => void validatePack()}
              disabled={validating}
              className="h-8 border border-mint/50 bg-mint/10 px-3 text-[10px] font-semibold tracking-[0.12em] text-mint hover:bg-mint/20 disabled:opacity-50"
            >
              {validating ? "VALIDATING…" : "VALIDATE PACK"}
            </button>
          </div>
          <label className="flex items-center gap-2 text-[10px] text-muted">
            <input
              type="checkbox"
              checked={allowAutofill}
              onChange={(event) => {
                setAllowAutofill(event.target.checked);
                setPreview(null);
              }}
              className="accent-[#78f2ad]"
            />
            Auto-fill undersized squads with deterministic youth players
          </label>

          {preview?.valid ? (
            <div className="border border-mint/30 bg-mint/[0.04] p-2.5">
              <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[10px]">
                <span className="text-[11px] font-semibold text-mint">{preview.worldName}</span>
                <span className="text-faint">
                  {preview.nations} nations · {preview.leagues} leagues · {preview.clubs} clubs ·{" "}
                  {preview.players} players
                </span>
                {preview.seasonStartYear ? (
                  <span className="text-faint">Season {preview.seasonStartYear}</span>
                ) : null}
              </div>
              <div className="mt-2 grid gap-2 sm:grid-cols-2">
                <label className="flex flex-col gap-1 text-[9px] tracking-[0.12em] text-faint">
                  YOUR CLUB
                  <ClubSelect
                    clubs={preview.clubOptions}
                    value={packClubId}
                    onChange={setPackClubId}
                    id="pack-club"
                  />
                </label>
                <div className="flex items-end text-[10px] text-faint">
                  The pack imports into an isolated scratch database; your existing saves stay intact.
                </div>
              </div>
            </div>
          ) : null}

          {issues ? (
            <div className="border border-danger/35 bg-danger/[0.04]">
              <div className="border-b border-danger/25 px-2.5 py-1.5 text-[10px] font-semibold tracking-[0.12em] text-danger">
                PACK VALIDATION · {preview?.issues.length ?? 0} ISSUE
                {(preview?.issues.length ?? 0) === 1 ? "" : "S"}
              </div>
              <div className="max-h-72 overflow-auto">
                {[...issues.entries()].map(([file, entities]) => (
                  <div key={file} className="border-b border-line-soft/60 last:border-b-0">
                    <div className="bg-ink-850 px-2.5 py-1 text-[9px] font-semibold tracking-[0.12em] text-warn">
                      {file}
                    </div>
                    {[...entities.entries()].map(([entity, entries]) => (
                      <div key={entity} className="border-t border-line-soft/40 px-2.5 py-1.5">
                        <p className="text-[9px] tracking-[0.08em] text-faint">{entity}</p>
                        <ul className="mt-1 space-y-0.5">
                          {entries.map((issue, index) => (
                            <li key={index} className="text-[10px] leading-relaxed text-danger">
                              {issue.field ? `${issue.field}: ` : ""}
                              {issue.message}
                            </li>
                          ))}
                        </ul>
                      </div>
                    ))}
                  </div>
                ))}
              </div>
            </div>
          ) : null}
        </Panel>
      )}

      <Panel title="SAVE-LEVEL EDITOR LOCK" bodyClassName="p-2.5">
        <label className="flex items-start gap-2.5">
          <input
            type="checkbox"
            checked={editorEnabled}
            onChange={(event) => setEditorEnabled(event.target.checked)}
            className="mt-0.5 accent-[#78f2ad]"
          />
          <span>
            <span className="block text-[11px] font-semibold text-paper">Allow In-Game Editor</span>
            <span className="block text-[10px] leading-relaxed text-faint">
              Unchecking creates an Ironman save. The editor is locked permanently for this career
              and every editor command will be rejected by the Rust backend.
            </span>
          </span>
        </label>
      </Panel>

      <div className="flex items-center justify-between gap-2 border border-line bg-ink-900 px-3 py-2">
        <p className="text-[10px] text-faint">
          {mode === "procedural"
            ? "A fresh world is generated and saved to a new SQLite career slot."
            : "The validated pack becomes the active career after import."}
        </p>
        <button
          type="button"
          onClick={() => void start()}
          disabled={
            starting ||
            (mode === "procedural" && !options) ||
            (mode === "pack" && !preview?.valid)
          }
          className="h-8 min-w-[150px] border border-mint/55 bg-mint/15 px-3 text-[11px] font-bold tracking-[0.14em] text-mint hover:bg-mint/25 disabled:opacity-40"
        >
          {starting ? "STARTING…" : "START CAREER"}
        </button>
      </div>
    </div>
  );
}
