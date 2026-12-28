use std::collections::HashMap;
use uuid::Uuid;

/// Updates each person's open balance after one gig.
/// A recorded payout settles that gig's claim plus the previous balance.
/// Without a payout, the previous balance stays and this gig's claim waits.
pub fn apply_gig_balances(
    balances: &mut HashMap<Uuid, i64>,
    claims: &[(Uuid, i64)],
    payouts: &[(Uuid, i64)],
) {
    for (member_id, claim_cents) in claims {
        let Some(paid_cents) = payouts
            .iter()
            .find(|(id, _)| id == member_id)
            .map(|(_, amount)| *amount)
        else {
            continue;
        };
        let due_cents = claim_cents + balances.get(member_id).copied().unwrap_or(0);
        let next_cents = due_cents - paid_cents;
        if next_cents == 0 {
            balances.remove(member_id);
        } else {
            balances.insert(*member_id, next_cents);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpaid_remainder_moves_to_the_next_gig() {
        let anna = Uuid::new_v4();
        let mut balances = HashMap::new();
        apply_gig_balances(&mut balances, &[(anna, 10_000)], &[(anna, 9_000)]);
        assert_eq!(balances.get(&anna), Some(&1_000));

        apply_gig_balances(&mut balances, &[(anna, 8_000)], &[(anna, 9_000)]);
        assert_eq!(balances.get(&anna), None);
    }

    #[test]
    fn a_settled_balance_does_not_stay_open() {
        let anna = Uuid::new_v4();
        let mut balances = HashMap::new();
        apply_gig_balances(&mut balances, &[(anna, 10_000)], &[(anna, 10_000)]);
        assert!(balances.is_empty());
    }

    #[test]
    fn overpayment_reduces_the_next_payout() {
        let anna = Uuid::new_v4();
        let mut balances = HashMap::new();
        apply_gig_balances(&mut balances, &[(anna, 10_000)], &[(anna, 10_500)]);
        assert_eq!(balances.get(&anna), Some(&-500));
    }

    #[test]
    fn unsettled_gigs_keep_the_previous_balance() {
        let anna = Uuid::new_v4();
        let mut balances = HashMap::from([(anna, 1_000)]);
        apply_gig_balances(&mut balances, &[(anna, 8_000)], &[]);
        assert_eq!(balances.get(&anna), Some(&1_000));
    }
}
