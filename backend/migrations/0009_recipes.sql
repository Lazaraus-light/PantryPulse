CREATE TABLE IF NOT EXISTS recipes (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  household_id UUID REFERENCES households(id) ON DELETE CASCADE,
  visibility TEXT NOT NULL DEFAULT 'private',
  status TEXT NOT NULL DEFAULT 'active',
  recipe_ciphertext BYTEA NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS recipes_user_updated_idx
  ON recipes (user_id, updated_at DESC);

CREATE INDEX IF NOT EXISTS recipes_household_updated_idx
  ON recipes (household_id, updated_at DESC)
  WHERE household_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS recipes_status_idx
  ON recipes (status);

CREATE INDEX IF NOT EXISTS shopping_list_items_recipe_idx
  ON shopping_list_items (recipe_id)
  WHERE recipe_id IS NOT NULL;
