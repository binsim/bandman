use super::*;
use crate::models::finance_expense::{ExpenseDraft, FinanceExpense};
use crate::models::{Member, MemberRole};
use chrono::Datelike;
use sqlx::PgPool;

fn gig_draft(name: &str, played_on: NaiveDate, fee_cents: Option<i64>) -> GigDraft {
    GigDraft {
        id: None,
        name: name.into(),
        played_on,
        fee_cents,
        member_ids: vec![],
        costs: vec![],
        repayments: vec![],
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn gig_snapshot_ignores_later_role_changes(pool: PgPool) {
    let anna = Member::create(&pool, "Anna", MemberRole::Participant)
        .await
        .unwrap();
    let gig_id = FinanceGig::save(
        &pool,
        &gig_draft(
            "Stadtfest",
            NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
            Some(100_000),
        ),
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
    assert!(detail.claims.iter().all(|claim| claim.is_partner));

    let mut draft = gig_draft(
        "Mit Member",
        NaiveDate::from_ymd_opt(2026, 12, 13).unwrap(),
        Some(90_000),
    );
    draft.member_ids = vec![later.id];
    let shared = FinanceGig::save(&pool, &draft).await.unwrap();
    let detail = FinanceGig::get(&pool, shared).await.unwrap();
    assert!(
        detail
            .claims
            .iter()
            .any(|claim| claim.member_id == later.id && !claim.is_partner)
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn form_data_loads_a_planned_gig_without_settlement(pool: PgPool) {
    let mut anna = Member::create(&pool, "Anna", MemberRole::Participant)
        .await
        .unwrap();
    let gig_id = FinanceGig::save(
        &pool,
        &gig_draft(
            "Stadtfest",
            NaiveDate::from_ymd_opt(2027, 6, 12).unwrap(),
            None,
        ),
    )
    .await
    .unwrap();
    anna.update_details(&pool, "Anna", MemberRole::Participant, false)
        .await
        .unwrap();

    let form = FinanceGig::form_data(&pool, Some(gig_id)).await.unwrap();
    let gig = form.gig.expect("planned gig");
    assert_eq!(gig.name, "Stadtfest");
    assert_eq!(gig.fee_cents, None);
    assert!(form.people.iter().any(|person| person.id == anna.id));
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
    let detail = FinanceGig::get(&pool, first).await.unwrap();
    assert_eq!(
        detail
            .open_expenses
            .iter()
            .find(|item| item.id == expense_id)
            .map(|item| item.open_cents),
        Some(8_000)
    );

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
        &gig_draft(
            "Stadtfest",
            NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
            Some(100_000),
        ),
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
        &gig_draft(
            "Stadtfest",
            NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
            Some(10_000),
        ),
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
        &gig_draft(
            "Weinfest",
            NaiveDate::from_ymd_opt(2026, 12, 13).unwrap(),
            Some(8_000),
        ),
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
    let year = chrono::Local::now().year();
    let anna = Member::create(&pool, "Anna", MemberRole::Participant)
        .await
        .unwrap();
    let gig_id = FinanceGig::save(
        &pool,
        &gig_draft(
            "Stadtfest",
            NaiveDate::from_ymd_opt(year, 12, 12).unwrap(),
            Some(10_000),
        ),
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

    let overview = FinanceGig::overview(&pool, year).await.unwrap();
    assert!(
        overview
            .gigs
            .iter()
            .any(|gig| gig.id == gig_id && gig.unpaid)
    );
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

    let overview = FinanceGig::overview(&pool, year).await.unwrap();
    assert!(
        overview
            .gigs
            .iter()
            .any(|gig| gig.id == gig_id && !gig.unpaid)
    );
    assert_eq!(
        overview
            .open_payouts
            .iter()
            .find(|item| item.member_id == anna.id)
            .map(|item| item.open_cents),
        Some(1_000)
    );

    let other_year = FinanceGig::overview(&pool, year - 1).await.unwrap();
    assert!(other_year.gigs.iter().all(|gig| gig.id != gig_id));
    assert!(other_year.open_payouts.is_empty());
}

#[sqlx::test(migrations = "./migrations")]
async fn planned_gigs_wait_for_a_fee_before_settlement(pool: PgPool) {
    let anna = Member::create(&pool, "Anna", MemberRole::Participant)
        .await
        .unwrap();
    let gig_id = FinanceGig::save(
        &pool,
        &gig_draft(
            "Stadtfest",
            NaiveDate::from_ymd_opt(2027, 6, 12).unwrap(),
            None,
        ),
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
    assert_eq!(overview.missing_fee_count, 1);
    assert!(
        overview
            .gigs
            .iter()
            .any(|gig| { gig.id == gig_id && gig.fee_cents.is_none() && !gig.unpaid })
    );
    assert!(
        overview
            .open_payouts
            .iter()
            .all(|item| item.member_id != anna.id)
    );
    let expense_id = FinanceExpense::save(
        &pool,
        &ExpenseDraft {
            id: None,
            description: "Proberaum".into(),
            amount_cents: 4_000,
            spent_on: NaiveDate::from_ymd_opt(chrono::Local::now().year() - 1, 3, 1).unwrap(),
            paid_by: anna.id,
        },
    )
    .await
    .unwrap();
    let current_year = chrono::Local::now().year();
    let overview = FinanceGig::overview(&pool, current_year + 1).await.unwrap();
    assert_eq!(overview.expense_cents, 0);
    assert!(overview.expenses.iter().all(|item| item.id != expense_id));
    let current = FinanceGig::overview(&pool, current_year).await.unwrap();
    assert_eq!(
        current
            .expenses
            .iter()
            .find(|item| item.id == expense_id)
            .map(|item| item.open_cents),
        Some(4_000)
    );
    assert_eq!(current.expense_cents, 0);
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
    assert_eq!(overview.missing_fee_count, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn overview_splits_income_into_costs_shares_and_expenses(pool: PgPool) {
    let anna = Member::create(&pool, "Anna", MemberRole::Participant)
        .await
        .unwrap();
    let emil = Member::create(&pool, "Emil", MemberRole::Member)
        .await
        .unwrap();
    FinanceExpense::save(
        &pool,
        &ExpenseDraft {
            id: None,
            description: "Saiten".into(),
            amount_cents: 2_000,
            spent_on: NaiveDate::from_ymd_opt(2026, 3, 1).unwrap(),
            paid_by: anna.id,
        },
    )
    .await
    .unwrap();
    let mut draft = gig_draft(
        "Stadtfest",
        NaiveDate::from_ymd_opt(2026, 6, 12).unwrap(),
        Some(10_000),
    );
    draft.member_ids = vec![emil.id];
    draft.costs = vec![crate::models::GigCostDraft {
        description: "PA".into(),
        amount_cents: 2_000,
        paid_by: None,
    }];
    FinanceGig::save(&pool, &draft).await.unwrap();

    let overview = FinanceGig::overview(&pool, 2026).await.unwrap();
    assert_eq!(overview.income_cents, 10_000);
    assert_eq!(overview.gig_cost_cents, 2_000);
    assert!(overview.member_share_cents > 0);
    assert_eq!(
        overview.expense_cents,
        overview.gig_cost_cents + overview.member_share_cents + 2_000
    );
    assert_eq!(overview.result_cents, 10_000 - overview.expense_cents);
}

async fn save_gig(
    pool: &PgPool,
    name: &str,
    fee_cents: i64,
    expense_id: Uuid,
    repayment: i64,
) -> Result<Uuid, FinanceGigError> {
    let mut draft = gig_draft(
        name,
        NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
        Some(fee_cents),
    );
    draft.repayments = vec![GigRepaymentDraft {
        expense_id,
        amount_cents: repayment,
    }];
    FinanceGig::save(pool, &draft).await
}
