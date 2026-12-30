pub(crate) mod add_dialog;
pub(crate) mod api;
pub(crate) mod cards;
pub(crate) mod grouping;
mod listing;
mod medley;
mod metadata;
mod page;
#[cfg(feature = "ssr")]
mod reccobeats;
pub(crate) mod song_fields;
pub(crate) mod song_lookup;
pub(crate) mod song_suggest;

pub use page::WishlistPage;
