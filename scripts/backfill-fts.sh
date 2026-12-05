#!/usr/bin/env bash
set -euo pipefail

DB_PATH="${1:-${HOME}/.local/share/relaypod/relaypod.db}"

if ! command -v sqlite3 >/dev/null 2>&1; then
    echo "error: sqlite3 CLI is required to run this script" >&2
    exit 1
fi

if [[ ! -f "${DB_PATH}" ]]; then
    echo "error: database file not found: ${DB_PATH}" >&2
    exit 1
fi

sqlite3 "${DB_PATH}" >/dev/null <<'SQL'
PRAGMA busy_timeout = 5000;

CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
    body,
    content='messages',
    content_rowid='rowid',
    tokenize='unicode61'
);

CREATE TRIGGER IF NOT EXISTS messages_fts_ai AFTER INSERT ON messages BEGIN
    INSERT INTO messages_fts(rowid, body) VALUES (new.rowid, new.body);
END;

CREATE TRIGGER IF NOT EXISTS messages_fts_ad AFTER DELETE ON messages BEGIN
    INSERT INTO messages_fts(messages_fts, rowid, body)
    VALUES ('delete', old.rowid, old.body);
END;

CREATE TRIGGER IF NOT EXISTS messages_fts_au AFTER UPDATE OF body ON messages BEGIN
    INSERT INTO messages_fts(messages_fts, rowid, body)
    VALUES ('delete', old.rowid, old.body);
    INSERT INTO messages_fts(rowid, body) VALUES (new.rowid, new.body);
END;

INSERT INTO messages_fts(messages_fts) VALUES ('rebuild');
SQL

COUNT="$(sqlite3 "${DB_PATH}" 'SELECT COUNT(*) FROM messages;')"
echo "Backfilled FTS5 search index for ${COUNT} message(s) in ${DB_PATH}"
