-- Explicit consent to processing health data (GDPR Art. 9). Without it, users
-- can't register or view health samples, sync a phone, or save body
-- measurements. Existing users start without consent and are asked for it;
-- their existing data is kept until they consent or explicitly decline.
--
-- Withdrawing consent schedules removal of the user's health data at
-- health_data_purge_after (48 hours later). Consenting again before then
-- cancels the removal.
ALTER TABLE users ADD COLUMN IF NOT EXISTS health_data_consent BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE users ADD COLUMN IF NOT EXISTS health_data_consent_updated_at TIMESTAMPTZ;
ALTER TABLE users ADD COLUMN IF NOT EXISTS health_data_purge_after TIMESTAMPTZ;
ALTER TABLE users ADD COLUMN IF NOT EXISTS health_data_purged_at TIMESTAMPTZ;

CREATE INDEX IF NOT EXISTS users_health_data_purge_idx
  ON users (health_data_purge_after)
  WHERE health_data_purge_after IS NOT NULL;
