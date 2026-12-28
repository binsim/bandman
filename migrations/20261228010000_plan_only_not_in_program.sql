ALTER TABLE wishlist_items
    ADD CONSTRAINT wishlist_items_plan_only_not_in_program
    CHECK (NOT plan_only OR program_position IS NULL);
