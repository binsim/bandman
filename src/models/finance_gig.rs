use super::MemberRole;
#[cfg(feature = "ssr")]
use super::finance_books;
#[cfg(feature = "ssr")]
use super::finance_expense::validate_description;
#[cfg(feature = "ssr")]
use super::finance_split::{SplitCost, SplitPerson, split_gig};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[cfg(feature = "ssr")]
use sqlx::{PgPool, Postgres, Transaction};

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
    pub gig: Option<GigDetail>,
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
        let gig = match gig_id {
            Some(id) => Some(Self::get(pool, id).await?),
            None => None,
        };
        let extra_ids = gig
            .as_ref()
            .map(|gig| {
                gig.claims
                    .iter()
                    .map(|claim| claim.member_id)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Ok(GigFormData {
            people: finance_books::load_people(pool, &extra_ids).await?,
            open_expenses: finance_books::load_open_expenses(pool, gig_id).await?,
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
            && !finance_books::load_payouts(pool, id).await?.is_empty()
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
            lock_gig(&mut transaction, id).await?;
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
            insert_current_partners(&mut transaction, id).await?;
            id
        };

        replace_member_shares(&mut transaction, gig_id, &draft.member_ids).await?;
        replace_costs(&mut transaction, gig_id, &draft.costs).await?;
        replace_repayments(&mut transaction, gig_id, draft).await?;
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
        lock_gig(&mut transaction, gig_id).await?;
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

#[cfg(feature = "ssr")]
async fn insert_current_partners(
    transaction: &mut Transaction<'_, Postgres>,
    gig_id: Uuid,
) -> Result<(), FinanceGigError> {
    let inserted = sqlx::query(
        r#"
        INSERT INTO finance_gig_participants (gig_id, member_id, is_partner)
        SELECT $1, id, TRUE
        FROM members
        WHERE active = TRUE AND role IN ('admin', 'participant')
        "#,
    )
    .bind(gig_id)
    .execute(&mut **transaction)
    .await?;
    if inserted.rows_affected() == 0 {
        Err(FinanceGigError::Invalid(
            "A gig needs at least one GbR partner",
        ))
    } else {
        Ok(())
    }
}

#[cfg(feature = "ssr")]
async fn replace_member_shares(
    transaction: &mut Transaction<'_, Postgres>,
    gig_id: Uuid,
    member_ids: &[Uuid],
) -> Result<(), FinanceGigError> {
    let existing = sqlx::query_scalar::<_, Uuid>(
        "SELECT member_id FROM finance_gig_participants WHERE gig_id = $1 AND is_partner = FALSE",
    )
    .bind(gig_id)
    .fetch_all(&mut **transaction)
    .await?;
    sqlx::query("DELETE FROM finance_gig_participants WHERE gig_id = $1 AND is_partner = FALSE")
        .bind(gig_id)
        .execute(&mut **transaction)
        .await?;
    for member_id in member_ids {
        let allowed: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS(
                SELECT 1 FROM members
                WHERE id = $1 AND role = 'member' AND (active = TRUE OR $1 = ANY($2))
            )
            "#,
        )
        .bind(member_id)
        .bind(&existing)
        .fetch_one(&mut **transaction)
        .await?;
        if !allowed {
            return Err(FinanceGigError::Invalid(
                "Choose valid members for this gig",
            ));
        }
        sqlx::query(
            "INSERT INTO finance_gig_participants (gig_id, member_id, is_partner) VALUES ($1, $2, FALSE)",
        )
        .bind(gig_id)
        .bind(member_id)
        .execute(&mut **transaction)
        .await?;
    }
    Ok(())
}

#[cfg(feature = "ssr")]
async fn replace_costs(
    transaction: &mut Transaction<'_, Postgres>,
    gig_id: Uuid,
    costs: &[GigCostDraft],
) -> Result<(), FinanceGigError> {
    sqlx::query("DELETE FROM finance_gig_costs WHERE gig_id = $1")
        .bind(gig_id)
        .execute(&mut **transaction)
        .await?;
    for cost in costs {
        if let Some(paid_by) = cost.paid_by {
            ensure_person(transaction, paid_by).await?;
        }
        sqlx::query(
            r#"
            INSERT INTO finance_gig_costs (id, gig_id, description, amount_cents, paid_by)
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(gig_id)
        .bind(cost.description.trim())
        .bind(cost.amount_cents)
        .bind(cost.paid_by)
        .execute(&mut **transaction)
        .await?;
    }
    Ok(())
}

#[cfg(feature = "ssr")]
async fn replace_repayments(
    transaction: &mut Transaction<'_, Postgres>,
    gig_id: Uuid,
    draft: &GigDraft,
) -> Result<(), FinanceGigError> {
    let mut expense_ids: Vec<Uuid> = draft
        .repayments
        .iter()
        .map(|item| item.expense_id)
        .collect();
    expense_ids.sort();
    expense_ids.dedup();
    if expense_ids.len() != draft.repayments.len() {
        return Err(FinanceGigError::Invalid(
            "Each expense can be repaid only once per gig",
        ));
    }
    if !expense_ids.is_empty() {
        sqlx::query("SELECT id FROM finance_expenses WHERE id = ANY($1) ORDER BY id FOR UPDATE")
            .bind(&expense_ids)
            .fetch_all(&mut **transaction)
            .await?;
    }

    sqlx::query("DELETE FROM finance_repayments WHERE gig_id = $1")
        .bind(gig_id)
        .execute(&mut **transaction)
        .await?;

    let Some(fee_cents) = draft.fee_cents else {
        return Ok(());
    };

    let repayment_total: i64 = draft.repayments.iter().map(|item| item.amount_cents).sum();
    let cost_total: i64 = draft.costs.iter().map(|cost| cost.amount_cents).sum();
    let participants = sqlx::query_as::<_, SaveParticipantRow>(
        r#"
        SELECT p.member_id, m.name, p.is_partner
        FROM finance_gig_participants p
        JOIN members m ON m.id = p.member_id
        WHERE p.gig_id = $1
        "#,
    )
    .bind(gig_id)
    .fetch_all(&mut **transaction)
    .await?;
    let partners = people_for(&participants, true);
    let members = people_for(&participants, false);
    let split = split_gig(
        fee_cents,
        &partners,
        &members,
        &draft
            .costs
            .iter()
            .map(|cost| SplitCost {
                amount_cents: cost.amount_cents,
                paid_by: cost.paid_by,
            })
            .collect::<Vec<_>>(),
        &[],
    )
    .map_err(FinanceGigError::Invalid)?;
    let member_ids: Vec<Uuid> = members.iter().map(|person| person.id).collect();
    let member_take: i64 = split
        .claims
        .iter()
        .filter(|claim| member_ids.contains(&claim.member_id))
        .map(|claim| claim.share_cents)
        .sum();
    if repayment_total > fee_cents - cost_total - member_take {
        return Err(FinanceGigError::Invalid(
            "Repayments cannot be higher than the fee after costs",
        ));
    }

    for repayment in &draft.repayments {
        let open_cents: Option<i64> = sqlx::query_scalar(
            r#"
            SELECT (e.amount_cents - COALESCE(SUM(r.amount_cents), 0))::BIGINT
            FROM finance_expenses e
            LEFT JOIN finance_repayments r ON r.expense_id = e.id
            WHERE e.id = $1
            GROUP BY e.id
            "#,
        )
        .bind(repayment.expense_id)
        .fetch_optional(&mut **transaction)
        .await?;
        let Some(open_cents) = open_cents else {
            return Err(FinanceGigError::Invalid("Choose an existing expense"));
        };
        if repayment.amount_cents > open_cents {
            return Err(FinanceGigError::Invalid(
                "A repayment cannot be higher than the open amount",
            ));
        }
        sqlx::query(
            "INSERT INTO finance_repayments (gig_id, expense_id, amount_cents) VALUES ($1, $2, $3)",
        )
        .bind(gig_id)
        .bind(repayment.expense_id)
        .bind(repayment.amount_cents)
        .execute(&mut **transaction)
        .await?;
    }
    Ok(())
}

#[cfg(feature = "ssr")]
async fn ensure_person(
    transaction: &mut Transaction<'_, Postgres>,
    member_id: Uuid,
) -> Result<(), FinanceGigError> {
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM members WHERE id = $1)")
        .bind(member_id)
        .fetch_one(&mut **transaction)
        .await?;
    if exists {
        Ok(())
    } else {
        Err(FinanceGigError::Invalid("Choose who paid this cost"))
    }
}

#[cfg(feature = "ssr")]
async fn lock_gig(
    transaction: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> Result<(), FinanceGigError> {
    let found: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM finance_gigs WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut **transaction)
            .await?;
    found.map(|_| ()).ok_or(FinanceGigError::NotFound)
}

#[cfg(feature = "ssr")]
fn people_for(participants: &[SaveParticipantRow], partners: bool) -> Vec<SplitPerson> {
    participants
        .iter()
        .filter(|item| item.is_partner == partners)
        .map(|item| SplitPerson {
            id: item.member_id,
            name: item.name.clone(),
        })
        .collect()
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct SaveParticipantRow {
    member_id: Uuid,
    name: String,
    is_partner: bool,
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::*;
    use crate::models::finance_expense::{ExpenseDraft, FinanceExpense};
    use crate::models::{Member, MemberRole};

    fn gig_draft(name: &str, played_on: NaiveDate, fee_cents: Option<i64>) -> GigDraft {
        GigDraft {
            id: None,
            name: name.into(),
            played_on,
            fee_cents,
            member_ids: vec![],
            costs: vec![],
            repayments: vec![],
        }
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn gig_snapshot_ignores_later_role_changes(pool: PgPool) {
        let anna = Member::create(&pool, "Anna", MemberRole::Participant)
            .await
            .unwrap();
        let gig_id = FinanceGig::save(
            &pool,
            &gig_draft(
                "Stadtfest",
                NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                Some(100_000),
            ),
        )
        .await
        .unwrap();

        let mut later = Member::create(&pool, "Ben", MemberRole::Participant)
            .await
            .unwrap();
        later
            .update_details(&pool, "Ben", MemberRole::Member, true)
            .await
            .unwrap();

        let detail = FinanceGig::get(&pool, gig_id).await.unwrap();
        assert!(detail.claims.iter().any(|claim| claim.member_id == anna.id));
        assert!(
            detail
                .claims
                .iter()
                .all(|claim| claim.member_id != later.id)
        );
        assert_eq!(detail.claims.len(), 2);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn repayments_reduce_the_open_amount_across_gigs(pool: PgPool) {
        let anna = Member::create(&pool, "Anna", MemberRole::Participant)
            .await
            .unwrap();
        let expense_id = FinanceExpense::save(
            &pool,
            &ExpenseDraft {
                id: None,
                description: "Proberaum".into(),
                amount_cents: 12_000,
                spent_on: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
                paid_by: anna.id,
            },
        )
        .await
        .unwrap();

        let first = save_gig(&pool, "Stadtfest", 100_000, expense_id, 4_000)
            .await
            .unwrap();
        let expense = FinanceExpense::get(&pool, expense_id).await.unwrap();
        assert_eq!(expense.repaid_cents, 4_000);

        assert!(matches!(
            save_gig(&pool, "Zu viel", 100_000, expense_id, 9_000).await,
            Err(FinanceGigError::Invalid(_))
        ));

        save_gig(&pool, "Weinfest", 80_000, expense_id, 8_000)
            .await
            .unwrap();
        let expense = FinanceExpense::get(&pool, expense_id).await.unwrap();
        assert_eq!(expense.repaid_cents, 12_000);

        FinanceGig::delete(&pool, first).await.unwrap();
        let expense = FinanceExpense::get(&pool, expense_id).await.unwrap();
        assert_eq!(expense.repaid_cents, 8_000);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn payouts_are_stored_per_person(pool: PgPool) {
        let anna = Member::create(&pool, "Anna", MemberRole::Participant)
            .await
            .unwrap();
        let gig_id = FinanceGig::save(
            &pool,
            &gig_draft(
                "Stadtfest",
                NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                Some(100_000),
            ),
        )
        .await
        .unwrap();

        FinanceGig::save_payouts(
            &pool,
            gig_id,
            &[GigPayoutDraft {
                member_id: anna.id,
                amount_cents: 40_000,
            }],
        )
        .await
        .unwrap();

        let detail = FinanceGig::get(&pool, gig_id).await.unwrap();
        let anna_claim = detail
            .claims
            .iter()
            .find(|claim| claim.member_id == anna.id)
            .unwrap();
        assert_eq!(anna_claim.paid_cents, Some(40_000));
        assert!(
            detail
                .claims
                .iter()
                .filter(|claim| claim.member_id != anna.id)
                .all(|claim| claim.paid_cents.is_none())
        );

        let outsider = Member::create(&pool, "Emil", MemberRole::Member)
            .await
            .unwrap();
        assert!(matches!(
            FinanceGig::save_payouts(
                &pool,
                gig_id,
                &[GigPayoutDraft {
                    member_id: outsider.id,
                    amount_cents: 1_000,
                }],
            )
            .await,
            Err(FinanceGigError::Invalid(_))
        ));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn open_payouts_carry_to_the_next_gig(pool: PgPool) {
        let anna = Member::create(&pool, "Anna", MemberRole::Participant)
            .await
            .unwrap();
        let first = FinanceGig::save(
            &pool,
            &gig_draft(
                "Stadtfest",
                NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                Some(10_000),
            ),
        )
        .await
        .unwrap();
        let first_detail = FinanceGig::get(&pool, first).await.unwrap();
        let anna_first = first_detail
            .claims
            .iter()
            .find(|claim| claim.member_id == anna.id)
            .unwrap();
        let paid_cents = anna_first.claim_cents - 1_000;
        FinanceGig::save_payouts(
            &pool,
            first,
            &[GigPayoutDraft {
                member_id: anna.id,
                amount_cents: paid_cents,
            }],
        )
        .await
        .unwrap();

        let second = FinanceGig::save(
            &pool,
            &gig_draft(
                "Weinfest",
                NaiveDate::from_ymd_opt(2026, 12, 13).unwrap(),
                Some(8_000),
            ),
        )
        .await
        .unwrap();
        let detail = FinanceGig::get(&pool, second).await.unwrap();
        let anna_claim = detail
            .claims
            .iter()
            .find(|claim| claim.member_id == anna.id)
            .unwrap();
        assert_eq!(anna_claim.carry_cents, 1_000);
        assert_eq!(anna_claim.due_cents, anna_claim.claim_cents + 1_000);
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn overview_shows_unpaid_gigs_and_open_payouts(pool: PgPool) {
        let anna = Member::create(&pool, "Anna", MemberRole::Participant)
            .await
            .unwrap();
        let gig_id = FinanceGig::save(
            &pool,
            &gig_draft(
                "Stadtfest",
                NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                Some(10_000),
            ),
        )
        .await
        .unwrap();
        let detail = FinanceGig::get(&pool, gig_id).await.unwrap();
        let anna_claim = detail
            .claims
            .iter()
            .find(|claim| claim.member_id == anna.id)
            .unwrap()
            .claim_cents;

        let overview = FinanceGig::overview(&pool, 2026).await.unwrap();
        assert!(
            overview
                .gigs
                .iter()
                .any(|gig| gig.id == gig_id && gig.unpaid)
        );
        assert_eq!(
            overview
                .open_payouts
                .iter()
                .find(|item| item.member_id == anna.id)
                .map(|item| item.open_cents),
            Some(anna_claim)
        );

        let payouts = detail
            .claims
            .iter()
            .map(|claim| GigPayoutDraft {
                member_id: claim.member_id,
                amount_cents: if claim.member_id == anna.id {
                    claim.claim_cents - 1_000
                } else {
                    claim.claim_cents
                },
            })
            .collect::<Vec<_>>();
        FinanceGig::save_payouts(&pool, gig_id, &payouts)
            .await
            .unwrap();

        let overview = FinanceGig::overview(&pool, 2026).await.unwrap();
        assert!(
            overview
                .gigs
                .iter()
                .any(|gig| gig.id == gig_id && !gig.unpaid)
        );
        assert_eq!(
            overview
                .open_payouts
                .iter()
                .find(|item| item.member_id == anna.id)
                .map(|item| item.open_cents),
            Some(1_000)
        );

        let other_year = FinanceGig::overview(&pool, 2025).await.unwrap();
        assert!(other_year.gigs.iter().all(|gig| gig.id != gig_id));
        assert_eq!(
            other_year
                .open_payouts
                .iter()
                .find(|item| item.member_id == anna.id)
                .map(|item| item.open_cents),
            Some(1_000)
        );
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn planned_gigs_wait_for_a_fee_before_settlement(pool: PgPool) {
        let anna = Member::create(&pool, "Anna", MemberRole::Participant)
            .await
            .unwrap();
        let gig_id = FinanceGig::save(
            &pool,
            &gig_draft(
                "Stadtfest",
                NaiveDate::from_ymd_opt(2027, 6, 12).unwrap(),
                None,
            ),
        )
        .await
        .unwrap();

        let detail = FinanceGig::get(&pool, gig_id).await.unwrap();
        assert_eq!(detail.fee_cents, None);
        assert!(detail.claims.is_empty());

        let overview = FinanceGig::overview(&pool, 2027).await.unwrap();
        assert!(overview.years.contains(&2027));
        assert_eq!(overview.income_cents, 0);
        assert_eq!(overview.result_cents, 0);
        assert!(
            overview
                .gigs
                .iter()
                .any(|gig| { gig.id == gig_id && gig.fee_cents.is_none() && !gig.unpaid })
        );
        assert!(
            overview
                .open_payouts
                .iter()
                .all(|item| item.member_id != anna.id)
        );
        assert!(matches!(
            FinanceGig::save_payouts(
                &pool,
                gig_id,
                &[GigPayoutDraft {
                    member_id: anna.id,
                    amount_cents: 1_000,
                }],
            )
            .await,
            Err(FinanceGigError::Invalid(_))
        ));

        FinanceGig::save(
            &pool,
            &GigDraft {
                id: Some(gig_id),
                name: "Stadtfest".into(),
                played_on: NaiveDate::from_ymd_opt(2027, 6, 12).unwrap(),
                fee_cents: Some(10_000),
                member_ids: vec![],
                costs: vec![],
                repayments: vec![],
            },
        )
        .await
        .unwrap();
        let detail = FinanceGig::get(&pool, gig_id).await.unwrap();
        assert_eq!(detail.fee_cents, Some(10_000));
        assert!(!detail.claims.is_empty());
        let overview = FinanceGig::overview(&pool, 2027).await.unwrap();
        assert_eq!(overview.income_cents, 10_000);
    }

    async fn save_gig(
        pool: &PgPool,
        name: &str,
        fee_cents: i64,
        expense_id: Uuid,
        repayment: i64,
    ) -> Result<Uuid, FinanceGigError> {
        let mut draft = gig_draft(
            name,
            NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
            Some(fee_cents),
        );
        draft.repayments = vec![GigRepaymentDraft {
            expense_id,
            amount_cents: repayment,
        }];
        FinanceGig::save(pool, &draft).await
    }
}
