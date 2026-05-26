CREATE TABLE IF NOT EXISTS planned_meals (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  household_id UUID REFERENCES households(id) ON DELETE SET NULL,
  food_id UUID REFERENCES foods(id) ON DELETE CASCADE,
  recipe_id UUID REFERENCES recipes(id) ON DELETE CASCADE,
  planned_date DATE NOT NULL,
  status TEXT NOT NULL DEFAULT 'planned',
  plan_ciphertext BYTEA NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  CONSTRAINT planned_meals_one_source CHECK (
    (food_id IS NOT NULL AND recipe_id IS NULL)
    OR (food_id IS NULL AND recipe_id IS NOT NULL)
  )
);

CREATE INDEX IF NOT EXISTS planned_meals_user_date_idx
  ON planned_meals (user_id, planned_date ASC);

CREATE INDEX IF NOT EXISTS planned_meals_household_date_idx
  ON planned_meals (household_id, planned_date ASC)
  WHERE household_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS planned_meals_status_idx
  ON planned_meals (status);
