-- Remove only messages produced by the retired personal reminder worker.
DELETE FROM notification
WHERE event_id IS NULL AND message LIKE 'Nhắc việc: %';

DROP TABLE task;
