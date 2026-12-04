CREATE EXTENSION IF NOT EXISTS pgcrypto;
CREATE TYPE permission AS ENUM ('none', 'busy', 'details', 'edit', 'manage');

CREATE TABLE organization (
  id text PRIMARY KEY,
  name text NOT NULL
);
INSERT INTO organization VALUES ('demo', 'VietCalendar');

CREATE TABLE department (
  id text PRIMARY KEY,
  org_id text NOT NULL REFERENCES organization,
  name text NOT NULL
);
CREATE TABLE app_user (
  id text PRIMARY KEY DEFAULT gen_random_uuid()::text,
  org_id text NOT NULL DEFAULT 'demo' REFERENCES organization,
  department_id text REFERENCES department,
  name text NOT NULL,
  email text UNIQUE NOT NULL CHECK (email = lower(trim(email))),
  password_hash text NOT NULL,
  admin boolean NOT NULL DEFAULT false,
  settings jsonb NOT NULL DEFAULT '{
    "timezone":"Asia/Ho_Chi_Minh","locale":"vi-VN","theme":"system",
    "showSolarTerms":false,"showAuspicious":false,"hiddenCalendarIds":[],
    "workingHours":[
      {"weekday":1,"start":"08:00","end":"17:00"},
      {"weekday":2,"start":"08:00","end":"17:00"},
      {"weekday":3,"start":"08:00","end":"17:00"},
      {"weekday":4,"start":"08:00","end":"17:00"},
      {"weekday":5,"start":"08:00","end":"17:00"}
    ]
  }'
);
CREATE TABLE session (
  token bytea PRIMARY KEY,
  user_id text NOT NULL REFERENCES app_user,
  expires timestamptz NOT NULL DEFAULT now() + interval '14 days'
);
CREATE TABLE calendar (
  id text PRIMARY KEY DEFAULT gen_random_uuid()::text,
  owner_id text NOT NULL REFERENCES app_user,
  name text NOT NULL,
  color text NOT NULL,
  org_default permission NOT NULL,
  is_primary boolean NOT NULL DEFAULT false
);
CREATE UNIQUE INDEX one_primary ON calendar(owner_id) WHERE is_primary;

CREATE TABLE org_group (
  id text PRIMARY KEY,
  org_id text NOT NULL DEFAULT 'demo' REFERENCES organization
);
CREATE TABLE group_member (
  group_id text REFERENCES org_group,
  user_id text REFERENCES app_user,
  PRIMARY KEY(group_id, user_id)
);
CREATE TABLE calendar_grant (
  calendar_id text REFERENCES calendar ON DELETE CASCADE,
  principal_type text NOT NULL CHECK (principal_type IN ('user', 'group')),
  principal_id text NOT NULL,
  role permission NOT NULL,
  PRIMARY KEY(calendar_id, principal_type, principal_id)
);
CREATE TABLE event (
  id text PRIMARY KEY DEFAULT gen_random_uuid()::text,
  calendar_id text NOT NULL REFERENCES calendar ON DELETE CASCADE,
  organizer_id text NOT NULL REFERENCES app_user,
  uid uuid UNIQUE NOT NULL DEFAULT gen_random_uuid(),
  body jsonb NOT NULL,
  stop_key text
);
CREATE INDEX event_by_calendar ON event(calendar_id);
CREATE TABLE event_exception (
  event_id text REFERENCES event ON DELETE CASCADE,
  instance_key text NOT NULL,
  replacement jsonb,
  PRIMARY KEY(event_id, instance_key)
);
CREATE TABLE day_adjustment (
  id text PRIMARY KEY DEFAULT gen_random_uuid()::text,
  date text UNIQUE NOT NULL,
  kind text NOT NULL CHECK (kind IN ('dayOff', 'workingDay')),
  label text NOT NULL
);
CREATE TABLE demo_seed (version integer PRIMARY KEY);
