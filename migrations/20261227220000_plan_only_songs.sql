ALTER TABLE wishlist_items
    ADD COLUMN plan_only BOOLEAN NOT NULL DEFAULT FALSE;

CREATE TEMP TABLE converted_specials AS
SELECT
    entry.id AS entry_id,
    gen_random_uuid() AS song_id,
    entry.title,
    entry.artist,
    entry.link
FROM rehearsal_plan_entries AS entry
WHERE entry.title IS NOT NULL;

INSERT INTO wishlist_items (
    id, title, artist, link, category, proposed_by, proposed_by_name, plan_only
)
SELECT
    converted.song_id,
    converted.title,
    converted.artist,
    converted.link,
    'song',
    admin.id,
    admin.name,
    TRUE
FROM converted_specials AS converted
CROSS JOIN members AS admin
WHERE admin.name = 'Admin';

UPDATE rehearsal_plan_entries AS entry
SET wishlist_item_id = converted.song_id,
    title = NULL,
    artist = NULL,
    link = NULL
FROM converted_specials AS converted
WHERE entry.id = converted.entry_id;

ALTER TABLE rehearsal_plan_entries
    DROP CONSTRAINT rehearsal_plan_entries_check,
    DROP CONSTRAINT rehearsal_plan_entries_title_check,
    DROP CONSTRAINT rehearsal_plan_entries_artist_check,
    DROP CONSTRAINT rehearsal_plan_entries_link_check,
    DROP COLUMN title,
    DROP COLUMN artist,
    DROP COLUMN link;

ALTER TABLE rehearsal_plan_entries
    ADD CONSTRAINT rehearsal_plan_entries_song_or_medley CHECK (
        (wishlist_item_id IS NOT NULL AND medley_id IS NULL)
        OR (wishlist_item_id IS NULL AND medley_id IS NOT NULL)
    );
