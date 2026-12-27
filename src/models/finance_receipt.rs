use super::finance_expense::FinanceExpenseError;
use sqlx::PgPool;
use std::path::PathBuf;
use uuid::Uuid;

pub use super::finance_expense::MAX_RECEIPT_BYTES;

pub fn receipt_path(expense_id: Uuid) -> PathBuf {
    PathBuf::from("uploads/finance").join(format!("{expense_id}.pdf"))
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
    let exists: Option<Uuid> = sqlx::query_scalar("SELECT id FROM finance_expenses WHERE id = $1")
        .bind(expense_id)
        .fetch_optional(pool)
        .await?;
    if exists.is_none() {
        return Err(FinanceExpenseError::NotFound);
    }

    let path = receipt_path(expense_id);
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|error| FinanceExpenseError::Io(error.to_string()))?;
    }
    tokio::fs::write(&path, bytes)
        .await
        .map_err(|error| FinanceExpenseError::Io(error.to_string()))?;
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
    let Some(receipt_name) = receipt_name else {
        return Err(FinanceExpenseError::NotFound);
    };
    let bytes = tokio::fs::read(receipt_path(expense_id))
        .await
        .map_err(|_| FinanceExpenseError::NotFound)?;
    Ok((receipt_name, bytes))
}

pub async fn delete_receipt(pool: &PgPool, expense_id: Uuid) -> Result<(), FinanceExpenseError> {
    let updated = sqlx::query(
        "UPDATE finance_expenses SET receipt_name = NULL WHERE id = $1 AND receipt_name IS NOT NULL",
    )
    .bind(expense_id)
    .execute(pool)
    .await?;
    if updated.rows_affected() == 0 {
        let exists: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM finance_expenses WHERE id = $1")
                .bind(expense_id)
                .fetch_optional(pool)
                .await?;
        if exists.is_none() {
            return Err(FinanceExpenseError::NotFound);
        }
    }
    remove_receipt_file(expense_id).await;
    Ok(())
}

pub async fn remove_receipt_file(expense_id: Uuid) {
    let _ = tokio::fs::remove_file(receipt_path(expense_id)).await;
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
}
