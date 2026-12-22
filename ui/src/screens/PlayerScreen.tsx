import { useEffect, useMemo, useRef, useState } from "react";

import { commands } from "../bindings";
import type {
  ForceTransferRequest_Deserialize,
  PlayerEditorRequest_Deserialize,
} from "../bindings";
import { IdentityFitBadge } from "../components/identity";
import {
  AlertIcon,
  CheckIcon,
  ChevronDownIcon,
  SearchIcon,
  StarIcon,
  TransferIcon,
  WalletIcon,
} from "../components/icons";
import {
  AttributeValue,
  Badge,
  EditorActions,
  EmptyState,
  EntityLink,
  ErrorBlock,
  LoadingBlock,
  Metric,
  MoraleMeter,
  Panel,
  PencilButton,
  PositionBadge,
  SavedPill,
  SectionLabel,
  Segmented,
  dirtyFieldClass,
  type Navigate,
} from "../components/ui";
import {
  attributeClass,
  cn,
  formatDate,
  formatMoney,
  ratingClass,
} from "../lib/format";
import type {
  AttributeDeltas,
  Attributes,
  PlayerProfile,
  PositionCode,
  Squad,
  TransferMarket,
  WorldOptions,
} from "../lib/models";
import {
  ATTRIBUTE_LABELS,
  isKeyAttribute,
  lastFiveRatings,
  preferredFoot,
  secondaryPositions,
  squadRole,
} from "../lib/player";

const TECHNICAL: Array<[keyof Attributes, string]> = [
  ["finishing", ATTRIBUTE_LABELS.finishing],
  ["passing", ATTRIBUTE_LABELS.passing],
  ["dribbling", ATTRIBUTE_LABELS.dribbling],
  ["tackling", ATTRIBUTE_LABELS.tackling],
  ["marking", ATTRIBUTE_LABELS.marking],
  ["crossing", ATTRIBUTE_LABELS.crossing],
  ["goalkeeping", ATTRIBUTE_LABELS.goalkeeping],
];

const MENTAL: Array<[keyof Attributes, string]> = [
  ["decisions", ATTRIBUTE_LABELS.decisions],
  ["vision", ATTRIBUTE_LABELS.vision],
  ["composure", ATTRIBUTE_LABELS.composure],
  ["workRate", ATTRIBUTE_LABELS.workRate],
  ["leadership", ATTRIBUTE_LABELS.leadership],
];

const PHYSICAL: Array<[keyof Attributes, string]> = [
  ["pace", ATTRIBUTE_LABELS.pace],
  ["stamina", ATTRIBUTE_LABELS.stamina],
  ["strength", ATTRIBUTE_LABELS.strength],
];

const POSITIONS: Array<[string, string]> = [
  ["GK", "Goalkeeper"],
  ["DC", "Centre-back"],
  ["DL", "Left-back"],
  ["DR", "Right-back"],
  ["DM", "Defensive midfielder"],
  ["MC", "Central midfielder"],
  ["AM", "Attacking midfielder"],
  ["AML", "Left winger"],
  ["AMR", "Right winger"],
  ["ST", "Striker"],
];

const ARCHETYPES: Array<[string, string]> = [
  ["wonderkid", "Wonderkid"],
  ["cult_hero", "Cult hero"],
  ["poacher", "Poacher"],
  ["free_agent_bargain", "Free agent bargain"],
  ["academy_graduate", "Academy graduate"],
  ["star", "Star"],
  ["squad_player", "Squad player"],
];

const TRAIT_OPTIONS: Array<{ code: string; label: string; description: string }> = [
  {
    code: "big_game_player",
    label: "Big Game Player",
    description:
      "Raises composure and finishing by about 4–5% in derbies, six-pointers, and cup knockouts.",
  },
  {
    code: "super_sub",
    label: "Super Sub",
    description:
      "Raises pace and composure by about 5% when coming off the bench from minute 60.",
  },
  {
    code: "hot_head",
    label: "Hot Head",
    description:
      "Slightly raises foul and yellow-card risk in big matches or under high press and man-marking.",
  },
  {
    code: "model_pro",
    label: "Model Pro",
    description:
      "More resilient morale in poor form and unlocks passive youth mentoring.",
  },
  {
    code: "cult_hero",
    label: "Cult Hero",
    description:
      "Cushions fan morale and slows team morale drops after defeats.",
  },
  {
    code: "mercenary",
    label: "Mercenary",
    description:
      "Expects about 8% higher wages and pushes harder for moves to bigger clubs.",
  },
];

const TRAIT_CONFLICTS: Array<[string, string]> = [
  ["model_pro", "mercenary"],
  ["model_pro", "hot_head"],
  ["cult_hero", "mercenary"],
];

function traitsConflict(first: string, second: string): boolean {
  if (first === second) return false;
  return TRAIT_CONFLICTS.some(
    ([left, right]) =>
      (left === first && right === second) || (left === second && right === first),
  );
}

const ROLES: Array<[string, string]> = [
  ["key_player", "Key player"],
  ["first_team", "First team"],
  ["rotation", "Rotation"],
  ["backup", "Backup"],
  ["prospect", "Prospect"],
];

type EditorState = {
  name: string;
  age: number;
  nationId: number;
  position: string;
  squadNumber: string;
  wage: number;
  contractExpiresIso: string;
  archetype: string;
  attributes: Attributes;
  currentAbility: number;
  potential: number;
  consistency: number;
  injuryProneness: number;
  morale: number;
  form: number;
  fitness: number;
  traits: string[];
};

function editorState(profile: PlayerProfile): EditorState {
  return {
    name: profile.player.name,
    age: profile.player.age,
    nationId: profile.player.nationId,
    position: profile.player.position,
    squadNumber: profile.player.squadNumber === null ? "" : String(profile.player.squadNumber),
    wage: profile.player.wage,
    contractExpiresIso: profile.player.contractExpires,
    archetype: profile.archetype,
    attributes: { ...profile.player.attributes },
    currentAbility: profile.player.currentAbility,
    potential: profile.player.potential,
    consistency: profile.consistency,
    injuryProneness: profile.injuryProneness,
    morale: profile.player.morale,
    form: profile.player.form,
    fitness: profile.player.fitness,
    traits: profile.player.traits.map((trait) => trait.code),
  };
}

function NumberField({
  label,
  value,
  min,
  max,
  onChange,
  onCommit,
  width = "w-16",
  dirty = false,
}: {
  label: string;
  value: number | string;
  min: number;
  max?: number;
  onChange: (value: string) => void;
  onCommit?: () => void;
  width?: string;
  dirty?: boolean;
}) {
  return (
    <label className="flex items-center justify-between gap-2 text-[13px] text-faint">
      <span className="truncate">{label}</span>
      <input
        type="number"
        min={min}
        max={max}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && onCommit) {
            event.preventDefault();
            onCommit();
          }
        }}
        className={`${width} h-6 rounded border px-1 text-right tabnum text-[13px] text-paper outline-none focus:border-amber-400/40 ${dirtyFieldClass(dirty)}`}
      />
    </label>
  );
}

function AttributePanel({
  title,
  fields,
  values,
  low,
  high,
  exact,
  player,
  deltas,
  showDeltas,
}: {
  title: string;
  fields: Array<[keyof Attributes, string]>;
  values: Attributes;
  low: Attributes;
  high: Attributes;
  exact: boolean;
  player: PlayerProfile["player"];
  deltas: AttributeDeltas;
  showDeltas: boolean;
}) {
  return (
    <Panel title={title} bodyClassName="py-1">
      <div className="divide-y divide-line/60">
        {fields.map(([key, label]) => {
          const delta = deltas[key];
          return (
            <div key={key} className="flex h-[27px] items-center justify-between gap-3 px-2.5">
              <span
                className={cn(
                  "text-[13px]",
                  isKeyAttribute(player, key) ? "font-medium text-paper" : "text-muted",
                )}
              >
                {label}
              </span>
              <span className="inline-flex items-center justify-end gap-1.5">
                {exact ? (
                  <AttributeValue value={values[key]} bar highlight={isKeyAttribute(player, key)} />
                ) : (
                  <span className="whitespace-nowrap tabnum text-[13px] text-faint">
                    {low[key]}–{high[key]}
                  </span>
                )}
                {exact && showDeltas && delta !== 0 ? (
                  <span
                    title={`${delta > 0 ? "+" : ""}${delta} this season`}
                    className={cn(
                      "w-3 text-center text-[11px] font-semibold leading-none",
                      delta > 0 ? "text-emerald-400" : "text-rose-300/85",
                    )}
                  >
                    {delta > 0 ? "↑" : "↓"}
                  </span>
                ) : null}
              </span>
            </div>
          );
        })}
      </div>
    </Panel>
  );
}

export function PlayerScreen({
  playerId,
  editorEnabled,
  shortlist,
  squad,
  userClubId,
  market,
  onToggleShortlist,
  initialProfileTab,
  onProfileTabChange,
  onNavigate,
  onPlayerUpdated,
  onMarketChanged,
  onSetCaptains,
}: {
  playerId: number;
  editorEnabled: boolean;
  shortlist: Set<number>;
  squad: Squad | null;
  userClubId: number;
  market: TransferMarket | null;
  onToggleShortlist: (playerId: number) => void;
  initialProfileTab?: "overview" | "history";
  onProfileTabChange?: (tab: "overview" | "history") => void;
  onNavigate: Navigate;
  onPlayerUpdated: () => void;
  onMarketChanged: (market: TransferMarket) => void;
  onSetCaptains: (captainId: number | null, viceCaptainId: number | null) => Promise<void>;
}) {
  const [profile, setProfile] = useState<PlayerProfile | null>(null);
  const [profileTab, setProfileTab] = useState<"overview" | "history">(
    initialProfileTab ?? "overview",
  );
  const [showAttributeDeltas, setShowAttributeDeltas] = useState(true);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [editor, setEditor] = useState<EditorState | null>(null);
  const [baseline, setBaseline] = useState<EditorState | null>(null);
  const [editorOpen, setEditorOpen] = useState(false);
  const [editorSaved, setEditorSaved] = useState(false);
  const [forceOpen, setForceOpen] = useState(false);
  const [bidOpen, setBidOpen] = useState(false);
  const [bidMode, setBidMode] = useState<"transfer" | "preContract">("transfer");
  const [bidFee, setBidFee] = useState("0");
  const [bidWage, setBidWage] = useState("0");
  const [bidYears, setBidYears] = useState("3");
  const [bidRole, setBidRole] = useState("rotation");
  const [sellOnPct, setSellOnPct] = useState("0");
  const [releaseClause, setReleaseClause] = useState("");
  const [loanOpen, setLoanOpen] = useState(false);
  const [loanShare, setLoanShare] = useState("50");
  const [loanBuyFee, setLoanBuyFee] = useState("");
  const [loanRecall, setLoanRecall] = useState(false);
  const [loanRole, setLoanRole] = useState("first_team");
  const [saving, setSaving] = useState(false);
  const [quickBusy, setQuickBusy] = useState<string | null>(null);
  const [retrainingBusy, setRetrainingBusy] = useState(false);
  const [captainBusy, setCaptainBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [worldOptions, setWorldOptions] = useState<WorldOptions | null>(null);
  const [autoScaleCa, setAutoScaleCa] = useState(true);
  // Guards live CA previews: only the newest scale request may touch the form.
  const autoScaleRequest = useRef(0);

  const refreshProfile = async () => {
    const next = await commands.getPlayer(playerId);
    setProfile(next);
    setEditor(editorState(next));
    setBaseline(editorState(next));
  };

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);
    setProfile(null);
    setEditor(null);
    setBaseline(null);
    setBidOpen(false);
    setBidMode("transfer");
    setLoanOpen(false);
    setSellOnPct("0");
    setReleaseClause("");
    setLoanBuyFee("");
    setLoanRecall(false);
    setEditorOpen(false);
    setEditorSaved(false);
    setForceOpen(false);
    setMessage(null);
    void commands
      .getPlayer(playerId)
      .then((next) => {
        if (cancelled) return;
        setProfile(next);
        setEditor(editorState(next));
        setBaseline(editorState(next));
        setBidFee(next.player.clubId === null ? "0" : String(next.player.value));
        setBidWage(String(Math.max(500, Math.round(next.player.wage * 1.1))));
        setBidRole(next.player.age <= 21 ? "prospect" : "rotation");
        setLoanRole(next.player.age <= 21 ? "first_team" : "rotation");
      })
      .catch((cause: unknown) => {
        if (cancelled) return;
        setError(cause instanceof Error ? cause.message : String(cause));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [playerId]);

  useEffect(() => {
    setProfileTab(initialProfileTab ?? "overview");
  }, [playerId, initialProfileTab]);

  useEffect(() => {
    if (!editorEnabled) return;
    let cancelled = false;
    void commands
      .getWorldOptions()
      .then((next) => {
        if (!cancelled) setWorldOptions(next);
      })
      .catch((cause: unknown) => {
        if (!cancelled) setSaveError(cause instanceof Error ? cause.message : String(cause));
      });
    return () => {
      cancelled = true;
    };
  }, [editorEnabled]);

  const isShortlisted = shortlist.has(playerId);

  useEffect(() => {
    if (!editorSaved) return;
    const timer = window.setTimeout(() => setEditorSaved(false), 2400);
    return () => window.clearTimeout(timer);
  }, [editorSaved]);

  useEffect(() => {
    if (!editorOpen) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !forceOpen && !bidOpen) {
        event.preventDefault();
        if (baseline) setEditor(baseline);
        setSaveError(null);
        setEditorOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [editorOpen, baseline, forceOpen, bidOpen]);

  if (loading) {
    return (
      <Panel title="Player profile" className="h-full">
        <LoadingBlock label="Loading player" />
      </Panel>
    );
  }

  if (error || !profile) {
    return (
      <Panel title="Player profile" className="h-full">
        <div className="p-3">
          <ErrorBlock message={error ?? "Player not found."} />
        </div>
      </Panel>
    );
  }

  const player = profile.player;
  const attributes = player.attributes;
  const attributesLow = player.attributesLow;
  const attributesHigh = player.attributesHigh;
  const atUserClub = player.clubId === userClubId;
  const loanInfo = player.loanInfo;
  const isBorrowedIn = loanInfo !== null && loanInfo.parentClubId !== userClubId;
  const isLoanedOut = loanInfo !== null && loanInfo.parentClubId === userClubId;
  const isOwn = atUserClub && !isBorrowedIn;
  const isFreeAgent = player.clubId === null;
  const windowOpen = market?.windowOpen ?? true;
  const canBid =
    !atUserClub &&
    loanInfo === null &&
    player.pendingTransfer === null &&
    player.currentAbility > 0 &&
    (isFreeAgent || windowOpen);
  const canPreContract =
    profile.player.preContractEligible &&
    !atUserClub &&
    loanInfo === null &&
    player.pendingTransfer === null;
  const canOfferLoan =
    !atUserClub &&
    !isFreeAgent &&
    loanInfo === null &&
    player.pendingTransfer === null &&
    windowOpen &&
    (market?.incomingLoanCount ?? 0) < (market?.loanCap ?? 4);
  const ratings = lastFiveRatings(player);
  const role = squadRole(player, isOwn ? squad : null);
  const keyList = Object.entries(ATTRIBUTE_LABELS).filter(([key]) =>
    isKeyAttribute(player, key as keyof Attributes),
  );
  const dirty =
    editor !== null && baseline !== null && JSON.stringify(editor) !== JSON.stringify(baseline);

  const toggleEditorTrait = (code: string) => {
    setEditor((current) => {
      if (!current) return current;
      const selected = current.traits.includes(code);
      const next = selected
        ? current.traits.filter((trait) => trait !== code)
        : [...current.traits, code];
      const ordered = TRAIT_OPTIONS.map((option) => option.code).filter((trait) =>
        next.includes(trait),
      );
      return { ...current, traits: ordered };
    });
  };

  const closeEditor = () => {
    if (baseline) setEditor(baseline);
    setSaveError(null);
    setEditorOpen(false);
  };

  // With auto-scale on, typing a new current ability immediately previews the
  // 1–20 attributes the sim will use. The backend owns the positional scaling
  // rule, so the preview and a later save-load repair cannot disagree.
  const changeCurrentAbility = (value: string) => {
    const nextAbility = Number(value);
    const target = Math.min(200, Math.max(1, Math.trunc(nextAbility) || 1));
    setEditor((current) =>
      current
        ? {
            ...current,
            currentAbility: nextAbility,
            // Mirror the sim helper: potential can never sit below CA, so a
            // manager raising ability does not hit a validation dead end.
            potential: autoScaleCa
              ? Math.max(current.potential, target)
              : current.potential,
          }
        : current,
    );
    if (!autoScaleCa || !editor || value.trim() === "") return;
    const request = ++autoScaleRequest.current;
    void commands
      .previewScaledAttributes({
        position: editor.position,
        attributes: editor.attributes,
        targetAbility: target,
      })
      .then((attributes) => {
        if (autoScaleRequest.current !== request) return;
        setEditor((current) => (current ? { ...current, attributes } : current));
      })
      .catch((cause: unknown) => {
        setSaveError(cause instanceof Error ? cause.message : String(cause));
      });
  };

  const saveEditor = async (closeAfter = false) => {
    if (!editor || !dirty || saving) return;
    setSaving(true);
    setSaveError(null);
    try {
      const request: PlayerEditorRequest_Deserialize = {
        playerId,
        name: editor.name,
        age: editor.age,
        nationId: editor.nationId,
        position: editor.position,
        squadNumber: editor.squadNumber.trim() === "" ? null : Number(editor.squadNumber),
        wage: editor.wage,
        contractExpiresIso: editor.contractExpiresIso,
        morale: editor.morale,
        form: editor.form,
        fitness: editor.fitness,
        attributes: editor.attributes,
        currentAbility: editor.currentAbility,
        potential: editor.potential,
        consistency: editor.consistency,
        injuryProneness: editor.injuryProneness,
        archetype: editor.archetype,
        traits: editor.traits,
      };
      const next = await commands.updatePlayer(request);
      setProfile(next);
      setEditor(editorState(next));
      setBaseline(editorState(next));
      setEditorSaved(true);
      setMessage("Player updated.");
      onPlayerUpdated();
      if (closeAfter) setEditorOpen(false);
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  const setRetrainingTarget = async (target: string | null) => {
    if (retrainingBusy) return;
    setRetrainingBusy(true);
    setSaveError(null);
    setMessage(null);
    try {
      const next = await commands.setPlayerRetraining(
        playerId,
        target === null ? null : (target as PositionCode),
      );
      setProfile(next);
      setEditor(editorState(next));
      setBaseline(editorState(next));
      setMessage(
        target === null
          ? "Position retraining cleared."
          : `Position retraining set to ${target}.`,
      );
      onPlayerUpdated();
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setRetrainingBusy(false);
    }
  };

  const assignCaptaincy = async (role: "captain" | "vice") => {
    if (captainBusy || saving || !squad) return;
    setCaptainBusy(true);
    setSaveError(null);
    setMessage(null);
    const currentCaptain = squad.captainId ?? null;
    const currentVice = squad.viceCaptainId ?? null;
    try {
      if (role === "captain") {
        if (currentCaptain === playerId) return;
        const nextVice = currentVice === playerId ? currentCaptain : currentVice;
        await onSetCaptains(playerId, nextVice);
        await refreshProfile();
        setMessage(`${player.name} is now club captain.`);
      } else {
        if (currentVice === playerId) return;
        const nextCaptain = currentCaptain === playerId ? currentVice : currentCaptain;
        await onSetCaptains(nextCaptain, playerId);
        await refreshProfile();
        setMessage(`${player.name} is now vice-captain.`);
      }
      onPlayerUpdated();
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setCaptainBusy(false);
    }
  };

  const quickAction = async (name: string, action: () => Promise<PlayerProfile>) => {
    setQuickBusy(name);
    setSaveError(null);
    setMessage(null);
    try {
      const next = await action();
      setProfile(next);
      setEditor(editorState(next));
      setBaseline(editorState(next));
      setMessage("Change applied.");
      onPlayerUpdated();
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setQuickBusy(null);
    }
  };

  const submitBid = async () => {
    setSaving(true);
    setSaveError(null);
    setMessage(null);
    try {
      const release = releaseClause.trim() === "" ? null : Math.max(1, Math.trunc(Number(releaseClause) || 0));
      const wage = Math.max(500, Math.trunc(Number(bidWage) || 0));
      const contractYears = Math.max(1, Math.min(5, Number(bidYears) || 1));
      if (bidMode === "preContract") {
        const next = await commands.submitBosmanApproach({
          playerId,
          wage,
          contractYears,
          role: bidRole,
          releaseClause: release,
        });
        onMarketChanged(next);
        setBidOpen(false);
        setMessage("Pre-contract approach submitted.");
      } else {
        const next = await commands.submitTransferBid({
          playerId,
          fee: isFreeAgent ? 0 : Math.max(0, Math.trunc(Number(bidFee) || 0)),
          wage,
          contractYears,
          role: bidRole,
          sellOnPct: isFreeAgent ? 0 : Math.max(0, Math.trunc(Number(sellOnPct) || 0)),
          releaseClause: release,
        });
        onMarketChanged(next);
        setBidOpen(false);
        setMessage(isFreeAgent ? "Contract offer submitted." : "Bid submitted.");
      }
      onPlayerUpdated();
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  const submitLoan = async () => {
    setSaving(true);
    setSaveError(null);
    setMessage(null);
    try {
      const next = await commands.submitLoanOffer({
        playerId,
        wageSharePct: Number(loanShare) || 50,
        optionalBuyFee:
          loanBuyFee.trim() === ""
            ? null
            : Math.max(1, Math.trunc(Number(loanBuyFee) || 0)),
        canRecall: loanRecall,
        role: loanRole,
      });
      onMarketChanged(next);
      setLoanOpen(false);
      setMessage("Loan agreed.");
      await refreshProfile();
      onPlayerUpdated();
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  const toggleLoanList = async () => {
    setSaving(true);
    setSaveError(null);
    setMessage(null);
    try {
      const next = await commands.setLoanListed({
        playerId,
        listed: !player.onLoanList,
      });
      onMarketChanged(next);
      await refreshProfile();
      setMessage(player.onLoanList ? "Removed from the loan list." : "Added to the loan list.");
      onPlayerUpdated();
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  const recallLoan = async () => {
    setSaving(true);
    setSaveError(null);
    setMessage(null);
    try {
      const next = await commands.recallLoan(playerId);
      onMarketChanged(next);
      await refreshProfile();
      setMessage("Loan recalled.");
      onPlayerUpdated();
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  const startScouting = async () => {
    setSaving(true);
    setSaveError(null);
    setMessage(null);
    try {
      const next = await commands.startScouting({ playerId });
      onMarketChanged(next);
      await refreshProfile();
      setMessage("Scouting brief opened.");
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  const toggleTransferList = async () => {
    setSaving(true);
    setSaveError(null);
    setMessage(null);
    try {
      const next = await commands.setTransferListed({
        playerId,
        listed: !player.transferListed,
      });
      onMarketChanged(next);
      await refreshProfile();
      setMessage(player.transferListed ? "Removed from the transfer list." : "Added to the transfer list.");
      onPlayerUpdated();
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  const toggleRejectAllOffers = async () => {
    setSaving(true);
    setSaveError(null);
    setMessage(null);
    try {
      const next = await commands.setRejectAllOffers({
        playerId,
        rejectAllOffers: !player.rejectAllOffers,
      });
      onMarketChanged(next);
      await refreshProfile();
      setMessage(
        player.rejectAllOffers
          ? "Incoming offers are allowed again."
          : "Reject all offers enabled. Incoming bids will be auto-rejected.",
      );
      onPlayerUpdated();
    } catch (cause) {
      setSaveError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="flex h-full min-h-0 flex-col gap-3 overflow-y-auto pr-0.5">
      <div className="panel flex flex-wrap items-start justify-between gap-3 p-3.5">
        <div className="flex min-w-0 items-center gap-3">
          <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-lg border border-line bg-ink-900">
            <PositionBadge
              code={player.position}
              group={player.positionGroup}
              className="h-7 min-w-10 rounded-md text-[12px]"
            />
          </div>
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <h1 className="truncate text-[22px] font-semibold tracking-[-0.02em] text-paper">
                {player.name}
              </h1>
              {profile.iconicNumber ? (
                <Badge tone="amber" title={`Inherited from ${profile.iconicNumber.legendName}`}>
                  {profile.iconicNumber.label}
                </Badge>
              ) : null}
              {player.injured ? <Badge tone="red">Injured</Badge> : null}
              {!player.injured && player.fitness < 60 ? <Badge tone="orange">Tired</Badge> : null}
              {loanInfo ? (
                <Badge tone="sky">
                  {isLoanedOut
                    ? `Loaned Out (to ${loanInfo.borrowingClubName})`
                    : `On Loan (from ${loanInfo.parentClubName})`}
                </Badge>
              ) : null}
              {player.rejectAllOffers ? (
                <Badge
                  tone="emerald"
                  title="Auto-Reject incoming transfer and loan bids (release clauses still apply)"
                >
                  Not for Sale
                </Badge>
              ) : null}
              {player.pendingTransfer ? (
                <Badge tone="amber">
                  Joining {player.pendingTransfer.toClubName} (Pre-Contract)
                </Badge>
              ) : null}
              {player.releaseClause !== null ? (
                <Badge tone="emerald">Release Clause {formatMoney(player.releaseClause)}</Badge>
              ) : null}
              {player.scouted ? (
                <Badge tone="emerald">Scouted</Badge>
              ) : player.scoutStatus === "in_progress" ? (
                <Badge tone="sky">Scouting · {player.scoutingDaysRemaining ?? 0}d</Badge>
              ) : (
                <Badge tone="amber">Ranges</Badge>
              )}
              <IdentityFitBadge fit={profile.identityFit} showNeutral />
              {profile.monthlyAwardCount > 0 ? (
                <Badge
                  tone="amber"
                  title={profile.latestMonthlyAward ?? "Player of the Month"}
                >
                  {profile.monthlyAwardCount}× Player of the Month
                </Badge>
              ) : null}
              {player.traits.map((trait) => (
                <span
                  key={trait.code}
                  title={trait.description}
                  className={cn(
                    "inline-flex h-[22px] items-center rounded border px-2 text-[12px] font-semibold",
                    trait.code === "model_pro" || trait.code === "big_game_player"
                      ? "border-emerald-400/35 bg-emerald-400/10 text-emerald-300"
                      : trait.code === "hot_head" || trait.code === "mercenary"
                        ? "border-red-400/35 bg-red-400/10 text-red-300"
                        : trait.code === "cult_hero"
                          ? "border-amber-400/35 bg-amber-400/10 text-amber-300"
                          : "border-sky-400/35 bg-sky-400/10 text-sky-300",
                  )}
                >
                  {trait.label}
                </span>
              ))}
            </div>
            <p className="mt-1 text-[13px] text-muted">
              {player.positionLabel} · {player.age} years · {player.nation}
              {player.clubId ? (
                <>
                  {" · "}
                  <EntityLink
                    kind="club"
                    id={player.clubId}
                    label={player.clubName}
                    onNavigate={onNavigate}
                    className="text-muted"
                  />
                </>
              ) : (
                " · Free agent"
              )}
            </p>
            <div className="mt-1 flex items-center gap-2 text-[13px] text-muted">
              <span className="text-faint">Morale</span>
              <MoraleMeter value={player.morale} showLabel />
            </div>
            {profile.developmentNote ? (
              <p className="mt-1 text-[12px] leading-snug text-sky-300/90">
                <span className="text-faint">Development:</span> {profile.developmentNote}
              </p>
            ) : null}
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {editorSaved ? <SavedPill /> : null}
          {editorEnabled ? (
            <PencilButton
              label={editorOpen ? "Close editor" : "Edit player"}
              active={editorOpen}
              onClick={() => {
                if (editorOpen) {
                  closeEditor();
                } else {
                  if (baseline) setEditor(baseline);
                  setEditorOpen(true);
                }
              }}
            />
          ) : null}
          <button
            type="button"
            onClick={() => onToggleShortlist(player.id)}
            className={cn(
              "inline-flex h-8 items-center gap-1.5 rounded-md border px-2.5 text-[13px] font-medium",
              isShortlisted
                ? "border-amber-400/40 bg-amber-400/10 text-amber-300 hover:bg-amber-400/18"
                : "border-line bg-ink-850 text-muted hover:bg-ink-800 hover:text-amber-300",
            )}
          >
            <StarIcon size={13} filled={isShortlisted} />
            {isShortlisted ? "Shortlisted" : "Shortlist"}
          </button>
          {isOwn ? (
            <>
              <button
                type="button"
                onClick={() => void assignCaptaincy("captain")}
                disabled={captainBusy || player.isCaptain}
                title={player.isCaptain ? "Current club captain" : "Make club captain"}
                className={cn(
                  "inline-flex h-8 items-center gap-1 rounded-md border px-2.5 text-[13px] font-semibold",
                  player.isCaptain
                    ? "border-amber-400/55 bg-amber-400/15 text-amber-300"
                    : "border-line bg-ink-850 text-muted hover:border-amber-400/35 hover:text-amber-300 disabled:opacity-45",
                )}
              >
                (C)
              </button>
              <button
                type="button"
                onClick={() => void assignCaptaincy("vice")}
                disabled={captainBusy || player.isViceCaptain}
                title={player.isViceCaptain ? "Current vice-captain" : "Make vice-captain"}
                className={cn(
                  "inline-flex h-8 items-center gap-1 rounded-md border px-2.5 text-[13px] font-semibold",
                  player.isViceCaptain
                    ? "border-sky-400/55 bg-sky-400/15 text-sky-300"
                    : "border-line bg-ink-850 text-muted hover:border-sky-400/35 hover:text-sky-300 disabled:opacity-45",
                )}
              >
                (VC)
              </button>
            </>
          ) : player.isCaptain || player.isViceCaptain ? (
            <Badge tone={player.isCaptain ? "amber" : "sky"}>
              {player.isCaptain ? "Captain" : "Vice-captain"}
            </Badge>
          ) : null}
          {!player.scouted && player.scoutStatus !== "scouting" ? (
            <button
              type="button"
              onClick={() => void startScouting()}
              disabled={saving}
              className="inline-flex h-8 items-center gap-1.5 rounded-md border border-sky-400/35 bg-sky-400/10 px-2.5 text-[13px] font-medium text-sky-300 hover:bg-sky-400/18 disabled:opacity-45"
            >
              <SearchIcon size={13} />
              Scout
            </button>
          ) : null}
          {isOwn ? (
            <>
              <button
                type="button"
                onClick={() => void toggleTransferList()}
                disabled={saving}
                className="inline-flex h-8 items-center gap-1.5 rounded-md border border-orange-400/30 bg-orange-400/10 px-2.5 text-[13px] font-medium text-orange-300 hover:bg-orange-400/18 disabled:opacity-45"
              >
                <TransferIcon size={13} />
                {player.transferListed ? "Remove from list" : "Transfer list"}
              </button>
              <button
                type="button"
                onClick={() => void toggleRejectAllOffers()}
                disabled={saving}
                aria-pressed={player.rejectAllOffers}
                title={
                  player.rejectAllOffers
                    ? "Allow incoming transfer and loan bids again"
                    : "Auto-reject incoming transfer and loan bids (release clauses still apply)"
                }
                className={cn(
                  "inline-flex h-8 items-center gap-1.5 rounded-md border px-2.5 text-[13px] font-medium disabled:opacity-45",
                  player.rejectAllOffers
                    ? "border-emerald-400/55 bg-emerald-400/15 text-emerald-300 hover:bg-emerald-400/25"
                    : "border-emerald-400/30 bg-emerald-400/10 text-emerald-300 hover:bg-emerald-400/18",
                )}
              >
                <AlertIcon size={13} />
                {player.rejectAllOffers ? "Allow offers" : "Reject All Offers"}
              </button>
              <button
                type="button"
                onClick={() => void toggleLoanList()}
                disabled={saving}
                className={cn(
                  "inline-flex h-8 items-center gap-1.5 rounded-md border px-2.5 text-[13px] font-medium",
                  player.onLoanList
                    ? "border-sky-400/55 bg-sky-400/15 text-sky-300"
                    : "border-sky-400/30 bg-sky-400/10 text-sky-300 hover:bg-sky-400/18",
                )}
              >
                {player.onLoanList ? "Remove loan listing" : "List for loan"}
              </button>
            </>
          ) : isLoanedOut && loanInfo?.canRecall ? (
            <button
              type="button"
              onClick={() => void recallLoan()}
              disabled={saving}
              className="inline-flex h-8 items-center gap-1.5 rounded-md border border-sky-400/35 bg-sky-400/10 px-2.5 text-[13px] font-medium text-sky-300 hover:bg-sky-400/18 disabled:opacity-45"
            >
              Recall loan
            </button>
          ) : null}
          {!isOwn && !isLoanedOut ? (
            <>
              <button
                type="button"
                onClick={() => {
                  setBidMode("transfer");
                  setBidOpen((value) => (bidMode === "transfer" ? !value : true));
                }}
                disabled={!canBid || saving}
                title={
                  !canBid && !windowOpen
                    ? "The transfer window is closed."
                    : loanInfo
                      ? "This player is currently on loan."
                      : undefined
                }
                className="inline-flex h-8 items-center gap-1.5 rounded-md border border-steel-400/40 bg-steel-400/12 px-2.5 text-[13px] font-semibold text-steel-100 hover:bg-steel-400/20 disabled:opacity-40"
              >
                <WalletIcon size={13} />
                {isFreeAgent ? "Offer contract" : "Make bid"}
              </button>
              {!isFreeAgent && true ? (
                <button
                  type="button"
                  onClick={() => setLoanOpen((value) => !value)}
                  disabled={!canOfferLoan || saving}
                  title={
                    !windowOpen
                      ? "The transfer window is closed."
                      : loanInfo
                        ? "This player is currently on loan."
                        : undefined
                  }
                  className="inline-flex h-8 items-center gap-1.5 rounded-md border border-sky-400/35 bg-sky-400/10 px-2.5 text-[13px] font-medium text-sky-300 hover:bg-sky-400/18 disabled:opacity-40"
                >
                  Offer loan
                </button>
              ) : null}
              {canPreContract ? (
                <button
                  type="button"
                  onClick={() => {
                    setBidMode("preContract");
                    setBidOpen(true);
                    setLoanOpen(false);
                  }}
                  disabled={saving}
                  className="inline-flex h-8 items-center gap-1.5 rounded-md border border-amber-400/35 bg-amber-400/10 px-2.5 text-[13px] font-medium text-amber-300 hover:bg-amber-400/18 disabled:opacity-45"
                >
                  Approach to Sign (Pre-Contract)
                </button>
              ) : null}
            </>
          ) : null}
        </div>
      </div>

      {message ? (
        <div className="flex items-center gap-2 rounded-md border border-emerald-400/25 bg-emerald-400/[0.06] px-3 py-2 text-[13px] text-emerald-200">
          <CheckIcon size={13} />
          {message}
        </div>
      ) : null}
      {saveError ? <ErrorBlock message={saveError} /> : null}

      {loanOpen ? (
        <Panel
          title="Offer loan"
          right={
            <button
              type="button"
              onClick={() => setLoanOpen(false)}
              className="text-[13px] text-faint hover:text-paper"
            >
              Cancel
            </button>
          }
          bodyClassName="p-3"
        >
          <div className="grid gap-2 sm:grid-cols-5">
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Wage share (%)
              <select
                value={loanShare}
                onChange={(event) => setLoanShare(event.target.value)}
                className="h-8 w-full rounded-md border border-line bg-ink-950 px-2 text-[13px] text-paper outline-none focus:border-sky-400/40"
              >
                {[50, 75, 100].map((value) => (
                  <option key={value} value={value} className="bg-ink-900">
                    {value}%
                  </option>
                ))}
              </select>
            </label>
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Playing time
              <select
                value={loanRole}
                onChange={(event) => setLoanRole(event.target.value)}
                className="h-8 w-full rounded-md border border-line bg-ink-950 px-2 text-[13px] text-paper outline-none focus:border-sky-400/40"
              >
                {ROLES.map(([value, label]) => (
                  <option key={value} value={value} className="bg-ink-900">
                    {label}
                  </option>
                ))}
              </select>
            </label>
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Optional buy fee
              <input
                type="number"
                min={0}
                value={loanBuyFee}
                placeholder="None"
                onChange={(event) => setLoanBuyFee(event.target.value)}
                className="h-8 rounded-md border border-line bg-ink-950 px-2 text-right tabnum text-[13px] text-paper outline-none placeholder:text-faint focus:border-sky-400/40"
              />
            </label>
            <label className="flex items-center gap-2 pb-1 text-[13px] text-muted">
              <input
                type="checkbox"
                checked={loanRecall}
                onChange={(event) => setLoanRecall(event.target.checked)}
                className="h-4 w-4 accent-sky-400"
              />
              Recall clause
            </label>
            <div className="flex items-end">
              <button
                type="button"
                onClick={() => void submitLoan()}
                disabled={saving}
                className="h-8 w-full rounded-md border border-sky-400/45 bg-sky-400/12 text-[13px] font-semibold text-sky-300 hover:bg-sky-400/20 disabled:opacity-45"
              >
                {saving ? "Sending…" : "Offer loan"}
              </button>
            </div>
          </div>
        </Panel>
      ) : null}

      {bidOpen ? (
        <Panel
          title={
            bidMode === "preContract"
              ? "Pre-contract offer"
              : isFreeAgent
                ? "Offer contract"
                : "Transfer bid"
          }
          right={
            <button
              type="button"
              onClick={() => setBidOpen(false)}
              className="text-[13px] text-faint hover:text-paper"
            >
              Cancel
            </button>
          }
          bodyClassName="p-3"
        >
          <div className="grid gap-2 sm:grid-cols-3 xl:grid-cols-6">
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Fee
              <input
                type="number"
                min={0}
                value={isFreeAgent || bidMode === "preContract" ? "0" : bidFee}
                disabled={isFreeAgent || bidMode === "preContract"}
                onChange={(event) => setBidFee(event.target.value)}
                className="h-8 rounded-md border border-line bg-ink-950 px-2 text-right tabnum text-[13px] text-paper outline-none focus:border-steel-400/50 disabled:text-faint"
              />
            </label>
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Weekly wage
              <input
                type="number"
                min={500}
                value={bidWage}
                onChange={(event) => setBidWage(event.target.value)}
                className="h-8 rounded-md border border-line bg-ink-950 px-2 text-right tabnum text-[13px] text-paper outline-none focus:border-steel-400/50"
              />
            </label>
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Years
              <input
                type="number"
                min={1}
                max={5}
                value={bidYears}
                onChange={(event) => setBidYears(event.target.value)}
                className="h-8 rounded-md border border-line bg-ink-950 px-2 text-right tabnum text-[13px] text-paper outline-none focus:border-steel-400/50"
              />
            </label>
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Squad role
              <span className="relative">
                <select
                  value={bidRole}
                  onChange={(event) => setBidRole(event.target.value)}
                  className="h-8 w-full appearance-none rounded-md border border-line bg-ink-950 px-2 pr-7 text-[13px] text-paper outline-none focus:border-steel-400/50"
                >
                  {ROLES.map(([value, label]) => (
                    <option key={value} value={value} className="bg-ink-900">
                      {label}
                    </option>
                  ))}
                </select>
                <ChevronDownIcon
                  size={12}
                  className="pointer-events-none absolute right-2 top-1/2 -translate-y-1/2 text-faint"
                />
              </span>
            </label>
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Release clause
              <input
                type="number"
                min={0}
                value={releaseClause}
                placeholder="None"
                onChange={(event) => setReleaseClause(event.target.value)}
                className="h-8 rounded-md border border-line bg-ink-950 px-2 text-right tabnum text-[13px] text-paper outline-none placeholder:text-faint focus:border-steel-400/50"
              />
            </label>
            {bidMode !== "preContract" && !isFreeAgent ? (
              <label className="flex flex-col gap-1 text-[13px] text-faint">
                Sell-On %
                <select
                  value={sellOnPct}
                  onChange={(event) => setSellOnPct(event.target.value)}
                  className="h-8 w-full rounded-md border border-line bg-ink-950 px-2 text-[13px] text-paper outline-none focus:border-steel-400/50"
                >
                  {[0, 10, 15, 20, 25].map((value) => (
                    <option key={value} value={value} className="bg-ink-900">
                      {value}%
                    </option>
                  ))}
                </select>
              </label>
            ) : null}
            <div className="flex items-end">
              <button
                type="button"
                onClick={() => void submitBid()}
                disabled={saving}
                className="h-8 w-full rounded-md border border-steel-400/45 bg-steel-400/12 text-[13px] font-semibold text-steel-100 hover:bg-steel-400/20 disabled:opacity-45"
              >
                {saving
                  ? "Sending…"
                  : bidMode === "preContract"
                    ? "Offer pre-contract"
                    : isFreeAgent
                      ? "Offer contract"
                      : "Send bid"}
              </button>
            </div>
          </div>
          {!isFreeAgent && market?.windowOpen === false ? (
            <p className="mt-2 flex items-center gap-1.5 text-[13px] text-amber-300">
              <AlertIcon size={12} />
              The transfer window is closed. You can still shortlist and scout.
            </p>
          ) : null}
        </Panel>
      ) : null}

      {profile.injury ? (
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-red-400/30 bg-red-400/[0.05] px-3 py-2 text-[13px] text-red-300">
          <span>
            {profile.injury.label} · out for {profile.injury.daysRemaining} days
          </span>
          <span className="text-[13px] text-red-300/70">Condition is reduced while injured.</span>
        </div>
      ) : null}

      <div className="flex items-center justify-between gap-2">
        <Segmented
          options={[
            { value: "overview", label: "Overview" },
            { value: "history", label: "History" },
          ]}
          value={profileTab}
          onChange={(next) => {
            setProfileTab(next);
            onProfileTabChange?.(next);
          }}
        />
        {profileTab === "history" && profile.history.length > 0 ? (
          <span className="text-[12px] text-faint">
            {profile.history.length} season{profile.history.length === 1 ? "" : "s"} recorded
          </span>
        ) : null}
      </div>

      {profileTab === "overview" ? (
        <>
      <div className="grid grid-cols-2 overflow-hidden rounded-lg border border-line bg-ink-850 sm:grid-cols-3 xl:grid-cols-6">
        <Metric label="Value" value={formatMoney(player.value)} tone="text-amber-300" className="border-b border-r border-line" />
        <Metric label="Wage" value={`${formatMoney(player.wage)}/w`} className="border-b border-r border-line" />
        <Metric label="Contract" value={formatDate(player.contractExpires)} className="border-b border-r border-line" />
        <Metric label="Condition" value={`${player.fitness}%`} tone="text-emerald-300" className="border-b border-r border-line" />
        <Metric label="Form" value={`${player.form}/20`} className="border-b border-r border-line" />
        <Metric
          label="Avg rating"
          value={player.averageRating && player.averageRating > 0 ? player.averageRating.toFixed(2) : "—"}
          tone={ratingClass(player.averageRating ?? 0)}
          className="border-b border-line"
        />
      </div>

      <div className="grid gap-3 xl:grid-cols-[minmax(0,0.82fr)_minmax(0,1.55fr)]">
        <div className="flex flex-col gap-3">
          <Panel title="Profile" bodyClassName="px-3.5 py-1.5">
            <InfoRow label="Preferred foot" value={preferredFoot(player)} />
            <InfoRow
              label="Secondary positions"
              value={
                secondaryPositions(player).length > 0
                  ? secondaryPositions(player).join(" · ")
                  : "None"
              }
            />
            <InfoRow label="Squad role" value={role} />
            <InfoRow label="Squad number" value={player.squadNumber === null ? "—" : String(player.squadNumber)} />
            <InfoRow
              label="Transfer status"
              value={
                player.rejectAllOffers
                  ? "Not for Sale · Auto-Reject"
                  : player.transferListed
                    ? "Transfer listed"
                    : player.onLoanList
                      ? "Listed for loan"
                      : "Available"
              }
            />
            <InfoRow label="Nationality" value={player.nation} />
            <InfoRow
              label="Release clause"
              value={player.releaseClause !== null ? formatMoney(player.releaseClause) : "None"}
            />
            <InfoRow
              label="Sell-on clause"
              value={
                player.sellOnPercentage !== null
                  ? `${player.sellOnPercentage}% to ${player.sellOnBeneficiaryClubName ?? "former club"}`
                  : "None"
              }
            />
            {loanInfo ? (
              <InfoRow
                label="Loan"
                value={
                  isLoanedOut
                    ? `Loaned out to ${loanInfo.borrowingClubName} · ${loanInfo.wageSharePct}% wages`
                    : `On loan from ${loanInfo.parentClubName} · ${loanInfo.wageSharePct}% wages`
                }
              />
            ) : null}
            {player.pendingTransfer ? (
              <InfoRow
                label="Pre-contract"
                value={`Joining ${player.pendingTransfer.toClubName} · ${formatDate(player.pendingTransfer.effectiveDate)}`}
              />
            ) : null}
            <InfoRow label="Archetype" value={profile.archetype.replaceAll("_", " ")} last />
          </Panel>

          <Panel title="Position Retraining" bodyClassName="p-3">
            {isOwn ? (
              <div className="flex flex-col gap-2">
                <select
                  value={profile.retraining.targetPosition ?? ""}
                  disabled={retrainingBusy || saving || profile.retraining.options.length === 0}
                  onChange={(event) =>
                    void setRetrainingTarget(event.target.value === "" ? null : event.target.value)
                  }
                  className="h-8 w-full rounded-md border border-line bg-ink-950 px-2 text-[13px] text-paper outline-none focus:border-sky-400/40 disabled:opacity-50"
                >
                  <option value="" className="bg-ink-900">
                    No retraining
                  </option>
                  {profile.retraining.options.map((option) => (
                    <option key={option.position} value={option.position} className="bg-ink-900">
                      {option.position} · {option.positionLabel} · {option.tierLabel} (
                      {Math.round((option.multiplier ?? 1) * 100)}%) · ~{option.estimatedWeeks}w
                    </option>
                  ))}
                </select>
                {profile.retraining.targetPosition ? (
                  <>
                    <div className="flex items-center justify-between gap-2 text-[12px] text-muted">
                      <span>
                        → {profile.retraining.targetPosition} (
                        {profile.retraining.targetPositionLabel})
                      </span>
                      <span className="tabnum font-semibold text-sky-300">
                        {profile.retraining.progress}%
                      </span>
                    </div>
                    <div className="h-2 overflow-hidden rounded-full bg-ink-800">
                      <div
                        className="h-full rounded-full bg-sky-400/80"
                        style={{ width: `${Math.max(2, profile.retraining.progress)}%` }}
                      />
                    </div>
                    <p className="text-[12px] text-faint">
                      Est. {profile.retraining.estimatedWeeksRemaining ?? "—"} week
                      {profile.retraining.estimatedWeeksRemaining === 1 ? "" : "s"} remaining.
                      Match minutes in this role accelerate progress.
                    </p>
                  </>
                ) : (
                  <p className="text-[12px] text-faint">
                    {profile.retraining.options.length > 0
                      ? "Pick a target position to add a permanent secondary role over time."
                      : "This player has no eligible retraining targets."}
                  </p>
                )}
              </div>
            ) : (
              <p className="text-[12px] text-faint">
                Position retraining is managed by the player's club.
              </p>
            )}
          </Panel>

          <Panel title="Last 5 ratings" bodyClassName="p-3">
            {ratings.length === 0 ? (
              <p className="text-[13px] text-faint">No appearances yet this season.</p>
            ) : (
              <div className="flex items-end gap-2">
                {ratings.map((rating, index) => (
                  <div key={index} className="flex flex-1 flex-col items-center gap-1">
                    <div className="relative flex h-16 w-full max-w-[44px] items-end overflow-hidden rounded-md bg-ink-800">
                      <div
                        className={cn(
                          "w-full rounded-md",
                          rating >= 7.2
                            ? "bg-emerald-400/70"
                            : rating >= 6.5
                              ? "bg-amber-400/70"
                              : "bg-red-400/70",
                        )}
                        style={{ height: `${Math.max(12, ((rating - 4) / 6) * 100)}%` }}
                      />
                    </div>
                    <span className={cn("text-[13px] tabnum", ratingClass(rating))}>
                      {rating.toFixed(1)}
                    </span>
                  </div>
                ))}
              </div>
            )}
            <div className="mt-2 flex items-center justify-between border-t border-line pt-2 text-[13px] text-faint">
              <span>{player.apps} apps · {player.starts} starts · {player.minutes} mins</span>
              <span>{player.goals}G {player.assists}A</span>
            </div>
          </Panel>

        </div>

        <div className="flex flex-col gap-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <SectionLabel
              right={
                <button
                  type="button"
                  onClick={() => setShowAttributeDeltas((value) => !value)}
                  title="Show or hide attribute changes since season start"
                  className={cn(
                    "inline-flex h-[22px] items-center rounded border px-2 text-[12px] font-medium transition-colors",
                    showAttributeDeltas
                      ? "border-emerald-400/35 bg-emerald-400/10 text-emerald-300"
                      : "border-line bg-ink-850 text-faint hover:text-paper",
                  )}
                >
                  {showAttributeDeltas ? "vs. Season Start" : "Changes hidden"}
                </button>
              }
            >
              Attributes
            </SectionLabel>
            <div className="flex flex-wrap items-center gap-3 text-[12px] text-faint">
              <span className="flex items-center gap-1">
                <span className="h-1.5 w-1.5 rounded-full bg-slate-500" /> 1–9
              </span>
              <span className="flex items-center gap-1">
                <span className="h-1.5 w-1.5 rounded-full bg-slate-200" /> 10–13
              </span>
              <span className="flex items-center gap-1">
                <span className="h-1.5 w-1.5 rounded-full bg-amber-400" /> 14–16
              </span>
              <span className="flex items-center gap-1">
                <span className="h-1.5 w-1.5 rounded-full bg-emerald-400" /> 17–20
              </span>
            </div>
          </div>

          <div className="grid gap-2 md:grid-cols-3">
            <AttributePanel
              title="Technical"
              fields={TECHNICAL}
              values={attributes}
              low={attributesLow}
              high={attributesHigh}
              exact={player.scouted}
              player={player}
              deltas={profile.attributeDeltas}
              showDeltas={showAttributeDeltas}
            />
            <AttributePanel
              title="Mental"
              fields={MENTAL}
              values={attributes}
              low={attributesLow}
              high={attributesHigh}
              exact={player.scouted}
              player={player}
              deltas={profile.attributeDeltas}
              showDeltas={showAttributeDeltas}
            />
            <AttributePanel
              title="Physical"
              fields={PHYSICAL}
              values={attributes}
              low={attributesLow}
              high={attributesHigh}
              exact={player.scouted}
              player={player}
              deltas={profile.attributeDeltas}
              showDeltas={showAttributeDeltas}
            />
          </div>

          <Panel title="Key attributes" bodyClassName="p-3">
            <div className="flex flex-wrap gap-1.5">
              {keyList.map(([key, label]) => (
                <span
                  key={key}
                  className="inline-flex items-center gap-1.5 rounded-md border border-line bg-ink-950 px-2 py-1 text-[13px] text-muted"
                >
                  {label}
                  <span
                    className={cn(
                      "tabnum",
                      player.scouted
                        ? attributeClass(attributes[key as keyof Attributes])
                        : "text-faint",
                    )}
                  >
                    {player.scouted
                      ? attributes[key as keyof Attributes]
                      : `${attributesLow[key as keyof Attributes]}–${attributesHigh[key as keyof Attributes]}`}
                  </span>
                </span>
              ))}
            </div>
            <p className="mt-2 text-[13px] leading-relaxed text-faint">
              {player.positionGroup === "GK"
                ? "Goalkeeping, decisions, and composure carry the most weight for a keeper."
                : player.positionGroup === "DEF"
                  ? "Tackling, marking, and strength define the defensive ceiling."
                  : player.positionGroup === "MID"
                    ? "Passing, vision, and stamina decide how the midfield ticks."
                    : "Finishing, dribbling, and pace turn territory into goals."}
            </p>
          </Panel>
        </div>
      </div>
        </>
      ) : (
        <PlayerHistoryPanel profile={profile} onNavigate={onNavigate} />
      )}

      {editorEnabled && editor && editorOpen ? (
        <Panel
          title="Player editor"
          bodyClassName="flex flex-col gap-2 p-3"
        >
          {saveError ? <ErrorBlock message={saveError} /> : null}
          <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Name
              <input
                value={editor.name}
                onChange={(event) =>
                  setEditor((current) =>
                    current ? { ...current, name: event.target.value } : current,
                  )
                }
                className={cn(
                  "h-7 rounded border px-2 text-[13px] text-paper outline-none focus:border-amber-400/40",
                  dirtyFieldClass(Boolean(editor && baseline && editor.name !== baseline.name)),
                )}
              />
            </label>
            <NumberField
              label="Age"
              value={editor.age}
              min={14}
              max={50}
              width="w-20"
              dirty={Boolean(baseline && editor.age !== baseline.age)}
              onChange={(value) =>
                setEditor((current) => (current ? { ...current, age: Number(value) } : current))
              }
            />
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Nation
              <select
                value={editor.nationId}
                onChange={(event) =>
                  setEditor((current) =>
                    current ? { ...current, nationId: Number(event.target.value) } : current,
                  )
                }
                className={cn(
                  "h-7 rounded border px-1 text-[13px] text-paper outline-none focus:border-amber-400/40",
                  dirtyFieldClass(Boolean(editor && baseline && editor.nationId !== baseline.nationId)),
                )}
              >
                {(worldOptions?.nations ?? []).map((nation) => (
                  <option key={nation.id} value={nation.id}>
                    {nation.name} ({nation.code})
                  </option>
                ))}
                {!worldOptions?.nations.some((nation) => nation.id === editor.nationId) ? (
                  <option value={editor.nationId}>{player.nation}</option>
                ) : null}
              </select>
            </label>
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Position
              <select
                value={editor.position}
                onChange={(event) => {
                  // Role weights changed; drop any in-flight CA preview.
                  autoScaleRequest.current += 1;
                  setEditor((current) =>
                    current ? { ...current, position: event.target.value } : current,
                  );
                }}
                className={cn(
                  "h-7 rounded border px-1 text-[13px] text-paper outline-none focus:border-amber-400/40",
                  dirtyFieldClass(Boolean(editor && baseline && editor.position !== baseline.position)),
                )}
              >
                {POSITIONS.map(([code, label]) => (
                  <option key={code} value={code}>
                    {code} · {label}
                  </option>
                ))}
              </select>
            </label>
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Squad no
              <input
                value={editor.squadNumber}
                onChange={(event) =>
                  setEditor((current) =>
                    current ? { ...current, squadNumber: event.target.value } : current,
                  )
                }
                placeholder="auto"
                className={cn(
                  "h-7 rounded border px-2 text-right tabnum text-[13px] text-paper outline-none focus:border-amber-400/40",
                  dirtyFieldClass(Boolean(editor && baseline && editor.squadNumber !== baseline.squadNumber)),
                )}
              />
            </label>
            <NumberField
              label="Wage / week"
              value={editor.wage}
              min={1}
              width="w-24"
              dirty={Boolean(baseline && editor.wage !== baseline.wage)}
              onChange={(value) =>
                setEditor((current) => (current ? { ...current, wage: Number(value) } : current))
              }
            />
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Contract expires
              <input
                type="date"
                value={editor.contractExpiresIso}
                onChange={(event) =>
                  setEditor((current) =>
                    current ? { ...current, contractExpiresIso: event.target.value } : current,
                  )
                }
                className={cn(
                  "h-7 rounded border px-1 text-[13px] tabnum text-paper outline-none focus:border-amber-400/40",
                  dirtyFieldClass(Boolean(editor && baseline && editor.contractExpiresIso !== baseline.contractExpiresIso)),
                )}
              />
            </label>
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Archetype
              <select
                value={editor.archetype}
                onChange={(event) =>
                  setEditor((current) =>
                    current ? { ...current, archetype: event.target.value } : current,
                  )
                }
                className={cn(
                  "h-7 rounded border px-1 text-[13px] text-paper outline-none focus:border-amber-400/40",
                  dirtyFieldClass(Boolean(editor && baseline && editor.archetype !== baseline.archetype)),
                )}
              >
                {ARCHETYPES.map(([code, label]) => (
                  <option key={code} value={code}>
                    {label}
                  </option>
                ))}
              </select>
            </label>
          </div>

          <div
            className={cn(
              "rounded border bg-ink-950 px-2.5 py-2",
              dirtyFieldClass(
                Boolean(
                  baseline &&
                    JSON.stringify(editor.traits) !== JSON.stringify(baseline.traits),
                ),
              ),
            )}
          >
            <div className="mb-1.5 flex items-center justify-between gap-2">
              <p className="text-[13px] font-medium text-muted">Personality traits</p>
              <span className="text-[12px] tabnum text-faint">{editor.traits.length}/2</span>
            </div>
            <div className="flex flex-wrap gap-1.5">
              {TRAIT_OPTIONS.map((trait) => {
                const selected = editor.traits.includes(trait.code);
                const conflictingCode = editor.traits.find((existing) =>
                  traitsConflict(existing, trait.code),
                );
                const atCap = !selected && editor.traits.length >= 2;
                const disabled = !selected && (conflictingCode !== undefined || atCap);
                const conflictingLabel = conflictingCode
                  ? TRAIT_OPTIONS.find((option) => option.code === conflictingCode)?.label ??
                    conflictingCode
                  : null;
                return (
                  <button
                    key={trait.code}
                    type="button"
                    disabled={disabled}
                    onClick={() => toggleEditorTrait(trait.code)}
                    title={
                      selected
                        ? "Click to remove this trait"
                        : conflictingLabel
                          ? `Conflicts with ${conflictingLabel}`
                          : atCap
                            ? "Maximum of two traits"
                            : trait.description
                    }
                    className={cn(
                      "inline-flex h-7 items-center rounded-md border px-2 text-[12px] font-semibold transition-colors",
                      selected
                        ? "border-amber-400/55 bg-amber-400/15 text-amber-300"
                        : disabled
                          ? "cursor-not-allowed border-line bg-ink-900 text-faint opacity-45"
                          : "border-line bg-ink-900 text-muted hover:border-amber-400/35 hover:text-paper",
                    )}
                  >
                    {trait.label}
                  </button>
                );
              })}
            </div>
            <p className="mt-1.5 text-[12px] text-faint">
              Choose up to two. Contradictory pairings are blocked.
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2 border-y border-line py-2">
            <button
              type="button"
              onClick={() => void quickAction("heal", () => commands.healPlayerInjury(playerId))}
              disabled={quickBusy !== null}
              className="h-7 rounded border border-amber-400/35 bg-amber-400/10 px-2.5 text-[13px] font-medium text-amber-300 hover:bg-amber-400/18 disabled:opacity-45"
            >
              {quickBusy === "heal" ? "Healing…" : "Heal injury"}
            </button>
            <button
              type="button"
              onClick={() =>
                void quickAction("fitness", () => commands.restorePlayerFitness(playerId))
              }
              disabled={quickBusy !== null}
              className="h-7 rounded border border-amber-400/35 bg-amber-400/10 px-2.5 text-[13px] font-medium text-amber-300 hover:bg-amber-400/18 disabled:opacity-45"
            >
              {quickBusy === "fitness" ? "Restoring…" : "Full fitness"}
            </button>
            <button
              type="button"
              onClick={() =>
                void quickAction("morale", () =>
                  commands.setPlayerMorale({ playerId, morale: 20 }),
                )
              }
              disabled={quickBusy !== null}
              className="h-7 rounded border border-amber-400/35 bg-amber-400/10 px-2.5 text-[13px] font-medium text-amber-300 hover:bg-amber-400/18 disabled:opacity-45"
            >
              {quickBusy === "morale" ? "Applying…" : "Max morale"}
            </button>
            <button
              type="button"
              onClick={() => setForceOpen(true)}
              disabled={quickBusy !== null}
              className="h-7 rounded border border-red-400/35 bg-red-400/10 px-2.5 text-[13px] font-medium text-red-300 hover:bg-red-400/18 disabled:opacity-45"
            >
              Force transfer
            </button>
          </div>

          <div className="grid gap-2 md:grid-cols-3">
            {[
              ["Technical", TECHNICAL],
              ["Mental", MENTAL],
              ["Physical", PHYSICAL],
            ].map(([title, fields]) => (
              <div key={title as string} className="rounded border border-line bg-ink-950 px-2 py-1.5">
                <p className="mb-1 text-[13px] font-medium text-muted">{title as string}</p>
                <div className="space-y-1">
                  {(fields as Array<[keyof Attributes, string]>).map(([key, label]) => (
                    <NumberField
                      key={key}
                      label={label}
                      value={editor.attributes[key]}
                      min={1}
                      max={20}
                      width="w-10"
                      dirty={Boolean(baseline && editor.attributes[key] !== baseline.attributes[key])}
                      onChange={(value) => {
                        // A manual edit wins over any in-flight CA preview.
                        autoScaleRequest.current += 1;
                        setEditor((current) =>
                          current
                            ? {
                                ...current,
                                attributes: {
                                  ...current.attributes,
                                  [key]: Number(value),
                                },
                              }
                            : current,
                        );
                      }}
                      onCommit={() => void saveEditor()}
                    />
                  ))}
                </div>
              </div>
            ))}
          </div>

          <div className="rounded border border-amber-400/25 bg-amber-400/[0.04] px-2 py-1.5">
            <div className="mb-1.5 flex flex-wrap items-center justify-between gap-2">
              <p className="text-[13px] font-medium text-amber-300">Hidden attributes</p>
              <label
                className="flex cursor-pointer items-center gap-1.5 text-[12px] text-amber-200/80"
                title="Rescale the 1–20 attributes whenever current ability changes. Individual attribute edits stay editable afterwards."
              >
                <input
                  type="checkbox"
                  checked={autoScaleCa}
                  onChange={(event) => {
                    autoScaleRequest.current += 1;
                    setAutoScaleCa(event.target.checked);
                  }}
                  className="h-3.5 w-3.5 accent-amber-400"
                />
                Auto-scale attributes with CA
              </label>
            </div>
            {autoScaleCa ? (
              <p className="mb-1.5 text-[12px] text-faint">
                Editing current ability rescales the role-relevant attributes to match, then
                stays editable.
              </p>
            ) : null}
            <div className="grid gap-x-4 gap-y-1 sm:grid-cols-2 lg:grid-cols-4">
              <NumberField
                label="Current ability"
                value={editor.currentAbility}
                min={1}
                max={200}
                dirty={Boolean(baseline && editor.currentAbility !== baseline.currentAbility)}
                onChange={changeCurrentAbility}
                onCommit={() => void saveEditor()}
              />
              <NumberField
                label="Potential"
                value={editor.potential}
                min={1}
                max={200}
                dirty={Boolean(baseline && editor.potential !== baseline.potential)}
                onChange={(value) =>
                  setEditor((current) =>
                    current ? { ...current, potential: Number(value) } : current,
                  )
                }
                onCommit={() => void saveEditor()}
              />
              <NumberField
                label="Consistency"
                value={editor.consistency}
                min={1}
                max={20}
                dirty={Boolean(baseline && editor.consistency !== baseline.consistency)}
                onChange={(value) =>
                  setEditor((current) =>
                    current ? { ...current, consistency: Number(value) } : current,
                  )
                }
                onCommit={() => void saveEditor()}
              />
              <NumberField
                label="Injury proneness"
                value={editor.injuryProneness}
                min={1}
                max={20}
                dirty={Boolean(baseline && editor.injuryProneness !== baseline.injuryProneness)}
                onChange={(value) =>
                  setEditor((current) =>
                    current ? { ...current, injuryProneness: Number(value) } : current,
                  )
                }
                onCommit={() => void saveEditor()}
              />
            </div>
          </div>

          <EditorActions
            dirty={dirty}
            saving={saving}
            saved={editorSaved}
            hint="Market value follows ability, age, and club reputation."
            onSave={() => void saveEditor(false)}
            onSaveClose={() => void saveEditor(true)}
            onCancel={closeEditor}
          />
        </Panel>
      ) : null}

      {forceOpen && profile && editorEnabled ? (
        <ForceTransferModal
          player={profile.player}
          options={worldOptions}
          onClose={() => setForceOpen(false)}
          onDone={(next) => {
            setProfile(next);
            setEditor(editorState(next));
            setBaseline(editorState(next));
            setForceOpen(false);
            onPlayerUpdated();
          }}
        />
      ) : null}
    </div>
  );
}

function PlayerHistoryPanel({
  profile,
  onNavigate,
}: {
  profile: PlayerProfile;
  onNavigate: Navigate;
}) {
  const history = profile.history;
  const ratingApps = history.reduce((total, row) => total + row.apps, 0);
  const weightedRating = history.reduce(
    (total, row) => total + (row.avgRating ?? 0) * row.apps,
    0,
  );
  const totals = history.reduce(
    (acc, row) => ({
      apps: acc.apps + row.apps,
      starts: acc.starts + row.starts,
      minutes: acc.minutes + row.minutes,
      goals: acc.goals + row.goals,
      assists: acc.assists + row.assists,
      cleanSheets: acc.cleanSheets + row.cleanSheets,
      fees: acc.fees + (row.transferFee ?? 0),
      hasFee: acc.hasFee || row.transferFee !== null,
    }),
    { apps: 0, starts: 0, minutes: 0, goals: 0, assists: 0, cleanSheets: 0, fees: 0, hasFee: false },
  );
  const totalAverage = ratingApps > 0 ? weightedRating / ratingApps : 0;

  return (
    <div className="flex flex-col gap-3">
      <div className="rounded-lg border border-line bg-ink-850 px-3 py-2.5">
        <SectionLabel
          right={
            <span className="text-[11px] text-faint">
              {profile.honors.length} recorded
            </span>
          }
        >
          Honors &amp; Milestones
        </SectionLabel>
        {profile.honors.length === 0 ? (
          <p className="mt-1.5 text-[13px] text-faint">
            No honours or appearance milestones yet. Titles, awards, and 50/100/200-app
            milestones appear here at season rollover.
          </p>
        ) : (
          <div className="mt-1.5 flex flex-wrap gap-1.5">
            {profile.honors.map((honor, index) => (
              <Badge
                key={`${honor.seasonStartYear}-${honor.kind}-${honor.label}-${index}`}
                tone={
                  honor.kind === "league_title" || honor.kind === "golden_boot"
                    ? "amber"
                    : honor.kind === "player_of_season" ||
                        honor.kind === "player_of_month"
                      ? "emerald"
                      : "sky"
                }
                title={`${honor.season} · ${honor.clubName}`}
              >
                <span className="tabnum text-[11px] opacity-75">{honor.season}</span>
                {honor.label}
              </Badge>
            ))}
          </div>
        )}
      </div>

      <Panel title="Career history" bodyClassName="overflow-auto" className="min-h-0">
        {history.length === 0 ? (
          <EmptyState title="No career history" body="Season records appear after the first season rolls over." />
        ) : (
          <table className="w-full min-w-[820px] border-collapse text-left text-[13px]">
            <thead className="sticky top-0 z-10 bg-ink-850 shadow-[0_1px_0_0_var(--color-line)]">
              <tr>
                <th className="h-8 px-2.5 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Season</th>
                <th className="h-8 px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Club</th>
                <th className="h-8 px-2 text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">League</th>
                <th className="h-8 w-12 px-2 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Apps</th>
                <th className="h-8 w-12 px-2 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Starts</th>
                <th className="h-8 w-16 px-2 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Mins</th>
                <th className="h-8 w-11 px-2 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Gls</th>
                <th className="h-8 w-11 px-2 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Ast</th>
                <th className="h-8 w-11 px-2 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">CS</th>
                <th className="h-8 w-16 px-2 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Avg</th>
                <th className="h-8 w-20 px-2 text-right text-[12px] font-semibold uppercase tracking-[0.12em] text-faint">Fee</th>
              </tr>
            </thead>
            <tbody>
              {history.map((row, index) => (
                <tr
                  key={`${row.seasonStartYear}-${row.clubId ?? "fa"}-${index}`}
                  className={cn(
                    "h-[31px] border-b border-line-soft/60",
                    row.isCurrent && "bg-steel-400/[0.05]",
                  )}
                >
                  <td className="whitespace-nowrap px-2.5 tabnum text-muted">
                    {row.season}
                    {row.isCurrent ? (
                      <span className="ml-1.5 rounded border border-steel-400/30 bg-steel-400/10 px-1 text-[11px] text-steel-200">
                        Active
                      </span>
                    ) : null}
                  </td>
                  <td className="max-w-40 truncate px-2">
                    {row.clubId !== null ? (
                      <EntityLink
                        kind="club"
                        id={row.clubId}
                        label={row.clubName}
                        onNavigate={onNavigate}
                        className="text-paper"
                      />
                    ) : (
                      <span className="text-muted">{row.clubName}</span>
                    )}
                  </td>
                  <td className="max-w-40 truncate px-2 text-muted">{row.leagueName}</td>
                  <td className="px-2 text-right tabnum text-muted">{row.apps}</td>
                  <td className="px-2 text-right tabnum text-muted">{row.starts}</td>
                  <td className="px-2 text-right tabnum text-muted">{row.minutes}</td>
                  <td className="px-2 text-right tabnum text-paper">{row.goals}</td>
                  <td className="px-2 text-right tabnum text-paper">{row.assists}</td>
                  <td className="px-2 text-right tabnum text-muted">{row.cleanSheets}</td>
                  <td className={cn("px-2 text-right tabnum", ratingClass(row.avgRating ?? 0))}>
                    {(row.avgRating ?? 0) > 0 ? (row.avgRating ?? 0).toFixed(2) : "—"}
                  </td>
                  <td className="px-2 text-right tabnum text-amber-300">
                    {row.transferFee === null
                      ? "—"
                      : row.transferFee === 0
                        ? "Free"
                        : formatMoney(row.transferFee)}
                  </td>
                </tr>
              ))}
            </tbody>
            <tfoot>
              <tr className="border-t border-line bg-ink-900/80 font-semibold text-paper">
                <td className="px-2.5 py-2" colSpan={3}>
                  Career Totals
                </td>
                <td className="px-2 text-right tabnum">{totals.apps}</td>
                <td className="px-2 text-right tabnum">{totals.starts}</td>
                <td className="px-2 text-right tabnum">{totals.minutes}</td>
                <td className="px-2 text-right tabnum">{totals.goals}</td>
                <td className="px-2 text-right tabnum">{totals.assists}</td>
                <td className="px-2 text-right tabnum">{totals.cleanSheets}</td>
                <td className={cn("px-2 text-right tabnum", ratingClass(totalAverage))}>
                  {totalAverage > 0 ? totalAverage.toFixed(2) : "—"}
                </td>
                <td className="px-2 text-right tabnum text-amber-300">
                  {totals.hasFee ? formatMoney(totals.fees) : "—"}
                </td>
              </tr>
            </tfoot>
          </table>
        )}
      </Panel>
    </div>
  );
}

function InfoRow({
  label,
  value,
  last = false,
}: {
  label: string;
  value: string;
  last?: boolean;
}) {
  return (
    <div className={cn("flex h-8 items-center justify-between gap-3 border-b border-line", last && "border-b-0")}>
      <span className="text-[13px] text-faint">{label}</span>
      <span className="truncate text-[13px] text-muted">{value}</span>
    </div>
  );
}

function ForceTransferModal({
  player,
  options,
  onClose,
  onDone,
}: {
  player: PlayerProfile["player"];
  options: WorldOptions | null;
  onClose: () => void;
  onDone: (profile: PlayerProfile) => void;
}) {
  const [query, setQuery] = useState("");
  const [clubId, setClubId] = useState("");
  const [fee, setFee] = useState("0");
  const [wage, setWage] = useState("");
  const [expires, setExpires] = useState("");
  const [squadNumber, setSquadNumber] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const clubs = useMemo(() => {
    const needle = query.trim().toLowerCase();
    const all = options?.clubs ?? [];
    if (!needle) return all;
    return all.filter(
      (club) =>
        club.name.toLowerCase().includes(needle) ||
        club.shortName.toLowerCase().includes(needle) ||
        club.leagueName.toLowerCase().includes(needle) ||
        club.nation.toLowerCase().includes(needle),
    );
  }, [options, query]);

  const confirm = async () => {
    setBusy(true);
    setError(null);
    try {
      const feeValue = Number(fee);
      if (!Number.isFinite(feeValue) || feeValue < 0) {
        throw new Error("Fee must be zero or a positive number.");
      }
      const request: ForceTransferRequest_Deserialize = {
        playerId: player.id,
        toClubId: clubId === "" ? null : Number(clubId),
        fee: Math.trunc(feeValue),
        wage: wage.trim() === "" ? null : Number(wage),
        contractExpiresIso: expires.trim() === "" ? null : expires,
        squadNumber: squadNumber.trim() === "" ? null : Number(squadNumber),
      };
      const next = await commands.forceTransferPlayer(request);
      onDone(next);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-[2px]">
      <div className="flex max-h-[90dvh] w-full max-w-2xl flex-col overflow-hidden rounded-xl border border-line bg-ink-900 shadow-2xl">
        <div className="flex items-center justify-between border-b border-line px-4 py-3">
          <div>
            <p className="text-[12px] font-semibold text-paper">Force transfer</p>
            <p className="mt-0.5 text-[13px] text-muted">
              {player.name} · {player.clubName} · {player.positionLabel}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="h-7 w-7 rounded-md border border-line bg-ink-850 text-[15px] leading-none text-muted hover:text-paper"
            aria-label="Close"
          >
            ×
          </button>
        </div>

        <div className="flex min-h-0 flex-col gap-2 overflow-y-auto p-3">
          {error ? <ErrorBlock message={error} /> : null}
          <div className="grid gap-2 sm:grid-cols-2">
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Search clubs
              <input
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder="Name, code, league, or nation"
                className="h-8 rounded-md border border-line bg-ink-950 px-2 text-[13px] text-paper outline-none placeholder:text-faint focus:border-amber-400/40"
              />
            </label>
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Destination
              <select
                value={clubId}
                onChange={(event) => setClubId(event.target.value)}
                className="h-8 rounded-md border border-line bg-ink-950 px-1 text-[13px] text-paper outline-none focus:border-amber-400/40"
              >
                <option value="">Release to free agents</option>
                {clubs.map((club) => (
                  <option key={club.id} value={club.id}>
                    {club.name} ({club.shortName}) · {club.leagueName}
                  </option>
                ))}
              </select>
            </label>
          </div>

          <div className="grid gap-2 sm:grid-cols-4">
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Fee (0 = free)
              <input
                type="number"
                min={0}
                value={fee}
                onChange={(event) => setFee(event.target.value)}
                className="h-8 rounded-md border border-line bg-ink-950 px-2 text-right tabnum text-[13px] text-paper outline-none focus:border-amber-400/40"
              />
            </label>
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              New wage
              <input
                type="number"
                min={1}
                value={wage}
                onChange={(event) => setWage(event.target.value)}
                placeholder="Keep"
                className="h-8 rounded-md border border-line bg-ink-950 px-2 text-right tabnum text-[13px] text-paper outline-none placeholder:text-faint focus:border-amber-400/40"
              />
            </label>
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Contract until
              <input
                type="date"
                value={expires}
                onChange={(event) => setExpires(event.target.value)}
                className="h-8 rounded-md border border-line bg-ink-950 px-1 text-[13px] tabnum text-paper outline-none focus:border-amber-400/40"
              />
            </label>
            <label className="flex flex-col gap-1 text-[13px] text-faint">
              Squad no
              <input
                type="number"
                min={1}
                max={99}
                value={squadNumber}
                onChange={(event) => setSquadNumber(event.target.value)}
                placeholder="Auto"
                className="h-8 rounded-md border border-line bg-ink-950 px-2 text-right tabnum text-[13px] text-paper outline-none placeholder:text-faint focus:border-amber-400/40"
              />
            </label>
          </div>

          <p className="text-[13px] leading-relaxed text-faint">
            The move is immediate. Both squads are revalidated before the change is saved.
          </p>

          <div className="flex items-center justify-between gap-2 border-t border-line pt-2">
            <span className="text-[13px] text-faint">
              {clubId === "" ? "Destination: free agency" : "Destination: selected club"}
            </span>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={onClose}
                className="h-8 rounded-md border border-line bg-ink-850 px-3 text-[13px] text-muted hover:text-paper"
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={() => void confirm()}
                disabled={busy}
                className="h-8 rounded-md border border-red-400/45 bg-red-400/12 px-3 text-[13px] font-semibold text-red-300 hover:bg-red-400/20 disabled:opacity-45"
              >
                {busy ? "Moving…" : "Confirm transfer"}
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
