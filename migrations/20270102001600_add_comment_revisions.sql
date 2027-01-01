CREATE TABLE wishlist_comment_revisions (
    id UUID PRIMARY KEY,
    comment_id UUID NOT NULL REFERENCES wishlist_comments(id) ON DELETE CASCADE,
    actor_id UUID REFERENCES members(id) ON DELETE SET NULL,
    actor_name TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX wishlist_comment_revisions_comment_id_idx
    ON wishlist_comment_revisions (comment_id);
