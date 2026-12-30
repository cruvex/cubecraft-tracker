CREATE TABLE auth_challenges (
    server_id     text        PRIMARY KEY,
    username      text        NOT NULL,
    -- Second secret, never sent to Mojang, because server_id leaks into access logs.
    verifier_hash bytea       NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    expires_at    timestamptz NOT NULL
);

CREATE TABLE auth_tokens (
    id              uuid        PRIMARY KEY,
    -- Plain SHA-256: the token is 256 random bits, so there is nothing to brute force.
    token_hash      bytea       NOT NULL UNIQUE,
    player_uuid     uuid        NOT NULL,
    kind            text        NOT NULL CHECK (kind IN ('web', 'mod')),
    origin          text        NOT NULL CHECK (origin IN ('mod_direct', 'device_code', 'session_server')),
    client          text,
    created_at      timestamptz NOT NULL DEFAULT now(),
    last_seen_at    timestamptz NOT NULL DEFAULT now(),
    -- Slides forward on use up to hard_expires_at; mod tokens do not slide.
    expires_at      timestamptz NOT NULL,
    hard_expires_at timestamptz NOT NULL,

    CONSTRAINT auth_tokens_expiry_ordered CHECK (expires_at <= hard_expires_at)
);

CREATE INDEX idx_auth_tokens_player_uuid ON auth_tokens (player_uuid);
CREATE INDEX idx_auth_tokens_expires_at  ON auth_tokens (expires_at);
