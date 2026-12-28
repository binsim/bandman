use super::gig_form_fields::CostRow;
use super::money::parse_money;
use crate::models::finance_split::{SplitCost, SplitPerson, partner_pot_cents};
use crate::models::{FinancePerson, short_text_ok};
use leptos_fluent::tr;
use uuid::Uuid;

pub(super) struct GigShareCheck<'a> {
    pub member_ids: &'a [Uuid],
    pub people: &'a [FinancePerson],
    pub partner_ids: &'a [Uuid],
}

pub(super) fn client_gig_errors(
    name: &str,
    played_on: &str,
    fee: &str,
    costs: &[CostRow],
    repayments: &[(Uuid, String)],
    open_amounts: &[(Uuid, i64)],
    share: GigShareCheck<'_>,
) -> super::gig_form::GigFormErrors {
    let mut errors = super::gig_form::GigFormErrors::new();
    if !short_text_ok(name) {
        errors.push((super::gig_form::GigErrorAt::Name, tr!("finance-error-name")));
    }
    if played_on.parse::<chrono::NaiveDate>().is_err() {
        errors.push((
            super::gig_form::GigErrorAt::Date,
            tr!("finance-invalid-date"),
        ));
    }
    let fee_cents = if fee.trim().is_empty() {
        None
    } else {
        match parse_money(fee) {
            Some(fee_cents) if fee_cents < 0 => {
                errors.push((
                    super::gig_form::GigErrorAt::Fee,
                    tr!("finance-error-fee-negative"),
                ));
                None
            }
            Some(fee_cents) => Some(fee_cents),
            None => {
                errors.push((
                    super::gig_form::GigErrorAt::Fee,
                    tr!("finance-invalid-amount"),
                ));
                None
            }
        }
    };
    let mut costs_valid = true;
    for cost in costs {
        if !short_text_ok(&cost.description) {
            errors.push((
                super::gig_form::GigErrorAt::CostDescription(cost.key),
                tr!("finance-error-description"),
            ));
            costs_valid = false;
        }
        match parse_money(&cost.amount) {
            Some(amount_cents) if amount_cents > 0 => {}
            Some(_) => {
                errors.push((
                    super::gig_form::GigErrorAt::CostAmount(cost.key),
                    tr!("finance-error-cost-positive"),
                ));
                costs_valid = false;
            }
            None => {
                errors.push((
                    super::gig_form::GigErrorAt::CostAmount(cost.key),
                    tr!("finance-invalid-amount"),
                ));
                costs_valid = false;
            }
        }
        if Uuid::parse_str(&cost.paid_by).is_err() {
            errors.push((
                super::gig_form::GigErrorAt::Costs,
                tr!("finance-error-cost-payer"),
            ));
            costs_valid = false;
        }
    }
    let mut repayment_total = 0_i64;
    let mut filled_repayments = Vec::new();
    for (expense_id, amount) in repayments {
        if amount.trim().is_empty() {
            continue;
        }
        filled_repayments.push(*expense_id);
        if fee.trim().is_empty() {
            errors.push((
                super::gig_form::GigErrorAt::Repayment(*expense_id),
                tr!("finance-repayment-needs-fee"),
            ));
            continue;
        }
        match parse_money(amount) {
            Some(amount_cents) if amount_cents > 0 => {
                if open_amounts
                    .iter()
                    .any(|(id, open_cents)| id == expense_id && amount_cents > *open_cents)
                {
                    errors.push((
                        super::gig_form::GigErrorAt::Repayment(*expense_id),
                        tr!("finance-error-repayment-over-open"),
                    ));
                } else {
                    repayment_total = repayment_total.saturating_add(amount_cents);
                }
            }
            Some(_) => errors.push((
                super::gig_form::GigErrorAt::Repayment(*expense_id),
                tr!("finance-error-repayment-positive"),
            )),
            None => errors.push((
                super::gig_form::GigErrorAt::Repayment(*expense_id),
                tr!("finance-invalid-amount"),
            )),
        }
    }
    if costs_valid
        && repayment_total > 0
        && fee_cents.is_some_and(|fee_cents| {
            form_partner_pot_cents(fee_cents, costs, share)
                .is_some_and(|partner_pot| repayment_total > partner_pot)
        })
    {
        for expense_id in filled_repayments {
            if !errors
                .iter()
                .any(|(field, _)| *field == super::gig_form::GigErrorAt::Repayment(expense_id))
            {
                errors.push((
                    super::gig_form::GigErrorAt::Repayment(expense_id),
                    tr!("finance-error-repayment-over-fee"),
                ));
            }
        }
    }
    errors
}

pub(super) fn gig_error_at(message: &str) -> super::gig_form::GigErrorAt {
    match message {
        "Enter a name with 1 to 80 characters" => super::gig_form::GigErrorAt::Name,
        "The fee cannot be negative" | "The fee is too large" => super::gig_form::GigErrorAt::Fee,
        "Enter a description with 1 to 80 characters"
        | "Enter a cost greater than zero"
        | "Choose who paid this cost" => super::gig_form::GigErrorAt::Costs,
        "Enter the fee before recording repayments"
        | "Enter a repayment greater than zero"
        | "Each expense can be repaid only once per gig"
        | "Repayments cannot be higher than the fee after costs"
        | "Choose an existing expense"
        | "A repayment cannot be higher than the open amount" => {
            super::gig_form::GigErrorAt::Repayments
        }
        _ => super::gig_form::GigErrorAt::Form,
    }
}

fn form_partner_pot_cents(
    fee_cents: i64,
    costs: &[CostRow],
    share: GigShareCheck<'_>,
) -> Option<i64> {
    partner_pot_cents(
        fee_cents,
        &split_people(share.people, share.partner_ids),
        &split_people(share.people, share.member_ids),
        &costs
            .iter()
            .map(|cost| SplitCost {
                amount_cents: parse_money(&cost.amount).unwrap_or(0),
                paid_by: Uuid::parse_str(&cost.paid_by).unwrap_or(Uuid::nil()),
            })
            .collect::<Vec<_>>(),
    )
    .ok()
}

fn split_people(people: &[FinancePerson], ids: &[Uuid]) -> Vec<SplitPerson> {
    ids.iter()
        .filter_map(|id| people.iter().find(|person| person.id == *id))
        .map(|person| SplitPerson {
            id: person.id,
            name: person.name.clone(),
        })
        .collect()
}
