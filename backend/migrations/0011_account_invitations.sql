CREATE TABLE IF NOT EXISTS account_invitations (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  created_by UUID REFERENCES users(id) ON DELETE SET NULL,
  invited_email_blind_index TEXT,
  invite_ciphertext BYTEA NOT NULL,
  token_blind_index TEXT NOT NULL UNIQUE,
  expires_at TIMESTAMPTZ NOT NULL,
  accepted_by UUID REFERENCES users(id) ON DELETE SET NULL,
  accepted_at TIMESTAMPTZ,
  revoked_at TIMESTAMPTZ,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS account_invitations_created_by_idx
  ON account_invitations (created_by, created_at DESC);

CREATE INDEX IF NOT EXISTS account_invitations_active_token_idx
  ON account_invitations (token_blind_index, expires_at)
  WHERE accepted_at IS NULL AND revoked_at IS NULL;
