R"ABW(
ALTER TABLE media_assets ADD COLUMN background_only INTEGER NOT NULL DEFAULT 0;
UPDATE media_assets SET background_only = 1 WHERE kind IN ('image', 'video');
INSERT INTO backgrounds(id, name, kind, asset_id, fit, created_at)
SELECT lower(hex(randomblob(16))), name, kind, id, 'cover', created_at
FROM media_assets AS asset
WHERE background_only = 1
  AND NOT EXISTS (SELECT 1 FROM backgrounds WHERE asset_id = asset.id AND kind = asset.kind);
)ABW"
