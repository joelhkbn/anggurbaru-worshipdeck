use crate::error::{AppError, AppResult};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

const MIGRATIONS: &[(i64, &str)] = &[(1, MIGRATION_1), (2, MIGRATION_2)];

const MIGRATION_2: &str = r#"
ALTER TABLE media_assets ADD COLUMN background_only INTEGER NOT NULL DEFAULT 0;
UPDATE media_assets SET background_only = 1 WHERE kind IN ('image', 'video');
INSERT INTO backgrounds(id, name, kind, asset_id, fit, created_at)
SELECT lower(hex(randomblob(16))), name, kind, id, 'cover', created_at
FROM media_assets AS asset
WHERE background_only = 1
  AND NOT EXISTS (SELECT 1 FROM backgrounds WHERE asset_id = asset.id AND kind = asset.kind);
"#;

const MIGRATION_1: &str = r#"
CREATE TABLE app_settings (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE songs (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL COLLATE NOCASE,
    alt_title TEXT COLLATE NOCASE,
    author TEXT COLLATE NOCASE,
    copyright TEXT,
    ccli_license TEXT,
    ccli_song_no TEXT,
    song_number TEXT,
    notes TEXT,
    style_json TEXT NOT NULL DEFAULT '{}',
    favorite INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX idx_songs_title ON songs(title);
CREATE INDEX idx_songs_favorite ON songs(favorite);

CREATE TABLE song_slides (
    id TEXT PRIMARY KEY,
    song_id TEXT NOT NULL REFERENCES songs(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    tag_type TEXT NOT NULL,
    tag_label TEXT NOT NULL DEFAULT '',
    content TEXT NOT NULL,
    style_json TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX idx_song_slides_song ON song_slides(song_id, position);

CREATE TABLE media_assets (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('image', 'video', 'audio')),
    source_path TEXT,
    managed_path TEXT,
    mime TEXT,
    duration_ms INTEGER,
    width INTEGER,
    height INTEGER,
    sha256 TEXT,
    thumbnail_path TEXT,
    imported INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);
CREATE INDEX idx_media_kind ON media_assets(kind);
CREATE INDEX idx_media_name ON media_assets(name);

CREATE TABLE backgrounds (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('color', 'gradient', 'image', 'video')),
    asset_id TEXT REFERENCES media_assets(id) ON DELETE SET NULL,
    color TEXT,
    gradient_json TEXT,
    fit TEXT NOT NULL DEFAULT 'cover',
    is_global_default INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE bible_versions (
    id TEXT PRIMARY KEY,
    code TEXT NOT NULL COLLATE NOCASE UNIQUE,
    name TEXT NOT NULL,
    language TEXT NOT NULL DEFAULT '',
    copyright TEXT NOT NULL DEFAULT '',
    license TEXT NOT NULL DEFAULT '',
    source TEXT NOT NULL DEFAULT '',
    imported_at TEXT NOT NULL
);

CREATE TABLE bible_books (
    id TEXT PRIMARY KEY,
    version_id TEXT NOT NULL REFERENCES bible_versions(id) ON DELETE CASCADE,
    book_code TEXT NOT NULL,
    name TEXT NOT NULL,
    aliases_json TEXT NOT NULL DEFAULT '[]',
    canon_order INTEGER NOT NULL DEFAULT 0,
    UNIQUE(version_id, book_code)
);
CREATE INDEX idx_bible_books_version ON bible_books(version_id, canon_order);

CREATE TABLE bible_verses (
    id TEXT PRIMARY KEY,
    version_id TEXT NOT NULL REFERENCES bible_versions(id) ON DELETE CASCADE,
    book_id TEXT NOT NULL REFERENCES bible_books(id) ON DELETE CASCADE,
    chapter INTEGER NOT NULL,
    verse INTEGER NOT NULL,
    text TEXT NOT NULL,
    UNIQUE(version_id, book_id, chapter, verse)
);
CREATE INDEX idx_bible_verses_lookup ON bible_verses(version_id, book_id, chapter, verse);

CREATE TABLE schedules (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    service_date TEXT,
    notes TEXT,
    operator TEXT,
    file_path TEXT,
    is_draft INTEGER NOT NULL DEFAULT 1,
    source_project_id TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX idx_schedules_updated ON schedules(updated_at);

CREATE TABLE schedule_items (
    id TEXT PRIMARY KEY,
    schedule_id TEXT NOT NULL REFERENCES schedules(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    item_type TEXT NOT NULL CHECK (item_type IN ('song', 'scripture', 'media', 'blank', 'logo')),
    resource_id TEXT,
    snapshot_json TEXT NOT NULL,
    background_id TEXT REFERENCES backgrounds(id) ON DELETE SET NULL,
    background_snapshot_json TEXT,
    notes TEXT,
    audio_asset_id TEXT REFERENCES media_assets(id) ON DELETE SET NULL,
    audio_snapshot_json TEXT,
    audio_volume REAL NOT NULL DEFAULT 1.0,
    audio_muted INTEGER NOT NULL DEFAULT 0,
    audio_loop INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);
CREATE INDEX idx_schedule_items_schedule ON schedule_items(schedule_id, position);

CREATE TABLE alerts (
    id TEXT PRIMARY KEY,
    text TEXT NOT NULL,
    category TEXT NOT NULL,
    priority INTEGER NOT NULL DEFAULT 0,
    display_mode TEXT NOT NULL DEFAULT 'static',
    private_stage_only INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE backup_records (
    id TEXT PRIMARY KEY,
    path TEXT NOT NULL,
    created_at TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    checksum TEXT,
    status TEXT NOT NULL,
    kind TEXT NOT NULL
);
"#;

pub fn open(db_path: &Path) -> AppResult<Connection> {
    let conn = Connection::open(db_path).map_err(|e| {
        AppError::msg(format!(
            "Tidak dapat membuka database di {}: {e}. Periksa izin folder data.",
            db_path.display()
        ))
    })?;
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA busy_timeout = 5000;",
    )?;
    Ok(conn)
}

pub fn migrate(conn: &mut Connection) -> AppResult<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        );",
    )?;

    let current: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);

    for (version, sql) in MIGRATIONS {
        if *version <= current {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute(
            "INSERT INTO schema_migrations(version, applied_at) VALUES (?1, ?2)",
            params![version, crate::error::now_iso()],
        )?;
        tx.commit()?;
        tracing::info!("Applied database migration {version}");
    }
    Ok(())
}

pub fn integrity_issues(conn: &Connection) -> AppResult<Vec<String>> {
    let mut stmt = conn.prepare("PRAGMA integrity_check")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut issues = Vec::new();
    for row in rows {
        let value = row?;
        if value != "ok" {
            issues.push(value);
        }
    }
    Ok(issues)
}

pub fn foreign_key_issues(conn: &Connection) -> AppResult<Vec<String>> {
    let mut stmt = conn.prepare("PRAGMA foreign_key_check")?;
    let rows = stmt.query_map([], |row| {
        let table: String = row.get(0)?;
        let parent: String = row.get(1)?;
        Ok(format!("{table} -> {parent}"))
    })?;
    let mut issues = Vec::new();
    for row in rows {
        issues.push(row?);
    }
    Ok(issues)
}

pub fn get_setting(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    let value = conn
        .query_row(
            "SELECT value_json FROM app_settings WHERE key = ?1",
            params![key],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    Ok(value)
}

pub fn put_setting(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO app_settings(key, value_json, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        params![key, value, crate::error::now_iso()],
    )?;
    Ok(())
}

pub fn count_songs(conn: &Connection) -> AppResult<i64> {
    Ok(conn.query_row("SELECT COUNT(*) FROM songs", [], |r| r.get(0))?)
}

pub fn schema_version(conn: &Connection) -> AppResult<i64> {
    Ok(conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |r| r.get(0),
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn temp_db() -> (tempfile::TempDir, Connection) {
        let dir = tempdir().unwrap();
        let path = dir.path().join("test.db");
        let mut conn = open(&path).unwrap();
        migrate(&mut conn).unwrap();
        (dir, conn)
    }

    #[test]
    fn migrations_are_idempotent_and_enable_foreign_keys() {
        let (_dir, mut conn) = temp_db();
        migrate(&mut conn).unwrap();
        let version = schema_version(&conn).unwrap();
        assert_eq!(version, 2);
        assert_eq!(
            conn.query_row("PRAGMA foreign_keys", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
        let fk: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(fk, 1);
        assert!(integrity_issues(&conn).unwrap().is_empty());
    }

    #[test]
    fn foreign_keys_are_enforced() {
        let (_dir, conn) = temp_db();
        let result = conn.execute(
            "INSERT INTO song_slides(id, song_id, position, tag_type, tag_label, content, style_json)
             VALUES ('s1', 'missing-song', 0, 'verse', 'Verse 1', 'x', '{}')",
            [],
        );
        assert!(result.is_err());
    }

    #[test]
    fn settings_roundtrip() {
        let (_dir, conn) = temp_db();
        put_setting(&conn, "foo", "{\"a\":1}").unwrap();
        assert_eq!(
            get_setting(&conn, "foo").unwrap().as_deref(),
            Some("{\"a\":1}")
        );
        put_setting(&conn, "foo", "{\"a\":2}").unwrap();
        assert_eq!(
            get_setting(&conn, "foo").unwrap().as_deref(),
            Some("{\"a\":2}")
        );
    }
}
