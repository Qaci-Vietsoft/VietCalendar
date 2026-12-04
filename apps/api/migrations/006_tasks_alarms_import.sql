-- ICS UIDs are calendar-local import identities and may be arbitrary text.
ALTER TABLE event DROP CONSTRAINT event_uid_key;
ALTER TABLE event ALTER COLUMN uid DROP DEFAULT;
ALTER TABLE event ALTER COLUMN uid TYPE text USING uid::text;
ALTER TABLE event ALTER COLUMN uid SET DEFAULT gen_random_uuid()::text;
CREATE UNIQUE INDEX event_calendar_uid ON event(calendar_id, uid);
CREATE TABLE task (
 id text PRIMARY KEY DEFAULT gen_random_uuid()::text,
 owner_id text NOT NULL REFERENCES app_user ON DELETE CASCADE,
 title text NOT NULL,
 done boolean NOT NULL DEFAULT false,
 due timestamptz,
 reminder timestamptz,
 reminded timestamptz,
 created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX task_by_owner ON task(owner_id);
CREATE TABLE notification (
 id text PRIMARY KEY DEFAULT gen_random_uuid()::text,
 user_id text NOT NULL REFERENCES app_user ON DELETE CASCADE,
 message text NOT NULL,
 event_id text,
 created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
 read boolean NOT NULL DEFAULT false
);
CREATE INDEX notification_by_user ON notification(user_id, created_at DESC);
-- One delivery per occurrence start, reminder offset, recipient and channel.
CREATE TABLE alarm_sent (
 event_id text NOT NULL REFERENCES event ON DELETE CASCADE,
 instance_key text NOT NULL,
 start_at timestamptz NOT NULL,
 minutes_before integer NOT NULL,
 channel text NOT NULL CHECK (channel IN ('email','inApp')),
 user_id text NOT NULL REFERENCES app_user ON DELETE CASCADE,
 PRIMARY KEY(event_id, instance_key, start_at, minutes_before, channel, user_id)
);
