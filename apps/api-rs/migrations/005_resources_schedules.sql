CREATE EXTENSION IF NOT EXISTS btree_gist;
CREATE TABLE contact (
 id text PRIMARY KEY DEFAULT gen_random_uuid()::text,
 owner_id text NOT NULL REFERENCES app_user ON DELETE CASCADE,
 name text NOT NULL,
 email text NOT NULL CHECK (email = lower(trim(email))),
 UNIQUE(owner_id,email)
);
CREATE TABLE resource (
 id text PRIMARY KEY DEFAULT gen_random_uuid()::text,
 org_id text NOT NULL DEFAULT 'demo' REFERENCES organization,
 calendar_id text UNIQUE NOT NULL REFERENCES calendar,
 name text NOT NULL,
 kind text NOT NULL CHECK (kind IN ('room','device')),
 capacity integer NOT NULL CHECK (capacity >= 0),
 floor text NOT NULL,
 equipment text[] NOT NULL DEFAULT '{}'
);
CREATE TABLE reservation (
 resource_id text NOT NULL REFERENCES resource ON DELETE CASCADE,
 event_id text NOT NULL REFERENCES event ON DELETE CASCADE,
 during tstzrange NOT NULL,
 EXCLUDE USING gist (resource_id WITH =, during WITH &&)
);
CREATE INDEX reservation_by_event ON reservation(event_id);
CREATE TABLE schedule (
 id text PRIMARY KEY DEFAULT gen_random_uuid()::text,
 owner_id text NOT NULL REFERENCES app_user ON DELETE CASCADE,
 calendar_id text NOT NULL REFERENCES calendar ON DELETE CASCADE,
 slug text UNIQUE NOT NULL CHECK (slug ~ '^[a-z0-9][a-z0-9-]{0,62}$'),
 title text NOT NULL,
 timezone text NOT NULL,
 windows jsonb NOT NULL,
 duration_minutes integer NOT NULL CHECK (duration_minutes BETWEEN 5 AND 1440),
 buffer_before integer NOT NULL CHECK (buffer_before BETWEEN 0 AND 1440),
 buffer_after integer NOT NULL CHECK (buffer_after BETWEEN 0 AND 1440),
 max_per_day integer NOT NULL CHECK (max_per_day >= 1),
 enabled boolean NOT NULL
);
CREATE TABLE booking (
 id text PRIMARY KEY DEFAULT gen_random_uuid()::text,
 schedule_id text NOT NULL REFERENCES schedule ON DELETE CASCADE,
 event_id text REFERENCES event ON DELETE SET NULL,
 uid uuid NOT NULL DEFAULT gen_random_uuid(),
 sequence integer NOT NULL DEFAULT 0,
 digest bytea UNIQUE NOT NULL,
 name text NOT NULL,
 email text NOT NULL,
 during tstzrange NOT NULL,
 local_date date NOT NULL,
 status text NOT NULL DEFAULT 'confirmed' CHECK (status IN ('confirmed','cancelled')),
 EXCLUDE USING gist (schedule_id WITH =, during WITH &&) WHERE (status = 'confirmed')
);
