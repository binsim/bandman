ALTER TABLE rehearsal_plan_entries
    ADD CONSTRAINT rehearsal_plan_section_position_unique
    UNIQUE (section, position)
    DEFERRABLE INITIALLY DEFERRED;

ALTER TABLE program_rounds
    ADD CONSTRAINT program_rounds_category_position_unique
    UNIQUE NULLS NOT DISTINCT (song_category_id, position)
    DEFERRABLE INITIALLY DEFERRED;
