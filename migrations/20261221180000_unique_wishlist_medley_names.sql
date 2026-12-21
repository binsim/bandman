CREATE UNIQUE INDEX idx_wishlist_medleys_name_unique
ON wishlist_medleys (lower(btrim(name)));
