ALTER TABLE wishlist_items
    ADD COLUMN status TEXT NOT NULL DEFAULT 'open'
        CHECK (status IN ('open', 'in_progress', 'ready', 'rejected')),
    ADD COLUMN description TEXT NOT NULL DEFAULT '';

ALTER TABLE wishlist_medleys
    ADD COLUMN status TEXT NOT NULL DEFAULT 'open'
        CHECK (status IN ('open', 'in_progress', 'ready', 'rejected')),
    ADD COLUMN description TEXT NOT NULL DEFAULT '';

CREATE TABLE wishlist_comments (
    id UUID PRIMARY KEY,
    wishlist_item_id UUID REFERENCES wishlist_items(id) ON DELETE CASCADE,
    medley_id UUID REFERENCES wishlist_medleys(id) ON DELETE CASCADE,
    parent_id UUID REFERENCES wishlist_comments(id) ON DELETE CASCADE,
    author_id UUID REFERENCES members(id) ON DELETE SET NULL,
    author_name TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    edited_at TIMESTAMPTZ,
    deleted_at TIMESTAMPTZ,
    thread BOOLEAN NOT NULL DEFAULT FALSE,
    resolved BOOLEAN NOT NULL DEFAULT FALSE,
    CHECK (num_nonnulls(wishlist_item_id, medley_id) = 1)
);

CREATE TABLE wishlist_attachments (
    id UUID PRIMARY KEY,
    comment_id UUID NOT NULL REFERENCES wishlist_comments(id) ON DELETE CASCADE,
    file_name TEXT NOT NULL,
    content_type TEXT NOT NULL,
    size INTEGER NOT NULL
);

CREATE TABLE wishlist_events (
    id UUID PRIMARY KEY,
    wishlist_item_id UUID REFERENCES wishlist_items(id) ON DELETE CASCADE,
    medley_id UUID REFERENCES wishlist_medleys(id) ON DELETE CASCADE,
    actor_id UUID REFERENCES members(id) ON DELETE SET NULL,
    actor_name TEXT NOT NULL,
    kind TEXT NOT NULL,
    detail TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (num_nonnulls(wishlist_item_id, medley_id) = 1)
);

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

CREATE TABLE wishlist_medley_transitions (
    medley_id UUID NOT NULL REFERENCES wishlist_medleys(id) ON DELETE CASCADE,
    from_item_id UUID NOT NULL REFERENCES wishlist_items(id) ON DELETE CASCADE,
    to_item_id UUID REFERENCES wishlist_items(id) ON DELETE CASCADE,
    body TEXT NOT NULL,
    CHECK (to_item_id IS NULL OR from_item_id <> to_item_id)
);

CREATE INDEX wishlist_comments_item_id_idx ON wishlist_comments (wishlist_item_id);
CREATE INDEX wishlist_comments_medley_id_idx ON wishlist_comments (medley_id);
CREATE INDEX wishlist_comments_parent_id_idx ON wishlist_comments (parent_id);
CREATE INDEX wishlist_attachments_comment_id_idx ON wishlist_attachments (comment_id);
CREATE INDEX wishlist_events_item_id_idx ON wishlist_events (wishlist_item_id);
CREATE INDEX wishlist_events_medley_id_idx ON wishlist_events (medley_id);
CREATE INDEX wishlist_files_item_id_idx ON wishlist_files (wishlist_item_id);
CREATE INDEX wishlist_files_medley_id_idx ON wishlist_files (medley_id);
CREATE INDEX wishlist_description_revisions_item_id_idx
    ON wishlist_description_revisions (wishlist_item_id);
CREATE INDEX wishlist_description_revisions_medley_id_idx
    ON wishlist_description_revisions (medley_id);

CREATE UNIQUE INDEX wishlist_medley_transitions_pair_key
    ON wishlist_medley_transitions (medley_id, from_item_id, to_item_id)
    WHERE to_item_id IS NOT NULL;

CREATE UNIQUE INDEX wishlist_medley_transitions_end_key
    ON wishlist_medley_transitions (medley_id, from_item_id)
    WHERE to_item_id IS NULL;

DELETE FROM wishlist_events WHERE kind = 'description';

UPDATE wishlist_items
SET musical_key = CASE
    WHEN musical_key LIKE '% major' THEN left(musical_key, length(musical_key) - 6)
    WHEN musical_key LIKE '% minor' THEN left(musical_key, length(musical_key) - 6) || 'm'
    ELSE musical_key
END
WHERE musical_key LIKE '% major' OR musical_key LIKE '% minor';

UPDATE wishlist_events
SET detail = (
    SELECT string_agg(
        CASE
            WHEN line LIKE '% major' THEN left(line, length(line) - 6)
            WHEN line LIKE '% minor' THEN left(line, length(line) - 6) || 'm'
            ELSE line
        END,
        E'\n'
        ORDER BY ord
    )
    FROM unnest(string_to_array(detail, E'\n')) WITH ORDINALITY AS parts(line, ord)
)
WHERE kind = 'song_info'
  AND detail LIKE 'key%'
  AND (detail LIKE '% major%' OR detail LIKE '% minor%');
