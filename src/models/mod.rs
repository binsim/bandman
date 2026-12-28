pub mod member;
pub mod plan;
#[cfg(feature = "ssr")]
mod plan_leave;
#[cfg(feature = "ssr")]
mod plan_write;
pub mod program;
pub mod song_metadata;
pub mod wishlist;

#[cfg(feature = "ssr")]
pub(crate) async fn begin_serializable(
    pool: &sqlx::PgPool,
) -> Result<sqlx::Transaction<'static, sqlx::Postgres>, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
        .execute(&mut *transaction)
        .await?;
    Ok(transaction)
}

#[cfg(feature = "ssr")]
pub(crate) fn is_write_conflict(error: &sqlx::Error) -> bool {
    let Some(database) = error.as_database_error() else {
        return false;
    };
    matches!(database.code().as_deref(), Some("40001" | "40P01"))
        || (database.is_unique_violation()
            && matches!(
                database.constraint(),
                Some(
                    "rehearsal_plan_section_position_unique"
                        | "program_rounds_category_position_unique"
                        | "wishlist_medley_items_medley_id_position_key"
                )
            ))
}

#[cfg(feature = "ssr")]
pub(crate) async fn retry_on_conflict<T, E, F, Fut>(
    mut operation: F,
    is_conflict: impl Fn(&E) -> bool,
    busy: impl Fn() -> E,
) -> Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, E>>,
{
    for attempt in 0..24 {
        match operation().await {
            Err(error) if is_conflict(&error) => {
                for _ in 0..attempt {
                    tokio::task::yield_now().await;
                }
            }
            result => return result,
        }
    }
    Err(busy())
}

#[cfg(feature = "ssr")]
pub(crate) mod credentials;

#[cfg(feature = "ssr")]
pub use credentials::{BootstrapError, BootstrapStatus};
pub use member::{Member, MemberRole};
pub use plan::{PlanData, PlanEntry, PlanSection};

pub use program::{ProgramData, ProgramEntryRef, ProgramRound, ProgramRoundLayout};
pub use song_metadata::{
    SONG_LABEL_COLORS, SongCategory, SongLabel, SongMetadataAssignment, SongMetadataOptions,
    SongMetadataSelection,
};
pub use wishlist::{
    WISHLIST_MUSICAL_KEYS, WishlistCategory, WishlistData, WishlistFeedback, WishlistItem,
    WishlistSongDetails,
};
