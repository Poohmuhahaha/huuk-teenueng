-- Account identity split: display names may repeat, usernames are unique.
--
-- Existing rows keep NULL usernames until the app backfills them on boot and
-- the next snapshot projection writes the handle. The partial unique index
-- enforces the same rule as the application (case-insensitive, non-empty).

ALTER TABLE users ADD COLUMN IF NOT EXISTS username TEXT;

CREATE UNIQUE INDEX IF NOT EXISTS idx_users_username_ci
    ON users (lower(username))
    WHERE username IS NOT NULL AND username <> '';
