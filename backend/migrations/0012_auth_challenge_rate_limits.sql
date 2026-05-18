CREATE TABLE IF NOT EXISTS auth_altcha_challenges (
  challenge_blind_index TEXT PRIMARY KEY,
  expires_at TIMESTAMPTZ NOT NULL,
  used_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS auth_altcha_challenges_expires_at_idx
  ON auth_altcha_challenges (expires_at);

CREATE INDEX IF NOT EXISTS auth_altcha_challenges_unused_idx
  ON auth_altcha_challenges (expires_at)
  WHERE used_at IS NULL;

CREATE TABLE IF NOT EXISTS auth_rate_limits (
  bucket_key TEXT PRIMARY KEY,
  attempts INTEGER NOT NULL DEFAULT 0,
  window_started_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS auth_rate_limits_updated_at_idx
  ON auth_rate_limits (updated_at);
