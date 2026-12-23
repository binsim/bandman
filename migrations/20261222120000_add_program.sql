CREATE TABLE program_rounds (
    id UUID PRIMARY KEY,
    song_category_id UUID REFERENCES wishlist_categories(id) ON DELETE SET NULL,
    name TEXT CHECK (char_length(btrim(name)) BETWEEN 1 AND 60),
    position INTEGER NOT NULL CHECK (position >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_program_rounds_category ON program_rounds (song_category_id, position);

ALTER TABLE wishlist_items
    ADD COLUMN program_position INTEGER CHECK (program_position >= 0),
    ADD COLUMN round_id UUID REFERENCES program_rounds(id) ON DELETE SET NULL;

ALTER TABLE wishlist_medleys
    ADD COLUMN program_position INTEGER CHECK (program_position >= 0),
    ADD COLUMN round_id UUID REFERENCES program_rounds(id) ON DELETE SET NULL;
