-- KAIROS v1.0+ Unified Account, ELO Leaderboard & Cloud Modpack Schema (Supabase Auth + Postgres)
-- Safe to run multiple times (idempotent).

create extension if not exists pgcrypto;

-- 1. Public player profiles linked 1:1 with Supabase Auth (`auth.users`)
create table if not exists public.profiles (
  id uuid primary key references auth.users (id) on delete cascade,
  username text not null unique,
  display_name text not null,
  avatar_badge text not null default 'INITIATE',
  preferred_lang text not null default 'en' check (preferred_lang in ('en', 'pt-BR', 'es')),
  favorite_fighter text not null default 'kuro',
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

-- 2. Competitive stats + ELO / Glicko rating
create table if not exists public.player_stats (
  user_id uuid primary key references public.profiles (id) on delete cascade,
  wins integer not null default 0 check (wins >= 0),
  losses integer not null default 0 check (losses >= 0),
  disconnects integer not null default 0 check (disconnects >= 0),
  tournaments_won integer not null default 0 check (tournaments_won >= 0),
  elo_rating integer not null default 1000,
  glicko_rd numeric(6,2) not null default 350.00,
  updated_at timestamptz not null default now()
);

alter table public.player_stats alter column elo_rating set default 1000;

-- 3. Deterministic match history + optional .krep replay reference
create table if not exists public.match_history (
  id uuid primary key default gen_random_uuid(),
  p1_user_id uuid references public.profiles (id) on delete set null,
  p2_user_id uuid references public.profiles (id) on delete set null,
  p1_name text not null,
  p2_name text not null,
  p1_fighter text not null,
  p2_fighter text not null,
  arena_id text not null default 'octagon_dojo',
  winner_side smallint check (winner_side in (0, 1)),
  p1_rounds smallint not null default 0,
  p2_rounds smallint not null default 0,
  elo_delta_p1 integer not null default 0,
  replay_hash text,
  replay_file text,
  is_wo boolean not null default false,
  played_at timestamptz not null default now()
);

create index if not exists idx_match_history_played_at
  on public.match_history (played_at desc);

-- 4. Cloud-synced Modpack profiles (mirrors `mods/profiles/*.toml`)
create table if not exists public.cloud_modpacks (
  id uuid primary key default gen_random_uuid(),
  user_id uuid not null references public.profiles (id) on delete cascade,
  profile_name text not null,
  logic_blake3 text not null,
  mods_json jsonb not null default '[]'::jsonb,
  is_public boolean not null default false,
  updated_at timestamptz not null default now(),
  unique (user_id, profile_name)
);

-- 5. Automatically provision profile + initial ELO row on user signup (Email or Google OAuth)
create or replace function public.handle_new_user()
returns trigger
language plpgsql
security definer
set search_path = public
as $$
declare
  base_name text;
  username_seed text;
  sanitized_seed text;
  final_username text;
  fighter_choice text;
begin
  base_name := coalesce(
    nullif(trim(new.raw_user_meta_data ->> 'display_name'), ''),
    nullif(trim(new.raw_user_meta_data ->> 'full_name'), ''),
    nullif(trim(new.raw_user_meta_data ->> 'name'), ''),
    nullif(trim(new.raw_user_meta_data ->> 'preferred_username'), ''),
    nullif(split_part(coalesce(new.email, 'player'), '@', 1), ''),
    'Challenger'
  );

  username_seed := coalesce(
    nullif(trim(new.raw_user_meta_data ->> 'username'), ''),
    nullif(trim(new.raw_user_meta_data ->> 'preferred_username'), ''),
    base_name
  );
  sanitized_seed := left(
    regexp_replace(lower(username_seed), '[^a-z0-9_-]', '_', 'g'),
    16
  );
  if char_length(sanitized_seed) < 2 then
    sanitized_seed := 'fighter';
  end if;
  final_username := sanitized_seed || '_' || substr(replace(new.id::text, '-', ''), 1, 6);

  fighter_choice := case
    when lower(coalesce(new.raw_user_meta_data ->> 'favorite_fighter', '')) in ('kuro', 'kaze', 'tetsuo', 'vex')
      then lower(new.raw_user_meta_data ->> 'favorite_fighter')
    else 'kuro'
  end;

  insert into public.profiles (id, username, display_name, favorite_fighter, preferred_lang)
  values (
    new.id,
    final_username,
    left(base_name, 24),
    fighter_choice,
    case
      when (new.raw_user_meta_data ->> 'preferred_lang') in ('en', 'pt-BR', 'es')
        then new.raw_user_meta_data ->> 'preferred_lang'
      else 'en'
    end
  )
  on conflict do nothing;

  insert into public.player_stats (user_id, elo_rating, wins, losses)
  values (new.id, 1000, 0, 0)
  on conflict (user_id) do nothing;

  return new;
end;
$$;

drop trigger if exists on_auth_user_created on auth.users;
create trigger on_auth_user_created
  after insert on auth.users
  for each row execute function public.handle_new_user();

-- Idempotent backfill for accounts created before trigger or during schema re-apply
insert into public.profiles (id, username, display_name, favorite_fighter, preferred_lang)
select
  u.id,
  left(
    case
      when char_length(regexp_replace(lower(coalesce(
        nullif(trim(u.raw_user_meta_data ->> 'username'), ''),
        nullif(trim(u.raw_user_meta_data ->> 'preferred_username'), ''),
        nullif(split_part(coalesce(u.email, 'fighter'), '@', 1), ''),
        'fighter'
      )), '[^a-z0-9_-]', '_', 'g')) < 2 then 'fighter'
      else regexp_replace(lower(coalesce(
        nullif(trim(u.raw_user_meta_data ->> 'username'), ''),
        nullif(trim(u.raw_user_meta_data ->> 'preferred_username'), ''),
        nullif(split_part(coalesce(u.email, 'fighter'), '@', 1), ''),
        'fighter'
      )), '[^a-z0-9_-]', '_', 'g')
    end,
    16
  ) || '_' || substr(replace(u.id::text, '-', ''), 1, 6),
  left(coalesce(
    nullif(trim(u.raw_user_meta_data ->> 'display_name'), ''),
    nullif(trim(u.raw_user_meta_data ->> 'full_name'), ''),
    nullif(trim(u.raw_user_meta_data ->> 'name'), ''),
    nullif(trim(u.raw_user_meta_data ->> 'preferred_username'), ''),
    nullif(split_part(coalesce(u.email, 'player'), '@', 1), ''),
    'Challenger'
  ), 24),
  case
    when lower(coalesce(u.raw_user_meta_data ->> 'favorite_fighter', '')) in ('kuro', 'kaze', 'tetsuo', 'vex')
      then lower(u.raw_user_meta_data ->> 'favorite_fighter')
    else 'kuro'
  end,
  case
    when (u.raw_user_meta_data ->> 'preferred_lang') in ('en', 'pt-BR', 'es')
      then u.raw_user_meta_data ->> 'preferred_lang'
    else 'en'
  end
from auth.users u
on conflict do nothing;

insert into public.player_stats (user_id, elo_rating, wins, losses)
select p.id, 1000, 0, 0
from public.profiles p
on conflict (user_id) do nothing;

-- 6. Row-Level Security (RLS)
alter table public.profiles enable row level security;
alter table public.player_stats enable row level security;
alter table public.match_history enable row level security;
alter table public.cloud_modpacks enable row level security;

drop policy if exists "Public profiles readable" on public.profiles;
create policy "Public profiles readable"
  on public.profiles for select
  to anon, authenticated
  using (true);

drop policy if exists "Users insert own profile" on public.profiles;
create policy "Users insert own profile"
  on public.profiles for insert
  to authenticated
  with check (auth.uid() = id);

drop policy if exists "Users update own profile" on public.profiles;
create policy "Users update own profile"
  on public.profiles for update
  to authenticated
  using (auth.uid() = id)
  with check (auth.uid() = id);

drop policy if exists "Public player stats readable" on public.player_stats;
create policy "Public player stats readable"
  on public.player_stats for select
  to anon, authenticated
  using (true);

drop policy if exists "Users insert own stats" on public.player_stats;
create policy "Users insert own stats"
  on public.player_stats for insert
  to authenticated
  with check (auth.uid() = user_id);

drop policy if exists "Users update own stats" on public.player_stats;
create policy "Users update own stats"
  on public.player_stats for update
  to authenticated
  using (auth.uid() = user_id)
  with check (auth.uid() = user_id);

drop policy if exists "Public match history readable" on public.match_history;
create policy "Public match history readable"
  on public.match_history for select
  to anon, authenticated
  using (true);

drop policy if exists "Authenticated participants can record match history" on public.match_history;
create policy "Authenticated participants can record match history"
  on public.match_history for insert
  to authenticated
  with check (auth.uid() is not null and (auth.uid() = p1_user_id or auth.uid() = p2_user_id));

drop policy if exists "Public or own cloud modpacks readable" on public.cloud_modpacks;
create policy "Public or own cloud modpacks readable"
  on public.cloud_modpacks for select
  to anon, authenticated
  using (is_public or auth.uid() = user_id);

drop policy if exists "Users manage own cloud modpacks" on public.cloud_modpacks;
create policy "Users manage own cloud modpacks"
  on public.cloud_modpacks for all
  to authenticated
  using (auth.uid() = user_id)
  with check (auth.uid() = user_id);

-- 7. Dedicated Signaling Server ELO Leaderboard & Match History (`kairos-signal`)
create table if not exists public.signal_leaderboard (
  player_key text primary key,
  player_name text not null,
  elo integer not null default 1200,
  wins integer not null default 0 check (wins >= 0),
  losses integer not null default 0 check (losses >= 0),
  wo_losses integer not null default 0 check (wo_losses >= 0),
  updated_at timestamptz not null default now()
);

create table if not exists public.signal_match_history (
  id bigint primary key,
  p1_name text not null,
  p2_name text not null,
  p1_fighter text not null,
  p2_fighter text not null,
  winner_side smallint check (winner_side in (0, 1)),
  p1_rounds smallint not null default 0,
  p2_rounds smallint not null default 0,
  elo_delta_p1 integer not null default 0,
  is_wo boolean not null default false,
  timestamp_unix bigint not null default 0
);

alter table public.signal_leaderboard enable row level security;
alter table public.signal_match_history enable row level security;

drop policy if exists "Public signal leaderboard readable" on public.signal_leaderboard;
create policy "Public signal leaderboard readable"
  on public.signal_leaderboard for select using (true);

drop policy if exists "Public signal history readable" on public.signal_match_history;
create policy "Public signal history readable"
  on public.signal_match_history for select using (true);

-- 8. Community Mod Hub Submissions, Reports & Storage (Zero-Card Supabase Storage)
create table if not exists public.mod_submissions (
  id bigint generated by default as identity primary key,
  mod_id text not null,
  name text not null,
  category text not null,
  version text not null,
  blake3 text not null,
  download_url text not null,
  notes text not null default '',
  status text not null default 'pending',
  created_at timestamptz not null default now()
);

create table if not exists public.mod_reports (
  id bigint generated by default as identity primary key,
  mod_id text not null,
  contact text not null,
  reason text not null,
  status text not null default 'open',
  created_at timestamptz not null default now()
);

alter table public.mod_submissions enable row level security;
alter table public.mod_reports enable row level security;

drop policy if exists "Approved mod submissions readable" on public.mod_submissions;
create policy "Approved mod submissions readable"
  on public.mod_submissions for select
  using (status = 'approved');

drop policy if exists "Anyone can submit mod for review" on public.mod_submissions;
create policy "Anyone can submit mod for review"
  on public.mod_submissions for insert
  to anon, authenticated
  with check (char_length(mod_id) > 0 and char_length(download_url) > 0);

drop policy if exists "Anyone can submit mod report" on public.mod_reports;
create policy "Anyone can submit mod report"
  on public.mod_reports for insert
  to anon, authenticated
  with check (char_length(mod_id) > 0 and char_length(reason) > 0);

insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
values (
  'kairos-mods',
  'kairos-mods',
  true,
  52428800,
  array['application/octet-stream', 'application/zip', 'application/x-zip-compressed']
)
on conflict (id) do update
  set public = excluded.public,
      file_size_limit = excluded.file_size_limit,
      allowed_mime_types = excluded.allowed_mime_types;

drop policy if exists "Public read kairos-mods" on storage.objects;
create policy "Public read kairos-mods"
  on storage.objects for select
  using (bucket_id = 'kairos-mods');

drop policy if exists "Public upload kairos-mods submissions" on storage.objects;
create policy "Public upload kairos-mods submissions"
  on storage.objects for insert
  to anon, authenticated
  with check (bucket_id = 'kairos-mods' and name like 'submissions/%');

-- 9. Community Feedback & Suggestions Wall
create table if not exists public.suggestions (
  id uuid primary key default gen_random_uuid(),
  category text not null check (category in ('gameplay', 'fighter', 'modding', 'ui', 'bug', 'other')),
  title text not null check (char_length(trim(title)) >= 3 and char_length(title) <= 120),
  description text not null check (char_length(trim(description)) >= 5 and char_length(description) <= 2000),
  author_name text not null default '',
  votes integer not null default 1 check (votes >= 1),
  status text not null default 'open' check (status in ('open', 'planned', 'done')),
  created_at timestamptz not null default now()
);

create index if not exists idx_suggestions_votes_created
  on public.suggestions (votes desc, created_at desc);

alter table public.suggestions enable row level security;

drop policy if exists "Public suggestions readable" on public.suggestions;
create policy "Public suggestions readable"
  on public.suggestions for select
  to anon, authenticated
  using (status in ('open', 'planned', 'done'));

drop policy if exists "Anyone can submit suggestion" on public.suggestions;
create policy "Anyone can submit suggestion"
  on public.suggestions for insert
  to anon, authenticated
  with check (char_length(trim(title)) >= 3 and char_length(trim(description)) >= 5);

create or replace function public.vote_suggestion(p_id uuid)
returns integer
language plpgsql
security definer
set search_path = public
as $$
declare
  new_votes integer;
begin
  update public.suggestions
  set votes = votes + 1
  where id = p_id
  returning votes into new_votes;
  return new_votes;
end;
$$;

grant execute on function public.vote_suggestion(uuid) to anon, authenticated;
