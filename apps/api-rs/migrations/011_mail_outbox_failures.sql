ALTER TABLE invitation_outbox
 ADD COLUMN failed_at timestamptz,
 ADD COLUMN last_error text;
