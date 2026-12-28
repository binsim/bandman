use super::plan::{
    PlanEntry, PlanError, PlanSection, compact_section, is_retryable_write, rewrite_positions,
    section_ids, validate_note,
};
use super::program::ProgramEntryRef;
use super::wishlist::{self, map_wishlist_unique_violation};
use sqlx::{PgConnection, PgPool};

use uuid::Uuid;

pub async fn add_entry(
    pool: &PgPool,
    entry: ProgramEntryRef,
    section: PlanSection,
) -> Result<PlanEntry, PlanError> {
    retry_position_conflict(|| add_entry_once(pool, entry, section)).await
}

async fn add_entry_once(
    pool: &PgPool,
    entry: ProgramEntryRef,
    section: PlanSection,
) -> Result<PlanEntry, PlanError> {
    let mut transaction = crate::models::begin_serializable(pool).await?;
    let (wishlist_item_id, medley_id) = match entry {
        ProgramEntryRef::Song(id) => {
            let row: Option<(Uuid, bool)> = sqlx::query_as(
                "SELECT id, EXISTS (
                    SELECT 1 FROM wishlist_medley_items WHERE wishlist_item_id = wishlist_items.id
                 ) FROM wishlist_items WHERE id = $1",
            )
            .bind(id)
            .fetch_optional(&mut *transaction)
            .await?;
            let Some((_, in_medley)) = row else {
                return Err(PlanError::NotFound);
            };
            if in_medley {
                return Err(PlanError::SongInMedley);
            }
            (Some(id), None)
        }
        ProgramEntryRef::Medley(id) => {
            let exists: Option<Uuid> =
                sqlx::query_scalar("SELECT id FROM wishlist_medleys WHERE id = $1")
                    .bind(id)
                    .fetch_optional(&mut *transaction)
                    .await?;
            if exists.is_none() {
                return Err(PlanError::NotFound);
            }
            (None, Some(id))
        }
    };
    let position = next_position(&mut transaction, section).await?;
    let inserted = insert_plan_entry(
        &mut transaction,
        wishlist_item_id,
        medley_id,
        section,
        position,
    )
    .await?;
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
    let title = wishlist::validate_title(title)?;
    let artist = wishlist::validate_artist(artist)?;
    let link = wishlist::validate_link(link)?;
    retry_position_conflict(|| {
        add_special_once(
            pool,
            &title,
            artist.as_deref(),
            link.as_deref(),
            section,
            member_id,
            member_name,
        )
    })
    .await
}

async fn add_special_once(
    pool: &PgPool,
    title: &str,
    artist: Option<&str>,
    link: Option<&str>,
    section: PlanSection,
    member_id: Uuid,
    member_name: &str,
) -> Result<PlanEntry, PlanError> {
    let mut transaction = crate::models::begin_serializable(pool).await?;
    let song_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO wishlist_items
            (id, title, artist, link, category, proposed_by, proposed_by_name, plan_only)
         VALUES ($1, $2, $3, $4, 'song', $5, $6, TRUE)",
    )
    .bind(song_id)
    .bind(title)
    .bind(artist)
    .bind(link)
    .bind(member_id)
    .bind(member_name)
    .execute(&mut *transaction)
    .await
    .map_err(map_wishlist_unique_violation)?;
    let position = next_position(&mut transaction, section).await?;
    let inserted =
        insert_plan_entry(&mut transaction, Some(song_id), None, section, position).await?;
    transaction.commit().await?;
    Ok(inserted)
}

pub async fn move_entry(
    pool: &PgPool,
    entry_id: Uuid,
    section: PlanSection,
    index: i32,
) -> Result<(), PlanError> {
    retry_position_conflict(|| move_entry_once(pool, entry_id, section, index)).await
}

async fn move_entry_once(
    pool: &PgPool,
    entry_id: Uuid,
    section: PlanSection,
    index: i32,
) -> Result<(), PlanError> {
    let mut transaction = crate::models::begin_serializable(pool).await?;
    let current =
        sqlx::query_as::<_, (String,)>("SELECT section FROM rehearsal_plan_entries WHERE id = $1")
            .bind(entry_id)
            .fetch_optional(&mut *transaction)
            .await?
            .ok_or(PlanError::NotFound)?;
    let from = current
        .0
        .parse::<PlanSection>()
        .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;

    let mut target_ids = section_ids(&mut transaction, section.as_str()).await?;
    target_ids.retain(|id| *id != entry_id);
    let index = index.max(0) as usize;
    let index = index.min(target_ids.len());
    target_ids.insert(index, entry_id);

    sqlx::query("UPDATE rehearsal_plan_entries SET section = $1 WHERE id = $2")
        .bind(section.as_str())
        .bind(entry_id)
        .execute(&mut *transaction)
        .await?;
    rewrite_positions(&mut transaction, &target_ids).await?;
    if from != section {
        compact_section(&mut transaction, from.as_str()).await?;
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

async fn insert_plan_entry(
    connection: &mut PgConnection,
    wishlist_item_id: Option<Uuid>,
    medley_id: Option<Uuid>,
    section: PlanSection,
    position: i32,
) -> Result<PlanEntry, PlanError> {
    sqlx::query_as::<_, PlanEntry>(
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
    .fetch_one(connection)
    .await
    .map_err(map_unique_violation)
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

async fn retry_position_conflict<T, F, Fut>(operation: F) -> Result<T, PlanError>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, PlanError>>,
{
    crate::models::retry_on_conflict(operation, is_retryable_write, || {
        PlanError::Database(sqlx::Error::Protocol("plan position stayed busy".into()))
    })
    .await
}

fn map_unique_violation(error: sqlx::Error) -> PlanError {
    if error.as_database_error().is_some_and(|database| {
        database.is_unique_violation() && !crate::models::is_write_conflict(&error)
    }) {
        PlanError::AlreadyOnPlan
    } else {
        PlanError::Database(error)
    }
}
