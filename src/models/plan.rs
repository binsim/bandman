//! Rehearsal plan: songs and medleys in three sections.

use super::program::ProgramEntryRef;
use serde::{Deserialize, Serialize};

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

/// Serializes plan writes so empty sections cannot get duplicate positions.
#[cfg(feature = "ssr")]
pub(crate) async fn lock_plan_board(connection: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('plan-board'))")
        .execute(&mut *connection)
        .await?;
    sqlx::query("SELECT id FROM rehearsal_plan_entries ORDER BY id FOR UPDATE")
        .execute(connection)
        .await?;
    Ok(())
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
    lock_plan_board(connection).await?;
    let sections: Vec<String> = sqlx::query_scalar(
        "DELETE FROM rehearsal_plan_entries WHERE wishlist_item_id = ANY($1) RETURNING section",
    )
    .bind(item_ids)
    .fetch_all(&mut *connection)
    .await?;
    compact_sections(connection, sections).await
}

/// Locks a medley row before the plan board so catalog deletes share one lock order.
#[cfg(feature = "ssr")]
pub(crate) async fn lock_medley_row(
    connection: &mut PgConnection,
    medley_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT id FROM wishlist_medleys WHERE id = $1 FOR UPDATE")
        .bind(medley_id)
        .execute(&mut *connection)
        .await?;
    Ok(())
}

/// Records plan sections that will disappear with a song or medley delete.
#[cfg(feature = "ssr")]
pub(crate) async fn sections_for_catalog_delete(
    connection: &mut PgConnection,
    song_id: Option<Uuid>,
    medley_id: Option<Uuid>,
) -> Result<Vec<String>, sqlx::Error> {
    if let Some(medley_id) = medley_id {
        lock_medley_row(connection, medley_id).await?;
    }
    lock_plan_board(connection).await?;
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
pub(crate) async fn compact_section(
    connection: &mut PgConnection,
    section: &str,
) -> Result<(), sqlx::Error> {
    let ids = section_ids(connection, section).await?;
    rewrite_positions(connection, &ids).await
}

#[cfg(feature = "ssr")]
pub(crate) async fn section_ids(
    connection: &mut PgConnection,
    section: &str,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM rehearsal_plan_entries WHERE section = $1 ORDER BY position, id FOR UPDATE",
    )
    .bind(section)
    .fetch_all(connection)
    .await
}

#[cfg(feature = "ssr")]
pub(crate) async fn rewrite_positions(
    connection: &mut PgConnection,
    ids: &[Uuid],
) -> Result<(), sqlx::Error> {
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
pub(crate) fn validate_note(note: Option<&str>, max: usize) -> Result<Option<String>, PlanError> {
    let Some(note) = note.map(str::trim).filter(|note| !note.is_empty()) else {
        return Ok(None);
    };
    if note.chars().count() > max {
        return Err(PlanError::InvalidNote(max));
    }
    Ok(Some(note.to_string()))
}

#[cfg(feature = "ssr")]
pub use super::plan_leave::{dispose_plan_item, finish_entry, remove_entry};
#[cfg(feature = "ssr")]
pub use super::plan_write::{add_entry, add_special, move_entry, set_entry_note};

#[cfg(all(test, feature = "ssr"))]
#[path = "plan_tests.rs"]
mod tests;
