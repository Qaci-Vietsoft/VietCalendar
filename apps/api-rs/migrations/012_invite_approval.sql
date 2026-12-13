ALTER TABLE attendee
  ADD COLUMN IF NOT EXISTS approval_status text NOT NULL DEFAULT 'trusted'
  CHECK (approval_status IN ('trusted', 'pending', 'approved', 'rejected'));

CREATE TABLE IF NOT EXISTS trusted_sender (
  user_id text NOT NULL REFERENCES app_user ON DELETE CASCADE,
  sender_email text NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, sender_email)
);
