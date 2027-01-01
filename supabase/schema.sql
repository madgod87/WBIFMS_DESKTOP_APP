-- WBIFMS Bill & Allotment Manager — Supabase Schema & RPC Setup (No Edge Functions Required)
--
-- How to run:
-- 1. Open your Supabase Dashboard -> SQL Editor -> New query
-- 2. Paste this entire file and click "Run"
-- 3. In Authentication -> Sign In / Providers -> Email:
--      - Keep "Enable Email provider" ON
--      - Turn OFF "Confirm email" (recommended; Admin RPCs also auto-confirm)
--
-- Security notes:
-- - Only the Publishable / anon key is used in the app (never service_role!).
-- - All tables have Row Level Security (RLS) enabled.
-- - wbifms_drive_config is locked from direct table access; only active signed-in users
--   can fetch Drive config through SECURITY DEFINER RPC, and only Admins can edit it.
-- - User creation, role changes, password resets, and deletes are strictly Admin-only.

create extension if not exists pgcrypto with schema extensions;

-- 1. Centralized User Directory & RBAC (F1-F10)
create table if not exists public.wbifms_users (
  user_id text primary key check (char_length(user_id) between 3 and 48),
  auth_user_id uuid unique not null references auth.users(id) on delete cascade,
  email text not null,
  display_name text not null default '',
  role text not null check (role in ('admin', 'operator', 'viewer')),
  allowed_modules jsonb not null default '["F1","F2","F3","F4","F5","F6","F7","F8","F9","F10"]'::jsonb,
  active boolean not null default true,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create unique index if not exists wbifms_users_user_id_lower_idx
  on public.wbifms_users (lower(user_id));

create unique index if not exists wbifms_users_email_lower_idx
  on public.wbifms_users (lower(email));

-- 2. Centralized Google Drive OAuth Config (singleton row id = 1)
create table if not exists public.wbifms_drive_config (
  id integer primary key default 1 check (id = 1),
  google_client_id text not null default '',
  google_client_secret text not null default '',
  drive_folder_id text not null default '',
  encrypt_cloud_backup boolean not null default false,
  updated_at timestamptz not null default now(),
  updated_by text not null default ''
);

insert into public.wbifms_drive_config (id)
values (1)
on conflict (id) do nothing;

-- Enable RLS & lock down direct table access
alter table public.wbifms_users enable row level security;
alter table public.wbifms_drive_config enable row level security;

revoke all on public.wbifms_drive_config from anon, authenticated;
revoke all on public.wbifms_users from anon;
revoke insert, update, delete on public.wbifms_users from authenticated;
grant select on public.wbifms_users to authenticated;

-- 3. Helper functions
create or replace function public.wbifms_is_active_user()
returns boolean
language sql
stable
security definer
set search_path = public, auth
as $$
  select exists (
    select 1
    from public.wbifms_users u
    where u.auth_user_id = auth.uid()
      and u.active = true
  );
$$;

create or replace function public.wbifms_is_active_admin()
returns boolean
language sql
stable
security definer
set search_path = public, auth
as $$
  select exists (
    select 1
    from public.wbifms_users u
    where u.auth_user_id = auth.uid()
      and u.role = 'admin'
      and u.active = true
  );
$$;

-- RLS policies for wbifms_users (read own row, or all rows if active admin)
drop policy if exists "wbifms_users_select_own_or_admin" on public.wbifms_users;
create policy "wbifms_users_select_own_or_admin"
  on public.wbifms_users
  for select
  to authenticated
  using (auth_user_id = auth.uid() or public.wbifms_is_active_admin());

-- 4. Anonymous-safe setup & login lookup RPCs
create or replace function public.wbifms_needs_setup()
returns boolean
language sql
stable
security definer
set search_path = public
as $$
  select not exists (select 1 from public.wbifms_users);
$$;

create or replace function public.wbifms_resolve_login_email(p_identifier text)
returns text
language sql
stable
security definer
set search_path = public
as $$
  select u.email
  from public.wbifms_users u
  where lower(u.user_id) = lower(trim(coalesce(p_identifier, '')))
     or lower(u.email) = lower(trim(coalesce(p_identifier, '')))
  limit 1;
$$;

-- 5. First-time Admin bootstrap (only succeeds when wbifms_users has 0 rows)
create or replace function public.wbifms_bootstrap_admin(
  p_user_id text,
  p_display_name text,
  p_email text
)
returns jsonb
language plpgsql
security definer
set search_path = public, auth
as $$
declare
  v_uid uuid := auth.uid();
  v_clean_id text := trim(coalesce(p_user_id, ''));
  v_clean_email text := lower(trim(coalesce(p_email, '')));
  v_clean_name text := trim(coalesce(p_display_name, ''));
  v_row public.wbifms_users%rowtype;
begin
  if v_uid is null then
    raise exception 'Authentication required for initial admin setup.';
  end if;
  if exists (select 1 from public.wbifms_users) then
    raise exception 'Initial admin setup has already been completed.';
  end if;
  if char_length(v_clean_id) < 3 or char_length(v_clean_id) > 48 then
    raise exception 'User ID must be between 3 and 48 characters.';
  end if;
  if v_clean_email = '' then
    select lower(email) into v_clean_email from auth.users where id = v_uid;
  end if;
  if v_clean_name = '' then
    v_clean_name := v_clean_id;
  end if;

  -- Auto-confirm email for the initial admin
  update auth.users
  set email_confirmed_at = coalesce(email_confirmed_at, now())
  where id = v_uid;

  insert into public.wbifms_users (
    user_id, auth_user_id, email, display_name, role, allowed_modules, active
  )
  values (
    v_clean_id,
    v_uid,
    v_clean_email,
    v_clean_name,
    'admin',
    '["F1","F2","F3","F4","F5","F6","F7","F8","F9","F10"]'::jsonb,
    true
  )
  returning * into v_row;

  return to_jsonb(v_row);
end;
$$;

-- 6. Authenticated user profile & runtime Drive config RPCs
create or replace function public.wbifms_get_my_profile()
returns jsonb
language plpgsql
stable
security definer
set search_path = public, auth
as $$
declare
  v_row public.wbifms_users%rowtype;
begin
  select * into v_row
  from public.wbifms_users
  where auth_user_id = auth.uid()
  limit 1;

  if not found then
    raise exception 'No WBIFMS profile is assigned to this account.';
  end if;
  if not v_row.active then
    raise exception 'This account has been disabled by the administrator.';
  end if;

  return to_jsonb(v_row);
end;
$$;

create or replace function public.wbifms_get_drive_config()
returns jsonb
language plpgsql
stable
security definer
set search_path = public, auth
as $$
declare
  v_cfg public.wbifms_drive_config%rowtype;
begin
  if not public.wbifms_is_active_user() then
    raise exception 'Active WBIFMS user account required.';
  end if;

  select * into v_cfg from public.wbifms_drive_config where id = 1;
  return jsonb_build_object(
    'google_client_id', coalesce(v_cfg.google_client_id, ''),
    'google_client_secret', coalesce(v_cfg.google_client_secret, ''),
    'drive_folder_id', coalesce(v_cfg.drive_folder_id, ''),
    'encrypt_cloud_backup', coalesce(v_cfg.encrypt_cloud_backup, false)
  );
end;
$$;

-- 7. Admin-only Drive config update
create or replace function public.wbifms_admin_set_drive_config(
  p_client_id text,
  p_client_secret text default null,
  p_drive_folder_id text default null,
  p_encrypt_cloud_backup boolean default false
)
returns jsonb
language plpgsql
security definer
set search_path = public, auth
as $$
declare
  v_actor text;
  v_cfg public.wbifms_drive_config%rowtype;
begin
  if not public.wbifms_is_active_admin() then
    raise exception 'Only Admin accounts can update Google Drive OAuth configuration.';
  end if;

  select user_id into v_actor from public.wbifms_users where auth_user_id = auth.uid() limit 1;

  insert into public.wbifms_drive_config (id) values (1) on conflict (id) do nothing;

  update public.wbifms_drive_config
  set google_client_id = coalesce(nullif(trim(p_client_id), ''), google_client_id),
      google_client_secret = case
        when p_client_secret is null then google_client_secret
        else trim(p_client_secret)
      end,
      drive_folder_id = case
        when p_drive_folder_id is null then drive_folder_id
        else trim(p_drive_folder_id)
      end,
      encrypt_cloud_backup = coalesce(p_encrypt_cloud_backup, encrypt_cloud_backup),
      updated_at = now(),
      updated_by = coalesce(v_actor, '')
  where id = 1
  returning * into v_cfg;

  return jsonb_build_object(
    'configured', (trim(v_cfg.google_client_id) <> ''),
    'has_client_secret', (trim(v_cfg.google_client_secret) <> ''),
    'drive_folder_id', v_cfg.drive_folder_id,
    'encrypt_cloud_backup', v_cfg.encrypt_cloud_backup
  );
end;
$$;

-- 8. Admin-only User Management RPCs
create or replace function public.wbifms_admin_list_users()
returns jsonb
language plpgsql
stable
security definer
set search_path = public, auth
as $$
begin
  if not public.wbifms_is_active_admin() then
    raise exception 'Only Admin accounts can list users.';
  end if;

  return coalesce((
    select jsonb_agg(to_jsonb(u) order by
      case u.role when 'admin' then 0 when 'operator' then 1 else 2 end,
      lower(u.user_id) asc)
    from public.wbifms_users u
  ), '[]'::jsonb);
end;
$$;

create or replace function public.wbifms_admin_upsert_user(
  p_user_id text,
  p_auth_user_id uuid default null,
  p_display_name text default null,
  p_email text default null,
  p_role text default null,
  p_allowed_modules jsonb default null,
  p_active boolean default true
)
returns jsonb
language plpgsql
security definer
set search_path = public, auth
as $$
declare
  v_clean_id text := trim(coalesce(p_user_id, ''));
  v_clean_email text := lower(trim(coalesce(p_email, '')));
  v_existing public.wbifms_users%rowtype;
  v_result public.wbifms_users%rowtype;
  v_new_role text;
  v_new_active boolean;
  v_admin_count integer;
begin
  if not public.wbifms_is_active_admin() then
    raise exception 'Only Admin accounts can create or modify users.';
  end if;

  select * into v_existing
  from public.wbifms_users
  where lower(user_id) = lower(v_clean_id)
  limit 1;

  if not found then
    if p_auth_user_id is null then
      raise exception 'auth_user_id is required when creating a new user.';
    end if;
    v_new_role := lower(trim(coalesce(p_role, 'viewer')));
    if v_new_role not in ('admin', 'operator', 'viewer') then
      raise exception 'Invalid role: %', v_new_role;
    end if;

    -- Auto-confirm email created by Admin
    update auth.users
    set email_confirmed_at = coalesce(email_confirmed_at, now())
    where id = p_auth_user_id;

    insert into public.wbifms_users (
      user_id, auth_user_id, email, display_name, role, allowed_modules, active
    )
    values (
      v_clean_id,
      p_auth_user_id,
      v_clean_email,
      coalesce(nullif(trim(p_display_name), ''), v_clean_id),
      v_new_role,
      coalesce(p_allowed_modules, case
        when v_new_role = 'viewer' then '["F1","F2","F3","F6","F9"]'::jsonb
        else '["F1","F2","F3","F4","F5","F6","F7","F8","F9","F10"]'::jsonb
      end),
      coalesce(p_active, true)
    )
    returning * into v_result;
    return to_jsonb(v_result);
  end if;

  v_new_role := lower(trim(coalesce(p_role, v_existing.role)));
  if v_new_role not in ('admin', 'operator', 'viewer') then
    raise exception 'Invalid role: %', v_new_role;
  end if;
  v_new_active := coalesce(p_active, v_existing.active);

  if v_existing.role = 'admin' and v_existing.active and (v_new_role <> 'admin' or not v_new_active) then
    select count(*) into v_admin_count from public.wbifms_users where role = 'admin' and active = true;
    if v_admin_count <= 1 then
      raise exception 'Cannot demote or disable the last active Admin account.';
    end if;
  end if;

  if v_clean_email <> '' and lower(v_clean_email) <> lower(v_existing.email) then
    update auth.users
    set email = v_clean_email,
        email_confirmed_at = coalesce(email_confirmed_at, now()),
        updated_at = now()
    where id = v_existing.auth_user_id;
  end if;

  update public.wbifms_users
  set display_name = coalesce(nullif(trim(p_display_name), ''), display_name),
      email = case when v_clean_email <> '' then v_clean_email else email end,
      role = v_new_role,
      allowed_modules = coalesce(p_allowed_modules, allowed_modules),
      active = v_new_active,
      updated_at = now()
  where user_id = v_existing.user_id
  returning * into v_result;

  return to_jsonb(v_result);
end;
$$;

create or replace function public.wbifms_admin_change_password(
  p_user_id text,
  p_new_password text
)
returns void
language plpgsql
security definer
set search_path = public, auth, extensions
as $$
declare
  v_auth_id uuid;
begin
  if not public.wbifms_is_active_admin() then
    raise exception 'Only Admin accounts can reset user passwords.';
  end if;
  if char_length(coalesce(p_new_password, '')) < 6 then
    raise exception 'Password must be at least 6 characters long.';
  end if;

  select auth_user_id into v_auth_id
  from public.wbifms_users
  where lower(user_id) = lower(trim(coalesce(p_user_id, '')))
  limit 1;

  if v_auth_id is null then
    raise exception 'User not found.';
  end if;

  update auth.users
  set encrypted_password = extensions.crypt(p_new_password, extensions.gen_salt('bf')),
      email_confirmed_at = coalesce(email_confirmed_at, now()),
      updated_at = now()
  where id = v_auth_id;
end;
$$;

create or replace function public.wbifms_admin_delete_user(p_user_id text)
returns void
language plpgsql
security definer
set search_path = public, auth
as $$
declare
  v_existing public.wbifms_users%rowtype;
  v_admin_count integer;
begin
  if not public.wbifms_is_active_admin() then
    raise exception 'Only Admin accounts can delete users.';
  end if;

  select * into v_existing
  from public.wbifms_users
  where lower(user_id) = lower(trim(coalesce(p_user_id, '')))
  limit 1;

  if not found then
    raise exception 'User not found.';
  end if;
  if v_existing.auth_user_id = auth.uid() then
    raise exception 'You cannot delete the account you are currently signed in with.';
  end if;
  if v_existing.role = 'admin' and v_existing.active then
    select count(*) into v_admin_count from public.wbifms_users where role = 'admin' and active = true;
    if v_admin_count <= 1 then
      raise exception 'Cannot delete the last active Admin account.';
    end if;
  end if;

  delete from auth.users where id = v_existing.auth_user_id;
end;
$$;

-- Function execute grants
grant execute on function public.wbifms_needs_setup() to anon, authenticated;
grant execute on function public.wbifms_resolve_login_email(text) to anon, authenticated;
grant execute on function public.wbifms_bootstrap_admin(text, text, text) to authenticated;
grant execute on function public.wbifms_get_my_profile() to authenticated;
grant execute on function public.wbifms_get_drive_config() to authenticated;
grant execute on function public.wbifms_admin_set_drive_config(text, text, text, boolean) to authenticated;
grant execute on function public.wbifms_admin_list_users() to authenticated;
grant execute on function public.wbifms_admin_upsert_user(text, uuid, text, text, text, jsonb, boolean) to authenticated;
grant execute on function public.wbifms_admin_change_password(text, text) to authenticated;
grant execute on function public.wbifms_admin_delete_user(text) to authenticated;
