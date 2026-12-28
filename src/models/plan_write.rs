use super::plan::{PlanEntry, PlanError, PlanSection, validate_note};
use super::program::ProgramEntryRef;
use super::wishlist::{self, WishlistError};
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
    let title = wishlist::validate_title(title).map_err(map_song_fields)?;
    let artist = wishlist::validate_artist(artist).map_err(map_song_fields)?;
    let link = wishlist::validate_link(link).map_err(map_song_fields)?;
    let mut transaction = pool.begin().await?;
    let existing: bool = sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM wishlist_items
            WHERE lower(btrim(title)) = lower($1)
              AND lower(btrim(coalesce(artist, ''))) = lower($2)
        )",
    )
    .bind(&title)
    .bind(artist.as_deref().unwrap_or_default())
    .fetch_one(&mut *transaction)
    .await?;
    if existing {
        return Err(PlanError::DuplicateSong);
    }
    let song_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO wishlist_items
            (id, title, artist, link, category, proposed_by, proposed_by_name, plan_only)
         VALUES ($1, $2, $3, $4, 'song', $5, $6, TRUE)",
    )
    .bind(song_id)
    .bind(&title)
    .bind(&artist)
    .bind(&link)
    .bind(member_id)
    .bind(member_name)
    .execute(&mut *transaction)
    .await
    .map_err(|error| {
        if error
            .as_database_error()
            .is_some_and(|database| database.is_unique_violation())
        {
            PlanError::DuplicateSong
        } else {
            PlanError::Database(error)
        }
    })?;
    let position = next_position(&mut transaction, section).await?;
    let inserted = sqlx::query_as::<_, PlanEntry>(
        "INSERT INTO rehearsal_plan_entries
            (id, wishlist_item_id, medley_id, section, position)
         VALUES ($1, $2, NULL, $3, $4)
         RETURNING id, wishlist_item_id, medley_id, section, position, note",
    )
    .bind(Uuid::new_v4())
    .bind(song_id)
    .bind(section.as_str())
    .bind(position)
    .fetch_one(&mut *transaction)
    .await
    .map_err(map_unique_violation)?;
    transaction.commit().await?;
    Ok(inserted)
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

fn map_song_fields(error: WishlistError) -> PlanError {
    match error {
        WishlistError::InvalidTitle => PlanError::InvalidTitle,
        WishlistError::InvalidArtist => PlanError::InvalidArtist,
        WishlistError::InvalidLink => PlanError::InvalidLink,
        WishlistError::DuplicateSong => PlanError::DuplicateSong,
        other => PlanError::Wishlist(other),
    }
}

async fn next_position(
    connection: &mut PgConnection,
    section: PlanSection,
) -> Result<i32, PlanError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(format!("plan-section-{}", section.as_str()))
        .execute(&mut *connection)
        .await?;
    sqlx::query(
        "SELECT id FROM rehearsal_plan_entries WHERE section = $1 ORDER BY position, id FOR UPDATE",
    )
    .bind(section.as_str())
    .execute(&mut *connection)
    .await?;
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
