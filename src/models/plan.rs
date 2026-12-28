//! Rehearsal plan: songs and medleys in three sections.

use super::program::ProgramEntryRef;
use serde::{Deserialize, Serialize};

#[cfg(feature = "ssr")]
use super::program::{self, ProgramError};
#[cfg(feature = "ssr")]
use super::wishlist::{self, map_wishlist_unique_violation};
#[cfg(feature = "ssr")]
use sqlx::{FromRow, PgConnection, PgPool, Row, postgres::PgRow};
use std::str::FromStr;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanSection {
    Preparing,
    Next,
    Repeat,
}

impl PlanSection {
    pub const ALL: [Self; 3] = [Self::Preparing, Self::Next, Self::Repeat];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Preparing => "preparing",
            Self::Next => "next",
            Self::Repeat => "repeat",
        }
    }
}

impl FromStr for PlanSection {
    type Err = std::io::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "preparing" => Ok(Self::Preparing),
            "next" => Ok(Self::Next),
            "repeat" => Ok(Self::Repeat),
            _ => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("unknown plan section: {value}"),
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanEntry {
    pub id: Uuid,
    pub kind: ProgramEntryRef,
    pub section: PlanSection,
    pub position: i32,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanData {
    pub entries: Vec<PlanEntry>,
    pub catalog: Vec<super::wishlist::WishlistItem>,
}

#[cfg(feature = "ssr")]
#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    #[error("Plan entry not found")]
    NotFound,
    #[error("This song or medley is already on the plan")]
    AlreadyOnPlan,
    #[error("Songs in a medley are planned together with their medley")]
    SongInMedley,
    #[error("This song exists only on the plan")]
    PlanOnlySong,
    #[error(transparent)]
    Wishlist(#[from] super::wishlist::WishlistError),
    #[error("Note must be at most {0} characters")]
    InvalidNote(usize),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Program(#[from] super::program::ProgramError),
}

#[cfg(feature = "ssr")]
impl FromRow<'_, PgRow> for PlanEntry {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let section: String = row.try_get("section")?;
        let section =
            section
                .parse::<PlanSection>()
                .map_err(|error| sqlx::Error::ColumnDecode {
                    index: "section".to_string(),
                    source: Box::new(error),
                })?;
        let wishlist_item_id: Option<Uuid> = row.try_get("wishlist_item_id")?;
        let medley_id: Option<Uuid> = row.try_get("medley_id")?;
        let kind = match (wishlist_item_id, medley_id) {
            (Some(id), None) => ProgramEntryRef::Song(id),
            (None, Some(id)) => ProgramEntryRef::Medley(id),
            _ => {
                return Err(sqlx::Error::Decode(
                    "plan entry must be a song or a medley".into(),
                ));
            }
        };
        Ok(Self {
            id: row.try_get("id")?,
            kind,
            section,
            position: row.try_get("position")?,
            note: row.try_get("note")?,
        })
    }
}

#[cfg(feature = "ssr")]
impl crate::models::WriteConflict for PlanError {
    fn is_write_conflict(&self) -> bool {
        match self {
            Self::Database(error)
            | Self::Program(super::program::ProgramError::Database(error)) => {
                crate::models::is_write_conflict(error)
            }
            _ => false,
        }
    }
}

#[cfg(feature = "ssr")]
pub async fn list(pool: &PgPool) -> Result<Vec<PlanEntry>, PlanError> {
    Ok(sqlx::query_as::<_, PlanEntry>(
        "SELECT id, wishlist_item_id, medley_id, section, position, note
         FROM rehearsal_plan_entries
         ORDER BY CASE section
             WHEN 'preparing' THEN 0
             WHEN 'next' THEN 1
             ELSE 2
         END, position, id",
    )
    .fetch_all(pool)
    .await?)
}

#[cfg(feature = "ssr")]
pub async fn add_entry(
    pool: &PgPool,
    entry: ProgramEntryRef,
    section: PlanSection,
) -> Result<PlanEntry, PlanError> {
    crate::models::retry_write(|| async {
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
    })
    .await
}

#[cfg(feature = "ssr")]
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
    crate::models::retry_write(|| async {
        let mut transaction = crate::models::begin_serializable(pool).await?;
        let song_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO wishlist_items
                (id, title, artist, link, category, proposed_by, proposed_by_name, plan_only)
             VALUES ($1, $2, $3, $4, 'song', $5, $6, TRUE)",
        )
        .bind(song_id)
        .bind(&title)
        .bind(artist.as_deref())
        .bind(link.as_deref())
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
    })
    .await
}

#[cfg(feature = "ssr")]
pub async fn move_entry(
    pool: &PgPool,
    entry_id: Uuid,
    section: PlanSection,
    index: i32,
) -> Result<(), PlanError> {
    crate::models::retry_write(|| async {
        let mut transaction = crate::models::begin_serializable(pool).await?;
        let current = sqlx::query_as::<_, (String,)>(
            "SELECT section FROM rehearsal_plan_entries WHERE id = $1",
        )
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
    })
    .await
}

#[cfg(feature = "ssr")]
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

#[cfg(feature = "ssr")]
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
#[cfg(feature = "ssr")]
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
#[cfg(feature = "ssr")]
pub async fn finish_entry(pool: &PgPool, entry_id: Uuid) -> Result<(), PlanError> {
    let Some(entry) = load_entry(pool, entry_id).await? else {
        return Ok(());
    };
    if song_is_plan_only(pool, entry.kind).await? {
        return Err(PlanError::PlanOnlySong);
    }
    if entry.section != PlanSection::Repeat {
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

/// Removes plan entries for songs that just joined a medley.
#[cfg(feature = "ssr")]
pub(crate) async fn remove_songs(
    connection: &mut PgConnection,
    item_ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    if item_ids.is_empty() {
        return Ok(());
    }
    let sections: Vec<String> = sqlx::query_scalar(
        "DELETE FROM rehearsal_plan_entries WHERE wishlist_item_id = ANY($1) RETURNING section",
    )
    .bind(item_ids)
    .fetch_all(&mut *connection)
    .await?;
    compact_sections(connection, sections).await
}

/// Records plan sections that will disappear with a song or medley delete.
#[cfg(feature = "ssr")]
pub(crate) async fn sections_for_catalog_delete(
    connection: &mut PgConnection,
    song_id: Option<Uuid>,
    medley_id: Option<Uuid>,
) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT DISTINCT section FROM rehearsal_plan_entries
         WHERE ($1::uuid IS NOT NULL AND wishlist_item_id = $1)
            OR ($2::uuid IS NOT NULL AND medley_id = $2)",
    )
    .bind(song_id)
    .bind(medley_id)
    .fetch_all(connection)
    .await
}

#[cfg(feature = "ssr")]
pub(crate) async fn compact_sections(
    connection: &mut PgConnection,
    sections: Vec<String>,
) -> Result<(), sqlx::Error> {
    let mut unique = sections;
    unique.sort();
    unique.dedup();
    for section in unique {
        compact_section(connection, &section).await?;
    }
    Ok(())
}

/// Rewrites one section's positions to 0..n after an entry is removed.
#[cfg(feature = "ssr")]
async fn compact_section(connection: &mut PgConnection, section: &str) -> Result<(), sqlx::Error> {
    let ids = section_ids(connection, section).await?;
    rewrite_positions(connection, &ids).await
}

#[cfg(feature = "ssr")]
async fn section_ids(
    connection: &mut PgConnection,
    section: &str,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM rehearsal_plan_entries WHERE section = $1 ORDER BY position, id",
    )
    .bind(section)
    .fetch_all(connection)
    .await
}

#[cfg(feature = "ssr")]
async fn rewrite_positions(connection: &mut PgConnection, ids: &[Uuid]) -> Result<(), sqlx::Error> {
    for (position, id) in ids.iter().enumerate() {
        sqlx::query(
            "UPDATE rehearsal_plan_entries SET position = $1 WHERE id = $2 AND position <> $1",
        )
        .bind(position as i32)
        .bind(id)
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

#[cfg(feature = "ssr")]
fn validate_note(note: Option<&str>, max: usize) -> Result<Option<String>, PlanError> {
    let Some(note) = note.map(str::trim).filter(|note| !note.is_empty()) else {
        return Ok(None);
    };
    if note.chars().count() > max {
        return Err(PlanError::InvalidNote(max));
    }
    Ok(Some(note.to_string()))
}

#[cfg(feature = "ssr")]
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

#[cfg(feature = "ssr")]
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

#[cfg(feature = "ssr")]
fn map_unique_violation(error: sqlx::Error) -> PlanError {
    if error.as_database_error().is_some_and(|database| {
        database.is_unique_violation() && !crate::models::is_write_conflict(&error)
    }) {
        PlanError::AlreadyOnPlan
    } else {
        PlanError::Database(error)
    }
}

#[cfg(feature = "ssr")]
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

#[cfg(feature = "ssr")]
async fn load_entry(pool: &PgPool, entry_id: Uuid) -> Result<Option<PlanEntry>, PlanError> {
    Ok(sqlx::query_as::<_, PlanEntry>(
        "SELECT id, wishlist_item_id, medley_id, section, position, note
         FROM rehearsal_plan_entries WHERE id = $1",
    )
    .bind(entry_id)
    .fetch_optional(pool)
    .await?)
}

#[cfg(feature = "ssr")]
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

#[cfg(feature = "ssr")]
async fn song_is_plan_only(pool: &PgPool, kind: ProgramEntryRef) -> Result<bool, PlanError> {
    let ProgramEntryRef::Song(song_id) = kind else {
        return Ok(false);
    };
    crate::models::WishlistItem::is_plan_only(pool, song_id)
        .await
        .map_err(Into::into)
}

#[cfg(all(test, feature = "ssr"))]
#[path = "plan_tests.rs"]
mod tests;
