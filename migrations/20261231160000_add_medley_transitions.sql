CREATE TABLE wishlist_medley_transitions (
    medley_id UUID NOT NULL REFERENCES wishlist_medleys(id) ON DELETE CASCADE,
    from_item_id UUID NOT NULL REFERENCES wishlist_items(id) ON DELETE CASCADE,
    to_item_id UUID NOT NULL REFERENCES wishlist_items(id) ON DELETE CASCADE,
    body TEXT NOT NULL,
    PRIMARY KEY (medley_id, from_item_id, to_item_id),
    CHECK (from_item_id <> to_item_id)
);
