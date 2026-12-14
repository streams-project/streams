-- WebAuthn / Passkeys credentials and single-use challenges.
-- Cascade-deletes cleanly on account deletion with zero invite-only or gatekeeping columns.

create table if not exists auth.webauthn_credentials (
  id              uuid        primary key default gen_random_uuid(),
  user_id         uuid        not null references auth.users (id) on delete cascade,
  credential_id   bytea       not null unique,
  public_key_cose bytea       not null,
  sign_count      bigint      not null default 0 check (sign_count >= 0),
  transports      text[]      not null default '{}',
  aaguid          uuid,
  backup_eligible boolean     not null default false,
  backup_state    boolean     not null default false,
  label           text        not null default '' check (char_length(label) <= 64),
  created_at      timestamptz not null default now(),
  last_used_at    timestamptz
);

create index if not exists webauthn_credentials_user_idx
  on auth.webauthn_credentials (user_id, created_at desc);

create table if not exists auth.webauthn_challenges (
  id          uuid        primary key default gen_random_uuid(),
  user_id     uuid        references auth.users (id) on delete cascade,
  purpose     text        not null check (purpose in ('registration', 'authentication', 'step_up')),
  challenge   bytea       not null unique,
  rp_id       text        not null check (char_length(rp_id) between 1 and 255),
  expires_at  timestamptz not null,
  consumed_at timestamptz,
  created_at  timestamptz not null default now()
);

create index if not exists webauthn_challenges_expires_idx
  on auth.webauthn_challenges (expires_at);
