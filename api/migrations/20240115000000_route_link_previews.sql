-- What link-preview crawlers are shown for a route with OpenGraph on.
-- Kept when OpenGraph is turned off, so turning it back on restores them.
ALTER TABLE route_properties
    ADD COLUMN og_title TEXT,
    ADD COLUMN og_description TEXT,
    ADD COLUMN og_image_url TEXT;
