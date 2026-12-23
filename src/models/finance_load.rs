use super::MemberRole;
use super::finance_gig::{
    FinanceExpenseRow, FinanceGigError, FinancePerson, GigCost, GigFormGig, GigRepaymentDraft,
    OpenExpense,
};
use chrono::{Datelike, NaiveDate};
use sqlx::PgPool;
use std::collections::HashMap;
use uuid::Uuid;

pub(super) struct GigRecord {
    pub id: Uuid,
    pub name: String,
    pub played_on: NaiveDate,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub fee_cents: Option<i64>,
    pub participants: Vec<ParticipantRow>,
    pub costs: Vec<GigCost>,
    pub repayments: Vec<RepaymentDetailRow>,
    pub payouts: Vec<(Uuid, i64)>,
}

pub(super) struct MemberInfo {
    pub name: String,
    pub is_partner: bool,
}

#[derive(Clone, sqlx::FromRow)]
pub(super) struct ParticipantRow {
    pub gig_id: Uuid,
    pub member_id: Uuid,
    pub name: String,
    pub is_partner: bool,
}

#[derive(Clone, sqlx::FromRow)]
pub(super) struct RepaymentDetailRow {
    gig_id: Uuid,
    pub expense_id: Uuid,
    pub description: String,
    pub paid_by_name: String,
    pub amount_cents: i64,
    pub paid_by: Uuid,
}

pub(super) async fn load_form_gig(
    pool: &PgPool,
    id: Uuid,
) -> Result<(GigFormGig, Vec<Uuid>), FinanceGigError> {
    let row = sqlx::query_as::<_, FormGigRow>(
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
    let costs = sqlx::query_as::<_, CostRow>(
        r#"
        SELECT c.gig_id, c.id, c.description, c.amount_cents, c.paid_by, m.name AS paid_by_name
        FROM finance_gig_costs c
        LEFT JOIN members m ON m.id = c.paid_by
        WHERE c.gig_id = $1
        ORDER BY c.description, c.id
        "#,
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let repayments = sqlx::query_as::<_, (Uuid, i64)>(
        "SELECT expense_id, amount_cents FROM finance_repayments WHERE gig_id = $1",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    let mut extra_ids = participants
        .iter()
        .map(|(member_id, _)| *member_id)
        .collect::<Vec<_>>();
    extra_ids.extend(costs.iter().filter_map(|cost| cost.paid_by));
    Ok((
        GigFormGig {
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
        extra_ids,
    ))
}

pub(crate) async fn load_people(
    pool: &PgPool,
    extra_ids: &[Uuid],
) -> Result<Vec<FinancePerson>, sqlx::Error> {
    let mut people = sqlx::query_as::<_, PersonRow>(
        "SELECT id, name, role, active FROM members WHERE active = TRUE ORDER BY lower(name), name",
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(person_from_row)
    .collect::<Result<Vec<_>, _>>()?;
    for id in extra_ids {
        if people.iter().all(|person| person.id != *id)
            && let Some(person) = load_person(pool, *id).await?
        {
            people.push(person);
        }
    }
    Ok(people)
}

pub(super) async fn load_open_expenses(
    pool: &PgPool,
    gig_id: Option<Uuid>,
) -> Result<Vec<OpenExpense>, FinanceGigError> {
    Ok(map_open_expenses(
        sqlx::query_as::<_, OpenExpenseRow>(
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
        .await?,
    ))
}

pub(super) async fn load_open_expenses_after(
    pool: &PgPool,
    gig: &GigRecord,
) -> Result<Vec<OpenExpense>, FinanceGigError> {
    Ok(map_open_expenses(
        sqlx::query_as::<_, OpenExpenseRow>(
            r#"
            SELECT e.id, e.description, m.name AS paid_by_name,
                   (e.amount_cents - COALESCE(SUM(r.amount_cents) FILTER (
                        WHERE g.played_on < $2
                           OR (g.played_on = $2 AND g.created_at < $3)
                           OR (g.played_on = $2 AND g.created_at = $3 AND g.id <= $1)
                   ), 0))::BIGINT AS open_cents
            FROM finance_expenses e
            JOIN members m ON m.id = e.paid_by
            LEFT JOIN finance_repayments r ON r.expense_id = e.id
            LEFT JOIN finance_gigs g ON g.id = r.gig_id
            GROUP BY e.id, m.name
            HAVING (e.amount_cents - COALESCE(SUM(r.amount_cents) FILTER (
                        WHERE g.played_on < $2
                           OR (g.played_on = $2 AND g.created_at < $3)
                           OR (g.played_on = $2 AND g.created_at = $3 AND g.id <= $1)
                   ), 0)) > 0
            ORDER BY e.spent_on, e.description
            "#,
        )
        .bind(gig.id)
        .bind(gig.played_on)
        .bind(gig.created_at)
        .fetch_all(pool)
        .await?,
    ))
}

pub(super) async fn load_payouts(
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

pub(super) async fn load_records(pool: &PgPool) -> Result<Vec<GigRecord>, FinanceGigError> {
    let gigs = sqlx::query_as::<_, GigRow>(
        "SELECT id, name, played_on, fee_cents, created_at FROM finance_gigs ORDER BY played_on, created_at, id",
    )
    .fetch_all(pool)
    .await?;
    let participants = sqlx::query_as::<_, ParticipantRow>(
        r#"
        SELECT p.gig_id, p.member_id, m.name, p.is_partner
        FROM finance_gig_participants p
        JOIN members m ON m.id = p.member_id
        "#,
    )
    .fetch_all(pool)
    .await?;
    let costs = sqlx::query_as::<_, CostRow>(
        r#"
        SELECT c.gig_id, c.id, c.description, c.amount_cents, c.paid_by, m.name AS paid_by_name
        FROM finance_gig_costs c
        LEFT JOIN members m ON m.id = c.paid_by
        ORDER BY c.description, c.id
        "#,
    )
    .fetch_all(pool)
    .await?;
    let repayments = sqlx::query_as::<_, RepaymentDetailRow>(
        r#"
        SELECT r.gig_id, r.expense_id, e.description, m.name AS paid_by_name, r.amount_cents, e.paid_by
        FROM finance_repayments r
        JOIN finance_expenses e ON e.id = r.expense_id
        JOIN members m ON m.id = e.paid_by
        ORDER BY e.description
        "#,
    )
    .fetch_all(pool)
    .await?;
    let payouts = sqlx::query_as::<_, PayoutRow>(
        "SELECT gig_id, member_id, amount_cents FROM finance_gig_payouts",
    )
    .fetch_all(pool)
    .await?;

    Ok(gigs
        .into_iter()
        .map(|gig| GigRecord {
            participants: participants
                .iter()
                .filter(|row| row.gig_id == gig.id)
                .cloned()
                .collect(),
            costs: costs
                .iter()
                .filter(|row| row.gig_id == gig.id)
                .cloned()
                .map(cost_from_row)
                .collect(),
            repayments: repayments
                .iter()
                .filter(|row| row.gig_id == gig.id)
                .cloned()
                .collect(),
            payouts: payouts
                .iter()
                .filter(|row| row.gig_id == gig.id)
                .map(|row| (row.member_id, row.amount_cents))
                .collect(),
            id: gig.id,
            name: gig.name,
            played_on: gig.played_on,
            created_at: gig.created_at,
            fee_cents: gig.fee_cents,
        })
        .collect())
}

pub(super) async fn load_expense_rows(
    pool: &PgPool,
    year: i32,
) -> Result<Vec<FinanceExpenseRow>, FinanceGigError> {
    let mut expenses = sqlx::query_as::<_, ExpenseListRow>(
        r#"
        SELECT e.id, e.description, e.spent_on, e.amount_cents,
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
    .await?
    .into_iter()
    .map(|expense| FinanceExpenseRow {
        id: expense.id,
        description: expense.description,
        date: expense.spent_on,
        amount_cents: expense.amount_cents,
        open_cents: expense.open_cents,
    })
    .collect::<Vec<_>>();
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

pub(super) async fn load_years(
    pool: &PgPool,
    current_year: i32,
) -> Result<Vec<i32>, FinanceGigError> {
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

pub(super) async fn load_members(
    pool: &PgPool,
) -> Result<HashMap<Uuid, MemberInfo>, FinanceGigError> {
    Ok(
        sqlx::query_as::<_, (Uuid, String, String)>("SELECT id, name, role FROM members")
            .fetch_all(pool)
            .await?
            .into_iter()
            .map(|(id, name, role)| {
                let is_partner = role
                    .parse::<MemberRole>()
                    .map(MemberRole::can_access_finance)
                    .unwrap_or(false);
                (id, MemberInfo { name, is_partner })
            })
            .collect(),
    )
}

fn map_open_expenses(rows: Vec<OpenExpenseRow>) -> Vec<OpenExpense> {
    rows.into_iter()
        .map(|row| OpenExpense {
            id: row.id,
            description: row.description,
            paid_by_name: row.paid_by_name,
            open_cents: row.open_cents,
        })
        .collect()
}

fn cost_from_row(row: CostRow) -> GigCost {
    GigCost {
        id: row.id,
        description: row.description,
        amount_cents: row.amount_cents,
        paid_by: row.paid_by,
        paid_by_name: row.paid_by_name,
    }
}

async fn load_person(pool: &PgPool, id: Uuid) -> Result<Option<FinancePerson>, sqlx::Error> {
    sqlx::query_as::<_, PersonRow>("SELECT id, name, role, active FROM members WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .map(person_from_row)
        .transpose()
}

fn person_from_row(row: PersonRow) -> Result<FinancePerson, sqlx::Error> {
    Ok(FinancePerson {
        id: row.id,
        name: row.name,
        role: row
            .role
            .parse()
            .map_err(|error: std::io::Error| sqlx::Error::ColumnDecode {
                index: "role".to_string(),
                source: Box::new(error),
            })?,
        active: row.active,
    })
}

#[derive(sqlx::FromRow)]
struct FormGigRow {
    id: Uuid,
    name: String,
    played_on: NaiveDate,
    fee_cents: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct GigRow {
    id: Uuid,
    name: String,
    played_on: NaiveDate,
    fee_cents: Option<i64>,
    created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(sqlx::FromRow)]
struct ExpenseListRow {
    id: Uuid,
    description: String,
    spent_on: NaiveDate,
    amount_cents: i64,
    open_cents: i64,
}

#[derive(Clone, sqlx::FromRow)]
struct CostRow {
    gig_id: Uuid,
    id: Uuid,
    description: String,
    amount_cents: i64,
    paid_by: Option<Uuid>,
    paid_by_name: Option<String>,
}

#[derive(sqlx::FromRow)]
struct PayoutRow {
    gig_id: Uuid,
    member_id: Uuid,
    amount_cents: i64,
}

#[derive(sqlx::FromRow)]
struct PersonRow {
    id: Uuid,
    name: String,
    role: String,
    active: bool,
}

#[derive(sqlx::FromRow)]
struct OpenExpenseRow {
    id: Uuid,
    description: String,
    paid_by_name: String,
    open_cents: i64,
}
