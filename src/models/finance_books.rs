use super::finance_carry::apply_gig_balances;
use super::finance_gig::{
    FinanceGigError, FinanceGigRow, FinanceOpenPayout, FinanceOverview, GigClaim, GigDetail,
    GigRepayment,
};
pub(crate) use super::finance_load::load_people;
use super::finance_load::{
    GigRecord, MemberInfo, load_expense_rows, load_members, load_open_expenses_after, load_records,
    load_years,
};
use super::finance_split::{PersonClaim, SplitCost, SplitRepayment, people_for, split_gig};
use chrono::Datelike;
use sqlx::PgPool;
use std::collections::HashMap;
use uuid::Uuid;

pub(super) struct SettledGig {
    pub deduction_cents: i64,
    pub claims: Vec<GigClaim>,
    pub unpaid: bool,
}

struct SettledBooks {
    records: Vec<GigRecord>,
    settled: Vec<SettledGig>,
    members: HashMap<Uuid, MemberInfo>,
}

pub(super) async fn overview(pool: &PgPool, year: i32) -> Result<FinanceOverview, FinanceGigError> {
    let years = load_years(pool, year).await?;
    let books = load_settled(pool).await?;
    let mut open = HashMap::new();
    let mut gigs = Vec::new();
    let mut income_cents = 0;
    let mut deduction_cents = 0;
    let mut gig_cost_cents = 0;
    let mut member_share_cents = 0;
    let mut missing_fee_count = 0;

    for (record, settled) in books.records.iter().zip(&books.settled) {
        if let Some(fee_cents) = record.fee_cents {
            for claim in &settled.claims {
                *open.entry(claim.member_id).or_insert(0) += claim.claim_cents;
            }
            for (member_id, amount_cents) in &record.payouts {
                *open.entry(*member_id).or_insert(0) -= amount_cents;
            }
            if record.played_on.year() == year {
                let cost_cents: i64 = record.costs.iter().map(|cost| cost.amount_cents).sum();
                income_cents += fee_cents;
                deduction_cents += settled.deduction_cents;
                gig_cost_cents += cost_cents;
                member_share_cents += settled.deduction_cents - cost_cents;
            }
        } else if record.played_on.year() == year {
            missing_fee_count += 1;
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
    let band_expense_cents = expenses
        .iter()
        .filter(|item| item.date.year() == year)
        .map(|item| item.amount_cents)
        .sum::<i64>();
    let expense_cents = deduction_cents + band_expense_cents;
    let payouts = if year == chrono::Local::now().year() {
        open_payouts(open, &books.members)
    } else {
        Vec::new()
    };
    Ok(FinanceOverview {
        year,
        years,
        income_cents,
        expense_cents,
        result_cents: income_cents - expense_cents,
        gig_cost_cents,
        member_share_cents,
        missing_fee_count,
        open_payouts: payouts,
        gigs,
        expenses,
    })
}

pub(super) async fn get(pool: &PgPool, id: Uuid) -> Result<GigDetail, FinanceGigError> {
    let books = load_settled(pool).await?;
    let Some((record, settled)) = books
        .records
        .iter()
        .zip(books.settled)
        .find(|(record, _)| record.id == id)
    else {
        return Err(FinanceGigError::NotFound);
    };
    Ok(GigDetail {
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
        open_expenses: load_open_expenses_after(pool, record).await?,
    })
}

async fn load_settled(pool: &PgPool) -> Result<SettledBooks, FinanceGigError> {
    let records = load_records(pool).await?;
    let members = load_members(pool).await?;
    let names = members
        .iter()
        .map(|(id, member)| (*id, member.name.clone()))
        .collect::<HashMap<_, _>>();
    let partner_flags = members
        .iter()
        .map(|(id, member)| (*id, member.is_partner))
        .collect::<HashMap<_, _>>();
    let mut balances = HashMap::new();
    let mut settled = Vec::new();
    for record in &records {
        let gig = settle_gig(record, &balances, &names, &partner_flags)?;
        if record.fee_cents.is_some() {
            apply_gig_balances(
                &mut balances,
                &gig.claims
                    .iter()
                    .map(|claim| (claim.member_id, claim.claim_cents))
                    .collect::<Vec<_>>(),
                &record.payouts,
            );
        }
        settled.push(gig);
    }
    Ok(SettledBooks {
        records,
        settled,
        members,
    })
}

fn settle_gig(
    record: &GigRecord,
    carry: &HashMap<Uuid, i64>,
    names: &HashMap<Uuid, String>,
    partner_flags: &HashMap<Uuid, bool>,
) -> Result<SettledGig, FinanceGigError> {
    let Some(fee_cents) = record.fee_cents else {
        return Ok(SettledGig {
            deduction_cents: 0,
            claims: Vec::new(),
            unpaid: false,
        });
    };
    let participants = record
        .participants
        .iter()
        .map(|person| (person.member_id, person.name.clone(), person.is_partner))
        .collect::<Vec<_>>();
    let partners = people_for(&participants, true);
    let members = people_for(&participants, false);
    let mut claims = split_gig(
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
                is_partner: claim_is_partner(record, claim.member_id, partner_flags),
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

fn claim_is_partner(
    record: &GigRecord,
    member_id: Uuid,
    partner_flags: &HashMap<Uuid, bool>,
) -> bool {
    record
        .participants
        .iter()
        .find(|person| person.member_id == member_id)
        .map(|person| person.is_partner)
        .unwrap_or_else(|| partner_flags.get(&member_id).copied().unwrap_or(true))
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
    members: &HashMap<Uuid, MemberInfo>,
) -> Vec<FinanceOpenPayout> {
    open.retain(|_, amount| *amount != 0);
    let mut payouts = open
        .into_iter()
        .map(|(member_id, open_cents)| FinanceOpenPayout {
            member_id,
            name: members
                .get(&member_id)
                .map(|member| member.name.clone())
                .unwrap_or_default(),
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
