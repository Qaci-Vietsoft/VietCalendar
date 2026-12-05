ALTER TABLE org_group ADD COLUMN name text;
UPDATE org_group SET name = CASE WHEN org_id = 'demo' AND id = 'colleagues' THEN 'Đồng nghiệp' ELSE id END;
ALTER TABLE org_group ALTER COLUMN name SET NOT NULL;
