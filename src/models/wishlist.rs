use super::song_metadata::{SongCategory, SongLabel, SongMetadataOptions};
#[cfg(feature = "ssr")]
use super::song_metadata::{
    SongMetadataAssignment, SongMetadataError, SongMetadataSelection, validate_assignment,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
#[cfg(feature = "ssr")]
use sqlx::{FromRow, PgPool, Postgres, Row, Transaction, postgres::PgRow};
use std::str::FromStr;
use std::sync::OnceLock;
use uuid::Uuid;

const MUSICAL_NOTES: &[&str] = &[
    "C", "C#", "Db", "D", "D#", "Eb", "E", "F", "F#", "Gb", "G", "G#", "Ab", "A", "A#", "Bb", "B",
    "Cb",
];

pub fn wishlist_musical_notes() -> &'static [&'static str] {
    MUSICAL_NOTES
}

pub fn wishlist_musical_keys() -> &'static [String] {
    static KEYS: OnceLock<Vec<String>> = OnceLock::new();
    KEYS.get_or_init(|| {
        MUSICAL_NOTES
            .iter()
            .flat_map(|note| [(*note).to_string(), format!("{note}m")])
            .collect()
    })
}

#[derive(Debug, Clone, Copy)]
pub struct WishlistSongDetails<'a> {
    pub title: &'a str,
    pub artist: Option<&'a str>,
    pub link: Option<&'a str>,
    pub link_title: Option<&'a str>,
    pub tempo: Option<i32>,
    pub musical_key: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WishlistCategory {
    Song,
    Medley,
    Try,
    Unplayable,
    OtherOrdering,
    NotFitMedley,
}

impl FromStr for WishlistCategory {
    type Err = std::io::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "song" => Ok(Self::Song),
            "medley" => Ok(Self::Medley),
            "try" => Ok(Self::Try),
            "unplayable" => Ok(Self::Unplayable),
            "other_ordering" => Ok(Self::OtherOrdering),
            "not_fit_medley" => Ok(Self::NotFitMedley),
            _ => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("unknown wishlist category: {value}"),
            )),
        }
    }
}

impl std::fmt::Display for WishlistCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Song => "song",
            Self::Medley => "medley",
            Self::Try => "try",
            Self::Unplayable => "unplayable",
            Self::OtherOrdering => "other_ordering",
            Self::NotFitMedley => "not_fit_medley",
        })
    }
}

/// Stored wishlist status. "In the program" is derived from `program_position`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WishlistStatus {
    #[default]
    Open,
    InProgress,
    Ready,
    Rejected,
}

impl FromStr for WishlistStatus {
    type Err = std::io::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "open" => Ok(Self::Open),
            "in_progress" => Ok(Self::InProgress),
            "ready" => Ok(Self::Ready),
            "rejected" => Ok(Self::Rejected),
            _ => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("unknown wishlist status: {value}"),
            )),
        }
    }
}

impl std::fmt::Display for WishlistStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Open => "open",
            Self::InProgress => "in_progress",
            Self::Ready => "ready",
            Self::Rejected => "rejected",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DescriptionRevision {
    pub id: Uuid,
    pub actor_name: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MedleyTransition {
    pub from_item_id: Uuid,
    pub to_item_id: Option<Uuid>,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WishlistItem {
    pub id: Uuid,
    pub proposed_by_id: Option<Uuid>,
    pub medley_id: Option<Uuid>,
    pub medley_position: Option<i32>,
    pub medley_size: Option<i64>,
    pub medley_created_by_id: Option<Uuid>,
    pub medley_created_by: Option<String>,
    pub medley_name: Option<String>,
    pub medley_description: String,
    pub title: String,
    pub description: String,
    pub artist: Option<String>,
    pub link: Option<String>,
    pub link_title: Option<String>,
    pub tempo: Option<i32>,
    pub musical_key: Option<String>,
    pub targets: Vec<String>,
    pub category: WishlistCategory,
    /// Displayed status: the medley status when the song is in a medley.
    pub status: WishlistStatus,
    pub song_category: Option<SongCategory>,
    pub labels: Vec<SongLabel>,
    pub medley_category: Option<SongCategory>,
    pub medley_labels: Vec<SongLabel>,
    pub feedback: Vec<WishlistFeedback>,
    pub proposed_by: String,
    pub created_at: DateTime<Utc>,
    /// Set once the song (or its medley) is part of the program.
    pub program_position: Option<i32>,
    /// Program round of the song (or its medley); `None` means "no round".
    pub round_id: Option<Uuid>,
    /// True when the song exists only on the rehearsal plan.
    pub plan_only: bool,
    /// True when the song or its medley is on the rehearsal plan.
    pub on_plan: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WishlistFeedback {
    pub member_id: Uuid,
    pub member_name: String,
    pub category: WishlistCategory,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WishlistData {
    pub items: Vec<WishlistItem>,
    pub metadata: SongMetadataOptions,
}

#[cfg(feature = "ssr")]
#[derive(Debug, thiserror::Error)]
pub enum WishlistError {
    #[error("Song title must be 1-120 characters and contain no control characters")]
    InvalidTitle,
    #[error("Artist must be at most 120 characters and contain no control characters")]
    InvalidArtist,
    #[error("Link must be a valid HTTP or HTTPS URL")]
    InvalidLink,
    #[error("Tempo must be between 20 and 300 BPM")]
    InvalidTempo,
    #[error("Select a valid musical key")]
    InvalidMusicalKey,
    #[error("Provide no more than eight targets, each at most 40 characters")]
    InvalidTargets,
    #[error("This song and artist are already on the wishlist or in the program")]
    DuplicateSong,
    #[error("You do not have permission to change this status")]
    StatusForbidden,
    #[error("Rejected songs cannot be added to a medley")]
    RejectedSong,
    #[error("Resolve open threads before adding a song to a medley")]
    OpenThreads,
    #[error("You do not have permission to delete this song")]
    DeleteForbidden,
    #[error("You do not have permission to edit this song")]
    EditForbidden,
    #[error("Description must be at most {0} characters")]
    InvalidDescription(usize),
    #[error("Select at least two unique songs for this medley")]
    InvalidMedleySelection,
    #[error("One or more selected songs are already in a medley")]
    SongAlreadyInMedley,
    #[error("You do not have permission to change this medley")]
    MedleyForbidden,
    #[error("Medley-specific feedback can only be given for songs in a medley")]
    MedleyFeedbackRequiresMedley,
    #[error("Medley name must be 1-120 characters and contain no control characters")]
    InvalidMedleyName,
    #[error("A medley with this name already exists")]
    DuplicateMedleyName,
    #[error("Wishlist song not found")]
    NotFound,
    #[error("This entry is already in the program")]
    InProgram,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Metadata(#[from] SongMetadataError),
}

#[cfg(feature = "ssr")]
impl crate::models::WriteConflict for WishlistError {
    fn is_write_conflict(&self) -> bool {
        matches!(self, Self::Database(error) if crate::models::is_write_conflict(error))
    }
}

#[cfg(feature = "ssr")]
impl<'r> FromRow<'r, PgRow> for WishlistItem {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        let category: String = row.try_get("category")?;
        let category =
            category
                .parse::<WishlistCategory>()
                .map_err(|error| sqlx::Error::ColumnDecode {
                    index: "category".to_string(),
                    source: Box::new(error),
                })?;
        let status: String = row.try_get("status")?;
        let status =
            status
                .parse::<WishlistStatus>()
                .map_err(|error| sqlx::Error::ColumnDecode {
                    index: "status".to_string(),
                    source: Box::new(error),
                })?;
        let song_category_id: Option<Uuid> = row.try_get("song_category_id")?;
        let song_category_name: Option<String> = row.try_get("song_category_name")?;
        let medley_category_id: Option<Uuid> = row.try_get("medley_category_id")?;
        let medley_category_name: Option<String> = row.try_get("medley_category_name")?;

        Ok(Self {
            id: row.try_get("id")?,
            proposed_by_id: row.try_get("proposed_by")?,
            medley_id: row.try_get("medley_id")?,
            medley_position: row.try_get("medley_position")?,
            medley_size: row.try_get("medley_size")?,
            medley_created_by_id: row.try_get("medley_created_by")?,
            medley_created_by: row.try_get("medley_created_by_name")?,
            medley_name: row.try_get("medley_name")?,
            medley_description: row
                .try_get::<Option<String>, _>("medley_description")
                .ok()
                .flatten()
                .unwrap_or_default(),
            title: row.try_get("title")?,
            description: row.try_get("description").unwrap_or_default(),
            artist: row.try_get("artist")?,
            link: row.try_get("link")?,
            link_title: row.try_get("link_title")?,
            tempo: row.try_get("tempo")?,
            musical_key: row.try_get("musical_key")?,
            targets: row.try_get("targets")?,
            category,
            status,
            song_category: song_category_id
                .zip(song_category_name)
                .map(|(id, name)| SongCategory { id, name }),
            labels: Vec::new(),
            medley_category: medley_category_id
                .zip(medley_category_name)
                .map(|(id, name)| SongCategory { id, name }),
            medley_labels: Vec::new(),
            feedback: Vec::new(),
            proposed_by: row.try_get("proposed_by_name")?,
            created_at: row.try_get("created_at")?,
            program_position: row.try_get("program_position")?,
            round_id: row.try_get("round_id")?,
            plan_only: row.try_get("plan_only")?,
            on_plan: row.try_get("on_plan").unwrap_or(false),
        })
    }
}

#[cfg(feature = "ssr")]
macro_rules! songs_sql {
    ($tail:literal) => {
        concat!(
            "SELECT item.id, item.proposed_by, membership.medley_id, membership.position AS medley_position,
                NULLIF(count(membership.wishlist_item_id) OVER (PARTITION BY membership.medley_id), 0) AS medley_size,
                medley.created_by AS medley_created_by, medley_creator.name AS medley_created_by_name,
                medley.name AS medley_name, medley.description AS medley_description,
                item_category.id AS song_category_id, item_category.name AS song_category_name,
                medley_category.id AS medley_category_id, medley_category.name AS medley_category_name,
                item.title, item.description, item.artist, item.link, item.tempo, item.musical_key,
                item.link_title, item.targets, item.category, item.proposed_by_name, item.created_at,
                COALESCE(medley.program_position, item.program_position) AS program_position,
                COALESCE(medley.round_id, item.round_id) AS round_id,
                item.plan_only,
                EXISTS (
                    SELECT 1 FROM rehearsal_plan_entries AS plan_entry
                    WHERE plan_entry.wishlist_item_id = item.id
                       OR plan_entry.medley_id = membership.medley_id
                ) AS on_plan,
                COALESCE(medley.status, item.status) AS status
            FROM wishlist_items AS item
            LEFT JOIN wishlist_medley_items AS membership ON membership.wishlist_item_id = item.id
            LEFT JOIN wishlist_medleys AS medley ON medley.id = membership.medley_id
            LEFT JOIN members AS medley_creator ON medley_creator.id = medley.created_by
            LEFT JOIN wishlist_categories AS item_category ON item_category.id = item.song_category_id
            LEFT JOIN wishlist_categories AS medley_category ON medley_category.id = medley.song_category_id",
            $tail
        )
    };
}

#[cfg(feature = "ssr")]
const WISHLIST_SONGS_SQL: &str = songs_sql!(
    " WHERE item.program_position IS NULL AND medley.program_position IS NULL
              AND NOT item.plan_only
            ORDER BY COALESCE(lower(medley.name), lower(item.title)),
                membership.position NULLS FIRST, lower(item.title), item.title"
);

#[cfg(feature = "ssr")]
const PROGRAM_SONGS_SQL: &str = songs_sql!(
    " WHERE item.program_position IS NOT NULL OR medley.program_position IS NOT NULL
            ORDER BY COALESCE(medley.program_position, item.program_position),
                membership.position NULLS FIRST, lower(item.title)"
);

#[cfg(feature = "ssr")]
const ALL_SONGS_SQL: &str = songs_sql!(
    " ORDER BY COALESCE(lower(medley.name), lower(item.title)),
                membership.position NULLS FIRST, lower(item.title), item.title"
);

#[cfg(feature = "ssr")]
const SONG_BY_ID_SQL: &str = songs_sql!(" WHERE item.id = $1");

/// Rejects songs that are in the program. Used by actions that only exist on the wishlist.
#[cfg(feature = "ssr")]
pub(crate) async fn ensure_items_in_wishlist<'e, E>(
    executor: E,
    item_ids: &[Uuid],
) -> Result<(), WishlistError>
where
    E: sqlx::PgExecutor<'e>,
{
    let in_program: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM wishlist_items AS item
            LEFT JOIN wishlist_medley_items AS membership ON membership.wishlist_item_id = item.id
            LEFT JOIN wishlist_medleys AS medley ON medley.id = membership.medley_id
            WHERE item.id = ANY($1)
              AND (item.program_position IS NOT NULL OR medley.program_position IS NOT NULL))",
    )
    .bind(item_ids)
    .fetch_one(executor)
    .await?;
    if in_program {
        return Err(WishlistError::InProgram);
    }
    Ok(())
}

/// Rejects a medley that is in the program.
#[cfg(feature = "ssr")]
pub(crate) async fn ensure_medley_in_wishlist<'e, E>(
    executor: E,
    medley_id: Uuid,
) -> Result<(), WishlistError>
where
    E: sqlx::PgExecutor<'e>,
{
    let in_program: Option<bool> = sqlx::query_scalar(
        "SELECT program_position IS NOT NULL FROM wishlist_medleys WHERE id = $1",
    )
    .bind(medley_id)
    .fetch_optional(executor)
    .await?;
    match in_program {
        Some(true) => Err(WishlistError::InProgram),
        Some(false) => Ok(()),
        None => Err(WishlistError::NotFound),
    }
}

#[cfg(feature = "ssr")]
impl WishlistItem {
    pub async fn list(pool: &PgPool) -> Result<Vec<Self>, WishlistError> {
        let mut items = Self::load_songs(pool, WISHLIST_SONGS_SQL).await?;
        Self::attach_feedback(pool, &mut items).await?;
        Ok(items)
    }

    /// Program songs with medley, category and label data. Feedback stays empty.
    pub(crate) async fn list_program(pool: &PgPool) -> Result<Vec<Self>, WishlistError> {
        Self::load_songs(pool, PROGRAM_SONGS_SQL).await
    }

    /// Wishlist, program and plan-only songs, without feedback.
    pub(crate) async fn list_catalog(pool: &PgPool) -> Result<Vec<Self>, WishlistError> {
        Self::load_songs(pool, ALL_SONGS_SQL).await
    }

    pub(crate) async fn is_plan_only(pool: &PgPool, item_id: Uuid) -> Result<bool, WishlistError> {
        let plan_only: Option<bool> =
            sqlx::query_scalar("SELECT plan_only FROM wishlist_items WHERE id = $1")
                .bind(item_id)
                .fetch_optional(pool)
                .await?;
        Ok(plan_only.unwrap_or(false))
    }

    /// Wishlist, program and plan-only songs, for detail pages that open from any board.
    pub(crate) async fn list_all(pool: &PgPool) -> Result<Vec<Self>, WishlistError> {
        let mut items = Self::list_catalog(pool).await?;
        Self::attach_feedback(pool, &mut items).await?;
        Ok(items)
    }

    async fn attach_feedback(pool: &PgPool, items: &mut [Self]) -> Result<(), WishlistError> {
        let feedback = sqlx::query_as::<_, (Uuid, Uuid, String, String)>(
            r#"
            SELECT feedback.wishlist_item_id, feedback.member_id, members.name, feedback.category
            FROM wishlist_feedback AS feedback
            JOIN members ON members.id = feedback.member_id
            JOIN wishlist_items ON wishlist_items.id = feedback.wishlist_item_id
            ORDER BY lower(members.name), members.name
            "#,
        )
        .fetch_all(pool)
        .await?;

        for (item_id, member_id, member_name, category) in feedback {
            let category = category.parse::<WishlistCategory>().map_err(|error| {
                sqlx::Error::ColumnDecode {
                    index: "category".to_string(),
                    source: Box::new(error),
                }
            })?;
            if let Some(item) = items.iter_mut().find(|item| item.id == item_id) {
                item.feedback.push(WishlistFeedback {
                    member_id,
                    member_name,
                    category,
                });
            }
        }
        Ok(())
    }

    async fn load_songs(pool: &PgPool, sql: &'static str) -> Result<Vec<Self>, WishlistError> {
        let mut items = sqlx::query_as::<_, Self>(sql).fetch_all(pool).await?;

        let labels = sqlx::query_as::<_, (Uuid, Uuid, String, String)>(
            r#"
            SELECT assignment.wishlist_item_id, label.id, label.name, label.color
            FROM wishlist_item_labels AS assignment
            JOIN wishlist_labels AS label ON label.id = assignment.label_id
            ORDER BY lower(label.name), label.name
            "#,
        )
        .fetch_all(pool)
        .await?;
        for (item_id, id, name, color) in labels {
            if let Some(item) = items.iter_mut().find(|item| item.id == item_id) {
                item.labels.push(SongLabel { id, name, color });
            }
        }

        let medley_labels = sqlx::query_as::<_, (Uuid, Uuid, String, String)>(
            r#"
            SELECT assignment.medley_id, label.id, label.name, label.color
            FROM wishlist_medley_labels AS assignment
            JOIN wishlist_labels AS label ON label.id = assignment.label_id
            ORDER BY lower(label.name), label.name
            "#,
        )
        .fetch_all(pool)
        .await?;
        for (medley_id, id, name, color) in medley_labels {
            for item in items
                .iter_mut()
                .filter(|item| item.medley_id == Some(medley_id))
            {
                item.medley_labels.push(SongLabel {
                    id,
                    name: name.clone(),
                    color: color.clone(),
                });
            }
        }
        Ok(items)
    }

    pub async fn update_song_labels(
        pool: &PgPool,
        item_id: Uuid,
        label_ids: &[Uuid],
    ) -> Result<SongMetadataAssignment, WishlistError> {
        let category_id = sqlx::query_scalar::<_, Option<Uuid>>(
            "SELECT song_category_id FROM wishlist_items WHERE id = $1",
        )
        .bind(item_id)
        .fetch_optional(pool)
        .await?;
        let Some(category_id) = category_id else {
            return Err(WishlistError::NotFound);
        };
        let label_ids = validate_assignment(pool, category_id, label_ids).await?;

        let mut transaction = pool.begin().await?;
        sqlx::query("DELETE FROM wishlist_item_labels WHERE wishlist_item_id = $1")
            .bind(item_id)
            .execute(&mut *transaction)
            .await?;
        for label_id in label_ids {
            sqlx::query(
                "INSERT INTO wishlist_item_labels (wishlist_item_id, label_id) VALUES ($1, $2)",
            )
            .bind(item_id)
            .bind(label_id)
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;

        Self::song_metadata_assignment(pool, item_id)
            .await
            .map_err(Into::into)
    }

    pub async fn update_medley_labels(
        pool: &PgPool,
        medley_id: Uuid,
        label_ids: &[Uuid],
    ) -> Result<SongMetadataAssignment, WishlistError> {
        let category_id = sqlx::query_scalar::<_, Option<Uuid>>(
            "SELECT song_category_id FROM wishlist_medleys WHERE id = $1",
        )
        .bind(medley_id)
        .fetch_optional(pool)
        .await?;
        let Some(category_id) = category_id else {
            return Err(WishlistError::NotFound);
        };
        Self::set_medley_metadata(pool, medley_id, category_id, label_ids)
            .await
            .map_err(Into::into)
    }

    async fn set_medley_metadata(
        pool: &PgPool,
        medley_id: Uuid,
        category_id: Option<Uuid>,
        label_ids: &[Uuid],
    ) -> Result<SongMetadataAssignment, SongMetadataError> {
        let label_ids = validate_assignment(pool, category_id, label_ids).await?;
        let mut transaction = pool.begin().await?;
        let updated = sqlx::query_scalar::<_, Uuid>(
            "UPDATE wishlist_medleys SET song_category_id = $1 WHERE id = $2 RETURNING id",
        )
        .bind(category_id)
        .bind(medley_id)
        .fetch_optional(&mut *transaction)
        .await?;
        if updated.is_none() {
            return Err(SongMetadataError::NotFound);
        }

        sqlx::query("DELETE FROM wishlist_medley_labels WHERE medley_id = $1")
            .bind(medley_id)
            .execute(&mut *transaction)
            .await?;
        for label_id in label_ids {
            sqlx::query("INSERT INTO wishlist_medley_labels (medley_id, label_id) VALUES ($1, $2)")
                .bind(medley_id)
                .bind(label_id)
                .execute(&mut *transaction)
                .await?;
        }
        sqlx::query(
            r#"
            UPDATE wishlist_items SET song_category_id = $1
            WHERE id IN (
                SELECT wishlist_item_id FROM wishlist_medley_items WHERE medley_id = $2
            )
            "#,
        )
        .bind(category_id)
        .bind(medley_id)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;

        Self::medley_metadata_assignment(pool, medley_id).await
    }

    pub(crate) async fn song_metadata_assignment(
        pool: &PgPool,
        item_id: Uuid,
    ) -> Result<SongMetadataAssignment, SongMetadataError> {
        let category = sqlx::query_as::<_, SongCategory>(
            "SELECT id, name FROM wishlist_categories WHERE id = (SELECT song_category_id FROM wishlist_items WHERE id = $1)",
        )
        .bind(item_id)
        .fetch_optional(pool)
        .await?;
        let labels = sqlx::query_as::<_, SongLabel>(
            r#"
            SELECT label.id, label.name, label.color
            FROM wishlist_item_labels AS assignment
            JOIN wishlist_labels AS label ON label.id = assignment.label_id
            WHERE assignment.wishlist_item_id = $1
            ORDER BY lower(label.name), label.name
            "#,
        )
        .bind(item_id)
        .fetch_all(pool)
        .await?;
        Ok(SongMetadataAssignment { category, labels })
    }

    pub(crate) async fn medley_metadata_assignment(
        pool: &PgPool,
        medley_id: Uuid,
    ) -> Result<SongMetadataAssignment, SongMetadataError> {
        let category = sqlx::query_as::<_, SongCategory>(
            "SELECT id, name FROM wishlist_categories WHERE id = (SELECT song_category_id FROM wishlist_medleys WHERE id = $1)",
        )
        .bind(medley_id)
        .fetch_optional(pool)
        .await?;
        let labels = sqlx::query_as::<_, SongLabel>(
            r#"
            SELECT label.id, label.name, label.color
            FROM wishlist_medley_labels AS assignment
            JOIN wishlist_labels AS label ON label.id = assignment.label_id
            WHERE assignment.medley_id = $1
            ORDER BY lower(label.name), label.name
            "#,
        )
        .bind(medley_id)
        .fetch_all(pool)
        .await?;
        Ok(SongMetadataAssignment { category, labels })
    }

    pub async fn create_medley(
        pool: &PgPool,
        item_ids: &[Uuid],
        name: &str,
        member_id: Uuid,
    ) -> Result<Uuid, WishlistError> {
        Self::create_medley_with_category(pool, item_ids, name, member_id, None, &[]).await
    }

    pub async fn create_medley_with_category(
        pool: &PgPool,
        item_ids: &[Uuid],
        name: &str,
        member_id: Uuid,
        category_id: Option<Uuid>,
        label_ids: &[Uuid],
    ) -> Result<Uuid, WishlistError> {
        let name = validate_medley_name(name)?;
        ensure_unique_medley_name(pool, &name, None).await?;
        let label_ids = validate_assignment(pool, category_id, label_ids).await?;
        if item_ids.len() < 2 {
            return Err(WishlistError::InvalidMedleySelection);
        }
        let unique_ids: std::collections::HashSet<_> = item_ids.iter().copied().collect();
        if unique_ids.len() != item_ids.len() {
            return Err(WishlistError::InvalidMedleySelection);
        }

        crate::models::retry_write(|| async {
            let mut transaction = crate::models::begin_serializable(pool).await?;
            check_medley_songs(&mut transaction, item_ids).await?;
            ensure_items_in_wishlist(&mut *transaction, item_ids).await?;
            let already_grouped: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM wishlist_medley_items WHERE wishlist_item_id = ANY($1))",
            )
            .bind(item_ids)
            .fetch_one(&mut *transaction)
            .await?;
            if already_grouped {
                return Err(WishlistError::SongAlreadyInMedley);
            }

            let medley_id = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO wishlist_medleys (id, created_by, name, song_category_id) VALUES ($1, $2, $3, $4)",
            )
            .bind(medley_id)
            .bind(member_id)
            .bind(&name)
            .bind(category_id)
            .execute(&mut *transaction)
            .await
            .map_err(map_medley_unique_violation)?;
            for (position, item_id) in item_ids.iter().enumerate() {
                sqlx::query(
                    "INSERT INTO wishlist_medley_items (medley_id, wishlist_item_id, position) VALUES ($1, $2, $3)",
                )
                .bind(medley_id)
                .bind(item_id)
                .bind(position as i32)
                .execute(&mut *transaction)
                .await
                .map_err(map_medley_unique_violation)?;
            }
            sqlx::query("UPDATE wishlist_items SET song_category_id = $1 WHERE id = ANY($2)")
                .bind(category_id)
                .bind(item_ids)
                .execute(&mut *transaction)
                .await?;
            for label_id in &label_ids {
                sqlx::query(
                    "INSERT INTO wishlist_medley_labels (medley_id, label_id) VALUES ($1, $2)",
                )
                .bind(medley_id)
                .bind(label_id)
                .execute(&mut *transaction)
                .await?;
            }
            crate::models::plan::remove_songs(&mut transaction, item_ids).await?;
            transaction.commit().await?;
            Ok(medley_id)
        })
        .await
    }

    pub async fn move_category(
        pool: &PgPool,
        item_id: Uuid,
        category_id: Option<Uuid>,
    ) -> Result<(), WishlistError> {
        validate_assignment(pool, category_id, &[]).await?;
        crate::models::retry_write(|| async {
            let mut transaction = crate::models::begin_serializable(pool).await?;
            ensure_items_in_wishlist(&mut *transaction, &[item_id]).await?;
            let medley_id = sqlx::query_scalar::<_, Uuid>(
                "SELECT medley_id FROM wishlist_medley_items WHERE wishlist_item_id = $1",
            )
            .bind(item_id)
            .fetch_optional(&mut *transaction)
            .await?;

            if let Some(medley_id) = medley_id {
                let updated =
                    sqlx::query("UPDATE wishlist_medleys SET song_category_id = $1 WHERE id = $2")
                        .bind(category_id)
                        .bind(medley_id)
                        .execute(&mut *transaction)
                        .await?
                        .rows_affected();
                if updated == 0 {
                    return Err(WishlistError::NotFound);
                }
                sqlx::query(
                    "UPDATE wishlist_items SET song_category_id = $1 WHERE id IN (SELECT wishlist_item_id FROM wishlist_medley_items WHERE medley_id = $2)",
                )
                .bind(category_id)
                .bind(medley_id)
                .execute(&mut *transaction)
                .await?;
            } else {
                let updated =
                    sqlx::query("UPDATE wishlist_items SET song_category_id = $1 WHERE id = $2")
                        .bind(category_id)
                        .bind(item_id)
                        .execute(&mut *transaction)
                        .await?
                        .rows_affected();
                if updated == 0 {
                    return Err(WishlistError::NotFound);
                }
            }

            transaction.commit().await?;
            Ok(())
        })
        .await
    }

    pub async fn update_medley_name(
        pool: &PgPool,
        medley_id: Uuid,
        name: &str,
    ) -> Result<(), WishlistError> {
        let name = validate_medley_name(name)?;
        ensure_unique_medley_name(pool, &name, Some(medley_id)).await?;
        let updated = sqlx::query_scalar::<_, Uuid>(
            "UPDATE wishlist_medleys SET name = $1 WHERE id = $2 RETURNING id",
        )
        .bind(name)
        .bind(medley_id)
        .fetch_optional(pool)
        .await
        .map_err(map_medley_unique_violation)?;
        if updated.is_some() {
            Ok(())
        } else {
            Err(WishlistError::NotFound)
        }
    }

    pub async fn update_medley(
        pool: &PgPool,
        medley_id: Uuid,
        item_ids: &[Uuid],
        name: &str,
        member_id: Uuid,
        is_admin: bool,
    ) -> Result<(), WishlistError> {
        crate::models::retry_write(|| {
            Self::update_medley_inner(pool, medley_id, item_ids, name, member_id, is_admin, None)
        })
        .await
    }

    pub async fn update_medley_with_metadata(
        pool: &PgPool,
        medley_id: Uuid,
        item_ids: &[Uuid],
        name: &str,
        member_id: Uuid,
        is_admin: bool,
        metadata: SongMetadataSelection,
    ) -> Result<SongMetadataAssignment, WishlistError> {
        let label_ids =
            validate_assignment(pool, metadata.category_id, &metadata.label_ids).await?;
        crate::models::retry_write(|| {
            Self::update_medley_inner(
                pool,
                medley_id,
                item_ids,
                name,
                member_id,
                is_admin,
                Some((metadata.category_id, label_ids.clone())),
            )
        })
        .await?;
        Self::medley_metadata_assignment(pool, medley_id)
            .await
            .map_err(Into::into)
    }

    async fn update_medley_inner(
        pool: &PgPool,
        medley_id: Uuid,
        item_ids: &[Uuid],
        name: &str,
        member_id: Uuid,
        is_admin: bool,
        metadata: Option<(Option<Uuid>, Vec<Uuid>)>,
    ) -> Result<(), WishlistError> {
        let name = validate_medley_name(name)?;
        if item_ids.len() < 2
            || item_ids
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>()
                .len()
                != item_ids.len()
        {
            return Err(WishlistError::InvalidMedleySelection);
        }

        let mut transaction = crate::models::begin_serializable(pool).await?;
        ensure_medley_in_wishlist(&mut *transaction, medley_id).await?;
        ensure_items_in_wishlist(&mut *transaction, item_ids).await?;
        let medley = sqlx::query_as::<_, (Option<Uuid>, String, Option<Uuid>)>(
            "SELECT song_category_id, name, created_by FROM wishlist_medleys WHERE id = $1",
        )
        .bind(medley_id)
        .fetch_optional(&mut *transaction)
        .await?;
        let Some((existing_category_id, existing_name, created_by)) = medley else {
            return Err(WishlistError::NotFound);
        };
        let can_manage = is_admin || created_by == Some(member_id);
        if name != existing_name {
            ensure_unique_medley_name(pool, &name, Some(medley_id)).await?;
        }
        let metadata = if can_manage { metadata } else { None };

        check_medley_songs(&mut transaction, item_ids).await?;
        let belongs_to_another_medley: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1 FROM wishlist_medley_items
                WHERE wishlist_item_id = ANY($1) AND medley_id <> $2
            )
            "#,
        )
        .bind(item_ids)
        .bind(medley_id)
        .fetch_one(&mut *transaction)
        .await?;
        if belongs_to_another_medley {
            return Err(WishlistError::SongAlreadyInMedley);
        }

        sqlx::query("UPDATE wishlist_medleys SET name = $1 WHERE id = $2")
            .bind(name)
            .bind(medley_id)
            .execute(&mut *transaction)
            .await
            .map_err(map_medley_unique_violation)?;
        let medley_category_id = metadata
            .as_ref()
            .map(|(category_id, _)| *category_id)
            .unwrap_or(existing_category_id);
        if let Some((category_id, label_ids)) = metadata {
            sqlx::query("UPDATE wishlist_medleys SET song_category_id = $1 WHERE id = $2")
                .bind(category_id)
                .bind(medley_id)
                .execute(&mut *transaction)
                .await?;
            sqlx::query("DELETE FROM wishlist_medley_labels WHERE medley_id = $1")
                .bind(medley_id)
                .execute(&mut *transaction)
                .await?;
            for label_id in label_ids {
                sqlx::query(
                    "INSERT INTO wishlist_medley_labels (medley_id, label_id) VALUES ($1, $2)",
                )
                .bind(medley_id)
                .bind(label_id)
                .execute(&mut *transaction)
                .await?;
            }
        }
        sqlx::query("DELETE FROM wishlist_medley_items WHERE medley_id = $1")
            .bind(medley_id)
            .execute(&mut *transaction)
            .await?;
        for (position, item_id) in item_ids.iter().enumerate() {
            sqlx::query(
                "INSERT INTO wishlist_medley_items (medley_id, wishlist_item_id, position) VALUES ($1, $2, $3)",
            )
            .bind(medley_id)
            .bind(item_id)
            .bind(position as i32)
            .execute(&mut *transaction)
            .await
            .map_err(map_medley_unique_violation)?;
        }
        sqlx::query("UPDATE wishlist_items SET song_category_id = $1 WHERE id = ANY($2)")
            .bind(medley_category_id)
            .bind(item_ids)
            .execute(&mut *transaction)
            .await?;
        crate::models::plan::remove_songs(&mut transaction, item_ids).await?;
        prune_medley_transitions(&mut transaction, medley_id).await?;
        transaction.commit().await?;
        Ok(())
    }

    pub async fn disband_medley(
        pool: &PgPool,
        medley_id: Uuid,
        member_id: Uuid,
        is_admin: bool,
    ) -> Result<(), WishlistError> {
        crate::models::retry_write(|| async {
            let mut transaction = crate::models::begin_serializable(pool).await?;
            ensure_medley_in_wishlist(&mut *transaction, medley_id).await?;
            let sections = crate::models::plan::sections_for_catalog_delete(
                &mut transaction,
                None,
                Some(medley_id),
            )
            .await?;
            let deleted = sqlx::query_scalar::<_, Uuid>(
                "DELETE FROM wishlist_medleys WHERE id = $1 AND (created_by = $2 OR $3) RETURNING id",
            )
            .bind(medley_id)
            .bind(member_id)
            .bind(is_admin)
            .fetch_optional(&mut *transaction)
            .await?;
            if deleted.is_some() {
                crate::models::plan::compact_sections(&mut transaction, sections).await?;
                transaction.commit().await?;
                crate::models::discussion::remove_target_files_if_gone(
                    pool,
                    crate::models::ProgramEntryRef::Medley(medley_id),
                )
                .await;
                return Ok(());
            }

            let exists: bool =
                sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM wishlist_medleys WHERE id = $1)")
                    .bind(medley_id)
                    .fetch_one(&mut *transaction)
                    .await?;
            Err(if exists {
                WishlistError::MedleyForbidden
            } else {
                WishlistError::NotFound
            })
        })
        .await?;
        crate::models::discussion::remove_target_files_if_gone(
            pool,
            crate::models::ProgramEntryRef::Medley(medley_id),
        )
        .await;
        Ok(())
    }

    pub async fn set_feedback(
        pool: &PgPool,
        item_id: Uuid,
        member_id: Uuid,
        category: Option<WishlistCategory>,
    ) -> Result<Option<WishlistFeedback>, WishlistError> {
        ensure_items_in_wishlist(pool, &[item_id]).await?;
        let Some(category) = category else {
            sqlx::query(
                "DELETE FROM wishlist_feedback WHERE wishlist_item_id = $1 AND member_id = $2",
            )
            .bind(item_id)
            .bind(member_id)
            .execute(pool)
            .await?;
            return Ok(None);
        };

        if matches!(
            category,
            WishlistCategory::OtherOrdering | WishlistCategory::NotFitMedley
        ) && crate::models::discussion::medley_id_for_song(pool, item_id)
            .await?
            .is_none()
        {
            return Err(WishlistError::MedleyFeedbackRequiresMedley);
        }

        let member_name: String = sqlx::query_scalar(
            r#"
            INSERT INTO wishlist_feedback (wishlist_item_id, member_id, category)
            VALUES ($1, $2, $3)
            ON CONFLICT (wishlist_item_id, member_id)
            DO UPDATE SET category = EXCLUDED.category, updated_at = NOW()
            RETURNING (SELECT name FROM members WHERE id = $2)
            "#,
        )
        .bind(item_id)
        .bind(member_id)
        .bind(category.to_string())
        .fetch_one(pool)
        .await?;
        Ok(Some(WishlistFeedback {
            member_id,
            member_name,
            category,
        }))
    }

    pub async fn delete(
        pool: &PgPool,
        item_id: Uuid,
        member_id: Uuid,
        is_admin: bool,
    ) -> Result<(), WishlistError> {
        let medley_id = crate::models::retry_write(|| async {
            let mut transaction = crate::models::begin_serializable(pool).await?;
            let row = sqlx::query_as::<_, (Option<Uuid>, bool)>(
                r#"
                SELECT membership.medley_id, item.plan_only
                FROM wishlist_items AS item
                LEFT JOIN wishlist_medley_items AS membership
                    ON membership.wishlist_item_id = item.id
                WHERE item.id = $1 AND (item.proposed_by = $2 OR $3)
                "#,
            )
            .bind(item_id)
            .bind(member_id)
            .bind(is_admin)
            .fetch_optional(&mut *transaction)
            .await?;
            let Some((medley_id, plan_only)) = row else {
                let exists: bool = sqlx::query_scalar(
                    "SELECT EXISTS (SELECT 1 FROM wishlist_items WHERE id = $1)",
                )
                .bind(item_id)
                .fetch_one(&mut *transaction)
                .await?;
                return Err(if exists {
                    WishlistError::DeleteForbidden
                } else {
                    WishlistError::NotFound
                });
            };
            if plan_only {
                return Err(WishlistError::DeleteForbidden);
            }
            let sections = crate::models::plan::sections_for_catalog_delete(
                &mut transaction,
                Some(item_id),
                medley_id,
            )
            .await?;

            let deleted = sqlx::query_scalar::<_, Uuid>(
                r#"
                DELETE FROM wishlist_items
                WHERE id = $1 AND (proposed_by = $2 OR $3)
                RETURNING id
                "#,
            )
            .bind(item_id)
            .bind(member_id)
            .bind(is_admin)
            .fetch_optional(&mut *transaction)
            .await?;
            if deleted.is_none() {
                return Err(WishlistError::NotFound);
            }

            if let Some(medley_id) = medley_id {
                let remaining: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM wishlist_medley_items WHERE medley_id = $1",
                )
                .bind(medley_id)
                .fetch_one(&mut *transaction)
                .await?;
                if remaining < 2 {
                    sqlx::query("DELETE FROM wishlist_medleys WHERE id = $1")
                        .bind(medley_id)
                        .execute(&mut *transaction)
                        .await?;
                } else {
                    let offset: i32 = sqlx::query_scalar(
                        "SELECT COALESCE(MAX(position), 0) + 1 FROM wishlist_medley_items WHERE medley_id = $1",
                    )
                    .bind(medley_id)
                    .fetch_one(&mut *transaction)
                    .await?;
                    sqlx::query(
                        "UPDATE wishlist_medley_items SET position = position + $1 WHERE medley_id = $2",
                    )
                    .bind(offset)
                    .bind(medley_id)
                    .execute(&mut *transaction)
                    .await?;
                    sqlx::query(
                        r#"
                        WITH ordered AS (
                            SELECT wishlist_item_id,
                                row_number() OVER (ORDER BY position) - 1 AS new_position
                            FROM wishlist_medley_items
                            WHERE medley_id = $1
                        )
                        UPDATE wishlist_medley_items AS membership
                        SET position = ordered.new_position::INTEGER
                        FROM ordered
                        WHERE membership.wishlist_item_id = ordered.wishlist_item_id
                        "#,
                    )
                    .bind(medley_id)
                    .execute(&mut *transaction)
                    .await?;
                }
            }
            crate::models::plan::compact_sections(&mut transaction, sections).await?;
            transaction.commit().await?;
            Ok(medley_id)
        })
        .await?;
        crate::models::discussion::remove_target_files_if_gone(
            pool,
            crate::models::ProgramEntryRef::Song(item_id),
        )
        .await;
        if let Some(medley_id) = medley_id {
            crate::models::discussion::remove_target_files_if_gone(
                pool,
                crate::models::ProgramEntryRef::Medley(medley_id),
            )
            .await;
        }
        Ok(())
    }

    pub async fn update_song_information(
        pool: &PgPool,
        item_id: Uuid,
        link: Option<&str>,
        link_title: Option<&str>,
        tempo: Option<i32>,
        musical_key: Option<&str>,
    ) -> Result<Self, WishlistError> {
        let link = validate_link(link)?;
        let tempo = validate_tempo(tempo)?;
        let musical_key = validate_musical_key(musical_key)?;
        let updated = sqlx::query_as::<_, Self>(
            r#"
            UPDATE wishlist_items
            SET link = $1, link_title = $2, tempo = $3, musical_key = $4
            WHERE id = $5
            RETURNING id, proposed_by, title, artist, link, link_title, tempo, musical_key, targets,
                category, proposed_by_name, created_at, song_category_id, NULL::TEXT AS song_category_name,
                NULL::UUID AS medley_category_id, NULL::TEXT AS medley_category_name, NULL::UUID AS medley_id,
                NULL::INTEGER AS medley_position, NULL::BIGINT AS medley_size,
                NULL::UUID AS medley_created_by, NULL::TEXT AS medley_created_by_name, NULL::TEXT AS medley_name,
                program_position, round_id, plan_only, status
            "#,
        )
        .bind(&link)
        .bind(link_title)
        .bind(tempo)
        .bind(&musical_key)
        .bind(item_id)
        .fetch_optional(pool)
        .await?;
        let Some(updated) = updated else {
            return Err(WishlistError::NotFound);
        };
        let metadata = Self::song_metadata_assignment(pool, item_id).await?;
        Ok(Self {
            song_category: metadata.category,
            labels: metadata.labels,
            ..updated
        })
    }

    pub async fn update_song_title(
        pool: &PgPool,
        item_id: Uuid,
        member_id: Uuid,
        is_admin: bool,
        title: &str,
        artist: Option<&str>,
    ) -> Result<Self, WishlistError> {
        let title = validate_title(title)?;
        let artist = validate_artist(artist)?;
        let allowed = sqlx::query_scalar::<_, bool>(
            r#"
            SELECT item.proposed_by = $2 OR $3 OR item.plan_only OR membership.medley_id IS NOT NULL
            FROM wishlist_items AS item
            LEFT JOIN wishlist_medley_items AS membership
                ON membership.wishlist_item_id = item.id
            WHERE item.id = $1
            "#,
        )
        .bind(item_id)
        .bind(member_id)
        .bind(is_admin)
        .fetch_optional(pool)
        .await?;
        let Some(allowed) = allowed else {
            return Err(WishlistError::NotFound);
        };
        if !allowed {
            return Err(WishlistError::EditForbidden);
        }

        let updated = sqlx::query_as::<_, Self>(
            r#"
            UPDATE wishlist_items
            SET title = $1, artist = $2
            WHERE id = $3
            RETURNING id, proposed_by, title, artist, link, link_title, tempo, musical_key, targets,
                category, proposed_by_name, created_at, song_category_id, NULL::TEXT AS song_category_name,
                NULL::UUID AS medley_category_id, NULL::TEXT AS medley_category_name, NULL::UUID AS medley_id,
                NULL::INTEGER AS medley_position, NULL::BIGINT AS medley_size,
                NULL::UUID AS medley_created_by, NULL::TEXT AS medley_created_by_name, NULL::TEXT AS medley_name,
                program_position, round_id, plan_only, status
            "#,
        )
        .bind(&title)
        .bind(&artist)
        .bind(item_id)
        .fetch_optional(pool)
        .await
        .map_err(map_wishlist_unique_violation)?;
        let Some(updated) = updated else {
            return Err(WishlistError::NotFound);
        };
        let metadata = Self::song_metadata_assignment(pool, item_id).await?;
        Ok(Self {
            song_category: metadata.category,
            labels: metadata.labels,
            ..updated
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn create(
        pool: &PgPool,
        title: &str,
        artist: Option<&str>,
        link: Option<&str>,
        link_title: Option<&str>,
        targets: &[String],
        category: WishlistCategory,
        member_id: Uuid,
        member_name: &str,
    ) -> Result<Self, WishlistError> {
        Self::create_with_music_details(
            pool,
            WishlistSongDetails {
                title,
                artist,
                link,
                link_title,
                tempo: None,
                musical_key: None,
            },
            targets,
            category,
            member_id,
            member_name,
        )
        .await
    }

    pub async fn create_with_music_details(
        pool: &PgPool,
        details: WishlistSongDetails<'_>,
        targets: &[String],
        category: WishlistCategory,
        member_id: Uuid,
        member_name: &str,
    ) -> Result<Self, WishlistError> {
        Self::create_with_song_metadata(
            pool,
            details,
            targets,
            category,
            member_id,
            member_name,
            None,
            &[],
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn create_with_song_metadata(
        pool: &PgPool,
        details: WishlistSongDetails<'_>,
        targets: &[String],
        category: WishlistCategory,
        member_id: Uuid,
        member_name: &str,
        song_category_id: Option<Uuid>,
        label_ids: &[Uuid],
    ) -> Result<Self, WishlistError> {
        let title = validate_title(details.title)?;
        let artist = validate_artist(details.artist)?;
        let link = validate_link(details.link)?;
        let targets = validate_targets(targets)?;
        let tempo = validate_tempo(details.tempo)?;
        let musical_key = validate_musical_key(details.musical_key)?;
        let label_ids = validate_assignment(pool, song_category_id, label_ids).await?;

        crate::models::retry_write(|| async {
            let mut transaction = crate::models::begin_serializable(pool).await?;
            let existing: Option<(Uuid, bool)> = sqlx::query_as(
                r#"
                SELECT id, plan_only
                FROM wishlist_items
                WHERE lower(btrim(title)) = lower($1)
                  AND lower(btrim(coalesce(artist, ''))) = lower($2)
                "#,
            )
            .bind(&title)
            .bind(artist.as_deref().unwrap_or_default())
            .fetch_optional(&mut *transaction)
            .await?;
            if let Some((existing_id, plan_only)) = existing {
                if !plan_only {
                    return Err(WishlistError::DuplicateSong);
                }
                return Self::promote_plan_only_song(
                    transaction,
                    existing_id,
                    link.clone(),
                    details.link_title,
                    tempo,
                    musical_key.clone(),
                    targets.clone(),
                    category,
                    song_category_id,
                    &label_ids,
                )
                .await;
            }

            let mut item = sqlx::query_as::<_, Self>(
                r#"
                INSERT INTO wishlist_items
                    (id, title, artist, link, link_title, tempo, musical_key, targets, category, proposed_by, proposed_by_name, song_category_id)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
                RETURNING id, proposed_by, title, artist, link, link_title, tempo, musical_key, targets, category,
                    proposed_by_name, created_at, song_category_id,
                    (SELECT name FROM wishlist_categories WHERE id = wishlist_items.song_category_id) AS song_category_name,
                    NULL::UUID AS medley_category_id, NULL::TEXT AS medley_category_name, NULL::UUID AS medley_id,
                    NULL::INTEGER AS medley_position,
                    NULL::BIGINT AS medley_size, NULL::UUID AS medley_created_by, NULL::TEXT AS medley_created_by_name, NULL::TEXT AS medley_name,
                    program_position, round_id, plan_only, status
                "#,
            )
            .bind(Uuid::new_v4())
            .bind(&title)
            .bind(&artist)
            .bind(&link)
            .bind(details.link_title)
            .bind(tempo)
            .bind(&musical_key)
            .bind(&targets)
            .bind(category.to_string())
            .bind(member_id)
            .bind(member_name)
            .bind(song_category_id)
            .fetch_one(&mut *transaction)
            .await
            .map_err(map_wishlist_unique_violation)?;

            for label_id in &label_ids {
                sqlx::query(
                    "INSERT INTO wishlist_item_labels (wishlist_item_id, label_id) VALUES ($1, $2)",
                )
                .bind(item.id)
                .bind(label_id)
                .execute(&mut *transaction)
                .await?;
            }
            item.labels = sqlx::query_as::<_, SongLabel>(
                r#"
                SELECT label.id, label.name, label.color
                FROM wishlist_item_labels AS assignment
                JOIN wishlist_labels AS label ON label.id = assignment.label_id
                WHERE assignment.wishlist_item_id = $1
                ORDER BY lower(label.name), label.name
                "#,
            )
            .bind(item.id)
            .fetch_all(&mut *transaction)
            .await?;
            transaction.commit().await?;

            Ok(item)
        })
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn promote_plan_only_song(
        mut transaction: Transaction<'_, Postgres>,
        item_id: Uuid,
        link: Option<String>,
        link_title: Option<&str>,
        tempo: Option<i32>,
        musical_key: Option<String>,
        targets: Vec<String>,
        category: WishlistCategory,
        song_category_id: Option<Uuid>,
        label_ids: &[Uuid],
    ) -> Result<Self, WishlistError> {
        let updated = sqlx::query(
            "UPDATE wishlist_items
             SET plan_only = FALSE,
                 link = COALESCE($2, link),
                 link_title = COALESCE($3, link_title),
                 tempo = COALESCE($4, tempo),
                 musical_key = COALESCE($5, musical_key),
                 targets = CASE WHEN $6 = '{}'::text[] THEN targets ELSE $6 END,
                 category = $7,
                 song_category_id = COALESCE($8, song_category_id)
             WHERE id = $1 AND plan_only",
        )
        .bind(item_id)
        .bind(link)
        .bind(link_title)
        .bind(tempo)
        .bind(musical_key)
        .bind(&targets)
        .bind(category.to_string())
        .bind(song_category_id)
        .execute(&mut *transaction)
        .await?;
        if updated.rows_affected() == 0 {
            return Err(WishlistError::DuplicateSong);
        }
        if !label_ids.is_empty() {
            sqlx::query("DELETE FROM wishlist_item_labels WHERE wishlist_item_id = $1")
                .bind(item_id)
                .execute(&mut *transaction)
                .await?;
            for label_id in label_ids {
                sqlx::query(
                    "INSERT INTO wishlist_item_labels (wishlist_item_id, label_id) VALUES ($1, $2)",
                )
                .bind(item_id)
                .bind(label_id)
                .execute(&mut *transaction)
                .await?;
            }
        }
        let mut item = sqlx::query_as::<_, Self>(SONG_BY_ID_SQL)
            .bind(item_id)
            .fetch_one(&mut *transaction)
            .await?;
        item.labels = sqlx::query_as::<_, SongLabel>(
            r#"
            SELECT label.id, label.name, label.color
            FROM wishlist_item_labels AS assignment
            JOIN wishlist_labels AS label ON label.id = assignment.label_id
            WHERE assignment.wishlist_item_id = $1
            ORDER BY lower(label.name), label.name
            "#,
        )
        .bind(item.id)
        .fetch_all(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(item)
    }

    /// Changes the stored status of a wishlist song. Songs in a medley use the medley status.
    pub async fn set_song_status(
        pool: &PgPool,
        item_id: Uuid,
        status: WishlistStatus,
        member_id: Uuid,
        is_admin: bool,
    ) -> Result<(String, WishlistStatus), WishlistError> {
        ensure_items_in_wishlist(pool, &[item_id]).await?;
        let previous: Option<String> =
            sqlx::query_scalar("SELECT status FROM wishlist_items WHERE id = $1")
                .bind(item_id)
                .fetch_optional(pool)
                .await?;
        let Some(previous) = previous else {
            return Err(WishlistError::NotFound);
        };
        let updated = sqlx::query(
            r#"
            UPDATE wishlist_items
            SET status = $1
            WHERE id = $2
              AND NOT plan_only
              AND program_position IS NULL
              AND (proposed_by = $3 OR $4)
              AND NOT EXISTS (
                  SELECT 1 FROM wishlist_medley_items WHERE wishlist_item_id = $2
              )
            "#,
        )
        .bind(status.to_string())
        .bind(item_id)
        .bind(member_id)
        .bind(is_admin)
        .execute(pool)
        .await?
        .rows_affected();
        if updated > 0 {
            return Ok((previous, status));
        }
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM wishlist_items WHERE id = $1)")
                .bind(item_id)
                .fetch_one(pool)
                .await?;
        Err(if exists {
            WishlistError::StatusForbidden
        } else {
            WishlistError::NotFound
        })
    }

    /// Changes the stored status of a wishlist medley.
    pub async fn set_medley_status(
        pool: &PgPool,
        medley_id: Uuid,
        status: WishlistStatus,
        member_id: Uuid,
        is_admin: bool,
    ) -> Result<(String, WishlistStatus), WishlistError> {
        ensure_medley_in_wishlist(pool, medley_id).await?;
        let previous: Option<String> =
            sqlx::query_scalar("SELECT status FROM wishlist_medleys WHERE id = $1")
                .bind(medley_id)
                .fetch_optional(pool)
                .await?;
        let Some(previous) = previous else {
            return Err(WishlistError::NotFound);
        };
        let updated = sqlx::query(
            r#"
            UPDATE wishlist_medleys
            SET status = $1
            WHERE id = $2
              AND program_position IS NULL
              AND (created_by = $3 OR $4)
            "#,
        )
        .bind(status.to_string())
        .bind(medley_id)
        .bind(member_id)
        .bind(is_admin)
        .execute(pool)
        .await?
        .rows_affected();
        if updated > 0 {
            return Ok((previous, status));
        }
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM wishlist_medleys WHERE id = $1)")
                .bind(medley_id)
                .fetch_one(pool)
                .await?;
        Err(if exists {
            WishlistError::StatusForbidden
        } else {
            WishlistError::NotFound
        })
    }

    /// Moves an open song or its medley to in progress. Later statuses stay unchanged.
    pub async fn advance_open_song(pool: &PgPool, item_id: Uuid) -> Result<bool, WishlistError> {
        if let Some(medley_id) =
            crate::models::discussion::medley_id_for_song(pool, item_id).await?
        {
            return Self::advance_open_medley(pool, medley_id).await;
        }
        let updated = sqlx::query(
            "UPDATE wishlist_items
             SET status = 'in_progress'
             WHERE id = $1
               AND status = 'open'
               AND NOT plan_only
               AND program_position IS NULL",
        )
        .bind(item_id)
        .execute(pool)
        .await?
        .rows_affected();
        Ok(updated > 0)
    }

    /// Moves an open medley to in progress. Later statuses stay unchanged.
    pub async fn advance_open_medley(
        pool: &PgPool,
        medley_id: Uuid,
    ) -> Result<bool, WishlistError> {
        let updated = sqlx::query(
            "UPDATE wishlist_medleys
             SET status = 'in_progress'
             WHERE id = $1
               AND status = 'open'
               AND program_position IS NULL",
        )
        .bind(medley_id)
        .execute(pool)
        .await?
        .rows_affected();
        Ok(updated > 0)
    }

    /// Saves the song description. Creators and admins may edit it.
    pub async fn set_song_description(
        pool: &PgPool,
        item_id: Uuid,
        description: &str,
        member_id: Uuid,
        actor_name: &str,
        is_admin: bool,
    ) -> Result<(String, bool), WishlistError> {
        let description = validate_description(description)?;
        let previous: Option<(String, Option<Uuid>, bool)> = sqlx::query_as(
            "SELECT description, proposed_by, plan_only FROM wishlist_items WHERE id = $1",
        )
        .bind(item_id)
        .fetch_optional(pool)
        .await?;
        let Some((previous, proposed_by, plan_only)) = previous else {
            return Err(WishlistError::NotFound);
        };
        if !is_admin && proposed_by != Some(member_id) && !plan_only {
            return Err(WishlistError::EditForbidden);
        }
        if previous == description {
            return Ok((description, false));
        }
        replace_description(
            pool,
            Some(item_id),
            None,
            &previous,
            &description,
            member_id,
            actor_name,
        )
        .await?;
        Ok((description, true))
    }

    /// Saves the medley description. Creators and admins may edit it.
    pub async fn set_medley_description(
        pool: &PgPool,
        medley_id: Uuid,
        description: &str,
        member_id: Uuid,
        _actor_name: &str,
        is_admin: bool,
    ) -> Result<(String, bool), WishlistError> {
        let description = validate_description(description)?;
        let previous: Option<(String, Option<Uuid>)> =
            sqlx::query_as("SELECT description, created_by FROM wishlist_medleys WHERE id = $1")
                .bind(medley_id)
                .fetch_optional(pool)
                .await?;
        let Some((previous, created_by)) = previous else {
            return Err(WishlistError::NotFound);
        };
        if !is_admin && created_by != Some(member_id) {
            return Err(WishlistError::EditForbidden);
        }
        if previous == description {
            return Ok((description, false));
        }
        sqlx::query("UPDATE wishlist_medleys SET description = $1 WHERE id = $2")
            .bind(&description)
            .bind(medley_id)
            .execute(pool)
            .await?;
        Ok((description, true))
    }
}

#[cfg(feature = "ssr")]
pub async fn medley_transitions(
    pool: &PgPool,
    medley_id: Uuid,
) -> Result<Vec<MedleyTransition>, sqlx::Error> {
    sqlx::query_as::<_, (Uuid, Option<Uuid>, String)>(
        "SELECT from_item_id, to_item_id, body
         FROM wishlist_medley_transitions
         WHERE medley_id = $1",
    )
    .bind(medley_id)
    .fetch_all(pool)
    .await
    .map(|rows| {
        rows.into_iter()
            .map(|(from_item_id, to_item_id, body)| MedleyTransition {
                from_item_id,
                to_item_id,
                body,
            })
            .collect()
    })
}

#[cfg(feature = "ssr")]
pub async fn set_medley_transition(
    pool: &PgPool,
    medley_id: Uuid,
    from_item_id: Uuid,
    to_item_id: Option<Uuid>,
    body: &str,
    member_id: Uuid,
    is_admin: bool,
) -> Result<String, WishlistError> {
    let body = validate_description(body)?;
    let created_by: Option<Option<Uuid>> =
        sqlx::query_scalar("SELECT created_by FROM wishlist_medleys WHERE id = $1")
            .bind(medley_id)
            .fetch_optional(pool)
            .await?;
    let Some(created_by) = created_by else {
        return Err(WishlistError::NotFound);
    };
    if !is_admin && created_by != Some(member_id) {
        return Err(WishlistError::EditForbidden);
    }
    let valid_place: bool = if let Some(to_item_id) = to_item_id {
        sqlx::query_scalar(
            "SELECT EXISTS (
                SELECT 1
                FROM wishlist_medley_items AS current
                JOIN wishlist_medley_items AS next
                  ON next.medley_id = current.medley_id
                 AND next.position = current.position + 1
                WHERE current.medley_id = $1
                  AND current.wishlist_item_id = $2
                  AND next.wishlist_item_id = $3
            )",
        )
        .bind(medley_id)
        .bind(from_item_id)
        .bind(to_item_id)
        .fetch_one(pool)
        .await?
    } else {
        sqlx::query_scalar(
            "SELECT EXISTS (
                SELECT 1
                FROM wishlist_medley_items AS current
                WHERE current.medley_id = $1
                  AND current.wishlist_item_id = $2
                  AND NOT EXISTS (
                        SELECT 1
                        FROM wishlist_medley_items AS next
                        WHERE next.medley_id = current.medley_id
                          AND next.position = current.position + 1
                  )
            )",
        )
        .bind(medley_id)
        .bind(from_item_id)
        .fetch_one(pool)
        .await?
    };
    if !valid_place {
        return Err(WishlistError::InvalidMedleySelection);
    }
    if body.is_empty() {
        sqlx::query(
            "DELETE FROM wishlist_medley_transitions
             WHERE medley_id = $1
               AND from_item_id = $2
               AND to_item_id IS NOT DISTINCT FROM $3",
        )
        .bind(medley_id)
        .bind(from_item_id)
        .bind(to_item_id)
        .execute(pool)
        .await?;
    } else if let Some(to_item_id) = to_item_id {
        sqlx::query(
            "INSERT INTO wishlist_medley_transitions (medley_id, from_item_id, to_item_id, body)
             VALUES ($1, $2, $3, $4)
             ON CONFLICT (medley_id, from_item_id, to_item_id)
             WHERE to_item_id IS NOT NULL
             DO UPDATE SET body = EXCLUDED.body",
        )
        .bind(medley_id)
        .bind(from_item_id)
        .bind(to_item_id)
        .bind(&body)
        .execute(pool)
        .await?;
    } else {
        sqlx::query(
            "INSERT INTO wishlist_medley_transitions (medley_id, from_item_id, to_item_id, body)
             VALUES ($1, $2, NULL, $3)
             ON CONFLICT (medley_id, from_item_id)
             WHERE to_item_id IS NULL
             DO UPDATE SET body = EXCLUDED.body",
        )
        .bind(medley_id)
        .bind(from_item_id)
        .bind(&body)
        .execute(pool)
        .await?;
    }
    Ok(body)
}

#[cfg(feature = "ssr")]
pub async fn medley_list_snapshot(pool: &PgPool, medley_id: Uuid) -> Result<String, sqlx::Error> {
    let description: String =
        sqlx::query_scalar("SELECT description FROM wishlist_medleys WHERE id = $1")
            .bind(medley_id)
            .fetch_one(pool)
            .await?;
    let songs: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
        "SELECT item.id, item.title, item.artist
         FROM wishlist_medley_items AS membership
         JOIN wishlist_items AS item ON item.id = membership.wishlist_item_id
         WHERE membership.medley_id = $1
         ORDER BY membership.position, item.title",
    )
    .bind(medley_id)
    .fetch_all(pool)
    .await?;
    let notes = medley_transitions(pool, medley_id).await?;
    let mut body = String::new();
    if !description.trim().is_empty() {
        body.push_str(description.trim());
        body.push_str("\n\n");
    }
    for (index, (id, title, artist)) in songs.iter().enumerate() {
        body.push_str(&format!("{}. {title}", index + 1));
        if let Some(artist) = artist.as_deref().filter(|artist| !artist.is_empty()) {
            body.push_str(" – ");
            body.push_str(artist);
        }
        body.push('\n');
        if let Some(note) = notes
            .iter()
            .find(|note| note.from_item_id == *id)
            .map(|note| note.body.trim())
            .filter(|note| !note.is_empty())
        {
            body.push_str(note);
            body.push('\n');
        }
    }
    Ok(body.trim().to_string())
}

#[cfg(feature = "ssr")]
pub async fn record_medley_list_revision(
    pool: &PgPool,
    medley_id: Uuid,
    previous: &str,
    member_id: Uuid,
    actor_name: &str,
) -> Result<(), sqlx::Error> {
    let current = medley_list_snapshot(pool, medley_id).await?;
    if previous.is_empty() || previous == current {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO wishlist_description_revisions
            (id, wishlist_item_id, medley_id, actor_id, actor_name, body)
         VALUES ($1, NULL, $2, $3, $4, $5)",
    )
    .bind(Uuid::new_v4())
    .bind(medley_id)
    .bind(member_id)
    .bind(actor_name)
    .bind(previous)
    .execute(pool)
    .await?;
    Ok(())
}

#[cfg(feature = "ssr")]
async fn prune_medley_transitions(
    transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    medley_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM wishlist_medley_transitions AS transition
         WHERE transition.medley_id = $1
           AND transition.to_item_id IS NOT NULL
           AND NOT EXISTS (
                SELECT 1
                FROM wishlist_medley_items AS current
                JOIN wishlist_medley_items AS next
                  ON next.medley_id = current.medley_id
                 AND next.position = current.position + 1
                WHERE current.medley_id = transition.medley_id
                  AND current.wishlist_item_id = transition.from_item_id
                  AND next.wishlist_item_id = transition.to_item_id
           )",
    )
    .bind(medley_id)
    .execute(&mut **transaction)
    .await?;
    sqlx::query(
        "INSERT INTO wishlist_medley_transitions (medley_id, from_item_id, to_item_id, body)
         SELECT ending.medley_id, ending.from_item_id, next.wishlist_item_id, ending.body
         FROM wishlist_medley_transitions AS ending
         JOIN wishlist_medley_items AS current
           ON current.medley_id = ending.medley_id
          AND current.wishlist_item_id = ending.from_item_id
         JOIN wishlist_medley_items AS next
           ON next.medley_id = current.medley_id
          AND next.position = current.position + 1
         WHERE ending.medley_id = $1
           AND ending.to_item_id IS NULL
           AND NOT EXISTS (
                SELECT 1
                FROM wishlist_medley_transitions AS pair
                WHERE pair.medley_id = ending.medley_id
                  AND pair.from_item_id = ending.from_item_id
                  AND pair.to_item_id = next.wishlist_item_id
           )",
    )
    .bind(medley_id)
    .execute(&mut **transaction)
    .await?;
    sqlx::query(
        "DELETE FROM wishlist_medley_transitions AS ending
         WHERE ending.medley_id = $1
           AND ending.to_item_id IS NULL
           AND NOT EXISTS (
                SELECT 1
                FROM wishlist_medley_items AS current
                WHERE current.medley_id = ending.medley_id
                  AND current.wishlist_item_id = ending.from_item_id
                  AND NOT EXISTS (
                        SELECT 1
                        FROM wishlist_medley_items AS next
                        WHERE next.medley_id = current.medley_id
                          AND next.position = current.position + 1
                  )
           )",
    )
    .bind(medley_id)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

#[cfg(feature = "ssr")]
async fn replace_description(
    pool: &PgPool,
    item_id: Option<Uuid>,
    medley_id: Option<Uuid>,
    previous: &str,
    description: &str,
    member_id: Uuid,
    actor_name: &str,
) -> Result<(), WishlistError> {
    let mut tx = pool.begin().await?;
    if let Some(item_id) = item_id {
        sqlx::query("UPDATE wishlist_items SET description = $1 WHERE id = $2")
            .bind(description)
            .bind(item_id)
            .execute(&mut *tx)
            .await?;
    } else if let Some(medley_id) = medley_id {
        sqlx::query("UPDATE wishlist_medleys SET description = $1 WHERE id = $2")
            .bind(description)
            .bind(medley_id)
            .execute(&mut *tx)
            .await?;
    }
    if !previous.is_empty() {
        sqlx::query(
            "INSERT INTO wishlist_description_revisions
                (id, wishlist_item_id, medley_id, actor_id, actor_name, body)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::new_v4())
        .bind(item_id)
        .bind(medley_id)
        .bind(member_id)
        .bind(actor_name)
        .bind(previous)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

#[cfg(feature = "ssr")]
pub async fn description_revisions(
    pool: &PgPool,
    item_id: Option<Uuid>,
    medley_id: Option<Uuid>,
) -> Result<Vec<DescriptionRevision>, sqlx::Error> {
    sqlx::query_as::<_, (Uuid, String, String, DateTime<Utc>)>(
        "SELECT id, actor_name, body, created_at
         FROM wishlist_description_revisions
         WHERE wishlist_item_id IS NOT DISTINCT FROM $1
           AND medley_id IS NOT DISTINCT FROM $2
         ORDER BY created_at DESC, id DESC",
    )
    .bind(item_id)
    .bind(medley_id)
    .fetch_all(pool)
    .await
    .map(|rows| {
        rows.into_iter()
            .map(|(id, actor_name, body, created_at)| DescriptionRevision {
                id,
                actor_name,
                body,
                created_at,
            })
            .collect()
    })
}

#[cfg(feature = "ssr")]
const MAX_DESCRIPTION_CHARS: usize = 10_000;

#[cfg(feature = "ssr")]
fn validate_description(description: &str) -> Result<String, WishlistError> {
    let description = description.trim().to_string();
    if description.chars().count() > MAX_DESCRIPTION_CHARS {
        Err(WishlistError::InvalidDescription(MAX_DESCRIPTION_CHARS))
    } else {
        Ok(description)
    }
}

#[cfg(feature = "ssr")]
pub(crate) fn map_wishlist_unique_violation(error: sqlx::Error) -> WishlistError {
    match &error {
        sqlx::Error::Database(database_error)
            if database_error.constraint() == Some("idx_wishlist_items_title_artist_unique") =>
        {
            WishlistError::DuplicateSong
        }
        _ => WishlistError::Database(error),
    }
}

#[cfg(feature = "ssr")]
fn map_medley_unique_violation(error: sqlx::Error) -> WishlistError {
    match &error {
        sqlx::Error::Database(database_error)
            if database_error.constraint()
                == Some("wishlist_medley_items_wishlist_item_id_key") =>
        {
            WishlistError::SongAlreadyInMedley
        }
        sqlx::Error::Database(database_error)
            if database_error.constraint() == Some("idx_wishlist_medleys_name_unique") =>
        {
            WishlistError::DuplicateMedleyName
        }
        _ => WishlistError::Database(error),
    }
}

#[cfg(feature = "ssr")]
async fn ensure_unique_medley_name(
    pool: &PgPool,
    name: &str,
    except_id: Option<Uuid>,
) -> Result<(), WishlistError> {
    let taken: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM wishlist_medleys
            WHERE lower(btrim(name)) = lower($1)
              AND ($2::UUID IS NULL OR id <> $2)
        )
        "#,
    )
    .bind(name)
    .bind(except_id)
    .fetch_one(pool)
    .await?;
    if taken {
        Err(WishlistError::DuplicateMedleyName)
    } else {
        Ok(())
    }
}

#[cfg(feature = "ssr")]
async fn check_medley_songs(
    connection: &mut sqlx::PgConnection,
    item_ids: &[Uuid],
) -> Result<(), WishlistError> {
    let existing: Vec<(Uuid, bool, String)> = sqlx::query_as(
        "SELECT id, plan_only, status FROM wishlist_items WHERE id = ANY($1) ORDER BY id",
    )
    .bind(item_ids)
    .fetch_all(&mut *connection)
    .await?;
    if existing.len() != item_ids.len() || existing.iter().any(|(_, plan_only, _)| *plan_only) {
        return Err(WishlistError::InvalidMedleySelection);
    }
    if existing.iter().any(|(_, _, status)| status == "rejected") {
        return Err(WishlistError::RejectedSong);
    }
    for (item_id, _, _) in &existing {
        if crate::models::discussion::has_open_threads(
            &mut *connection,
            crate::models::ProgramEntryRef::Song(*item_id),
        )
        .await?
        {
            return Err(WishlistError::OpenThreads);
        }
    }
    Ok(())
}

#[cfg(feature = "ssr")]
pub(crate) fn validate_title(title: &str) -> Result<String, WishlistError> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 120 || title.chars().any(char::is_control) {
        return Err(WishlistError::InvalidTitle);
    }
    Ok(title.to_string())
}

#[cfg(feature = "ssr")]
fn validate_medley_name(name: &str) -> Result<String, WishlistError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 120 || name.chars().any(char::is_control) {
        return Err(WishlistError::InvalidMedleyName);
    }
    Ok(name.to_string())
}

#[cfg(feature = "ssr")]
pub(crate) fn validate_artist(artist: Option<&str>) -> Result<Option<String>, WishlistError> {
    let Some(artist) = artist.map(str::trim).filter(|artist| !artist.is_empty()) else {
        return Ok(None);
    };
    if artist.chars().count() > 120 || artist.chars().any(char::is_control) {
        return Err(WishlistError::InvalidArtist);
    }
    Ok(Some(artist.to_string()))
}

#[cfg(feature = "ssr")]
pub(crate) fn validate_link(link: Option<&str>) -> Result<Option<String>, WishlistError> {
    let Some(link) = link.map(str::trim).filter(|link| !link.is_empty()) else {
        return Ok(None);
    };
    let lower = link.to_ascii_lowercase();
    if link.len() > 2048
        || link.chars().any(char::is_whitespace)
        || link.chars().any(char::is_control)
        || !(lower.starts_with("https://") || lower.starts_with("http://"))
    {
        return Err(WishlistError::InvalidLink);
    }
    Ok(Some(link.to_string()))
}

#[cfg(feature = "ssr")]
fn validate_tempo(tempo: Option<i32>) -> Result<Option<i32>, WishlistError> {
    match tempo {
        Some(tempo @ 20..=300) => Ok(Some(tempo)),
        Some(_) => Err(WishlistError::InvalidTempo),
        None => Ok(None),
    }
}

#[cfg(feature = "ssr")]
fn validate_musical_key(key: Option<&str>) -> Result<Option<String>, WishlistError> {
    let Some(key) = key.map(str::trim).filter(|key| !key.is_empty()) else {
        return Ok(None);
    };
    if !wishlist_musical_keys()
        .iter()
        .any(|candidate| candidate == key)
    {
        return Err(WishlistError::InvalidMusicalKey);
    }
    Ok(Some(key.to_string()))
}

#[cfg(feature = "ssr")]
fn validate_targets(targets: &[String]) -> Result<Vec<String>, WishlistError> {
    let mut normalized = Vec::new();
    for target in targets {
        let target = target.trim();
        if target.is_empty() {
            continue;
        }
        if target.chars().count() > 40 || target.chars().any(char::is_control) {
            return Err(WishlistError::InvalidTargets);
        }
        if !normalized
            .iter()
            .any(|existing: &String| existing.eq_ignore_ascii_case(target))
        {
            normalized.push(target.to_string());
        }
    }
    if normalized.len() > 8 {
        return Err(WishlistError::InvalidTargets);
    }
    Ok(normalized)
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::*;
    use crate::models::{Member, MemberRole};

    #[test]
    fn wishlist_category_round_trips() {
        for category in [
            WishlistCategory::Song,
            WishlistCategory::Medley,
            WishlistCategory::Try,
            WishlistCategory::Unplayable,
            WishlistCategory::OtherOrdering,
            WishlistCategory::NotFitMedley,
        ] {
            assert_eq!(
                category.to_string().parse::<WishlistCategory>().unwrap(),
                category
            );
        }
        assert!("unknown".parse::<WishlistCategory>().is_err());
    }

    #[test]
    fn validates_and_normalizes_wishlist_fields() {
        assert_eq!(validate_title("  Song name ").unwrap(), "Song name");
        assert_eq!(
            validate_artist(Some("  Artist ")).unwrap(),
            Some("Artist".into())
        );
        assert_eq!(
            validate_link(Some(" https://example.com/song ")).unwrap(),
            Some("https://example.com/song".into())
        );
        assert_eq!(validate_tempo(Some(120)).unwrap(), Some(120));
        assert_eq!(validate_musical_key(Some(" G ")).unwrap(), Some("G".into()));
        assert_eq!(
            validate_musical_key(Some("Dbm")).unwrap(),
            Some("Dbm".into())
        );
        assert_eq!(validate_musical_key(Some("Bb")).unwrap(), Some("Bb".into()));
        assert_eq!(
            validate_targets(&["Party".into(), "party".into(), "Slow dance".into()]).unwrap(),
            vec!["Party", "Slow dance"]
        );
    }

    #[test]
    fn rejects_invalid_wishlist_fields() {
        assert!(matches!(
            validate_title("  "),
            Err(WishlistError::InvalidTitle)
        ));
        assert!(matches!(
            validate_title(&"a".repeat(121)),
            Err(WishlistError::InvalidTitle)
        ));
        assert!(matches!(
            validate_artist(Some("a\nb")),
            Err(WishlistError::InvalidArtist)
        ));
        assert!(matches!(
            validate_link(Some("javascript:alert(1)")),
            Err(WishlistError::InvalidLink)
        ));
        assert!(matches!(
            validate_link(Some("https://example.com/a b")),
            Err(WishlistError::InvalidLink)
        ));
        assert!(matches!(
            validate_tempo(Some(301)),
            Err(WishlistError::InvalidTempo)
        ));
        assert!(matches!(
            validate_musical_key(Some("H")),
            Err(WishlistError::InvalidMusicalKey)
        ));
        assert!(matches!(
            validate_targets(&["x".repeat(41)]),
            Err(WishlistError::InvalidTargets)
        ));
        assert!(matches!(
            validate_targets(&(0..9).map(|n| format!("target-{n}")).collect::<Vec<_>>()),
            Err(WishlistError::InvalidTargets)
        ));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn wishlist_item_persists_targets_and_optional_details(pool: PgPool) {
        let member = Member::find_active_by_name(&pool, "Admin")
            .await
            .expect("seeded member lookup should succeed")
            .expect("migration should seed an admin");
        let item = WishlistItem::create_with_music_details(
            &pool,
            WishlistSongDetails {
                title: "  Song  ",
                artist: Some("  Artist "),
                link: Some("https://example.com/song"),
                link_title: Some("Example song"),
                tempo: Some(124),
                musical_key: Some("G"),
            },
            &["party".into(), "slow-dance".into()],
            WishlistCategory::Medley,
            member.id,
            &member.name,
        )
        .await
        .expect("wishlist item should be saved");

        assert_eq!(item.title, "Song");
        assert_eq!(item.artist.as_deref(), Some("Artist"));
        assert_eq!(item.link_title.as_deref(), Some("Example song"));
        assert_eq!(item.tempo, Some(124));
        assert_eq!(item.musical_key.as_deref(), Some("G"));
        assert_eq!(item.targets, ["party", "slow-dance"]);
        assert_eq!(item.category, WishlistCategory::Medley);
        assert!(
            WishlistItem::list(&pool)
                .await
                .expect("wishlist should be listed")
                .iter()
                .any(|listed| listed.id == item.id)
        );
        let listed = WishlistItem::list(&pool)
            .await
            .expect("wishlist should be listed")
            .into_iter()
            .find(|listed| listed.id == item.id)
            .expect("created song should be listed");
        assert_eq!(listed.tempo, Some(124));
        assert_eq!(listed.musical_key.as_deref(), Some("G"));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn song_and_medley_metadata_is_persisted(pool: PgPool) {
        let member = Member::find_active_by_name(&pool, "Admin")
            .await
            .expect("seeded member lookup should succeed")
            .expect("migration should seed an admin");
        let song = WishlistItem::create(
            &pool,
            "Metadata song",
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            member.id,
            &member.name,
        )
        .await
        .expect("song should be saved");
        let second_song = WishlistItem::create(
            &pool,
            "Metadata song two",
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            member.id,
            &member.name,
        )
        .await
        .expect("second song should be saved");
        let category = SongCategory::create(&pool, "Party")
            .await
            .expect("category should be created");
        let song_label = SongLabel::create(&pool, "2 guitars", "#2563EB")
            .await
            .expect("label should be created");
        let medley_label = SongLabel::create(&pool, "Short", "#15803D")
            .await
            .expect("label should be created");

        let updated_song = WishlistItem::update_song_title(
            &pool,
            song.id,
            member.id,
            true,
            "Updated metadata song",
            None,
        )
        .await
        .expect("song title should be updated");
        WishlistItem::move_category(&pool, song.id, Some(category.id))
            .await
            .expect("song category should be updated");
        let assignment =
            WishlistItem::update_song_labels(&pool, song.id, &[song_label.id, song_label.id])
                .await
                .expect("song labels should be updated");
        assert_eq!(updated_song.title, "Updated metadata song");
        assert_eq!(assignment.category, Some(category.clone()));
        assert_eq!(assignment.labels, std::slice::from_ref(&song_label));

        let medley_id = WishlistItem::create_medley_with_category(
            &pool,
            &[song.id, second_song.id],
            "Metadata medley",
            member.id,
            Some(category.id),
            &[medley_label.id],
        )
        .await
        .expect("medley should be created");
        let listed = WishlistItem::list(&pool)
            .await
            .expect("wishlist should load after medley creation");
        let created_medley: Vec<_> = listed
            .iter()
            .filter(|item| item.medley_id == Some(medley_id))
            .collect();
        assert!(
            created_medley
                .iter()
                .all(|item| item.medley_category == Some(category.clone())
                    && item.medley_labels == std::slice::from_ref(&medley_label))
        );

        let medley_assignment = WishlistItem::update_medley_with_metadata(
            &pool,
            medley_id,
            &[song.id, second_song.id],
            "Updated metadata medley",
            member.id,
            true,
            SongMetadataSelection {
                category_id: Some(category.clone().id),
                label_ids: vec![medley_label.id],
            },
        )
        .await
        .expect("medley details and metadata should be updated together");
        assert_eq!(medley_assignment.category, Some(category.clone()));
        assert_eq!(
            medley_assignment.labels,
            std::slice::from_ref(&medley_label)
        );

        let listed = WishlistItem::list(&pool)
            .await
            .expect("wishlist should load");
        let listed_song = listed.iter().find(|item| item.id == song.id).unwrap();
        assert_eq!(listed_song.song_category.as_ref().unwrap().name, "Party");
        assert_eq!(listed_song.labels, std::slice::from_ref(&song_label));
        assert_eq!(listed_song.medley_category.as_ref().unwrap().name, "Party");
        assert_eq!(
            listed_song.medley_labels,
            std::slice::from_ref(&medley_label)
        );
        let listed_second_song = listed
            .iter()
            .find(|item| item.id == second_song.id)
            .unwrap();
        assert_eq!(listed_second_song.song_category, Some(category.clone()));

        SongLabel::delete(&pool, song_label.id)
            .await
            .expect("song label should be removable");
        SongLabel::delete(&pool, medley_label.id)
            .await
            .expect("medley label should be removable");
        SongCategory::delete(&pool, category.id)
            .await
            .expect("category should be removable");
        let listed = WishlistItem::list(&pool)
            .await
            .expect("wishlist should load after metadata removal");
        let listed_song = listed.iter().find(|item| item.id == song.id).unwrap();
        assert!(listed_song.song_category.is_none());
        assert!(listed_song.labels.is_empty());
        assert!(listed_song.medley_category.is_none());
        assert!(listed_song.medley_labels.is_empty());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn moving_song_or_medley_updates_its_category(pool: PgPool) {
        let owner = Member::create(
            &pool,
            &format!("Category owner {}", Uuid::new_v4()),
            crate::models::MemberRole::Member,
        )
        .await
        .expect("member should be created");
        let category = SongCategory::create(&pool, &format!("Board {}", Uuid::new_v4()))
            .await
            .expect("category should be created");
        let mut songs = Vec::new();
        for title in ["Board song one", "Board song two", "Board song three"] {
            songs.push(
                WishlistItem::create(
                    &pool,
                    &format!("{title} {}", Uuid::new_v4()),
                    None,
                    None,
                    None,
                    &[],
                    WishlistCategory::Song,
                    owner.id,
                    &owner.name,
                )
                .await
                .expect("song should be created"),
            );
        }

        WishlistItem::move_category(&pool, songs[0].id, Some(category.id))
            .await
            .expect("standalone song should move");
        let moved_song = WishlistItem::list(&pool)
            .await
            .expect("wishlist should load")
            .into_iter()
            .find(|item| item.id == songs[0].id)
            .unwrap();
        assert_eq!(moved_song.song_category, Some(category.clone()));

        let medley_id = WishlistItem::create_medley_with_category(
            &pool,
            &[songs[1].id, songs[2].id],
            "Board medley",
            owner.id,
            Some(category.id),
            &[],
        )
        .await
        .expect("medley should be created in the selected category");
        let initially_categorized: Vec<_> = WishlistItem::list(&pool)
            .await
            .expect("wishlist should load")
            .into_iter()
            .filter(|item| item.medley_id == Some(medley_id))
            .collect();
        assert!(
            initially_categorized
                .iter()
                .all(|item| item.medley_category == Some(category.clone()))
        );
        WishlistItem::move_category(&pool, songs[1].id, None)
            .await
            .expect("moving one medley member should move the whole medley");
        let moved_medley: Vec<_> = WishlistItem::list(&pool)
            .await
            .expect("wishlist should load")
            .into_iter()
            .filter(|item| item.medley_id == Some(medley_id))
            .collect();
        assert_eq!(moved_medley.len(), 2);
        assert!(
            moved_medley
                .iter()
                .all(|item| item.medley_category.is_none() && item.song_category.is_none())
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn suggested_song_is_created_with_category_and_labels(pool: PgPool) {
        let member = Member::find_active_by_name(&pool, "Admin")
            .await
            .unwrap()
            .unwrap();
        let category = SongCategory::create(&pool, "Dancing").await.unwrap();
        let label = SongLabel::create(&pool, "Two guitars", "#2563EB")
            .await
            .unwrap();

        let item = WishlistItem::create_with_song_metadata(
            &pool,
            WishlistSongDetails {
                title: "Song with metadata",
                artist: None,
                link: None,
                link_title: None,
                tempo: None,
                musical_key: None,
            },
            &[],
            WishlistCategory::Song,
            member.id,
            &member.name,
            Some(category.id),
            &[label.id],
        )
        .await
        .unwrap();

        assert_eq!(item.song_category, Some(category));
        assert_eq!(item.labels, [label]);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn invalid_metadata_does_not_create_suggested_song(pool: PgPool) {
        let member = Member::find_active_by_name(&pool, "Admin")
            .await
            .unwrap()
            .unwrap();
        let result = WishlistItem::create_with_song_metadata(
            &pool,
            WishlistSongDetails {
                title: "Invalid metadata song",
                artist: None,
                link: None,
                link_title: None,
                tempo: None,
                musical_key: None,
            },
            &[],
            WishlistCategory::Song,
            member.id,
            &member.name,
            Some(Uuid::new_v4()),
            &[],
        )
        .await;

        assert!(matches!(
            result,
            Err(WishlistError::Metadata(
                SongMetadataError::InvalidAssignment
            ))
        ));
        assert!(
            !WishlistItem::list(&pool)
                .await
                .unwrap()
                .iter()
                .any(|item| item.title == "Invalid metadata song")
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn wishlist_items_are_listed_alphabetically(pool: PgPool) {
        let member = Member::find_active_by_name(&pool, "Admin")
            .await
            .expect("seeded member lookup should succeed")
            .expect("migration should seed an admin");
        let mut created_ids = Vec::new();
        for title in ["Zulu", "alpha", "Bravo"] {
            let item = WishlistItem::create(
                &pool,
                title,
                None,
                None,
                None,
                &[],
                WishlistCategory::Song,
                member.id,
                &member.name,
            )
            .await
            .expect("wishlist item should be saved");
            created_ids.push(item.id);
        }

        let listed: Vec<_> = WishlistItem::list(&pool)
            .await
            .expect("wishlist should be listed")
            .into_iter()
            .filter(|item| created_ids.contains(&item.id))
            .map(|item| item.title)
            .collect();
        assert_eq!(listed, ["alpha", "Bravo", "Zulu"]);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn wishlist_rejects_duplicate_title_and_artist_pairs(pool: PgPool) {
        let member = Member::find_active_by_name(&pool, "Admin")
            .await
            .expect("seeded member lookup should succeed")
            .expect("migration should seed an admin");
        WishlistItem::create(
            &pool,
            "Song title",
            Some("Artist"),
            None,
            None,
            &[],
            WishlistCategory::Song,
            member.id,
            &member.name,
        )
        .await
        .expect("first wishlist item should be saved");

        let database_error = sqlx::query(
            r#"
            INSERT INTO wishlist_items
                (id, title, artist, category, proposed_by, proposed_by_name)
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(" song title ")
        .bind("artist")
        .bind(WishlistCategory::Song.to_string())
        .bind(member.id)
        .bind(&member.name)
        .execute(&pool)
        .await
        .expect_err("database index should prevent duplicate song and artist");
        assert!(matches!(
            database_error,
            sqlx::Error::Database(ref error)
                if error.constraint() == Some("idx_wishlist_items_title_artist_unique")
        ));

        assert!(matches!(
            WishlistItem::create(
                &pool,
                "  SONG TITLE ",
                Some(" artist "),
                None,
                None,
                &[],
                WishlistCategory::Try,
                member.id,
                &member.name,
            )
            .await,
            Err(WishlistError::DuplicateSong)
        ));

        WishlistItem::create(
            &pool,
            "Song title",
            Some("Different Artist"),
            None,
            None,
            &[],
            WishlistCategory::Song,
            member.id,
            &member.name,
        )
        .await
        .expect("same title by a different artist should be allowed");

        WishlistItem::create(
            &pool,
            "Instrumental",
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            member.id,
            &member.name,
        )
        .await
        .expect("song without artist should be allowed");
        assert!(matches!(
            WishlistItem::create(
                &pool,
                "Instrumental",
                Some(""),
                None,
                None,
                &[],
                WishlistCategory::Song,
                member.id,
                &member.name,
            )
            .await,
            Err(WishlistError::DuplicateSong)
        ));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn member_feedback_is_independent_and_can_be_changed_or_removed(pool: PgPool) {
        let admin = Member::find_active_by_name(&pool, "Admin")
            .await
            .expect("seeded member lookup should succeed")
            .expect("migration should seed an admin");
        let second_member = Member::create(
            &pool,
            &format!("Feedback member {}", Uuid::new_v4()),
            crate::models::MemberRole::Member,
        )
        .await
        .expect("second member should be created");
        let item = WishlistItem::create(
            &pool,
            "Feedback song",
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            admin.id,
            &admin.name,
        )
        .await
        .expect("wishlist item should be created");

        WishlistItem::set_feedback(&pool, item.id, admin.id, Some(WishlistCategory::Try))
            .await
            .expect("admin feedback should be saved");
        WishlistItem::set_feedback(
            &pool,
            item.id,
            second_member.id,
            Some(WishlistCategory::Medley),
        )
        .await
        .expect("second member feedback should be saved");
        WishlistItem::set_feedback(&pool, item.id, admin.id, Some(WishlistCategory::Unplayable))
            .await
            .expect("admin feedback should be updated");

        let listed = WishlistItem::list(&pool)
            .await
            .expect("wishlist should be listed")
            .into_iter()
            .find(|listed| listed.id == item.id)
            .expect("wishlist item should be present");
        assert_eq!(listed.feedback.len(), 2);
        assert_eq!(
            listed
                .feedback
                .iter()
                .find(|feedback| feedback.member_id == admin.id)
                .map(|feedback| feedback.category),
            Some(WishlistCategory::Unplayable)
        );
        assert_eq!(
            listed
                .feedback
                .iter()
                .find(|feedback| feedback.member_id == second_member.id)
                .map(|feedback| feedback.category),
            Some(WishlistCategory::Medley)
        );

        WishlistItem::set_feedback(&pool, item.id, admin.id, None)
            .await
            .expect("admin feedback should be removed");
        let remaining = WishlistItem::list(&pool)
            .await
            .expect("wishlist should be listed")
            .into_iter()
            .find(|listed| listed.id == item.id)
            .expect("wishlist item should remain");
        assert_eq!(remaining.feedback.len(), 1);
        assert_eq!(remaining.feedback[0].member_id, second_member.id);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn proposer_can_delete_wishlist_item_and_others_cannot(pool: PgPool) {
        let admin = Member::find_active_by_name(&pool, "Admin")
            .await
            .expect("seeded member lookup should succeed")
            .expect("migration should seed an admin");
        let proposer = Member::create(
            &pool,
            &format!("Wishlist proposer {}", Uuid::new_v4()),
            crate::models::MemberRole::Member,
        )
        .await
        .expect("proposer should be created");
        let item = WishlistItem::create(
            &pool,
            "Delete me",
            Some("Artist"),
            None,
            None,
            &[],
            WishlistCategory::Song,
            proposer.id,
            &proposer.name,
        )
        .await
        .expect("wishlist item should be created");
        WishlistItem::set_feedback(&pool, item.id, admin.id, Some(WishlistCategory::Try))
            .await
            .expect("feedback should be saved");
        assert!(matches!(
            WishlistItem::delete(&pool, item.id, admin.id, false).await,
            Err(WishlistError::DeleteForbidden)
        ));
        assert!(
            WishlistItem::delete(&pool, item.id, proposer.id, false)
                .await
                .is_ok()
        );
        assert!(
            WishlistItem::list(&pool)
                .await
                .expect("wishlist should be listed")
                .iter()
                .all(|listed| listed.id != item.id)
        );
        let feedback_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM wishlist_feedback WHERE wishlist_item_id = $1",
        )
        .bind(item.id)
        .fetch_one(&pool)
        .await
        .expect("feedback count query should succeed");
        assert_eq!(feedback_count, 0);

        let admin_item = WishlistItem::create(
            &pool,
            "Admin delete",
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            proposer.id,
            &proposer.name,
        )
        .await
        .expect("another wishlist item should be created");
        WishlistItem::delete(&pool, admin_item.id, admin.id, true)
            .await
            .expect("admins should be able to delete any wishlist item");
        assert!(matches!(
            WishlistItem::delete(&pool, admin_item.id, admin.id, true).await,
            Err(WishlistError::NotFound)
        ));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn proposer_and_admin_can_edit_wishlist_items_with_duplicate_protection(pool: PgPool) {
        let admin = Member::find_active_by_name(&pool, "Admin")
            .await
            .expect("seeded member lookup should succeed")
            .expect("migration should seed an admin");
        let proposer = Member::create(
            &pool,
            &format!("Edit proposer {}", Uuid::new_v4()),
            crate::models::MemberRole::Member,
        )
        .await
        .expect("proposer should be created");
        let other_member = Member::create(
            &pool,
            &format!("Other member {}", Uuid::new_v4()),
            crate::models::MemberRole::Member,
        )
        .await
        .expect("other member should be created");
        let item = WishlistItem::create(
            &pool,
            "Original title",
            Some("Original artist"),
            None,
            None,
            &[],
            WishlistCategory::Song,
            proposer.id,
            &proposer.name,
        )
        .await
        .expect("wishlist item should be created");
        let duplicate = WishlistItem::create(
            &pool,
            "Existing title",
            Some("Existing artist"),
            None,
            None,
            &[],
            WishlistCategory::Song,
            proposer.id,
            &proposer.name,
        )
        .await
        .expect("second wishlist item should be created");

        assert!(matches!(
            WishlistItem::update_song_title(
                &pool,
                item.id,
                other_member.id,
                false,
                "Unauthorized",
                None,
            )
            .await,
            Err(WishlistError::EditForbidden)
        ));
        assert!(matches!(
            WishlistItem::update_song_title(
                &pool,
                item.id,
                proposer.id,
                false,
                "Existing title",
                Some("Existing artist"),
            )
            .await,
            Err(WishlistError::DuplicateSong)
        ));
        let renamed = WishlistItem::update_song_title(
            &pool,
            item.id,
            proposer.id,
            false,
            "Renamed title",
            Some("Updated artist"),
        )
        .await
        .expect("proposer should be able to edit their wishlist item");
        assert_eq!(renamed.title, "Renamed title");
        assert_eq!(renamed.artist.as_deref(), Some("Updated artist"));
        let updated = WishlistItem::update_song_information(
            &pool,
            item.id,
            Some("https://example.com/updated"),
            Some("Updated link title"),
            Some(98),
            Some("Am"),
        )
        .await
        .expect("song information should be updated");
        assert_eq!(updated.title, "Renamed title");
        assert_eq!(updated.artist.as_deref(), Some("Updated artist"));
        assert_eq!(updated.link.as_deref(), Some("https://example.com/updated"));
        assert_eq!(updated.link_title.as_deref(), Some("Updated link title"));
        assert_eq!(updated.tempo, Some(98));
        assert_eq!(updated.musical_key.as_deref(), Some("Am"));

        let admin_updated = WishlistItem::update_song_title(
            &pool,
            duplicate.id,
            admin.id,
            true,
            "Admin edited title",
            Some("Admin edited artist"),
        )
        .await
        .expect("admin should be able to edit any wishlist item");
        assert_eq!(admin_updated.title, "Admin edited title");

        let info_updated = WishlistItem::update_song_information(
            &pool,
            item.id,
            Some("https://example.com/info"),
            Some("Info link"),
            Some(110),
            Some("C"),
        )
        .await
        .expect("song information should be updatable");
        assert_eq!(info_updated.title, "Renamed title");
        assert_eq!(
            info_updated.link.as_deref(),
            Some("https://example.com/info")
        );
        assert_eq!(info_updated.tempo, Some(110));
        assert_eq!(info_updated.musical_key.as_deref(), Some("C"));

        assert!(matches!(
            WishlistItem::update_song_title(
                &pool,
                item.id,
                other_member.id,
                false,
                "Stolen title",
                None,
            )
            .await,
            Err(WishlistError::EditForbidden)
        ));
        let renamed = WishlistItem::update_song_title(
            &pool,
            item.id,
            proposer.id,
            false,
            "Title only",
            Some("Artist only"),
        )
        .await
        .expect("proposer should be able to rename their song");
        assert_eq!(renamed.title, "Title only");
        assert_eq!(renamed.artist.as_deref(), Some("Artist only"));
        assert_eq!(renamed.link.as_deref(), Some("https://example.com/info"));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn members_can_rename_songs_in_a_medley(pool: PgPool) {
        let proposer = Member::create(
            &pool,
            &format!("Medley proposer {}", Uuid::new_v4()),
            crate::models::MemberRole::Member,
        )
        .await
        .expect("proposer should be created");
        let other_member = Member::create(
            &pool,
            &format!("Medley editor {}", Uuid::new_v4()),
            crate::models::MemberRole::Member,
        )
        .await
        .expect("other member should be created");
        let first = WishlistItem::create(
            &pool,
            "Medley title one",
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            proposer.id,
            &proposer.name,
        )
        .await
        .expect("first song should be created");
        let second = WishlistItem::create(
            &pool,
            "Medley title two",
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            proposer.id,
            &proposer.name,
        )
        .await
        .expect("second song should be created");
        WishlistItem::create_medley(&pool, &[first.id, second.id], "Rename medley", proposer.id)
            .await
            .expect("medley should be created");

        let renamed = WishlistItem::update_song_title(
            &pool,
            first.id,
            other_member.id,
            false,
            "Renamed medley song",
            Some("New artist"),
        )
        .await
        .expect("any member should be able to rename a song in a medley");
        assert_eq!(renamed.title, "Renamed medley song");
        assert_eq!(renamed.artist.as_deref(), Some("New artist"));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn members_can_create_ordered_medleys_and_only_creator_or_admin_can_disband(
        pool: PgPool,
    ) {
        let admin = Member::find_active_by_name(&pool, "Admin")
            .await
            .expect("seeded member lookup should succeed")
            .expect("migration should seed an admin");
        let member = Member::create(
            &pool,
            &format!("Medley member {}", Uuid::new_v4()),
            crate::models::MemberRole::Member,
        )
        .await
        .expect("member should be created");
        let mut song_ids = Vec::new();
        for title in ["First song", "Second song", "Third song"] {
            song_ids.push(
                WishlistItem::create(
                    &pool,
                    title,
                    None,
                    None,
                    None,
                    &[],
                    WishlistCategory::Song,
                    member.id,
                    &member.name,
                )
                .await
                .expect("song should be created")
                .id,
            );
        }

        assert!(matches!(
            WishlistItem::create_medley(&pool, &[song_ids[0]], "Test medley", member.id).await,
            Err(WishlistError::InvalidMedleySelection)
        ));
        let selected_ids = [song_ids[1], song_ids[0], song_ids[2]];
        let medley_id = WishlistItem::create_medley(&pool, &selected_ids, "Test medley", member.id)
            .await
            .expect("selected songs should be grouped in order");
        let grouped: Vec<_> = WishlistItem::list(&pool)
            .await
            .expect("wishlist should be listed")
            .into_iter()
            .filter(|item| item.medley_id == Some(medley_id))
            .collect();
        assert_eq!(grouped.len(), 3);
        assert_eq!(grouped[0].id, song_ids[1]);
        assert_eq!(grouped[0].medley_position, Some(0));
        assert_eq!(grouped[0].medley_size, Some(3));
        assert_eq!(grouped[1].id, song_ids[0]);
        assert_eq!(grouped[1].medley_position, Some(1));
        assert_eq!(grouped[2].id, song_ids[2]);
        assert_eq!(grouped[2].medley_position, Some(2));
        assert!(matches!(
            WishlistItem::create_medley(
                &pool,
                &[song_ids[0], song_ids[2]],
                "Test medley",
                member.id
            )
            .await,
            Err(WishlistError::DuplicateMedleyName)
        ));
        assert!(matches!(
            WishlistItem::create_medley(
                &pool,
                &[song_ids[0], song_ids[2]],
                "Another medley",
                member.id
            )
            .await,
            Err(WishlistError::SongAlreadyInMedley)
        ));
        assert!(matches!(
            WishlistItem::disband_medley(&pool, medley_id, admin.id, false).await,
            Err(WishlistError::MedleyForbidden)
        ));
        WishlistItem::disband_medley(&pool, medley_id, member.id, false)
            .await
            .expect("creator should be able to disband their medley");
        assert!(
            WishlistItem::list(&pool)
                .await
                .expect("wishlist should be listed")
                .iter()
                .filter(|item| song_ids.contains(&item.id))
                .all(|item| item.medley_id.is_none())
        );

        let medley_id = WishlistItem::create_medley(&pool, &selected_ids, "Test medley", member.id)
            .await
            .expect("songs should be groupable again");
        WishlistItem::delete(&pool, song_ids[1], member.id, false)
            .await
            .expect("song proposer should be able to delete a medley part");
        let remaining: Vec<_> = WishlistItem::list(&pool)
            .await
            .expect("wishlist should be listed")
            .into_iter()
            .filter(|item| item.medley_id == Some(medley_id))
            .collect();
        assert_eq!(remaining.len(), 2);
        assert_eq!(remaining[0].medley_position, Some(0));
        assert_eq!(remaining[1].medley_position, Some(1));
        WishlistItem::delete(&pool, remaining[0].id, member.id, false)
            .await
            .expect("song proposer should be able to delete the next medley part");
        let last_item = WishlistItem::list(&pool)
            .await
            .expect("wishlist should be listed")
            .into_iter()
            .find(|item| item.id == remaining[1].id)
            .expect("last song should remain");
        assert!(last_item.medley_id.is_none());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn medleys_can_be_renamed_extended_and_have_songs_removed(pool: PgPool) {
        let member = Member::create(
            &pool,
            &format!("Medley owner {}", Uuid::new_v4()),
            crate::models::MemberRole::Member,
        )
        .await
        .expect("member should be created");
        let mut song_ids = Vec::new();
        for title in ["Medley first", "Medley second", "Medley third"] {
            song_ids.push(
                WishlistItem::create(
                    &pool,
                    &format!("{title} {}", Uuid::new_v4()),
                    None,
                    None,
                    None,
                    &[],
                    WishlistCategory::Song,
                    member.id,
                    &member.name,
                )
                .await
                .expect("song should be created")
                .id,
            );
        }

        let medley_id =
            WishlistItem::create_medley(&pool, &song_ids[..2], "Opening set", member.id)
                .await
                .expect("songs should be grouped");
        assert!(matches!(
            WishlistItem::set_feedback(
                &pool,
                song_ids[2],
                member.id,
                Some(WishlistCategory::NotFitMedley)
            )
            .await,
            Err(WishlistError::MedleyFeedbackRequiresMedley)
        ));
        WishlistItem::set_feedback(
            &pool,
            song_ids[0],
            member.id,
            Some(WishlistCategory::OtherOrdering),
        )
        .await
        .expect("medley-specific feedback should be accepted for a medley song");
        WishlistItem::update_medley_name(&pool, medley_id, "Other name")
            .await
            .expect("any member should be able to rename the medley");
        WishlistItem::update_medley_name(&pool, medley_id, "Opening set")
            .await
            .expect("rename should restore the original name");
        WishlistItem::update_medley(
            &pool,
            medley_id,
            &[song_ids[0], song_ids[1], song_ids[2]],
            "Opening set",
            member.id,
            false,
        )
        .await
        .expect("any member should be able to add songs");
        WishlistItem::update_medley(
            &pool,
            medley_id,
            &[song_ids[0], song_ids[2], song_ids[1]],
            "Opening set",
            member.id,
            false,
        )
        .await
        .expect("any member should be able to reorder songs");
        WishlistItem::update_medley(
            &pool,
            medley_id,
            &[song_ids[0], song_ids[1]],
            "Opening set",
            member.id,
            false,
        )
        .await
        .expect("any member should be able to remove songs");

        WishlistItem::update_medley_name(&pool, medley_id, "Opening set")
            .await
            .expect("creator should be able to rename the medley");
        assert!(matches!(
            WishlistItem::update_medley_name(&pool, medley_id, "  ").await,
            Err(WishlistError::InvalidMedleyName)
        ));
        WishlistItem::update_medley(
            &pool,
            medley_id,
            &[song_ids[0], song_ids[2], song_ids[1]],
            "Opening set",
            member.id,
            false,
        )
        .await
        .expect("creator should be able to add and reorder songs");
        let grouped: Vec<_> = WishlistItem::list(&pool)
            .await
            .expect("wishlist should be listed")
            .into_iter()
            .filter(|item| item.medley_id == Some(medley_id))
            .collect();
        assert_eq!(grouped.len(), 3);
        assert!(
            grouped
                .iter()
                .all(|item| item.medley_name.as_deref() == Some("Opening set"))
        );
        assert_eq!(
            grouped.iter().map(|item| item.id).collect::<Vec<_>>(),
            vec![song_ids[0], song_ids[2], song_ids[1]]
        );

        WishlistItem::update_medley(
            &pool,
            medley_id,
            &[song_ids[0], song_ids[2]],
            "Opening set",
            member.id,
            false,
        )
        .await
        .expect("creator should be able to remove a song");
        let grouped: Vec<_> = WishlistItem::list(&pool)
            .await
            .expect("wishlist should be listed")
            .into_iter()
            .filter(|item| item.medley_id == Some(medley_id))
            .collect();
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped[0].medley_position, Some(0));
        assert_eq!(grouped[1].medley_position, Some(1));

        WishlistItem::disband_medley(&pool, medley_id, member.id, false)
            .await
            .expect("admin should be able to disband the medley");
        let remaining: Vec<_> = WishlistItem::list(&pool)
            .await
            .expect("wishlist should be listed")
            .into_iter()
            .filter(|item| song_ids.contains(&item.id))
            .collect();
        assert!(remaining.iter().all(|item| item.medley_id.is_none()));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn medley_edit_atomically_updates_name_membership_and_order(pool: PgPool) {
        let member = Member::create(
            &pool,
            &format!("Medley editor {}", Uuid::new_v4()),
            crate::models::MemberRole::Member,
        )
        .await
        .expect("member should be created");
        let mut song_ids = Vec::new();
        for title in [
            "Edit medley one",
            "Edit medley two",
            "Edit medley three",
            "Edit medley four",
        ] {
            song_ids.push(
                WishlistItem::create(
                    &pool,
                    &format!("{title} {}", Uuid::new_v4()),
                    None,
                    None,
                    None,
                    &[],
                    WishlistCategory::Song,
                    member.id,
                    &member.name,
                )
                .await
                .expect("song should be created")
                .id,
            );
        }
        let medley_id = WishlistItem::create_medley(
            &pool,
            &[song_ids[0], song_ids[1]],
            "Before edit",
            member.id,
        )
        .await
        .expect("medley should be created");

        assert!(matches!(
            WishlistItem::update_medley(
                &pool,
                medley_id,
                &[song_ids[2]],
                "Invalid edit",
                member.id,
                false,
            )
            .await,
            Err(WishlistError::InvalidMedleySelection)
        ));
        WishlistItem::update_medley(
            &pool,
            medley_id,
            &[song_ids[2], song_ids[0], song_ids[3]],
            "After edit",
            member.id,
            false,
        )
        .await
        .expect("medley edit should apply");

        let listed = WishlistItem::list(&pool)
            .await
            .expect("wishlist should be listed");
        let grouped: Vec<_> = listed
            .iter()
            .filter(|item| item.medley_id == Some(medley_id))
            .collect();
        assert_eq!(
            grouped.iter().map(|item| item.id).collect::<Vec<_>>(),
            vec![song_ids[2], song_ids[0], song_ids[3]]
        );
        assert!(
            grouped
                .iter()
                .all(|item| item.medley_name.as_deref() == Some("After edit"))
        );
        let removed_song = listed
            .iter()
            .find(|item| item.id == song_ids[1])
            .expect("removed song should remain in the wishlist");
        assert_eq!(removed_song.medley_id, None);

        WishlistItem::update_medley(
            &pool,
            medley_id,
            &[song_ids[0], song_ids[3]],
            "After edit",
            Uuid::new_v4(),
            false,
        )
        .await
        .expect("any member should be able to change medley songs");
        let other_ids = [song_ids[1], song_ids[2]];
        WishlistItem::create_medley(&pool, &other_ids, "Taken name", member.id)
            .await
            .expect("second medley should be created");
        assert!(matches!(
            WishlistItem::update_medley_name(&pool, medley_id, "Taken name").await,
            Err(WishlistError::DuplicateMedleyName)
        ));
        assert!(matches!(
            WishlistItem::create_medley(
                &pool,
                &[song_ids[0], song_ids[3]],
                "Taken name",
                member.id
            )
            .await,
            Err(WishlistError::DuplicateMedleyName)
        ));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn concurrent_catalog_and_member_writes_commit(pool: PgPool) {
        let member = Member::find_active_by_name(&pool, "Admin")
            .await
            .expect("seeded member lookup should succeed")
            .expect("migration should seed an admin");

        let mut tasks = Vec::new();
        for index in 0..12 {
            let pool = pool.clone();
            let member_id = member.id;
            let member_name = member.name.clone();
            tasks.push(tokio::spawn(async move {
                let first = WishlistItem::create_with_music_details(
                    &pool,
                    WishlistSongDetails {
                        title: &format!("Concurrent song {index}a {}", Uuid::new_v4()),
                        artist: None,
                        link: None,
                        link_title: None,
                        tempo: None,
                        musical_key: None,
                    },
                    &[],
                    WishlistCategory::Song,
                    member_id,
                    &member_name,
                )
                .await?;
                let second = WishlistItem::create_with_music_details(
                    &pool,
                    WishlistSongDetails {
                        title: &format!("Concurrent song {index}b {}", Uuid::new_v4()),
                        artist: None,
                        link: None,
                        link_title: None,
                        tempo: None,
                        musical_key: None,
                    },
                    &[],
                    WishlistCategory::Song,
                    member_id,
                    &member_name,
                )
                .await?;
                WishlistItem::create_medley(
                    &pool,
                    &[first.id, second.id],
                    &format!("Concurrent medley {index} {}", Uuid::new_v4()),
                    member_id,
                )
                .await?;
                let mut created = Member::create(
                    &pool,
                    &format!("Concurrent member {index} {}", Uuid::new_v4()),
                    MemberRole::Member,
                )
                .await
                .expect("concurrent member should be created");
                created
                    .update_details(
                        &pool,
                        &format!("{} renamed", created.name),
                        MemberRole::Member,
                        true,
                    )
                    .await
                    .expect("concurrent member should update");
                Ok::<_, WishlistError>(())
            }));
        }

        for task in tasks {
            task.await
                .expect("concurrent catalog task should join")
                .expect("concurrent catalog writes should commit");
        }
    }

    async fn listed_song(pool: &PgPool, id: Uuid) -> WishlistItem {
        WishlistItem::list_all(pool)
            .await
            .expect("catalog should load")
            .into_iter()
            .find(|item| item.id == id)
            .expect("song should be listed")
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn status_can_be_changed_by_creator_or_admin(pool: PgPool) {
        let proposer = Member::create(
            &pool,
            &format!("Status owner {}", Uuid::new_v4()),
            MemberRole::Member,
        )
        .await
        .unwrap();
        let other = Member::create(
            &pool,
            &format!("Status other {}", Uuid::new_v4()),
            MemberRole::Member,
        )
        .await
        .unwrap();
        let admin = Member::find_active_by_name(&pool, "Admin")
            .await
            .unwrap()
            .unwrap();
        let song = WishlistItem::create(
            &pool,
            &format!("Status song {}", Uuid::new_v4()),
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            proposer.id,
            &proposer.name,
        )
        .await
        .unwrap();
        assert_eq!(song.status, WishlistStatus::Open);

        assert!(matches!(
            WishlistItem::set_song_status(
                &pool,
                song.id,
                WishlistStatus::InProgress,
                other.id,
                false
            )
            .await,
            Err(WishlistError::StatusForbidden)
        ));
        assert_eq!(
            WishlistItem::set_song_status(
                &pool,
                song.id,
                WishlistStatus::InProgress,
                proposer.id,
                false
            )
            .await
            .unwrap()
            .1,
            WishlistStatus::InProgress
        );
        assert_eq!(
            WishlistItem::set_song_status(
                &pool,
                song.id,
                WishlistStatus::Ready,
                proposer.id,
                false
            )
            .await
            .unwrap()
            .1,
            WishlistStatus::Ready
        );
        assert_eq!(
            WishlistItem::set_song_status(&pool, song.id, WishlistStatus::Rejected, admin.id, true)
                .await
                .unwrap()
                .1,
            WishlistStatus::Rejected
        );
        assert_eq!(
            listed_song(&pool, song.id).await.status,
            WishlistStatus::Rejected
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn description_can_be_saved_and_open_work_advances(pool: PgPool) {
        let proposer = Member::create(
            &pool,
            &format!("Description owner {}", Uuid::new_v4()),
            MemberRole::Member,
        )
        .await
        .unwrap();
        let other = Member::create(
            &pool,
            &format!("Description other {}", Uuid::new_v4()),
            MemberRole::Member,
        )
        .await
        .unwrap();
        let song = WishlistItem::create(
            &pool,
            &format!("Description song {}", Uuid::new_v4()),
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            proposer.id,
            &proposer.name,
        )
        .await
        .unwrap();
        assert_eq!(listed_song(&pool, song.id).await.description, "");
        assert!(matches!(
            WishlistItem::set_song_description(
                &pool,
                song.id,
                "Nope",
                other.id,
                &other.name,
                false
            )
            .await,
            Err(WishlistError::EditForbidden)
        ));
        assert_eq!(
            WishlistItem::set_song_description(
                &pool,
                song.id,
                "  Intro, then chorus  ",
                proposer.id,
                &proposer.name,
                false
            )
            .await
            .unwrap(),
            ("Intro, then chorus".to_string(), true)
        );
        assert_eq!(
            listed_song(&pool, song.id).await.description,
            "Intro, then chorus"
        );
        assert_eq!(
            WishlistItem::set_song_description(
                &pool,
                song.id,
                "Intro, then chorus",
                proposer.id,
                &proposer.name,
                false
            )
            .await
            .unwrap(),
            ("Intro, then chorus".to_string(), false)
        );
        assert!(
            crate::models::wishlist::description_revisions(&pool, Some(song.id), None)
                .await
                .unwrap()
                .is_empty()
        );
        WishlistItem::set_song_description(
            &pool,
            song.id,
            "Chorus, then outro",
            proposer.id,
            &proposer.name,
            false,
        )
        .await
        .unwrap();
        let revisions = crate::models::wishlist::description_revisions(&pool, Some(song.id), None)
            .await
            .unwrap();
        assert_eq!(revisions.len(), 1);
        assert_eq!(revisions[0].body, "Intro, then chorus");
        assert_eq!(revisions[0].actor_name, proposer.name);
        assert!(
            WishlistItem::advance_open_song(&pool, song.id)
                .await
                .unwrap()
        );
        assert_eq!(
            listed_song(&pool, song.id).await.status,
            WishlistStatus::InProgress
        );
        WishlistItem::set_song_status(&pool, song.id, WishlistStatus::Ready, proposer.id, false)
            .await
            .unwrap();
        assert!(
            !WishlistItem::advance_open_song(&pool, song.id)
                .await
                .unwrap()
        );
        assert_eq!(
            listed_song(&pool, song.id).await.status,
            WishlistStatus::Ready
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn medley_transitions_follow_neighboring_songs(pool: PgPool) {
        let member = Member::create(
            &pool,
            &format!("Transition owner {}", Uuid::new_v4()),
            MemberRole::Member,
        )
        .await
        .unwrap();
        let first = WishlistItem::create(
            &pool,
            &format!("Transition A {}", Uuid::new_v4()),
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            member.id,
            &member.name,
        )
        .await
        .unwrap();
        let second = WishlistItem::create(
            &pool,
            &format!("Transition B {}", Uuid::new_v4()),
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            member.id,
            &member.name,
        )
        .await
        .unwrap();
        let third = WishlistItem::create(
            &pool,
            &format!("Transition C {}", Uuid::new_v4()),
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            member.id,
            &member.name,
        )
        .await
        .unwrap();
        let medley_name = format!("Transition medley {}", Uuid::new_v4());
        let medley_id = WishlistItem::create_medley(
            &pool,
            &[first.id, second.id, third.id],
            &medley_name,
            member.id,
        )
        .await
        .unwrap();
        crate::models::wishlist::set_medley_transition(
            &pool,
            medley_id,
            first.id,
            Some(second.id),
            "  Gitarrenriff  ",
            member.id,
            false,
        )
        .await
        .unwrap();
        WishlistItem::update_medley(
            &pool,
            medley_id,
            &[first.id, second.id, third.id],
            &medley_name,
            member.id,
            false,
        )
        .await
        .unwrap();
        let kept = crate::models::wishlist::medley_transitions(&pool, medley_id)
            .await
            .unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].body, "Gitarrenriff");
        WishlistItem::update_medley(
            &pool,
            medley_id,
            &[first.id, third.id, second.id],
            &medley_name,
            member.id,
            false,
        )
        .await
        .unwrap();
        assert!(
            crate::models::wishlist::medley_transitions(&pool, medley_id)
                .await
                .unwrap()
                .is_empty()
        );
        crate::models::wishlist::set_medley_transition(
            &pool,
            medley_id,
            first.id,
            Some(third.id),
            "Neuer Übergang",
            member.id,
            false,
        )
        .await
        .unwrap();
        let transitions = crate::models::wishlist::medley_transitions(&pool, medley_id)
            .await
            .unwrap();
        assert_eq!(transitions.len(), 1);
        assert_eq!(transitions[0].body, "Neuer Übergang");
        crate::models::wishlist::set_medley_transition(
            &pool, medley_id, second.id, None, "Ausklang", member.id, false,
        )
        .await
        .unwrap();
        let fourth = WishlistItem::create(
            &pool,
            &format!("Transition D {}", Uuid::new_v4()),
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            member.id,
            &member.name,
        )
        .await
        .unwrap();
        WishlistItem::update_medley(
            &pool,
            medley_id,
            &[first.id, third.id, second.id, fourth.id],
            &medley_name,
            member.id,
            false,
        )
        .await
        .unwrap();
        let promoted = crate::models::wishlist::medley_transitions(&pool, medley_id)
            .await
            .unwrap();
        assert!(promoted.iter().any(|transition| {
            transition.from_item_id == second.id
                && transition.to_item_id == Some(fourth.id)
                && transition.body == "Ausklang"
        }));
        let previous = crate::models::wishlist::medley_list_snapshot(&pool, medley_id)
            .await
            .unwrap();
        assert!(previous.contains("Ausklang"));
        WishlistItem::set_medley_description(
            &pool,
            medley_id,
            "Ablauf",
            member.id,
            &member.name,
            false,
        )
        .await
        .unwrap();
        crate::models::wishlist::record_medley_list_revision(
            &pool,
            medley_id,
            &previous,
            member.id,
            &member.name,
        )
        .await
        .unwrap();
        let revisions =
            crate::models::wishlist::description_revisions(&pool, None, Some(medley_id))
                .await
                .unwrap();
        assert_eq!(revisions.len(), 1);
        assert_eq!(revisions[0].body, previous);
        assert!(
            crate::models::wishlist::medley_list_snapshot(&pool, medley_id)
                .await
                .unwrap()
                .starts_with("Ablauf")
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn program_entries_reject_status_changes(pool: PgPool) {
        let admin = Member::find_active_by_name(&pool, "Admin")
            .await
            .unwrap()
            .unwrap();
        let song = WishlistItem::create(
            &pool,
            &format!("Program status {}", Uuid::new_v4()),
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            admin.id,
            &admin.name,
        )
        .await
        .unwrap();
        crate::models::program::move_song(&pool, song.id)
            .await
            .unwrap();
        assert!(matches!(
            WishlistItem::set_song_status(
                &pool,
                song.id,
                WishlistStatus::InProgress,
                admin.id,
                true
            )
            .await,
            Err(WishlistError::InProgram)
        ));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn medley_status_is_shown_on_its_songs(pool: PgPool) {
        let admin = Member::find_active_by_name(&pool, "Admin")
            .await
            .unwrap()
            .unwrap();
        let first = WishlistItem::create(
            &pool,
            &format!("Medley status A {}", Uuid::new_v4()),
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            admin.id,
            &admin.name,
        )
        .await
        .unwrap();
        let second = WishlistItem::create(
            &pool,
            &format!("Medley status B {}", Uuid::new_v4()),
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            admin.id,
            &admin.name,
        )
        .await
        .unwrap();
        WishlistItem::set_song_status(&pool, first.id, WishlistStatus::InProgress, admin.id, true)
            .await
            .unwrap();
        let medley_id = WishlistItem::create_medley(
            &pool,
            &[first.id, second.id],
            &format!("Status medley {}", Uuid::new_v4()),
            admin.id,
        )
        .await
        .unwrap();
        assert!(matches!(
            WishlistItem::set_song_status(
                &pool,
                first.id,
                WishlistStatus::Rejected,
                admin.id,
                true
            )
            .await,
            Err(WishlistError::StatusForbidden)
        ));
        WishlistItem::set_medley_status(&pool, medley_id, WishlistStatus::Rejected, admin.id, true)
            .await
            .unwrap();
        assert_eq!(
            listed_song(&pool, first.id).await.status,
            WishlistStatus::Rejected
        );
        assert_eq!(
            listed_song(&pool, second.id).await.status,
            WishlistStatus::Rejected
        );

        WishlistItem::disband_medley(&pool, medley_id, admin.id, true)
            .await
            .unwrap();
        assert_eq!(
            listed_song(&pool, first.id).await.status,
            WishlistStatus::InProgress
        );
        assert_eq!(
            listed_song(&pool, second.id).await.status,
            WishlistStatus::Open
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn rejected_songs_cannot_join_a_medley(pool: PgPool) {
        let admin = Member::find_active_by_name(&pool, "Admin")
            .await
            .unwrap()
            .unwrap();
        let open = WishlistItem::create(
            &pool,
            &format!("Open medley song {}", Uuid::new_v4()),
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            admin.id,
            &admin.name,
        )
        .await
        .unwrap();
        let rejected = WishlistItem::create(
            &pool,
            &format!("Rejected medley song {}", Uuid::new_v4()),
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            admin.id,
            &admin.name,
        )
        .await
        .unwrap();
        WishlistItem::set_song_status(&pool, rejected.id, WishlistStatus::Rejected, admin.id, true)
            .await
            .unwrap();
        assert!(matches!(
            WishlistItem::create_medley(
                &pool,
                &[open.id, rejected.id],
                &format!("Rejected medley {}", Uuid::new_v4()),
                admin.id
            )
            .await,
            Err(WishlistError::RejectedSong)
        ));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn songs_with_open_threads_cannot_join_a_medley(pool: PgPool) {
        let admin = Member::find_active_by_name(&pool, "Admin")
            .await
            .unwrap()
            .unwrap();
        let first = WishlistItem::create(
            &pool,
            &format!("Open thread medley song {}", Uuid::new_v4()),
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            admin.id,
            &admin.name,
        )
        .await
        .unwrap();
        let second = WishlistItem::create(
            &pool,
            &format!("Ready medley song {}", Uuid::new_v4()),
            None,
            None,
            None,
            &[],
            WishlistCategory::Song,
            admin.id,
            &admin.name,
        )
        .await
        .unwrap();
        crate::models::discussion::create_comment(
            &pool,
            crate::models::ProgramEntryRef::Song(first.id),
            None,
            admin.id,
            &admin.name,
            "Please check this",
            &[],
            true,
        )
        .await
        .unwrap();
        assert!(matches!(
            WishlistItem::create_medley(
                &pool,
                &[first.id, second.id],
                &format!("Threaded medley {}", Uuid::new_v4()),
                admin.id
            )
            .await,
            Err(WishlistError::OpenThreads)
        ));
    }
}
