use super::MemberRole;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[cfg(feature = "ssr")]
use crate::models::finance_split::{
    PersonClaim, SplitAmount, SplitPerson, partner_pot_cents, split_gig,
};
#[cfg(feature = "ssr")]
use chrono::Datelike;
#[cfg(feature = "ssr")]
use sqlx::{PgPool, Postgres, Transaction};
#[cfg(feature = "ssr")]
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinancePerson {
    pub id: Uuid,
    pub name: String,
    pub role: MemberRole,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]
pub struct OpenExpense {
    pub id: Uuid,
    pub description: String,
    pub paid_by_name: String,
    pub open_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigCost {
    pub description: String,
    pub amount_cents: i64,
    pub paid_by: Uuid,
    pub paid_by_name: String,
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
    pub costs: Vec<GigCost>,
    pub repayments: Vec<GigRepayment>,
    pub claims: Vec<GigClaim>,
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
    pub paid_by: Uuid,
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
    pub partner_ids: Vec<Uuid>,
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
#[cfg_attr(feature = "ssr", derive(sqlx::FromRow))]
pub struct FinanceExpenseRow {
    pub id: Uuid,
    pub description: String,
    pub date: NaiveDate,
    pub amount_cents: i64,
    pub open_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinanceOverview {
    pub years: Vec<i32>,
    pub income_cents: i64,
    pub expense_cents: i64,
    pub result_cents: i64,
    pub missing_fee_count: i64,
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
    pub async fn overview(
        pool: &PgPool,
        member_id: Uuid,
        year: i32,
    ) -> Result<FinanceOverview, FinanceGigError> {
        let years = load_years(pool, year, member_id).await?;
        let books = load_settled(pool).await?;
        let mut gigs = Vec::new();
        let mut income_cents = 0;
        let mut deduction_cents = 0;
        let mut missing_fee_count = 0;

        for item in books {
            if item.record.played_on.year() != year {
                continue;
            }
            if let Some(fee_cents) = item.record.fee_cents {
                income_cents += fee_cents;
                deduction_cents += item.deduction_cents;
            } else {
                missing_fee_count += 1;
            }
            gigs.push(FinanceGigRow {
                id: item.record.id,
                name: item.record.name,
                date: item.record.played_on,
                fee_cents: item.record.fee_cents,
                deduction_cents: item.deduction_cents,
                unpaid: item.unpaid,
            });
        }

        gigs.sort_by(|left, right| {
            right
                .date
                .cmp(&left.date)
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
        });

        let expenses = load_expense_rows(pool, year).await?;
        let band_expense_cents = expenses
            .iter()
            .filter(|item| item.date.year() == year)
            .map(|item| item.amount_cents)
            .sum::<i64>();
        let expense_cents = deduction_cents + band_expense_cents;
        Ok(FinanceOverview {
            years,
            income_cents,
            expense_cents,
            result_cents: income_cents - expense_cents,
            missing_fee_count,
            gigs,
            expenses,
        })
    }

    pub async fn form_data(
        pool: &PgPool,
        gig_id: Option<Uuid>,
    ) -> Result<GigFormData, FinanceGigError> {
        let loaded = match gig_id {
            Some(id) => Some(load_form_gig(pool, id).await?),
            None => None,
        };
        let extra_ids = loaded
            .as_ref()
            .map(|item| {
                let mut ids = item.partner_ids.clone();
                ids.extend(item.gig.member_ids.iter().copied());
                ids.extend(item.gig.costs.iter().map(|cost| cost.paid_by));
                ids
            })
            .unwrap_or_default();
        let people = load_people(pool, &extra_ids).await?;
        let (gig, partner_ids) = match loaded {
            Some(item) => (Some(item.gig), item.partner_ids),
            None => (
                None,
                people
                    .iter()
                    .filter(|person| person.active && person.role.can_access_finance())
                    .map(|person| person.id)
                    .collect(),
            ),
        };
        Ok(GigFormData {
            people,
            open_expenses: load_open_expenses(pool, gig_id).await?,
            partner_ids,
            gig,
        })
    }

    pub async fn get(pool: &PgPool, id: Uuid) -> Result<GigDetail, FinanceGigError> {
        let Some(item) = load_settled(pool)
            .await?
            .into_iter()
            .find(|item| item.record.id == id)
        else {
            return Err(FinanceGigError::NotFound);
        };
        Ok(GigDetail {
            id: item.record.id,
            name: item.record.name,
            played_on: item.record.played_on,
            fee_cents: item.record.fee_cents,
            costs: item.record.costs,
            repayments: item
                .record
                .repayments
                .into_iter()
                .map(|repayment| GigRepayment {
                    expense_id: repayment.expense_id,
                    description: repayment.description,
                    paid_by_name: repayment.paid_by_name,
                    amount_cents: repayment.amount_cents,
                })
                .collect(),
            claims: item.claims,
        })
    }

    pub async fn save(pool: &PgPool, draft: &GigDraft) -> Result<Uuid, FinanceGigError> {
        let name = validate_short_text(&draft.name, "Enter a name with 1 to 80 characters")?;
        if draft.fee_cents.is_some_and(|fee_cents| fee_cents < 0) {
            return Err(FinanceGigError::Invalid("The fee cannot be negative"));
        }
        if draft.fee_cents.is_none() && !draft.repayments.is_empty() {
            return Err(FinanceGigError::Invalid(
                "Enter the fee before recording repayments",
            ));
        }
        let mut member_ids = draft.member_ids.clone();
        member_ids.sort();
        member_ids.dedup();
        if member_ids.len() != draft.member_ids.len() {
            return Err(FinanceGigError::Invalid(
                "Each member can be added only once",
            ));
        }
        for cost in &draft.costs {
            validate_short_text(
                &cost.description,
                "Enter a description with 1 to 80 characters",
            )?;
            if cost.amount_cents <= 0 {
                return Err(FinanceGigError::Invalid("Enter a cost greater than zero"));
            }
        }
        for repayment in &draft.repayments {
            if repayment.amount_cents <= 0 {
                return Err(FinanceGigError::Invalid(
                    "Enter a repayment greater than zero",
                ));
            }
        }

        let mut transaction = pool.begin().await?;
        let gig_id = if let Some(id) = draft.id {
            ensure_settlement_unchanged_after_payouts(&mut transaction, id, draft).await?;
            let updated = sqlx::query(
                "UPDATE finance_gigs SET name = $1, played_on = $2, fee_cents = $3 WHERE id = $4",
            )
            .bind(&name)
            .bind(draft.played_on)
            .bind(draft.fee_cents)
            .bind(id)
            .execute(&mut *transaction)
            .await?;
            if updated.rows_affected() == 0 {
                return Err(FinanceGigError::NotFound);
            }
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
            seen.push(payout.member_id);
        }

        let detail = Self::get(pool, gig_id).await?;
        if detail.fee_cents.is_none() {
            return Err(FinanceGigError::Invalid(
                "Enter the fee before recording payouts",
            ));
        }
        for payout in payouts {
            if detail
                .claims
                .iter()
                .all(|claim| claim.member_id != payout.member_id)
            {
                return Err(FinanceGigError::Invalid(
                    "Choose a person from this gig settlement",
                ));
            }
        }
        let mut transaction = pool.begin().await?;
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
fn validate_short_text(value: &str, message: &'static str) -> Result<String, FinanceGigError> {
    super::member::trimmed_short_text(value).ok_or(FinanceGigError::Invalid(message))
}

#[cfg(feature = "ssr")]
struct GigRecord {
    pub id: Uuid,
    pub name: String,
    pub played_on: NaiveDate,
    pub fee_cents: Option<i64>,
    pub participants: Vec<ParticipantRow>,
    pub costs: Vec<GigCost>,
    pub repayments: Vec<RepaymentDetailRow>,
    pub payouts: Vec<(Uuid, i64)>,
}

#[cfg(feature = "ssr")]
struct MemberInfo {
    pub name: String,
    pub is_partner: bool,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct ParticipantRow {
    pub gig_id: Uuid,
    pub member_id: Uuid,
    pub name: String,
    pub is_partner: bool,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct RepaymentDetailRow {
    gig_id: Uuid,
    pub expense_id: Uuid,
    pub description: String,
    pub paid_by_name: String,
    pub amount_cents: i64,
    pub paid_by: Uuid,
}

#[cfg(feature = "ssr")]
struct FormGigLoad {
    pub gig: GigFormGig,
    pub partner_ids: Vec<Uuid>,
}

#[cfg(feature = "ssr")]
async fn load_form_gig(pool: &PgPool, id: Uuid) -> Result<FormGigLoad, FinanceGigError> {
    let row = sqlx::query_as::<_, GigRow>(
        "SELECT id, name, played_on, fee_cents FROM finance_gigs WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(FinanceGigError::NotFound)?;
    let participants = sqlx::query_as::<_, (Uuid, bool)>(
        "SELECT member_id, is_partner FROM finance_gig_participants WHERE gig_id = $1",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let costs = load_cost_rows_on(pool, Some(id)).await?;
    let repayments = sqlx::query_as::<_, (Uuid, i64)>(
        "SELECT expense_id, amount_cents FROM finance_repayments WHERE gig_id = $1",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    Ok(FormGigLoad {
        gig: GigFormGig {
            id: row.id,
            name: row.name,
            played_on: row.played_on,
            fee_cents: row.fee_cents,
            costs: costs.into_iter().map(cost_from_row).collect(),
            repayments: repayments
                .into_iter()
                .map(|(expense_id, amount_cents)| GigRepaymentDraft {
                    expense_id,
                    amount_cents,
                })
                .collect(),
            member_ids: participants
                .iter()
                .filter(|(_, is_partner)| !is_partner)
                .map(|(member_id, _)| *member_id)
                .collect(),
        },
        partner_ids: participants
            .iter()
            .filter(|(_, is_partner)| *is_partner)
            .map(|(member_id, _)| *member_id)
            .collect(),
    })
}

#[cfg(feature = "ssr")]
async fn load_open_expenses(
    pool: &PgPool,
    gig_id: Option<Uuid>,
) -> Result<Vec<OpenExpense>, FinanceGigError> {
    Ok(sqlx::query_as::<_, OpenExpense>(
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
    .await?)
}

#[cfg(feature = "ssr")]
async fn load_records(
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<Vec<GigRecord>, FinanceGigError> {
    let gigs = sqlx::query_as::<_, GigRow>(
        "SELECT id, name, played_on, fee_cents FROM finance_gigs ORDER BY played_on, created_at, id",
    )
    .fetch_all(&mut **transaction)
    .await?;
    let participants = sqlx::query_as::<_, ParticipantRow>(
        r#"
        SELECT p.gig_id, p.member_id, m.name, p.is_partner
        FROM finance_gig_participants p
        JOIN members m ON m.id = p.member_id
        "#,
    )
    .fetch_all(&mut **transaction)
    .await?;
    let costs = load_cost_rows_on(&mut **transaction, None).await?;
    let repayments = sqlx::query_as::<_, RepaymentDetailRow>(
        r#"
        SELECT r.gig_id, r.expense_id, e.description, m.name AS paid_by_name, r.amount_cents, e.paid_by
        FROM finance_repayments r
        JOIN finance_expenses e ON e.id = r.expense_id
        JOIN members m ON m.id = e.paid_by
        ORDER BY e.description
        "#,
    )
    .fetch_all(&mut **transaction)
    .await?;
    let payouts = sqlx::query_as::<_, PayoutRow>(
        "SELECT gig_id, member_id, amount_cents FROM finance_gig_payouts",
    )
    .fetch_all(&mut **transaction)
    .await?;

    let mut participants = group_by_gig(participants, |row| row.gig_id);
    let mut costs = group_by_gig(costs, |row| row.gig_id);
    let mut repayments = group_by_gig(repayments, |row| row.gig_id);
    let mut payouts = group_by_gig(payouts, |row| row.gig_id);
    Ok(gigs
        .into_iter()
        .map(|gig| GigRecord {
            participants: participants.remove(&gig.id).unwrap_or_default(),
            costs: costs
                .remove(&gig.id)
                .unwrap_or_default()
                .into_iter()
                .map(cost_from_row)
                .collect(),
            repayments: repayments.remove(&gig.id).unwrap_or_default(),
            payouts: payouts
                .remove(&gig.id)
                .unwrap_or_default()
                .into_iter()
                .map(|row| (row.member_id, row.amount_cents))
                .collect(),
            id: gig.id,
            name: gig.name,
            played_on: gig.played_on,
            fee_cents: gig.fee_cents,
        })
        .collect())
}

#[cfg(feature = "ssr")]
fn group_by_gig<T>(rows: Vec<T>, gig_id: impl Fn(&T) -> Uuid) -> HashMap<Uuid, Vec<T>> {
    let mut grouped = HashMap::new();
    for row in rows {
        grouped
            .entry(gig_id(&row))
            .or_insert_with(Vec::new)
            .push(row);
    }
    grouped
}

#[cfg(feature = "ssr")]
async fn load_expense_rows(
    pool: &PgPool,
    year: i32,
) -> Result<Vec<FinanceExpenseRow>, FinanceGigError> {
    let mut expenses = sqlx::query_as::<_, FinanceExpenseRow>(
        r#"
        SELECT e.id, e.description, e.spent_on AS date, e.amount_cents,
               (e.amount_cents - COALESCE(SUM(r.amount_cents), 0))::BIGINT AS open_cents
        FROM finance_expenses e
        LEFT JOIN finance_repayments r ON r.expense_id = e.id
        GROUP BY e.id
        HAVING EXTRACT(YEAR FROM e.spent_on) = $1
            OR ($2 AND (e.amount_cents - COALESCE(SUM(r.amount_cents), 0)) > 0)
        "#,
    )
    .bind(year)
    .bind(year == chrono::Local::now().year())
    .fetch_all(pool)
    .await?;
    expenses.sort_by(|left, right| {
        (right.open_cents > 0)
            .cmp(&(left.open_cents > 0))
            .then_with(|| right.date.cmp(&left.date))
            .then_with(|| {
                left.description
                    .to_lowercase()
                    .cmp(&right.description.to_lowercase())
            })
    });
    Ok(expenses)
}

#[cfg(feature = "ssr")]
async fn load_members(
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<HashMap<Uuid, MemberInfo>, FinanceGigError> {
    Ok(
        sqlx::query_as::<_, (Uuid, String, String)>("SELECT id, name, role FROM members")
            .fetch_all(&mut **transaction)
            .await?
            .into_iter()
            .map(|(id, name, role)| {
                Ok((
                    id,
                    MemberInfo {
                        name,
                        is_partner: parse_role(role)?.can_access_finance(),
                    },
                ))
            })
            .collect::<Result<HashMap<_, _>, sqlx::Error>>()?,
    )
}

#[cfg(feature = "ssr")]
pub(crate) async fn load_people(
    pool: &PgPool,
    extra_ids: &[Uuid],
) -> Result<Vec<FinancePerson>, sqlx::Error> {
    sqlx::query_as::<_, PersonRow>(
        "SELECT id, name, role, active FROM members WHERE active = TRUE OR id = ANY($1) ORDER BY lower(name), name",
    )
    .bind(extra_ids)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|row| {
        Ok(FinancePerson {
            id: row.id,
            name: row.name,
            role: parse_role(row.role)?,
            active: row.active,
        })
    })
    .collect()
}

#[cfg(feature = "ssr")]
pub(crate) async fn load_years(
    pool: &PgPool,
    current_year: i32,
    member_id: Uuid,
) -> Result<Vec<i32>, sqlx::Error> {
    let mut years = sqlx::query_scalar::<_, i32>(
        r#"
        SELECT DISTINCT year FROM (
            SELECT EXTRACT(YEAR FROM played_on)::INT AS year FROM finance_gigs
            UNION
            SELECT EXTRACT(YEAR FROM spent_on)::INT AS year FROM finance_expenses
            UNION
            SELECT EXTRACT(YEAR FROM spent_on)::INT AS year
            FROM finance_private_expenses
            WHERE member_id = $1
        ) years
        ORDER BY year DESC
        "#,
    )
    .bind(member_id)
    .fetch_all(pool)
    .await?;
    let this_year = chrono::Local::now().year();
    for year in [current_year, this_year] {
        if !years.contains(&year) {
            years.push(year);
        }
    }
    years.sort_by(|left, right| right.cmp(left));
    Ok(years)
}

#[cfg(feature = "ssr")]
fn parse_role(role: String) -> Result<MemberRole, sqlx::Error> {
    role.parse()
        .map_err(|error: std::io::Error| sqlx::Error::ColumnDecode {
            index: "role".to_string(),
            source: Box::new(error),
        })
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
async fn load_cost_rows_on<'e, E>(
    connection: E,
    gig_id: Option<Uuid>,
) -> Result<Vec<CostRow>, sqlx::Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::query_as::<_, CostRow>(
        r#"
        SELECT c.gig_id, c.description, c.amount_cents, c.paid_by, m.name AS paid_by_name
        FROM finance_gig_costs c
        JOIN members m ON m.id = c.paid_by
        WHERE $1::uuid IS NULL OR c.gig_id = $1
        ORDER BY c.description, c.id
        "#,
    )
    .bind(gig_id)
    .fetch_all(connection)
    .await
}

#[cfg(feature = "ssr")]
fn cost_from_row(row: CostRow) -> GigCost {
    GigCost {
        description: row.description,
        amount_cents: row.amount_cents,
        paid_by: row.paid_by,
        paid_by_name: row.paid_by_name,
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
struct CostRow {
    gig_id: Uuid,
    description: String,
    amount_cents: i64,
    paid_by: Uuid,
    paid_by_name: String,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct PayoutRow {
    gig_id: Uuid,
    member_id: Uuid,
    amount_cents: i64,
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
                WHERE id = $1
                  AND (role = 'member' OR $1 = ANY($2))
                  AND (active = TRUE OR $1 = ANY($2))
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
    let previous_payers = sqlx::query_scalar::<_, Uuid>(
        "SELECT DISTINCT paid_by FROM finance_gig_costs WHERE gig_id = $1",
    )
    .bind(gig_id)
    .fetch_all(&mut **transaction)
    .await?;
    sqlx::query("DELETE FROM finance_gig_costs WHERE gig_id = $1")
        .bind(gig_id)
        .execute(&mut **transaction)
        .await?;
    for cost in costs {
        ensure_cost_payer(transaction, cost.paid_by, &previous_payers).await?;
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
    let mut locked_ids = expense_ids.clone();
    locked_ids.extend(
        sqlx::query_scalar::<_, Uuid>(
            "SELECT expense_id FROM finance_repayments WHERE gig_id = $1",
        )
        .bind(gig_id)
        .fetch_all(&mut **transaction)
        .await?,
    );
    locked_ids.sort();
    locked_ids.dedup();
    lock_expenses(transaction, &locked_ids).await?;

    sqlx::query("DELETE FROM finance_repayments WHERE gig_id = $1")
        .bind(gig_id)
        .execute(&mut **transaction)
        .await?;

    let Some(fee_cents) = draft.fee_cents else {
        return Ok(());
    };

    let repayment_total = checked_sum(draft.repayments.iter().map(|item| item.amount_cents))?;
    let participants = sqlx::query_as::<_, ParticipantRow>(
        r#"
        SELECT p.gig_id, p.member_id, m.name, p.is_partner
        FROM finance_gig_participants p
        JOIN members m ON m.id = p.member_id
        WHERE p.gig_id = $1
        "#,
    )
    .bind(gig_id)
    .fetch_all(&mut **transaction)
    .await?;
    let partner_pot = partner_pot_cents(
        fee_cents,
        &split_people(&participants, true),
        &split_people(&participants, false),
        &draft
            .costs
            .iter()
            .map(|cost| SplitAmount {
                amount_cents: cost.amount_cents,
                paid_by: cost.paid_by,
            })
            .collect::<Vec<_>>(),
    )
    .map_err(FinanceGigError::Invalid)?;
    if repayment_total > 0 && repayment_total > partner_pot {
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
async fn lock_expenses(
    transaction: &mut Transaction<'_, Postgres>,
    expense_ids: &[Uuid],
) -> Result<(), FinanceGigError> {
    if expense_ids.is_empty() {
        return Ok(());
    }
    sqlx::query("SELECT id FROM finance_expenses WHERE id = ANY($1) ORDER BY id FOR UPDATE")
        .bind(expense_ids)
        .fetch_all(&mut **transaction)
        .await?;
    Ok(())
}

#[cfg(feature = "ssr")]
async fn ensure_settlement_unchanged_after_payouts(
    transaction: &mut Transaction<'_, Postgres>,
    gig_id: Uuid,
    draft: &GigDraft,
) -> Result<(), FinanceGigError> {
    let has_payouts: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM finance_gig_payouts WHERE gig_id = $1)")
            .bind(gig_id)
            .fetch_one(&mut **transaction)
            .await?;
    if !has_payouts {
        return Ok(());
    }
    let (played_on, fee_cents): (chrono::NaiveDate, Option<i64>) =
        sqlx::query_as("SELECT played_on, fee_cents FROM finance_gigs WHERE id = $1")
            .bind(gig_id)
            .fetch_one(&mut **transaction)
            .await?;
    let mut member_ids = sqlx::query_scalar::<_, Uuid>(
        "SELECT member_id FROM finance_gig_participants WHERE gig_id = $1 AND is_partner = FALSE",
    )
    .bind(gig_id)
    .fetch_all(&mut **transaction)
    .await?;
    member_ids.sort();
    let mut draft_members = draft.member_ids.clone();
    draft_members.sort();
    let mut costs = sqlx::query_as::<_, (String, i64, Uuid)>(
        "SELECT description, amount_cents, paid_by FROM finance_gig_costs WHERE gig_id = $1",
    )
    .bind(gig_id)
    .fetch_all(&mut **transaction)
    .await?;
    costs.sort();
    let mut draft_costs = draft
        .costs
        .iter()
        .map(|cost| {
            (
                cost.description.trim().to_string(),
                cost.amount_cents,
                cost.paid_by,
            )
        })
        .collect::<Vec<_>>();
    draft_costs.sort();
    let mut repayments = sqlx::query_as::<_, (Uuid, i64)>(
        "SELECT expense_id, amount_cents FROM finance_repayments WHERE gig_id = $1",
    )
    .bind(gig_id)
    .fetch_all(&mut **transaction)
    .await?;
    repayments.sort();
    let mut draft_repayments = draft
        .repayments
        .iter()
        .map(|item| (item.expense_id, item.amount_cents))
        .collect::<Vec<_>>();
    draft_repayments.sort();
    if played_on != draft.played_on
        || fee_cents != draft.fee_cents
        || member_ids != draft_members
        || costs != draft_costs
        || repayments != draft_repayments
    {
        Err(FinanceGigError::Invalid(
            "This gig cannot change after payouts are saved",
        ))
    } else {
        Ok(())
    }
}

#[cfg(feature = "ssr")]
async fn ensure_cost_payer(
    transaction: &mut Transaction<'_, Postgres>,
    member_id: Uuid,
    previous_payers: &[Uuid],
) -> Result<(), FinanceGigError> {
    let active: Option<bool> = sqlx::query_scalar("SELECT active FROM members WHERE id = $1")
        .bind(member_id)
        .fetch_optional(&mut **transaction)
        .await?;
    if active == Some(true) || previous_payers.contains(&member_id) {
        Ok(())
    } else {
        Err(FinanceGigError::Invalid("Choose who paid this cost"))
    }
}

#[cfg(feature = "ssr")]
fn checked_sum(values: impl IntoIterator<Item = i64>) -> Result<i64, FinanceGigError> {
    values.into_iter().try_fold(0_i64, |sum, value| {
        sum.checked_add(value)
            .ok_or(FinanceGigError::Invalid("The fee is too large"))
    })
}

#[cfg(feature = "ssr")]
struct SettledRecord {
    record: GigRecord,
    deduction_cents: i64,
    claims: Vec<GigClaim>,
    unpaid: bool,
}

#[cfg(feature = "ssr")]
async fn load_settled(pool: &PgPool) -> Result<Vec<SettledRecord>, FinanceGigError> {
    let mut transaction = pool.begin().await?;
    let records = load_records(&mut transaction).await?;
    let members = load_members(&mut transaction).await?;
    transaction.commit().await?;
    let mut balances = HashMap::new();
    let mut books = Vec::new();
    for record in records {
        let settled = settle_gig(record, &balances, &members)?;
        if settled.record.fee_cents.is_some() {
            apply_gig_balances(&mut balances, &settled.claims, &settled.record.payouts);
        }
        books.push(settled);
    }
    Ok(books)
}

#[cfg(feature = "ssr")]
fn settle_gig(
    record: GigRecord,
    carry: &HashMap<Uuid, i64>,
    member_info: &HashMap<Uuid, MemberInfo>,
) -> Result<SettledRecord, FinanceGigError> {
    let Some(fee_cents) = record.fee_cents else {
        return Ok(SettledRecord {
            record,
            deduction_cents: 0,
            claims: Vec::new(),
            unpaid: false,
        });
    };
    let partners = split_people(&record.participants, true);
    let members = split_people(&record.participants, false);
    let mut claims = split_gig(
        fee_cents,
        &partners,
        &members,
        &record
            .costs
            .iter()
            .map(|cost| SplitAmount {
                amount_cents: cost.amount_cents,
                paid_by: cost.paid_by,
            })
            .collect::<Vec<_>>(),
        &record
            .repayments
            .iter()
            .map(|item| SplitAmount {
                amount_cents: item.amount_cents,
                paid_by: item.paid_by,
            })
            .collect::<Vec<_>>(),
    )
    .map_err(FinanceGigError::Invalid)?;
    fill_missing_names(&mut claims, member_info);
    add_carry_only_claims(&mut claims, carry, member_info);
    let cost_total: i64 = record.costs.iter().map(|cost| cost.amount_cents).sum();
    let member_ids: Vec<Uuid> = members.iter().map(|person| person.id).collect();
    let member_take: i64 = claims
        .iter()
        .filter(|claim| member_ids.contains(&claim.member_id))
        .map(|claim| claim.share_cents)
        .sum();
    let claims = claims
        .into_iter()
        .map(|claim| {
            let carry_cents = carry.get(&claim.member_id).copied().unwrap_or(0);
            GigClaim {
                member_id: claim.member_id,
                name: claim.name,
                is_partner: claim_is_partner(&record, claim.member_id, member_info),
                share_cents: claim.share_cents,
                repayment_share_cents: claim.repayment_share_cents,
                reimbursement_cents: claim.reimbursement_cents,
                claim_cents: claim.claim_cents,
                carry_cents,
                due_cents: claim.claim_cents + carry_cents,
                paid_cents: record
                    .payouts
                    .iter()
                    .find(|(member_id, _)| *member_id == claim.member_id)
                    .map(|(_, amount_cents)| *amount_cents),
            }
        })
        .collect::<Vec<_>>();
    let unpaid = claims.iter().any(|claim| claim.paid_cents.is_none());
    Ok(SettledRecord {
        record,
        deduction_cents: cost_total + member_take,
        claims,
        unpaid,
    })
}

#[cfg(feature = "ssr")]
fn split_people(participants: &[ParticipantRow], partners: bool) -> Vec<SplitPerson> {
    participants
        .iter()
        .filter(|person| person.is_partner == partners)
        .map(|person| SplitPerson {
            id: person.member_id,
            name: person.name.clone(),
        })
        .collect()
}

#[cfg(feature = "ssr")]
fn claim_is_partner(
    record: &GigRecord,
    member_id: Uuid,
    members: &HashMap<Uuid, MemberInfo>,
) -> bool {
    record
        .participants
        .iter()
        .find(|person| person.member_id == member_id)
        .map(|person| person.is_partner)
        .unwrap_or_else(|| {
            members
                .get(&member_id)
                .map(|member| member.is_partner)
                .unwrap_or(true)
        })
}

#[cfg(feature = "ssr")]
fn fill_missing_names(claims: &mut [PersonClaim], members: &HashMap<Uuid, MemberInfo>) {
    for claim in claims.iter_mut().filter(|claim| claim.name.is_empty()) {
        if let Some(member) = members.get(&claim.member_id) {
            claim.name = member.name.clone();
        }
    }
}

#[cfg(feature = "ssr")]
fn add_carry_only_claims(
    claims: &mut Vec<PersonClaim>,
    carry: &HashMap<Uuid, i64>,
    members: &HashMap<Uuid, MemberInfo>,
) {
    for (member_id, carry_cents) in carry {
        if *carry_cents == 0 || claims.iter().any(|claim| claim.member_id == *member_id) {
            continue;
        }
        claims.push(PersonClaim {
            member_id: *member_id,
            name: members
                .get(member_id)
                .map(|member| member.name.clone())
                .unwrap_or_default(),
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
}

/// Updates each person's open balance after one gig.
/// A recorded payout settles that gig's claim plus the previous balance.
/// Without a payout, the previous balance stays and this gig's claim waits.
#[cfg(feature = "ssr")]
fn apply_gig_balances(
    balances: &mut HashMap<Uuid, i64>,
    claims: &[GigClaim],
    payouts: &[(Uuid, i64)],
) {
    for claim in claims {
        let Some(paid_cents) = payouts
            .iter()
            .find(|(id, _)| *id == claim.member_id)
            .map(|(_, amount)| *amount)
        else {
            continue;
        };
        let due_cents = claim.claim_cents + balances.get(&claim.member_id).copied().unwrap_or(0);
        let next_cents = due_cents - paid_cents;
        if next_cents == 0 {
            balances.remove(&claim.member_id);
        } else {
            balances.insert(claim.member_id, next_cents);
        }
    }
}

#[cfg(all(test, feature = "ssr"))]
mod balance_tests {
    use super::*;

    fn claim(member_id: Uuid, claim_cents: i64) -> GigClaim {
        GigClaim {
            member_id,
            name: String::new(),
            is_partner: true,
            share_cents: 0,
            repayment_share_cents: 0,
            reimbursement_cents: 0,
            claim_cents,
            carry_cents: 0,
            due_cents: claim_cents,
            paid_cents: None,
        }
    }

    #[test]
    fn unpaid_remainder_moves_to_the_next_gig() {
        let anna = Uuid::new_v4();
        let mut balances = HashMap::new();
        apply_gig_balances(&mut balances, &[claim(anna, 10_000)], &[(anna, 9_000)]);
        assert_eq!(balances.get(&anna), Some(&1_000));

        apply_gig_balances(&mut balances, &[claim(anna, 8_000)], &[(anna, 9_000)]);
        assert_eq!(balances.get(&anna), None);
    }

    #[test]
    fn a_settled_balance_does_not_stay_open() {
        let anna = Uuid::new_v4();
        let mut balances = HashMap::new();
        apply_gig_balances(&mut balances, &[claim(anna, 10_000)], &[(anna, 10_000)]);
        assert!(balances.is_empty());
    }

    #[test]
    fn overpayment_reduces_the_next_payout() {
        let anna = Uuid::new_v4();
        let mut balances = HashMap::new();
        apply_gig_balances(&mut balances, &[claim(anna, 10_000)], &[(anna, 10_500)]);
        assert_eq!(balances.get(&anna), Some(&-500));
    }

    #[test]
    fn unsettled_gigs_keep_the_previous_balance() {
        let anna = Uuid::new_v4();
        let mut balances = HashMap::from([(anna, 1_000)]);
        apply_gig_balances(&mut balances, &[claim(anna, 8_000)], &[]);
        assert_eq!(balances.get(&anna), Some(&1_000));
    }
}

#[cfg(all(test, feature = "ssr"))]
#[path = "finance_gig_tests.rs"]
mod tests;
