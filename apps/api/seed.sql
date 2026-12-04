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
