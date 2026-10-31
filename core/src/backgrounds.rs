use crate::error::{new_id, now_iso, AppError, AppResult};
use crate::media::{self, resolve_stored_path};
use crate::models::{Background, BackgroundInput, Gradient, ResolvedBackground};
use crate::paths::DataPaths;
use rusqlite::{params, Connection, OptionalExtension, Row};

fn gradient_from_json(raw: Option<String>) -> Option<Gradient> {
    raw.and_then(|value| serde_json::from_str(&value).ok())
}

const BACKGROUND_COLUMNS: &str =
    "b.id, b.name, b.kind, b.asset_id, b.color, b.gradient_json, b.fit, b.is_global_default, b.created_at,
     a.managed_path, a.source_path, a.imported, a.sha256";

fn row_to_background(row: &Row<'_>, data: &DataPaths) -> rusqlite::Result<Background> {
    let managed_path: Option<String> = row.get(9)?;
    let source_path: Option<String> = row.get(10)?;
    let imported: i64 = row.get::<_, Option<i64>>(11)?.unwrap_or(0);
    let asset_managed = imported != 0 && managed_path.is_some();
    let stored_asset_path = if asset_managed {
        managed_path.clone()
    } else {
        source_path.clone()
    };
    let asset_abs = stored_asset_path.as_deref().and_then(|path| {
        if asset_managed {
            resolve_stored_path(data, path, true)
        } else {
            Some(std::path::PathBuf::from(path))
        }
    });
    let missing = asset_abs
        .as_ref()
        .map(|path| !path.exists())
        .unwrap_or(false);
    Ok(Background {
        id: row.get(0)?,
        name: row.get(1)?,
        kind: row.get(2)?,
        asset_id: row.get(3)?,
        color: row.get(4)?,
        gradient: gradient_from_json(row.get(5)?),
        fit: row.get(6)?,
        is_global_default: row.get::<_, i64>(7)? != 0,
        asset_path: asset_abs.map(|path| path.display().to_string()),
        stored_asset_path,
        asset_managed,
        sha256: row.get(12)?,
        missing,
        created_at: row.get(8)?,
    })
}

fn validate_input(conn: &Connection, data: &DataPaths, input: &BackgroundInput) -> AppResult<()> {
    if input.name.trim().is_empty() || input.name.chars().count() > 200 {
        return Err(AppError::msg(
            "Nama latar wajib diisi (maksimal 200 karakter).",
        ));
    }
    if !["cover", "contain", "stretch"].contains(&input.fit.as_str()) {
        return Err(AppError::msg("Mode penyesuaian latar tidak dikenal."));
    }
    match input.kind.as_str() {
        "color" => {
            let color = input
                .color
                .as_deref()
                .ok_or_else(|| AppError::msg("Latar warna memerlukan warna."))?;
            if !crate::models::is_valid_color(color) {
                return Err(AppError::msg(
                    "Warna latar tidak valid. Gunakan format #RRGGBB.",
                ));
            }
        }
        "gradient" => {
            let gradient = input
                .gradient
                .as_ref()
                .ok_or_else(|| AppError::msg("Latar gradient memerlukan dua warna."))?;
            if !crate::models::is_valid_color(&gradient.from)
                || !crate::models::is_valid_color(&gradient.to)
            {
                return Err(AppError::msg("Warna gradient tidak valid."));
            }
            if !(-360..=360).contains(&gradient.angle_deg) {
                return Err(AppError::msg("Sudut gradient harus antara -360 dan 360."));
            }
        }
        "image" | "video" => {
            let asset_id = input
                .asset_id
                .as_deref()
                .ok_or_else(|| AppError::msg("Latar gambar/video memerlukan media."))?;
            let asset = media::get_asset(conn, data, asset_id)?;
            if asset.kind != input.kind {
                return Err(AppError::msg(format!(
                    "Media {} tidak cocok untuk latar {}.",
                    asset.name, input.kind
                )));
            }
            if asset.missing {
                return Err(AppError::msg(format!(
                    "File media latar tidak ditemukan: {}. Relink media terlebih dahulu.",
                    asset.name
                )));
            }
        }
        _ => return Err(AppError::msg("Jenis latar tidak dikenal.")),
    }
    Ok(())
}

pub fn list(conn: &Connection, data: &DataPaths) -> AppResult<Vec<Background>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {BACKGROUND_COLUMNS} FROM backgrounds b
         LEFT JOIN media_assets a ON a.id = b.asset_id
         ORDER BY b.is_global_default DESC, b.name COLLATE NOCASE"
    ))?;
    let rows = stmt.query_map([], |row| row_to_background(row, data))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn get(conn: &Connection, data: &DataPaths, id: &str) -> AppResult<Background> {
    conn.query_row(
        &format!(
            "SELECT {BACKGROUND_COLUMNS} FROM backgrounds b
             LEFT JOIN media_assets a ON a.id = b.asset_id
             WHERE b.id = ?1"
        ),
        [id],
        |row| row_to_background(row, data),
    )
    .optional()?
    .ok_or_else(|| AppError::msg("Latar tidak ditemukan."))
}

fn insert(conn: &Connection, input: &BackgroundInput, id: &str, now: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO backgrounds(id, name, kind, asset_id, color, gradient_json, fit, is_global_default, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            id,
            input.name.trim(),
            input.kind,
            input.asset_id,
            input.color,
            input.gradient.as_ref().map(serde_json::to_string).transpose()?,
            input.fit,
            input.is_global_default as i64,
            now
        ],
    )?;
    Ok(())
}

pub fn create(
    conn: &mut Connection,
    data: &DataPaths,
    input: &BackgroundInput,
) -> AppResult<Background> {
    validate_input(conn, data, input)?;
    let id = new_id();
    let now = now_iso();
    let tx = conn.transaction()?;
    if input.is_global_default {
        tx.execute("UPDATE backgrounds SET is_global_default = 0", [])?;
    }
    insert(&tx, input, &id, &now)?;
    tx.commit()?;
    get(conn, data, &id)
}

pub fn update(
    conn: &mut Connection,
    data: &DataPaths,
    id: &str,
    input: &BackgroundInput,
) -> AppResult<Background> {
    get(conn, data, id)?;
    validate_input(conn, data, input)?;
    let tx = conn.transaction()?;
    if input.is_global_default {
        tx.execute(
            "UPDATE backgrounds SET is_global_default = 0 WHERE id <> ?1",
            [id],
        )?;
    }
    tx.execute(
        "UPDATE backgrounds SET name=?2, kind=?3, asset_id=?4, color=?5, gradient_json=?6, fit=?7, is_global_default=?8
         WHERE id=?1",
        params![
            id,
            input.name.trim(),
            input.kind,
            input.asset_id,
            input.color,
            input.gradient.as_ref().map(serde_json::to_string).transpose()?,
            input.fit,
            input.is_global_default as i64
        ],
    )?;
    tx.commit()?;
    get(conn, data, id)
}

pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    let affected = conn.execute("DELETE FROM backgrounds WHERE id = ?1", [id])?;
    if affected == 0 {
        return Err(AppError::msg("Latar tidak ditemukan."));
    }
    Ok(())
}

pub fn set_global_default(
    conn: &mut Connection,
    data: &DataPaths,
    id: &str,
) -> AppResult<Background> {
    get(conn, data, id)?;
    let tx = conn.transaction()?;
    tx.execute("UPDATE backgrounds SET is_global_default = 0", [])?;
    tx.execute(
        "UPDATE backgrounds SET is_global_default = 1 WHERE id = ?1",
        [id],
    )?;
    tx.commit()?;
    get(conn, data, id)
}

pub fn global(conn: &Connection, data: &DataPaths) -> AppResult<Option<Background>> {
    let id: Option<String> = conn
        .query_row(
            "SELECT id FROM backgrounds WHERE is_global_default = 1 LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    match id {
        Some(id) => Ok(Some(get(conn, data, &id)?)),
        None => Ok(None),
    }
}

#[cfg(test)]
pub fn resolved(conn: &Connection, data: &DataPaths, id: &str) -> AppResult<ResolvedBackground> {
    let background = get(conn, data, id)?;
    Ok(resolved_from_background(&background))
}

pub fn resolved_from_background(background: &Background) -> ResolvedBackground {
    ResolvedBackground {
        id: Some(background.id.clone()),
        name: background.name.clone(),
        kind: background.kind.clone(),
        color: background.color.clone(),
        gradient: background.gradient.clone(),
        asset_path: background.stored_asset_path.clone(),
        asset_managed: background.asset_managed,
        mime: background
            .stored_asset_path
            .as_deref()
            .and_then(|path| mime_guess::from_path(path).first_raw().map(str::to_string)),
        fit: background.fit.clone(),
        sha256: background.sha256.clone(),
    }
}

pub fn global_resolved(
    conn: &Connection,
    data: &DataPaths,
) -> AppResult<Option<ResolvedBackground>> {
    Ok(global(conn, data)?.map(|background| resolved_from_background(&background)))
}

pub fn to_render(data: &DataPaths, stored: &ResolvedBackground) -> ResolvedBackground {
    let mut next = stored.clone();
    if matches!(next.kind.as_str(), "image" | "video") {
        if let Some(path) = &next.asset_path {
            if let Some(abs) = resolve_stored_path(data, path, next.asset_managed) {
                next.asset_path = Some(abs.display().to_string());
            }
        }
    }
    next
}

pub fn default_color(color: &str) -> ResolvedBackground {
    ResolvedBackground {
        id: None,
        name: "Latar global".into(),
        kind: "color".into(),
        color: Some(color.to_string()),
        gradient: None,
        asset_path: None,
        asset_managed: false,
        mime: None,
        fit: "cover".into(),
        sha256: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use image::{Rgb, RgbImage};
    use std::path::Path;
    use tempfile::tempdir;

    fn setup() -> (tempfile::TempDir, DataPaths, Connection) {
        let dir = tempdir().unwrap();
        let paths = DataPaths::from_root(dir.path().join("data"), dir.path().join("config"));
        paths.ensure_dirs().unwrap();
        let mut conn = db::open(&paths.db_path).unwrap();
        db::migrate(&mut conn).unwrap();
        (dir, paths, conn)
    }

    fn import_test_image(
        dir: &tempfile::TempDir,
        paths: &DataPaths,
        conn: &mut Connection,
    ) -> crate::models::MediaAsset {
        let source = dir.path().join("background.png");
        let mut image = RgbImage::new(640, 360);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            *pixel = Rgb([(x % 255) as u8, (y % 255) as u8, 90]);
        }
        image.save(&source).unwrap();
        let report =
            crate::media::import_files(paths, conn, &[source.display().to_string()], true).unwrap();
        report.assets.into_iter().next().unwrap()
    }

    fn color_input(name: &str, color: &str) -> BackgroundInput {
        BackgroundInput {
            name: name.into(),
            kind: "color".into(),
            asset_id: None,
            color: Some(color.into()),
            gradient: None,
            fit: "cover".into(),
            is_global_default: false,
        }
    }

    #[test]
    fn creates_and_validates_backgrounds() {
        let (_dir, paths, mut conn) = setup();
        let bg = create(&mut conn, &paths, &color_input("Hitam", "#000000")).unwrap();
        assert_eq!(bg.kind, "color");
        let mut invalid = color_input("Rusak", "black");
        assert!(create(&mut conn, &paths, &invalid).is_err());
        invalid.kind = "gradient".into();
        assert!(create(&mut conn, &paths, &invalid).is_err());
        delete(&conn, &bg.id).unwrap();
        assert!(get(&conn, &paths, &bg.id).is_err());
    }

    #[test]
    fn only_one_global_background() {
        let (_dir, paths, mut conn) = setup();
        let a = create(&mut conn, &paths, &color_input("A", "#111111")).unwrap();
        let mut b_input = color_input("B", "#222222");
        b_input.is_global_default = true;
        let b = create(&mut conn, &paths, &b_input).unwrap();
        assert_eq!(global(&conn, &paths).unwrap().unwrap().id, b.id);
        set_global_default(&mut conn, &paths, &a.id).unwrap();
        assert_eq!(global(&conn, &paths).unwrap().unwrap().id, a.id);
        assert!(!get(&conn, &paths, &b.id).unwrap().is_global_default);
    }

    #[test]
    fn image_background_resolves_managed_asset() {
        let (dir, paths, mut conn) = setup();
        let asset = import_test_image(&dir, &paths, &mut conn);
        let input = BackgroundInput {
            name: "Gambar".into(),
            kind: "image".into(),
            asset_id: Some(asset.id.clone()),
            color: None,
            gradient: None,
            fit: "cover".into(),
            is_global_default: true,
        };
        let bg = create(&mut conn, &paths, &input).unwrap();
        assert!(!bg.missing);
        let resolved_bg = resolved(&conn, &paths, &bg.id).unwrap();
        assert_eq!(resolved_bg.kind, "image");
        let rendered = to_render(&paths, &resolved_bg);
        let path = rendered.asset_path.as_ref().unwrap();
        assert!(Path::new(path).exists());
        assert!(Path::new(path).is_absolute());
        let source_asset = media::get_asset(&conn, &paths, &asset.id).unwrap();
        assert_eq!(source_asset.kind, "image");
    }
}
