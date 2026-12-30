ALTER TABLE wishlist_items
    ADD COLUMN description TEXT NOT NULL DEFAULT '';

ALTER TABLE wishlist_medleys
    ADD COLUMN description TEXT NOT NULL DEFAULT '';
