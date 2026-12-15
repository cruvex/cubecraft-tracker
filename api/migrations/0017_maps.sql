-- Every game's maps, synced from maps.json.

CREATE TABLE maps (
    game_id               integer NOT NULL REFERENCES games (id),
    slug                  text    NOT NULL,
    name                  text    NOT NULL,
    -- In the public rotation; every map can still come up in a private game.
    active                boolean NOT NULL,
    team_size             integer NOT NULL CHECK (team_size > 0),
    -- Party members further apart than this many blocks are on different teams.
    max_teammate_distance integer NOT NULL CHECK (max_teammate_distance > 0),
    PRIMARY KEY (game_id, slug)
);
