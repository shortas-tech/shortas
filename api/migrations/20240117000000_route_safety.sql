-- What safety checks found on a route, and what an administrator decided
-- about it. A row exists once a check has found something. Kept apart from
-- `routes`, which owners' edits write.
CREATE TABLE IF NOT EXISTS route_safety (
    route_id UUID PRIMARY KEY REFERENCES routes(id) ON DELETE CASCADE,
    -- [{"url", "threat"}] of the last check that found something. Empty for a
    -- block from before findings were kept.
    findings JSONB NOT NULL DEFAULT '[]',
    flagged_since TIMESTAMPTZ,
    last_checked_at TIMESTAMPTZ,
    -- Set while the last check found nothing.
    cleared_at TIMESTAMPTZ,
    -- Set while the block waits for an administrator's decision.
    waiting_since TIMESTAMPTZ,
    decision VARCHAR(20) CHECK (decision IN ('kept', 'allowed')),
    -- The findings the decision covers.
    decided_findings JSONB NOT NULL DEFAULT '[]',
    decided_by VARCHAR(255),
    decided_at TIMESTAMPTZ,
    decision_reason TEXT
);
CREATE INDEX idx_route_safety_waiting ON route_safety (waiting_since, route_id) WHERE waiting_since IS NOT NULL;

-- Existing safety blocks wait for a decision.
INSERT INTO route_safety (route_id, waiting_since)
SELECT id, updated_at FROM routes WHERE switch = 'main' AND status = 'Blocked';
