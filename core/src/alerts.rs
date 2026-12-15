use crate::error::{new_id, now_iso, AppError, AppResult};
use crate::models::{AlertInput, AlertMessage};
use rusqlite::{params, Connection, OptionalExtension};

fn validate(input: &AlertInput) -> AppResult<()> {
    if input.text.trim().is_empty() {
        return Err(AppError::msg("Teks alert tidak boleh kosong."));
    }
    if input.text.chars().count() > 1000 {
        return Err(AppError::msg("Teks alert maksimal 1.000 karakter."));
    }
    if !["message", "nursery", "general", "stage"].contains(&input.category.as_str()) {
        return Err(AppError::msg("Kategori alert tidak dikenal."));
    }
    if !["static", "scroll"].contains(&input.display_mode.as_str()) {
        return Err(AppError::msg(
            "Mode tampilan alert harus static atau scroll.",
        ));
    }
    if !(0..=100).contains(&input.priority) {
        return Err(AppError::msg("Prioritas alert harus antara 0 dan 100."));
    }
    Ok(())
}

fn message_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AlertMessage> {
    Ok(AlertMessage {
        id: row.get(0)?,
        text: row.get(1)?,
        category: row.get(2)?,
        priority: row.get(3)?,
        display_mode: row.get(4)?,
        private_stage_only: row.get::<_, i64>(5)? != 0,
        created_at: row.get(6)?,
    })
}

pub fn list(conn: &Connection) -> AppResult<Vec<AlertMessage>> {
    let mut stmt = conn.prepare(
        "SELECT id, text, category, priority, display_mode, private_stage_only, created_at
         FROM alerts ORDER BY priority DESC, created_at DESC",
    )?;
    let rows = stmt.query_map([], message_from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn get(conn: &Connection, id: &str) -> AppResult<AlertMessage> {
    conn.query_row(
        "SELECT id, text, category, priority, display_mode, private_stage_only, created_at
         FROM alerts WHERE id = ?1",
        [id],
        message_from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::msg("Alert tidak ditemukan."))
}

pub fn create(conn: &Connection, input: &AlertInput) -> AppResult<AlertMessage> {
    validate(input)?;
    let id = new_id();
    conn.execute(
        "INSERT INTO alerts(id, text, category, priority, display_mode, private_stage_only, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            id,
            input.text.trim(),
            input.category,
            input.priority,
            input.display_mode,
            input.private_stage_only as i64,
            now_iso()
        ],
    )?;
    get(conn, &id)
}

pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    let affected = conn.execute("DELETE FROM alerts WHERE id = ?1", [id])?;
    if affected == 0 {
        return Err(AppError::msg("Alert tidak ditemukan."));
    }
    Ok(())
}

pub fn active_from_input(input: &AlertInput) -> AppResult<crate::models::ActiveAlert> {
    validate(input)?;
    Ok(crate::models::ActiveAlert {
        id: new_id(),
        text: input.text.trim().to_string(),
        category: input.category.clone(),
        priority: input.priority,
        display_mode: input.display_mode.clone(),
        private_stage_only: input.private_stage_only,
        showed_at: now_iso(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use tempfile::tempdir;

    fn setup() -> (tempfile::TempDir, Connection) {
        let dir = tempdir().unwrap();
        let mut conn = db::open(&dir.path().join("alerts.db")).unwrap();
        db::migrate(&mut conn).unwrap();
        (dir, conn)
    }

    fn valid_input(text: &str, priority: i64, private_stage_only: bool) -> AlertInput {
        AlertInput {
            text: text.to_string(),
            category: if private_stage_only {
                "stage".into()
            } else {
                "nursery".into()
            },
            priority,
            display_mode: "static".into(),
            private_stage_only,
        }
    }

    #[test]
    fn validates_text_category_mode_and_priority() {
        let (_dir, conn) = setup();
        let empty = valid_input("   ", 5, false);
        assert!(create(&conn, &empty).is_err());

        let too_long = valid_input(&"a".repeat(1001), 5, false);
        assert!(create(&conn, &too_long).is_err());

        let mut bad_category = valid_input("Halo", 5, false);
        bad_category.category = "urgent".into();
        assert!(create(&conn, &bad_category).is_err());

        let mut bad_mode = valid_input("Halo", 5, false);
        bad_mode.display_mode = "blink".into();
        assert!(create(&conn, &bad_mode).is_err());

        assert!(create(&conn, &valid_input("Halo", -1, false)).is_err());
        assert!(create(&conn, &valid_input("Halo", 101, false)).is_err());
        assert!(active_from_input(&empty).is_err());
    }

    #[test]
    fn crud_lists_by_priority_desc_and_builds_active_alert() {
        let (_dir, conn) = setup();
        let low = create(&conn, &valid_input("  Parkir pindah  ", 10, false)).unwrap();
        assert_eq!(low.text, "Parkir pindah");
        let high = create(
            &conn,
            &AlertInput {
                text: "Ibu bayi ruang 2".into(),
                category: "nursery".into(),
                priority: 80,
                display_mode: "scroll".into(),
                private_stage_only: false,
            },
        )
        .unwrap();
        let stage = create(&conn, &valid_input("Ulangi chorus", 50, true)).unwrap();
        assert!(stage.private_stage_only);

        let listed = list(&conn).unwrap();
        assert_eq!(listed.len(), 3);
        assert_eq!(listed[0].id, high.id);
        assert_eq!(listed[1].id, stage.id);
        assert_eq!(listed[2].id, low.id);

        assert_eq!(get(&conn, &low.id).unwrap().text, "Parkir pindah");
        delete(&conn, &low.id).unwrap();
        assert!(get(&conn, &low.id).is_err());
        assert!(delete(&conn, &low.id).is_err());

        let active = active_from_input(&valid_input("  Siap  ", 25, true)).unwrap();
        assert_eq!(active.text, "Siap");
        assert!(active.private_stage_only);
    }
}
