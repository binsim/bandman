ALTER TABLE wishlist_items
    DROP CONSTRAINT wishlist_items_status_check,
    ADD CONSTRAINT wishlist_items_status_check
        CHECK (status IN ('open', 'in_progress', 'ready', 'rejected'));

ALTER TABLE wishlist_medleys
    DROP CONSTRAINT wishlist_medleys_status_check,
    ADD CONSTRAINT wishlist_medleys_status_check
        CHECK (status IN ('open', 'in_progress', 'ready', 'rejected'));
