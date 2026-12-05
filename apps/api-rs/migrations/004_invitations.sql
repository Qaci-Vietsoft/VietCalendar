ALTER TABLE event ADD COLUMN sequence integer NOT NULL DEFAULT 0;
CREATE TABLE attendee (
 event_id text REFERENCES event ON DELETE CASCADE,
 email text NOT NULL,
 answer text NOT NULL DEFAULT 'pending' CHECK(answer IN ('pending','yes','no','maybe')),
 note text NOT NULL DEFAULT '',
 proposal jsonb,
 PRIMARY KEY(event_id,email)
);
CREATE INDEX attendee_by_email ON attendee(email);
INSERT INTO attendee(event_id,email)
SELECT DISTINCT id,lower(g->>'email') FROM event CROSS JOIN LATERAL jsonb_array_elements(body->'guests') g;
CREATE TABLE invitation_outbox (
 id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 recipient text NOT NULL,
 payload jsonb NOT NULL,
 attempts integer NOT NULL DEFAULT 0,
 next_attempt timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE invitation_link (
 digest bytea PRIMARY KEY,
 event_id text NOT NULL,email text NOT NULL,
 FOREIGN KEY(event_id,email) REFERENCES attendee ON DELETE CASCADE
);
