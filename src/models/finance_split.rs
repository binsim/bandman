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
    pub repayment_share_cents: i64,
    pub reimbursement_cents: i64,
    pub claim_cents: i64,
}

/// Splits one gig. Gig costs are shared by everyone who takes part.
/// Repayments of GbR expenses are paid only by the partners.
pub fn split_gig(
    fee_cents: i64,
    partners: &[SplitPerson],
    members: &[SplitPerson],
    costs: &[SplitCost],
    repayments: &[SplitRepayment],
) -> Result<Vec<PersonClaim>, &'static str> {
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

    let cost_total = sum_amounts(costs.iter().map(|cost| cost.amount_cents))?;
    let repayment_total = sum_amounts(repayments.iter().map(|item| item.amount_cents))?;
    let shared_pot = fee_cents
        .checked_sub(cost_total)
        .ok_or("The fee is too large")?;
    let mut participants = partners.clone();
    participants.extend(members.iter().cloned());
    sort_people(&mut participants);
    let shared_shares = split_evenly(shared_pot, participants.len());
    let repayment_shares = split_evenly(repayment_total, partners.len());

    let mut claims = Vec::new();
    for (person, share) in participants.iter().zip(shared_shares) {
        let repayment_share = partners
            .iter()
            .position(|partner| partner.id == person.id)
            .map(|index| repayment_shares[index])
            .unwrap_or(0);
        claims.push(claim_for(person, share, repayment_share, costs, repayments));
    }

    let participant_ids = claims
        .iter()
        .map(|claim| claim.member_id)
        .collect::<Vec<_>>();
    for cost in costs {
        if let Some(paid_by) = cost.paid_by
            && !participant_ids.contains(&paid_by)
        {
            add_missing_reimbursement(&mut claims, paid_by, cost.amount_cents);
        }
    }
    for repayment in repayments {
        if !participant_ids.contains(&repayment.paid_by) {
            add_missing_reimbursement(&mut claims, repayment.paid_by, repayment.amount_cents);
        }
    }

    claims.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.member_id.cmp(&right.member_id))
    });

    Ok(claims)
}

/// Amount partners can use for GbR repayments after costs and member shares.
pub fn partner_pot_cents(
    fee_cents: i64,
    partners: &[SplitPerson],
    members: &[SplitPerson],
    costs: &[SplitCost],
) -> Result<i64, &'static str> {
    let cost_total = sum_amounts(costs.iter().map(|cost| cost.amount_cents))?;
    let claims = split_gig(fee_cents, partners, members, costs, &[])?;
    let member_take = claims
        .iter()
        .filter(|claim| members.iter().any(|member| member.id == claim.member_id))
        .map(|claim| claim.share_cents)
        .sum::<i64>();
    fee_cents
        .checked_sub(cost_total)
        .and_then(|value| value.checked_sub(member_take))
        .ok_or("The fee is too large")
}

pub(crate) fn split_evenly(total: i64, count: usize) -> Vec<i64> {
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

pub(crate) fn sort_people(people: &mut [SplitPerson]) {
    people.sort_by(|left, right| {
        left.name
            .to_lowercase()
            .cmp(&right.name.to_lowercase())
            .then_with(|| left.id.cmp(&right.id))
    });
}

#[cfg(feature = "ssr")]
pub(crate) fn people_for(
    participants: &[(Uuid, String, bool)],
    partners: bool,
) -> Vec<SplitPerson> {
    participants
        .iter()
        .filter(|item| item.2 == partners)
        .map(|item| SplitPerson {
            id: item.0,
            name: item.1.clone(),
        })
        .collect()
}

fn claim_for(
    person: &SplitPerson,
    share_cents: i64,
    repayment_share_cents: i64,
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
        repayment_share_cents,
        reimbursement_cents,
        claim_cents: share_cents - repayment_share_cents + reimbursement_cents,
    }
}

fn add_missing_reimbursement(claims: &mut Vec<PersonClaim>, member_id: Uuid, amount_cents: i64) {
    if let Some(claim) = claims.iter_mut().find(|claim| claim.member_id == member_id) {
        claim.reimbursement_cents += amount_cents;
        claim.claim_cents += amount_cents;
        return;
    }
    claims.push(PersonClaim {
        member_id,
        name: String::new(),
        share_cents: 0,
        repayment_share_cents: 0,
        reimbursement_cents: amount_cents,
        claim_cents: amount_cents,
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
        let claims = split_gig(
            100_000,
            &[anna.clone(), ben.clone(), clara.clone(), david.clone()],
            std::slice::from_ref(&emil),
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

        assert_eq!(share(&claims, emil.id), 17_000);
        assert_eq!(share(&claims, anna.id), 17_000);
        assert_eq!(repayment_share(&claims, anna.id), 1_000);
        assert_eq!(repayment_share(&claims, emil.id), 0);
        assert_eq!(claim(&claims, anna.id), 30_000);
        assert_eq!(claim(&claims, ben.id), 21_000);
        assert_eq!(claim(&claims, clara.id), 16_000);
        assert_eq!(claim(&claims, david.id), 16_000);
        assert_eq!(claim(&claims, emil.id), 17_000);
        assert_eq!(
            claims.iter().map(|item| item.claim_cents).sum::<i64>(),
            100_000
        );
    }

    #[test]
    fn members_share_gig_costs_when_they_take_part() {
        let anna = person("Anna");
        let emil = person("Emil");
        let claims = split_gig(
            10_000,
            std::slice::from_ref(&anna),
            std::slice::from_ref(&emil),
            &[SplitCost {
                amount_cents: 2_000,
                paid_by: Some(anna.id),
            }],
            &[],
        )
        .unwrap();

        assert_eq!(share(&claims, emil.id), 4_000);
        assert_eq!(claim(&claims, anna.id), 6_000);
        assert_eq!(claim(&claims, emil.id), 4_000);
    }

    #[test]
    fn reimburses_an_outsider_who_paid_costs() {
        let anna = person("Anna");
        let outsider = person("Frida");
        let claims = split_gig(
            10_000,
            std::slice::from_ref(&anna),
            &[],
            &[
                SplitCost {
                    amount_cents: 1_000,
                    paid_by: Some(outsider.id),
                },
                SplitCost {
                    amount_cents: 500,
                    paid_by: Some(outsider.id),
                },
            ],
            &[],
        )
        .unwrap();

        assert_eq!(claim(&claims, anna.id), 8_500);
        assert_eq!(claim(&claims, outsider.id), 1_500);
        assert_eq!(
            claims.iter().map(|item| item.claim_cents).sum::<i64>(),
            10_000
        );
    }

    #[test]
    fn rejects_missing_partners_and_negative_fees() {
        let anna = person("Anna");
        assert_eq!(
            split_gig(1_000, &[], &[], &[], &[]).unwrap_err(),
            "A gig needs at least one GbR partner"
        );
        assert_eq!(
            split_gig(-1, &[anna], &[], &[], &[]).unwrap_err(),
            "The fee cannot be negative"
        );
    }

    #[test]
    fn splits_without_members_and_keeps_cash_costs() {
        let anna = person("Anna");
        let ben = person("Ben");
        let claims = split_gig(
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

        assert_eq!(claim(&claims, anna.id), 4_500);
        assert_eq!(claim(&claims, ben.id), 4_500);
        assert_eq!(
            claims.iter().map(|item| item.claim_cents).sum::<i64>() + 1_000,
            10_000
        );
    }

    #[test]
    fn distributes_remainder_cents_and_negative_shares() {
        assert_eq!(split_evenly(5, 4), vec![2, 1, 1, 1]);
        assert_eq!(split_evenly(-5, 4), vec![-1, -1, -1, -2]);

        let anna = person("Anna");
        let ben = person("Ben");
        let claims = split_gig(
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
        assert_eq!(claim(&claims, anna.id), 200);
        assert_eq!(claim(&claims, ben.id), -100);
    }

    #[test]
    fn members_do_not_pay_gbr_repayments() {
        let anna = person("Anna");
        let ben = person("Ben");
        let emil = person("Emil");
        let claims = split_gig(
            3_000,
            &[anna.clone(), ben.clone()],
            std::slice::from_ref(&emil),
            &[SplitCost {
                amount_cents: 2_000,
                paid_by: Some(anna.id),
            }],
            &[SplitRepayment {
                amount_cents: 500,
                paid_by: anna.id,
            }],
        )
        .unwrap();

        assert_eq!(share(&claims, emil.id), 333);
        assert_eq!(repayment_share(&claims, emil.id), 0);
        assert_eq!(claim(&claims, emil.id), 333);
        assert_eq!(share(&claims, anna.id), 334);
        assert_eq!(repayment_share(&claims, anna.id), 250);
        assert_eq!(claim(&claims, anna.id), 2_584);
        assert_eq!(share(&claims, ben.id), 333);
        assert_eq!(repayment_share(&claims, ben.id), 250);
        assert_eq!(claim(&claims, ben.id), 83);
        assert_eq!(
            claims.iter().map(|item| item.claim_cents).sum::<i64>(),
            3_000
        );
    }

    fn claim(claims: &[PersonClaim], id: Uuid) -> i64 {
        person_claim(claims, id).claim_cents
    }

    fn share(claims: &[PersonClaim], id: Uuid) -> i64 {
        person_claim(claims, id).share_cents
    }

    fn repayment_share(claims: &[PersonClaim], id: Uuid) -> i64 {
        person_claim(claims, id).repayment_share_cents
    }

    fn person_claim(claims: &[PersonClaim], id: Uuid) -> &PersonClaim {
        claims.iter().find(|item| item.member_id == id).unwrap()
    }
}
