-- mode is null for a game that is not a match; flags are the Cubepanion flags the mod uses, by name.

ALTER TABLE games
    ADD COLUMN mode  text   CHECK (mode IN ('solo', 'team')),
    ADD COLUMN flags text[] NOT NULL DEFAULT '{}';
