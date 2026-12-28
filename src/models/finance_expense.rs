use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const MAX_RECEIPT_BYTES: usize = 10 * 1024 * 1024;

#[cfg(feature = "ssr")]
use sqlx::{PgPool, Postgres, Transaction};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpenseRepayment {
    pub gig_id: Uuid,
    pub gig_name: String,
    pub played_on: NaiveDate,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpenseDetail {
    pub id: Uuid,
    pub description: String,
    pub amount_cents: i64,
    pub spent_on: NaiveDate,
    pub paid_by: Uuid,
    pub paid_by_name: String,
    pub repaid_cents: i64,
    pub repayments: Vec<ExpenseRepayment>,
    pub receipt_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpenseDraft {
    pub id: Option<Uuid>,
    pub description: String,
    pub amount_cents: i64,
    pub spent_on: NaiveDate,
    pub paid_by: Uuid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpenseFormData {
    pub people: Vec<crate::models::FinancePerson>,
    pub expense: Option<ExpenseDetail>,
}

#[cfg(feature = "ssr")]
#[derive(Debug, thiserror::Error)]
pub enum FinanceExpenseError {
    #[error("{0}")]
    Invalid(&'static str),
    #[error("Expense not found")]
    NotFound,
    #[error("This expense already has repayments and cannot be deleted")]
    HasRepayments,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("{0}")]
    Io(String),
}

#[cfg(feature = "ssr")]
pub struct FinanceExpense;

#[cfg(feature = "ssr")]
impl FinanceExpense {
    pub async fn form_data(
        pool: &PgPool,
        expense_id: Option<Uuid>,
    ) -> Result<ExpenseFormData, FinanceExpenseError> {
        let expense = match expense_id {
            Some(id) => Some(Self::get(pool, id).await?),
            None => None,
        };
        let extra_ids = expense
            .as_ref()
            .map(|expense| vec![expense.paid_by])
            .unwrap_or_default();
        Ok(ExpenseFormData {
            people: crate::models::finance_load::load_people(pool, &extra_ids).await?,
            expense,
        })
    }

    pub async fn get(pool: &PgPool, id: Uuid) -> Result<ExpenseDetail, FinanceExpenseError> {
        let row = sqlx::query_as::<_, ExpenseRow>(
            r#"
            SELECT e.id, e.description, e.amount_cents, e.spent_on, e.paid_by, m.name AS paid_by_name,
                   COALESCE(SUM(r.amount_cents), 0)::BIGINT AS repaid_cents, e.receipt_name
            FROM finance_expenses e
            JOIN members m ON m.id = e.paid_by
            LEFT JOIN finance_repayments r ON r.expense_id = e.id
            WHERE e.id = $1
            GROUP BY e.id, m.name
            "#,
        )
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or(FinanceExpenseError::NotFound)?;

        let repayments = sqlx::query_as::<_, RepaymentRow>(
            r#"
            SELECT r.gig_id, g.name AS gig_name, g.played_on, r.amount_cents
            FROM finance_repayments r
            JOIN finance_gigs g ON g.id = r.gig_id
            WHERE r.expense_id = $1
            ORDER BY g.played_on DESC, g.name
            "#,
        )
        .bind(id)
        .fetch_all(pool)
        .await?;

        Ok(ExpenseDetail {
            id: row.id,
            description: row.description,
            amount_cents: row.amount_cents,
            spent_on: row.spent_on,
            paid_by: row.paid_by,
            paid_by_name: row.paid_by_name,
            repaid_cents: row.repaid_cents,
            receipt_name: row.receipt_name,
            repayments: repayments
                .into_iter()
                .map(|item| ExpenseRepayment {
                    gig_id: item.gig_id,
                    gig_name: item.gig_name,
                    played_on: item.played_on,
                    amount_cents: item.amount_cents,
                })
                .collect(),
        })
    }

    pub async fn save(pool: &PgPool, draft: &ExpenseDraft) -> Result<Uuid, FinanceExpenseError> {
        let description = validate_description(&draft.description)?;
        validate_amount(draft.amount_cents)?;

        let mut transaction = pool.begin().await?;
        crate::models::finance_write::lock_books(&mut transaction).await?;
        ensure_payer(&mut transaction, draft.paid_by, draft.id).await?;

        let id = if let Some(id) = draft.id {
            let current = lock_expense(&mut transaction, id).await?;
            if current.repaid_cents > 0 && draft.paid_by != current.paid_by {
                return Err(FinanceExpenseError::Invalid(
                    "The payer cannot change after a repayment",
                ));
            }
            if draft.amount_cents < current.repaid_cents {
                return Err(FinanceExpenseError::Invalid(
                    "The amount cannot be lower than the repayments already made",
                ));
            }
            sqlx::query(
                r#"
                UPDATE finance_expenses
                SET description = $1, amount_cents = $2, spent_on = $3, paid_by = $4
                WHERE id = $5
                "#,
            )
            .bind(&description)
            .bind(draft.amount_cents)
            .bind(draft.spent_on)
            .bind(draft.paid_by)
            .bind(id)
            .execute(&mut *transaction)
            .await?;
            id
        } else {
            let id = Uuid::new_v4();
            sqlx::query(
                r#"
                INSERT INTO finance_expenses (id, description, amount_cents, spent_on, paid_by)
                VALUES ($1, $2, $3, $4, $5)
                "#,
            )
            .bind(id)
            .bind(&description)
            .bind(draft.amount_cents)
            .bind(draft.spent_on)
            .bind(draft.paid_by)
            .execute(&mut *transaction)
            .await?;
            id
        };

        transaction.commit().await?;
        Ok(id)
    }

    pub async fn delete(pool: &PgPool, id: Uuid) -> Result<(), FinanceExpenseError> {
        let mut transaction = pool.begin().await?;
        crate::models::finance_write::lock_books(&mut transaction).await?;
        let current = lock_expense(&mut transaction, id).await?;
        if current.repaid_cents > 0 {
            return Err(FinanceExpenseError::HasRepayments);
        }
        sqlx::query("DELETE FROM finance_expenses WHERE id = $1")
            .bind(id)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        crate::models::finance_receipt::remove_receipt_file(id).await;
        Ok(())
    }
}

#[cfg(feature = "ssr")]
pub(crate) fn validate_description(value: &str) -> Result<String, FinanceExpenseError> {
    super::member::trimmed_short_text(value).ok_or(FinanceExpenseError::Invalid(
        "Enter a description with 1 to 80 characters",
    ))
}

#[cfg(feature = "ssr")]
pub(crate) fn validate_amount(amount_cents: i64) -> Result<(), FinanceExpenseError> {
    if amount_cents <= 0 {
        Err(FinanceExpenseError::Invalid(
            "Enter an amount greater than zero",
        ))
    } else {
        Ok(())
    }
}

#[cfg(feature = "ssr")]
async fn ensure_payer(
    transaction: &mut Transaction<'_, Postgres>,
    paid_by: Uuid,
    expense_id: Option<Uuid>,
) -> Result<(), FinanceExpenseError> {
    let allowed: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS(
            SELECT 1 FROM members
            WHERE id = $1 AND (active = TRUE OR id = (
                SELECT paid_by FROM finance_expenses WHERE id = $2
            ))
        )
        "#,
    )
    .bind(paid_by)
    .bind(expense_id)
    .fetch_one(&mut **transaction)
    .await?;
    if allowed {
        Ok(())
    } else {
        Err(FinanceExpenseError::Invalid("Choose who paid this expense"))
    }
}

#[cfg(feature = "ssr")]
async fn lock_expense(
    transaction: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> Result<LockedExpense, FinanceExpenseError> {
    let paid_by = sqlx::query_scalar::<_, Uuid>(
        "SELECT paid_by FROM finance_expenses WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut **transaction)
    .await?
    .ok_or(FinanceExpenseError::NotFound)?;
    let repaid_cents = sqlx::query_scalar::<_, i64>(
            "SELECT COALESCE(SUM(amount_cents), 0)::BIGINT FROM finance_repayments WHERE expense_id = $1",
        )
        .bind(id)
        .fetch_one(&mut **transaction)
        .await?;
    Ok(LockedExpense {
        paid_by,
        repaid_cents,
    })
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct ExpenseRow {
    id: Uuid,
    description: String,
    amount_cents: i64,
    spent_on: NaiveDate,
    paid_by: Uuid,
    paid_by_name: String,
    repaid_cents: i64,
    receipt_name: Option<String>,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct RepaymentRow {
    gig_id: Uuid,
    gig_name: String,
    played_on: NaiveDate,
    amount_cents: i64,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct LockedExpense {
    paid_by: Uuid,
    repaid_cents: i64,
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::*;
    use crate::models::{Member, MemberRole};

    #[sqlx::test(migrations = "./migrations")]
    async fn expenses_can_be_saved_and_block_delete_after_repayment(pool: PgPool) {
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

        let saved = FinanceExpense::get(&pool, id).await.unwrap();
        assert_eq!(saved.amount_cents, 12_000);
        assert_eq!(saved.repaid_cents, 0);

        crate::models::FinanceGig::save(
            &pool,
            &crate::models::GigDraft {
                id: None,
                name: "Stadtfest".into(),
                played_on: NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                fee_cents: Some(100_000),
                member_ids: vec![],
                costs: vec![],
                repayments: vec![crate::models::GigRepaymentDraft {
                    expense_id: id,
                    amount_cents: 4_000,
                }],
            },
        )
        .await
        .unwrap();

        assert!(matches!(
            FinanceExpense::delete(&pool, id).await,
            Err(FinanceExpenseError::HasRepayments)
        ));
        assert!(matches!(
            FinanceExpense::save(
                &pool,
                &ExpenseDraft {
                    id: Some(id),
                    description: "Proberaum".into(),
                    amount_cents: 3_000,
                    spent_on: saved.spent_on,
                    paid_by: payer.id,
                },
            )
            .await,
            Err(FinanceExpenseError::Invalid(_))
        ));
        let other = Member::create(&pool, "Ben", MemberRole::Participant)
            .await
            .unwrap();
        assert!(matches!(
            FinanceExpense::save(
                &pool,
                &ExpenseDraft {
                    id: Some(id),
                    description: "Proberaum".into(),
                    amount_cents: 12_000,
                    spent_on: saved.spent_on,
                    paid_by: other.id,
                },
            )
            .await,
            Err(FinanceExpenseError::Invalid(_))
        ));
        assert!(matches!(
            Member::delete(&pool, payer.id).await,
            Err(crate::models::member::MemberError::HasFinanceRecords)
        ));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn expenses_reject_invalid_drafts(pool: PgPool) {
        let payer = Member::create(&pool, "Anna", MemberRole::Participant)
            .await
            .unwrap();
        let spent_on = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();

        assert!(matches!(
            FinanceExpense::save(
                &pool,
                &ExpenseDraft {
                    id: None,
                    description: "   ".into(),
                    amount_cents: 12_000,
                    spent_on,
                    paid_by: payer.id,
                },
            )
            .await,
            Err(FinanceExpenseError::Invalid(_))
        ));
        assert!(matches!(
            FinanceExpense::save(
                &pool,
                &ExpenseDraft {
                    id: None,
                    description: "Proberaum".into(),
                    amount_cents: 0,
                    spent_on,
                    paid_by: payer.id,
                },
            )
            .await,
            Err(FinanceExpenseError::Invalid(_))
        ));
    }
}
