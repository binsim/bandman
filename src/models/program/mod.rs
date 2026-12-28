//! Program: songs and medleys the band plays, grouped into rounds per category.
//! Program entries stay in the wishlist tables and are marked by `program_position`.

#[cfg(feature = "ssr")]
mod layout;
#[cfg(feature = "ssr")]
mod transfer;

use super::song_metadata::SongCategory;
use super::wishlist::WishlistItem;
use serde::{Deserialize, Serialize};
#[cfg(feature = "ssr")]
use sqlx::{FromRow, PgConnection, PgPool};
use uuid::Uuid;

#[cfg(feature = "ssr")]
pub use layout::{create_round, delete_round, rename_round, save_layout};
#[cfg(feature = "ssr")]
pub use transfer::{move_medley, move_song};
#[cfg(feature = "ssr")]
pub(crate) use transfer::{move_medley_on, move_song_on};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgramRound {
    pub id: Uuid,
    pub category_id: Option<Uuid>,
    pub name: Option<String>,
    pub position: i32,
}

/// Entries of one round (`None` = "no round") in their new order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgramRoundLayout {
    pub round_id: Option<Uuid>,
    /// Missing when the round is empty, because form encoding drops empty lists.
    #[serde(default)]
    pub entries: Vec<ProgramEntryRef>,
}

/// Reference to a program entry: a single song or a whole medley.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProgramEntryRef {
    Song(Uuid),
    Medley(Uuid),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgramData {
    pub items: Vec<WishlistItem>,
    pub rounds: Vec<ProgramRound>,
    pub categories: Vec<SongCategory>,
}

#[cfg(feature = "ssr")]
#[derive(Debug, thiserror::Error)]
pub enum ProgramError {
    #[error("Program entry not found")]
    NotFound,
    #[error("This entry is already in the program")]
    AlreadyInProgram,
    #[error("Songs in a medley are moved together with their medley")]
    SongInMedley,
    #[error("Round name must be at most 60 characters and contain no control characters")]
    InvalidRoundName,
    #[error("The program changed in the meantime, please reload")]
    LayoutMismatch,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Wishlist(#[from] super::wishlist::WishlistError),
}

#[cfg(feature = "ssr")]
impl FromRow<'_, sqlx::postgres::PgRow> for ProgramRound {
    fn from_row(row: &sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        use sqlx::Row;
        Ok(Self {
            id: row.try_get("id")?,
            category_id: row.try_get("song_category_id")?,
            name: row.try_get("name")?,
            position: row.try_get("position")?,
        })
    }
}

#[cfg(feature = "ssr")]
pub async fn list(pool: &PgPool) -> Result<(Vec<WishlistItem>, Vec<ProgramRound>), ProgramError> {
    let items = WishlistItem::list_program(pool).await?;
    let rounds = list_rounds(pool).await?;
    Ok((items, rounds))
}

#[cfg(feature = "ssr")]
pub async fn list_rounds(pool: &PgPool) -> Result<Vec<ProgramRound>, ProgramError> {
    Ok(sqlx::query_as::<_, ProgramRound>(
        "SELECT id, song_category_id, name, position FROM program_rounds
         ORDER BY position, created_at",
    )
    .fetch_all(pool)
    .await?)
}

/// Next free position in the "no round" area of a category.
#[cfg(feature = "ssr")]
pub(crate) async fn next_unassigned_position(
    connection: &mut PgConnection,
    category_id: Option<Uuid>,
) -> Result<i32, ProgramError> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(MAX(program_position), -1) + 1 FROM (
            SELECT program_position, song_category_id FROM wishlist_items
            WHERE program_position IS NOT NULL AND round_id IS NULL
            UNION ALL
            SELECT program_position, song_category_id FROM wishlist_medleys
            WHERE round_id IS NULL
         ) AS unassigned
         WHERE song_category_id IS NOT DISTINCT FROM $1",
    )
    .bind(category_id)
    .fetch_one(connection)
    .await?)
}

#[cfg(feature = "ssr")]
pub(crate) async fn retry_program_write<T, F, Fut>(operation: F) -> Result<T, ProgramError>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, ProgramError>>,
{
    crate::models::retry_on_conflict(
        operation,
        |error| {
            matches!(
                error,
                ProgramError::Database(database) if crate::models::is_write_conflict(database)
            )
        },
        || ProgramError::Database(sqlx::Error::Protocol("program write stayed busy".into())),
    )
    .await
}

/// Trims a round name; an empty name becomes `None`.
#[cfg(feature = "ssr")]
pub(crate) fn normalize_round_name(name: Option<&str>) -> Result<Option<String>, ProgramError> {
    let Some(name) = name.map(str::trim).filter(|name| !name.is_empty()) else {
        return Ok(None);
    };
    if name.chars().count() > 60 || name.chars().any(char::is_control) {
        return Err(ProgramError::InvalidRoundName);
    }
    Ok(Some(name.to_string()))
}

#[cfg(all(test, feature = "ssr"))]
mod tests;
