ALTER TABLE attendee ADD COLUMN user_id text REFERENCES app_user ON DELETE SET NULL;
CREATE INDEX attendee_by_user ON attendee(user_id);
CREATE INDEX booking_by_event ON booking(event_id);

-- Open registration assigns an organization, but only an administrator can
-- assign a department or managed group membership.
CREATE VIEW trusted_directory_member AS
SELECT u.id,u.email,u.org_id FROM app_user u
WHERE u.admin
   OR EXISTS (SELECT FROM department d WHERE d.id=u.department_id AND d.org_id=u.org_id)
   OR EXISTS (SELECT FROM group_member m JOIN org_group g ON g.id=m.group_id
              WHERE m.user_id=u.id AND g.org_id=u.org_id);

UPDATE attendee a SET user_id=member.id
FROM event e JOIN app_user organizer ON organizer.id=e.organizer_id
JOIN trusted_directory_member member ON member.org_id=organizer.org_id
WHERE a.event_id=e.id AND a.email=member.email;

-- Normalize decimal integers written before reminder validation and discard
-- unsupported offsets. Preserve channels and ordinality.
CREATE FUNCTION pg_temp.clean_reminders(body jsonb) RETURNS jsonb
LANGUAGE sql IMMUTABLE AS $$
  SELECT jsonb_set(body, '{reminders}', COALESCE((
    SELECT jsonb_agg(r || jsonb_build_object('minutesBefore', minutes::integer) ORDER BY n)
    FROM (
      SELECT r, n, CASE WHEN jsonb_typeof(r->'minutesBefore') = 'number'
                       THEN (r->>'minutesBefore')::numeric END AS minutes
      FROM jsonb_array_elements(body->'reminders') WITH ORDINALITY AS entries(r, n)
    ) parsed
    WHERE minutes BETWEEN 0 AND 40320 AND minutes = trunc(minutes)
  ), '[]'::jsonb))
$$;
UPDATE event SET body = pg_temp.clean_reminders(body)
WHERE body ? 'reminders' AND body::text <> pg_temp.clean_reminders(body)::text;
UPDATE event_exception SET replacement = pg_temp.clean_reminders(replacement)
WHERE replacement ? 'reminders' AND replacement::text <> pg_temp.clean_reminders(replacement)::text;

UPDATE booking SET status = 'cancelled' WHERE status = 'confirmed' AND event_id IS NULL;
