import type { LiveEvent, LiveTeam } from "../lib/models";
import { grimCopy } from "./chaosTheme";

export type OmenTone =
  | "goal"
  | "chance"
  | "save"
  | "card"
  | "sub"
  | "whistle"
  | "info"
  | "chaos";

export type OmenLine = {
  text: string;
  label: string;
  tone: OmenTone;
};

const CARD_LABEL: Record<string, string> = {
  foul: "YELLOW",
  second_yellow: "SECOND YELLOW",
  serious_foul: "RED CARD",
};

function pick(seed: number, lines: string[]): string {
  if (lines.length === 0) return "";
  const index = Math.abs(Math.floor(Math.sin(seed * 12.9898 + 78.233) * 43758.5453)) % lines.length;
  return lines[index]!;
}

/**
 * Fatalistic, floodlit bloodsport narration for Chaos Mode. No slot-machine
 * slang, no emojis; every minute reads like a chapter from a grim ledger.
 */
export function chaosCommentaryFor(
  event: LiveEvent,
  home: LiveTeam,
  away: LiveTeam,
): OmenLine {
  const side = event.side === "home" ? home : event.side === "away" ? away : null;
  const team = grimCopy(side?.name) || "The condemned";
  const actor = event.actorName ?? "A nameless soul";
  const partner = event.partnerName ?? "his accomplice";
  const opponent = event.opponentName ?? "some poor defender";
  const score = `${event.scoreHome ?? 0}–${event.scoreAway ?? 0}`;
  const seed = event.id * 37 + event.minute * 13 + actor.length;
  const tags = event.tags ?? [];

  switch (event.kind) {
    case "kick_off": {
      if (event.minute === 0) {
        return {
          tone: "whistle",
          label: "KICK-OFF",
          text: pick(seed, [
            "The floodlights hum over the abyss. The whistle sounds, and eleven souls step into the dark.",
            `Kick-off. ${team} march out as though the night owes them blood.`,
            "The referee raises the whistle. Somewhere in the stands, a torch gutters.",
            "We begin under a cold sky. No mercy is promised, and none is expected.",
          ]),
        };
      }
      return {
        tone: "whistle",
        label: "SECOND HALF",
        text: pick(seed, [
          "Second half. The mud is heavier now, and so are the consciences.",
          "Back under way. The abyss has tasted blood and wants the rest of the match.",
          "Second half kick-off. The foul air thickens; somebody will limp from this pitch.",
        ]),
      };
    }
    case "goal": {
      const homeScore = event.scoreHome ?? 0;
      const awayScore = event.scoreAway ?? 0;
      const ownScore = event.side === "home" ? homeScore : awayScore;
      const opponentScore = event.side === "home" ? awayScore : homeScore;
      const goalKind =
        ownScore === opponentScore
          ? "equaliser"
          : ownScore < opponentScore
            ? "pullback"
            : ownScore === opponentScore + 1
              ? "lead"
              : "extend";
      const lines =
        goalKind === "equaliser"
          ? [
              `EQUALISER. ${actor} drags ${team} level at ${score}, and the floodlights shiver.`,
              `${actor} makes it ${score}. The dark grows louder; hope is a dangerous thing.`,
              `LEVEL AT ${score}. ${actor} drives it home and the night holds its breath.`,
            ]
          : goalKind === "pullback"
            ? [
                `${actor} claws one back for ${team}. ${score} — a wound, not yet a death.`,
                `${actor} makes it ${score}. The crowd stirs, hungry and unconvinced.`,
                `${actor} keeps ${team} breathing at ${score}. The abyss is not finished with them.`,
              ]
            : goalKind === "lead"
              ? [
                  `LEAD. ${actor} puts ${team} ahead at ${score}. The iron gutters around the pit.`,
                  `${actor} strikes, and ${team} move in front ${score}. Something dark wakes in the stands.`,
                  `${actor} makes it ${score}. The tide turns, cold and merciless.`,
                ]
              : [
                  `${actor} extends the ruin to ${score}. ${team} smell blood and do not relent.`,
                  `ANOTHER. ${actor} makes it ${score} and the night tilts toward the grave.`,
                  `${actor} piles on the misery. ${score} for ${team}; the crowd howls for more.`,
                ];
      return {
        tone: "goal",
        label: "GOAL",
        text: pick(seed, lines),
      };
    }
    case "woodwork":
      return {
        tone: "chaos",
        label: "IRON WORK",
        text: pick(seed, [
          `${actor} strikes the frame. The iron rings like a struck coffin lid.`,
          `OFF THE POST. ${actor} was inches from a moment that would outlive him.`,
          `The woodwork refuses ${actor}. The abyss is not without a sense of humour.`,
        ]),
      };
    case "save":
      return {
        tone: "save",
        label: "SAVE",
        text: pick(seed, [
          `${actor} throws himself into the dark and comes up with the ball.`,
          `DENIED. ${actor} stands tall while the strikers curse beneath the floodlights.`,
          `${partner} already saw the net tremble. ${actor} had other designs.`,
          `A brutal stop by ${actor}. The keeper has no intention of yielding tonight.`,
        ]),
      };
    case "shot_on_target":
      return {
        tone: "chance",
        label: tags.includes("big_chance") ? "BIG CHANCE" : "ON TARGET",
        text: pick(seed, [
          `${actor} lets fly; the keeper must earn his evening now.`,
          `A hammer from ${actor}, forcing a save and a ripple of unease.`,
          tags.includes("long_range")
            ? `${actor} strikes from an outrageous distance. The keeper barely sees it through the murk.`
            : `${actor} drives it goalward. The black air fills with a thousand held breaths.`,
        ]),
      };
    case "shot_off_target":
      return {
        tone: "chance",
        label: "WIDE",
        text: pick(seed, [
          `${actor} skies it into the dark. Somewhere above, a flock of crows scatters.`,
          `Wide. ${actor} may have been aiming for the distant chimneys.`,
          `${actor} drags it into the stand. The night offers no refund for such waste.`,
          "That one had ambition, at least. It now has a postcode and a frost.",
        ]),
      };
    case "pass": {
      if (event.completed) {
        if (tags.includes("key_pass")) {
          return {
            tone: "chance",
            label: "RAZOR PASS",
            text: pick(seed, [
              `${actor} cuts the defence apart like wet parchment. ${partner} is through.`,
              `A pass of cold precision from ${actor}; ${partner} gallops into the dark.`,
              `Silken from ${actor}. ${partner} has the exit in sight and the crowd rises.`,
            ]),
          };
        }
        if (tags.includes("through_ball")) {
          return {
            tone: "chance",
            label: "THROUGH BALL",
            text: pick(seed, [
              `${actor} threads it through the eye of a needle for ${partner}.`,
              `Blind faith from ${actor}, and ${partner} finds it in behind.`,
            ]),
          };
        }
        return {
          tone: "info",
          label: "PROBING",
          text: pick(seed, [
            `${actor} slips it to ${partner}. The dark listens.`,
            `Neat link-up: ${actor} to ${partner}. The pressure gathers.`,
            `${actor} keeps the ball moving toward ${partner}.`,
            `${partner} collects cleanly from ${actor}.`,
          ]),
        };
      }
      if (tags.includes("foul") && opponent) {
        return {
          tone: "card",
          label: "FREE KICK",
          text: pick(seed, [
            `${opponent} clatters ${actor}. The referee reaches for his book with grim duty.`,
            `CRUNCH. ${opponent} goes through the back of ${actor}. Free kick.`,
            `${actor} is hacked down by ${opponent}. The crowd bays for iron and consequence.`,
          ]),
        };
      }
      if (opponent) {
        return {
          tone: "info",
          label: "TURNOVER",
          text: pick(seed, [
            `${opponent} picks off ${actor}'s pass. The night tilts against them.`,
            `Intercepted. ${opponent} steals it right off ${actor}'s toes.`,
            `${actor} is picked clean by ${opponent}. Ouch.`,
          ]),
        };
      }
      return {
        tone: "info",
        label: "LOOSE BALL",
        text: pick(seed, [
          `${actor}'s pass squirts out of play. The crowd groans into the cold.`,
          `Overhit by ${actor}. Goal kick, and a moment of quiet dread.`,
          `Loose and listless from ${actor}.`,
        ]),
      };
    }
    case "dribble": {
      const wide = tags.includes("solo_run");
      if (event.completed) {
        return {
          tone: "chance",
          label: wide ? "SOLO RUN" : "SKILL",
          text: pick(seed, [
            `${actor} leaves ${opponent} for dead. The crowd howls like something starved.`,
            wide
              ? `${actor} turns and glides past half the team through the black air.`
              : `${actor} wriggles past ${opponent} as though the dark itself were a dance floor.`,
            `ANKLES BROKEN. ${actor} dances around ${opponent}.`,
          ]),
        };
      }
      if (tags.includes("foul") && opponent) {
        return {
          tone: "card",
          label: "FOUL",
          text: pick(seed, [
            `${opponent} hacks ${actor} down. Unpleasant? Yes. Effective? For now.`,
            `${actor} is scythed down by ${opponent}.`,
          ]),
        };
      }
      return {
        tone: "info",
        label: "TACKLED",
        text: pick(seed, [
          `${opponent} dispossesses ${actor} with a crunching tackle.`,
          `${actor} runs into a wall named ${opponent}.`,
          `Turnover. ${opponent} rips the ball away from ${actor}.`,
        ]),
      };
    }
    case "yellow_card":
      return {
        tone: "card",
        label: "YELLOW CARD",
        text: pick(seed, [
          `The referee books ${actor}. The crowd scents blood and consequence in equal measure.`,
          `BOOKED. ${actor} enters the referee's little black ledger.`,
          `${actor} is cautioned after ${CARD_LABEL[event.reason ?? "foul"] ?? "a foul"}.`,
          `A yellow card for ${actor}. The night records another debt.`,
        ]),
      };
    case "red_card":
      return {
        tone: "card",
        label: "RED CARD",
        text: pick(seed, [
          `RED CARD. ${actor} is sent into the dark, and the crowd roars for more.`,
          `OFF. ${actor} sees crimson for ${CARD_LABEL[event.reason ?? "serious_foul"] ?? "a foul"}.`,
          `The referee points to the tunnel. ${actor} begins the long walk alone.`,
        ]),
      };
    case "injury":
      return {
        tone: "info",
        label: "INJURY",
        text: pick(seed, [
          `${actor} goes down in a heap. ${event.severity ?? "A knock"} — the physio hurries in.`,
          `Bad news. ${actor} is hurt, and the night grows a shade darker.`,
        ]),
      };
    case "substitution":
      return {
        tone: "sub",
        label: "SUB",
        text: pick(seed, [
          `Fresh legs. ${partner} replaces ${actor}; the bench stirs like a waking beast.`,
          `Substitution: ${actor} leaves the pitch, ${partner} steps into the gloom.`,
          `A change. ${actor} makes way for ${partner}.`,
        ]),
      };
    case "pressure_shift": {
      const locked = event.pressureState === "locked_in";
      return {
        tone: locked ? "chance" : "info",
        label: locked ? "LOCKED IN" : "RATTLED",
        text: locked
          ? `${actor} is LOCKED IN. The crowd can feel something terrible gathering.`
          : `${actor} looks rattled. The night leans in for the kill.`,
      };
    }
    case "full_time":
      return {
        tone: "whistle",
        label: "FULL TIME",
        text: pick(seed, [
          `FULL TIME. ${score}. The ledger opens and the spoils are weighed.`,
          `That is the whistle. ${score}. Count your crowns, if any remain.`,
          `Full time. What a grim little spectacle. ${score}.`,
        ]),
      };
    default:
      return {
        tone: "info",
        label: "LIVE",
        text: pick(seed, [
          `${team} keep the ball moving. The abyss watches from the stands.`,
          "The floodlights cut the dark. Something ugly is gathering.",
          "Tension curls through the pit. No one here is safe.",
        ]),
      };
  }
}

const VISIBLE_KINDS = new Set([
  "kick_off",
  "goal",
  "woodwork",
  "yellow_card",
  "red_card",
  "injury",
  "substitution",
  "full_time",
  "pressure_shift",
  "save",
  "shot_on_target",
  "shot_off_target",
]);

export function chaosVisibleEvents(events: LiveEvent[]): LiveEvent[] {
  const selected: LiveEvent[] = [];
  for (let index = 0; index < events.length; index += 1) {
    const event = events[index]!;
    if (!VISIBLE_KINDS.has(event.kind)) continue;
    const next = events[index + 1];
    if (
      (event.kind === "shot_on_target" || event.kind === "shot_off_target") &&
      next &&
      next.minute === event.minute &&
      (next.kind === "goal" || next.kind === "save")
    ) {
      continue;
    }
    selected.push(event);
  }
  return selected.slice(-160).reverse();
}
