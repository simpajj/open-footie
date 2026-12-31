import type { LiveEvent, LiveTeam } from "./models";

export type CommentaryMode = "full" | "highlights";

export type CommentaryTone =
  | "goal"
  | "chance"
  | "save"
  | "card"
  | "sub"
  | "whistle"
  | "info";

export type CommentaryLine = {
  text: string;
  tone: CommentaryTone;
  label?: string;
};

const TIMELINE_KINDS = new Set([
  "kick_off",
  "goal",
  "woodwork",
  "yellow_card",
  "red_card",
  "injury",
  "substitution",
  "full_time",
  "pressure_shift",
]);

const FULL_KINDS = new Set(["save", "shot_on_target", "shot_off_target"]);

/**
 * Build the Match Events timeline, newest first.
 *
 * Routine build-up never enters the feed; it belongs in the live banner. The
 * `full` mode adds ordinary shots and saves, while `highlights` keeps only
 * goals, cards, substitutions, injuries, woodwork, and big saves. A shot that
 * is immediately settled by the same minute's save or goal is dropped so one
 * chance does not become two rows.
 */
export function visibleEvents(events: LiveEvent[], mode: CommentaryMode): LiveEvent[] {
  const selected: LiveEvent[] = [];
  for (let index = 0; index < events.length; index += 1) {
    const event = events[index];
    if (
      event.kind === "highlight_start" ||
      event.kind === "pass" ||
      event.kind === "dribble"
    ) {
      continue;
    }

    const next = events[index + 1];
    if (
      event.kind === "shot_on_target" &&
      next &&
      next.minute === event.minute &&
      (next.kind === "goal" || next.kind === "save")
    ) {
      continue;
    }

    if (mode === "highlights") {
      const bigSave = event.kind === "save" && (event.xg ?? 0) >= 0.4;
      if (!TIMELINE_KINDS.has(event.kind) && !bigSave) continue;
    } else if (!TIMELINE_KINDS.has(event.kind) && !FULL_KINDS.has(event.kind)) {
      continue;
    }

    selected.push(event);
  }
  return selected.reverse();
}

export function commentaryFor(
  event: LiveEvent,
  home: LiveTeam,
  away: LiveTeam,
  rivalryKind?: string | null,
): CommentaryLine {
  const side = event.side === "home" ? home : event.side === "away" ? away : null;
  const seed = event.id * 31 + event.minute * 7;
  const actor = event.actorName ?? "The player";
  const partner = event.partnerName;
  const opponentName = event.opponentName;
  const team = side?.name ?? "the visitors";
  const score = `${event.scoreHome ?? 0}–${event.scoreAway ?? 0}`;
  const xg = event.xg ?? 0;

  switch (event.kind) {
    case "kick_off":
      const derbyLine =
        rivalryKind === "derby"
          ? "Derby day! The crowd is roaring and every challenge matters."
          : rivalryKind === "rivalry"
            ? "Old rivals meet again — the atmosphere is crackling."
            : null;
      return {
        tone: "whistle",
        label: event.minute === 0 ? "KICK-OFF" : "SECOND HALF",
        text:
          event.minute === 0
            ? derbyLine
              ? pick(seed, [
                  derbyLine,
                  `Derby day! ${team} get us under way in a cauldron of noise.`,
                ])
              : pick(seed, [
                  `The whistle goes and ${team} get us under way.`,
                  `Kick-off! The ground is packed and the noise is enormous.`,
                  `We are off. ${team} knock it around and settle early.`,
                ])
            : pick(seed, [
                "Second half under way. No time to catch your breath.",
                "The teams are back out and we go again.",
                "Second half. The manager's words are still ringing out.",
              ]),
      };
    case "highlight_start":
      return {
        tone: "info",
        text: pick(seed, [
          `${team} are building something here.`,
          `A ripple of anticipation around the ground as ${team} push forward.`,
          `${team} have numbers up the pitch and the crowd senses a chance.`,
        ]),
      };
    case "pass": {
      const keyPass = event.tags.includes("key_pass");
      const throughBall = event.tags.includes("through_ball");
      if (event.completed) {
        if (keyPass) {
          return {
            tone: "chance",
            label: "KEY PASS",
            text: pick(seed, [
              `${actor} threads it through for ${partner ?? "the runner"} — the defence is split!`,
              `Beautiful from ${actor}. ${partner ?? "The runner"} is in behind!`,
              `${actor} slides the killer ball. ${partner ?? "The forward"} is on his bike!`,
            ]),
          };
        }
        if (throughBall) {
          return {
            tone: "chance",
            text: pick(seed, [
              `${actor} punches a pass through the lines for ${partner ?? "the runner"}.`,
              `Defence-splitting ball from ${actor} — ${partner ?? "the runner"} is away!`,
            ]),
          };
        }
        if (event.tags.includes("counter_attack")) {
          return {
            tone: "chance",
            text: pick(seed, [
              `Counter! ${actor} releases ${partner ?? "the runner"} at pace.`,
              `${team} break in a flash — ${actor} finds ${partner ?? "the runner"}.`,
            ]),
          };
        }
        return {
          tone: "info",
          text: pick(seed, [
            `${actor} finds ${partner ?? "a teammate"}.`,
            `Neat link-up: ${actor} to ${partner ?? "a teammate"}.`,
            `${actor} keeps it moving.`,
            `Simple pass, ${actor} to ${partner ?? "a teammate"}, but the tempo is rising.`,
          ]),
        };
      }
      if (event.tags.includes("foul") && opponentName) {
        return {
          tone: "card",
          label: "FREE KICK",
          text: pick(seed, [
            `${actor} is clattered by ${opponentName}. Free kick.`,
            `Late from ${opponentName} — the referee has no choice.`,
            `${opponentName} goes through the back of ${actor}. The crowd howls.`,
          ]),
        };
      }
      if (opponentName) {
        return {
          tone: "info",
          label: event.tags.includes("interception") ? "INTERCEPTED" : undefined,
          text: pick(seed, [
            `${opponentName} reads it and cuts out ${actor}'s pass!`,
            `Intercepted! ${opponentName} pounces on a loose ball from ${actor}.`,
            `${actor}'s pass is hunted down by ${opponentName}.`,
          ]),
        };
      }
      return {
        tone: "info",
        text: pick(seed, [
          `${actor}'s pass runs away from its target and out of play.`,
          `Overhit by ${actor}. Goal kick.`,
          `A groan as ${actor} gives it away cheaply.`,
        ]),
      };
    }
    case "dribble":
      if (event.completed) {
        if (event.tags.includes("solo_run")) {
          return {
            tone: "chance",
            label: "SOLO RUN",
            text: pick(seed, [
              `${actor} goes on a mazy run, beating man after man!`,
              `Here comes ${actor}, dancing through the challenges!`,
              `${actor} drops a shoulder and surges into space!`,
            ]),
          };
        }
        return {
          tone: "info",
          text: pick(seed, [
            `${actor} drives forward with the ball.`,
            `Carries it on: ${actor} eats up the ground.`,
            `${actor} skips past the first challenge.`,
          ]),
        };
      }
      if (opponentName) {
        return {
          tone: "info",
          label: "TACKLE",
          text: pick(seed, [
            `${opponentName} snaps into ${actor} and wins it cleanly!`,
            `Blocked! ${opponentName} stands firm against ${actor}.`,
            `${actor} is dispossessed by a crunching ${opponentName} challenge.`,
          ]),
        };
      }
      return {
        tone: "info",
        text: pick(seed, [
          `${actor} loses his footing and the ball squirms away.`,
          `Heavy touch from ${actor}. The move breaks down.`,
        ]),
      };
    case "shot_on_target":
      return {
        tone: "chance",
        label: "SHOT",
        text:
          xg >= 0.45
            ? pick(seed, [
                `${actor} is through — this is the chance!`,
                `Big opportunity! ${actor} pulls the trigger from close range!`,
              ])
            : pick(seed, [
                `${actor} lets fly. Here comes the save...`,
                `Shot from ${actor}! The keeper is tested.`,
                `${actor} rifles one towards goal!`,
              ]),
      };
    case "shot_off_target":
      if (event.tags.includes("long_range")) {
        return {
          tone: "chance",
          label: "OFF TARGET",
          text: pick(seed, [
            `${actor} tries his luck from 30 yards — inches wide!`,
            `Long-range thunder from ${actor}, but it flashes past the post.`,
            `${actor} has a go from distance. The crowd rises... and groans.`,
          ]),
        };
      }
      return {
        tone: "chance",
        label: "OFF TARGET",
        text:
          xg >= 0.35
            ? pick(seed, [
                `Golden chance! ${actor} skews it wide with the goal at his mercy!`,
                `${actor} has to score... and he drags it past the post!`,
              ])
            : pick(seed, [
                `${actor} shoots wide. A near miss.`,
                `Just wide from ${actor}. The away end exhales.`,
                `${actor} snatches at it and the ball flies off target.`,
              ]),
      };
    case "save":
      return {
        tone: "save",
        label: "SAVE",
        text:
          xg >= 0.4
            ? pick(seed, [
                `KEEPER HEROICS! ${actor} somehow keeps out ${partner ?? "the striker"}!`,
                `What a save! ${actor} spreads himself and denies ${partner ?? "the striker"}!`,
                `Denied! ${actor} produces a stunning stop from point-blank range!`,
              ])
            : pick(seed, [
                `Strong hands from ${actor} to keep out ${partner ?? "the shot"}.`,
                `${actor} gets behind it. Routine save, well held.`,
                `Saved by ${actor}. The pressure is building though.`,
              ]),
      };
    case "goal": {
      const assist = partner ? ` Assisted by ${partner}.` : "";
      const goalText = event.tags.includes("long_range")
        ? pick(seed, [
            `WONDER STRIKE! ${actor} unleashes from distance and it flies in!`,
            `From 25 yards — ${actor} has just scored a screamer!`,
          ])
        : event.tags.includes("header")
          ? pick(seed, [
              `TOWERING HEADER! ${actor} rises highest and buries it!`,
              `A bullet header from ${actor}. The keeper never moved!`,
            ])
          : event.tags.includes("counter_attack")
            ? pick(seed, [
                `COUNTER-ATTACK GOAL! ${actor} finishes it with ice in his veins!`,
                `From back to front in seconds — ${actor} applies the finish!`,
              ])
            : event.tags.includes("set_piece")
              ? pick(seed, [
                  `From the set piece, ${actor} pounces! GOAL!`,
                  `The delivery sows confusion and ${actor} forces it home!`,
                ])
              : event.tags.includes("big_chance")
                ? pick(seed, [
                    `BIG CHANCE, BIG FINISH! ${actor} makes no mistake!`,
                    `${actor} takes a breath and finds the corner! GOAL!`,
                  ])
                : pick(seed, [
                    `GOAL! ${actor} finds the corner for ${team}!`,
                    `${actor} strikes and the net ripples! ${team} have scored!`,
                    `It's in! ${actor} sends the crowd into raptures!`,
                    `${actor} buries it! What a moment for ${team}!`,
                  ]);
      const rivalrySuffix =
        rivalryKind === "derby"
          ? " The derby crowd erupts!"
          : rivalryKind === "rivalry"
            ? " The old rivalry ignites!"
            : "";
      return {
        tone: "goal",
        label: "GOAL",
        text: `${goalText}${assist} It is ${score}.${rivalrySuffix}`,
      };
    }
    case "woodwork":
      return {
        tone: "chance",
        label: "WOODWORK",
        text: pick(seed, [
          `OFF THE CROSSBAR! ${actor} can't believe it!`,
          `The post! ${actor}'s effort beats the keeper and comes back out!`,
          `Inches away! ${actor} rattles the woodwork and the whole ground gasps.`,
        ]),
      };
    case "yellow_card":
      return {
        tone: "card",
        label: "YELLOW CARD",
        text: pick(seed, [
          `Yellow card for ${actor}. ${event.reason ?? "A cynical challenge"}.`,
          `${actor} goes into the book. The crowd lets him know.`,
          `Booked: ${actor}, after ${event.reason ?? "a late tackle"}.`,
        ]),
      };
    case "red_card":
      return {
        tone: "card",
        label: "RED CARD",
        text: pick(seed, [
          `RED CARD! ${actor} is off — ${event.reason ?? "serious foul play"}!`,
          `The referee reaches for red. ${actor} is sent for an early bath.`,
          `${actor} sees red. ${team} are down to ten!`,
        ]),
      };
    case "injury":
      return {
        tone: "info",
        label: "INJURY",
        text: pick(seed, [
          `${actor} is down and the physio is on. ${event.severity ?? "A knock"}.`,
          `Concern for ${actor}. He signals to the bench.`,
          `${actor} stays down after that challenge. Worrying.`,
        ]),
      };
    case "substitution":
      return {
        tone: "sub",
        label: "SUBSTITUTION",
        text: pick(seed, [
          `${team} change it: ${partner ?? "the substitute"} on for ${actor}.`,
          `Fresh legs for ${team} — ${partner ?? "the sub"} replaces ${actor}.`,
          `${actor} makes way. ${partner ?? "The substitute"} gets his chance.`,
        ]),
      };
    case "full_time": {
      const rivalrySuffix =
        rivalryKind === "derby"
          ? " Derby bragging rights are settled."
          : rivalryKind === "rivalry"
            ? " The rivalry adds another chapter."
            : "";
      return {
        tone: "whistle",
        label: "FULL TIME",
        text: `Full time: ${home.name} ${event.scoreHome ?? 0}–${event.scoreAway ?? 0} ${away.name}.${rivalrySuffix}`,
      };
    }
    case "pressure_shift": {
      if (event.pressureState === "locked_in") {
        const text =
          event.pressureTrigger === "big_save"
            ? `${actor} is locked in after another huge save!`
            : event.pressureTrigger === "goal" || event.pressureTrigger === "assist"
              ? `${actor} is locked in after that moment of magic!`
              : event.pressureTrigger === "duels_won"
                ? `${actor} is locked in after winning everything at the back!`
                : `${actor} is locked in — everything is clicking.`;
        return { tone: "chance", label: "LOCKED IN", text };
      }
      const text =
        event.pressureTrigger === "yellow_card"
          ? `${actor} looks rattled after that booking.`
          : event.pressureTrigger === "big_chance_missed"
            ? `${actor} looks rattled after spurning that big chance.`
            : event.pressureTrigger === "quick_goals_conceded"
              ? `${actor} looks rattled after conceding in quick succession.`
              : event.pressureTrigger === "conceded_goal"
                ? `${actor} looks rattled after that goal went in.`
                : event.pressureTrigger === "duels_lost"
                  ? `${actor} looks rattled after losing another duel.`
                  : `${actor} looks rattled — the pressure is telling.`;
      return { tone: "card", label: "RATTLED", text };
    }
    default:
      return { tone: "info", text: `${actor} is involved for ${team}.` };
  }
}

function pick<T>(seed: number, values: readonly T[]): T {
  const index = Math.abs(seed) % values.length;
  return values[index];
}
