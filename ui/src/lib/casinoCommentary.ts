import type { CasinoCallout, CasinoPenaltyKick, LiveEvent, LiveTeam } from "./models";

export type CasinoCommentaryTone =
  | "goal"
  | "chance"
  | "save"
  | "card"
  | "sub"
  | "whistle"
  | "info"
  | "chaos";

export type CasinoCommentaryLine = {
  text: string;
  label: string;
  tone: CasinoCommentaryTone;
};

const CARD_LABEL: Record<string, string> = {
  foul: "YELLOW",
  second_yellow: "SECOND YELLOW",
  serious_foul: "RED CARD",
};

function pick(seed: number, lines: string[]): string {
  if (lines.length === 0) return "";
  const index = Math.abs(Math.floor(Math.sin(seed * 12.9898 + 78.233) * 43758.5453)) % lines.length;
  return lines[index];
}

/**
 * Dedicated, unapologetically arcade Casino commentary. Career Mode keeps its
 * measured football prose; this layer turns every tick into a slot machine.
 */
export function casinoCommentaryFor(
  event: LiveEvent,
  home: LiveTeam,
  away: LiveTeam,
): CasinoCommentaryLine {
  const side = event.side === "home" ? home : event.side === "away" ? away : null;
  const team = side?.name ?? "The house";
  const actor = event.actorName ?? "Mystery Man";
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
            "Ladies and gentlemen, place your bets! The whistle blows and the chaos begins!",
            `Kick-off! ${team} storm out like they have a parlay riding on the first minute!`,
            "The ref blows up and the confetti cannons go off! Let's get weird!",
            "We are LIVE from the RNGezus Arena! No draws, no mercy, no refunds!",
          ]),
        };
      }
      return {
        tone: "whistle",
        label: "SECOND HALF",
        text: pick(seed, [
          "Second half! The slot machine reels are spinning again!",
          "Back under way! Someone check the referee's bank account.",
          "Second half kick-off! The crowd is already chanting for a Jackpot!",
        ]),
      };
    }
    case "goal": {
      const homeScore = event.scoreHome ?? 0;
      const awayScore = event.scoreAway ?? 0;
      const matchesSelected = event.side === "home";
      const ownScore = matchesSelected ? homeScore : awayScore;
      const opponentScore = matchesSelected ? awayScore : homeScore;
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
              `EQUALISER!! ${actor} makes it ${score} and the arena ERUPTS!`,
              `${actor} ties it up at ${score}! The RNGezus Arena is SHAKING!`,
              `LEVEL! ${actor} drags ${team} back to ${score} with a thunderbolt!`,
            ]
          : goalKind === "pullback"
            ? [
                `${actor} pulls one back for ${team}! It's ${score}, still work to do!`,
                `CONSOLATION? ${actor} makes it ${score} — the crowd wants more!`,
                `${actor} keeps hope alive at ${score}!`,
              ]
            : goalKind === "lead"
              ? [
                  `LEAD THE CHAOS!! ${actor} makes it ${score} for ${team}!`,
                  `${actor} fires ${team} in front ${score}! The place goes berserk!`,
                  `GET IN! ${actor} puts ${team} ahead ${score}!`,
                ]
              : [
                  `${actor} EXTENDS the lead to ${score}! ${team} are running riot!`,
                  `ANOTHER ONE! ${actor} makes it ${score} and this is turning into a rout!`,
                  `${actor} piles it on! ${score} for ${team}!`,
                ];
      return {
        tone: "goal",
        label: "GOAL!",
        text: pick(seed, lines),
      };
    }
    case "woodwork": {
      return {
        tone: "chaos",
        label: "WOODWORK!",
        text: pick(seed, [
          `${actor} rattles the frame! The crossbar is still vibrating like a tuning fork!`,
          `OFF THE POST! Inches from immortality for ${actor}!`,
          `The woodwork denies ${actor} — for now! The RNGezus is watching!`,
        ]),
      };
    }
    case "save": {
      return {
        tone: "save",
        label: "SAVE!",
        text: pick(seed, [
          `${actor} pulls off a save that defies geometry!`,
          `DENIED! ${actor} stands tall like a brick wall with reflexes!`,
          `${partner} thought that was in. ${actor} said NOT TODAY.`,
          `Huge stop by ${actor}! The keeper is cooking!`,
        ]),
      };
    }
    case "shot_on_target": {
      return {
        tone: "chance",
        label: tags.includes("big_chance") ? "BIG CHANCE!" : "ON TARGET",
        text: pick(seed, [
          `${actor} unloads! The keeper has to deal with it!`,
          `CRACK! ${actor} tests the keeper from range!`,
          tags.includes("long_range")
            ? `${actor} hits it from the parking lot! The keeper just sees a blur!`
            : `${actor} whips it goalward! The crowd rises!`,
        ]),
      };
    }
    case "shot_off_target": {
      return {
        tone: "chance",
        label: "MISSED!",
        text: pick(seed, [
          `${actor} launches it into the upper atmosphere. The satellites are furious.`,
          `Wide! ${actor} might be aiming for the concession stand.`,
          `${actor} slices it into row Z. The seagulls dive for cover.`,
          `That one had potential. Now it has a zip code.`,
        ]),
      };
    }
    case "pass": {
      if (event.completed) {
        if (event.tags.includes("key_pass")) {
          return {
            tone: "chance",
            label: "LASER PASS",
            text: pick(seed, [
              `${actor} splits the defence like a hot knife through butter! ${partner} is away!`,
              `OH! ${actor} just found ${partner} with a pass that requires a manual!`,
              `Silky from ${actor}! ${partner} is through and the crowd is on its feet!`,
            ]),
          };
        }
        if (event.tags.includes("through_ball")) {
          return {
            tone: "chance",
            label: "THROUGH BALL",
            text: pick(seed, [
              `${actor} threads it through the eye of a needle for ${partner}!`,
              `Telepathic! ${actor} finds ${partner} in behind!`,
            ]),
          };
        }
        return {
          tone: "info",
          label: "TIKI-TAKA",
          text: pick(seed, [
            `${actor} taps it to ${partner}. The combo meter twitches.`,
            `Neat link-up: ${actor} to ${partner}. Keep the reels spinning!`,
            `${actor} keeps the ball rolling toward ${partner}.`,
            `${partner} receives it cleanly from ${actor}.`,
            `Simple stuff from ${actor}, but every pass feeds the machine!`,
          ]),
        };
      }
      if (event.tags.includes("foul") && opponent) {
        return {
          tone: "card",
          label: "FREE KICK",
          text: pick(seed, [
            `${opponent} clatters ${actor}! The ref reaches for his pocket!`,
            `CRUNCH! ${opponent} goes through the back of ${actor}. Free kick!`,
            `${actor} is chopped down by ${opponent}. The crowd demands a card!`,
          ]),
        };
      }
      if (opponent) {
        return {
          tone: "info",
          label: "TURNOVER",
          text: pick(seed, [
            `${opponent} picks off ${actor}'s pass! The combo counter shudders!`,
            `Intercepted! ${opponent} steals it right off ${actor}'s toes.`,
            `${actor} is picked clean by ${opponent}. Ouch.`,
          ]),
        };
      }
      return {
        tone: "info",
        label: "LOOSE BALL",
        text: pick(seed, [
          `${actor}'s pass squirts out of play. The crowd groans.`,
          `Overhit by ${actor}. Goal kick.`,
          `Loose and loose from ${actor}.`,
        ]),
      };
    }
    case "dribble": {
      const wide = event.tags.includes("solo_run");
      if (event.completed) {
        return {
          tone: "chance",
          label: wide ? "SOLO RUN!" : "SKILLS!",
          text: pick(seed, [
            `${actor} leaves ${opponent} for dead! The crowd howls!`,
            wide
              ? `${actor} turns on the afterburners and glides past half the team!`
              : `${actor} wriggles past ${opponent} like it's a video game!`,
            `ANKLES BROKEN! ${actor} dances around ${opponent}!`,
          ]),
        };
      }
      if (event.tags.includes("foul") && opponent) {
        return {
          tone: "card",
          label: "FOUL",
          text: pick(seed, [
            `${opponent} hacks ${actor} down! Fashionable? No. Effective? Maybe.`,
            `${actor} is scythed down by ${opponent}!`,
          ]),
        };
      }
      return {
        tone: "info",
        label: "TACKLED",
        text: pick(seed, [
          `${opponent} dispossesses ${actor} with a crunching tackle!`,
          `${actor} runs into a wall named ${opponent}.`,
          `Turnover! ${opponent} rips the ball away from ${actor}.`,
        ]),
      };
    }
    case "yellow_card":
      return {
        tone: "card",
        label: "YELLOW CARD",
        text: pick(seed, [
          `The referee books ${actor}. Ka-ching! The crowd smells Chips!`,
          `YELLOW! ${actor} enters the referee's little black book!`,
          `${actor} goes into the book after ${CARD_LABEL[event.reason ?? "foul"] ?? "a foul"}.`,
          `That's a booking for ${actor}. The Chaos Meter approves.`,
        ]),
      };
    case "red_card":
      return {
        tone: "card",
        label: "RED CARD",
        text: pick(seed, [
          `RED CARD!! ${actor} is off! And the crowd loses its collective mind!`,
          `OFF! ${actor} sees red for ${CARD_LABEL[event.reason ?? "serious_foul"] ?? "a foul"}!`,
          `The referee points to the tunnel! ${actor} takes the long walk!`,
        ]),
      };
    case "injury":
      return {
        tone: "info",
        label: "INJURY",
        text: pick(seed, [
          `${actor} goes down in a heap. ${event.severity ?? "knock"}.`,
          `Uh oh, ${actor} is hurt. The physio sprints on with the magic spray.`,
        ]),
      };
    case "substitution":
      return {
        tone: "sub",
        label: "SUB",
        text: pick(seed, [
          `Fresh legs! ${partner} replaces ${actor}!`,
          `Substitution: ${actor} off, ${partner} on. The bench mob stirs!`,
          `A change! ${actor} makes way for ${partner}.`,
        ]),
      };
    case "pressure_shift": {
      const locked = event.pressureState === "locked_in";
      return {
        tone: locked ? "chance" : "info",
        label: locked ? "LOCKED IN" : "RATTLED",
        text: locked
          ? `${actor} is LOCKED IN! The crowd can feel something ridiculous brewing.`
          : `${actor} looks rattled. The slot machine is wobbling.`,
      };
    }
    case "full_time":
      return {
        tone: "whistle",
        label: "FULL TIME",
        text: pick(seed, [
          `FULL TIME! ${score}! The payout desk is opening!`,
          `That's the whistle! ${score}! Count the Chips!`,
          `Full time! What a ride! ${score}!`,
        ]),
      };
    default:
      return {
        tone: "info",
        label: "LIVE",
        text: pick(seed, [
          `${team} keep the ball moving. The RNGezus is watching.`,
          "The crowd is on its feet. Something wild is coming.",
          "Chaos in the air at the RNGezus Arena.",
        ]),
      };
  }
}

export function casinoVisibleEvents(events: LiveEvent[]): LiveEvent[] {
  const keep = new Set([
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
  const selected: LiveEvent[] = [];
  for (let index = 0; index < events.length; index += 1) {
    const event = events[index];
    if (!keep.has(event.kind)) continue;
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

export function calloutKindKey(kind: string): string {
  return kind.replace(/_/g, "").toLowerCase();
}

export function calloutKindBadge(callout: CasinoCallout): string {
  switch (calloutKindKey(callout.kind)) {
    case "critgoal":
      return "CRITICAL!";
    case "doublegoal":
      return "DOUBLE GOAL!";
    case "woodworkmiracle":
      return "WOODWORK MIRACLE!";
    case "bribedref":
      return "REF BRIBED!";
    case "fevertriggered":
      return "FEVER TIME!";
    case "jackpotchips":
      return "JACKPOT!";
    case "combomilestone":
      return "COMBO!";
    default:
      return "PERK PROC!";
  }
}


export function casinoShootoutLine(
  kick: CasinoPenaltyKick,
  home: LiveTeam,
  away: LiveTeam,
  aiming: boolean,
): string {
  const team = kick.side === "home" ? home : away;
  const seed = kick.round * 53 + kick.kickerName.length * 17 + (aiming ? 7 : 3);
  if (aiming) {
    return pick(seed, [
      `${kick.kickerName} steps up for ${team.name}... ${kick.keeperName} bounces on the line!`,
      `Round ${kick.round}: ${kick.kickerName} vs ${kick.keeperName}. The whole arena holds its breath!`,
      `Here comes ${kick.kickerName}! ${kick.keeperName} stretches those gloves wide...`,
    ]);
  }
  const prefix = kick.perkProc ? `${kick.perkProc} ` : "";
  switch (kick.outcome) {
    case "goal":
      return `${prefix}${pick(seed, [
        `SCORED!! ${kick.kickerName} buries it past ${kick.keeperName}!`,
        `${kick.kickerName} smashes it home! ${kick.keeperName} had no chance!`,
        `Ice cold from ${kick.kickerName}! ${team.name} cash in!`,
      ])}`;
    case "saved":
      return `${prefix}${pick(seed, [
        `SAVED!! ${kick.keeperName} guesses right and swats ${kick.kickerName}'s effort away!`,
        `${kick.keeperName} is a WALL! ${kick.kickerName} is denied!`,
        `Huge stop by ${kick.keeperName}! The shootout twists again!`,
      ])}`;
    case "woodwork":
      return `${prefix}${pick(seed, [
        `CLANG!! ${kick.kickerName} rattles the post! Millimetres from glory!`,
        `OFF THE WOODWORK! ${kick.kickerName} stares at the crossbar in disbelief!`,
        `The frame saves ${team.name}! ${kick.kickerName} hits the upright!`,
      ])}`;
    default:
      return `${prefix}${pick(seed, [
        `MISSED!! ${kick.kickerName} launches it into orbit!`,
        `WIDE! ${kick.kickerName} drags it past the post under all that pressure!`,
        `${kick.kickerName} skies it! The keeper ${kick.keeperName} can only grin.`,
      ])}`;
  }
}
