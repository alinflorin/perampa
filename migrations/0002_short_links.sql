-- Short, opaque codes for the temporary links (owner PDF download, stamp/logo upload, customer share).
-- Not business data: expired rows are purged by hand-written cleanup in the application (hard delete is fine here).
CREATE TABLE short_links (
    code       text PRIMARY KEY,
    kind       text NOT NULL CHECK (kind IN ('pdf', 'share', 'stamp', 'logo')),
    ref_id     uuid NOT NULL,
    expires_at timestamptz NOT NULL,
    created_by text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX short_links_expires_idx ON short_links (expires_at);
