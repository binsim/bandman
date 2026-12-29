pub(crate) mod add_dialog;
pub(crate) mod api;
pub(crate) mod cards;
pub(crate) mod grouping;
mod listing;
pub(crate) mod medley;
mod metadata;
mod modify_song;
mod page;
#[cfg(feature = "ssr")]
mod reccobeats;
pub(crate) mod song_lookup;
pub(crate) mod song_suggest;

pub use page::WishlistPage;
