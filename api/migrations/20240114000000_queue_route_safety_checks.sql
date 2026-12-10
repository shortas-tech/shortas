-- Safety checks used to be dropped when the route verifier was unavailable, and
-- never covered conditional destinations. Register every route that may have a
-- destination again. This changes no route's status.

DELETE FROM outbox_messages
WHERE message_type = 'CheckRouteSafety' AND status = 'Failed';

-- The API reads the destinations itself when it processes a message, so a route
-- that turns out to have none is harmless here.
INSERT INTO outbox_messages (id, message_type, payload, status, max_retries)
SELECT
    gen_random_uuid(),
    'CheckRouteSafety',
    json_build_object('route_id', id)::text,
    'Pending',
    2147483647
FROM routes
WHERE dest IS NOT NULL OR policy_json LIKE '%"Conditional"%';
