-- What Cert Bot last reported about a domain's certificate. Both stay empty
-- until its first report.
ALTER TABLE route_domains
    ADD COLUMN IF NOT EXISTS certificate_expires_at TIMESTAMPTZ,
    -- Set while issuing has failed since the last certificate.
    ADD COLUMN IF NOT EXISTS certificate_failed_at TIMESTAMPTZ;
