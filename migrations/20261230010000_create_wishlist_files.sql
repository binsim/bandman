CREATE TABLE wishlist_files (
    id UUID PRIMARY KEY,
    wishlist_item_id UUID REFERENCES wishlist_items(id) ON DELETE CASCADE,
    medley_id UUID REFERENCES wishlist_medleys(id) ON DELETE CASCADE,
    uploaded_by UUID REFERENCES members(id) ON DELETE SET NULL,
    file_name TEXT NOT NULL,
    content_type TEXT NOT NULL,
    size INTEGER NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (num_nonnulls(wishlist_item_id, medley_id) = 1)
);

CREATE INDEX wishlist_files_item_id_idx ON wishlist_files (wishlist_item_id);
CREATE INDEX wishlist_files_medley_id_idx ON wishlist_files (medley_id);
