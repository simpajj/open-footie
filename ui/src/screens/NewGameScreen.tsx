import { useEffect, useMemo, useState } from "react";

import { commands } from "../bindings";
import {
  AlertIcon,
  CheckIcon,
  ChevronDownIcon,
  FolderIcon,
  ShieldIcon,
  SparkIcon,
  TrophyIcon,
} from "../components/icons";
import { ClubBadge } from "../components/ClubBadge";
import {
  Badge,
  EmptyState,
  ErrorBlock,
  LoadingBlock,
  PositionBadge,
  SectionLabel,
  type Navigate,
} from "../components/ui";
import { cn, formatMoney } from "../lib/format";
import type { ClubOption, WorldOptions, WorldPackIssue, WorldPackPreview } from "../lib/models";

type Mode = "procedural" | "pack";
type Step = 1 | 2 | 3;

const STEPS: Array<{ step: Step; label: string; detail: string }> = [
  { step: 1, label: "World", detail: "Setup" },
  { step: 2, label: "Club", detail: "Choose" },
  { step: 3, label: "Manager", detail: "Profile" },
];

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

function uniqueSorted(values: string[]): string[] {
  return [...new Set(values)].sort((first, second) => first.localeCompare(second));
}

function clubsFor(clubs: ClubOption[], nation: string | null, league: string | null): ClubOption[] {
  if (!nation) return clubs;
  const inNation = clubs.filter((club) => club.nation === nation);
  if (!league) return inNation;
  return inNation.filter((club) => club.leagueName === league);
}

export function NewGameScreen({
  onStarted,
  onCancel,
  onNavigate,
  initialMode,
}: {
  onStarted: () => Promise<void>;
  onCancel: () => void;
  onNavigate: Navigate;
  initialMode?: Mode;
}) {
  const [step, setStep] = useState<Step>(1);
  const [mode, setMode] = useState<Mode>(initialMode ?? "procedural");
  const [options, setOptions] = useState<WorldOptions | null>(null);
  const [loadingOptions, setLoadingOptions] = useState(true);
  const [managerName, setManagerName] = useState("Alex Newman");
  const [nationality, setNationality] = useState("England");
  const [seed, setSeed] = useState("");
  const [seasonStartYear, setSeasonStartYear] = useState(2025);
  const [clubId, setClubId] = useState<number | null>(null);
  const [editorEnabled, setEditorEnabled] = useState(true);

  const [packDir, setPackDir] = useState("");
  const [allowAutofill, setAllowAutofill] = useState(true);
  const [preview, setPreview] = useState<WorldPackPreview | null>(null);
  const [validating, setValidating] = useState(false);
  const [starting, setStarting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [nation, setNation] = useState<string | null>(null);
  const [league, setLeague] = useState<string | null>(null);

  useEffect(() => {
    setMode(initialMode ?? "procedural");
  }, [initialMode]);

  const previewSeed = useMemo(() => {
    const parsed = Number(seed);
    return seed.trim() !== "" && Number.isSafeInteger(parsed) && parsed >= 0 ? parsed : 42;
  }, [seed]);
  const previewSeason = useMemo(
    () =>
      Number.isInteger(seasonStartYear) && seasonStartYear >= 1900 && seasonStartYear <= 2100
        ? seasonStartYear
        : 2025,
    [seasonStartYear],
  );

  useEffect(() => {
    if (mode !== "procedural") {
      setLoadingOptions(false);
      return;
    }
    let cancelled = false;
    setLoadingOptions(true);
    setOptions(null);
    const timer = window.setTimeout(() => {
      void commands
        .getWorldOptionsForSeed(previewSeed, previewSeason)
        .then((next) => {
          if (cancelled) return;
          setOptions(next);
          setError(null);
        })
        .catch((cause: unknown) => {
          if (!cancelled) setError(cause instanceof Error ? cause.message : String(cause));
        })
        .finally(() => {
          if (!cancelled) setLoadingOptions(false);
        });
    }, 250);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [mode, previewSeed, previewSeason]);

  const clubOptions = useMemo<ClubOption[]>(() => {
    if (mode === "pack") return preview?.valid ? preview.clubOptions : [];
    return options?.clubs ?? [];
  }, [mode, options, preview]);

  const nations = useMemo(
    () => uniqueSorted(clubOptions.map((club) => club.nation)),
    [clubOptions],
  );
  const leagues = useMemo(
    () =>
      uniqueSorted(
        clubOptions.filter((club) => (nation ? club.nation === nation : true)).map((club) => club.leagueName),
      ),
    [clubOptions, nation],
  );
  const filteredClubs = useMemo(
    () => clubsFor(clubOptions, nation, league),
    [clubOptions, nation, league],
  );
  const selectedClub = useMemo(
    () => clubOptions.find((club) => club.id === clubId) ?? null,
    [clubOptions, clubId],
  );

  useEffect(() => {
    if (nations.length === 0) {
      setNation(null);
      return;
    }
    if (!nation || !nations.includes(nation)) {
      const target =
        clubOptions.find((club) => club.id === clubId)?.nation ?? nations[0] ?? null;
      setNation(target);
    }
  }, [nations, nation, clubOptions, clubId]);

  useEffect(() => {
    if (leagues.length === 0) {
      setLeague(null);
      return;
    }
    if (!league || !leagues.includes(league)) {
      const target =
        clubOptions.find((club) => club.id === clubId)?.leagueName ?? leagues[0] ?? null;
      setLeague(target);
    }
  }, [leagues, league, clubOptions, clubId]);

  useEffect(() => {
    if (filteredClubs.length === 0) {
      setClubId(null);
      return;
    }
    if (!filteredClubs.some((club) => club.id === clubId)) {
      setClubId(filteredClubs[0]!.id);
    }
  }, [filteredClubs, clubId]);

  useEffect(() => {
    if (clubOptions.length > 0 && clubId === null) {
      setClubId(clubOptions[0]!.id);
    }
  }, [clubOptions, clubId]);

  const nationalities = useMemo(() => {
    if (mode === "procedural") {
      return uniqueSorted((options?.nations ?? []).map((entry) => entry.name));
    }
    return uniqueSorted(clubOptions.map((club) => club.nation));
  }, [mode, options, clubOptions]);

  useEffect(() => {
    if (nationalities.length > 0 && !nationalities.includes(nationality)) {
      setNationality(nationalities[0]!);
    }
  }, [nationalities, nationality]);

  const browsePack = async () => {
    setError(null);
    try {
      const folder = await commands.pickDirectory("Choose a world pack folder");
      if (folder) {
        setPackDir(folder);
        setPreview(null);
      }
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    }
  };

  const validatePack = async () => {
    if (!packDir.trim()) {
      setError("Choose a world pack folder first.");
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
      if (next.valid && next.clubOptions.length > 0) {
        const first = next.clubOptions[0]!;
        setNation(first.nation);
        setLeague(first.leagueName);
        setClubId(first.id);
      }
    } catch (cause) {
      setPreview(null);
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setValidating(false);
    }
  };

  const randomClub = () => {
    const pool = filteredClubs.length > 0 ? filteredClubs : clubOptions;
    if (pool.length === 0) return;
    const choice = pool[Math.floor(Math.random() * pool.length)]!;
    setNation(choice.nation);
    setLeague(choice.leagueName);
    setClubId(choice.id);
  };

  const canAdvance = (() => {
    if (step === 1) {
      if (mode === "pack") return preview?.valid === true;
      return !loadingOptions && options !== null;
    }
    if (step === 2) return selectedClub !== null;
    return managerName.trim().length > 0 && nationality.trim().length > 0;
  })();

  const next = () => {
    if (!canAdvance) return;
    setError(null);
    setStep((current) => (current < 3 ? ((current + 1) as Step) : current));
  };

  const back = () => {
    setError(null);
    setStep((current) => (current > 1 ? ((current - 1) as Step) : current));
  };

  const start = async () => {
    if (!selectedClub) {
      setError("Choose a club before starting.");
      return;
    }
    setStarting(true);
    setError(null);
    try {
      if (mode === "procedural") {
        const parsedSeed = seed.trim() === "" ? undefined : Number(seed);
        if (
          parsedSeed !== undefined &&
          (!Number.isSafeInteger(parsedSeed) || parsedSeed < 0)
        ) {
          throw new Error("The seed must be a positive whole number, or left blank.");
        }
        if (!Number.isInteger(seasonStartYear) || seasonStartYear < 1900 || seasonStartYear > 2100) {
          throw new Error("Choose a season start year between 1900 and 2100.");
        }
        await commands.newGame({
          managerName: managerName.trim(),
          managerNationality: nationality,
          clubId: selectedClub.id,
          seed: parsedSeed ?? 42,
          seasonStartYear,
          editorEnabled,
        });
      } else {
        if (!preview?.valid) {
          throw new Error("Validate a world pack before starting.");
        }
        await commands.newGameFromWorldPack({
          packDir: packDir.trim(),
          managerName: managerName.trim(),
          managerNationality: nationality,
          clubId: selectedClub.id,
          allowAutofill,
          editorEnabled,
        });
      }
      await onStarted();
      onNavigate({ kind: "inbox" });
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setStarting(false);
    }
  };

  const issues = preview && !preview.valid ? groupIssues(preview.issues) : null;

  return (
    <div className="flex h-full min-h-0 flex-col gap-4 overflow-y-auto pr-0.5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <SectionLabel>New career</SectionLabel>
          <h1 className="mt-1 text-[22px] font-semibold tracking-[-0.02em] text-paper">
            Build your manager
          </h1>
        </div>
        <button
          type="button"
          onClick={onCancel}
          className="h-8 rounded-md border border-line bg-ink-850 px-3 text-[13px] text-muted hover:bg-ink-800 hover:text-paper"
        >
          Cancel
        </button>
      </div>

      <ol className="grid grid-cols-3 gap-2">
        {STEPS.map((entry) => {
          const active = entry.step === step;
          const complete = entry.step < step;
          return (
            <li
              key={entry.step}
              className={cn(
                "flex items-center gap-3 rounded-lg border px-3 py-2.5",
                active
                  ? "border-emerald-400/35 bg-emerald-400/[0.07]"
                  : "border-line bg-ink-900",
              )}
            >
              <span
                className={cn(
                  "flex h-6 w-6 shrink-0 items-center justify-center rounded-full border text-[13px] font-semibold tabnum",
                  active
                    ? "border-emerald-400/50 bg-emerald-400/15 text-emerald-300"
                    : complete
                      ? "border-emerald-400/30 bg-emerald-400/10 text-emerald-400"
                      : "border-line bg-ink-850 text-faint",
                )}
              >
                {complete ? <CheckIcon size={12} /> : entry.step}
              </span>
              <span className="min-w-0">
                <span className={cn("block text-[12px] font-medium", active ? "text-paper" : "text-muted")}>
                  {entry.label}
                </span>
                <span className="block text-[12px] uppercase tracking-[0.12em] text-faint">
                  {entry.detail}
                </span>
              </span>
            </li>
          );
        })}
      </ol>

      {error ? <ErrorBlock message={error} /> : null}

      {step === 1 ? (
        <div className="grid gap-3 xl:grid-cols-[minmax(0,1.15fr)_minmax(0,0.85fr)]">
          <div className="panel p-3.5">
            <SectionLabel>World source</SectionLabel>
            <div className="mt-2 grid gap-2 sm:grid-cols-2">
              <button
                type="button"
                onClick={() => {
                  setMode("procedural");
                  setPreview(null);
                }}
                className={cn(
                  "rounded-lg border px-3.5 py-3 text-left transition-colors",
                  mode === "procedural"
                    ? "border-emerald-400/40 bg-emerald-400/[0.07]"
                    : "border-line bg-ink-950 hover:bg-ink-850",
                )}
              >
                <span className="flex items-center gap-2 text-[12px] font-semibold text-paper">
                  <SparkIcon size={14} className={mode === "procedural" ? "text-emerald-300" : "text-faint"} />
                  Procedural world
                </span>
                <span className="mt-1 block text-[13px] leading-relaxed text-muted">
                  A fresh football universe. Leave the seed blank for the standard world.
                </span>
              </button>
              <button
                type="button"
                onClick={() => setMode("pack")}
                className={cn(
                  "rounded-lg border px-3.5 py-3 text-left transition-colors",
                  mode === "pack"
                    ? "border-emerald-400/40 bg-emerald-400/[0.07]"
                    : "border-line bg-ink-950 hover:bg-ink-850",
                )}
              >
                <span className="flex items-center gap-2 text-[12px] font-semibold text-paper">
                  <FolderIcon size={14} className={mode === "pack" ? "text-emerald-300" : "text-faint"} />
                  Import world pack
                </span>
                <span className="mt-1 block text-[13px] leading-relaxed text-muted">
                  Load a world pack folder with its nations, leagues, clubs, and players.
                </span>
              </button>
            </div>

            {mode === "procedural" ? (
              <>
                <div className="mt-4 grid gap-3 sm:grid-cols-2">
                <label className="flex flex-col gap-1.5">
                  <span className="text-[13px] text-faint">
                    Seed (optional)
                  </span>
                  <input
                    value={seed}
                    onChange={(event) => setSeed(event.target.value)}
                    inputMode="numeric"
                    placeholder="Standard world (42)"
                    className="h-9 rounded-md border border-line bg-ink-950 px-2.5 text-[12px] tabnum text-paper outline-none placeholder:text-faint focus:border-emerald-400/40"
                  />
                </label>
                <label className="flex flex-col gap-1.5">
                  <span className="text-[13px] text-faint">
                    Season start
                  </span>
                  <input
                    type="number"
                    min={1900}
                    max={2100}
                    value={seasonStartYear}
                    onChange={(event) => setSeasonStartYear(Number(event.target.value))}
                    className="h-9 rounded-md border border-line bg-ink-950 px-2.5 text-[12px] tabnum text-paper outline-none focus:border-emerald-400/40"
                  />
                </label>
                </div>
                {loadingOptions ? (
                  <p className="mt-2 flex items-center gap-2 text-[13px] text-faint">
                    <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-emerald-400" />
                    Generating the club preview…
                  </p>
                ) : null}
              </>
            ) : (
              <div className="mt-4 flex flex-col gap-3">
                <div className="flex flex-col gap-2 sm:flex-row">
                  <input
                    value={packDir}
                    onChange={(event) => {
                      setPackDir(event.target.value);
                      setPreview(null);
                    }}
                    placeholder="Path to the world pack folder"
                    className="h-9 min-w-0 flex-1 rounded-md border border-line bg-ink-950 px-2.5 text-[12px] text-paper outline-none placeholder:text-faint focus:border-emerald-400/40"
                  />
                  <button
                    type="button"
                    onClick={() => void browsePack()}
                    className="inline-flex h-9 items-center justify-center gap-2 rounded-md border border-line bg-ink-850 px-3 text-[13px] text-muted hover:bg-ink-800 hover:text-paper"
                  >
                    <FolderIcon size={13} />
                    Browse
                  </button>
                  <button
                    type="button"
                    onClick={() => void validatePack()}
                    disabled={validating}
                    className="inline-flex h-9 items-center justify-center rounded-md border border-emerald-400/40 bg-emerald-400/12 px-3 text-[13px] font-medium text-emerald-300 hover:bg-emerald-400/20 disabled:opacity-45"
                  >
                    {validating ? "Checking…" : "Validate"}
                  </button>
                </div>
                <label className="flex items-center gap-2 text-[13px] text-muted">
                  <input
                    type="checkbox"
                    checked={allowAutofill}
                    onChange={(event) => {
                      setAllowAutofill(event.target.checked);
                      setPreview(null);
                    }}
                    className="accent-emerald-500"
                  />
                  Fill short squads with deterministic youth players
                </label>

                {preview?.valid ? (
                  <div className="rounded-lg border border-emerald-400/25 bg-emerald-400/[0.05] px-3 py-2.5">
                    <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
                      <span className="text-[12px] font-semibold text-paper">{preview.worldName}</span>
                      <Badge tone="emerald">Pack ready</Badge>
                      <span className="text-[13px] text-muted">
                        {preview.nations} nations · {preview.leagues} leagues · {preview.clubs} clubs ·{" "}
                        {preview.players} players
                      </span>
                    </div>
                    <p className="mt-1 text-[13px] text-faint">
                      The pack loads into an isolated world. Existing careers stay untouched.
                    </p>
                  </div>
                ) : null}

                {issues ? (
                  <div className="rounded-lg border border-red-400/25 bg-red-400/[0.04]">
                    <div className="flex items-center gap-2 border-b border-red-400/20 px-3 py-2 text-[13px] font-medium text-red-300">
                      <AlertIcon size={13} />
                      {preview?.issues.length ?? 0} issue{(preview?.issues.length ?? 0) === 1 ? "" : "s"} to fix
                    </div>
                    <div className="max-h-56 overflow-y-auto">
                      {[...issues.entries()].map(([file, entities]) => (
                        <div key={file} className="border-b border-line last:border-b-0">
                          <p className="bg-ink-950/60 px-3 py-1 text-[13px] font-medium text-amber-300">
                            {file}
                          </p>
                          {[...entities.entries()].map(([entity, entries]) => (
                            <div key={entity} className="px-3 py-1.5">
                              <p className="text-[13px] text-faint">{entity}</p>
                              <ul className="mt-0.5 space-y-0.5">
                                {entries.map((issue, index) => (
                                  <li key={index} className="text-[13px] leading-relaxed text-red-300/90">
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
              </div>
            )}
          </div>

          <div className="flex flex-col gap-3">
            <div className="panel p-3.5">
              <SectionLabel>Career rules</SectionLabel>
              <label className="mt-2 flex items-start gap-3 rounded-lg border border-line bg-ink-950 px-3 py-3">
                <span className="relative mt-0.5 flex h-4 w-7 shrink-0 items-center">
                  <input
                    type="checkbox"
                    checked={editorEnabled}
                    onChange={(event) => setEditorEnabled(event.target.checked)}
                    className="peer sr-only"
                  />
                  <span className="absolute inset-0 rounded-full border border-line bg-ink-700 transition-colors peer-checked:border-emerald-400/50 peer-checked:bg-emerald-400/25" />
                  <span className="absolute left-0.5 h-3 w-3 rounded-full bg-slate-400 transition-transform peer-checked:translate-x-3 peer-checked:bg-emerald-300" />
                </span>
                <span>
                  <span className="block text-[12px] font-medium text-paper">
                    Allow in-game editor
                  </span>
                  <span className="mt-0.5 block text-[13px] leading-relaxed text-muted">
                    Turn this off for Ironman. The editor stays locked for the life of the save.
                    {!editorEnabled ? " This career is Ironman." : ""}
                  </span>
                </span>
              </label>
            </div>

            <div className="panel flex-1 p-3.5">
              <SectionLabel>What happens next</SectionLabel>
              <ol className="mt-2 space-y-2 text-[13px] leading-relaxed text-muted">
                <li className="flex gap-2">
                  <span className="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-emerald-400/70" />
                  Pick a nation, division, and club with a full preview.
                </li>
                <li className="flex gap-2">
                  <span className="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-amber-400/70" />
                  Set your manager name and nationality.
                </li>
                <li className="flex gap-2">
                  <span className="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-sky-400/70" />
                  Land in an inbox with the board brief, squad report, and transfer status.
                </li>
              </ol>
            </div>
          </div>
        </div>
      ) : null}

      {step === 2 ? (
        <div className="flex min-h-0 flex-1 flex-col gap-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <p className="text-[13px] text-muted">
              {mode === "pack" ? preview?.worldName : "Procedural world"} · choose where to start
            </p>
            <button
              type="button"
              onClick={randomClub}
              disabled={clubOptions.length === 0}
              className="inline-flex h-8 items-center gap-2 rounded-md border border-line bg-ink-850 px-3 text-[13px] text-muted hover:bg-ink-800 hover:text-paper disabled:opacity-40"
            >
              <ShieldIcon size={13} />
              Random club
            </button>
          </div>

          {loadingOptions && mode === "procedural" ? (
            <div className="panel min-h-[380px]">
              <LoadingBlock label="Loading clubs" />
            </div>
          ) : clubOptions.length === 0 ? (
            <div className="panel min-h-[320px]">
              <EmptyState title="No clubs loaded" body="Validate a world pack to browse its clubs." />
            </div>
          ) : (
            <div className="grid min-h-[420px] flex-1 gap-2 lg:grid-cols-[150px_190px_minmax(0,1fr)]">
              <div className="panel flex min-h-0 flex-col overflow-hidden">
                <p className="border-b border-line px-3 py-2 text-[12px] font-semibold uppercase tracking-[0.14em] text-faint">
                  Nation
                </p>
                <ul className="min-h-0 flex-1 overflow-y-auto p-1">
                  {nations.map((entry) => (
                    <li key={entry}>
                      <button
                        type="button"
                        onClick={() => {
                          setNation(entry);
                          setLeague(null);
                        }}
                        className={cn(
                          "flex w-full items-center justify-between rounded-md px-2.5 py-2 text-left text-[12px]",
                          nation === entry
                            ? "bg-emerald-400/10 text-emerald-200"
                            : "text-muted hover:bg-ink-800 hover:text-paper",
                        )}
                      >
                        <span className="truncate">{entry}</span>
                        <span className="text-[13px] tabnum text-faint">
                          {clubOptions.filter((club) => club.nation === entry).length}
                        </span>
                      </button>
                    </li>
                  ))}
                </ul>
              </div>

              <div className="panel flex min-h-0 flex-col overflow-hidden">
                <p className="border-b border-line px-3 py-2 text-[12px] font-semibold uppercase tracking-[0.14em] text-faint">
                  Division
                </p>
                <ul className="min-h-0 flex-1 overflow-y-auto p-1">
                  {leagues.map((entry) => {
                    const count = clubOptions.filter(
                      (club) => club.nation === nation && club.leagueName === entry,
                    ).length;
                    return (
                      <li key={entry}>
                        <button
                          type="button"
                          onClick={() => setLeague(entry)}
                          className={cn(
                            "flex w-full flex-col rounded-md px-2.5 py-2 text-left",
                            league === entry
                              ? "bg-emerald-400/10 text-emerald-200"
                              : "text-muted hover:bg-ink-800 hover:text-paper",
                          )}
                        >
                          <span className="truncate text-[12px]">{entry}</span>
                          <span className="text-[13px] text-faint">
                            {count} {count === 1 ? "club" : "clubs"}
                          </span>
                        </button>
                      </li>
                    );
                  })}
                </ul>
              </div>

              <div className="flex min-h-0 flex-col gap-2">
                <div className="panel flex min-h-[170px] flex-1 flex-col overflow-hidden">
                  <div className="flex items-center justify-between border-b border-line px-3 py-2">
                    <p className="text-[12px] font-semibold uppercase tracking-[0.14em] text-faint">
                      Club · {filteredClubs.length}
                    </p>
                    <span className="text-[13px] text-faint">{league ?? "All divisions"}</span>
                  </div>
                  <ul className="min-h-0 flex-1 overflow-y-auto p-1">
                    {filteredClubs.map((club) => (
                      <li key={club.id}>
                        <button
                          type="button"
                          onClick={() => setClubId(club.id)}
                          className={cn(
                            "flex w-full items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left",
                            club.id === clubId
                              ? "bg-emerald-400/10"
                              : "hover:bg-ink-800",
                          )}
                        >
                          <ClubBadge
                            shortName={club.shortName}
                            primaryColor={club.primaryColor}
                            secondaryColor={club.secondaryColor}
                            badgeShape={club.badgeShape}
                            badgePattern={club.badgePattern}
                            badgeMotif={club.badgeMotif}
                            badgeEstablished={club.badgeEstablished}
                            badgeText={club.badgeText}
                            size="sm"
                          />
                          <span className="min-w-0 flex-1">
                            <span
                              className={cn(
                                "block truncate text-[12px]",
                                club.id === clubId ? "text-emerald-200" : "text-paper",
                              )}
                            >
                              {club.name}
                            </span>
                            <span className="block truncate text-[13px] text-faint">
                              {club.boardExpectation} · {formatMoney(club.balance)}
                            </span>
                          </span>
                          <span className="text-[13px] tabnum text-faint">{club.shortName}</span>
                        </button>
                      </li>
                    ))}
                  </ul>
                </div>

                {selectedClub ? (
                  <div className="panel shrink-0 p-3">
                    <div className="flex items-start justify-between gap-3">
                      <div className="flex min-w-0 items-center gap-3">
                        <ClubBadge
                          shortName={selectedClub.shortName}
                          primaryColor={selectedClub.primaryColor}
                          secondaryColor={selectedClub.secondaryColor}
                          badgeShape={selectedClub.badgeShape}
                          badgePattern={selectedClub.badgePattern}
                          badgeMotif={selectedClub.badgeMotif}
                          badgeEstablished={selectedClub.badgeEstablished}
                          badgeText={selectedClub.badgeText}
                          size="md"
                          title={selectedClub.name}
                        />
                        <div className="min-w-0">
                          <p className="truncate text-[15px] font-semibold text-paper">
                            {selectedClub.name}
                          </p>
                          <p className="truncate text-[13px] text-muted">
                            {selectedClub.leagueName} · {selectedClub.nation}
                          </p>
                          <p className="mt-0.5 text-[13px] text-faint">
                            {selectedClub.boardExpectation}
                          </p>
                        </div>
                      </div>
                      <Badge tone="amber">
                        <TrophyIcon size={11} />
                        Rep {selectedClub.reputation}/20
                      </Badge>
                    </div>
                    <div className="mt-3 grid grid-cols-2 gap-x-4 gap-y-1 border-t border-line pt-2 text-[13px] sm:grid-cols-4">
                      <div>
                        <p className="text-faint">Stadium</p>
                        <p className="truncate text-paper">{selectedClub.stadiumName}</p>
                      </div>
                      <div>
                        <p className="text-faint">Capacity</p>
                        <p className="tabnum text-paper">
                          {selectedClub.stadiumCapacity.toLocaleString("en-GB")}
                        </p>
                      </div>
                      <div>
                        <p className="text-faint">Balance</p>
                        <p className="tabnum text-paper">{formatMoney(selectedClub.balance)}</p>
                      </div>
                      <div>
                        <p className="text-faint">Wage budget</p>
                        <p className="tabnum text-paper">{formatMoney(selectedClub.wageBudget)}</p>
                      </div>
                    </div>
                    {selectedClub.topPlayers.length > 0 ? (
                      <div className="mt-2 border-t border-line pt-2">
                        <p className="text-[12px] font-semibold uppercase tracking-[0.14em] text-faint">
                          Top players
                        </p>
                        <div className="mt-1 grid gap-1 sm:grid-cols-3">
                          {selectedClub.topPlayers.map((player) => (
                            <div
                              key={player.id}
                              className="flex items-center gap-2 rounded-md border border-line bg-ink-950 px-2 py-1"
                            >
                              <PositionBadge
                                code={player.position}
                                group={player.positionGroup}
                                className="h-[21px] min-w-[30px] text-[12px]"
                              />
                              <span className="min-w-0 flex-1 truncate text-[13px] text-paper">
                                {player.name}
                              </span>
                              <span className="text-[13px] tabnum text-faint">
                                {player.currentAbility}
                              </span>
                            </div>
                          ))}
                        </div>
                      </div>
                    ) : null}
                  </div>
                ) : null}
              </div>
            </div>
          )}
        </div>
      ) : null}

      {step === 3 ? (
        <div className="grid gap-3 xl:grid-cols-[minmax(0,1fr)_minmax(320px,0.7fr)]">
          <div className="panel p-4">
            <SectionLabel>Manager profile</SectionLabel>
            <div className="mt-3 grid gap-3 sm:grid-cols-2">
              <label className="flex flex-col gap-1.5">
                <span className="text-[13px] text-faint">
                  Manager name
                </span>
                <input
                  value={managerName}
                  onChange={(event) => setManagerName(event.target.value)}
                  placeholder="Your name"
                  className="h-10 rounded-md border border-line bg-ink-950 px-3 text-[13px] text-paper outline-none placeholder:text-faint focus:border-emerald-400/40"
                />
              </label>
              <label className="flex flex-col gap-1.5">
                <span className="text-[13px] text-faint">
                  Nationality
                </span>
                <span className="relative">
                  <select
                    value={nationality}
                    onChange={(event) => setNationality(event.target.value)}
                    className="h-10 w-full appearance-none rounded-md border border-line bg-ink-950 px-3 pr-8 text-[13px] text-paper outline-none focus:border-emerald-400/40"
                  >
                    {nationalities.map((entry) => (
                      <option key={entry} value={entry} className="bg-ink-900">
                        {entry}
                      </option>
                    ))}
                  </select>
                  <ChevronDownIcon
                    size={14}
                    className="pointer-events-none absolute right-2.5 top-1/2 -translate-y-1/2 text-faint"
                  />
                </span>
              </label>
            </div>
            <p className="mt-3 text-[13px] leading-relaxed text-faint">
              Your name and nationality are stored with this career and shown in the header.
            </p>
          </div>

          <div className="panel p-4">
            <SectionLabel>Ready to go</SectionLabel>
            {selectedClub ? (
              <div className="mt-3 flex items-center gap-3">
                <ClubBadge
                  shortName={selectedClub.shortName}
                  primaryColor={selectedClub.primaryColor}
                  secondaryColor={selectedClub.secondaryColor}
                  badgeShape={selectedClub.badgeShape}
                  badgePattern={selectedClub.badgePattern}
                  badgeMotif={selectedClub.badgeMotif}
                  badgeEstablished={selectedClub.badgeEstablished}
                  badgeText={selectedClub.badgeText}
                  size="md"
                  title={selectedClub.name}
                />
                <div className="min-w-0">
                  <p className="truncate text-[14px] font-semibold text-paper">{selectedClub.name}</p>
                  <p className="truncate text-[13px] text-muted">
                    {selectedClub.leagueName} · {selectedClub.boardExpectation}
                  </p>
                </div>
              </div>
            ) : null}
            <dl className="mt-3 space-y-1 border-t border-line pt-2 text-[13px]">
              <div className="flex justify-between gap-3">
                <dt className="text-faint">World</dt>
                <dd className="truncate text-right text-muted">
                  {mode === "pack" ? preview?.worldName ?? "Imported pack" : "Procedural"}
                </dd>
              </div>
              <div className="flex justify-between gap-3">
                <dt className="text-faint">Manager</dt>
                <dd className="truncate text-right text-muted">{managerName || "—"}</dd>
              </div>
              <div className="flex justify-between gap-3">
                <dt className="text-faint">Nationality</dt>
                <dd className="truncate text-right text-muted">{nationality || "—"}</dd>
              </div>
              <div className="flex justify-between gap-3">
                <dt className="text-faint">Editor</dt>
                <dd className={editorEnabled ? "text-amber-300" : "text-red-300"}>
                  {editorEnabled ? "Available" : "Ironman lock"}
                </dd>
              </div>
            </dl>
          </div>
        </div>
      ) : null}

      <div className="flex items-center justify-between gap-3 border-t border-line pt-3">
        <button
          type="button"
          onClick={back}
          disabled={step === 1 || starting}
          className="h-9 rounded-md border border-line bg-ink-850 px-3 text-[13px] text-muted hover:bg-ink-800 hover:text-paper disabled:opacity-35"
        >
          Back
        </button>
        <div className="flex items-center gap-2">
          {step < 3 ? (
            <button
              type="button"
              onClick={next}
              disabled={!canAdvance}
              className="h-9 min-w-[130px] rounded-md border border-emerald-400/45 bg-emerald-400/12 px-4 text-[13px] font-semibold text-emerald-300 hover:bg-emerald-400/20 disabled:opacity-35"
            >
              Continue
            </button>
          ) : (
            <button
              type="button"
              onClick={() => void start()}
              disabled={starting || !canAdvance}
              className="h-9 min-w-[150px] rounded-md border border-emerald-400/50 bg-emerald-400/15 px-4 text-[13px] font-semibold text-emerald-300 hover:bg-emerald-400/25 disabled:opacity-40"
            >
              {starting ? "Starting…" : "Start career"}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
