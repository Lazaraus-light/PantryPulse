CREATE TABLE IF NOT EXISTS health_connections (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  provider_id TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'disconnected',
  last_synced_at TIMESTAMPTZ,
  config_ciphertext BYTEA NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (user_id, provider_id)
);

CREATE INDEX IF NOT EXISTS health_connections_user_idx ON health_connections (user_id);

CREATE TABLE IF NOT EXISTS health_samples (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  provider_id TEXT NOT NULL,
  recorded_date DATE NOT NULL,
  source_sample_id_blind_index TEXT,
  sample_ciphertext BYTEA NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS health_samples_user_date_idx ON health_samples (user_id, recorded_date DESC);
CREATE INDEX IF NOT EXISTS health_samples_provider_idx ON health_samples (provider_id);
CREATE UNIQUE INDEX IF NOT EXISTS health_samples_source_unique_idx
  ON health_samples (user_id, provider_id, source_sample_id_blind_index)
  WHERE source_sample_id_blind_index IS NOT NULL;
