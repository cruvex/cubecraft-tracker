-- Player profiles as seen in game by the cubecraft-plus mod. One row per stretch in which a
-- player's name, ranks, legacy flag and global level stayed the same; a repeat sighting only moves
-- last_seen, so the rows read as a history of profile changes.

CREATE TABLE player_observations (
    player       uuid        NOT NULL,
    name         text        NOT NULL,
    -- Sorted and deduplicated, so the same set of ranks always compares equal.
    ranks        text[]      NOT NULL,
    -- A permanent (non-subscription) Iron, Diamond or Obsidian rank.
    legacy       boolean     NOT NULL,
    global_level integer     NOT NULL,
    first_seen   timestamptz NOT NULL,
    last_seen    timestamptz NOT NULL,
    -- The signed-in mod user whose upload created the row, so bad data can be traced.
    reported_by  uuid        NOT NULL,
    PRIMARY KEY (player, first_seen),
    CONSTRAINT ck_player_observations_seen CHECK (last_seen >= first_seen)
);

-- Backs the case-insensitive name lookup for players not on any leaderboard.
CREATE INDEX idx_player_observations_lower_name
    ON player_observations (LOWER(name));
