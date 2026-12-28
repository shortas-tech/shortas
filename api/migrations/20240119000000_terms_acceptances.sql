-- Who accepted which version of the Terms, and when. A row is proof: it is
-- never changed, and it outlives the user's row, so nothing references `users`.
CREATE TABLE IF NOT EXISTS terms_acceptances (
    user_id VARCHAR(255) NOT NULL,
    version VARCHAR(10) NOT NULL,
    accepted_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, version)
);
