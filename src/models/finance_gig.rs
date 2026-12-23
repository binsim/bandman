use super::MemberRole;
#[cfg(feature = "ssr")]
use super::finance_expense::validate_description;
#[cfg(feature = "ssr")]
use super::finance_split::{SplitCost, SplitPerson, SplitRepayment, split_gig, year_totals};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[cfg(feature = "ssr")]
use sqlx::{PgPool, Postgres, Transaction};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinancePerson {
    pub id: Uuid,
    pub name: String,
    pub role: MemberRole,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenExpense {
    pub id: Uuid,
    pub description: String,
    pub paid_by_name: String,
    pub open_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigCost {
    pub id: Uuid,
    pub description: String,
    pub amount_cents: i64,
    pub paid_by: Option<Uuid>,
    pub paid_by_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigRepayment {
    pub expense_id: Uuid,
    pub description: String,
    pub paid_by_name: String,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigClaim {
    pub member_id: Uuid,
    pub name: String,
    pub share_cents: i64,
    pub reimbursement_cents: i64,
    pub claim_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigDetail {
    pub id: Uuid,
    pub name: String,
    pub played_on: NaiveDate,
    pub fee_cents: i64,
    pub deduction_cents: i64,
    pub member_share_cents: i64,
    pub costs: Vec<GigCost>,
    pub repayments: Vec<GigRepayment>,
    pub member_ids: Vec<Uuid>,
    pub claims: Vec<GigClaim>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigCostDraft {
    pub id: Option<Uuid>,
    pub description: String,
    pub amount_cents: i64,
    pub paid_by: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigRepaymentDraft {
    pub expense_id: Uuid,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigDraft {
    pub id: Option<Uuid>,
    pub name: String,
    pub played_on: NaiveDate,
    pub fee_cents: i64,
    pub member_ids: Vec<Uuid>,
    pub costs: Vec<GigCostDraft>,
    pub repayments: Vec<GigRepaymentDraft>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GigFormData {
    pub people: Vec<FinancePerson>,
    pub open_expenses: Vec<OpenExpense>,
    pub gig: Option<GigDetail>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FinanceEntry {
    Gig {
        id: Uuid,
        name: String,
        date: NaiveDate,
        fee_cents: i64,
        deduction_cents: i64,
    },
    Expense {
        id: Uuid,
        description: String,
        date: NaiveDate,
        amount_cents: i64,
        open_cents: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinanceOverview {
    pub year: i32,
    pub years: Vec<i32>,
    pub income_cents: i64,
    pub expense_cents: i64,
    pub result_cents: i64,
    pub entries: Vec<FinanceEntry>,
}

#[cfg(feature = "ssr")]
#[derive(Debug, thiserror::Error)]
pub enum FinanceGigError {
    #[error("{0}")]
    Invalid(&'static str),
    #[error("Gig not found")]
    NotFound,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[cfg(feature = "ssr")]
pub struct FinanceGig;

#[cfg(feature = "ssr")]
impl FinanceGig {
    pub async fn overview(pool: &PgPool, year: i32) -> Result<FinanceOverview, FinanceGigError> {
        let years = load_years(pool, year).await?;
        let gig_ids = sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM finance_gigs WHERE EXTRACT(YEAR FROM played_on) = $1",
        )
        .bind(year)
        .fetch_all(pool)
        .await?;

        let mut entries = Vec::new();
        let mut fees = Vec::new();
        let mut deductions = Vec::new();
        for gig_id in gig_ids {
            let detail = Self::get(pool, gig_id).await?;
            fees.push(detail.fee_cents);
            deductions.push(detail.deduction_cents);
            entries.push(FinanceEntry::Gig {
                id: detail.id,
                name: detail.name,
                date: detail.played_on,
                fee_cents: detail.fee_cents,
                deduction_cents: detail.deduction_cents,
            });
        }

        let expenses = sqlx::query_as::<_, ExpenseListRow>(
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
        .await?;
        let expense_amounts: Vec<i64> = expenses.iter().map(|item| item.amount_cents).collect();
        for expense in expenses {
            entries.push(FinanceEntry::Expense {
                id: expense.id,
                description: expense.description,
                date: expense.spent_on,
                amount_cents: expense.amount_cents,
                open_cents: expense.open_cents,
            });
        }
        entries.sort_by(|left, right| {
            entry_date(right).cmp(&entry_date(left)).then_with(|| {
                entry_name(left)
                    .to_lowercase()
                    .cmp(&entry_name(right).to_lowercase())
            })
        });

        let totals = year_totals(fees, deductions, expense_amounts);
        Ok(FinanceOverview {
            year,
            years,
            income_cents: totals.income_cents,
            expense_cents: totals.expense_cents,
            result_cents: totals.result_cents,
            entries,
        })
    }

    pub async fn form_data(
        pool: &PgPool,
        gig_id: Option<Uuid>,
    ) -> Result<GigFormData, FinanceGigError> {
        let gig = match gig_id {
            Some(id) => Some(Self::get(pool, id).await?),
            None => None,
        };
        Ok(GigFormData {
            people: load_people(pool, gig.as_ref()).await?,
            open_expenses: load_open_expenses(pool, gig_id).await?,
            gig,
        })
    }

    pub async fn get(pool: &PgPool, id: Uuid) -> Result<GigDetail, FinanceGigError> {
        let gig = sqlx::query_as::<_, GigRow>(
            "SELECT id, name, played_on, fee_cents FROM finance_gigs WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or(FinanceGigError::NotFound)?;
        let participants = load_participants(pool, id).await?;
        let costs = load_costs(pool, id).await?;
        let repayments = load_repayments(pool, id).await?;
        let partners = people_for(&participants, true);
        let members = people_for(&participants, false);
        let split = split_gig(
            gig.fee_cents,
            &partners,
            &members,
            &costs
                .iter()
                .map(|cost| SplitCost {
                    amount_cents: cost.amount_cents,
                    paid_by: cost.paid_by,
                })
                .collect::<Vec<_>>(),
            &repayments
                .iter()
                .map(|item| SplitRepayment {
                    amount_cents: item.amount_cents,
                    paid_by: item.paid_by,
                })
                .collect::<Vec<_>>(),
        )
        .map_err(FinanceGigError::Invalid)?;

        let mut claims = split.claims;
        fill_missing_names(pool, &mut claims).await?;
        let cost_total: i64 = costs.iter().map(|cost| cost.amount_cents).sum();
        let deduction_cents = cost_total + split.member_share_cents * members.len() as i64;

        Ok(GigDetail {
            id: gig.id,
            name: gig.name,
            played_on: gig.played_on,
            fee_cents: gig.fee_cents,
            deduction_cents,
            member_share_cents: split.member_share_cents,
            costs,
            repayments: repayments
                .into_iter()
                .map(|item| GigRepayment {
                    expense_id: item.expense_id,
                    description: item.description,
                    paid_by_name: item.paid_by_name,
                    amount_cents: item.amount_cents,
                })
                .collect(),
            member_ids: members.into_iter().map(|person| person.id).collect(),
            claims: claims
                .into_iter()
                .map(|claim| GigClaim {
                    member_id: claim.member_id,
                    name: claim.name,
                    share_cents: claim.share_cents,
                    reimbursement_cents: claim.reimbursement_cents,
                    claim_cents: claim.claim_cents,
                })
                .collect(),
        })
    }

    pub async fn save(pool: &PgPool, draft: &GigDraft) -> Result<Uuid, FinanceGigError> {
        let name = validate_text(&draft.name)?;
        if draft.fee_cents < 0 {
            return Err(FinanceGigError::Invalid("The fee cannot be negative"));
        }
        for cost in &draft.costs {
            validate_text(&cost.description)?;
            if cost.amount_cents <= 0 {
                return Err(FinanceGigError::Invalid("Enter a cost greater than zero"));
            }
        }

        let mut transaction = pool.begin().await?;
        let gig_id = if let Some(id) = draft.id {
            lock_gig(&mut transaction, id).await?;
            sqlx::query(
                "UPDATE finance_gigs SET name = $1, played_on = $2, fee_cents = $3 WHERE id = $4",
            )
            .bind(&name)
            .bind(draft.played_on)
            .bind(draft.fee_cents)
            .bind(id)
            .execute(&mut *transaction)
            .await?;
            id
        } else {
            let id = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO finance_gigs (id, name, played_on, fee_cents) VALUES ($1, $2, $3, $4)",
            )
            .bind(id)
            .bind(&name)
            .bind(draft.played_on)
            .bind(draft.fee_cents)
            .execute(&mut *transaction)
            .await?;
            insert_current_partners(&mut transaction, id).await?;
            id
        };

        replace_member_shares(&mut transaction, gig_id, &draft.member_ids).await?;
        replace_costs(&mut transaction, gig_id, &draft.costs).await?;
        replace_repayments(&mut transaction, gig_id, draft).await?;
        transaction.commit().await?;
        Ok(gig_id)
    }

    pub async fn delete(pool: &PgPool, id: Uuid) -> Result<(), FinanceGigError> {
        let deleted = sqlx::query("DELETE FROM finance_gigs WHERE id = $1")
            .bind(id)
            .execute(pool)
            .await?;
        if deleted.rows_affected() == 0 {
            Err(FinanceGigError::NotFound)
        } else {
            Ok(())
        }
    }
}

#[cfg(feature = "ssr")]
fn validate_text(value: &str) -> Result<String, FinanceGigError> {
    validate_description(value)
        .map_err(|_| FinanceGigError::Invalid("Enter a description with 1 to 80 characters"))
}

#[cfg(feature = "ssr")]
async fn insert_current_partners(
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

#[cfg(feature = "ssr")]
async fn replace_member_shares(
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
                WHERE id = $1 AND role = 'member' AND (active = TRUE OR $1 = ANY($2))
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

#[cfg(feature = "ssr")]
async fn replace_costs(
    transaction: &mut Transaction<'_, Postgres>,
    gig_id: Uuid,
    costs: &[GigCostDraft],
) -> Result<(), FinanceGigError> {
    let keep_ids: Vec<Uuid> = costs.iter().filter_map(|cost| cost.id).collect();
    sqlx::query("DELETE FROM finance_gig_costs WHERE gig_id = $1 AND NOT (id = ANY($2))")
        .bind(gig_id)
        .bind(&keep_ids)
        .execute(&mut **transaction)
        .await?;
    for cost in costs {
        if let Some(paid_by) = cost.paid_by {
            ensure_person(transaction, paid_by).await?;
        }
        if let Some(id) = cost.id {
            let updated = sqlx::query(
                r#"
                UPDATE finance_gig_costs
                SET description = $1, amount_cents = $2, paid_by = $3
                WHERE id = $4 AND gig_id = $5
                "#,
            )
            .bind(cost.description.trim())
            .bind(cost.amount_cents)
            .bind(cost.paid_by)
            .bind(id)
            .bind(gig_id)
            .execute(&mut **transaction)
            .await?;
            if updated.rows_affected() == 0 {
                return Err(FinanceGigError::Invalid("A cost could not be updated"));
            }
        } else {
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
    }
    Ok(())
}

#[cfg(feature = "ssr")]
async fn replace_repayments(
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

    let repayment_total: i64 = draft.repayments.iter().map(|item| item.amount_cents).sum();
    let cost_total: i64 = draft.costs.iter().map(|cost| cost.amount_cents).sum();
    let member_count = draft.member_ids.len() as i64;
    let partner_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM finance_gig_participants WHERE gig_id = $1 AND is_partner = TRUE",
    )
    .bind(gig_id)
    .fetch_one(&mut **transaction)
    .await?;
    let heads = partner_count + member_count;
    let member_total = if heads == 0 {
        0
    } else {
        (draft.fee_cents / heads) * member_count
    };
    if repayment_total > draft.fee_cents - member_total - cost_total {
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

#[cfg(feature = "ssr")]
async fn ensure_person(
    transaction: &mut Transaction<'_, Postgres>,
    member_id: Uuid,
) -> Result<(), FinanceGigError> {
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM members WHERE id = $1)")
        .bind(member_id)
        .fetch_one(&mut **transaction)
        .await?;
    if exists {
        Ok(())
    } else {
        Err(FinanceGigError::Invalid("Choose who paid this cost"))
    }
}

#[cfg(feature = "ssr")]
async fn lock_gig(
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

#[cfg(feature = "ssr")]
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

#[cfg(feature = "ssr")]
async fn load_people(
    pool: &PgPool,
    gig: Option<&GigDetail>,
) -> Result<Vec<FinancePerson>, FinanceGigError> {
    let mut people = sqlx::query_as::<_, PersonRow>(
        "SELECT id, name, role, active FROM members WHERE active = TRUE ORDER BY lower(name), name",
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(person_from_row)
    .collect::<Result<Vec<_>, _>>()?;
    if let Some(gig) = gig {
        for claim in &gig.claims {
            if people.iter().all(|person| person.id != claim.member_id)
                && let Some(person) = load_person(pool, claim.member_id).await?
            {
                people.push(person);
            }
        }
    }
    Ok(people)
}

#[cfg(feature = "ssr")]
async fn load_person(pool: &PgPool, id: Uuid) -> Result<Option<FinancePerson>, FinanceGigError> {
    sqlx::query_as::<_, PersonRow>("SELECT id, name, role, active FROM members WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .map(person_from_row)
        .transpose()
}

#[cfg(feature = "ssr")]
fn person_from_row(row: PersonRow) -> Result<FinancePerson, FinanceGigError> {
    Ok(FinancePerson {
        id: row.id,
        name: row.name,
        role: row
            .role
            .parse()
            .map_err(|_| FinanceGigError::Invalid("Unknown member role"))?,
        active: row.active,
    })
}

#[cfg(feature = "ssr")]
async fn load_open_expenses(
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

#[cfg(feature = "ssr")]
async fn load_participants(
    pool: &PgPool,
    gig_id: Uuid,
) -> Result<Vec<ParticipantRow>, FinanceGigError> {
    Ok(sqlx::query_as::<_, ParticipantRow>(
        r#"
        SELECT p.member_id, m.name, p.is_partner
        FROM finance_gig_participants p
        JOIN members m ON m.id = p.member_id
        WHERE p.gig_id = $1
        "#,
    )
    .bind(gig_id)
    .fetch_all(pool)
    .await?)
}

#[cfg(feature = "ssr")]
async fn load_costs(pool: &PgPool, gig_id: Uuid) -> Result<Vec<GigCost>, FinanceGigError> {
    Ok(sqlx::query_as::<_, CostRow>(
        r#"
        SELECT c.id, c.description, c.amount_cents, c.paid_by, m.name AS paid_by_name
        FROM finance_gig_costs c
        LEFT JOIN members m ON m.id = c.paid_by
        WHERE c.gig_id = $1
        ORDER BY c.description, c.id
        "#,
    )
    .bind(gig_id)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|cost| GigCost {
        id: cost.id,
        description: cost.description,
        amount_cents: cost.amount_cents,
        paid_by: cost.paid_by,
        paid_by_name: cost.paid_by_name,
    })
    .collect())
}

#[cfg(feature = "ssr")]
async fn load_repayments(
    pool: &PgPool,
    gig_id: Uuid,
) -> Result<Vec<RepaymentDetailRow>, FinanceGigError> {
    Ok(sqlx::query_as::<_, RepaymentDetailRow>(
        r#"
        SELECT r.expense_id, e.description, m.name AS paid_by_name, r.amount_cents, e.paid_by
        FROM finance_repayments r
        JOIN finance_expenses e ON e.id = r.expense_id
        JOIN members m ON m.id = e.paid_by
        WHERE r.gig_id = $1
        ORDER BY e.description
        "#,
    )
    .bind(gig_id)
    .fetch_all(pool)
    .await?)
}

#[cfg(feature = "ssr")]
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

#[cfg(feature = "ssr")]
async fn fill_missing_names(
    pool: &PgPool,
    claims: &mut [super::finance_split::PersonClaim],
) -> Result<(), FinanceGigError> {
    for claim in claims.iter_mut().filter(|claim| claim.name.is_empty()) {
        if let Some(person) = load_person(pool, claim.member_id).await? {
            claim.name = person.name;
        }
    }
    Ok(())
}

#[cfg(feature = "ssr")]
fn entry_date(entry: &FinanceEntry) -> NaiveDate {
    match entry {
        FinanceEntry::Gig { date, .. } | FinanceEntry::Expense { date, .. } => *date,
    }
}

#[cfg(feature = "ssr")]
fn entry_name(entry: &FinanceEntry) -> &str {
    match entry {
        FinanceEntry::Gig { name, .. } => name,
        FinanceEntry::Expense { description, .. } => description,
    }
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct GigRow {
    id: Uuid,
    name: String,
    played_on: NaiveDate,
    fee_cents: i64,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct ExpenseListRow {
    id: Uuid,
    description: String,
    spent_on: NaiveDate,
    amount_cents: i64,
    open_cents: i64,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct ParticipantRow {
    member_id: Uuid,
    name: String,
    is_partner: bool,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct CostRow {
    id: Uuid,
    description: String,
    amount_cents: i64,
    paid_by: Option<Uuid>,
    paid_by_name: Option<String>,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct RepaymentDetailRow {
    expense_id: Uuid,
    description: String,
    paid_by_name: String,
    amount_cents: i64,
    paid_by: Uuid,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct PersonRow {
    id: Uuid,
    name: String,
    role: String,
    active: bool,
}

#[cfg(feature = "ssr")]
#[derive(sqlx::FromRow)]
struct OpenExpenseRow {
    id: Uuid,
    description: String,
    paid_by_name: String,
    open_cents: i64,
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::*;
    use crate::models::finance_expense::{ExpenseDraft, FinanceExpense};
    use crate::models::{Member, MemberRole};

    #[sqlx::test(migrations = "./migrations")]
    async fn gig_snapshot_ignores_later_role_changes(pool: PgPool) {
        let anna = Member::create(&pool, "Anna", MemberRole::Participant)
            .await
            .unwrap();
        let gig_id = FinanceGig::save(
            &pool,
            &GigDraft {
                id: None,
                name: "Stadtfest".into(),
                played_on: NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                fee_cents: 100_000,
                member_ids: vec![],
                costs: vec![],
                repayments: vec![],
            },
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

    async fn save_gig(
        pool: &PgPool,
        name: &str,
        fee_cents: i64,
        expense_id: Uuid,
        repayment: i64,
    ) -> Result<Uuid, FinanceGigError> {
        FinanceGig::save(
            pool,
            &GigDraft {
                id: None,
                name: name.into(),
                played_on: NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                fee_cents,
                member_ids: vec![],
                costs: vec![],
                repayments: vec![GigRepaymentDraft {
                    expense_id,
                    amount_cents: repayment,
                }],
            },
        )
        .await
    }
}
