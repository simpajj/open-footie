Crowd sample files expected by ui/src/audio/sfx.ts:

- crowd-goal.mp3   Primary: intense stadium goal roar (preloaded on first user gesture)
- crowd-ooh.mp3    Optional: near-miss / woodwork gasp
- crowd-cheer.mp3  Optional: big save / win applause
- crowd-boo.mp3    Optional: foul / card / conceded goal

Optional files that are missing (HTTP 404) are skipped silently. The game never
falls back to synthesized noise crowds.
