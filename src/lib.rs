#![recursion_limit = "512"]

pub mod app;
pub mod auth;
pub mod components;
pub mod models;
pub mod pages;

#[cfg(feature = "ssr")]
pub mod db;
#[cfg(feature = "ssr")]
pub mod discussion_files;
#[cfg(feature = "ssr")]
pub mod finance_receipt;
#[cfg(feature = "ssr")]
pub mod state;

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    use crate::app::*;
    console_error_panic_hook::set_once();
    crate::auth::install_unauthenticated_redirect();
    leptos::mount::hydrate_body(App);
    if let Some(body) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.body())
    {
        let _ = body.set_attribute("data-hydrated", "true");
    }
}
