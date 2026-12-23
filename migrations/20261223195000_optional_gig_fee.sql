-- Planned gigs can be stored with name and date before the fee is known.
ALTER TABLE finance_gigs
    ALTER COLUMN fee_cents DROP NOT NULL;
