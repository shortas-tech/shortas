-- Keys for customers' own programs. A key belongs to the person who created
-- it and to one workspace. Only hashes are stored: the key itself is shown
-- once. Users are not referenced, because `users` is only a directory filled
-- from their tokens.
CREATE TABLE IF NOT EXISTS api_keys (
    -- The public part of the key.
    id VARCHAR(16) PRIMARY KEY,
    workspace_id UUID NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    user_id VARCHAR(255) NOT NULL,
    name VARCHAR(100) NOT NULL,
    can_write BOOLEAN NOT NULL DEFAULT FALSE,
    secret_hash VARCHAR(64) NOT NULL,
    -- The secret before the last rotation, while it still works.
    previous_secret_hash VARCHAR(64),
    previous_expires_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    expires_at TIMESTAMPTZ,
    -- Written at most every few minutes.
    last_used_at TIMESTAMPTZ,
    CHECK ((previous_secret_hash IS NULL) = (previous_expires_at IS NULL))
);

CREATE INDEX IF NOT EXISTS idx_api_keys_workspace_user ON api_keys (workspace_id, user_id);
