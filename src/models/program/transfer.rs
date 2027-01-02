use super::{ProgramError, next_unassigned_position};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

pub async fn move_song(pool: &PgPool, item_id: Uuid) -> Result<(), ProgramError> {
    crate::models::retry_write(|| async {
        let mut transaction = crate::models::begin_serializable(pool).await?;
        move_song_on(&mut transaction, item_id).await?;
        transaction.commit().await?;
        Ok(())
    })
    .await
}

pub(crate) async fn move_song_on(
    connection: &mut PgConnection,
    item_id: Uuid,
) -> Result<(), ProgramError> {
    let song = sqlx::query_as::<_, (Option<i32>, Option<Uuid>, String)>(
        "SELECT program_position, song_category_id, status FROM wishlist_items WHERE id = $1",
    )
    .bind(item_id)
    .fetch_optional(&mut *connection)
    .await?
    .ok_or(ProgramError::NotFound)?;
    if song.0.is_some() {
        return Err(ProgramError::AlreadyInProgram);
    }
    let in_medley: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM wishlist_medley_items WHERE wishlist_item_id = $1)",
    )
    .bind(item_id)
    .fetch_one(&mut *connection)
    .await?;
    if in_medley {
        return Err(ProgramError::SongInMedley);
    }
    if song.2 == "rejected" {
        return Err(ProgramError::Rejected);
    }
    if crate::models::discussion::has_open_threads(
        &mut *connection,
        crate::models::ProgramEntryRef::Song(item_id),
    )
    .await?
    {
        return Err(ProgramError::OpenThreads);
    }

    let position = next_unassigned_position(connection, song.1).await?;
    let updated = sqlx::query(
        "UPDATE wishlist_items SET program_position = $1, round_id = NULL, plan_only = FALSE
         WHERE id = $2 AND program_position IS NULL",
    )
    .bind(position)
    .bind(item_id)
    .execute(&mut *connection)
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(ProgramError::AlreadyInProgram);
    }
    sqlx::query("DELETE FROM wishlist_feedback WHERE wishlist_item_id = $1")
        .bind(item_id)
        .execute(&mut *connection)
        .await?;
    Ok(())
}

pub async fn move_medley(pool: &PgPool, medley_id: Uuid) -> Result<(), ProgramError> {
    crate::models::retry_write(|| async {
        let mut transaction = crate::models::begin_serializable(pool).await?;
        move_medley_on(&mut transaction, medley_id).await?;
        transaction.commit().await?;
        Ok(())
    })
    .await
}

pub(crate) async fn move_medley_on(
    connection: &mut PgConnection,
    medley_id: Uuid,
) -> Result<(), ProgramError> {
    let medley = sqlx::query_as::<_, (Option<i32>, Option<Uuid>, String)>(
        "SELECT program_position, song_category_id, status FROM wishlist_medleys WHERE id = $1",
    )
    .bind(medley_id)
    .fetch_optional(&mut *connection)
    .await?
    .ok_or(ProgramError::NotFound)?;
    if medley.0.is_some() {
        return Err(ProgramError::AlreadyInProgram);
    }
    if medley.2 == "rejected" {
        return Err(ProgramError::Rejected);
    }
    if crate::models::discussion::has_open_threads(
        &mut *connection,
        crate::models::ProgramEntryRef::Medley(medley_id),
    )
    .await?
    {
        return Err(ProgramError::OpenThreads);
    }
    let song_ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT wishlist_item_id FROM wishlist_medley_items WHERE medley_id = $1",
    )
    .bind(medley_id)
    .fetch_all(&mut *connection)
    .await?;
    for song_id in song_ids {
        if crate::models::discussion::has_open_threads(
            &mut *connection,
            crate::models::ProgramEntryRef::Song(song_id),
        )
        .await?
        {
            return Err(ProgramError::OpenThreads);
        }
    }

    let position = next_unassigned_position(connection, medley.1).await?;
    let updated = sqlx::query(
        "UPDATE wishlist_medleys SET program_position = $1, round_id = NULL
         WHERE id = $2 AND program_position IS NULL",
    )
    .bind(position)
    .bind(medley_id)
    .execute(&mut *connection)
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(ProgramError::AlreadyInProgram);
    }
    sqlx::query(
        "DELETE FROM wishlist_feedback WHERE wishlist_item_id IN
            (SELECT wishlist_item_id FROM wishlist_medley_items WHERE medley_id = $1)",
    )
    .bind(medley_id)
    .execute(&mut *connection)
    .await?;
    Ok(())
}
