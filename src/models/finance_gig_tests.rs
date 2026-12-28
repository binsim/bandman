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
    let form = FinanceGig::form_data(&pool, Some(first)).await.unwrap();
    assert_eq!(
        form.open_expenses
            .iter()
            .find(|item| item.id == expense_id)
            .map(|item| item.open_cents),
        Some(12_000)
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
async fn settled_members_do_not_reappear_on_later_gigs(pool: PgPool) {
    let anna = Member::create(&pool, "Anna", MemberRole::Participant)
        .await
        .unwrap();
    let ben = Member::create(&pool, "Ben", MemberRole::Member)
        .await
        .unwrap();
    let mut first_draft = gig_draft(
        "Stadtfest",
        NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
        Some(10_000),
    );
    first_draft.member_ids = vec![ben.id];
    let first = FinanceGig::save(&pool, &first_draft).await.unwrap();
    let first_detail = FinanceGig::get(&pool, first).await.unwrap();
    let payouts = first_detail
        .claims
        .iter()
        .map(|claim| GigPayoutDraft {
            member_id: claim.member_id,
            amount_cents: claim.due_cents,
        })
        .collect::<Vec<_>>();
    FinanceGig::save_payouts(&pool, first, &payouts)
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
    assert!(detail.claims.iter().all(|claim| claim.member_id != ben.id));
    assert!(detail.claims.iter().any(|claim| claim.member_id == anna.id));
    assert!(detail.claims.iter().all(|claim| claim.paid_cents.is_none()));
    let overview = FinanceGig::overview(&pool, anna.id, 2026).await.unwrap();
    assert!(
        overview
            .gigs
            .iter()
            .any(|gig| gig.id == second && gig.unpaid)
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn overview_shows_unpaid_gigs(pool: PgPool) {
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

    let overview = FinanceGig::overview(&pool, anna.id, year).await.unwrap();
    assert!(
        overview
            .gigs
            .iter()
            .any(|gig| gig.id == gig_id && gig.unpaid)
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

    let overview = FinanceGig::overview(&pool, anna.id, year).await.unwrap();
    assert!(
        overview
            .gigs
            .iter()
            .any(|gig| gig.id == gig_id && !gig.unpaid)
    );

    let other_year = FinanceGig::overview(&pool, anna.id, year - 1)
        .await
        .unwrap();
    assert!(other_year.gigs.iter().all(|gig| gig.id != gig_id));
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

    let overview = FinanceGig::overview(&pool, anna.id, 2027).await.unwrap();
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
    let overview = FinanceGig::overview(&pool, anna.id, current_year + 1)
        .await
        .unwrap();
    assert_eq!(overview.expense_cents, 0);
    assert!(overview.expenses.iter().all(|item| item.id != expense_id));
    let current = FinanceGig::overview(&pool, anna.id, current_year)
        .await
        .unwrap();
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
    let overview = FinanceGig::overview(&pool, anna.id, 2027).await.unwrap();
    assert_eq!(overview.income_cents, 10_000);
    assert_eq!(overview.missing_fee_count, 0);
}

#[sqlx::test(migrations = "./migrations")]
async fn overview_counts_gig_deductions_and_band_expenses(pool: PgPool) {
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
    draft.costs = vec![GigCostDraft {
        description: "PA".into(),
        amount_cents: 2_000,
        paid_by: anna.id,
    }];
    FinanceGig::save(&pool, &draft).await.unwrap();

    let overview = FinanceGig::overview(&pool, anna.id, 2026).await.unwrap();
    let gig_deductions: i64 = overview.gigs.iter().map(|gig| gig.deduction_cents).sum();
    assert_eq!(overview.income_cents, 10_000);
    assert!(gig_deductions > 2_000);
    assert_eq!(overview.expense_cents, gig_deductions + 2_000);
    assert_eq!(overview.result_cents, 10_000 - overview.expense_cents);
}

#[sqlx::test(migrations = "./migrations")]
async fn gig_save_rejects_invalid_drafts(pool: PgPool) {
    Member::create(&pool, "Anna", MemberRole::Participant)
        .await
        .unwrap();

    assert!(matches!(
        FinanceGig::save(
            &pool,
            &gig_draft(
                "   ",
                NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                Some(10_000)
            ),
        )
        .await,
        Err(FinanceGigError::Invalid(_))
    ));
    assert!(matches!(
        FinanceGig::save(
            &pool,
            &gig_draft(
                "Stadtfest",
                NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                Some(-1)
            ),
        )
        .await,
        Err(FinanceGigError::Invalid(_))
    ));

    let mut planned = gig_draft(
        "Stadtfest",
        NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
        None,
    );
    planned.repayments = vec![GigRepaymentDraft {
        expense_id: Uuid::new_v4(),
        amount_cents: 1_000,
    }];
    assert!(matches!(
        FinanceGig::save(&pool, &planned).await,
        Err(FinanceGigError::Invalid(_))
    ));

    let anna = Member::create(&pool, "Ben", MemberRole::Participant)
        .await
        .unwrap();
    let emil = Member::create(&pool, "Emil", MemberRole::Member)
        .await
        .unwrap();
    let mut duplicate_members = gig_draft(
        "Stadtfest",
        NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
        Some(10_000),
    );
    duplicate_members.member_ids = vec![emil.id, emil.id];
    assert!(matches!(
        FinanceGig::save(&pool, &duplicate_members).await,
        Err(FinanceGigError::Invalid(_))
    ));

    let expense_id = FinanceExpense::save(
        &pool,
        &ExpenseDraft {
            id: None,
            description: "Proberaum".into(),
            amount_cents: 4_000,
            spent_on: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            paid_by: anna.id,
        },
    )
    .await
    .unwrap();
    let mut zero_repayment = gig_draft(
        "Stadtfest",
        NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
        Some(10_000),
    );
    zero_repayment.repayments = vec![GigRepaymentDraft {
        expense_id,
        amount_cents: 0,
    }];
    assert!(matches!(
        FinanceGig::save(&pool, &zero_repayment).await,
        Err(FinanceGigError::Invalid(_))
    ));

    let mut loss = gig_draft(
        "Verlust",
        NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
        Some(1_000),
    );
    loss.costs = vec![GigCostDraft {
        description: "PA".into(),
        amount_cents: 5_000,
        paid_by: anna.id,
    }];
    FinanceGig::save(&pool, &loss).await.unwrap();

    let mut loss_with_repayment = loss.clone();
    loss_with_repayment.id = None;
    loss_with_repayment.name = "Verlust mit Rückzahlung".into();
    loss_with_repayment.repayments = vec![GigRepaymentDraft {
        expense_id,
        amount_cents: 100,
    }];
    assert!(matches!(
        FinanceGig::save(&pool, &loss_with_repayment).await,
        Err(FinanceGigError::Invalid(_))
    ));

    let mut inactive_payer = gig_draft(
        "Stadtfest",
        NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
        Some(10_000),
    );
    let mut inactive = Member::create(&pool, "Clara", MemberRole::Participant)
        .await
        .unwrap();
    inactive
        .update_details(&pool, "Clara", MemberRole::Participant, false)
        .await
        .unwrap();
    inactive_payer.costs = vec![GigCostDraft {
        description: "PA".into(),
        amount_cents: 1_000,
        paid_by: inactive.id,
    }];
    assert!(matches!(
        FinanceGig::save(&pool, &inactive_payer).await,
        Err(FinanceGigError::Invalid(_))
    ));

    let mut missing_payer = gig_draft(
        "Stadtfest",
        NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
        Some(10_000),
    );
    missing_payer.costs = vec![GigCostDraft {
        description: "PA".into(),
        amount_cents: 1_000,
        paid_by: Uuid::nil(),
    }];
    assert!(matches!(
        FinanceGig::save(&pool, &missing_payer).await,
        Err(FinanceGigError::Invalid(_))
    ));
}

#[sqlx::test(migrations = "./migrations")]
async fn payouts_reject_invalid_amounts_and_block_fee_removal(pool: PgPool) {
    let anna = Member::create(&pool, "Anna", MemberRole::Participant)
        .await
        .unwrap();
    let gig_id = FinanceGig::save(
        &pool,
        &gig_draft(
            "Stadtfest",
            NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
            Some(10_000),
        ),
    )
    .await
    .unwrap();

    assert!(matches!(
        FinanceGig::save_payouts(
            &pool,
            gig_id,
            &[GigPayoutDraft {
                member_id: anna.id,
                amount_cents: -1,
            }],
        )
        .await,
        Err(FinanceGigError::Invalid(_))
    ));
    assert!(matches!(
        FinanceGig::save_payouts(
            &pool,
            gig_id,
            &[
                GigPayoutDraft {
                    member_id: anna.id,
                    amount_cents: 1_000,
                },
                GigPayoutDraft {
                    member_id: anna.id,
                    amount_cents: 2_000,
                },
            ],
        )
        .await,
        Err(FinanceGigError::Invalid(_))
    ));

    FinanceGig::save_payouts(
        &pool,
        gig_id,
        &[GigPayoutDraft {
            member_id: anna.id,
            amount_cents: 1_000,
        }],
    )
    .await
    .unwrap();
    assert!(matches!(
        FinanceGig::save(
            &pool,
            &GigDraft {
                id: Some(gig_id),
                name: "Stadtfest".into(),
                played_on: NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                fee_cents: None,
                member_ids: vec![],
                costs: vec![],
                repayments: vec![],
            },
        )
        .await,
        Err(FinanceGigError::Invalid(_))
    ));
    assert!(matches!(
        FinanceGig::save(
            &pool,
            &GigDraft {
                id: Some(gig_id),
                name: "Stadtfest".into(),
                played_on: NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                fee_cents: Some(12_000),
                member_ids: vec![],
                costs: vec![],
                repayments: vec![],
            },
        )
        .await,
        Err(FinanceGigError::Invalid(_))
    ));
    FinanceGig::save(
        &pool,
        &GigDraft {
            id: Some(gig_id),
            name: "Stadtfest neu".into(),
            played_on: NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
            fee_cents: Some(10_000),
            member_ids: vec![],
            costs: vec![],
            repayments: vec![],
        },
    )
    .await
    .unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn snapshot_members_can_be_saved_after_a_role_change(pool: PgPool) {
    let anna = Member::create(&pool, "Anna", MemberRole::Participant)
        .await
        .unwrap();
    let mut ben = Member::create(&pool, "Ben", MemberRole::Member)
        .await
        .unwrap();
    let mut draft = gig_draft(
        "Stadtfest",
        NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
        Some(10_000),
    );
    draft.member_ids = vec![ben.id];
    let gig_id = FinanceGig::save(&pool, &draft).await.unwrap();
    ben.update_details(&pool, "Ben", MemberRole::Participant, true)
        .await
        .unwrap();
    draft.id = Some(gig_id);
    draft.name = "Stadtfest neu".into();
    FinanceGig::save(&pool, &draft).await.unwrap();
    let detail = FinanceGig::get(&pool, gig_id).await.unwrap();
    assert!(
        detail
            .claims
            .iter()
            .any(|claim| claim.member_id == ben.id && !claim.is_partner)
    );
    assert!(
        detail
            .claims
            .iter()
            .any(|claim| claim.member_id == anna.id && claim.is_partner)
    );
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
