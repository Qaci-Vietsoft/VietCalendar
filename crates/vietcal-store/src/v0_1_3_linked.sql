-- Rows v0.1.3 leaves for a linked Google account with edits waiting: one pulled event changed
-- twice and one new event. Load after v0_1_3.sql.
INSERT INTO account(id,provider,label,identity) VALUES
  ('00000000-0000-0000-0000-000000000001','device','Thiết bị','device'),
  ('00000000-0000-0000-0000-0000000000a1','google','an@example.test','google-an');
INSERT INTO calendar(id,account,label,locator,writable,cursor) VALUES
  ('00000000-0000-0000-0000-0000000000c1','00000000-0000-0000-0000-0000000000a1','Công việc','an@example.test',1,'v013');
INSERT INTO setting(key,value) VALUES ('last_calendar','00000000-0000-0000-0000-0000000000c1');

CREATE TEMP TABLE edit(event TEXT, number INTEGER, title TEXT, location TEXT, operation TEXT);
INSERT INTO edit VALUES
  ('pulled',1,'Giao ban',NULL,NULL),
  ('pulled',2,'Giao ban tuần',NULL,'v013-rename'),
  ('pulled',3,'Giao ban tuần','Phòng 2','v013-place'),
  ('created',1,'Gặp khách',NULL,'v013-create');
CREATE TEMP VIEW saved AS SELECT *,json_object(
  'body',json_object('calendarId','00000000-0000-0000-0000-0000000000c1','title',title,
    'when',json_object('start','2026-12-14T14:00:00+07:00','end','2026-12-14T15:00:00+07:00','timezone','Asia/Ho_Chi_Minh'),
    'kind','event','busy',json('true'),'guests',json('[]'),'resourceIds',json('[]'),'reminders',json('[]'),
    'location',location),
  'exceptions',json('{}'),'stop',NULL,'remote_uid',NULL) AS snapshot FROM edit;
INSERT INTO event(calendar,id,remote_id,revision,snapshot,version)
  SELECT '00000000-0000-0000-0000-0000000000c1',event,IIF(event='pulled','existing',NULL),number,snapshot,
    IIF(event='pulled','"old"',NULL)
  FROM saved WHERE (event,number) IN (('pulled',3),('created',1));
INSERT INTO revision
  SELECT '00000000-0000-0000-0000-0000000000c1',event,number,snapshot,0,'2026-12-13T00:00:00Z' FROM saved;
INSERT INTO outbox(operation,calendar,event,snapshot,deleted)
  SELECT operation,'00000000-0000-0000-0000-0000000000c1',event,snapshot,0 FROM saved
  WHERE operation IS NOT NULL ORDER BY event DESC,number;
DROP VIEW saved;
DROP TABLE edit;
