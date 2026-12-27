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
    pub wishlist: Vec<super::wishlist::WishlistItem>,
    pub program: Vec<super::wishlist::WishlistItem>,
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
    #[error("A song with this title and artist already exists")]
    DuplicateSong,
    #[error(transparent)]
    Wishlist(#[from] super::wishlist::WishlistError),
    #[error("Song title must be 1-120 characters and contain no control characters")]
    InvalidTitle,
    #[error("Artist must be at most 120 characters and contain no control characters")]
    InvalidArtist,
    #[error("Link must be a valid HTTP or HTTPS URL")]
    InvalidLink,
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

/// Removes plan entries for songs that just joined a medley.
#[cfg(feature = "ssr")]
pub(crate) async fn remove_songs(
    connection: &mut PgConnection,
    item_ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    if item_ids.is_empty() {
        return Ok(());
    }
    sqlx::query("DELETE FROM rehearsal_plan_entries WHERE wishlist_item_id = ANY($1)")
        .bind(item_ids)
        .execute(connection)
        .await?;
    Ok(())
}

#[cfg(feature = "ssr")]
pub(crate) fn validate_title(title: &str) -> Result<String, PlanError> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 120 || title.chars().any(char::is_control) {
        return Err(PlanError::InvalidTitle);
    }
    Ok(title.to_string())
}

#[cfg(feature = "ssr")]
pub(crate) fn validate_artist(artist: Option<&str>) -> Result<Option<String>, PlanError> {
    let Some(artist) = artist.map(str::trim).filter(|artist| !artist.is_empty()) else {
        return Ok(None);
    };
    if artist.chars().count() > 120 || artist.chars().any(char::is_control) {
        return Err(PlanError::InvalidArtist);
    }
    Ok(Some(artist.to_string()))
}

#[cfg(feature = "ssr")]
pub(crate) fn validate_link(link: Option<&str>) -> Result<Option<String>, PlanError> {
    let Some(link) = link.map(str::trim).filter(|link| !link.is_empty()) else {
        return Ok(None);
    };
    let lower = link.to_ascii_lowercase();
    if link.len() > 2048
        || link.chars().any(char::is_whitespace)
        || link.chars().any(char::is_control)
        || !(lower.starts_with("https://") || lower.starts_with("http://"))
    {
        return Err(PlanError::InvalidLink);
    }
    Ok(Some(link.to_string()))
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
pub use super::plan_write::{
    add_entry, add_special, add_to_program, dispose_plan_song, finish_entry, move_entry,
    remove_entry, set_entry_note,
};

#[cfg(all(test, feature = "ssr"))]
#[path = "plan_tests.rs"]
mod tests;
