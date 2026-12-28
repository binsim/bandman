use super::finance_gig::{FinanceGigError, GigCostDraft, GigDraft};
use super::finance_split::{SplitCost, partner_pot_cents, people_for};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

pub(super) async fn insert_current_partners(
    transaction: &mut Transaction<'_, Postgres>,
    gig_id: Uuid,
) -> Result<(), FinanceGigError> {
    let inserted = sqlx::query(
        r#"
        INSERT INTO finance_gig_participants (gig_id, member_id, is_partner)
        SELECT $1, id, TRUE
        FROM members
        WHERE active = TRUE AND role IN ('admin', 'participant')
        "#,
    )
    .bind(gig_id)
    .execute(&mut **transaction)
    .await?;
    if inserted.rows_affected() == 0 {
        Err(FinanceGigError::Invalid(
            "A gig needs at least one GbR partner",
        ))
    } else {
        Ok(())
    }
}

pub(super) async fn replace_member_shares(
    transaction: &mut Transaction<'_, Postgres>,
    gig_id: Uuid,
    member_ids: &[Uuid],
) -> Result<(), FinanceGigError> {
    let existing = sqlx::query_scalar::<_, Uuid>(
        "SELECT member_id FROM finance_gig_participants WHERE gig_id = $1 AND is_partner = FALSE",
    )
    .bind(gig_id)
    .fetch_all(&mut **transaction)
    .await?;
    sqlx::query("DELETE FROM finance_gig_participants WHERE gig_id = $1 AND is_partner = FALSE")
        .bind(gig_id)
        .execute(&mut **transaction)
        .await?;
    for member_id in member_ids {
        let allowed: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS(
                SELECT 1 FROM members
                WHERE id = $1
                  AND (role = 'member' OR $1 = ANY($2))
                  AND (active = TRUE OR $1 = ANY($2))
            )
            "#,
        )
        .bind(member_id)
        .bind(&existing)
        .fetch_one(&mut **transaction)
        .await?;
        if !allowed {
            return Err(FinanceGigError::Invalid(
                "Choose valid members for this gig",
            ));
        }
        sqlx::query(
            "INSERT INTO finance_gig_participants (gig_id, member_id, is_partner) VALUES ($1, $2, FALSE)",
        )
        .bind(gig_id)
        .bind(member_id)
        .execute(&mut **transaction)
        .await?;
    }
    Ok(())
}

pub(super) async fn replace_costs(
    transaction: &mut Transaction<'_, Postgres>,
    gig_id: Uuid,
    costs: &[GigCostDraft],
) -> Result<(), FinanceGigError> {
    let previous_payers = sqlx::query_scalar::<_, Uuid>(
        "SELECT DISTINCT paid_by FROM finance_gig_costs WHERE gig_id = $1 AND paid_by IS NOT NULL",
    )
    .bind(gig_id)
    .fetch_all(&mut **transaction)
    .await?;
    sqlx::query("DELETE FROM finance_gig_costs WHERE gig_id = $1")
        .bind(gig_id)
        .execute(&mut **transaction)
        .await?;
    for cost in costs {
        if let Some(paid_by) = cost.paid_by {
            ensure_cost_payer(transaction, paid_by, &previous_payers).await?;
        }
        sqlx::query(
            r#"
            INSERT INTO finance_gig_costs (id, gig_id, description, amount_cents, paid_by)
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(gig_id)
        .bind(cost.description.trim())
        .bind(cost.amount_cents)
        .bind(cost.paid_by)
        .execute(&mut **transaction)
        .await?;
    }
    Ok(())
}

pub(super) async fn replace_repayments(
    transaction: &mut Transaction<'_, Postgres>,
    gig_id: Uuid,
    draft: &GigDraft,
) -> Result<(), FinanceGigError> {
    let mut expense_ids: Vec<Uuid> = draft
        .repayments
        .iter()
        .map(|item| item.expense_id)
        .collect();
    expense_ids.sort();
    expense_ids.dedup();
    if expense_ids.len() != draft.repayments.len() {
        return Err(FinanceGigError::Invalid(
            "Each expense can be repaid only once per gig",
        ));
    }
    if !expense_ids.is_empty() {
        sqlx::query("SELECT id FROM finance_expenses WHERE id = ANY($1) ORDER BY id FOR UPDATE")
            .bind(&expense_ids)
            .fetch_all(&mut **transaction)
            .await?;
    }

    sqlx::query("DELETE FROM finance_repayments WHERE gig_id = $1")
        .bind(gig_id)
        .execute(&mut **transaction)
        .await?;

    let Some(fee_cents) = draft.fee_cents else {
        return Ok(());
    };

    let repayment_total = checked_sum(draft.repayments.iter().map(|item| item.amount_cents))?;
    let participants = sqlx::query_as::<_, (Uuid, String, bool)>(
        r#"
        SELECT p.member_id, m.name, p.is_partner
        FROM finance_gig_participants p
        JOIN members m ON m.id = p.member_id
        WHERE p.gig_id = $1
        "#,
    )
    .bind(gig_id)
    .fetch_all(&mut **transaction)
    .await?;
    let partner_pot = partner_pot_cents(
        fee_cents,
        &people_for(&participants, true),
        &people_for(&participants, false),
        &draft
            .costs
            .iter()
            .map(|cost| SplitCost {
                amount_cents: cost.amount_cents,
                paid_by: cost.paid_by,
            })
            .collect::<Vec<_>>(),
    )
    .map_err(FinanceGigError::Invalid)?;
    if repayment_total > 0 && repayment_total > partner_pot {
        return Err(FinanceGigError::Invalid(
            "Repayments cannot be higher than the fee after costs",
        ));
    }

    for repayment in &draft.repayments {
        let open_cents: Option<i64> = sqlx::query_scalar(
            r#"
            SELECT (e.amount_cents - COALESCE(SUM(r.amount_cents), 0))::BIGINT
            FROM finance_expenses e
            LEFT JOIN finance_repayments r ON r.expense_id = e.id
            WHERE e.id = $1
            GROUP BY e.id
            "#,
        )
        .bind(repayment.expense_id)
        .fetch_optional(&mut **transaction)
        .await?;
        let Some(open_cents) = open_cents else {
            return Err(FinanceGigError::Invalid("Choose an existing expense"));
        };
        if repayment.amount_cents > open_cents {
            return Err(FinanceGigError::Invalid(
                "A repayment cannot be higher than the open amount",
            ));
        }
        sqlx::query(
            "INSERT INTO finance_repayments (gig_id, expense_id, amount_cents) VALUES ($1, $2, $3)",
        )
        .bind(gig_id)
        .bind(repayment.expense_id)
        .bind(repayment.amount_cents)
        .execute(&mut **transaction)
        .await?;
    }
    Ok(())
}

const FINANCE_BOOKS_LOCK: i64 = 8_723_640_111;

pub(crate) async fn lock_books(
    transaction: &mut Transaction<'_, Postgres>,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(FINANCE_BOOKS_LOCK)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

pub(super) async fn lock_gig(
    transaction: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> Result<(), FinanceGigError> {
    let found: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM finance_gigs WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut **transaction)
            .await?;
    found.map(|_| ()).ok_or(FinanceGigError::NotFound)
}

pub(super) async fn ensure_fee_can_be_removed(
    transaction: &mut Transaction<'_, Postgres>,
    gig_id: Uuid,
) -> Result<(), FinanceGigError> {
    let has_payouts: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM finance_gig_payouts WHERE gig_id = $1)")
            .bind(gig_id)
            .fetch_one(&mut **transaction)
            .await?;
    if has_payouts {
        Err(FinanceGigError::Invalid(
            "The fee cannot be removed after payouts are saved",
        ))
    } else {
        Ok(())
    }
}

pub(super) async fn ensure_settlement_unchanged_after_payouts(
    transaction: &mut Transaction<'_, Postgres>,
    gig_id: Uuid,
    draft: &GigDraft,
) -> Result<(), FinanceGigError> {
    let has_payouts: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM finance_gig_payouts WHERE gig_id = $1)")
            .bind(gig_id)
            .fetch_one(&mut **transaction)
            .await?;
    if !has_payouts {
        return Ok(());
    }
    let (played_on, fee_cents): (chrono::NaiveDate, Option<i64>) =
        sqlx::query_as("SELECT played_on, fee_cents FROM finance_gigs WHERE id = $1")
            .bind(gig_id)
            .fetch_one(&mut **transaction)
            .await?;
    let mut member_ids = sqlx::query_scalar::<_, Uuid>(
        "SELECT member_id FROM finance_gig_participants WHERE gig_id = $1 AND is_partner = FALSE",
    )
    .bind(gig_id)
    .fetch_all(&mut **transaction)
    .await?;
    member_ids.sort();
    let mut draft_members = draft.member_ids.clone();
    draft_members.sort();
    let mut costs = sqlx::query_as::<_, (String, i64, Option<Uuid>)>(
        "SELECT description, amount_cents, paid_by FROM finance_gig_costs WHERE gig_id = $1",
    )
    .bind(gig_id)
    .fetch_all(&mut **transaction)
    .await?;
    costs.sort();
    let mut draft_costs = draft
        .costs
        .iter()
        .map(|cost| {
            (
                cost.description.trim().to_string(),
                cost.amount_cents,
                cost.paid_by,
            )
        })
        .collect::<Vec<_>>();
    draft_costs.sort();
    let mut repayments = sqlx::query_as::<_, (Uuid, i64)>(
        "SELECT expense_id, amount_cents FROM finance_repayments WHERE gig_id = $1",
    )
    .bind(gig_id)
    .fetch_all(&mut **transaction)
    .await?;
    repayments.sort();
    let mut draft_repayments = draft
        .repayments
        .iter()
        .map(|item| (item.expense_id, item.amount_cents))
        .collect::<Vec<_>>();
    draft_repayments.sort();
    if played_on != draft.played_on
        || fee_cents != draft.fee_cents
        || member_ids != draft_members
        || costs != draft_costs
        || repayments != draft_repayments
    {
        Err(FinanceGigError::Invalid(
            "This gig cannot change after payouts are saved",
        ))
    } else {
        Ok(())
    }
}

async fn ensure_cost_payer(
    transaction: &mut Transaction<'_, Postgres>,
    member_id: Uuid,
    previous_payers: &[Uuid],
) -> Result<(), FinanceGigError> {
    let active: Option<bool> = sqlx::query_scalar("SELECT active FROM members WHERE id = $1")
        .bind(member_id)
        .fetch_optional(&mut **transaction)
        .await?;
    if active == Some(true) || previous_payers.contains(&member_id) {
        Ok(())
    } else {
        Err(FinanceGigError::Invalid("Choose who paid this cost"))
    }
}

fn checked_sum(values: impl IntoIterator<Item = i64>) -> Result<i64, FinanceGigError> {
    values.into_iter().try_fold(0_i64, |sum, value| {
        sum.checked_add(value)
            .ok_or(FinanceGigError::Invalid("The fee is too large"))
    })
}
