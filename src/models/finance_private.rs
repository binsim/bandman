use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[cfg(feature = "ssr")]
use super::finance_expense::{FinanceExpenseError, validate_amount, validate_description};
#[cfg(feature = "ssr")]
use sqlx::PgPool;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]
pub struct PrivateExpenseRow {
    pub id: Uuid,
    pub description: String,
    pub date: NaiveDate,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]
pub struct PrivateExpenseDetail {
    pub id: Uuid,
    pub description: String,
    pub amount_cents: i64,
    pub spent_on: NaiveDate,
    pub receipt_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivateExpenseDraft {
    pub id: Option<Uuid>,
    pub description: String,
    pub amount_cents: i64,
    pub spent_on: NaiveDate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivateOverview {
    pub years: Vec<i32>,
    pub total_cents: i64,
    pub expenses: Vec<PrivateExpenseRow>,
}

#[cfg(feature = "ssr")]
pub struct FinancePrivate;

#[cfg(feature = "ssr")]
impl FinancePrivate {
    pub async fn overview(
        pool: &PgPool,
        member_id: Uuid,
        year: i32,
    ) -> Result<PrivateOverview, FinanceExpenseError> {
        let expenses = sqlx::query_as::<_, PrivateExpenseRow>(
            r#"
            SELECT id, description, spent_on AS date, amount_cents
            FROM finance_private_expenses
            WHERE member_id = $1 AND EXTRACT(YEAR FROM spent_on)::INT = $2
            ORDER BY spent_on DESC, description
            "#,
        )
        .bind(member_id)
        .bind(year)
        .fetch_all(pool)
        .await?;
        let total_cents = expenses.iter().map(|item| item.amount_cents).sum();
        Ok(PrivateOverview {
            years: crate::models::finance_gig::load_years(pool, year, member_id).await?,
            total_cents,
            expenses,
        })
    }

    pub async fn get(
        pool: &PgPool,
        member_id: Uuid,
        id: Uuid,
    ) -> Result<PrivateExpenseDetail, FinanceExpenseError> {
        sqlx::query_as::<_, PrivateExpenseDetail>(
            r#"
            SELECT id, description, amount_cents, spent_on, receipt_name
            FROM finance_private_expenses
            WHERE id = $1 AND member_id = $2
            "#,
        )
        .bind(id)
        .bind(member_id)
        .fetch_optional(pool)
        .await?
        .ok_or(FinanceExpenseError::NotFound)
    }

    pub async fn save(
        pool: &PgPool,
        member_id: Uuid,
        draft: &PrivateExpenseDraft,
    ) -> Result<Uuid, FinanceExpenseError> {
        let description = validate_description(&draft.description)?;
        validate_amount(draft.amount_cents)?;

        if let Some(id) = draft.id {
            let updated = sqlx::query(
                r#"
                UPDATE finance_private_expenses
                SET description = $1, amount_cents = $2, spent_on = $3
                WHERE id = $4 AND member_id = $5
                "#,
            )
            .bind(&description)
            .bind(draft.amount_cents)
            .bind(draft.spent_on)
            .bind(id)
            .bind(member_id)
            .execute(pool)
            .await?;
            if updated.rows_affected() == 0 {
                return Err(FinanceExpenseError::NotFound);
            }
            Ok(id)
        } else {
            let id = Uuid::new_v4();
            sqlx::query(
                r#"
                INSERT INTO finance_private_expenses
                    (id, member_id, description, amount_cents, spent_on)
                VALUES ($1, $2, $3, $4, $5)
                "#,
            )
            .bind(id)
            .bind(member_id)
            .bind(&description)
            .bind(draft.amount_cents)
            .bind(draft.spent_on)
            .execute(pool)
            .await?;
            Ok(id)
        }
    }

    pub async fn delete(
        pool: &PgPool,
        member_id: Uuid,
        id: Uuid,
    ) -> Result<(), FinanceExpenseError> {
        let deleted =
            sqlx::query("DELETE FROM finance_private_expenses WHERE id = $1 AND member_id = $2")
                .bind(id)
                .bind(member_id)
                .execute(pool)
                .await?;
        if deleted.rows_affected() == 0 {
            return Err(FinanceExpenseError::NotFound);
        }
        super::finance_expense::remove_receipt_file(id, true).await;
        Ok(())
    }

    pub async fn save_receipt(
        pool: &PgPool,
        member_id: Uuid,
        expense_id: Uuid,
        filename: &str,
        bytes: &[u8],
    ) -> Result<String, FinanceExpenseError> {
        super::finance_expense::save_receipt_file(
            pool,
            expense_id,
            filename,
            bytes,
            Some(member_id),
        )
        .await
    }

    pub async fn load_receipt(
        pool: &PgPool,
        member_id: Uuid,
        expense_id: Uuid,
    ) -> Result<(String, Vec<u8>), FinanceExpenseError> {
        super::finance_expense::load_receipt_file(pool, expense_id, Some(member_id)).await
    }

    pub async fn delete_receipt(
        pool: &PgPool,
        member_id: Uuid,
        expense_id: Uuid,
    ) -> Result<(), FinanceExpenseError> {
        super::finance_expense::delete_receipt_file(pool, expense_id, Some(member_id)).await
    }
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::*;
    use crate::models::{Member, MemberRole};

    fn draft(description: &str, amount_cents: i64) -> PrivateExpenseDraft {
        PrivateExpenseDraft {
            id: None,
            description: description.into(),
            amount_cents,
            spent_on: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
        }
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn private_expenses_stay_with_their_owner(pool: PgPool) {
        let owner = Member::create(&pool, "Anna", MemberRole::Participant)
            .await
            .unwrap();
        let other = Member::create(&pool, "Ben", MemberRole::Admin)
            .await
            .unwrap();
        let id = FinancePrivate::save(&pool, owner.id, &draft("Saiten", 2_500))
            .await
            .unwrap();

        let saved = FinancePrivate::get(&pool, owner.id, id).await.unwrap();
        assert_eq!(saved.amount_cents, 2_500);
        assert!(matches!(
            FinancePrivate::get(&pool, other.id, id).await,
            Err(FinanceExpenseError::NotFound)
        ));

        let overview = FinancePrivate::overview(&pool, owner.id, 2026)
            .await
            .unwrap();
        assert_eq!(overview.total_cents, 2_500);
        assert_eq!(overview.expenses.len(), 1);
        let hidden = FinancePrivate::overview(&pool, other.id, 2026)
            .await
            .unwrap();
        assert_eq!(hidden.total_cents, 0);
        assert!(hidden.expenses.is_empty());

        assert!(matches!(
            FinancePrivate::save(
                &pool,
                other.id,
                &PrivateExpenseDraft {
                    id: Some(id),
                    description: "Fremd".into(),
                    amount_cents: 1_000,
                    spent_on: saved.spent_on,
                },
            )
            .await,
            Err(FinanceExpenseError::NotFound)
        ));
        assert!(matches!(
            FinancePrivate::delete(&pool, other.id, id).await,
            Err(FinanceExpenseError::NotFound)
        ));
        assert!(FinancePrivate::get(&pool, owner.id, id).await.is_ok());

        assert!(matches!(
            Member::delete(&pool, owner.id).await,
            Err(crate::models::member::MemberError::HasFinanceRecords)
        ));

        FinancePrivate::delete(&pool, owner.id, id).await.unwrap();
        assert!(matches!(
            FinancePrivate::get(&pool, owner.id, id).await,
            Err(FinanceExpenseError::NotFound)
        ));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn finance_years_include_gbr_and_own_private_entries(pool: PgPool) {
        let owner = Member::create(&pool, "Anna", MemberRole::Participant)
            .await
            .unwrap();
        let other = Member::create(&pool, "Ben", MemberRole::Admin)
            .await
            .unwrap();
        crate::models::FinanceGig::save(
            &pool,
            &crate::models::GigDraft {
                id: None,
                name: "Stadtfest".into(),
                played_on: NaiveDate::from_ymd_opt(2025, 6, 12).unwrap(),
                fee_cents: Some(10_000),
                member_ids: vec![],
                costs: vec![],
                repayments: vec![],
            },
        )
        .await
        .unwrap();
        FinancePrivate::save(
            &pool,
            owner.id,
            &PrivateExpenseDraft {
                id: None,
                description: "Saiten".into(),
                amount_cents: 2_500,
                spent_on: NaiveDate::from_ymd_opt(2024, 3, 1).unwrap(),
            },
        )
        .await
        .unwrap();

        let gbr = crate::models::FinanceGig::overview(&pool, owner.id, 2026)
            .await
            .unwrap();
        let private = FinancePrivate::overview(&pool, owner.id, 2026)
            .await
            .unwrap();
        assert_eq!(gbr.years, private.years);
        assert!(gbr.years.contains(&2025));
        assert!(gbr.years.contains(&2024));

        let other_years = FinancePrivate::overview(&pool, other.id, 2026)
            .await
            .unwrap()
            .years;
        assert!(other_years.contains(&2025));
        assert!(!other_years.contains(&2024));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn private_expenses_reject_invalid_drafts(pool: PgPool) {
        let owner = Member::create(&pool, "Anna", MemberRole::Participant)
            .await
            .unwrap();
        assert!(matches!(
            FinancePrivate::save(&pool, owner.id, &draft("   ", 2_500)).await,
            Err(FinanceExpenseError::Invalid(_))
        ));
        assert!(matches!(
            FinancePrivate::save(&pool, owner.id, &draft("Saiten", 0)).await,
            Err(FinanceExpenseError::Invalid(_))
        ));
    }
}
