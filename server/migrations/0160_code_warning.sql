-- When the holder of this address was last told that wrong codes were typed for it. Kept on the
-- code's own row, which a new code reuses, so one address hears about it once a day at most
-- however many codes a stranger asks for.
alter table auth.login_codes
  add column if not exists warned_at timestamptz;
