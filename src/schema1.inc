R"ABW(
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
)ABW"
