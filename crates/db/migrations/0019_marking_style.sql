-- Marking scheme on persisted match identity pulses.
--
-- The JSON career payload remains the source of truth, and old pulses default
-- to the neutral Mixed marking style so existing saves load unchanged.
ALTER TABLE match_identity_pulses ADD COLUMN marking_style TEXT NOT NULL DEFAULT 'mixed';
