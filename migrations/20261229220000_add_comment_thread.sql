ALTER TABLE wishlist_comments
    ADD COLUMN thread BOOLEAN NOT NULL DEFAULT FALSE;

UPDATE wishlist_comments
SET thread = TRUE
WHERE id IN (
    SELECT DISTINCT parent_id
    FROM wishlist_comments
    WHERE parent_id IS NOT NULL
);
