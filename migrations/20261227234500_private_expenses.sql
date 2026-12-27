-- Personal expenses, visible only to the member who created them.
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

CREATE INDEX finance_private_expenses_member_spent
    ON finance_private_expenses (member_id, spent_on DESC, description);
