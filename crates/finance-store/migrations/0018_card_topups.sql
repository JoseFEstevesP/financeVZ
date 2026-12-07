CREATE TABLE IF NOT EXISTS card_top_ups (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    from_account_id INTEGER NOT NULL REFERENCES accounts(id),
    to_card_id      INTEGER NOT NULL REFERENCES cards(id),
    amount_cents    INTEGER NOT NULL CHECK (amount_cents > 0),
    currency        TEXT NOT NULL,
    occurred_at     TEXT NOT NULL,
    note            TEXT
);

CREATE INDEX IF NOT EXISTS idx_card_top_ups_from_account ON card_top_ups(from_account_id);
CREATE INDEX IF NOT EXISTS idx_card_top_ups_to_card ON card_top_ups(to_card_id);
CREATE INDEX IF NOT EXISTS idx_card_top_ups_occurred_at ON card_top_ups(occurred_at);
