DO $$
BEGIN
 INSERT INTO demo_seed VALUES(1) ON CONFLICT DO NOTHING;
 IF NOT FOUND THEN RETURN; END IF;
 INSERT INTO app_user(id,name,email,password_hash,admin) SELECT id,name,id||'@vietcalendar.local',crypt(encode(digest('VietCalendarDemo','sha256'),'hex'),gen_salt('bf',10)),id='admin' FROM (VALUES ('admin','Quản trị'),('linh','Linh'),('minh','Minh')) u(id,name);
 UPDATE app_user SET settings=jsonb_set(settings,'{timezone}','"America/New_York"') WHERE id='minh';
 INSERT INTO calendar(id,owner_id,name,color,org_default,is_primary) SELECT id||'-personal',id,'Lịch của '||name,'#226844','busy',true FROM app_user WHERE id IN ('admin','minh','linh');
 INSERT INTO department VALUES('operations','demo','Vận hành'),('engineering','demo','Kỹ thuật');
 UPDATE app_user SET department_id = CASE WHEN id='minh' THEN 'engineering' ELSE 'operations' END WHERE id IN ('admin','minh','linh');
 INSERT INTO org_group(id,name) VALUES('colleagues','Đồng nghiệp');
 INSERT INTO group_member VALUES('colleagues','minh'),('colleagues','linh');
 INSERT INTO calendar VALUES('team','admin','Lịch nhóm','#3366aa','details',false);
 INSERT INTO event(id,calendar_id,organizer_id,body) SELECT id,'team','admin',jsonb_build_object('calendarId','team','title',title,'kind','event','busy',true,'guests','[]'::jsonb,'reminders','[]'::jsonb,'resourceIds','[]'::jsonb,'when',jsonb_build_object('startDate',d,'endDate',d+1,'timezone','Asia/Ho_Chi_Minh'))||extra FROM (VALUES('welcome','Gặp mặt nhóm','{}'::jsonb),('full-moon','Ngày rằm','{"repeat":{"frequency":"monthly","day":15,"leapMonth":"both"}}'::jsonb)) v(id,title,extra) CROSS JOIN (SELECT (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date AS d) anchor;
 INSERT INTO day_adjustment VALUES('demo-2024-work','2024-05-04','workingDay','Làm bù (2024)'),('demo-2024-off','2024-04-29','dayOff','Nghỉ hoán đổi (2024)');
END $$;
DO $$
BEGIN
 INSERT INTO demo_seed VALUES(2) ON CONFLICT DO NOTHING;
 IF NOT FOUND THEN RETURN; END IF;
 UPDATE event SET body=jsonb_set(body,'{guests}','[{"email":"linh@vietcalendar.local"},{"email":"minh@vietcalendar.local"}]') WHERE id='welcome';
 INSERT INTO attendee(event_id,email) SELECT 'welcome',email FROM app_user WHERE id IN ('minh','linh') AND EXISTS(SELECT FROM event WHERE id='welcome') ON CONFLICT DO NOTHING;
END $$;
DO $$
BEGIN
 INSERT INTO demo_seed VALUES(3) ON CONFLICT DO NOTHING;
 IF NOT FOUND OR NOT EXISTS(SELECT FROM app_user WHERE id='admin') THEN RETURN; END IF;
 INSERT INTO calendar(id,owner_id,name,color,org_default,is_primary) VALUES
  ('room-sen-calendar','admin','Phòng Sen','#8a5a00','busy',false),
  ('projector-calendar','admin','Máy chiếu','#5a3d8a','busy',false);
 INSERT INTO resource(id,calendar_id,name,kind,capacity,floor,equipment) VALUES
  ('room-sen','room-sen-calendar','Phòng Sen','room',8,'3',ARRAY['tv','whiteboard','video']),
  ('projector','projector-calendar','Máy chiếu','device',0,'3',ARRAY['hdmi']);
 INSERT INTO contact(owner_id,name,email) VALUES
  ('admin','Chú Ba','chuba@example.test'),
  ('admin','Đối tác An Phát','lienhe@anphat.example.test'),
  ('linh','Mẹ','me@example.test');
 INSERT INTO schedule(id,owner_id,calendar_id,slug,title,timezone,windows,duration_minutes,buffer_before,buffer_after,max_per_day,enabled) VALUES
  ('admin-consult','admin','admin-personal','tu-van','Tư vấn 30 phút','Asia/Ho_Chi_Minh',
   '[{"weekday":1,"start":"09:00","end":"12:00"},{"weekday":2,"start":"09:00","end":"12:00"},{"weekday":3,"start":"14:00","end":"17:00"},{"weekday":4,"start":"09:00","end":"12:00"},{"weekday":5,"start":"09:00","end":"12:00"}]',
   30,10,10,4,true);
 INSERT INTO event(id,calendar_id,organizer_id,body)
 SELECT 'room-review','team','admin',jsonb_build_object('calendarId','team','title','Họp đánh giá tuần','kind','event','busy',true,
  'guests','[{"email":"linh@vietcalendar.local"},{"email":"minh@vietcalendar.local"}]'::jsonb,'reminders','[]'::jsonb,'resourceIds','["room-sen","projector"]'::jsonb,
  'when',jsonb_build_object('start',to_char((d+1+time '10:00') AT TIME ZONE 'Asia/Ho_Chi_Minh' AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"'),'end',to_char((d+1+time '11:00') AT TIME ZONE 'Asia/Ho_Chi_Minh' AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"'),'timezone','Asia/Ho_Chi_Minh'))
 FROM (SELECT (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date AS d) anchor WHERE EXISTS(SELECT FROM calendar WHERE id='team');
 INSERT INTO attendee(event_id,email,user_id) SELECT 'room-review',email,id FROM app_user WHERE id IN ('minh','linh') AND EXISTS(SELECT FROM event WHERE id='room-review');
 INSERT INTO reservation SELECT r,'room-review',tstzrange((body->'when'->>'start')::timestamptz,(body->'when'->>'end')::timestamptz) FROM event CROSS JOIN unnest(ARRAY['room-sen','projector']) r WHERE id='room-review';
END $$;
DO $$
BEGIN
 INSERT INTO demo_seed VALUES(4) ON CONFLICT DO NOTHING;
 IF NOT FOUND OR NOT EXISTS(SELECT FROM calendar WHERE id='admin-personal') THEN RETURN; END IF;
 INSERT INTO task(owner_id,title,done,due,reminder) VALUES
  ('admin','Chuẩn bị mâm cỗ giỗ ông',false,now()+interval '3 days',now()+interval '2 days'),
  ('admin','Gửi báo cáo tuần',false,now()+interval '1 day',NULL),
  ('admin','Đặt phòng họp quý',true,NULL,NULL);
 INSERT INTO event(id,calendar_id,organizer_id,body)
 SELECT 'standup','admin-personal','admin',jsonb_build_object('calendarId','admin-personal','title','Họp giao ban','kind','event','busy',true,
  'guests','[]'::jsonb,'resourceIds','[]'::jsonb,'location','Phòng Sen','reminders','[{"channel":"inApp","minutesBefore":10},{"channel":"email","minutesBefore":10}]'::jsonb,
  'when',jsonb_build_object('start',to_char((d+1+time '08:30') AT TIME ZONE 'Asia/Ho_Chi_Minh' AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"'),'end',to_char((d+1+time '08:45') AT TIME ZONE 'Asia/Ho_Chi_Minh' AT TIME ZONE 'UTC','YYYY-MM-DD"T"HH24:MI:SS"Z"'),'timezone','Asia/Ho_Chi_Minh'))
 FROM (SELECT (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date AS d) anchor;
 INSERT INTO event(id,calendar_id,organizer_id,body)
 SELECT 'gio-ong','admin-personal','admin',jsonb_build_object('calendarId','admin-personal','title','Giỗ ông nội','kind','event','busy',false,
  'guests','[]'::jsonb,'resourceIds','[]'::jsonb,'reminders','[{"channel":"inApp","minutesBefore":1440}]'::jsonb,
  'repeat','{"frequency":"yearly","month":3,"day":10,"leapMonth":"regular"}'::jsonb,
  'when',jsonb_build_object('startDate','2026-04-26','endDate','2026-04-27','timezone','Asia/Ho_Chi_Minh'));
 INSERT INTO notification(user_id,message) VALUES('admin','Chào mừng đến VietCalendar: thử nhập/xuất ICS và nhắc việc.');
END $$;
