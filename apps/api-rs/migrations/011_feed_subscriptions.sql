CREATE TABLE IF NOT EXISTS calendar_subscription (
  calendar_id text PRIMARY KEY REFERENCES calendar(id) ON DELETE CASCADE,
  owner_id text NOT NULL REFERENCES app_user(id) ON DELETE CASCADE,
  url text NOT NULL,
  refresh_interval_minutes integer NOT NULL DEFAULT 60 CHECK (refresh_interval_minutes >= 5 AND refresh_interval_minutes <= 1440),
  last_refreshed_at timestamptz,
  last_status text NOT NULL DEFAULT 'pending' CHECK (last_status IN ('pending', 'ok', 'error')),
  last_error text,
  created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS calendar_subscription_owner_idx ON calendar_subscription(owner_id);
