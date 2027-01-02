-- Every name a player was seen with, and when: from the leaderboards (the uuidv7 id holds the time)
-- and from the mod. The newest row is the player's current name.
CREATE VIEW player_names AS
SELECT player_uuid AS player, player_ign AS name, uuid_extract_timestamp(id) AS seen_at
FROM ign_history
UNION ALL
SELECT player, name, last_seen
FROM player_observations;

-- For the case-insensitive name lookup.
CREATE INDEX idx_ign_history_lower_player_ign
    ON ign_history (LOWER(player_ign));
