-- What apps keep (#243, docs/plan/notes/app-data.md).

-- `rules` is the plain part of the app's file, as JSON. `everyone` is 0 when
-- only the roles in `app_roles` may use the app, also when none are left.
-- `version` numbers every write to an entry and is never sent: a gap in it
-- would tell that something hidden happened.
CREATE TABLE apps (
    id BLOB PRIMARY KEY NOT NULL CHECK (length(id) = 16),
    rules TEXT NOT NULL,
    everyone INTEGER NOT NULL CHECK (everyone IN (0, 1)),
    installed_by BLOB NOT NULL CHECK (length(installed_by) = 16) REFERENCES users (id),
    installed_at INTEGER NOT NULL,
    version INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE app_roles (
    app_id BLOB NOT NULL CHECK (length(app_id) = 16) REFERENCES apps (id) ON DELETE CASCADE,
    role_id BLOB NOT NULL CHECK (length(role_id) = 16) REFERENCES roles (id) ON DELETE CASCADE,
    PRIMARY KEY (app_id, role_id)
) WITHOUT ROWID;

CREATE INDEX app_roles_by_role ON app_roles (role_id);

-- `round` is the date the round started, or empty in a list that goes on.
-- `item` is JSON and `size` its bytes.
CREATE TABLE app_entries (
    app_id BLOB NOT NULL CHECK (length(app_id) = 16) REFERENCES apps (id) ON DELETE CASCADE,
    id BLOB NOT NULL CHECK (length(id) = 16),
    list TEXT NOT NULL,
    round TEXT NOT NULL,
    user_id BLOB NOT NULL CHECK (length(user_id) = 16) REFERENCES users (id),
    at INTEGER NOT NULL,
    changed INTEGER,
    version INTEGER NOT NULL,
    size INTEGER NOT NULL,
    item TEXT NOT NULL,
    PRIMARY KEY (app_id, id)
);

-- Which entries point at which, so that removing one finds them at once.
CREATE TABLE app_pointers (
    app_id BLOB NOT NULL CHECK (length(app_id) = 16),
    target BLOB NOT NULL CHECK (length(target) = 16),
    entry_id BLOB NOT NULL CHECK (length(entry_id) = 16),
    PRIMARY KEY (app_id, target, entry_id),
    FOREIGN KEY (app_id, entry_id) REFERENCES app_entries (app_id, id) ON DELETE CASCADE
) WITHOUT ROWID;

CREATE INDEX app_pointers_by_entry ON app_pointers (app_id, entry_id);

CREATE INDEX app_entries_in_order ON app_entries (app_id, list, round, at, id);
CREATE INDEX app_entries_by_member ON app_entries (app_id, user_id, list, round, size);
CREATE INDEX app_entries_by_user ON app_entries (user_id);
