CREATE TABLE IF NOT EXISTS pantry_items (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  household_id UUID REFERENCES households(id) ON DELETE CASCADE,
  food_id UUID REFERENCES foods(id) ON DELETE SET NULL,
  visibility TEXT NOT NULL DEFAULT 'private',
  status TEXT NOT NULL DEFAULT 'active',
  expires_on DATE,
  item_ciphertext BYTEA NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS pantry_items_user_updated_idx
  ON pantry_items (user_id, updated_at DESC);

CREATE INDEX IF NOT EXISTS pantry_items_household_updated_idx
  ON pantry_items (household_id, updated_at DESC)
  WHERE household_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS pantry_items_expires_on_idx
  ON pantry_items (expires_on)
  WHERE expires_on IS NOT NULL;

CREATE INDEX IF NOT EXISTS shopping_list_items_pantry_item_idx
  ON shopping_list_items (pantry_item_id)
  WHERE pantry_item_id IS NOT NULL;
