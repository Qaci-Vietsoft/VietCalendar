ALTER TABLE organization ADD COLUMN personal boolean NOT NULL DEFAULT false;
ALTER TABLE app_user ALTER COLUMN password_hash DROP NOT NULL;
ALTER TABLE app_user ADD COLUMN feco_issuer text;
ALTER TABLE app_user ADD COLUMN feco_subject text;
ALTER TABLE app_user ADD CONSTRAINT feco_identity_pair CHECK (
  (feco_issuer IS NULL) = (feco_subject IS NULL)
);
ALTER TABLE app_user ADD CONSTRAINT feco_identity_unique UNIQUE (feco_issuer, feco_subject);
