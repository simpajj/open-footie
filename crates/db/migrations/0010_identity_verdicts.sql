-- Phase 11 identity pulse split and tactic snapshot.
--
-- The match pulse now distinguishes tactical intent from on-pitch execution and
-- keeps the verdict plus the tactics used, so the club analytics match log can
-- query completed matches without re-simulating them.
ALTER TABLE match_identity_pulses ADD COLUMN intent_score INTEGER NOT NULL DEFAULT 0;
ALTER TABLE match_identity_pulses ADD COLUMN outcome_score INTEGER NOT NULL DEFAULT 0;
ALTER TABLE match_identity_pulses ADD COLUMN verdict TEXT NOT NULL DEFAULT 'executed_to_plan';
ALTER TABLE match_identity_pulses ADD COLUMN verdict_detail TEXT NOT NULL DEFAULT '';
ALTER TABLE match_identity_pulses ADD COLUMN formation TEXT NOT NULL DEFAULT '4-4-2';
ALTER TABLE match_identity_pulses ADD COLUMN mentality TEXT NOT NULL DEFAULT 'balanced';
ALTER TABLE match_identity_pulses ADD COLUMN passing_style TEXT NOT NULL DEFAULT 'mixed';
ALTER TABLE match_identity_pulses ADD COLUMN pressing_style TEXT NOT NULL DEFAULT 'normal';

UPDATE match_identity_pulses
SET verdict = 'legacy',
    verdict_detail = 'Legacy pulse — recorded before intent/outcome tracking.'
WHERE intent_score = 0 AND outcome_score = 0;

UPDATE club_identities
SET possession = CASE preset
        WHEN 'full_pitch_domination' THEN 69
        WHEN 'vertical_gegenpress' THEN 38
        WHEN 'controlled_possession' THEN 65
        WHEN 'absorb_and_ambush' THEN 36
        WHEN 'relentless_attack' THEN 45
        WHEN 'pragmatic_grind' THEN 52
        ELSE possession END,
    pressing = CASE preset
        WHEN 'full_pitch_domination' THEN 60
        WHEN 'vertical_gegenpress' THEN 79
        WHEN 'controlled_possession' THEN 26
        WHEN 'absorb_and_ambush' THEN 36
        WHEN 'relentless_attack' THEN 75
        WHEN 'pragmatic_grind' THEN 46
        ELSE pressing END,
    tempo = CASE preset
        WHEN 'full_pitch_domination' THEN 50
        WHEN 'vertical_gegenpress' THEN 72
        WHEN 'controlled_possession' THEN 32
        WHEN 'absorb_and_ambush' THEN 45
        WHEN 'relentless_attack' THEN 72
        WHEN 'pragmatic_grind' THEN 50
        ELSE tempo END,
    attacking_risk = CASE preset
        WHEN 'full_pitch_domination' THEN 52
        WHEN 'vertical_gegenpress' THEN 78
        WHEN 'controlled_possession' THEN 28
        WHEN 'absorb_and_ambush' THEN 41
        WHEN 'relentless_attack' THEN 72
        WHEN 'pragmatic_grind' THEN 46
        ELSE attacking_risk END
WHERE preset <> 'custom';
