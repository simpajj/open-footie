import { ClubBadge } from "../components/ClubBadge";
import { EmptyState, EntityLink, LoadingBlock, Panel, type Navigate } from "../components/ui";
import { cn, formatShortDate, sortLabel } from "../lib/format";
import type { ContinentalCup, Cups, CupRound, DomesticCup, Fixture } from "../lib/models";

export function CupCompetitionView({
  cups,
  selection,
  userClubId,
  loading,
  onNavigate,
}: {
  cups: Cups | null;
  selection: string;
  userClubId: number;
  loading?: boolean;
  onNavigate: Navigate;
}) {
  if (loading && !cups) {
    return (
      <Panel title="Competitions" className="h-full">
        <LoadingBlock label="Loading cup draws" />
      </Panel>
    );
  }
  if (!cups) {
    return (
      <Panel title="Competitions" className="h-full">
        <EmptyState
          title="No cup data"
          body="Cup competitions are generated in pre-season and rolled over each summer."
        />
      </Panel>
    );
  }
  if (selection.startsWith("domestic:")) {
    const id = Number(selection.slice("domestic:".length));
    const cup = cups.domestic.find((entry) => entry.id === id) ?? null;
    return cup ? (
      <DomesticCupBracket cup={cup} userClubId={userClubId} onNavigate={onNavigate} />
    ) : (
      <Panel title="Domestic cup" className="h-full">
        <EmptyState title="Cup not found" />
      </Panel>
    );
  }
  if (selection === "continental" && cups.continental) {
    return (
      <ContinentalCupView
        cup={cups.continental}
        nationCoefficients={cups.nationCoefficients}
        activeEconomicWeather={cups.activeEconomicWeather}
        userClubId={userClubId}
        onNavigate={onNavigate}
      />
    );
  }
  return (
    <Panel title="Cup competition" className="h-full">
      <EmptyState
        title="Cup not available"
        body="This save has not generated cup competitions for the current season yet."
      />
    </Panel>
  );
}

function DomesticCupBracket({
  cup,
  userClubId,
  onNavigate,
}: {
  cup: DomesticCup;
  userClubId: number;
  onNavigate: Navigate;
}) {
  return (
    <div className="grid gap-3 xl:grid-cols-2">
      {cup.rounds.map((round) => (
        <RoundPanel key={round.stage} round={round} userClubId={userClubId} onNavigate={onNavigate} />
      ))}
    </div>
  );
}

function ContinentalCupView({
  cup,
  nationCoefficients,
  activeEconomicWeather,
  userClubId,
  onNavigate,
}: {
  cup: ContinentalCup;
  nationCoefficients: Cups["nationCoefficients"];
  activeEconomicWeather: Cups["activeEconomicWeather"];
  userClubId: number;
  onNavigate: Navigate;
}) {
  return (
    <div className="flex flex-col gap-3">
      <Panel title="Nation Coefficients & World Economy" bodyClassName="p-3">
        {activeEconomicWeather ? (
          <div className="mb-3 flex flex-wrap items-center gap-2 rounded border border-amber-400/35 bg-amber-400/10 px-3 py-2 text-[12px] text-amber-200">
            <span className="font-semibold uppercase tracking-[0.12em] text-amber-300">
              Economic Weather · {activeEconomicWeather.label}
            </span>
            <span>{activeEconomicWeather.description}</span>
            <span className="ml-auto tabnum text-amber-300/80">
              {activeEconomicWeather.seasonsRemaining} season
              {activeEconomicWeather.seasonsRemaining === 1 ? "" : "s"} remaining
            </span>
          </div>
        ) : (
          <p className="mb-2 text-[12px] text-faint">
            No active macro cycle. Nation coefficients roll over the last five Continental Cups.
          </p>
        )}
        <table className="w-full border-collapse text-left text-[13px]">
          <thead className="bg-ink-850 text-[11px] uppercase tracking-[0.1em] text-faint">
            <tr>
              <th className="h-7 px-2 text-center">#</th>
              <th className="h-7 px-2">Nation</th>
              <th className="h-7 px-2 text-right">5-yr pts</th>
              <th className="h-7 px-2 text-right">Last</th>
              <th className="h-7 px-2">Trend</th>
              <th className="h-7 px-2 text-right">Reputation</th>
              <th className="h-7 px-2 text-right">Regen</th>
              <th className="h-7 px-2 text-right">Broadcast</th>
            </tr>
          </thead>
          <tbody>
            {nationCoefficients.map((row) => (
              <tr key={row.nationId} className="border-b border-line-soft/60">
                <td className="h-8 px-2 text-center font-semibold tabnum text-paper">{row.rank}</td>
                <td className="px-2 font-medium text-paper">{row.nationName}</td>
                <td className="px-2 text-right tabnum text-paper">{(row.fiveYearPoints ?? 0).toFixed(1)}</td>
                <td className="px-2 text-right tabnum text-muted">{(row.lastSeasonPoints ?? 0).toFixed(1)}</td>
                <td
                  className={cn(
                    "px-2 font-semibold",
                    row.trend === "up"
                      ? "text-emerald-300"
                      : row.trend === "down"
                        ? "text-red-300"
                        : "text-faint",
                  )}
                >
                  {row.trend === "up" ? "↑" : row.trend === "down" ? "↓" : "→"}{" "}
                  <span className="text-[11px] tabnum">
                    {row.previousRank !== row.rank ? `${row.previousRank}→${row.rank}` : "steady"}
                  </span>
                </td>
                <td className="px-2 text-right tabnum text-muted">
                  {row.reputation}/20{" "}
                  <span
                    className={cn(
                      "text-[11px]",
                      row.reputationDelta > 0
                        ? "text-emerald-300"
                        : row.reputationDelta < 0
                          ? "text-red-300"
                          : "text-faint",
                    )}
                  >
                    ({row.reputationDelta >= 0 ? "+" : ""}
                    {row.reputationDelta})
                  </span>
                </td>
                <td className="px-2 text-right tabnum text-muted">
                  {row.regenQuality}/20{" "}
                  <span className="text-[11px] text-faint">
                    ({row.regenDelta >= 0 ? "+" : ""}
                    {row.regenDelta})
                  </span>
                </td>
                <td className="px-2 text-right tabnum text-muted">
                  {(row.broadcastMultiplier ?? 1).toFixed(3)}×{" "}
                  <span
                    className={cn(
                      "text-[11px]",
                      (row.broadcastDeltaPercent ?? 0) > 0
                        ? "text-emerald-300"
                        : (row.broadcastDeltaPercent ?? 0) < 0
                          ? "text-red-300"
                          : "text-faint",
                    )}
                  >
                    ({(row.broadcastDeltaPercent ?? 0) >= 0 ? "+" : ""}
                    {(row.broadcastDeltaPercent ?? 0).toFixed(0)}%)
                  </span>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </Panel>

      <div className="grid gap-3 lg:grid-cols-2">
        {cup.groups.map((group) => {
          const matchdays = groupFixturesByMatchday(group.fixtures);
          return (
          <Panel key={group.name} title={group.name} bodyClassName="p-0">
            <table className="w-full border-collapse text-left text-[13px]">
              <thead className="bg-ink-850 text-[11px] uppercase tracking-[0.1em] text-faint">
                <tr>
                  <th className="h-7 w-7 px-2 text-center">#</th>
                  <th className="h-7 px-2">Club</th>
                  <th className="h-7 w-8 px-1 text-right">P</th>
                  <th className="h-7 w-8 px-1 text-right">GD</th>
                  <th className="h-7 w-8 px-1 text-right">Pts</th>
                </tr>
              </thead>
              <tbody>
                {group.standings.map((row, index) => {
                  const isUser = row.clubId === userClubId;
                  const qualifies = index < 2;
                  return (
                    <tr
                      key={row.clubId}
                      className={cn(
                        "h-[29px] cursor-pointer border-b border-line-soft/60 hover:bg-ink-800/50",
                        isUser && "bg-emerald-400/[0.06]",
                      )}
                      onClick={() => onNavigate({ kind: "club", clubId: row.clubId })}
                    >
                      <td className={cn("px-2 text-center tabnum", qualifies ? "text-emerald-300" : "text-faint")}>
                        {index + 1}
                      </td>
                      <td className="px-2">
                        <div className="flex items-center gap-1.5">
                          <span className="w-7 text-[11px] tabnum text-faint">{row.clubShort}</span>
                          <EntityLink
                            kind="club"
                            id={row.clubId}
                            label={row.clubName}
                            onNavigate={onNavigate}
                            className="truncate text-paper"
                          />
                        </div>
                      </td>
                      <td className="px-1 text-right tabnum text-muted">{row.played}</td>
                      <td className="px-1 text-right tabnum text-muted">{sortLabel(row.goalDifference)}</td>
                      <td className="px-1 text-right font-semibold tabnum text-paper">{row.points}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
            <div className="border-t border-line px-2 py-2">
              <p className="mb-1.5 text-[11px] uppercase tracking-[0.12em] text-faint">Group fixtures</p>
              <div className="space-y-2">
                {matchdays.map(([matchday, fixtures]) => {
                  const playing = new Set<number>();
                  for (const fixture of fixtures) {
                    playing.add(fixture.homeClubId);
                    playing.add(fixture.awayClubId);
                  }
                  const byes = group.standings
                    .filter((row) => !playing.has(row.clubId))
                    .map((row) => ({ id: row.clubId, short: row.clubShort }));
                  return (
                    <div key={matchday}>
                      <div className="flex items-center justify-between px-1.5 pb-0.5 text-[10px] font-semibold uppercase tracking-[0.12em] text-faint">
                        <span>Matchday {matchday}</span>
                        <span className="tabnum">{formatShortDate(fixtures[0]?.dateIso ?? "")}</span>
                      </div>
                      <div className="space-y-0.5">
                        {fixtures.map((fixture) => (
                          <CupFixtureLine
                            key={fixture.id}
                            fixture={fixture}
                            userClubId={userClubId}
                            onNavigate={onNavigate}
                            dense
                          />
                        ))}
                      </div>
                      {byes.length > 0 ? (
                        <p className="flex flex-wrap items-center gap-x-1 px-1.5 pt-0.5 text-[10px] tracking-[0.04em] text-faint">
                          <span>Bye:</span>
                          {byes.map((bye, index) => (
                            <span key={bye.id} className="inline-flex items-center gap-1">
                              {index > 0 ? <span>·</span> : null}
                              <EntityLink
                                kind="club"
                                id={bye.id}
                                label={bye.short}
                                onNavigate={onNavigate}
                                className="font-normal text-faint"
                              />
                            </span>
                          ))}
                        </p>
                      ) : null}
                    </div>
                  );
                })}
              </div>
            </div>
          </Panel>
          );
        })}
      </div>

      <div className="grid gap-3 xl:grid-cols-3">
        {cup.knockout.map((round) => (
          <RoundPanel key={round.stage} round={round} userClubId={userClubId} onNavigate={onNavigate} />
        ))}
      </div>
    </div>
  );
}

function groupFixturesByMatchday(fixtures: Fixture[]): Array<[number, Fixture[]]> {
  const groups = new Map<number, Fixture[]>();
  for (const fixture of fixtures) {
    const list = groups.get(fixture.matchday) ?? [];
    list.push(fixture);
    groups.set(fixture.matchday, list);
  }
  return [...groups.entries()].sort((first, second) => first[0] - second[0]);
}

function RoundPanel({
  round,
  userClubId,
  onNavigate,
}: {
  round: CupRound;
  userClubId: number;
  onNavigate: Navigate;
}) {
  return (
    <Panel
      title={round.label}
      right={<span className="text-[12px] tabnum text-faint">{formatShortDate(round.dateIso)}</span>}
      bodyClassName="p-2"
    >
      {round.fixtures.length === 0 ? (
        <p className="px-1 py-2 text-[12px] text-faint">
          {round.drawn ? "No fixtures." : "Awaiting the previous round and the draw."}
        </p>
      ) : (
        <div className="space-y-1">
          {round.fixtures.map((fixture) => (
            <CupFixtureLine
              key={fixture.id}
              fixture={fixture}
              userClubId={userClubId}
              onNavigate={onNavigate}
            />
          ))}
        </div>
      )}
    </Panel>
  );
}

function CupFixtureLine({
  fixture,
  userClubId,
  onNavigate,
  dense = false,
}: {
  fixture: Fixture;
  userClubId: number;
  onNavigate: Navigate;
  dense?: boolean;
}) {
  const isUser = fixture.homeClubId === userClubId || fixture.awayClubId === userClubId;
  const clickable = fixture.played || isUser;
  return (
    <div
      className={cn(
        "flex items-center gap-2 rounded px-1.5 text-[12px]",
        dense ? "h-[23px]" : "h-[29px]",
        clickable && "cursor-pointer hover:bg-ink-800/60",
        isUser && "bg-emerald-400/[0.06]",
      )}
      onClick={() => {
        if (clickable) onNavigate({ kind: "match", fixtureId: fixture.id });
      }}
    >
      {!dense ? (
        <span className="w-11 shrink-0 text-[11px] tabnum text-faint">
          {formatShortDate(fixture.dateIso)}
        </span>
      ) : null}
      <div className="flex min-w-0 flex-1 items-center justify-end gap-1.5">
        <EntityLink
          kind="club"
          id={fixture.homeClubId}
          label={fixture.homeName}
          onNavigate={onNavigate}
          className={cn(
            "truncate text-right",
            fixture.homeClubId === userClubId ? "font-medium text-emerald-200" : "text-paper",
          )}
        />
        <ClubBadge
          shortName={fixture.homeShort}
          primaryColor={fixture.homePrimaryColor}
          secondaryColor={fixture.homeSecondaryColor}
          badgeShape={fixture.homeBadgeShape}
          badgePattern={fixture.homeBadgePattern}
          badgeMotif={fixture.homeBadgeMotif}
          size="xs"
        />
      </div>
      <div className="flex min-w-[62px] shrink-0 justify-center">
        {fixture.played ? (
          <div className="text-center">
            <span className="rounded border border-line bg-ink-900 px-1.5 py-0.5 text-[11px] font-semibold tabnum text-paper">
              {fixture.homeGoals}–{fixture.awayGoals}
            </span>
            {fixture.homePenalties !== null && fixture.awayPenalties !== null ? (
              <p className="mt-0.5 text-[10px] tabnum text-amber-300">
                pens {fixture.homePenalties}–{fixture.awayPenalties}
              </p>
            ) : null}
          </div>
        ) : (
          <span className="text-[11px] text-faint">v</span>
        )}
      </div>
      <div className="flex min-w-0 flex-1 items-center gap-1.5">
        <ClubBadge
          shortName={fixture.awayShort}
          primaryColor={fixture.awayPrimaryColor}
          secondaryColor={fixture.awaySecondaryColor}
          badgeShape={fixture.awayBadgeShape}
          badgePattern={fixture.awayBadgePattern}
          badgeMotif={fixture.awayBadgeMotif}
          size="xs"
        />
        <EntityLink
          kind="club"
          id={fixture.awayClubId}
          label={fixture.awayName}
          onNavigate={onNavigate}
          className={cn(
            "truncate",
            fixture.awayClubId === userClubId ? "font-medium text-emerald-200" : "text-paper",
          )}
        />
      </div>
    </div>
  );
}
