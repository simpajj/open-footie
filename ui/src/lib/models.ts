import type {
  AdvanceReportView_Serialize,
  AppStatus_Serialize,
  AttributeView,
  ClubFinanceSummaryView,
  ClubIdentityHistoryView_Serialize,
  ClubIdentitySummaryView,
  ClubIdentityView_Serialize,
  ClubOperationsView_Serialize,
  ClubOptionView,
  ClubPreviewPlayerView,
  ClubView_Serialize,
  FinanceLineView,
  FixtureView_Serialize,
  IdentityFitView,
  IdentityPresetView,
  IdentityPulseTagView,
  MatchIdentityPulseView,
  FacilityCardView_Serialize,
  AcademySquadView_Serialize,
  InboxItemView,
  LeagueLeaderView,
  LeagueLeadersView,
  LeagueSummaryView,
  LeagueTableView,
  LiveEventView_Serialize,
  LiveMatchView_Serialize,
  LivePlayerView_Serialize,
  LiveTeamView_Serialize,
  MatchPreviewPlayerView,
  MatchPreviewSideView_Serialize,
  MatchPreviewView_Serialize,
  MatchReportView_Serialize,
  PendingFixtureView,
  SimProgressView,
  PlayerProfileView_Serialize,
  PlayerSummaryView_Serialize,
  SaveSummaryView,
  SquadEthosView,
  SquadView_Serialize,
  TacticalAxesView,
  StaffView_Serialize,
  TacticsSlotView_Serialize,
  TacticsView_Serialize,
  TransferMarketView_Serialize,
  TransferNegotiationView_Serialize,
  TransferOfferView,
  WorldOptionsView,
  WorldPackIssueView_Serialize,
  WorldSearchResultView,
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
export type ClubIdentity = ClubIdentityView_Serialize;
export type ClubIdentityHistory = ClubIdentityHistoryView_Serialize;
export type ClubIdentitySummary = ClubIdentitySummaryView;
export type MatchIdentityPulse = MatchIdentityPulseView;
export type IdentityPulseTag = IdentityPulseTagView;
export type IdentityFit = IdentityFitView;
export type IdentityPreset = IdentityPresetView;
export type SquadEthos = SquadEthosView;
export type TacticalAxes = TacticalAxesView;
export type InboxItem = InboxItemView;
export type AdvanceReport = AdvanceReportView_Serialize;
export type Attributes = AttributeView;
export type LiveMatch = LiveMatchView_Serialize;
export type LiveTeam = LiveTeamView_Serialize;
export type LivePlayer = LivePlayerView_Serialize;
export type LiveEvent = LiveEventView_Serialize;
export type MatchPreview = MatchPreviewView_Serialize;
export type MatchPreviewSide = MatchPreviewSideView_Serialize;
export type MatchPreviewPlayer = MatchPreviewPlayerView;
export type SimProgress = SimProgressView;
export type PendingFixture = PendingFixtureView;
export type TransferMarket = TransferMarketView_Serialize;
export type TransferNegotiation = TransferNegotiationView_Serialize;
export type TransferOffer = TransferOfferView;
export type ClubOption = ClubOptionView;
export type ClubPreviewPlayer = ClubPreviewPlayerView;
export type WorldOptions = WorldOptionsView;
export type WorldSearchResult = WorldSearchResultView;
export type LeagueLeaders = LeagueLeadersView;
export type LeagueLeader = LeagueLeaderView;
export type ClubFinanceSummary = ClubFinanceSummaryView;
export type ClubOperations = ClubOperationsView_Serialize;
export type FacilityCard = FacilityCardView_Serialize;
export type StaffMember = StaffView_Serialize;
export type AcademySquad = AcademySquadView_Serialize;
export type FinanceLine = FinanceLineView;
export type SaveSummary = SaveSummaryView;
export type WorldPackIssue = WorldPackIssueView_Serialize;
export type WorldPackPreview = WorldPackPreviewView_Serialize;

export type PlayerMap = Map<number, PlayerSummary>;
export type ClubMap = Map<number, Club>;

export function playerMap(players: PlayerSummary[]): PlayerMap {
  return new Map(players.map((player) => [player.id, player]));
}
