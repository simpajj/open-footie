import type {
  AdvanceReportView_Serialize,
  AppStatus_Serialize,
  AttributeView,
  ClubOptionView,
  ClubView_Serialize,
  FixtureView_Serialize,
  InboxItemView,
  LeagueSummaryView,
  LeagueTableView,
  LiveEventView_Serialize,
  LiveMatchView_Serialize,
  LivePlayerView_Serialize,
  LiveTeamView_Serialize,
  MatchReportView_Serialize,
  PendingFixtureView,
  PlayerProfileView_Serialize,
  PlayerSummaryView_Serialize,
  SaveSummaryView,
  SquadView_Serialize,
  TacticsSlotView_Serialize,
  TacticsView_Serialize,
  TransferMarketView_Serialize,
  TransferNegotiationView_Serialize,
  TransferOfferView,
  WorldOptionsView,
  WorldPackIssueView_Serialize,
  WorldPackPreviewView_Serialize,
} from "../bindings";

export type AppStatus = AppStatus_Serialize;
export type PlayerSummary = PlayerSummaryView_Serialize;
export type PlayerProfile = PlayerProfileView_Serialize;
export type Squad = SquadView_Serialize;
export type Tactics = TacticsView_Serialize;
export type TacticsSlot = TacticsSlotView_Serialize;
export type LeagueSummary = LeagueSummaryView;
export type LeagueTable = LeagueTableView;
export type Fixture = FixtureView_Serialize;
export type MatchReport = MatchReportView_Serialize;
export type Club = ClubView_Serialize;
export type InboxItem = InboxItemView;
export type AdvanceReport = AdvanceReportView_Serialize;
export type Attributes = AttributeView;
export type LiveMatch = LiveMatchView_Serialize;
export type LiveTeam = LiveTeamView_Serialize;
export type LivePlayer = LivePlayerView_Serialize;
export type LiveEvent = LiveEventView_Serialize;
export type PendingFixture = PendingFixtureView;
export type TransferMarket = TransferMarketView_Serialize;
export type TransferNegotiation = TransferNegotiationView_Serialize;
export type TransferOffer = TransferOfferView;
export type ClubOption = ClubOptionView;
export type WorldOptions = WorldOptionsView;
export type SaveSummary = SaveSummaryView;
export type WorldPackIssue = WorldPackIssueView_Serialize;
export type WorldPackPreview = WorldPackPreviewView_Serialize;

export type PlayerMap = Map<number, PlayerSummary>;
export type ClubMap = Map<number, Club>;

export function playerMap(players: PlayerSummary[]): PlayerMap {
  return new Map(players.map((player) => [player.id, player]));
}
