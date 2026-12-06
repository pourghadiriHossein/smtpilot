-- Widen servers.status so 'without_super_admin' (19 chars) fits cleanly.
ALTER TABLE servers
    ALTER COLUMN status TYPE VARCHAR(32);
