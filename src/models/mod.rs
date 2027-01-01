pub mod discussion;
pub mod finance_expense;
pub mod finance_gig;
pub mod finance_private;
pub(crate) mod finance_split;
pub mod member;
pub mod page_files;
pub mod plan;
pub mod program;
pub mod song_metadata;
pub mod wishlist;

#[cfg(feature = "ssr")]
pub(crate) async fn begin_serializable(
    pool: &sqlx::PgPool,
) -> Result<sqlx::Transaction<'static, sqlx::Postgres>, sqlx::Error> {
    pool.begin_with("BEGIN ISOLATION LEVEL SERIALIZABLE").await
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
pub(crate) trait WriteConflict {
    fn is_write_conflict(&self) -> bool;
}

#[cfg(feature = "ssr")]
pub(crate) async fn retry_write<T, E, F, Fut>(mut operation: F) -> Result<T, E>
where
    E: WriteConflict + From<sqlx::Error>,
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, E>>,
{
    for attempt in 0u32..24 {
        match operation().await {
            Err(error) if error.is_write_conflict() => {
                if attempt == 23 {
                    break;
                }
                let delay_ms = 8 * u64::from(attempt + 1);
                tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
            }
            result => return result,
        }
    }
    Err(sqlx::Error::Protocol("write stayed busy".into()).into())
}

#[cfg(feature = "ssr")]
pub(crate) mod credentials;

#[cfg(feature = "ssr")]
pub use credentials::{BootstrapError, BootstrapStatus};
pub use discussion::{
    DiscussionAttachment, DiscussionComment, DiscussionEvent, DiscussionThread, LabelChange,
    MAX_ATTACHMENT_BYTES, MAX_ATTACHMENTS_PER_COMMENT, parse_label_changes,
};
#[cfg(feature = "ssr")]
pub use finance_expense::FinanceExpense;
pub use finance_expense::{
    ExpenseDetail, ExpenseDraft, ExpenseFormData, ExpenseRepayment, MAX_RECEIPT_BYTES,
};
#[cfg(feature = "ssr")]
pub use finance_gig::FinanceGig;
pub use finance_gig::{
    FinanceExpenseRow, FinanceGigRow, FinanceOverview, FinancePerson, GigClaim, GigCost,
    GigCostDraft, GigDetail, GigDraft, GigFormData, GigFormGig, GigPayoutDraft, GigRepayment,
    GigRepaymentDraft, OpenExpense,
};
#[cfg(feature = "ssr")]
pub use finance_private::FinancePrivate;
pub use finance_private::{
    PrivateExpenseDetail, PrivateExpenseDraft, PrivateExpenseRow, PrivateOverview,
};
pub use member::{Member, MemberRole, short_text_ok};
pub use page_files::PageFile;
pub use plan::{PlanData, PlanEntry, PlanSection};
pub use program::{ProgramData, ProgramEntryRef, ProgramRound, ProgramRoundLayout};
pub use song_metadata::{
    SONG_LABEL_COLORS, SongCategory, SongLabel, SongMetadataAssignment, SongMetadataOptions,
    SongMetadataSelection,
};
pub use wishlist::{
    DescriptionRevision, MedleyTransition, WishlistCategory, WishlistData, WishlistFeedback,
    WishlistItem, WishlistSongDetails, WishlistStatus, wishlist_musical_keys,
    wishlist_musical_notes,
};
