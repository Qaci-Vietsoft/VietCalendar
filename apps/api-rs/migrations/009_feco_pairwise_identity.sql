CREATE TABLE feco_identity (
  issuer text NOT NULL,
  audience text NOT NULL,
  subject text NOT NULL,
  user_id text NOT NULL REFERENCES app_user ON DELETE CASCADE,
  PRIMARY KEY (issuer, audience, subject)
);

CREATE INDEX feco_identity_user_id_idx ON feco_identity(user_id);

-- The old schema did not record the audience. Claim these rows on first sign-in.
INSERT INTO feco_identity(issuer, audience, subject, user_id)
SELECT feco_issuer, '', feco_subject, id FROM app_user WHERE feco_issuer IS NOT NULL;

ALTER TABLE app_user DROP COLUMN feco_issuer, DROP COLUMN feco_subject;
