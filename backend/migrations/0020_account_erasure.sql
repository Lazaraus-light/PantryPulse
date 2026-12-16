-- Deleting an account deletes the user's data key and marks the row as erased
-- in one transaction. What is left can't be decrypted. A job that runs every
-- 30 days then deletes the row with everything that belongs to it (see
-- src/erasure.rs). No existing user is marked by this migration.
ALTER TABLE users
  ADD COLUMN IF NOT EXISTS erased_at TIMESTAMPTZ,
  -- Lookup values of the erased email address, to find it in the audit log.
  -- Cleared when the audit log is scrubbed, 48 hours after the deletion.
  ADD COLUMN IF NOT EXISTS erased_email_indexes TEXT[],
  ADD COLUMN IF NOT EXISTS audit_scrubbed_at TIMESTAMPTZ,
  ALTER COLUMN email_blind_index DROP NOT NULL,
  ALTER COLUMN password_hash DROP NOT NULL;

ALTER TABLE users ADD CONSTRAINT users_erased_check CHECK (
  CASE WHEN erased_at IS NULL
    THEN email_blind_index IS NOT NULL AND password_hash IS NOT NULL
    ELSE email_blind_index IS NULL AND password_hash IS NULL AND NOT is_active
  END
);

CREATE INDEX IF NOT EXISTS users_erased_at_idx ON users (erased_at) WHERE erased_at IS NOT NULL;

-- When each scheduled job last ran, so a restart neither resets nor skips it.
CREATE TABLE IF NOT EXISTS maintenance_jobs (
  name TEXT PRIMARY KEY,
  last_run_at TIMESTAMPTZ NOT NULL
);

-- The first run is 30 days after the upgrade.
INSERT INTO maintenance_jobs (name, last_run_at)
VALUES ('purge-erased-users', now())
ON CONFLICT (name) DO NOTHING;
