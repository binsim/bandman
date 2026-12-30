mod chrome;
mod status;
#[cfg(feature = "ssr")]
mod comment_markdown;
mod discussion;
mod discussion_api;
mod discussion_thread;
mod feedback;
mod files;
mod heading;
mod medley;
mod medley_editor;
mod page;
mod song;
mod song_information;

pub use page::DetailPage;
