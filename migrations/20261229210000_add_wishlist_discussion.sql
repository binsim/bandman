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

CREATE INDEX wishlist_comments_item_id_idx ON wishlist_comments (wishlist_item_id);
CREATE INDEX wishlist_comments_medley_id_idx ON wishlist_comments (medley_id);
CREATE INDEX wishlist_comments_parent_id_idx ON wishlist_comments (parent_id);
CREATE INDEX wishlist_attachments_comment_id_idx ON wishlist_attachments (comment_id);
CREATE INDEX wishlist_events_item_id_idx ON wishlist_events (wishlist_item_id);
CREATE INDEX wishlist_events_medley_id_idx ON wishlist_events (medley_id);
CREATE INDEX wishlist_files_item_id_idx ON wishlist_files (wishlist_item_id);
CREATE INDEX wishlist_files_medley_id_idx ON wishlist_files (medley_id);
