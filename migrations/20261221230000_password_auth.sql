-- Password login, per-name login delay, one-time setup links, and server-side sessions.
ALTER TABLE members
    ADD COLUMN password_hash TEXT,
    ADD COLUMN failed_logins INTEGER NOT NULL DEFAULT 0 CHECK (failed_logins >= 0),
    ADD COLUMN locked_until TIMESTAMPTZ,
    ADD COLUMN setup_token_hash TEXT,
    ADD COLUMN setup_expires_at TIMESTAMPTZ;

CREATE UNIQUE INDEX IF NOT EXISTS idx_members_setup_token_hash
    ON members (setup_token_hash)
    WHERE setup_token_hash IS NOT NULL;

CREATE TABLE IF NOT EXISTS sessions (
    token_hash TEXT PRIMARY KEY,
    member_id UUID NOT NULL REFERENCES members (id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_sessions_member_id ON sessions (member_id);
CREATE INDEX IF NOT EXISTS idx_sessions_expires_at ON sessions (expires_at);
