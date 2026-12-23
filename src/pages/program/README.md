# Program page

**Status:** Step 1 implemented (route `/`)

## Purpose

Show the songs and medleys the band plays. Songs are moved here from the wishlist and
then arranged into rounds per category. A round is a few songs played one after another,
followed by a short dance break.

## Behaviour

- On the wishlist song and medley detail pages, **Move to program** takes the entry out of
  the wishlist. Songs in a medley move together with their medley. The wishlist feedback of
  the moved songs is deleted.
- The program page shows categories as columns, the same way as the wishlist. Each
  category shows its rounds (numbered, with an optional name such as "Round 1 – Waltz")
  and a **No round** area when it holds songs. Songs can be dragged back into **No round**.
- A new round is created by dropping a song or medley on **Drop here to create a new
  round**, which appears while an entry is dragged. Rounds can be renamed (click the
  title) and reordered by dragging the round header. Dropping a round on **No round**
  dissolves it: its entries move there and the round is deleted. On small or touch
  screens the arrow buttons still move a round, and a delete button dissolves it.
  When the last entry leaves a round, that round is deleted.
- Songs and medleys use the same cards as the wishlist and are dragged within a round
  or into another round of the same category. Dropping an entry on **Drop here to
  create a new round** creates a round that contains that entry. Empty **No round**
  areas appear again while an entry or a round is dragged. On small or touch
  screens a song in **No round** has a plus button: it creates a new round with
  that song, or asks for a destination when rounds already exist. A song in a
  round keeps up and down for the order inside that round, plus a move button
  that can place it in another round, a new round, or **No round**.
- Entries are read-only here for now.

## Data

Program entries stay in `wishlist_items` and `wishlist_medleys` so categories, labels,
tempo, key and medley parts are shared with the wishlist and later with the plan page.

- `wishlist_items.program_position`, `wishlist_medleys.program_position` — set once the
  entry is in the program; the position is counted within its round.
- `round_id` on both tables — the round, or `NULL` for "No round". Medley parts follow
  their medley.
- `program_rounds` — `song_category_id`, optional `name`, `position`.

`WishlistItem::list` only returns wishes; `program::list` only returns program entries.
Actions that only make sense on the wishlist (feedback, medley changes, category moves)
reject program entries. Editing song details and deleting a song stay possible.

## Later

- PDF upload per member and song
- Live sync of the current song
- Editing songs directly in the program
