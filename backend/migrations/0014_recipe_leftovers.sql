CREATE TABLE IF NOT EXISTS recipe_leftovers (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  household_id UUID REFERENCES households(id) ON DELETE CASCADE,
  recipe_id UUID REFERENCES recipes(id) ON DELETE SET NULL,
  storage_location TEXT NOT NULL DEFAULT 'fridge',
  status TEXT NOT NULL DEFAULT 'active',
  expires_on DATE,
  leftover_ciphertext BYTEA NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS recipe_leftovers_user_status_idx
  ON recipe_leftovers (user_id, status, updated_at DESC);

CREATE INDEX IF NOT EXISTS recipe_leftovers_household_idx
  ON recipe_leftovers (household_id, updated_at DESC)
  WHERE household_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS recipe_leftovers_expires_on_idx
  ON recipe_leftovers (expires_on)
  WHERE expires_on IS NOT NULL;
