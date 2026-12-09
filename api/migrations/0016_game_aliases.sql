-- Other names players use for a game, such as "bw".

ALTER TABLE games ADD COLUMN aliases text[] NOT NULL DEFAULT '{}';
