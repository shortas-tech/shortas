-- Admin panel: administrator blocks on routes and users, the reason behind a
-- route's own block, and the audit log of administrator changes.

-- Why a route's own status is Blocked (the threat type of a safety check).
-- Older blocked routes have none.
ALTER TABLE routes
    ADD COLUMN status_reason VARCHAR(100);

-- A block set by an administrator, kept apart from the route's own status the
-- way plan suspension is. Only `main` rows carry meaning.
ALTER TABLE routes
    ADD COLUMN admin_blocked_at TIMESTAMPTZ,
    ADD COLUMN admin_block_reason TEXT,
    ADD COLUMN admin_blocked_by VARCHAR(255);
CREATE INDEX idx_routes_admin_blocked ON routes (admin_blocked_at) WHERE admin_blocked_at IS NOT NULL;

-- A blocked user: their API access is suspended and the routes of the
-- workspaces they own are served as blocked.
ALTER TABLE users
    ADD COLUMN blocked_at TIMESTAMPTZ,
    ADD COLUMN blocked_reason TEXT,
    ADD COLUMN blocked_by VARCHAR(255),
    -- Whether the user's last token carried the realm role `admin`.
    ADD COLUMN is_admin BOOLEAN NOT NULL DEFAULT FALSE;
CREATE INDEX idx_users_blocked ON users (blocked_at) WHERE blocked_at IS NOT NULL;

CREATE TABLE IF NOT EXISTS admin_audit_log (
    id UUID PRIMARY KEY,
    at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    actor_id VARCHAR(255) NOT NULL,
    actor_email VARCHAR(255),
    action VARCHAR(50) NOT NULL,
    target_type VARCHAR(20) NOT NULL,
    target_id VARCHAR(255) NOT NULL,
    before JSONB,
    after JSONB,
    reason TEXT
);
CREATE INDEX idx_admin_audit_target ON admin_audit_log (target_type, target_id, at DESC);
CREATE INDEX idx_admin_audit_actor ON admin_audit_log (actor_id, at DESC);
CREATE INDEX idx_admin_audit_at ON admin_audit_log (at DESC, id DESC);
