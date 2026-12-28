use super::{
    ProgramEntryRef, ProgramError, ProgramRound, ProgramRoundLayout, normalize_round_name,
};
use sqlx::{PgConnection, PgPool};
use std::collections::HashSet;
use uuid::Uuid;

pub async fn create_round(
    pool: &PgPool,
    category_id: Option<Uuid>,
    name: Option<&str>,
) -> Result<ProgramRound, ProgramError> {
    let name = normalize_round_name(name)?;
    if let Some(category_id) = category_id {
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM wishlist_categories WHERE id = $1)")
                .bind(category_id)
                .fetch_one(pool)
                .await?;
        if !exists {
            return Err(ProgramError::NotFound);
        }
    }
    crate::models::retry_write(|| async {
        sqlx::query_as::<_, ProgramRound>(
            "INSERT INTO program_rounds (id, song_category_id, name, position)
             VALUES ($1, $2, $3, (
                SELECT COALESCE(MAX(position), -1) + 1 FROM program_rounds
                WHERE song_category_id IS NOT DISTINCT FROM $2
             ))
             RETURNING id, song_category_id, name, position",
        )
        .bind(Uuid::new_v4())
        .bind(category_id)
        .bind(name.clone())
        .fetch_one(pool)
        .await
        .map_err(ProgramError::from)
    })
    .await
}

pub async fn rename_round(
    pool: &PgPool,
    round_id: Uuid,
    name: Option<&str>,
) -> Result<(), ProgramError> {
    let name = normalize_round_name(name)?;
    let updated = sqlx::query("UPDATE program_rounds SET name = $1 WHERE id = $2")
        .bind(name)
        .bind(round_id)
        .execute(pool)
        .await?
        .rows_affected();
    if updated == 0 {
        return Err(ProgramError::NotFound);
    }
    Ok(())
}

/// Deletes a round. Its entries fall back to "no round" behind the existing ones.
pub async fn delete_round(pool: &PgPool, round_id: Uuid) -> Result<(), ProgramError> {
    crate::models::retry_write(|| async {
        let mut transaction = crate::models::begin_serializable(pool).await?;
        let category_id = sqlx::query_scalar::<_, Option<Uuid>>(
            "SELECT song_category_id FROM program_rounds WHERE id = $1",
        )
        .bind(round_id)
        .fetch_optional(&mut *transaction)
        .await?
        .ok_or(ProgramError::NotFound)?;

        let offset = super::next_unassigned_position(&mut transaction, category_id).await?;
        // Shift first so the entries keep their order once ON DELETE SET NULL clears the round.
        for sql in [
            "UPDATE wishlist_items SET program_position = program_position + $1 WHERE round_id = $2",
            "UPDATE wishlist_medleys SET program_position = program_position + $1 WHERE round_id = $2",
        ] {
            sqlx::query(sql)
                .bind(offset)
                .bind(round_id)
                .execute(&mut *transaction)
                .await?;
        }
        sqlx::query("DELETE FROM program_rounds WHERE id = $1")
            .bind(round_id)
            .execute(&mut *transaction)
            .await?;
        renumber_rounds(&mut transaction, category_id).await?;
        transaction.commit().await?;
        Ok(())
    })
    .await
}

/// Stores the complete arrangement of one category: round order and, per round, its entries.
pub async fn save_layout(
    pool: &PgPool,
    category_id: Option<Uuid>,
    rounds: &[ProgramRoundLayout],
) -> Result<(), ProgramError> {
    crate::models::retry_write(|| async {
        let mut transaction = crate::models::begin_serializable(pool).await?;
        let current_rounds: HashSet<Uuid> = sqlx::query_scalar(
            "SELECT id FROM program_rounds WHERE song_category_id IS NOT DISTINCT FROM $1",
        )
        .bind(category_id)
        .fetch_all(&mut *transaction)
        .await?
        .into_iter()
        .collect();
        let current_entries = category_entries(&mut transaction, category_id).await?;

        let submitted_rounds: Vec<Uuid> = rounds.iter().filter_map(|round| round.round_id).collect();
        let submitted_round_set: HashSet<Uuid> = submitted_rounds.iter().copied().collect();
        let submitted_entries: Vec<ProgramEntryRef> = rounds
            .iter()
            .flat_map(|round| round.entries.iter().copied())
            .collect();
        let unassigned_groups = rounds
            .iter()
            .filter(|round| round.round_id.is_none())
            .count();
        // Empty rounds may be omitted; they are deleted after the entries have moved.
        if submitted_round_set.len() != submitted_rounds.len()
            || !submitted_round_set.is_subset(&current_rounds)
            || unassigned_groups > 1
            || submitted_entries.iter().copied().collect::<HashSet<_>>() != current_entries
            || submitted_entries.len() != current_entries.len()
        {
            return Err(ProgramError::LayoutMismatch);
        }

        let mut round_position = 0;
        for round in rounds {
            if let Some(round_id) = round.round_id {
                sqlx::query("UPDATE program_rounds SET position = $1 WHERE id = $2")
                    .bind(round_position)
                    .bind(round_id)
                    .execute(&mut *transaction)
                    .await?;
                round_position += 1;
            }
            for (position, entry) in round.entries.iter().enumerate() {
                let (sql, id) = match entry {
                    ProgramEntryRef::Song(id) => (
                        "UPDATE wishlist_items SET round_id = $1, program_position = $2 WHERE id = $3",
                        id,
                    ),
                    ProgramEntryRef::Medley(id) => (
                        "UPDATE wishlist_medleys SET round_id = $1, program_position = $2 WHERE id = $3",
                        id,
                    ),
                };
                sqlx::query(sql)
                    .bind(round.round_id)
                    .bind(position as i32)
                    .bind(id)
                    .execute(&mut *transaction)
                    .await?;
            }
        }
        sqlx::query(
            "DELETE FROM program_rounds
             WHERE song_category_id IS NOT DISTINCT FROM $1
               AND NOT EXISTS (
                    SELECT 1 FROM wishlist_items WHERE round_id = program_rounds.id
                    UNION ALL
                    SELECT 1 FROM wishlist_medleys WHERE round_id = program_rounds.id
               )",
        )
        .bind(category_id)
        .execute(&mut *transaction)
        .await?;
        renumber_rounds(&mut transaction, category_id).await?;
        transaction.commit().await?;
        Ok(())
    })
    .await
}

async fn category_entries(
    connection: &mut PgConnection,
    category_id: Option<Uuid>,
) -> Result<HashSet<ProgramEntryRef>, ProgramError> {
    let songs: Vec<Uuid> = sqlx::query_scalar(
        "SELECT item.id FROM wishlist_items AS item
         LEFT JOIN wishlist_medley_items AS membership ON membership.wishlist_item_id = item.id
         WHERE item.program_position IS NOT NULL AND membership.medley_id IS NULL
            AND item.song_category_id IS NOT DISTINCT FROM $1",
    )
    .bind(category_id)
    .fetch_all(&mut *connection)
    .await?;
    let medleys: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM wishlist_medleys
         WHERE program_position IS NOT NULL AND song_category_id IS NOT DISTINCT FROM $1",
    )
    .bind(category_id)
    .fetch_all(connection)
    .await?;
    Ok(songs
        .into_iter()
        .map(ProgramEntryRef::Song)
        .chain(medleys.into_iter().map(ProgramEntryRef::Medley))
        .collect())
}

async fn renumber_rounds(
    connection: &mut PgConnection,
    category_id: Option<Uuid>,
) -> Result<(), ProgramError> {
    sqlx::query(
        "UPDATE program_rounds AS round SET position = ordered.new_position
         FROM (
            SELECT id, (row_number() OVER (ORDER BY position, created_at) - 1)::INTEGER AS new_position
            FROM program_rounds WHERE song_category_id IS NOT DISTINCT FROM $1
         ) AS ordered
         WHERE round.id = ordered.id",
    )
    .bind(category_id)
    .execute(connection)
    .await?;
    Ok(())
}
