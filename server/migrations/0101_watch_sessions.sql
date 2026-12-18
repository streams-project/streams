-- Durable per-session watch history and authoritative restart tracking.

alter table episode_progress
  add column active_session_id text check (active_session_id is null or char_length(active_session_id) <= 64),
  add column restart_epoch bigint not null default 0 check (restart_epoch >= 0);

create table episode_watch_sessions (
  profile_id       uuid not null references profiles (id) on delete cascade,
  kind             text not null check (kind in ('movie', 'tv')),
  title_id         integer not null check (title_id > 0),
  season           integer not null default 0 check (season >= 0),
  episode          integer not null default 0 check (episode >= 0),
  watch_session_id text not null check (char_length(watch_session_id) between 1 and 64),
  position_s       integer not null default 0 check (position_s >= 0),
  duration_s       integer not null default 0 check (duration_s >= 0),
  completed        boolean not null default false,
  restart_epoch    bigint not null default 0 check (restart_epoch >= 0),
  age_known        boolean not null default true,
  changed_at       timestamptz not null,
  updated_at       timestamptz not null default now(),
  primary key (profile_id, kind, title_id, season, episode, watch_session_id)
);
create index episode_watch_sessions_recent_idx
  on episode_watch_sessions (profile_id, changed_at desc);
