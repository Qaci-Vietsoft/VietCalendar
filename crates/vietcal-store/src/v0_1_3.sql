CREATE TABLE IF NOT EXISTS account (
    id TEXT PRIMARY KEY,
    provider TEXT NOT NULL,
    label TEXT NOT NULL,
    identity TEXT NOT NULL,
    last_success TEXT,
    UNIQUE(provider, identity)
);
CREATE TABLE IF NOT EXISTS calendar (
    id TEXT PRIMARY KEY,
    account TEXT NOT NULL REFERENCES account(id) ON DELETE CASCADE,
    label TEXT NOT NULL,
    locator TEXT NOT NULL,
    writable INTEGER NOT NULL,
    active INTEGER NOT NULL DEFAULT 1,
    selected INTEGER NOT NULL DEFAULT 1,
    cursor TEXT,
    UNIQUE(account, locator)
);
CREATE TABLE IF NOT EXISTS event (
    calendar TEXT NOT NULL REFERENCES calendar(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    remote_id TEXT,
    revision INTEGER NOT NULL,
    snapshot TEXT NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(calendar,id),
    UNIQUE(calendar,remote_id)
);
CREATE TABLE IF NOT EXISTS revision (
    calendar TEXT NOT NULL,
    event TEXT NOT NULL,
    number INTEGER NOT NULL,
    snapshot TEXT NOT NULL,
    deleted INTEGER NOT NULL,
    saved_at TEXT NOT NULL,
    PRIMARY KEY(calendar,event,number),
    FOREIGN KEY(calendar,event) REFERENCES event(calendar,id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS setting (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS outbox (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    operation TEXT NOT NULL UNIQUE,
    calendar TEXT NOT NULL,
    event TEXT NOT NULL,
    snapshot TEXT NOT NULL,
    deleted INTEGER NOT NULL,
    failed INTEGER NOT NULL DEFAULT 0,
    FOREIGN KEY(calendar,event) REFERENCES event(calendar,id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS outbox_event ON outbox(calendar,event);

CREATE TABLE IF NOT EXISTS org_capability (
    account TEXT PRIMARY KEY REFERENCES account(id) ON DELETE CASCADE,
    work INTEGER NOT NULL,
    granted INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS org_follow (
    id TEXT PRIMARY KEY,
    account TEXT REFERENCES account(id) ON DELETE CASCADE,
    provider TEXT NOT NULL,
    source_key TEXT NOT NULL,
    server TEXT,
    viewer TEXT,
    remote TEXT NOT NULL,
    name TEXT NOT NULL,
    email TEXT NOT NULL,
    details INTEGER NOT NULL,
    visible INTEGER NOT NULL DEFAULT 1,
    UNIQUE(provider, source_key, remote)
);

CREATE TABLE IF NOT EXISTS org_restriction (
    account TEXT PRIMARY KEY REFERENCES account(id) ON DELETE CASCADE
);

-- Columns v0.1.3 added at open time.
ALTER TABLE calendar ADD COLUMN visible INTEGER NOT NULL DEFAULT 1;
ALTER TABLE calendar ADD COLUMN color TEXT NOT NULL DEFAULT '#4285f4';
ALTER TABLE calendar ADD COLUMN custom_name TEXT;
ALTER TABLE event ADD COLUMN version TEXT;
ALTER TABLE account ADD COLUMN ready INTEGER NOT NULL DEFAULT 1;
