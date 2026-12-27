ALTER TABLE finance_expenses
    ADD COLUMN receipt_name TEXT
    CHECK (
        receipt_name IS NULL
        OR char_length(btrim(receipt_name)) BETWEEN 1 AND 80
    );
