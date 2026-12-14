-- Run against the Render test database with psql -f and VIETCAL_ORG_DEMO_PASSWORD set privately.
\getenv demo_password VIETCAL_ORG_DEMO_PASSWORD
\set ON_ERROR_STOP on
BEGIN;
SELECT pg_advisory_xact_lock(hashtext('vietcalendar-org-demo'));
INSERT INTO organization (id, name) VALUES ('vietcalendar-org-demo', 'VietCalendar Demo')
ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name;
INSERT INTO app_user (id, org_id, name, email, password_hash)
SELECT 'org-demo-' || u.id, 'vietcalendar-org-demo', u.name, u.id || '@vietcalendar.example',
       CASE WHEN u.id = 'owner'
         THEN crypt(encode(digest(NULLIF(:'demo_password', ''), 'sha256'), 'hex'), gen_salt('bf', 10))
         ELSE '!' END
FROM (VALUES ('owner', 'Chủ tài khoản'), ('minh', 'Minh Trần'), ('an', 'An Lê'), ('hoa', 'Hoa Nguyễn')) u(id, name)
ON CONFLICT (id) DO UPDATE SET password_hash = EXCLUDED.password_hash
WHERE app_user.org_id = EXCLUDED.org_id AND app_user.email = EXCLUDED.email
  AND EXCLUDED.id = 'org-demo-owner'
  AND app_user.password_hash <> crypt(encode(digest(:'demo_password', 'sha256'), 'hex'), app_user.password_hash);
INSERT INTO calendar (id, owner_id, name, color, org_default, is_primary) VALUES
    ('org-demo-owner-calendar', 'org-demo-owner', 'Lịch cá nhân', '#226844', 'none', true),
    ('org-demo-minh-calendar', 'org-demo-minh', 'Lịch của Minh Trần', '#3366aa', 'details', true),
    ('org-demo-an-calendar', 'org-demo-an', 'Lịch của An Lê', '#666666', 'busy', true),
    ('org-demo-hoa-calendar', 'org-demo-hoa', 'Lịch của Hoa Nguyễn', '#8a5a00', 'none', true),
    ('org-demo-sen-calendar', 'org-demo-owner', 'Phòng Sen', '#8a5a00', 'busy', false)
ON CONFLICT (id) DO NOTHING;
INSERT INTO resource (id, org_id, calendar_id, name, kind, capacity, floor)
VALUES ('org-demo-sen', 'vietcalendar-org-demo', 'org-demo-sen-calendar', 'Phòng Sen', 'room', 8, '3')
ON CONFLICT (id) DO NOTHING;
INSERT INTO event (id, calendar_id, organizer_id, body)
SELECT a.id || '-weekly', a.id || '-calendar', a.id,
    jsonb_build_object('calendarId', a.id || '-calendar', 'title', a.title, 'kind', 'event',
        'busy', true, 'guests', '[]'::jsonb, 'reminders', '[]'::jsonb, 'resourceIds', '[]'::jsonb,
        'when', jsonb_build_object('start', '2026-12-01T02:00:00Z', 'end', '2026-12-01T03:00:00Z',
                                   'timezone', 'Asia/Ho_Chi_Minh'),
        'repeat', jsonb_build_object('rrule', 'FREQ=WEEKLY;BYDAY=TU'))
FROM (VALUES ('org-demo-minh', 'Họp kế hoạch tuần'), ('org-demo-an', 'Họp nội bộ'),
             ('org-demo-hoa', 'Lịch riêng')) a(id, title)
ON CONFLICT (id) DO NOTHING;
COMMIT;
