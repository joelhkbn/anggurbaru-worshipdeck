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
