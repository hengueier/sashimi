-- IdentityFile is additive in OpenSSH: keep every configured key, in order.
ALTER TABLE hosts ADD COLUMN identity_files TEXT NOT NULL DEFAULT '[]';

UPDATE hosts
SET identity_files = json_array(identity_file)
WHERE identity_file IS NOT NULL AND identity_file <> '';

ALTER TABLE hosts DROP COLUMN identity_file;
