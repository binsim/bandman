//! Browser handling for a missing or expired session.

use super::{UNAUTHENTICATED_STATUS, is_public_path, login_href_with_search};
use std::sync::atomic::{AtomicBool, Ordering};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use wasm_bindgen_futures::JsFuture;

static INSTALLED: AtomicBool = AtomicBool::new(false);

pub(crate) fn install_unauthenticated_redirect() {
    if INSTALLED.swap(true, Ordering::Relaxed) {
        return;
    }
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(original) = js_sys::Reflect::get(&window, &"fetch".into()) else {
        return;
    };
    let Ok(original) = original.dyn_into::<js_sys::Function>() else {
        return;
    };

    let fetch_this = window.clone();
    let wrapper = Closure::wrap(Box::new(
        move |input: wasm_bindgen::JsValue, init: wasm_bindgen::JsValue| {
            let promise = original
                .call2(&fetch_this, &input, &init)
                .unwrap_or_else(|_| {
                    js_sys::Promise::reject(&wasm_bindgen::JsValue::UNDEFINED).into()
                });
            let promise = js_sys::Promise::from(promise);
            wasm_bindgen_futures::future_to_promise(async move {
                let response = JsFuture::from(promise).await?;
                let response: web_sys::Response = response.dyn_into()?;
                if response.status() == UNAUTHENTICATED_STATUS && redirect_to_login() {
                    // Keep the failed call from painting while the browser opens login.
                    std::future::pending::<Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>>()
                        .await
                } else {
                    Ok(response.into())
                }
            })
        },
    )
        as Box<dyn FnMut(wasm_bindgen::JsValue, wasm_bindgen::JsValue) -> js_sys::Promise>);

    let _ = js_sys::Reflect::set(&window, &"fetch".into(), wrapper.as_ref());
    wrapper.forget();
}

pub(crate) fn redirect_to_login() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let location = window.location();
    let pathname = location.pathname().unwrap_or_else(|_| "/".to_string());
    if is_public_path(&pathname) {
        return false;
    }
    let search = location.search().unwrap_or_default();
    let href = login_href_with_search(&pathname, &search);
    location.set_href(&href).is_ok()
}
