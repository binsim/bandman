use super::MemberRole;
#[cfg(feature = "ssr")]
use super::finance_expense::validate_description;
#[cfg(feature = "ssr")]
use super::finance_carry::apply_gig_balances;
#[cfg(feature = "ssr")]
use super::finance_split::{SplitCost, SplitPerson, SplitRepayment, split_gig, year_totals};
#[cfg(feature = "ssr")]
use std::collections::HashMap;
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
    pub member_share_cents: i64,
    pub costs: Vec<GigCost>,
    pub repayments: Vec<GigRepayment>,
    pub member_ids: Vec<Uuid>,
    pub claims: Vec<GigClaim>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigCostDraft {
    pub id: Option<Uuid>,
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
pub enum FinanceEntry {
    Gig {
        id: Uuid,
        name: String,
        date: NaiveDate,
        fee_cents: Option<i64>,
        deduction_cents: i64,
        unpaid: bool,
    },
    Expense {
        id: Uuid,
        description: String,
        date: NaiveDate,
        amount_cents: i64,
        open_cents: i64,
    },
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
    pub entries: Vec<FinanceEntry>,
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
        let years = load_years(pool, year).await?;
        let gig_ids = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM finance_gigs WHERE EXTRACT(YEAR FROM played_on) = $1",
        )
        .bind(year)
        .fetch_all(pool)
        .await?;

        let mut entries = Vec::new();
        let mut fees = Vec::new();
        let mut deductions = Vec::new();
        for gig_id in gig_ids {
            let detail = Self::get(pool, gig_id).await?;
            if let Some(fee_cents) = detail.fee_cents {
                fees.push(fee_cents);
                deductions.push(detail.deduction_cents);
            }
            entries.push(FinanceEntry::Gig {
                id: detail.id,
                name: detail.name,
                date: detail.played_on,
                fee_cents: detail.fee_cents,
                deduction_cents: detail.deduction_cents,
                unpaid: detail.fee_cents.is_some()
                    && detail
                        .claims
                        .iter()
                        .any(|claim| claim.paid_cents.is_none()),
            });
        }

        let expenses = sqlx::query_as::<_, ExpenseListRow>(
            r#"
            SELECT e.id, e.description, e.spent_on, e.amount_cents,
                   (e.amount_cents - COALESCE(SUM(r.amount_cents), 0))::BIGINT AS open_cents
            FROM finance_expenses e
            LEFT JOIN finance_repayments r ON r.expense_id = e.id
            WHERE EXTRACT(YEAR FROM e.spent_on) = $1
            GROUP BY e.id
            "#,
        )
        .bind(year)
        .fetch_all(pool)
        .await?;
        let expense_amounts: Vec<i64> = expenses.iter().map(|item| item.amount_cents).collect();
        for expense in expenses {
            entries.push(FinanceEntry::Expense {
                id: expense.id,
                description: expense.description,
                date: expense.spent_on,
                amount_cents: expense.amount_cents,
                open_cents: expense.open_cents,
            });
        }
        entries.sort_by(|left, right| {
            entry_date(right).cmp(&entry_date(left)).then_with(|| {
                entry_name(left)
                    .to_lowercase()
                    .cmp(&entry_name(right).to_lowercase())
            })
        });

        let totals = year_totals(fees, deductions, expense_amounts);
        Ok(FinanceOverview {
            year,
            years,
            income_cents: totals.income_cents,
            expense_cents: totals.expense_cents,
            result_cents: totals.result_cents,
            open_payouts: load_open_payouts(pool).await?,
            entries,
        })
    }

    pub async fn form_data(
        pool: &PgPool,
        gig_id: Option<Uuid>,
    ) -> Result<GigFormData, FinanceGigError> {
        let gig = match gig_id {
            Some(id) => Some(Self::get(pool, id).await?),
            None => None,
        };
        Ok(GigFormData {
            people: load_people(pool, gig.as_ref()).await?,
            open_expenses: load_open_expenses(pool, gig_id).await?,
            gig,
        })
    }

    pub async fn get(pool: &PgPool, id: Uuid) -> Result<GigDetail, FinanceGigError> {
        let gig = sqlx::query_as::<_, GigRow>(
            "SELECT id, name, played_on, fee_cents FROM finance_gigs WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or(FinanceGigError::NotFound)?;
        let costs = load_costs(pool, id).await?;
        let repayments = load_repayments(pool, id).await?;
        let payouts = load_payouts(pool, id).await?;
        let member_ids = load_participants(pool, id)
            .await?
            .into_iter()
            .filter(|person| !person.is_partner)
            .map(|person| person.member_id)
            .collect::<Vec<_>>();
        let (member_share_cents, deduction_cents, claims) = if let Some(fee_cents) = gig.fee_cents {
            let (split, mut claims, split_member_ids) =
                load_split_claims(pool, id, fee_cents).await?;
            let carry = load_carry_before(pool, id).await?;
            add_carry_only_claims(pool, &mut claims, &carry).await?;
            let cost_total: i64 = costs.iter().map(|cost| cost.amount_cents).sum();
            let member_take: i64 = claims
                .iter()
                .filter(|claim| split_member_ids.contains(&claim.member_id))
                .map(|claim| claim.share_cents)
                .sum();
            let claims = claims
                .into_iter()
                .map(|claim| {
                    let carry_cents = carry.get(&claim.member_id).copied().unwrap_or(0);
                    GigClaim {
                        member_id: claim.member_id,
                        name: claim.name,
                        share_cents: claim.share_cents,
                        repayment_share_cents: claim.repayment_share_cents,
                        reimbursement_cents: claim.reimbursement_cents,
                        claim_cents: claim.claim_cents,
                        carry_cents,
                        due_cents: claim.claim_cents + carry_cents,
                        paid_cents: payouts
                            .iter()
                            .find(|(member_id, _)| *member_id == claim.member_id)
                            .map(|(_, amount_cents)| *amount_cents),
                    }
                })
                .collect();
            (split.member_share_cents, cost_total + member_take, claims)
        } else {
            (0, 0, Vec::new())
        };

        Ok(GigDetail {
            id: gig.id,
            name: gig.name,
            played_on: gig.played_on,
            fee_cents: gig.fee_cents,
            deduction_cents,
            member_share_cents,
            costs,
            repayments: repayments
                .into_iter()
                .map(|item| GigRepayment {
                    expense_id: item.expense_id,
                    description: item.description,
                    paid_by_name: item.paid_by_name,
                    amount_cents: item.amount_cents,
                })
                .collect(),
            member_ids,
            claims,
        })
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
            && !load_payouts(pool, id).await?.is_empty()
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
    let keep_ids: Vec<Uuid> = costs.iter().filter_map(|cost| cost.id).collect();
    sqlx::query("DELETE FROM finance_gig_costs WHERE gig_id = $1 AND NOT (id = ANY($2))")
        .bind(gig_id)
        .bind(&keep_ids)
        .execute(&mut **transaction)
        .await?;
    for cost in costs {
        if let Some(paid_by) = cost.paid_by {
            ensure_person(transaction, paid_by).await?;
        }
        if let Some(id) = cost.id {
            let updated = sqlx::query(
                r#"
                UPDATE finance_gig_costs
                SET description = $1, amount_cents = $2, paid_by = $3
                WHERE id = $4 AND gig_id = $5
                "#,
            )
            .bind(cost.description.trim())
            .bind(cost.amount_cents)
            .bind(cost.paid_by)
            .bind(id)
            .bind(gig_id)
            .execute(&mut **transaction)
            .await?;
            if updated.rows_affected() == 0 {
                return Err(FinanceGigError::Invalid("A cost could not be updated"));
            }
        } else {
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
    let participants = sqlx::query_as::<_, ParticipantRow>(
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
async fn load_years(pool: &PgPool, current_year: i32) -> Result<Vec<i32>, FinanceGigError> {
    let mut years = sqlx::query_scalar::<_, i32>(
        r#"
        SELECT DISTINCT year FROM (
            SELECT EXTRACT(YEAR FROM played_on)::INT AS year FROM finance_gigs
            UNION
            SELECT EXTRACT(YEAR FROM spent_on)::INT AS year FROM finance_expenses
        ) years
        ORDER BY year DESC
        "#,
    )
    .fetch_all(pool)
    .await?;
    if !years.contains(&current_year) {
        years.push(current_year);
        years.sort_by(|left, right| right.cmp(left));
    }
    Ok(years)
}

#[cfg(feature = "ssr")]
async fn load_people(
    pool: &PgPool,
    gig: Option<&GigDetail>,
) -> Result<Vec<FinancePerson>, FinanceGigError> {
    let mut people = sqlx::query_as::<_, PersonRow>(
        "SELECT id, name, role, active FROM members WHERE active = TRUE ORDER BY lower(name), name",
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(person_from_row)
    .collect::<Result<Vec<_>, _>>()?;
    if let Some(gig) = gig {
        for claim in &gig.claims {
            if people.iter().all(|person| person.id != claim.member_id)
                && let Some(person) = load_person(pool, claim.member_id).await?
            {
                people.push(person);
            }
        }
    }
    Ok(people)
}

#[cfg(feature = "ssr")]
async fn load_person(pool: &PgPool, id: Uuid) -> Result<Option<FinancePerson>, FinanceGigError> {
    sqlx::query_as::<_, PersonRow>("SELECT id, name, role, active FROM members WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .map(person_from_row)
        .transpose()
}

#[cfg(feature = "ssr")]
fn person_from_row(row: PersonRow) -> Result<FinancePerson, FinanceGigError> {
    Ok(FinancePerson {
        id: row.id,
        name: row.name,
        role: row
            .role
            .parse()
            .map_err(|_| FinanceGigError::Invalid("Unknown member role"))?,
        active: row.active,
    })
}

#[cfg(feature = "ssr")]
async fn load_open_expenses(
    pool: &PgPool,
    gig_id: Option<Uuid>,
) -> Result<Vec<OpenExpense>, FinanceGigError> {
    Ok(sqlx::query_as::<_, OpenExpenseRow>(
        r#"
        SELECT e.id, e.description, m.name AS paid_by_name,
               (e.amount_cents - COALESCE(SUM(r.amount_cents), 0)
                + COALESCE(SUM(r.amount_cents) FILTER (WHERE r.gig_id = $1), 0))::BIGINT AS open_cents
        FROM finance_expenses e
        JOIN members m ON m.id = e.paid_by
        LEFT JOIN finance_repayments r ON r.expense_id = e.id
        GROUP BY e.id, m.name
        HAVING (e.amount_cents - COALESCE(SUM(r.amount_cents), 0)
                + COALESCE(SUM(r.amount_cents) FILTER (WHERE r.gig_id = $1), 0)) > 0
        ORDER BY e.spent_on, e.description
        "#,
    )
    .bind(gig_id)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|row| OpenExpense {
        id: row.id,
        description: row.description,
        paid_by_name: row.paid_by_name,
        open_cents: row.open_cents,
    })
    .collect())
}

#[cfg(feature = "ssr")]
async fn load_participants(
    pool: &PgPool,
    gig_id: Uuid,
) -> Result<Vec<ParticipantRow>, FinanceGigError> {
    Ok(sqlx::query_as::<_, ParticipantRow>(
        r#"
        SELECT p.member_id, m.name, p.is_partner
        FROM finance_gig_participants p
        JOIN members m ON m.id = p.member_id
        WHERE p.gig_id = $1
        "#,
    )
    .bind(gig_id)
    .fetch_all(pool)
    .await?)
}

#[cfg(feature = "ssr")]
async fn load_costs(pool: &PgPool, gig_id: Uuid) -> Result<Vec<GigCost>, FinanceGigError> {
    Ok(sqlx::query_as::<_, CostRow>(
        r#"
        SELECT c.id, c.description, c.amount_cents, c.paid_by, m.name AS paid_by_name
        FROM finance_gig_costs c
        LEFT JOIN members m ON m.id = c.paid_by
        WHERE c.gig_id = $1
        ORDER BY c.description, c.id
        "#,
    )
    .bind(gig_id)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|cost| GigCost {
        id: cost.id,
        description: cost.description,
        amount_cents: cost.amount_cents,
        paid_by: cost.paid_by,
        paid_by_name: cost.paid_by_name,
    })
    .collect())
}

#[cfg(feature = "ssr")]
async fn load_split_claims(
    pool: &PgPool,
    gig_id: Uuid,
    fee_cents: i64,
) -> Result<
    (
        super::finance_split::GigSplit,
        Vec<super::finance_split::PersonClaim>,
        Vec<Uuid>,
    ),
    FinanceGigError,
> {
    let participants = load_participants(pool, gig_id).await?;
    let costs = load_costs(pool, gig_id).await?;
    let repayments = load_repayments(pool, gig_id).await?;
    let partners = people_for(&participants, true);
    let members = people_for(&participants, false);
    let split = split_gig(
        fee_cents,
        &partners,
        &members,
        &costs
            .iter()
            .map(|cost| SplitCost {
                amount_cents: cost.amount_cents,
                paid_by: cost.paid_by,
            })
            .collect::<Vec<_>>(),
        &repayments
            .iter()
            .map(|item| SplitRepayment {
                amount_cents: item.amount_cents,
                paid_by: item.paid_by,
            })
            .collect::<Vec<_>>(),
    )
    .map_err(FinanceGigError::Invalid)?;
    let mut claims = split.claims.clone();
    fill_missing_names(pool, &mut claims).await?;
    Ok((
        split,
        claims,
        members.into_iter().map(|person| person.id).collect(),
    ))
}

#[cfg(feature = "ssr")]
async fn load_open_payouts(pool: &PgPool) -> Result<Vec<FinanceOpenPayout>, FinanceGigError> {
    let gigs = sqlx::query_as::<_, (Uuid, Option<i64>)>(
        "SELECT id, fee_cents FROM finance_gigs ORDER BY played_on, created_at, id",
    )
    .fetch_all(pool)
    .await?;
    let mut open = HashMap::new();
    for (gig_id, fee_cents) in gigs {
        let Some(fee_cents) = fee_cents else {
            continue;
        };
        let (_, claims, _) = load_split_claims(pool, gig_id, fee_cents).await?;
        for claim in claims {
            *open.entry(claim.member_id).or_insert(0) += claim.claim_cents;
        }
        for (member_id, amount_cents) in load_payouts(pool, gig_id).await? {
            *open.entry(member_id).or_insert(0) -= amount_cents;
        }
    }
    open.retain(|_, amount| *amount != 0);

    let mut payouts = Vec::new();
    for (member_id, open_cents) in open {
        let name = load_person(pool, member_id)
            .await?
            .map(|person| person.name)
            .unwrap_or_default();
        payouts.push(FinanceOpenPayout {
            member_id,
            name,
            open_cents,
        });
    }
    payouts.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.member_id.cmp(&right.member_id))
    });
    Ok(payouts)
}

#[cfg(feature = "ssr")]
async fn load_carry_before(
    pool: &PgPool,
    gig_id: Uuid,
) -> Result<HashMap<Uuid, i64>, FinanceGigError> {
    let earlier = sqlx::query_as::<_, (Uuid, Option<i64>)>(
        r#"
        SELECT id, fee_cents
        FROM finance_gigs
        WHERE (played_on, created_at, id) < (
            SELECT played_on, created_at, id FROM finance_gigs WHERE id = $1
        )
        ORDER BY played_on, created_at, id
        "#,
    )
    .bind(gig_id)
    .fetch_all(pool)
    .await?;
    let mut balances = HashMap::new();
    for (earlier_id, fee_cents) in earlier {
        let Some(fee_cents) = fee_cents else {
            continue;
        };
        let (_, mut claims, _) = load_split_claims(pool, earlier_id, fee_cents).await?;
        add_carry_only_claims(pool, &mut claims, &balances).await?;
        let payouts = load_payouts(pool, earlier_id).await?;
        apply_gig_balances(
            &mut balances,
            &claims
                .iter()
                .map(|claim| (claim.member_id, claim.claim_cents))
                .collect::<Vec<_>>(),
            &payouts,
        );
    }
    balances.retain(|_, amount| *amount != 0);
    Ok(balances)
}

#[cfg(feature = "ssr")]
async fn add_carry_only_claims(
    pool: &PgPool,
    claims: &mut Vec<super::finance_split::PersonClaim>,
    carry: &HashMap<Uuid, i64>,
) -> Result<(), FinanceGigError> {
    for member_id in carry.keys() {
        if claims.iter().any(|claim| claim.member_id == *member_id) {
            continue;
        }
        let name = load_person(pool, *member_id)
            .await?
            .map(|person| person.name)
            .unwrap_or_default();
        claims.push(super::finance_split::PersonClaim {
            member_id: *member_id,
            name,
            share_cents: 0,
            repayment_share_cents: 0,
            reimbursement_cents: 0,
            claim_cents: 0,
        });
    }
    claims.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.member_id.cmp(&right.member_id))
    });
    Ok(())
}

#[cfg(feature = "ssr")]
async fn load_payouts(
    pool: &PgPool,
    gig_id: Uuid,
) -> Result<Vec<(Uuid, i64)>, FinanceGigError> {
    Ok(sqlx::query_as::<_, (Uuid, i64)>(
        "SELECT member_id, amount_cents FROM finance_gig_payouts WHERE gig_id = $1",
    )
    .bind(gig_id)
    .fetch_all(pool)
    .await?)
}

#[cfg(feature = "ssr")]
async fn load_repayments(
    pool: &PgPool,
    gig_id: Uuid,
) -> Result<Vec<RepaymentDetailRow>, FinanceGigError> {
    Ok(sqlx::query_as::<_, RepaymentDetailRow>(
        r#"
        SELECT r.expense_id, e.description, m.name AS paid_by_name, r.amount_cents, e.paid_by
        FROM finance_repayments r
        JOIN finance_expenses e ON e.id = r.expense_id
        JOIN members m ON m.id = e.paid_by
        WHERE r.gig_id = $1
        ORDER BY e.description
        "#,
    )
    .bind(gig_id)
    .fetch_all(pool)
    .await?)
}

#[cfg(feature = "ssr")]
fn people_for(participants: &[ParticipantRow], partners: bool) -> Vec<SplitPerson> {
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
async fn fill_missing_names(
    pool: &PgPool,
    claims: &mut [super::finance_split::PersonClaim],
) -> Result<(), FinanceGigError> {
    for claim in claims.iter_mut().filter(|claim| claim.name.is_empty()) {
        if let Some(person) = load_person(pool, claim.member_id).await? {
            claim.name = person.name;
        }
    }
    Ok(())
}

#[cfg(feature = "ssr")]
fn entry_date(entry: &FinanceEntry) -> NaiveDate {
    match entry {
        FinanceEntry::Gig { date, .. } | FinanceEntry::Expense { date, .. } => *date,
    }
}

#[cfg(feature = "ssr")]
fn entry_name(entry: &FinanceEntry) -> &str {
    match entry {
        FinanceEntry::Gig { name, .. } => name,
        FinanceEntry::Expense { description, .. } => description,
    }
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct GigRow {
    id: Uuid,
    name: String,
    played_on: NaiveDate,
    fee_cents: Option<i64>,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct ExpenseListRow {
    id: Uuid,
    description: String,
    spent_on: NaiveDate,
    amount_cents: i64,
    open_cents: i64,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct ParticipantRow {
    member_id: Uuid,
    name: String,
    is_partner: bool,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct CostRow {
    id: Uuid,
    description: String,
    amount_cents: i64,
    paid_by: Option<Uuid>,
    paid_by_name: Option<String>,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct RepaymentDetailRow {
    expense_id: Uuid,
    description: String,
    paid_by_name: String,
    amount_cents: i64,
    paid_by: Uuid,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct PersonRow {
    id: Uuid,
    name: String,
    role: String,
    active: bool,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct OpenExpenseRow {
    id: Uuid,
    description: String,
    paid_by_name: String,
    open_cents: i64,
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::*;
    use crate::models::finance_expense::{ExpenseDraft, FinanceExpense};
    use crate::models::{Member, MemberRole};

    #[sqlx::test(migrations = "./migrations")]
    async fn gig_snapshot_ignores_later_role_changes(pool: PgPool) {
        let anna = Member::create(&pool, "Anna", MemberRole::Participant)
            .await
            .unwrap();
        let gig_id = FinanceGig::save(
            &pool,
            &GigDraft {
                id: None,
                name: "Stadtfest".into(),
                played_on: NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                fee_cents: Some(100_000),
                member_ids: vec![],
                costs: vec![],
                repayments: vec![],
            },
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
            &GigDraft {
                id: None,
                name: "Stadtfest".into(),
                played_on: NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                fee_cents: Some(100_000),
                member_ids: vec![],
                costs: vec![],
                repayments: vec![],
            },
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
            &GigDraft {
                id: None,
                name: "Stadtfest".into(),
                played_on: NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                fee_cents: Some(10_000),
                member_ids: vec![],
                costs: vec![],
                repayments: vec![],
            },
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
            &GigDraft {
                id: None,
                name: "Weinfest".into(),
                played_on: NaiveDate::from_ymd_opt(2026, 12, 13).unwrap(),
                fee_cents: Some(8_000),
                member_ids: vec![],
                costs: vec![],
                repayments: vec![],
            },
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
            &GigDraft {
                id: None,
                name: "Stadtfest".into(),
                played_on: NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                fee_cents: Some(10_000),
                member_ids: vec![],
                costs: vec![],
                repayments: vec![],
            },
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
        assert!(overview.entries.iter().any(|entry| matches!(
            entry,
            FinanceEntry::Gig {
                id,
                unpaid: true,
                ..
            } if *id == gig_id
        )));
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
        assert!(overview.entries.iter().any(|entry| matches!(
            entry,
            FinanceEntry::Gig {
                id,
                unpaid: false,
                ..
            } if *id == gig_id
        )));
        assert_eq!(
            overview
                .open_payouts
                .iter()
                .find(|item| item.member_id == anna.id)
                .map(|item| item.open_cents),
            Some(1_000)
        );

        let other_year = FinanceGig::overview(&pool, 2025).await.unwrap();
        assert!(other_year.entries.iter().all(|entry| !matches!(
            entry,
            FinanceEntry::Gig { id, .. } if *id == gig_id
        )));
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
            &GigDraft {
                id: None,
                name: "Stadtfest".into(),
                played_on: NaiveDate::from_ymd_opt(2027, 6, 12).unwrap(),
                fee_cents: None,
                member_ids: vec![],
                costs: vec![],
                repayments: vec![],
            },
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
        assert!(overview.entries.iter().any(|entry| matches!(
            entry,
            FinanceEntry::Gig {
                id,
                fee_cents: None,
                unpaid: false,
                ..
            } if *id == gig_id
        )));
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
        FinanceGig::save(
            pool,
            &GigDraft {
                id: None,
                name: name.into(),
                played_on: NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                fee_cents: Some(fee_cents),
                member_ids: vec![],
                costs: vec![],
                repayments: vec![GigRepaymentDraft {
                    expense_id,
                    amount_cents: repayment,
                }],
            },
        )
        .await
    }
}
