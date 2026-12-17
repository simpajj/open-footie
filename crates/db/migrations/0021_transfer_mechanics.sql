-- Transfer mechanics: release clauses, sell-on clauses, loans, and Bosman
-- pre-contracts. The JSON career payload remains the source of truth; players
-- persist the contract clauses for world round-trips and the career mirrors
-- make active loans and pending moves queryable.

ALTER TABLE players ADD COLUMN release_clause INTEGER;
ALTER TABLE players ADD COLUMN sell_on_beneficiary_club_id INTEGER;
ALTER TABLE players ADD COLUMN sell_on_percentage INTEGER NOT NULL DEFAULT 0;

CREATE TABLE loan_agreements (
    owner_kind        TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id          INTEGER NOT NULL,
    player_id         INTEGER NOT NULL,
    parent_club_id    INTEGER NOT NULL,
    borrowing_club_id INTEGER NOT NULL,
    wage_share_pct    INTEGER NOT NULL CHECK (wage_share_pct BETWEEN 1 AND 100),
    optional_buy_fee  INTEGER,
    end_date          TEXT NOT NULL,
    can_recall        INTEGER NOT NULL DEFAULT 0 CHECK (can_recall IN (0, 1)),
    PRIMARY KEY (owner_kind, owner_id, player_id)
) STRICT;

CREATE INDEX loan_agreements_owner_idx
    ON loan_agreements (owner_kind, owner_id);

CREATE TABLE pending_transfers (
    owner_kind        TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id          INTEGER NOT NULL,
    player_id         INTEGER NOT NULL,
    from_club_id      INTEGER NOT NULL,
    to_club_id        INTEGER NOT NULL,
    wage              INTEGER NOT NULL CHECK (wage > 0),
    contract_years    INTEGER NOT NULL CHECK (contract_years BETWEEN 1 AND 5),
    squad_role        TEXT NOT NULL,
    release_clause    INTEGER,
    effective_date    TEXT NOT NULL,
    PRIMARY KEY (owner_kind, owner_id, player_id)
) STRICT;

CREATE INDEX pending_transfers_owner_idx
    ON pending_transfers (owner_kind, owner_id);
