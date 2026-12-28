use super::finance_expense::FinanceExpenseError;
use sqlx::PgPool;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub use super::finance_expense::MAX_RECEIPT_BYTES;

pub fn receipt_path(expense_id: Uuid) -> PathBuf {
    receipt_path_for(expense_id, false)
}

pub fn private_receipt_path(expense_id: Uuid) -> PathBuf {
    receipt_path_for(expense_id, true)
}

pub fn validate_receipt(filename: &str, bytes: &[u8]) -> Result<String, FinanceExpenseError> {
    if bytes.len() > MAX_RECEIPT_BYTES {
        return Err(FinanceExpenseError::Invalid(
            "The PDF file must be 10 MB or smaller",
        ));
    }
    if !bytes.starts_with(b"%PDF") {
        return Err(FinanceExpenseError::Invalid("Choose a PDF file"));
    }
    receipt_filename(filename)
}

pub fn receipt_filename(filename: &str) -> Result<String, FinanceExpenseError> {
    let name = filename
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(filename)
        .trim();
    let name = if name.is_empty() { "receipt.pdf" } else { name };
    let name = if name.to_ascii_lowercase().ends_with(".pdf") {
        name.to_string()
    } else {
        format!("{name}.pdf")
    };
    if name.chars().count() > 80 || name.chars().any(char::is_control) {
        return Err(FinanceExpenseError::Invalid("Choose a PDF file"));
    }
    Ok(name)
}

pub async fn save_receipt(
    pool: &PgPool,
    expense_id: Uuid,
    filename: &str,
    bytes: &[u8],
) -> Result<String, FinanceExpenseError> {
    let receipt_name = validate_receipt(filename, bytes)?;
    ensure_band_expense(pool, expense_id).await?;
    write_receipt(&receipt_path(expense_id), bytes).await?;
    sqlx::query("UPDATE finance_expenses SET receipt_name = $1 WHERE id = $2")
        .bind(&receipt_name)
        .bind(expense_id)
        .execute(pool)
        .await?;
    Ok(receipt_name)
}

pub async fn load_receipt(
    pool: &PgPool,
    expense_id: Uuid,
) -> Result<(String, Vec<u8>), FinanceExpenseError> {
    let receipt_name: Option<String> =
        sqlx::query_scalar("SELECT receipt_name FROM finance_expenses WHERE id = $1")
            .bind(expense_id)
            .fetch_optional(pool)
            .await?
            .flatten();
    read_receipt(&receipt_path(expense_id), receipt_name).await
}

pub async fn delete_receipt(pool: &PgPool, expense_id: Uuid) -> Result<(), FinanceExpenseError> {
    let updated = sqlx::query(
        "UPDATE finance_expenses SET receipt_name = NULL WHERE id = $1 AND receipt_name IS NOT NULL",
    )
    .bind(expense_id)
    .execute(pool)
    .await?;
    if updated.rows_affected() == 0 {
        ensure_band_expense(pool, expense_id).await?;
    }
    remove_receipt_file(expense_id).await;
    Ok(())
}

pub async fn remove_receipt_file(expense_id: Uuid) {
    remove_receipt_at(&receipt_path(expense_id)).await;
}

pub async fn save_private_receipt(
    pool: &PgPool,
    member_id: Uuid,
    expense_id: Uuid,
    filename: &str,
    bytes: &[u8],
) -> Result<String, FinanceExpenseError> {
    let receipt_name = validate_receipt(filename, bytes)?;
    ensure_private_expense(pool, member_id, expense_id).await?;
    write_receipt(&private_receipt_path(expense_id), bytes).await?;
    sqlx::query(
        "UPDATE finance_private_expenses SET receipt_name = $1 WHERE id = $2 AND member_id = $3",
    )
    .bind(&receipt_name)
    .bind(expense_id)
    .bind(member_id)
    .execute(pool)
    .await?;
    Ok(receipt_name)
}

pub async fn load_private_receipt(
    pool: &PgPool,
    member_id: Uuid,
    expense_id: Uuid,
) -> Result<(String, Vec<u8>), FinanceExpenseError> {
    let receipt_name: Option<String> = sqlx::query_scalar(
        "SELECT receipt_name FROM finance_private_expenses WHERE id = $1 AND member_id = $2",
    )
    .bind(expense_id)
    .bind(member_id)
    .fetch_optional(pool)
    .await?
    .flatten();
    read_receipt(&private_receipt_path(expense_id), receipt_name).await
}

pub async fn delete_private_receipt(
    pool: &PgPool,
    member_id: Uuid,
    expense_id: Uuid,
) -> Result<(), FinanceExpenseError> {
    ensure_private_expense(pool, member_id, expense_id).await?;
    sqlx::query(
        "UPDATE finance_private_expenses SET receipt_name = NULL WHERE id = $1 AND member_id = $2",
    )
    .bind(expense_id)
    .bind(member_id)
    .execute(pool)
    .await?;
    remove_private_receipt_file(expense_id).await;
    Ok(())
}

pub async fn remove_private_receipt_file(expense_id: Uuid) {
    remove_receipt_at(&private_receipt_path(expense_id)).await;
}

fn receipt_path_for(expense_id: Uuid, private: bool) -> PathBuf {
    let dir = if private {
        "uploads/finance/private"
    } else {
        "uploads/finance"
    };
    PathBuf::from(dir).join(format!("{expense_id}.pdf"))
}

async fn read_receipt(
    path: &Path,
    receipt_name: Option<String>,
) -> Result<(String, Vec<u8>), FinanceExpenseError> {
    let Some(receipt_name) = receipt_name else {
        return Err(FinanceExpenseError::NotFound);
    };
    let bytes = tokio::fs::read(path)
        .await
        .map_err(|_| FinanceExpenseError::NotFound)?;
    Ok((receipt_name, bytes))
}

async fn ensure_band_expense(pool: &PgPool, expense_id: Uuid) -> Result<(), FinanceExpenseError> {
    let exists: Option<Uuid> = sqlx::query_scalar("SELECT id FROM finance_expenses WHERE id = $1")
        .bind(expense_id)
        .fetch_optional(pool)
        .await?;
    exists.map(|_| ()).ok_or(FinanceExpenseError::NotFound)
}

async fn ensure_private_expense(
    pool: &PgPool,
    member_id: Uuid,
    expense_id: Uuid,
) -> Result<(), FinanceExpenseError> {
    let exists: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM finance_private_expenses WHERE id = $1 AND member_id = $2",
    )
    .bind(expense_id)
    .bind(member_id)
    .fetch_optional(pool)
    .await?;
    exists.map(|_| ()).ok_or(FinanceExpenseError::NotFound)
}

async fn write_receipt(path: &Path, bytes: &[u8]) -> Result<(), FinanceExpenseError> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|error| FinanceExpenseError::Io(error.to_string()))?;
    }
    tokio::fs::write(path, bytes)
        .await
        .map_err(|error| FinanceExpenseError::Io(error.to_string()))
}

async fn remove_receipt_at(path: &Path) {
    let _ = tokio::fs::remove_file(path).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ExpenseDraft, FinanceExpense, Member, MemberRole};
    use chrono::NaiveDate;

    #[sqlx::test(migrations = "./migrations")]
    async fn receipts_are_stored_replaced_and_removed_with_the_expense(pool: PgPool) {
        let payer = Member::create(&pool, "Anna", MemberRole::Participant)
            .await
            .unwrap();
        let id = FinanceExpense::save(
            &pool,
            &ExpenseDraft {
                id: None,
                description: "Proberaum".into(),
                amount_cents: 12_000,
                spent_on: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
                paid_by: payer.id,
            },
        )
        .await
        .unwrap();

        assert!(matches!(
            save_receipt(&pool, id, "notes.txt", b"not a pdf").await,
            Err(FinanceExpenseError::Invalid(_))
        ));

        let name = save_receipt(&pool, id, "Miete.pdf", b"%PDF-1.4 receipt")
            .await
            .unwrap();
        assert_eq!(name, "Miete.pdf");
        let detail = FinanceExpense::get(&pool, id).await.unwrap();
        assert_eq!(detail.receipt_name.as_deref(), Some("Miete.pdf"));
        let (loaded_name, bytes) = load_receipt(&pool, id).await.unwrap();
        assert_eq!(loaded_name, "Miete.pdf");
        assert_eq!(bytes, b"%PDF-1.4 receipt");

        save_receipt(&pool, id, "Neu.pdf", b"%PDF-1.7 next")
            .await
            .unwrap();
        let (_, bytes) = load_receipt(&pool, id).await.unwrap();
        assert_eq!(bytes, b"%PDF-1.7 next");

        delete_receipt(&pool, id).await.unwrap();
        assert!(
            FinanceExpense::get(&pool, id)
                .await
                .unwrap()
                .receipt_name
                .is_none()
        );
        assert!(load_receipt(&pool, id).await.is_err());

        save_receipt(&pool, id, "Miete.pdf", b"%PDF-1.4 receipt")
            .await
            .unwrap();
        FinanceExpense::delete(&pool, id).await.unwrap();
        assert!(!receipt_path(id).exists());
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn private_receipts_stay_with_their_owner(pool: PgPool) {
        let owner = Member::create(&pool, "Anna", MemberRole::Participant)
            .await
            .unwrap();
        let other = Member::create(&pool, "Ben", MemberRole::Admin)
            .await
            .unwrap();
        let id = crate::models::FinancePrivate::save(
            &pool,
            owner.id,
            &crate::models::PrivateExpenseDraft {
                id: None,
                description: "Saiten".into(),
                amount_cents: 2_500,
                spent_on: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            },
        )
        .await
        .unwrap();

        save_private_receipt(&pool, owner.id, id, "Saiten.pdf", b"%PDF-1.4 private")
            .await
            .unwrap();
        assert!(matches!(
            load_private_receipt(&pool, other.id, id).await,
            Err(FinanceExpenseError::NotFound)
        ));
        assert!(matches!(
            save_private_receipt(&pool, other.id, id, "Fremd.pdf", b"%PDF-1.4 other").await,
            Err(FinanceExpenseError::NotFound)
        ));
        let (name, bytes) = load_private_receipt(&pool, owner.id, id).await.unwrap();
        assert_eq!(name, "Saiten.pdf");
        assert_eq!(bytes, b"%PDF-1.4 private");

        crate::models::FinancePrivate::delete(&pool, owner.id, id)
            .await
            .unwrap();
        assert!(!private_receipt_path(id).exists());
    }
}
