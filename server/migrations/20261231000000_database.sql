CREATE TABLE users (
    id                  INTEGER PRIMARY KEY NOT NULL,
    username            TEXT NOT NULL,
    hwid                TEXT NOT NULL
);
CREATE TABLE tokens (
    id                  INTEGER PRIMARY KEY NOT NULL,       -- id auto increment
    token               TEXT NOT NULL,                      -- sha256 encoded token
    channel             INTEGER NOT NULL,                   -- channel id
    created_by          TEXT NOT NULL,                      -- sha256(discord user id)
    created_at          INTEGER NOT NULL                    -- when the token was created. Tokens older than 24 hours are deleted
);

-- The parts of a computer, to recognize it when the account changes and the other
-- way around. The hash uses a key that's only on the server (see hash.rs), so
-- the parts can't be looked up without it. There are no raw values in here.
CREATE TABLE hardware (
    user_id             INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    part                TEXT NOT NULL,                      -- board, bios, disk, windows or network
    hash                TEXT NOT NULL,
    key_id              TEXT NOT NULL,                      -- which key was used for the hash
    PRIMARY KEY (user_id, part)
);
CREATE INDEX hardware_by_hash ON hardware (part, hash);

-- When each part was last changed (in milliseconds)
CREATE TABLE hardware_changes (
    user_id             INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    part                TEXT NOT NULL,
    changed_at          INTEGER NOT NULL,
    PRIMARY KEY (user_id, part)
);

-- The anti-cheat sessions, from pressing start until pressing stop
CREATE TABLE sessions (
    user_id             INTEGER PRIMARY KEY NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    last_seen           INTEGER NOT NULL,
    is_active           INTEGER NOT NULL
);

-- The hashes of the ip addresses that a session was used from. These are deleted after a day
CREATE TABLE session_addresses (
    user_id             INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    family              TEXT NOT NULL,                      -- v4 or v6
    hash                TEXT NOT NULL,
    last_seen           INTEGER NOT NULL,
    is_reported         INTEGER NOT NULL DEFAULT 0,         -- so that the host is only told about new ones
    reported_accounts   INTEGER NOT NULL DEFAULT 0,         -- the same for the other accounts that use it
    PRIMARY KEY (user_id, family, hash)
);
CREATE INDEX session_addresses_by_hash ON session_addresses (hash);
