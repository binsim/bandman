ALTER TABLE wishlist_items
    ADD COLUMN plan_only BOOLEAN NOT NULL DEFAULT FALSE;

ALTER TABLE wishlist_items
    ADD CONSTRAINT wishlist_items_plan_only_not_in_program
    CHECK (NOT plan_only OR program_position IS NULL);

CREATE TABLE rehearsal_plan_entries (
    id UUID PRIMARY KEY,
    wishlist_item_id UUID UNIQUE REFERENCES wishlist_items(id) ON DELETE CASCADE,
    medley_id UUID UNIQUE REFERENCES wishlist_medleys(id) ON DELETE CASCADE,
    section TEXT NOT NULL CHECK (section IN ('preparing', 'next', 'repeat')),
    position INTEGER NOT NULL CHECK (position >= 0),
    note TEXT CHECK (char_length(note) <= 500),
    CHECK (
        (wishlist_item_id IS NOT NULL AND medley_id IS NULL)
        OR (wishlist_item_id IS NULL AND medley_id IS NOT NULL)
    ),
    CONSTRAINT rehearsal_plan_section_position_unique
        UNIQUE (section, position)
        DEFERRABLE INITIALLY DEFERRED
);

ALTER TABLE program_rounds
    ADD CONSTRAINT program_rounds_category_position_unique
    UNIQUE NULLS NOT DISTINCT (song_category_id, position)
    DEFERRABLE INITIALLY DEFERRED;
