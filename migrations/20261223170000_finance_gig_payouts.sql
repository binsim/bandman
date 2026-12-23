-- Actual amounts paid out to each person for one gig.
CREATE TABLE finance_gig_payouts (
    gig_id UUID NOT NULL REFERENCES finance_gigs (id) ON DELETE CASCADE,
    member_id UUID NOT NULL REFERENCES members (id) ON DELETE RESTRICT,
    amount_cents BIGINT NOT NULL CHECK (amount_cents >= 0),
    PRIMARY KEY (gig_id, member_id)
);
