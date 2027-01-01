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
