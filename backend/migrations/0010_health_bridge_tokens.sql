CREATE TABLE IF NOT EXISTS health_bridge_tokens (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  provider_id TEXT NOT NULL,
  token_blind_index TEXT NOT NULL UNIQUE,
  token_ciphertext BYTEA NOT NULL,
  expires_at TIMESTAMPTZ NOT NULL,
  last_used_at TIMESTAMPTZ,
  revoked_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS health_bridge_tokens_user_idx
  ON health_bridge_tokens (user_id, created_at DESC);

CREATE INDEX IF NOT EXISTS health_bridge_tokens_active_idx
  ON health_bridge_tokens (provider_id, expires_at)
  WHERE revoked_at IS NULL;
