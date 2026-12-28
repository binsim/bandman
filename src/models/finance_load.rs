use super::MemberRole;
use super::finance_gig::{
    FinanceExpenseRow, FinanceGigError, FinancePerson, GigCost, GigFormGig, GigRepaymentDraft,
    OpenExpense,
};
use chrono::{Datelike, NaiveDate};
use sqlx::{PgPool, Postgres, Transaction};
use std::collections::HashMap;
use uuid::Uuid;

pub(super) struct GigRecord {
    pub id: Uuid,
    pub name: String,
    pub played_on: NaiveDate,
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
) -> Result<(GigFormGig, Vec<Uuid>, Vec<Uuid>), FinanceGigError> {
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
    let costs = load_cost_rows(pool, Some(id)).await?;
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
        participants
            .iter()
            .filter(|(_, is_partner)| *is_partner)
            .map(|(member_id, _)| *member_id)
            .collect(),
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
    let missing = extra_ids
        .iter()
        .copied()
        .filter(|id| people.iter().all(|person| person.id != *id))
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        let extras = sqlx::query_as::<_, PersonRow>(
            "SELECT id, name, role, active FROM members WHERE id = ANY($1) ORDER BY lower(name), name",
        )
        .bind(&missing)
        .fetch_all(pool)
        .await?
        .into_iter()
        .map(person_from_row)
        .collect::<Result<Vec<_>, _>>()?;
        people.extend(extras);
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

pub(super) async fn load_records(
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
    let costs = load_cost_rows_on(&mut *transaction, None).await?;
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

pub(super) async fn load_members(
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<HashMap<Uuid, MemberInfo>, FinanceGigError> {
    Ok(
        sqlx::query_as::<_, (Uuid, String, String)>("SELECT id, name, role FROM members")
            .fetch_all(&mut **transaction)
            .await?
            .into_iter()
            .map(|(id, name, role)| {
                let is_partner = role
                    .parse::<MemberRole>()
                    .map_err(|error| sqlx::Error::ColumnDecode {
                        index: "role".to_string(),
                        source: Box::new(error),
                    })?
                    .can_access_finance();
                Ok((id, MemberInfo { name, is_partner }))
            })
            .collect::<Result<HashMap<_, _>, sqlx::Error>>()?,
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

async fn load_cost_rows(pool: &PgPool, gig_id: Option<Uuid>) -> Result<Vec<CostRow>, sqlx::Error> {
    let mut connection = pool.acquire().await?;
    load_cost_rows_on(&mut connection, gig_id).await
}

async fn load_cost_rows_on(
    connection: &mut sqlx::PgConnection,
    gig_id: Option<Uuid>,
) -> Result<Vec<CostRow>, sqlx::Error> {
    let sql = if gig_id.is_some() {
        r#"
        SELECT c.gig_id, c.id, c.description, c.amount_cents, c.paid_by, m.name AS paid_by_name
        FROM finance_gig_costs c
        LEFT JOIN members m ON m.id = c.paid_by
        WHERE c.gig_id = $1
        ORDER BY c.description, c.id
        "#
    } else {
        r#"
        SELECT c.gig_id, c.id, c.description, c.amount_cents, c.paid_by, m.name AS paid_by_name
        FROM finance_gig_costs c
        LEFT JOIN members m ON m.id = c.paid_by
        ORDER BY c.description, c.id
        "#
    };
    let query = sqlx::query_as::<_, CostRow>(sql);
    match gig_id {
        Some(id) => query.bind(id).fetch_all(connection).await,
        None => query.fetch_all(connection).await,
    }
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
struct GigRow {
    id: Uuid,
    name: String,
    played_on: NaiveDate,
    fee_cents: Option<i64>,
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
