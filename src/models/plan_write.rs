use super::plan::{
    PlanEntry, PlanError, PlanSection, validate_artist, validate_link, validate_note,
    validate_title,
};
use super::program::{self, ProgramEntryRef, ProgramError};
use super::wishlist::{WishlistCategory, WishlistItem, WishlistSongDetails};
use sqlx::{PgConnection, PgPool};

use uuid::Uuid;

pub async fn add_entry(
    pool: &PgPool,
    entry: ProgramEntryRef,
    section: PlanSection,
) -> Result<PlanEntry, PlanError> {
    let mut transaction = pool.begin().await?;
    match entry {
        ProgramEntryRef::Song(id) => {
            let exists: Option<Uuid> =
                sqlx::query_scalar("SELECT id FROM wishlist_items WHERE id = $1 FOR UPDATE")
                    .bind(id)
                    .fetch_optional(&mut *transaction)
                    .await?;
            if exists.is_none() {
                return Err(PlanError::NotFound);
            }
            let in_medley: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM wishlist_medley_items WHERE wishlist_item_id = $1)",
            )
            .bind(id)
            .fetch_one(&mut *transaction)
            .await?;
            if in_medley {
                return Err(PlanError::SongInMedley);
            }
        }
        ProgramEntryRef::Medley(id) => {
            let exists: Option<Uuid> =
                sqlx::query_scalar("SELECT id FROM wishlist_medleys WHERE id = $1 FOR UPDATE")
                    .bind(id)
                    .fetch_optional(&mut *transaction)
                    .await?;
            if exists.is_none() {
                return Err(PlanError::NotFound);
            }
        }
    }

    let (wishlist_item_id, medley_id) = match entry {
        ProgramEntryRef::Song(id) => (Some(id), None),
        ProgramEntryRef::Medley(id) => (None, Some(id)),
    };
    let position = next_position(&mut transaction, section).await?;
    let inserted = sqlx::query_as::<_, PlanEntry>(
        "INSERT INTO rehearsal_plan_entries
            (id, wishlist_item_id, medley_id, section, position)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id, wishlist_item_id, medley_id, section, position, note",
    )
    .bind(Uuid::new_v4())
    .bind(wishlist_item_id)
    .bind(medley_id)
    .bind(section.as_str())
    .bind(position)
    .fetch_one(&mut *transaction)
    .await
    .map_err(map_unique_violation)?;
    transaction.commit().await?;
    Ok(inserted)
}

pub async fn add_special(
    pool: &PgPool,
    title: &str,
    artist: Option<&str>,
    link: Option<&str>,
    section: PlanSection,
    member_id: Uuid,
    member_name: &str,
) -> Result<PlanEntry, PlanError> {
    let title = validate_title(title)?;
    let artist = validate_artist(artist)?;
    let link = validate_link(link)?;
    let item = WishlistItem::create_with_music_details(
        pool,
        WishlistSongDetails {
            title: &title,
            artist: artist.as_deref(),
            link: link.as_deref(),
            link_title: None,
            tempo: None,
            musical_key: None,
        },
        &[],
        WishlistCategory::Song,
        member_id,
        member_name,
    )
    .await
    .map_err(|error| match error {
        super::wishlist::WishlistError::DuplicateSong => PlanError::DuplicateSong,
        other => PlanError::Wishlist(other),
    })?;
    sqlx::query("UPDATE wishlist_items SET plan_only = TRUE WHERE id = $1")
        .bind(item.id)
        .execute(pool)
        .await?;
    match add_entry(pool, ProgramEntryRef::Song(item.id), section).await {
        Ok(entry) => Ok(entry),
        Err(error) => {
            let _ = sqlx::query("DELETE FROM wishlist_items WHERE id = $1")
                .bind(item.id)
                .execute(pool)
                .await;
            Err(error)
        }
    }
}

pub async fn move_entry(
    pool: &PgPool,
    entry_id: Uuid,
    section: PlanSection,
    index: i32,
) -> Result<(), PlanError> {
    let mut transaction = pool.begin().await?;
    let current = sqlx::query_as::<_, (String,)>(
        "SELECT section FROM rehearsal_plan_entries WHERE id = $1 FOR UPDATE",
    )
    .bind(entry_id)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(PlanError::NotFound)?;
    let from = current
        .0
        .parse::<PlanSection>()
        .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;

    let mut target_ids = section_ids(&mut transaction, section).await?;
    target_ids.retain(|id| *id != entry_id);
    let index = index.max(0) as usize;
    let index = index.min(target_ids.len());
    target_ids.insert(index, entry_id);

    sqlx::query("UPDATE rehearsal_plan_entries SET section = $1 WHERE id = $2")
        .bind(section.as_str())
        .bind(entry_id)
        .execute(&mut *transaction)
        .await?;
    write_positions(&mut transaction, &target_ids).await?;
    if from != section {
        let source_ids = section_ids(&mut transaction, from).await?;
        write_positions(&mut transaction, &source_ids).await?;
    }
    transaction.commit().await?;
    Ok(())
}

pub async fn set_entry_note(
    pool: &PgPool,
    entry_id: Uuid,
    note: Option<&str>,
) -> Result<(), PlanError> {
    let note = validate_note(note, 500)?;
    let updated = sqlx::query("UPDATE rehearsal_plan_entries SET note = $1 WHERE id = $2")
        .bind(note)
        .bind(entry_id)
        .execute(pool)
        .await?
        .rows_affected();
    if updated == 0 {
        return Err(PlanError::NotFound);
    }
    Ok(())
}

pub async fn remove_entry(pool: &PgPool, entry_id: Uuid) -> Result<(), PlanError> {
    if plan_only_song_id(pool, entry_id).await?.is_some() {
        return Err(PlanError::PlanOnlySong);
    }
    let deleted = sqlx::query("DELETE FROM rehearsal_plan_entries WHERE id = $1")
        .bind(entry_id)
        .execute(pool)
        .await?
        .rows_affected();
    if deleted == 0 {
        return Err(PlanError::NotFound);
    }
    Ok(())
}

/// Deletes a plan-only song or moves it into the program, then removes it from the plan.
pub async fn dispose_plan_song(
    pool: &PgPool,
    entry_id: Uuid,
    delete_song: bool,
) -> Result<(), PlanError> {
    let Some(song_id) = plan_only_song_id(pool, entry_id).await? else {
        return Err(PlanError::NotFound);
    };
    if delete_song {
        sqlx::query("DELETE FROM wishlist_items WHERE id = $1 AND plan_only")
            .bind(song_id)
            .execute(pool)
            .await?;
        return Ok(());
    }
    move_catalog_to_program(pool, ProgramEntryRef::Song(song_id)).await?;
    sqlx::query("DELETE FROM rehearsal_plan_entries WHERE id = $1")
        .bind(entry_id)
        .execute(pool)
        .await?;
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

async fn plan_only_song_id(pool: &PgPool, entry_id: Uuid) -> Result<Option<Uuid>, PlanError> {
    let entry = load_entry(pool, entry_id).await?;
    let ProgramEntryRef::Song(song_id) = entry.kind else {
        return Ok(None);
    };
    let plan_only: Option<bool> =
        sqlx::query_scalar("SELECT plan_only FROM wishlist_items WHERE id = $1")
            .bind(song_id)
            .fetch_optional(pool)
            .await?;
    Ok(plan_only.filter(|plan_only| *plan_only).map(|_| song_id))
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

/// Moves a planned song or medley into the program and keeps it on the plan.
pub async fn add_to_program(pool: &PgPool, entry_id: Uuid) -> Result<(), PlanError> {
    move_catalog_to_program(pool, load_entry(pool, entry_id).await?.kind).await
}

/// Marks a plan entry as done. Wishlist songs and medleys move into the program.
pub async fn finish_entry(pool: &PgPool, entry_id: Uuid) -> Result<(), PlanError> {
    if plan_only_song_id(pool, entry_id).await?.is_some() {
        return Err(PlanError::PlanOnlySong);
    }
    let entry = load_entry(pool, entry_id).await?;
    if entry_in_wishlist(pool, entry.kind).await? {
        move_catalog_to_program(pool, entry.kind).await?;
    }
    sqlx::query("DELETE FROM rehearsal_plan_entries WHERE id = $1")
        .bind(entry_id)
        .execute(pool)
        .await?;
    Ok(())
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

async fn next_position(
    connection: &mut PgConnection,
    section: PlanSection,
) -> Result<i32, PlanError> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM rehearsal_plan_entries WHERE section = $1",
    )
    .bind(section.as_str())
    .fetch_one(connection)
    .await?)
}

async fn section_ids(
    connection: &mut PgConnection,
    section: PlanSection,
) -> Result<Vec<Uuid>, PlanError> {
    Ok(sqlx::query_scalar(
        "SELECT id FROM rehearsal_plan_entries WHERE section = $1 ORDER BY position, id FOR UPDATE",
    )
    .bind(section.as_str())
    .fetch_all(connection)
    .await?)
}

async fn write_positions(connection: &mut PgConnection, ids: &[Uuid]) -> Result<(), PlanError> {
    for (position, id) in ids.iter().enumerate() {
        sqlx::query("UPDATE rehearsal_plan_entries SET position = $1 WHERE id = $2")
            .bind(position as i32)
            .bind(id)
            .execute(&mut *connection)
            .await?;
    }
    Ok(())
}

fn map_unique_violation(error: sqlx::Error) -> PlanError {
    if error
        .as_database_error()
        .is_some_and(|database| database.is_unique_violation())
    {
        PlanError::AlreadyOnPlan
    } else {
        PlanError::Database(error)
    }
}
