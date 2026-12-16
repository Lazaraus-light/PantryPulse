-- Encryption keys for stored data. Each user, each household and the instance
-- has its own key. The keys are stored wrapped: they can only be opened with
-- DATA_ENCRYPTION_KEY. The backend creates the rows and moves existing data to
-- these keys when it starts (see src/data_keys.rs).
--
-- scope 'index'  : key for the lookup values in the *_blind_index columns
-- scope 'legacy' : a DATA_ENCRYPTION_KEY that encrypted data directly before
--                  this migration; only used to read that older data
CREATE TABLE IF NOT EXISTS data_keys (
  id UUID PRIMARY KEY,
  scope TEXT NOT NULL CHECK (scope IN ('user', 'household', 'instance', 'index', 'legacy')),
  -- Deferred, so a key can be created before its owner in one transaction.
  user_id UUID UNIQUE REFERENCES users(id) ON DELETE CASCADE DEFERRABLE INITIALLY DEFERRED,
  household_id UUID UNIQUE REFERENCES households(id) ON DELETE CASCADE DEFERRABLE INITIALLY DEFERRED,
  -- Which DATA_ENCRYPTION_KEY wrapped this row (a fingerprint, not the key).
  root_id TEXT NOT NULL,
  wrapped_key BYTEA NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  rewrapped_at TIMESTAMPTZ,
  CHECK ((scope = 'user') = (user_id IS NOT NULL)),
  CHECK ((scope = 'household') = (household_id IS NOT NULL))
);

CREATE UNIQUE INDEX IF NOT EXISTS data_keys_single_instance_idx
  ON data_keys (scope) WHERE scope IN ('instance', 'index');
