ALTER TABLE wishlist_medley_transitions
    DROP CONSTRAINT wishlist_medley_transitions_pkey,
    DROP CONSTRAINT wishlist_medley_transitions_check,
    ALTER COLUMN to_item_id DROP NOT NULL;

ALTER TABLE wishlist_medley_transitions
    ADD CONSTRAINT wishlist_medley_transitions_pair_check
    CHECK (to_item_id IS NULL OR from_item_id <> to_item_id);

CREATE UNIQUE INDEX wishlist_medley_transitions_pair_key
    ON wishlist_medley_transitions (medley_id, from_item_id, to_item_id)
    WHERE to_item_id IS NOT NULL;

CREATE UNIQUE INDEX wishlist_medley_transitions_end_key
    ON wishlist_medley_transitions (medley_id, from_item_id)
    WHERE to_item_id IS NULL;
