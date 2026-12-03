-- Review Hub links were only kept in the JSON snapshot. The normalized loader
-- reconstructed the store without them, so every restart with PostgreSQL
-- enabled silently dropped review links, comments and decisions.
CREATE TABLE IF NOT EXISTS review_links (
    id          TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL,
    content_id  TEXT NOT NULL,
    token_hash  TEXT NOT NULL,
    created_at  TEXT NOT NULL,
    expires_at  TEXT NOT NULL,
    payload     JSONB NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_review_links_workspace
    ON review_links (workspace_id, content_id);

CREATE UNIQUE INDEX IF NOT EXISTS idx_review_links_token_hash
    ON review_links (lower(token_hash));
