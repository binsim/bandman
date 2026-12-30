ALTER TABLE wishlist_items
    ADD COLUMN status TEXT NOT NULL DEFAULT 'open'
        CHECK (status IN ('open', 'in_progress', 'rejected'));

ALTER TABLE wishlist_medleys
    ADD COLUMN status TEXT NOT NULL DEFAULT 'open'
        CHECK (status IN ('open', 'in_progress', 'rejected'));
