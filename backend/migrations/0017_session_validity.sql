-- Sessions (JWTs) issued before this moment are rejected. Set when a password
-- changes, is reset, or is replaced by an admin-issued temporary password, so a
-- stolen session stops working once the account owner secures the account.
-- Compared with the JWT `iat_ms` claim (milliseconds).
ALTER TABLE users ADD COLUMN IF NOT EXISTS sessions_valid_after TIMESTAMPTZ;
