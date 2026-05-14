CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TABLE IF NOT EXISTS users (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  email TEXT NOT NULL,
  display_name TEXT NOT NULL,
  password_hash TEXT NOT NULL,
  role TEXT NOT NULL DEFAULT 'member',
  is_active BOOLEAN NOT NULL DEFAULT TRUE,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX IF NOT EXISTS users_email_lower_idx ON users (lower(email));
CREATE INDEX IF NOT EXISTS users_active_idx ON users (is_active);

CREATE TABLE IF NOT EXISTS households (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  name TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS foods (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  owner_user_id UUID REFERENCES users(id) ON DELETE SET NULL,
  household_id UUID REFERENCES households(id) ON DELETE SET NULL,
  barcode TEXT,
  name TEXT NOT NULL,
  brand TEXT,
  serving_size_amount DOUBLE PRECISION NOT NULL DEFAULT 1,
  serving_size_unit TEXT NOT NULL DEFAULT 'serving',
  calories_per_serving DOUBLE PRECISION NOT NULL DEFAULT 0,
  protein_g DOUBLE PRECISION NOT NULL DEFAULT 0,
  carbs_g DOUBLE PRECISION NOT NULL DEFAULT 0,
  fat_g DOUBLE PRECISION NOT NULL DEFAULT 0,
  fiber_g DOUBLE PRECISION NOT NULL DEFAULT 0,
  sugar_g DOUBLE PRECISION NOT NULL DEFAULT 0,
  sodium_mg DOUBLE PRECISION NOT NULL DEFAULT 0,
  source TEXT NOT NULL DEFAULT 'user',
  visibility TEXT NOT NULL DEFAULT 'local',
  created_by UUID REFERENCES users(id) ON DELETE SET NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS foods_owner_idx ON foods (owner_user_id);
CREATE INDEX IF NOT EXISTS foods_barcode_idx ON foods (barcode);
CREATE INDEX IF NOT EXISTS foods_name_idx ON foods (name);

CREATE TABLE IF NOT EXISTS meal_logs (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  food_id UUID REFERENCES foods(id) ON DELETE SET NULL,
  meal_type TEXT NOT NULL DEFAULT 'meal',
  logged_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  serving_multiplier DOUBLE PRECISION NOT NULL DEFAULT 1,
  food_name_snapshot TEXT NOT NULL,
  calories DOUBLE PRECISION NOT NULL DEFAULT 0,
  protein_g DOUBLE PRECISION NOT NULL DEFAULT 0,
  carbs_g DOUBLE PRECISION NOT NULL DEFAULT 0,
  fat_g DOUBLE PRECISION NOT NULL DEFAULT 0,
  fiber_g DOUBLE PRECISION NOT NULL DEFAULT 0,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS meal_logs_user_logged_at_idx ON meal_logs (user_id, logged_at DESC);

CREATE TABLE IF NOT EXISTS goals (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  target_calories DOUBLE PRECISION NOT NULL DEFAULT 2200,
  protein_g DOUBLE PRECISION NOT NULL DEFAULT 150,
  carbs_g DOUBLE PRECISION NOT NULL DEFAULT 220,
  fat_g DOUBLE PRECISION NOT NULL DEFAULT 70,
  fiber_g DOUBLE PRECISION NOT NULL DEFAULT 30,
  step_goal INTEGER NOT NULL DEFAULT 8000,
  goal_type TEXT NOT NULL DEFAULT 'maintenance',
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  UNIQUE (user_id)
);

CREATE TABLE IF NOT EXISTS admin_settings (
  key TEXT PRIMARY KEY,
  value JSONB NOT NULL,
  updated_by UUID REFERENCES users(id) ON DELETE SET NULL,
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS audit_logs (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  actor_user_id UUID REFERENCES users(id) ON DELETE SET NULL,
  action TEXT NOT NULL,
  metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS audit_logs_created_at_idx ON audit_logs (created_at DESC);
