ALTER TABLE contact
  ADD COLUMN birthday_month integer CHECK (birthday_month BETWEEN 1 AND 12),
  ADD COLUMN birthday_day integer CHECK (birthday_day BETWEEN 1 AND 31),
  ADD COLUMN birthday_year integer CHECK (birthday_year BETWEEN 1900 AND 2099),
  ADD COLUMN birthday_calendar text CHECK (birthday_calendar IN ('solar', 'lunar')),
  ADD COLUMN birthday_leap_month boolean NOT NULL DEFAULT false,
  ADD CONSTRAINT contact_birthday_pair CHECK ((birthday_month IS NULL) = (birthday_day IS NULL));
