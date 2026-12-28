-- Every route belongs to a workspace. Until now this column was optional text
-- without a foreign key, and deleting a workspace left its routes behind.

-- Those routes go to their Owner's personal workspace. If an Owner has none,
-- SET NOT NULL below fails and nothing changes: no link is dropped silently.
UPDATE route_properties p
SET workspace_id = (
    SELECT w.id::text
    FROM workspaces w
    JOIN user_workspaces uw ON uw.workspace_id = w.id
    WHERE uw.user_id = p.owner_id AND uw.role = 'Owner' AND w.type = 'System'
    ORDER BY w.created_at
    LIMIT 1)
WHERE NOT EXISTS (SELECT 1 FROM workspaces w WHERE w.id::text = LOWER(p.workspace_id));

-- idx_route_properties_workspace stays and covers the new type.
DROP INDEX IF EXISTS idx_route_properties_workspace_lower;

ALTER TABLE route_properties
    ALTER COLUMN workspace_id TYPE UUID USING workspace_id::uuid,
    ALTER COLUMN workspace_id SET NOT NULL,
    ADD CONSTRAINT route_properties_workspace_id_fkey
        FOREIGN KEY (workspace_id) REFERENCES workspaces(id) ON DELETE RESTRICT;

-- The counters, with the routes that just got a workspace.
UPDATE workspace_stats s
SET route_count = c.total, active_route_count = c.active, blocked_route_count = c.total - c.active, updated_at = NOW()
FROM (
    SELECT p.workspace_id, COUNT(*) AS total, COUNT(*) FILTER (WHERE r.status = 'Active') AS active
    FROM routes r
    JOIN route_properties p ON p.route_id = r.id
    WHERE r.switch = 'main'
    GROUP BY p.workspace_id) c
WHERE s.workspace_id = c.workspace_id AND s.route_count <> c.total;
