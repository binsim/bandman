CREATE TABLE wishlist_description_revisions (
    id UUID PRIMARY KEY,
    wishlist_item_id UUID REFERENCES wishlist_items(id) ON DELETE CASCADE,
    medley_id UUID REFERENCES wishlist_medleys(id) ON DELETE CASCADE,
    actor_id UUID REFERENCES members(id) ON DELETE SET NULL,
    actor_name TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (num_nonnulls(wishlist_item_id, medley_id) = 1)
);

CREATE INDEX wishlist_description_revisions_item_id_idx
    ON wishlist_description_revisions (wishlist_item_id);
CREATE INDEX wishlist_description_revisions_medley_id_idx
    ON wishlist_description_revisions (medley_id);

DELETE FROM wishlist_events WHERE kind = 'description';
