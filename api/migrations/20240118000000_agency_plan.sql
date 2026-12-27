-- The Agency plan, and smaller limits for Pro. A plan that already has the key
-- 'agency' was made by an administrator and stays as it is.
WITH agency AS (
    INSERT INTO plans (id, key, name, price_cents, currency, billing_interval)
    VALUES ('00000000-0000-0000-0000-000000000003', 'agency', 'Agency', 4900, 'EUR', 'month')
    ON CONFLICT (key) DO NOTHING
    RETURNING id
)
INSERT INTO plan_entitlements (plan_id, key, value)
SELECT agency.id, v.key, v.value
FROM agency CROSS JOIN (VALUES
    ('conversions', 'true'::jsonb),
    ('mcp', 'true'),
    ('custom_domains', '50'),
    ('workspaces', '50'),
    ('workspace_members', '50'),
    ('routes', '10000'),
    ('monthly_clicks', '1000000')
) AS v (key, value);

-- Only values that still equal the earlier seed change, so an administrator's
-- own values are kept. Users on Pro then get the new limits as after an edit in
-- the admin panel: the API processes one reconcile for each of them.
WITH changed AS (
    UPDATE plan_entitlements e
    SET value = v.new
    FROM plans p, (VALUES
        ('custom_domains', '10'::jsonb, '3'::jsonb),
        ('workspaces', '10', '3'),
        ('workspace_members', '20', '10'),
        ('routes', '5000', '1000'),
        ('monthly_clicks', '500000', '100000')
    ) AS v (key, old, new)
    WHERE p.key = 'pro' AND e.plan_id = p.id AND e.key = v.key AND e.value = v.old
    RETURNING e.plan_id
), touched AS (
    -- An edit form opened before the update is then refused as outdated.
    UPDATE plans SET updated_at = NOW() WHERE id IN (SELECT plan_id FROM changed)
)
INSERT INTO outbox_messages (id, message_type, payload, status, max_retries)
SELECT gen_random_uuid(), 'ReconcileEntitlements', json_build_object('owner_id', u.id)::text, 'Pending', 2147483647
FROM users u
WHERE u.plan_id IN (SELECT plan_id FROM changed);
