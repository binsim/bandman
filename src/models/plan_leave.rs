use super::plan::{
    PlanEntry, PlanError, compact_section, compact_sections, sections_for_catalog_delete,
};
use super::program::{self, ProgramEntryRef, ProgramError};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

pub async fn remove_entry(pool: &PgPool, entry_id: Uuid) -> Result<(), PlanError> {
    let Some(entry) = load_entry(pool, entry_id).await? else {
        return Ok(());
    };
    if song_is_plan_only(pool, entry.kind).await? {
        return Err(PlanError::PlanOnlySong);
    }
    crate::models::retry_write(|| async {
        let mut transaction = crate::models::begin_serializable(pool).await?;
        delete_plan_entry_on(&mut transaction, entry.id).await?;
        transaction.commit().await?;
        Ok(())
    })
    .await
}

/// Deletes a plan-only song or moves it into the program, then removes it from the plan.
pub async fn dispose_plan_item(
    pool: &PgPool,
    song_id: Uuid,
    delete_song: bool,
) -> Result<(), PlanError> {
    crate::models::retry_write(|| async {
        let mut transaction = crate::models::begin_serializable(pool).await?;
        let flags: Option<(bool, Option<i32>)> =
            sqlx::query_as("SELECT plan_only, program_position FROM wishlist_items WHERE id = $1")
                .bind(song_id)
                .fetch_optional(&mut *transaction)
                .await?;
        let Some((plan_only, program_position)) = flags else {
            return if delete_song {
                Ok(())
            } else {
                Err(PlanError::NotFound)
            };
        };
        let entry = load_song_entry(&mut transaction, song_id).await?;

        if delete_song {
            if plan_only {
                let sections =
                    sections_for_catalog_delete(&mut transaction, Some(song_id), None).await?;
                sqlx::query("DELETE FROM wishlist_items WHERE id = $1 AND plan_only")
                    .bind(song_id)
                    .execute(&mut *transaction)
                    .await?;
                compact_sections(&mut transaction, sections).await?;
                transaction.commit().await?;
                return Ok(());
            }
            if let Some(entry) = entry {
                delete_plan_entry_on(&mut transaction, entry.id).await?;
            }
            transaction.commit().await?;
            return Ok(());
        }

        if !plan_only && program_position.is_none() {
            return Err(PlanError::NotFound);
        }
        if program_position.is_none() {
            match program::move_song_on(&mut transaction, song_id).await {
                Ok(()) | Err(ProgramError::AlreadyInProgram) => {}
                Err(error) => return Err(error.into()),
            }
        }
        if let Some(entry) = entry {
            delete_plan_entry_on(&mut transaction, entry.id).await?;
        } else if plan_only {
            return Err(PlanError::NotFound);
        }
        transaction.commit().await?;
        Ok(())
    })
    .await
}

/// Marks a plan entry as done. Wishlist songs and medleys move into the program.
pub async fn finish_entry(pool: &PgPool, entry_id: Uuid) -> Result<(), PlanError> {
    let Some(entry) = load_entry(pool, entry_id).await? else {
        return Ok(());
    };
    if song_is_plan_only(pool, entry.kind).await? {
        return Err(PlanError::PlanOnlySong);
    }
    if entry.section != super::plan::PlanSection::Repeat {
        return Err(PlanError::NotFound);
    }
    crate::models::retry_write(|| async {
        let mut transaction = crate::models::begin_serializable(pool).await?;
        match entry.kind {
            ProgramEntryRef::Song(id) => match program::move_song_on(&mut transaction, id).await {
                Ok(()) | Err(ProgramError::AlreadyInProgram) => {}
                Err(error) => return Err(error.into()),
            },
            ProgramEntryRef::Medley(id) => {
                match program::move_medley_on(&mut transaction, id).await {
                    Ok(()) | Err(ProgramError::AlreadyInProgram) => {}
                    Err(error) => return Err(error.into()),
                }
            }
        }
        delete_plan_entry_on(&mut transaction, entry.id).await?;
        transaction.commit().await?;
        Ok(())
    })
    .await
}

async fn delete_plan_entry_on(
    connection: &mut PgConnection,
    entry_id: Uuid,
) -> Result<(), PlanError> {
    let section: Option<String> =
        sqlx::query_scalar("SELECT section FROM rehearsal_plan_entries WHERE id = $1")
            .bind(entry_id)
            .fetch_optional(&mut *connection)
            .await?;
    let Some(section) = section else {
        return Ok(());
    };
    sqlx::query("DELETE FROM rehearsal_plan_entries WHERE id = $1")
        .bind(entry_id)
        .execute(&mut *connection)
        .await?;
    compact_section(connection, &section).await?;
    Ok(())
}

async fn load_entry(pool: &PgPool, entry_id: Uuid) -> Result<Option<PlanEntry>, PlanError> {
    Ok(sqlx::query_as::<_, PlanEntry>(
        "SELECT id, wishlist_item_id, medley_id, section, position, note
         FROM rehearsal_plan_entries WHERE id = $1",
    )
    .bind(entry_id)
    .fetch_optional(pool)
    .await?)
}

async fn load_song_entry(
    connection: &mut PgConnection,
    song_id: Uuid,
) -> Result<Option<PlanEntry>, PlanError> {
    Ok(sqlx::query_as::<_, PlanEntry>(
        "SELECT id, wishlist_item_id, medley_id, section, position, note
         FROM rehearsal_plan_entries WHERE wishlist_item_id = $1",
    )
    .bind(song_id)
    .fetch_optional(connection)
    .await?)
}

async fn song_is_plan_only(pool: &PgPool, kind: ProgramEntryRef) -> Result<bool, PlanError> {
    let ProgramEntryRef::Song(song_id) = kind else {
        return Ok(false);
    };
    crate::models::WishlistItem::is_plan_only(pool, song_id)
        .await
        .map_err(Into::into)
}
