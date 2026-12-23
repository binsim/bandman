use super::ProgramError;
use sqlx::PgPool;
use uuid::Uuid;

/// Next free position in the "no round" area of a category.
const NEXT_UNASSIGNED_POSITION: &str = r#"
    SELECT COALESCE(MAX(program_position), -1) + 1 FROM (
        SELECT program_position, song_category_id FROM wishlist_items
        WHERE program_position IS NOT NULL AND round_id IS NULL
        UNION ALL
        SELECT program_position, song_category_id FROM wishlist_medleys
        WHERE round_id IS NULL
    ) AS unassigned
    WHERE song_category_id IS NOT DISTINCT FROM $1
"#;

pub async fn move_song(pool: &PgPool, item_id: Uuid) -> Result<(), ProgramError> {
    let mut transaction = pool.begin().await?;
    let song = sqlx::query_as::<_, (Option<i32>, Option<Uuid>)>(
        "SELECT program_position, song_category_id FROM wishlist_items WHERE id = $1 FOR UPDATE",
    )
    .bind(item_id)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(ProgramError::NotFound)?;
    if song.0.is_some() {
        return Err(ProgramError::AlreadyInProgram);
    }
    let in_medley: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM wishlist_medley_items WHERE wishlist_item_id = $1)",
    )
    .bind(item_id)
    .fetch_one(&mut *transaction)
    .await?;
    if in_medley {
        return Err(ProgramError::SongInMedley);
    }

    let position: i32 = sqlx::query_scalar(NEXT_UNASSIGNED_POSITION)
        .bind(song.1)
        .fetch_one(&mut *transaction)
        .await?;
    sqlx::query("UPDATE wishlist_items SET program_position = $1, round_id = NULL WHERE id = $2")
        .bind(position)
        .bind(item_id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("DELETE FROM wishlist_feedback WHERE wishlist_item_id = $1")
        .bind(item_id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}

pub async fn move_medley(pool: &PgPool, medley_id: Uuid) -> Result<(), ProgramError> {
    let mut transaction = pool.begin().await?;
    let medley = sqlx::query_as::<_, (Option<i32>, Option<Uuid>)>(
        "SELECT program_position, song_category_id FROM wishlist_medleys WHERE id = $1 FOR UPDATE",
    )
    .bind(medley_id)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(ProgramError::NotFound)?;
    if medley.0.is_some() {
        return Err(ProgramError::AlreadyInProgram);
    }

    let position: i32 = sqlx::query_scalar(NEXT_UNASSIGNED_POSITION)
        .bind(medley.1)
        .fetch_one(&mut *transaction)
        .await?;
    sqlx::query("UPDATE wishlist_medleys SET program_position = $1, round_id = NULL WHERE id = $2")
        .bind(position)
        .bind(medley_id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query(
        "DELETE FROM wishlist_feedback WHERE wishlist_item_id IN
            (SELECT wishlist_item_id FROM wishlist_medley_items WHERE medley_id = $1)",
    )
    .bind(medley_id)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(())
}
