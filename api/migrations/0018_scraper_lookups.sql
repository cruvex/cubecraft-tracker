-- Backs the scraper's exact-name lookup; the trigram index only suits ILIKE.
CREATE INDEX idx_ign_history_player_ign_id
    ON ign_history (player_ign, id DESC);

-- Closing a period leaves a dead row that every current-board read still visits until a vacuum.
-- The default threshold is a share of the whole table, so it grows with the history.
ALTER TABLE player_scores SET (
    autovacuum_vacuum_scale_factor = 0,
    autovacuum_vacuum_threshold = 5000
);
