CREATE TABLE rehearsal_plan_entries (
    id UUID PRIMARY KEY,
    wishlist_item_id UUID UNIQUE REFERENCES wishlist_items(id) ON DELETE CASCADE,
    medley_id UUID UNIQUE REFERENCES wishlist_medleys(id) ON DELETE CASCADE,
    -- Special wishes exist only in the plan: title plus optional artist and link.
    title TEXT CHECK (char_length(btrim(title)) BETWEEN 1 AND 120),
    artist TEXT CHECK (char_length(artist) <= 120),
    link TEXT CHECK (char_length(link) <= 2048),
    section TEXT NOT NULL CHECK (section IN ('preparing', 'next', 'repeat')),
    position INTEGER NOT NULL CHECK (position >= 0),
    note TEXT CHECK (char_length(note) <= 500),
    CHECK (
        (wishlist_item_id IS NOT NULL AND medley_id IS NULL AND title IS NULL AND artist IS NULL AND link IS NULL)
        OR (wishlist_item_id IS NULL AND medley_id IS NOT NULL AND title IS NULL AND artist IS NULL AND link IS NULL)
        OR (wishlist_item_id IS NULL AND medley_id IS NULL AND title IS NOT NULL)
    )
);

CREATE INDEX idx_rehearsal_plan_entries_section ON rehearsal_plan_entries (section, position);
