CREATE TABLE IF NOT EXISTS food_favorites (
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  food_id UUID NOT NULL REFERENCES foods(id) ON DELETE CASCADE,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, food_id)
);

CREATE INDEX IF NOT EXISTS food_favorites_user_created_at_idx
  ON food_favorites (user_id, created_at DESC);
