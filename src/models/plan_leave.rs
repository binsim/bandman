use super::plan::{
    PlanEntry, PlanError, compact_section, compact_sections, lock_plan_board,
    sections_for_catalog_delete,
};
use super::program::{self, ProgramEntryRef, ProgramError};
use sqlx::{FromRow, PgPool, Row};
use uuid::Uuid;

pub async fn remove_entry(pool: &PgPool, entry_id: Uuid) -> Result<(), PlanError> {
    let Some(entry) = load_entry_optional(pool, entry_id).await? else {
        return Ok(());
    };
    if song_is_plan_only(pool, entry.kind).await? {
        return Err(PlanError::PlanOnlySong);
    }
    delete_plan_entry(pool, entry.id).await
}

/// Deletes a plan-only song or moves it into the program, then removes it from the plan.
pub async fn dispose_plan_item(
    pool: &PgPool,
    song_id: Uuid,
    delete_song: bool,
) -> Result<(), PlanError> {
    let Some((entry, plan_only)) = load_song_entry(pool, song_id).await? else {
        return dispose_already_done(pool, song_id, delete_song).await;
    };
    if !plan_only {
        return Err(PlanError::NotFound);
    }
    if delete_song {
        let mut transaction = pool.begin().await?;
        sqlx::query("SELECT id FROM wishlist_items WHERE id = $1 FOR UPDATE")
            .bind(song_id)
            .execute(&mut *transaction)
            .await?;
        let sections = sections_for_catalog_delete(&mut transaction, Some(song_id), None).await?;
        let deleted = sqlx::query("DELETE FROM wishlist_items WHERE id = $1 AND plan_only")
            .bind(song_id)
            .execute(&mut *transaction)
            .await?
            .rows_affected();
        if deleted == 0 {
            return dispose_already_done(pool, song_id, true).await;
        }
        compact_sections(&mut transaction, sections).await?;
        transaction.commit().await?;
        return Ok(());
    }
    move_catalog_to_program(pool, ProgramEntryRef::Song(song_id)).await?;
    delete_plan_entry(pool, entry.id).await
}

/// Marks a plan entry as done. Wishlist songs and medleys move into the program.
pub async fn finish_entry(pool: &PgPool, entry_id: Uuid) -> Result<(), PlanError> {
    let Some(entry) = load_entry_optional(pool, entry_id).await? else {
        return Ok(());
    };
    if song_is_plan_only(pool, entry.kind).await? {
        return Err(PlanError::PlanOnlySong);
    }
    if entry.section != super::plan::PlanSection::Repeat {
        return Err(PlanError::NotFound);
    }
    move_catalog_to_program(pool, entry.kind).await?;
    delete_plan_entry(pool, entry.id).await
}

async fn dispose_already_done(
    pool: &PgPool,
    song_id: Uuid,
    delete_song: bool,
) -> Result<(), PlanError> {
    let flags: Option<(bool, Option<i32>)> =
        sqlx::query_as("SELECT plan_only, program_position FROM wishlist_items WHERE id = $1")
            .bind(song_id)
            .fetch_optional(pool)
            .await?;
    match (delete_song, flags) {
        (true, None) => Ok(()),
        (false, Some((false, Some(_)))) => Ok(()),
        _ => Err(PlanError::NotFound),
    }
}

async fn delete_plan_entry(pool: &PgPool, entry_id: Uuid) -> Result<(), PlanError> {
    let mut transaction = pool.begin().await?;
    lock_plan_board(&mut transaction).await?;
    let section: Option<String> =
        sqlx::query_scalar("SELECT section FROM rehearsal_plan_entries WHERE id = $1 FOR UPDATE")
            .bind(entry_id)
            .fetch_optional(&mut *transaction)
            .await?;
    let Some(section) = section else {
        return Ok(());
    };
    sqlx::query("DELETE FROM rehearsal_plan_entries WHERE id = $1")
        .bind(entry_id)
        .execute(&mut *transaction)
        .await?;
    compact_section(&mut transaction, &section).await?;
    transaction.commit().await?;
    Ok(())
}

async fn load_entry_optional(
    pool: &PgPool,
    entry_id: Uuid,
) -> Result<Option<PlanEntry>, PlanError> {
    Ok(sqlx::query_as::<_, PlanEntry>(
        "SELECT id, wishlist_item_id, medley_id, section, position, note
         FROM rehearsal_plan_entries WHERE id = $1",
    )
    .bind(entry_id)
    .fetch_optional(pool)
    .await?)
}

async fn load_song_entry(
    pool: &PgPool,
    song_id: Uuid,
) -> Result<Option<(PlanEntry, bool)>, PlanError> {
    let Some(row) = sqlx::query(
        "SELECT entry.id, entry.wishlist_item_id, entry.medley_id, entry.section, entry.position,
                entry.note, item.plan_only
         FROM rehearsal_plan_entries AS entry
         JOIN wishlist_items AS item ON item.id = entry.wishlist_item_id
         WHERE entry.wishlist_item_id = $1",
    )
    .bind(song_id)
    .fetch_optional(pool)
    .await?
    else {
        return Ok(None);
    };
    Ok(Some((
        PlanEntry::from_row(&row)?,
        row.try_get("plan_only")?,
    )))
}

async fn song_is_plan_only(pool: &PgPool, kind: ProgramEntryRef) -> Result<bool, PlanError> {
    let ProgramEntryRef::Song(song_id) = kind else {
        return Ok(false);
    };
    crate::models::WishlistItem::is_plan_only(pool, song_id)
        .await
        .map_err(Into::into)
}

async fn move_catalog_to_program(
    pool: &PgPool,
    reference: ProgramEntryRef,
) -> Result<(), PlanError> {
    let moved = match reference {
        ProgramEntryRef::Song(id) => program::move_song(pool, id).await,
        ProgramEntryRef::Medley(id) => program::move_medley(pool, id).await,
    };
    match moved {
        Ok(()) | Err(ProgramError::AlreadyInProgram) => Ok(()),
        Err(error) => Err(error.into()),
    }
}
