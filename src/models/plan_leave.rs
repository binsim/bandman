use super::plan::{PlanEntry, PlanError, compact_section};
use super::program::{self, ProgramEntryRef, ProgramError};
use sqlx::PgPool;
use uuid::Uuid;

pub async fn remove_entry(pool: &PgPool, entry_id: Uuid) -> Result<(), PlanError> {
    let entry = require_catalog_entry(pool, entry_id).await?;
    delete_plan_entry(pool, entry.id, entry.section).await
}

/// Deletes a plan-only song or moves it into the program, then removes it from the plan.
pub async fn dispose_plan_song(
    pool: &PgPool,
    entry_id: Uuid,
    delete_song: bool,
) -> Result<(), PlanError> {
    let entry = load_entry(pool, entry_id).await?;
    dispose_loaded_song(pool, entry, delete_song).await
}

pub async fn dispose_plan_item(
    pool: &PgPool,
    song_id: Uuid,
    delete_song: bool,
) -> Result<(), PlanError> {
    let entry_id: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM rehearsal_plan_entries WHERE wishlist_item_id = $1")
            .bind(song_id)
            .fetch_optional(pool)
            .await?;
    let Some(entry_id) = entry_id else {
        return Err(PlanError::NotFound);
    };
    dispose_plan_song(pool, entry_id, delete_song).await
}

/// Marks a plan entry as done. Wishlist songs and medleys move into the program.
pub async fn finish_entry(pool: &PgPool, entry_id: Uuid) -> Result<(), PlanError> {
    let entry = require_catalog_entry(pool, entry_id).await?;
    if entry_in_wishlist(pool, entry.kind).await? {
        move_catalog_to_program(pool, entry.kind).await?;
    }
    delete_plan_entry(pool, entry.id, entry.section).await
}

async fn dispose_loaded_song(
    pool: &PgPool,
    entry: PlanEntry,
    delete_song: bool,
) -> Result<(), PlanError> {
    let ProgramEntryRef::Song(song_id) = entry.kind else {
        return Err(PlanError::NotFound);
    };
    let flags: Option<(bool, Option<i32>)> =
        sqlx::query_as("SELECT plan_only, program_position FROM wishlist_items WHERE id = $1")
            .bind(song_id)
            .fetch_optional(pool)
            .await?;
    let Some((plan_only, program_position)) = flags else {
        return Err(PlanError::NotFound);
    };
    if delete_song {
        if !plan_only {
            return Err(PlanError::NotFound);
        }
        let deleted = sqlx::query("DELETE FROM wishlist_items WHERE id = $1 AND plan_only")
            .bind(song_id)
            .execute(pool)
            .await?
            .rows_affected();
        if deleted == 0 {
            return Err(PlanError::NotFound);
        }
        compact_pool(pool, entry.section).await?;
        return Ok(());
    }
    if plan_only {
        move_catalog_to_program(pool, ProgramEntryRef::Song(song_id)).await?;
    } else if program_position.is_none() {
        return Err(PlanError::NotFound);
    }
    delete_plan_entry(pool, entry.id, entry.section).await
}

async fn delete_plan_entry(
    pool: &PgPool,
    entry_id: Uuid,
    section: super::plan::PlanSection,
) -> Result<(), PlanError> {
    let mut transaction = pool.begin().await?;
    let deleted = sqlx::query("DELETE FROM rehearsal_plan_entries WHERE id = $1")
        .bind(entry_id)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
    if deleted == 0 {
        return Err(PlanError::NotFound);
    }
    compact_section(&mut transaction, section.as_str()).await?;
    transaction.commit().await?;
    Ok(())
}

async fn compact_pool(pool: &PgPool, section: super::plan::PlanSection) -> Result<(), PlanError> {
    let mut transaction = pool.begin().await?;
    compact_section(&mut transaction, section.as_str()).await?;
    transaction.commit().await?;
    Ok(())
}

async fn load_entry(pool: &PgPool, entry_id: Uuid) -> Result<PlanEntry, PlanError> {
    sqlx::query_as::<_, PlanEntry>(
        "SELECT id, wishlist_item_id, medley_id, section, position, note
         FROM rehearsal_plan_entries WHERE id = $1",
    )
    .bind(entry_id)
    .fetch_optional(pool)
    .await?
    .ok_or(PlanError::NotFound)
}

async fn require_catalog_entry(pool: &PgPool, entry_id: Uuid) -> Result<PlanEntry, PlanError> {
    let entry = load_entry(pool, entry_id).await?;
    if song_is_plan_only(pool, entry.kind).await? {
        return Err(PlanError::PlanOnlySong);
    }
    Ok(entry)
}

async fn song_is_plan_only(pool: &PgPool, kind: ProgramEntryRef) -> Result<bool, PlanError> {
    let ProgramEntryRef::Song(song_id) = kind else {
        return Ok(false);
    };
    let plan_only: Option<bool> =
        sqlx::query_scalar("SELECT plan_only FROM wishlist_items WHERE id = $1")
            .bind(song_id)
            .fetch_optional(pool)
            .await?;
    Ok(plan_only.unwrap_or(false))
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

async fn entry_in_wishlist(pool: &PgPool, entry: ProgramEntryRef) -> Result<bool, PlanError> {
    match entry {
        ProgramEntryRef::Song(id) => {
            let row: Option<(Option<i32>, bool)> = sqlx::query_as(
                "SELECT program_position, plan_only FROM wishlist_items WHERE id = $1",
            )
            .bind(id)
            .fetch_optional(pool)
            .await?;
            Ok(row.is_some_and(|(position, plan_only)| position.is_none() && !plan_only))
        }
        ProgramEntryRef::Medley(id) => {
            let position: Option<Option<i32>> =
                sqlx::query_scalar("SELECT program_position FROM wishlist_medleys WHERE id = $1")
                    .bind(id)
                    .fetch_optional(pool)
                    .await?;
            Ok(position.is_some_and(|position| position.is_none()))
        }
    }
}
