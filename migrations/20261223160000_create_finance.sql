-- GbR gigs, shared expenses, payouts, receipts, and private expenses.
CREATE TABLE finance_gigs (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL CHECK (char_length(btrim(name)) BETWEEN 1 AND 80),
    played_on DATE NOT NULL,
    fee_cents BIGINT CHECK (fee_cents >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE finance_gig_participants (
    gig_id UUID NOT NULL REFERENCES finance_gigs (id) ON DELETE CASCADE,
    member_id UUID NOT NULL REFERENCES members (id) ON DELETE RESTRICT,
    is_partner BOOLEAN NOT NULL,
    PRIMARY KEY (gig_id, member_id)
);

CREATE TABLE finance_gig_costs (
    id UUID PRIMARY KEY,
    gig_id UUID NOT NULL REFERENCES finance_gigs (id) ON DELETE CASCADE,
    description TEXT NOT NULL CHECK (char_length(btrim(description)) BETWEEN 1 AND 80),
    amount_cents BIGINT NOT NULL CHECK (amount_cents > 0),
    paid_by UUID NOT NULL REFERENCES members (id) ON DELETE RESTRICT
);

CREATE TABLE finance_expenses (
    id UUID PRIMARY KEY,
    description TEXT NOT NULL CHECK (char_length(btrim(description)) BETWEEN 1 AND 80),
    amount_cents BIGINT NOT NULL CHECK (amount_cents > 0),
    spent_on DATE NOT NULL,
    paid_by UUID NOT NULL REFERENCES members (id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    receipt_name TEXT CHECK (
        receipt_name IS NULL
        OR char_length(btrim(receipt_name)) BETWEEN 1 AND 80
    )
);

CREATE TABLE finance_repayments (
    gig_id UUID NOT NULL REFERENCES finance_gigs (id) ON DELETE CASCADE,
    expense_id UUID NOT NULL REFERENCES finance_expenses (id) ON DELETE RESTRICT,
    amount_cents BIGINT NOT NULL CHECK (amount_cents > 0),
    PRIMARY KEY (gig_id, expense_id)
);

CREATE TABLE finance_gig_payouts (
    gig_id UUID NOT NULL REFERENCES finance_gigs (id) ON DELETE CASCADE,
    member_id UUID NOT NULL REFERENCES members (id) ON DELETE RESTRICT,
    amount_cents BIGINT NOT NULL CHECK (amount_cents >= 0),
    PRIMARY KEY (gig_id, member_id)
);

CREATE TABLE finance_private_expenses (
    id UUID PRIMARY KEY,
    member_id UUID NOT NULL REFERENCES members (id) ON DELETE RESTRICT,
    description TEXT NOT NULL CHECK (char_length(btrim(description)) BETWEEN 1 AND 80),
    amount_cents BIGINT NOT NULL CHECK (amount_cents > 0),
    spent_on DATE NOT NULL,
    receipt_name TEXT CHECK (
        receipt_name IS NULL
        OR char_length(btrim(receipt_name)) BETWEEN 1 AND 80
    ),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX finance_gigs_played_on ON finance_gigs (played_on DESC, name);
CREATE INDEX finance_expenses_spent_on ON finance_expenses (spent_on DESC, description);
CREATE INDEX finance_gig_participants_member ON finance_gig_participants (member_id);
CREATE INDEX finance_gig_costs_paid_by ON finance_gig_costs (paid_by);
CREATE INDEX finance_expenses_paid_by ON finance_expenses (paid_by);
CREATE INDEX finance_private_expenses_member_spent
    ON finance_private_expenses (member_id, spent_on DESC, description);
