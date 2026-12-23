use super::MemberRole;
#[cfg(feature = "ssr")]
use super::finance_books;
#[cfg(feature = "ssr")]
use super::finance_expense::validate_description;
#[cfg(feature = "ssr")]
use super::finance_load;
#[cfg(feature = "ssr")]
use super::finance_write;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[cfg(feature = "ssr")]
use sqlx::PgPool;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinancePerson {
    pub id: Uuid,
    pub name: String,
    pub role: MemberRole,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenExpense {
    pub id: Uuid,
    pub description: String,
    pub paid_by_name: String,
    pub open_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigCost {
    pub id: Uuid,
    pub description: String,
    pub amount_cents: i64,
    pub paid_by: Option<Uuid>,
    pub paid_by_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigRepayment {
    pub expense_id: Uuid,
    pub description: String,
    pub paid_by_name: String,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigClaim {
    pub member_id: Uuid,
    pub name: String,
    pub is_partner: bool,
    pub share_cents: i64,
    pub repayment_share_cents: i64,
    pub reimbursement_cents: i64,
    pub claim_cents: i64,
    pub carry_cents: i64,
    pub due_cents: i64,
    pub paid_cents: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigDetail {
    pub id: Uuid,
    pub name: String,
    pub played_on: NaiveDate,
    pub fee_cents: Option<i64>,
    pub deduction_cents: i64,
    pub costs: Vec<GigCost>,
    pub repayments: Vec<GigRepayment>,
    pub member_ids: Vec<Uuid>,
    pub claims: Vec<GigClaim>,
    pub open_expenses: Vec<OpenExpense>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigFormGig {
    pub id: Uuid,
    pub name: String,
    pub played_on: NaiveDate,
    pub fee_cents: Option<i64>,
    pub costs: Vec<GigCost>,
    pub repayments: Vec<GigRepaymentDraft>,
    pub member_ids: Vec<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigCostDraft {
    pub description: String,
    pub amount_cents: i64,
    pub paid_by: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigRepaymentDraft {
    pub expense_id: Uuid,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigPayoutDraft {
    pub member_id: Uuid,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigDraft {
    pub id: Option<Uuid>,
    pub name: String,
    pub played_on: NaiveDate,
    pub fee_cents: Option<i64>,
    pub member_ids: Vec<Uuid>,
    pub costs: Vec<GigCostDraft>,
    pub repayments: Vec<GigRepaymentDraft>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigFormData {
    pub people: Vec<FinancePerson>,
    pub open_expenses: Vec<OpenExpense>,
    pub gig: Option<GigFormGig>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinanceGigRow {
    pub id: Uuid,
    pub name: String,
    pub date: NaiveDate,
    pub fee_cents: Option<i64>,
    pub deduction_cents: i64,
    pub unpaid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinanceExpenseRow {
    pub id: Uuid,
    pub description: String,
    pub date: NaiveDate,
    pub amount_cents: i64,
    pub open_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinanceOpenPayout {
    pub member_id: Uuid,
    pub name: String,
    pub open_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinanceOverview {
    pub year: i32,
    pub years: Vec<i32>,
    pub income_cents: i64,
    pub expense_cents: i64,
    pub result_cents: i64,
    pub gig_cost_cents: i64,
    pub member_share_cents: i64,
    pub missing_fee_count: i64,
    pub open_payouts: Vec<FinanceOpenPayout>,
    pub gigs: Vec<FinanceGigRow>,
    pub expenses: Vec<FinanceExpenseRow>,
}

#[cfg(feature = "ssr")]
#[derive(Debug, thiserror::Error)]
pub enum FinanceGigError {
    #[error("{0}")]
    Invalid(&'static str),
    #[error("Gig not found")]
    NotFound,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[cfg(feature = "ssr")]
pub struct FinanceGig;

#[cfg(feature = "ssr")]
impl FinanceGig {
    pub async fn overview(pool: &PgPool, year: i32) -> Result<FinanceOverview, FinanceGigError> {
        finance_books::overview(pool, year).await
    }

    pub async fn form_data(
        pool: &PgPool,
        gig_id: Option<Uuid>,
    ) -> Result<GigFormData, FinanceGigError> {
        let (gig, extra_ids) = match gig_id {
            Some(id) => {
                let (gig, extra_ids) = finance_load::load_form_gig(pool, id).await?;
                (Some(gig), extra_ids)
            }
            None => (None, Vec::new()),
        };
        Ok(GigFormData {
            people: finance_load::load_people(pool, &extra_ids).await?,
            open_expenses: finance_load::load_open_expenses(pool, gig_id).await?,
            gig,
        })
    }

    pub async fn get(pool: &PgPool, id: Uuid) -> Result<GigDetail, FinanceGigError> {
        finance_books::get(pool, id).await
    }

    pub async fn save(pool: &PgPool, draft: &GigDraft) -> Result<Uuid, FinanceGigError> {
        let name = validate_text(&draft.name)?;
        if draft.fee_cents.is_some_and(|fee_cents| fee_cents < 0) {
            return Err(FinanceGigError::Invalid("The fee cannot be negative"));
        }
        if draft.fee_cents.is_none() && !draft.repayments.is_empty() {
            return Err(FinanceGigError::Invalid(
                "Enter the fee before recording repayments",
            ));
        }
        if draft.fee_cents.is_none()
            && let Some(id) = draft.id
            && !finance_load::load_payouts(pool, id).await?.is_empty()
        {
            return Err(FinanceGigError::Invalid(
                "The fee cannot be removed after payouts are saved",
            ));
        }
        for cost in &draft.costs {
            validate_text(&cost.description)?;
            if cost.amount_cents <= 0 {
                return Err(FinanceGigError::Invalid("Enter a cost greater than zero"));
            }
        }

        let mut transaction = pool.begin().await?;
        let gig_id = if let Some(id) = draft.id {
            finance_write::lock_gig(&mut transaction, id).await?;
            sqlx::query(
                "UPDATE finance_gigs SET name = $1, played_on = $2, fee_cents = $3 WHERE id = $4",
            )
            .bind(&name)
            .bind(draft.played_on)
            .bind(draft.fee_cents)
            .bind(id)
            .execute(&mut *transaction)
            .await?;
            id
        } else {
            let id = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO finance_gigs (id, name, played_on, fee_cents) VALUES ($1, $2, $3, $4)",
            )
            .bind(id)
            .bind(&name)
            .bind(draft.played_on)
            .bind(draft.fee_cents)
            .execute(&mut *transaction)
            .await?;
            finance_write::insert_current_partners(&mut transaction, id).await?;
            id
        };

        finance_write::replace_member_shares(&mut transaction, gig_id, &draft.member_ids).await?;
        finance_write::replace_costs(&mut transaction, gig_id, &draft.costs).await?;
        finance_write::replace_repayments(&mut transaction, gig_id, draft).await?;
        transaction.commit().await?;
        Ok(gig_id)
    }

    pub async fn save_payouts(
        pool: &PgPool,
        gig_id: Uuid,
        payouts: &[GigPayoutDraft],
    ) -> Result<(), FinanceGigError> {
        let detail = Self::get(pool, gig_id).await?;
        if detail.fee_cents.is_none() {
            return Err(FinanceGigError::Invalid(
                "Enter the fee before recording payouts",
            ));
        }
        let mut seen = Vec::new();
        for payout in payouts {
            if payout.amount_cents < 0 {
                return Err(FinanceGigError::Invalid(
                    "The paid amount cannot be negative",
                ));
            }
            if seen.contains(&payout.member_id) {
                return Err(FinanceGigError::Invalid(
                    "Each person can have only one paid amount",
                ));
            }
            if detail
                .claims
                .iter()
                .all(|claim| claim.member_id != payout.member_id)
            {
                return Err(FinanceGigError::Invalid(
                    "Choose a person from this gig settlement",
                ));
            }
            seen.push(payout.member_id);
        }

        let mut transaction = pool.begin().await?;
        finance_write::lock_gig(&mut transaction, gig_id).await?;
        sqlx::query("DELETE FROM finance_gig_payouts WHERE gig_id = $1")
            .bind(gig_id)
            .execute(&mut *transaction)
            .await?;
        for payout in payouts {
            sqlx::query(
                "INSERT INTO finance_gig_payouts (gig_id, member_id, amount_cents) VALUES ($1, $2, $3)",
            )
            .bind(gig_id)
            .bind(payout.member_id)
            .bind(payout.amount_cents)
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    pub async fn delete(pool: &PgPool, id: Uuid) -> Result<(), FinanceGigError> {
        let deleted = sqlx::query("DELETE FROM finance_gigs WHERE id = $1")
            .bind(id)
            .execute(pool)
            .await?;
        if deleted.rows_affected() == 0 {
            Err(FinanceGigError::NotFound)
        } else {
            Ok(())
        }
    }
}

#[cfg(feature = "ssr")]
fn validate_text(value: &str) -> Result<String, FinanceGigError> {
    validate_description(value)
        .map_err(|_| FinanceGigError::Invalid("Enter a description with 1 to 80 characters"))
}

#[cfg(all(test, feature = "ssr"))]
#[path = "finance_gig_tests.rs"]
mod tests;
