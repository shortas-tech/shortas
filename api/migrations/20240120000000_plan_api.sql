-- API access with keys: Pro and Agency, by the plan of the workspace's Owner.
-- Plans without a value resolve the flag to off, so a plan that an
-- administrator made stays without it. Nothing is suspended or restored by
-- this, so no user has to be checked again.
INSERT INTO plan_entitlements (plan_id, key, value)
SELECT p.id, 'api', v.value
FROM plans p
JOIN (VALUES
    ('00000000-0000-0000-0000-000000000001'::uuid, 'false'::jsonb),
    ('00000000-0000-0000-0000-000000000002', 'true'),
    ('00000000-0000-0000-0000-000000000003', 'true')
) AS v (id, value) ON v.id = p.id
ON CONFLICT DO NOTHING;
