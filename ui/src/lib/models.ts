import type {
  ActionableAlertView,
  AdvanceReportView_Serialize,
  AppStatus_Serialize,
  AttributeDeltaView,
  AttributeView,
  BadgeMotifView,
  BadgePatternView,
  BadgeShapeView,
  ClubAnalyticsView_Serialize,
  ClubFinanceSummaryView,
  ContinentalCupView_Serialize,
  CupRoundView_Serialize,
  CupsView_Serialize,
  DeleteSaveResultView,
  DomesticCupView_Serialize,
  ContractHorizonGroupView,
  EnemyIntentView,
  DepthChartCandidateView,
  DepthChartSlotView_Serialize,
  ClubIdentityHistoryView_Serialize,
  ClubIdentitySummaryView,
  ClubIdentityView_Serialize,
  ClubMuseumView_Serialize,
  ClubOperationsView_Serialize,
  ClubOptionView,
  ClubPreviewPlayerView,
  ClubPreviewView_Serialize,
  ClubView_Serialize,
  FederationDirectiveView,
  FinanceLineView,
  FixtureView_Serialize,
  IdentityFitView,
  IdentityGapSummaryView_Serialize,
  IdentityMatchLogView,
  IdentityPresetView,
  IdentityPulseTagView,
  IdentityVerdictView,
  JobOfferView_Serialize,
  KitPatternView,
  MatchIdentityPulseView,
  FacilityCardView_Serialize,
  AcademySquadView_Serialize,
  InboxItemView,
  LeagueClubStatRowView,
  LeagueLeaderView,
  LeagueLeadersView,
  LeaguePlayerStatRowView,
  LeagueSummaryView,
  LeagueTableView,
  LeagueTacticalLandscapeView,
  LeaguePresetCountView,
  LeagueTacticalShiftView,
  LiveEventView_Serialize,
  LiveMatchView_Serialize,
  LivePlayerView_Serialize,
  LiveTeamView_Serialize,
  MatchPreviewPlayerView,
  NearSynergyView,
  MatchPreviewSideView_Serialize,
  MatchPreviewView_Serialize,
  ManagerBriefView_Serialize,
  HeadToHeadView,
  MatchReportView_Serialize,
  PendingFixtureView,
  PlayerCareerHonorView,
  PlayerCareerSeasonView_Serialize,
  SimProgressView,
  PlayerIdentityAuditView_Serialize,
  PlayerPreviewView_Serialize,
  PlayerProfileView_Serialize,
  PlayerRetrainingView_Serialize,
  PlayerRetrainingOptionView,
  PlayerSummaryView_Serialize,
  PositionFamiliarityView,
  PositionView,
  RecruitmentPriorityView,
  SaveSummaryView,
  ScoutFocusView_Serialize,
  SeasonWrappedView_Serialize,
  ShootoutView,
  ScoutingLeagueView,
  ScoutingNationView,
  ScoutingReportView_Serialize,
  SquadEthosView,
  SquadView_Serialize,
  TacticalAxesView,
  StaffView_Serialize,
  TacticsSlotView_Serialize,
  TacticsView_Serialize,
  WishlistBriefView_Serialize,
  TransferMarketView_Serialize,
  TransferNegotiationView_Serialize,
  TransferOfferView,
  SquadAgeProfileView,
  UnitReadinessView,
  WageEfficiencyPlayerView,
  WageEfficiencyView,
  WorldOptionsView,
  WorldPackIssueView_Serialize,
  WorldSearchResultView,
  WorldPackPreviewView_Serialize,
  CasinoHubView_Serialize,
  CasinoRunView_Serialize,
  CasinoLiveView_Serialize,
  ChaosMatchCalloutView_Serialize,
  ChaosMatchCalloutEvent_Serialize,
  CasinoPlayerView_Serialize,
  CasinoChallengeView,
  CasinoChallengeUnlockView,
  CasinoArchetypeView_Serialize,
  CasinoHallOfFameView,
  CasinoLifetimeStatsView,
  CasinoPayoutView,
  CasinoMatchSummaryView_Serialize,
  CasinoOpponentView_Serialize,
  CasinoRunSummaryView_Serialize,
  CasinoRunModifierView,
  CasinoPenaltyKickView_Serialize,
  CasinoShootoutView_Serialize,
  CasinoClassView,
  CasinoQuirkView,
  CasinoTrinketView,
  CasinoTrinketOfferView,
  CasinoRecruitView_Serialize,
  CasinoBloodBondView,
  CasinoBountyView_Serialize,
  CasinoFallenView_Serialize,
  CasinoCompendiumView,
  CasinoCompendiumClassView,
  CasinoCompendiumTrinketView,
  CasinoCompendiumQuirkView,
  CasinoClassProcView,
  CasinoBondProcView,
} from "../bindings";

export type AppStatus = AppStatus_Serialize;
export type PlayerSummary = PlayerSummaryView_Serialize;
export type PlayerPreview = PlayerPreviewView_Serialize;
export type ClubPreview = ClubPreviewView_Serialize;
export type ActionableAlert = ActionableAlertView;
export type EnemyIntent = EnemyIntentView;
export type NearSynergy = NearSynergyView;
export type WishlistBrief = WishlistBriefView_Serialize;
export type PlayerProfile = PlayerProfileView_Serialize;
export type PlayerRetraining = PlayerRetrainingView_Serialize;
export type PlayerRetrainingOption = PlayerRetrainingOptionView;
export type PositionFamiliarity = PositionFamiliarityView;
export type PositionCode = PositionView;
export type Squad = SquadView_Serialize;
export type Tactics = TacticsView_Serialize;
export type TacticsSlot = TacticsSlotView_Serialize;
export type LeagueSummary = LeagueSummaryView;
export type LeagueTable = LeagueTableView;
export type LeagueTacticalLandscape = LeagueTacticalLandscapeView;
export type LeaguePresetCount = LeaguePresetCountView;
export type LeagueTacticalShift = LeagueTacticalShiftView;
export type FederationDirective = FederationDirectiveView;
export type Fixture = FixtureView_Serialize;
export type MatchReport = MatchReportView_Serialize;
export type Club = ClubView_Serialize;
export type ClubAnalytics = ClubAnalyticsView_Serialize;
export type DepthChartSlot = DepthChartSlotView_Serialize;
export type DepthChartCandidate = DepthChartCandidateView;
export type ContractHorizonGroup = ContractHorizonGroupView;
export type SquadAgeProfile = SquadAgeProfileView;
export type WageEfficiency = WageEfficiencyView;
export type WageEfficiencyPlayer = WageEfficiencyPlayerView;
export type IdentityMatchLogEntry = IdentityMatchLogView;
export type IdentityGapSummary = IdentityGapSummaryView_Serialize;
export type UnitReadiness = UnitReadinessView;
export type RecruitmentPriority = RecruitmentPriorityView;
export type PlayerIdentityAudit = PlayerIdentityAuditView_Serialize;
export type IdentityVerdict = IdentityVerdictView;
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
export type AttributeDeltas = AttributeDeltaView;
export type DeadlineDay = NonNullable<TransferMarket["deadline"]>;
export type LiveMatch = LiveMatchView_Serialize;
export type LiveTeam = LiveTeamView_Serialize;
export type LivePlayer = LivePlayerView_Serialize;
export type LiveEvent = LiveEventView_Serialize;
export type MatchPreview = MatchPreviewView_Serialize;
export type MatchPreviewSide = MatchPreviewSideView_Serialize;
export type MatchPreviewPlayer = MatchPreviewPlayerView;
export type ManagerBrief = ManagerBriefView_Serialize;
export type HeadToHead = HeadToHeadView;
export type SeasonWrapped = SeasonWrappedView_Serialize;
export type SimProgress = SimProgressView;
export type PendingFixture = PendingFixtureView;
export type TransferMarket = TransferMarketView_Serialize;
export type TransferNegotiation = TransferNegotiationView_Serialize;
export type TransferOffer = TransferOfferView;
export type ScoutFocus = ScoutFocusView_Serialize;
export type ScoutingReport = ScoutingReportView_Serialize;
export type ScoutingNation = ScoutingNationView;
export type ScoutingLeague = ScoutingLeagueView;
export type ClubOption = ClubOptionView;
export type ClubPreviewPlayer = ClubPreviewPlayerView;
export type WorldOptions = WorldOptionsView;
export type WorldSearchResult = WorldSearchResultView;
export type LeagueLeaders = LeagueLeadersView;
export type LeagueLeader = LeagueLeaderView;
export type LeaguePlayerStatRow = LeaguePlayerStatRowView;
export type LeagueClubStatRow = LeagueClubStatRowView;
export type PlayerCareerSeason = PlayerCareerSeasonView_Serialize;
export type PlayerCareerHonor = PlayerCareerHonorView;
export type ClubFinanceSummary = ClubFinanceSummaryView;
export type Cups = CupsView_Serialize;
export type DomesticCup = DomesticCupView_Serialize;
export type ContinentalCup = ContinentalCupView_Serialize;
export type CupRound = CupRoundView_Serialize;
export type Shootout = ShootoutView;
export type ClubOperations = ClubOperationsView_Serialize;
export type ClubMuseum = ClubMuseumView_Serialize;
export type ClubEra = ClubMuseum["eras"][number];
export type ClubEraSeason = ClubEra["seasons"][number];
export type BestXi = ClubMuseum["bestXi"];
export type BestXiPlayer = BestXi["players"][number];
export type IconicNumber = ClubMuseum["iconicNumbers"][number];
export type IconicSuccessor = ClubMuseum["eligibleSuccessors"][number];
export type FormerClubPlayerView = ClubMuseum["formerPlayers"][number];
export type JobOffer = JobOfferView_Serialize;
export type FacilityCard = FacilityCardView_Serialize;
export type StaffMember = StaffView_Serialize;
export type AcademySquad = AcademySquadView_Serialize;
export type FinanceLine = FinanceLineView;
export type SaveSummary = SaveSummaryView;
export type DeleteSaveResult = DeleteSaveResultView;
export type WorldPackIssue = WorldPackIssueView_Serialize;
export type WorldPackPreview = WorldPackPreviewView_Serialize;

export type CasinoHubView = CasinoHubView_Serialize;
export type CasinoRunView = CasinoRunView_Serialize;
export type CasinoLiveView = CasinoLiveView_Serialize;
export type CasinoCallout = ChaosMatchCalloutView_Serialize;
export type ChaosCalloutEvent = ChaosMatchCalloutEvent_Serialize;
export type CasinoPlayer = CasinoPlayerView_Serialize;
export type CasinoChallenge = CasinoChallengeView;
export type CasinoChallengeUnlock = CasinoChallengeUnlockView;
export type CasinoArchetype = CasinoArchetypeView_Serialize;
export type CasinoHallOfFameEntry = CasinoHallOfFameView;
export type CasinoLifetimeStats = CasinoLifetimeStatsView;
export type CasinoPayout = CasinoPayoutView;
export type CasinoMatchSummary = CasinoMatchSummaryView_Serialize;
export type CasinoOpponent = CasinoOpponentView_Serialize;
export type CasinoRunSummary = CasinoRunSummaryView_Serialize;
export type CasinoRunModifier = CasinoRunModifierView;
export type CasinoPenaltyKick = CasinoPenaltyKickView_Serialize;
export type CasinoShootout = CasinoShootoutView_Serialize;
export type CasinoClass = CasinoClassView;
export type CasinoQuirk = CasinoQuirkView;
export type CasinoTrinket = CasinoTrinketView;
export type CasinoTrinketOffer = CasinoTrinketOfferView;
export type CasinoRecruit = CasinoRecruitView_Serialize;
export type CasinoBloodBond = CasinoBloodBondView;
export type CasinoBounty = CasinoBountyView_Serialize;
export type CasinoFallen = CasinoFallenView_Serialize;
export type CasinoCompendium = CasinoCompendiumView;
export type CasinoCompendiumClass = CasinoCompendiumClassView;
export type CasinoCompendiumTrinket = CasinoCompendiumTrinketView;
export type CasinoCompendiumQuirk = CasinoCompendiumQuirkView;
export type CasinoClassProc = CasinoClassProcView;
export type CasinoBondProc = CasinoBondProcView;

export type BadgeShape = BadgeShapeView;
export type BadgePattern = BadgePatternView;
export type BadgeMotif = BadgeMotifView;
export type KitPattern = KitPatternView;

export type PlayerMap = Map<number, PlayerSummary>;
export type ClubMap = Map<number, Club>;

export function playerMap(players: PlayerSummary[]): PlayerMap {
  return new Map(players.map((player) => [player.id, player]));
}
