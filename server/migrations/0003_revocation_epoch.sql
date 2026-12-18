-- Monotonic account permission epoch for stateless ht1 hybrid token invalidation.
-- Default 0 for existing and new accounts; bumped atomically on password/email/profile/global sign-out changes.

alter table auth.users
  add column if not exists permission_epoch bigint not null default 0 check (permission_epoch >= 0);
