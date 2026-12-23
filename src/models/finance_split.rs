use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitPerson {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitCost {
    pub amount_cents: i64,
    pub paid_by: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitRepayment {
    pub amount_cents: i64,
    pub paid_by: Uuid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonClaim {
    pub member_id: Uuid,
    pub name: String,
    pub share_cents: i64,
    pub reimbursement_cents: i64,
    pub claim_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigSplit {
    pub member_share_cents: i64,
    pub claims: Vec<PersonClaim>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct YearTotals {
    pub income_cents: i64,
    pub expense_cents: i64,
    pub result_cents: i64,
}

/// Splits one gig. Members get an equal share of the fee before costs.
/// Partners share what remains after member shares, costs, and repayments.
pub fn split_gig(
    fee_cents: i64,
    partners: &[SplitPerson],
    members: &[SplitPerson],
    costs: &[SplitCost],
    repayments: &[SplitRepayment],
) -> Result<GigSplit, &'static str> {
    if partners.is_empty() {
        return Err("A gig needs at least one GbR partner");
    }
    if fee_cents < 0 {
        return Err("The fee cannot be negative");
    }

    let mut partners = partners.to_vec();
    let mut members = members.to_vec();
    sort_people(&mut partners);
    sort_people(&mut members);

    let heads = (partners.len() + members.len()) as i64;
    let member_share_cents = fee_cents / heads;
    let member_total = member_share_cents
        .checked_mul(members.len() as i64)
        .ok_or("The fee is too large")?;
    let cost_total = sum_amounts(costs.iter().map(|cost| cost.amount_cents))?;
    let repayment_total = sum_amounts(repayments.iter().map(|item| item.amount_cents))?;
    let partner_pot = fee_cents
        .checked_sub(member_total)
        .and_then(|value| value.checked_sub(cost_total))
        .and_then(|value| value.checked_sub(repayment_total))
        .ok_or("The fee is too large")?;
    let partner_shares = split_evenly(partner_pot, partners.len());

    let mut claims = Vec::new();
    for (person, share) in members.iter().zip(std::iter::repeat(member_share_cents)) {
        claims.push(claim_for(person, share, costs, repayments));
    }
    for (person, share) in partners.iter().zip(partner_shares) {
        claims.push(claim_for(person, share, costs, repayments));
    }

    for cost in costs {
        if let Some(paid_by) = cost.paid_by {
            add_missing_reimbursement(&mut claims, paid_by, cost.amount_cents);
        }
    }
    for repayment in repayments {
        add_missing_reimbursement(&mut claims, repayment.paid_by, repayment.amount_cents);
    }

    claims.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.member_id.cmp(&right.member_id))
    });

    Ok(GigSplit {
        member_share_cents,
        claims,
    })
}

pub fn year_totals(
    fees: impl IntoIterator<Item = i64>,
    gig_deductions: impl IntoIterator<Item = i64>,
    expenses: impl IntoIterator<Item = i64>,
) -> YearTotals {
    let income_cents = fees.into_iter().sum();
    let expense_cents = gig_deductions.into_iter().sum::<i64>() + expenses.into_iter().sum::<i64>();
    YearTotals {
        income_cents,
        expense_cents,
        result_cents: income_cents - expense_cents,
    }
}

pub fn split_evenly(total: i64, count: usize) -> Vec<i64> {
    if count == 0 {
        return Vec::new();
    }
    let count = count as i64;
    let base = total.div_euclid(count);
    let remainder = total.rem_euclid(count);
    (0..count)
        .map(|index| if index < remainder { base + 1 } else { base })
        .collect()
}

fn claim_for(
    person: &SplitPerson,
    share_cents: i64,
    costs: &[SplitCost],
    repayments: &[SplitRepayment],
) -> PersonClaim {
    let reimbursement_cents = costs
        .iter()
        .filter(|cost| cost.paid_by == Some(person.id))
        .map(|cost| cost.amount_cents)
        .sum::<i64>()
        + repayments
            .iter()
            .filter(|repayment| repayment.paid_by == person.id)
            .map(|repayment| repayment.amount_cents)
            .sum::<i64>();
    PersonClaim {
        member_id: person.id,
        name: person.name.clone(),
        share_cents,
        reimbursement_cents,
        claim_cents: share_cents + reimbursement_cents,
    }
}

fn add_missing_reimbursement(claims: &mut Vec<PersonClaim>, member_id: Uuid, amount_cents: i64) {
    if let Some(claim) = claims.iter_mut().find(|claim| claim.member_id == member_id) {
        if claim.share_cents == 0 && claim.name.is_empty() {
            claim.reimbursement_cents += amount_cents;
            claim.claim_cents += amount_cents;
        }
        return;
    }
    claims.push(PersonClaim {
        member_id,
        name: String::new(),
        share_cents: 0,
        reimbursement_cents: amount_cents,
        claim_cents: amount_cents,
    });
}

fn sort_people(people: &mut [SplitPerson]) {
    people.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.id.cmp(&right.id))
    });
}

fn sum_amounts(values: impl IntoIterator<Item = i64>) -> Result<i64, &'static str> {
    values.into_iter().try_fold(0_i64, |sum, value| {
        if value < 0 {
            Err("Amounts cannot be negative")
        } else {
            sum.checked_add(value).ok_or("The fee is too large")
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(name: &str) -> SplitPerson {
        SplitPerson {
            id: Uuid::new_v4(),
            name: name.to_string(),
        }
    }

    #[test]
    fn splits_the_stadtfest_example() {
        let anna = person("Anna");
        let ben = person("Ben");
        let clara = person("Clara");
        let david = person("David");
        let emil = person("Emil");
        let split = split_gig(
            100_000,
            &[anna.clone(), ben.clone(), clara.clone(), david.clone()],
            &[emil.clone()],
            &[
                SplitCost {
                    amount_cents: 10_000,
                    paid_by: Some(anna.id),
                },
                SplitCost {
                    amount_cents: 5_000,
                    paid_by: Some(ben.id),
                },
            ],
            &[SplitRepayment {
                amount_cents: 4_000,
                paid_by: anna.id,
            }],
        )
        .unwrap();

        assert_eq!(split.member_share_cents, 20_000);
        assert_eq!(claim(&split, anna.id), 29_250);
        assert_eq!(claim(&split, ben.id), 20_250);
        assert_eq!(claim(&split, clara.id), 15_250);
        assert_eq!(claim(&split, david.id), 15_250);
        assert_eq!(claim(&split, emil.id), 20_000);
        assert_eq!(
            split
                .claims
                .iter()
                .map(|item| item.claim_cents)
                .sum::<i64>(),
            100_000
        );
    }

    #[test]
    fn splits_without_members_and_keeps_cash_costs() {
        let anna = person("Anna");
        let ben = person("Ben");
        let split = split_gig(
            10_000,
            &[anna.clone(), ben.clone()],
            &[],
            &[SplitCost {
                amount_cents: 1_000,
                paid_by: None,
            }],
            &[],
        )
        .unwrap();

        assert_eq!(claim(&split, anna.id), 4_500);
        assert_eq!(claim(&split, ben.id), 4_500);
        assert_eq!(
            split
                .claims
                .iter()
                .map(|item| item.claim_cents)
                .sum::<i64>()
                + 1_000,
            10_000
        );
    }

    #[test]
    fn distributes_remainder_cents_and_negative_shares() {
        assert_eq!(split_evenly(5, 4), vec![2, 1, 1, 1]);
        assert_eq!(split_evenly(-5, 4), vec![-1, -1, -1, -2]);

        let anna = person("Anna");
        let ben = person("Ben");
        let split = split_gig(
            100,
            &[anna.clone(), ben.clone()],
            &[],
            &[SplitCost {
                amount_cents: 300,
                paid_by: Some(anna.id),
            }],
            &[],
        )
        .unwrap();
        assert_eq!(claim(&split, anna.id), 200);
        assert_eq!(claim(&split, ben.id), -100);
    }

    #[test]
    fn year_totals_do_not_count_repayments_twice() {
        let totals = year_totals([100_000], [35_000], [12_000]);
        assert_eq!(totals.income_cents, 100_000);
        assert_eq!(totals.expense_cents, 47_000);
        assert_eq!(totals.result_cents, 53_000);
    }

    fn claim(split: &GigSplit, id: Uuid) -> i64 {
        split
            .claims
            .iter()
            .find(|item| item.member_id == id)
            .unwrap()
            .claim_cents
    }
}
