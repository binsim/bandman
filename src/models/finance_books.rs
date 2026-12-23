use super::finance_carry::apply_gig_balances;
use super::finance_gig::{
    FinanceExpenseRow, FinanceGigError, FinanceGigRow, FinanceOpenPayout, FinanceOverview,
    FinancePerson, GigClaim, GigCost, GigDetail, GigRepayment, OpenExpense,
};
use super::finance_split::{PersonClaim, SplitCost, SplitPerson, SplitRepayment, split_gig};
use chrono::{Datelike, NaiveDate};
use sqlx::PgPool;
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

pub(super) struct SettledGig {
    pub deduction_cents: i64,
    pub claims: Vec<GigClaim>,
    pub unpaid: bool,
}

#[derive(sqlx::FromRow)]
pub(super) struct ParticipantRow {
    pub gig_id: Uuid,
    pub member_id: Uuid,
    pub name: String,
    pub is_partner: bool,
}

#[derive(sqlx::FromRow)]
pub(super) struct RepaymentDetailRow {
    gig_id: Uuid,
    pub expense_id: Uuid,
    pub description: String,
    pub paid_by_name: String,
    pub amount_cents: i64,
    pub paid_by: Uuid,
}

pub(super) async fn overview(pool: &PgPool, year: i32) -> Result<FinanceOverview, FinanceGigError> {
    let years = load_years(pool, year).await?;
    let records = load_records(pool).await?;
    let names = load_names(pool).await?;
    let mut balances = HashMap::new();
    let mut open = HashMap::new();
    let mut gigs = Vec::new();
    let mut income_cents = 0;
    let mut deduction_cents = 0;

    for record in &records {
        let settled = settle_gig(record, &balances, &names)?;
        if let Some(fee_cents) = record.fee_cents {
            for claim in &settled.claims {
                *open.entry(claim.member_id).or_insert(0) += claim.claim_cents;
            }
            for (member_id, amount_cents) in &record.payouts {
                *open.entry(*member_id).or_insert(0) -= amount_cents;
            }
            apply_gig_balances(
                &mut balances,
                &settled
                    .claims
                    .iter()
                    .map(|claim| (claim.member_id, claim.claim_cents))
                    .collect::<Vec<_>>(),
                &record.payouts,
            );
            if record.played_on.year() == year {
                income_cents += fee_cents;
                deduction_cents += settled.deduction_cents;
            }
        }
        if record.played_on.year() == year {
            gigs.push(FinanceGigRow {
                id: record.id,
                name: record.name.clone(),
                date: record.played_on,
                fee_cents: record.fee_cents,
                deduction_cents: settled.deduction_cents,
                unpaid: settled.unpaid,
            });
        }
    }

    gigs.sort_by(|left, right| {
        right
            .date
            .cmp(&left.date)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });

    let expenses = load_expense_rows(pool, year).await?;
    let expense_cents =
        deduction_cents + expenses.iter().map(|item| item.amount_cents).sum::<i64>();
    Ok(FinanceOverview {
        year,
        years,
        income_cents,
        expense_cents,
        result_cents: income_cents - expense_cents,
        open_payouts: open_payouts(open, &names),
        gigs,
        expenses,
    })
}

pub(super) async fn get(pool: &PgPool, id: Uuid) -> Result<GigDetail, FinanceGigError> {
    let records = load_records(pool).await?;
    let names = load_names(pool).await?;
    let mut balances = HashMap::new();
    for record in &records {
        if record.id == id {
            let settled = settle_gig(record, &balances, &names)?;
            return Ok(GigDetail {
                id: record.id,
                name: record.name.clone(),
                played_on: record.played_on,
                fee_cents: record.fee_cents,
                deduction_cents: settled.deduction_cents,
                costs: record.costs.clone(),
                repayments: record
                    .repayments
                    .iter()
                    .map(|item| GigRepayment {
                        expense_id: item.expense_id,
                        description: item.description.clone(),
                        paid_by_name: item.paid_by_name.clone(),
                        amount_cents: item.amount_cents,
                    })
                    .collect(),
                member_ids: record
                    .participants
                    .iter()
                    .filter(|person| !person.is_partner)
                    .map(|person| person.member_id)
                    .collect(),
                claims: settled.claims,
            });
        }
        if record.fee_cents.is_some() {
            let settled = settle_gig(record, &balances, &names)?;
            apply_gig_balances(
                &mut balances,
                &settled
                    .claims
                    .iter()
                    .map(|claim| (claim.member_id, claim.claim_cents))
                    .collect::<Vec<_>>(),
                &record.payouts,
            );
        }
    }
    Err(FinanceGigError::NotFound)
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

fn settle_gig(
    record: &GigRecord,
    carry: &HashMap<Uuid, i64>,
    names: &HashMap<Uuid, String>,
) -> Result<SettledGig, FinanceGigError> {
    let Some(fee_cents) = record.fee_cents else {
        return Ok(SettledGig {
            deduction_cents: 0,
            claims: Vec::new(),
            unpaid: false,
        });
    };
    let partners = people_for(&record.participants, true);
    let members = people_for(&record.participants, false);
    let split = split_gig(
        fee_cents,
        &partners,
        &members,
        &record
            .costs
            .iter()
            .map(|cost| SplitCost {
                amount_cents: cost.amount_cents,
                paid_by: cost.paid_by,
            })
            .collect::<Vec<_>>(),
        &record
            .repayments
            .iter()
            .map(|item| SplitRepayment {
                amount_cents: item.amount_cents,
                paid_by: item.paid_by,
            })
            .collect::<Vec<_>>(),
    )
    .map_err(FinanceGigError::Invalid)?;
    let mut claims = split.claims;
    fill_missing_names(&mut claims, names);
    add_carry_only_claims(&mut claims, carry, names);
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
    Ok(SettledGig {
        deduction_cents: cost_total + member_take,
        claims,
        unpaid,
    })
}

async fn load_records(pool: &PgPool) -> Result<Vec<GigRecord>, FinanceGigError> {
    let gigs = sqlx::query_as::<_, GigRow>(
        "SELECT id, name, played_on, fee_cents FROM finance_gigs ORDER BY played_on, created_at, id",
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
                .map(|row| ParticipantRow {
                    gig_id: row.gig_id,
                    member_id: row.member_id,
                    name: row.name.clone(),
                    is_partner: row.is_partner,
                })
                .collect(),
            costs: costs
                .iter()
                .filter(|row| row.gig_id == gig.id)
                .map(|row| GigCost {
                    id: row.id,
                    description: row.description.clone(),
                    amount_cents: row.amount_cents,
                    paid_by: row.paid_by,
                    paid_by_name: row.paid_by_name.clone(),
                })
                .collect(),
            repayments: repayments
                .iter()
                .filter(|row| row.gig_id == gig.id)
                .map(|row| RepaymentDetailRow {
                    gig_id: row.gig_id,
                    expense_id: row.expense_id,
                    description: row.description.clone(),
                    paid_by_name: row.paid_by_name.clone(),
                    amount_cents: row.amount_cents,
                    paid_by: row.paid_by,
                })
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

async fn load_expense_rows(
    pool: &PgPool,
    year: i32,
) -> Result<Vec<FinanceExpenseRow>, FinanceGigError> {
    let mut expenses = sqlx::query_as::<_, ExpenseListRow>(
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
        right.date.cmp(&left.date).then_with(|| {
            left.description
                .to_lowercase()
                .cmp(&right.description.to_lowercase())
        })
    });
    Ok(expenses)
}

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

async fn load_names(pool: &PgPool) -> Result<HashMap<Uuid, String>, FinanceGigError> {
    Ok(
        sqlx::query_as::<_, (Uuid, String)>("SELECT id, name FROM members")
            .fetch_all(pool)
            .await?
            .into_iter()
            .collect(),
    )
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

fn fill_missing_names(claims: &mut [PersonClaim], names: &HashMap<Uuid, String>) {
    for claim in claims.iter_mut().filter(|claim| claim.name.is_empty()) {
        if let Some(name) = names.get(&claim.member_id) {
            claim.name = name.clone();
        }
    }
}

fn add_carry_only_claims(
    claims: &mut Vec<PersonClaim>,
    carry: &HashMap<Uuid, i64>,
    names: &HashMap<Uuid, String>,
) {
    for member_id in carry.keys() {
        if claims.iter().any(|claim| claim.member_id == *member_id) {
            continue;
        }
        claims.push(PersonClaim {
            member_id: *member_id,
            name: names.get(member_id).cloned().unwrap_or_default(),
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

fn open_payouts(
    mut open: HashMap<Uuid, i64>,
    names: &HashMap<Uuid, String>,
) -> Vec<FinanceOpenPayout> {
    open.retain(|_, amount| *amount != 0);
    let mut payouts = open
        .into_iter()
        .map(|(member_id, open_cents)| FinanceOpenPayout {
            member_id,
            name: names.get(&member_id).cloned().unwrap_or_default(),
            open_cents,
        })
        .collect::<Vec<_>>();
    payouts.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.member_id.cmp(&right.member_id))
    });
    payouts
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

#[derive(sqlx::FromRow)]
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
