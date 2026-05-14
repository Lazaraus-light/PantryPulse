DO $$
BEGIN
  IF EXISTS (SELECT 1 FROM users)
    OR EXISTS (SELECT 1 FROM households)
    OR EXISTS (SELECT 1 FROM foods)
    OR EXISTS (SELECT 1 FROM meal_logs)
    OR EXISTS (SELECT 1 FROM goals)
  THEN
    RAISE EXCEPTION 'Encryption migration cannot automatically encrypt existing plaintext rows. Export or clear dev data, then rerun migrations, or write a manual re-encryption migration using DATA_ENCRYPTION_KEY.';
  END IF;
END $$;

DROP INDEX IF EXISTS users_email_lower_idx;
ALTER TABLE users
  DROP COLUMN email,
  DROP COLUMN display_name,
  ADD COLUMN email_blind_index TEXT,
  ADD COLUMN profile_ciphertext BYTEA;
ALTER TABLE users
  ALTER COLUMN email_blind_index SET NOT NULL,
  ALTER COLUMN profile_ciphertext SET NOT NULL;
CREATE UNIQUE INDEX IF NOT EXISTS users_email_blind_index_idx ON users (email_blind_index);

ALTER TABLE households
  DROP COLUMN name,
  ADD COLUMN name_ciphertext BYTEA;
ALTER TABLE households
  ALTER COLUMN name_ciphertext SET NOT NULL;

DROP INDEX IF EXISTS foods_barcode_idx;
DROP INDEX IF EXISTS foods_name_idx;
ALTER TABLE foods
  DROP COLUMN barcode,
  DROP COLUMN name,
  DROP COLUMN brand,
  DROP COLUMN serving_size_amount,
  DROP COLUMN serving_size_unit,
  DROP COLUMN calories_per_serving,
  DROP COLUMN protein_g,
  DROP COLUMN carbs_g,
  DROP COLUMN fat_g,
  DROP COLUMN fiber_g,
  DROP COLUMN sugar_g,
  DROP COLUMN sodium_mg,
  ADD COLUMN barcode_blind_index TEXT,
  ADD COLUMN food_ciphertext BYTEA;
ALTER TABLE foods
  ALTER COLUMN food_ciphertext SET NOT NULL;
CREATE INDEX IF NOT EXISTS foods_barcode_blind_index_idx ON foods (barcode_blind_index);

DROP INDEX IF EXISTS meal_logs_user_logged_at_idx;
ALTER TABLE meal_logs
  DROP COLUMN meal_type,
  DROP COLUMN logged_at,
  DROP COLUMN serving_multiplier,
  DROP COLUMN food_name_snapshot,
  DROP COLUMN calories,
  DROP COLUMN protein_g,
  DROP COLUMN carbs_g,
  DROP COLUMN fat_g,
  DROP COLUMN fiber_g,
  ADD COLUMN logged_date DATE,
  ADD COLUMN entry_ciphertext BYTEA;
ALTER TABLE meal_logs
  ALTER COLUMN logged_date SET NOT NULL,
  ALTER COLUMN entry_ciphertext SET NOT NULL;
CREATE INDEX IF NOT EXISTS meal_logs_user_logged_date_idx ON meal_logs (user_id, logged_date DESC);

ALTER TABLE goals
  DROP COLUMN target_calories,
  DROP COLUMN protein_g,
  DROP COLUMN carbs_g,
  DROP COLUMN fat_g,
  DROP COLUMN fiber_g,
  DROP COLUMN step_goal,
  DROP COLUMN goal_type,
  ADD COLUMN goal_ciphertext BYTEA;
ALTER TABLE goals
  ALTER COLUMN goal_ciphertext SET NOT NULL;
