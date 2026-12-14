-- Phase 6 live matchday archive.
--
-- The career save owns the match result and player season totals. This table
-- keeps the rich live snapshot (event stream, player stamina, live ratings, and
-- team statistics) so a finished interactive match can be reopened after a
-- restart without replaying the engine.
CREATE TABLE live_match_reports (
    fixture_id        INTEGER PRIMARY KEY,
    season_start_year INTEGER NOT NULL,
    match_date        TEXT NOT NULL,
    home_club_id      INTEGER NOT NULL,
    away_club_id      INTEGER NOT NULL,
    home_goals        INTEGER NOT NULL,
    away_goals        INTEGER NOT NULL,
    seed              INTEGER NOT NULL,
    payload_json      TEXT NOT NULL,
    created_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE INDEX live_match_reports_date_idx
    ON live_match_reports (match_date DESC, fixture_id DESC);
