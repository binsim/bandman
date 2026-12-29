//! Browser handling for a missing or expired session.

use super::{UNAUTHENTICATED, is_public_path, login_href_with_search};
use std::sync::atomic::{AtomicBool, Ordering};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use wasm_bindgen_futures::{JsFuture, spawn_local};

static INSTALLED: AtomicBool = AtomicBool::new(false);

pub fn install_unauthenticated_redirect() {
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

    let wrapper = Closure::wrap(Box::new(
        move |input: wasm_bindgen::JsValue, init: wasm_bindgen::JsValue| {
            let promise = original
                .call2(&wasm_bindgen::JsValue::NULL, &input, &init)
                .unwrap_or_else(|_| {
                    js_sys::Promise::reject(&wasm_bindgen::JsValue::UNDEFINED).into()
                });
            let promise = js_sys::Promise::from(promise);
            let request_url = request_url(&input);
            wasm_bindgen_futures::future_to_promise(async move {
                let response = JsFuture::from(promise).await?;
                let response: web_sys::Response = response.dyn_into()?;
                if let Ok(clone) = response.clone() {
                    let request_url = request_url;
                    spawn_local(async move {
                        redirect_if_unauthenticated(&request_url, &clone).await;
                    });
                }
                Ok(response.into())
            })
        },
    )
        as Box<dyn FnMut(wasm_bindgen::JsValue, wasm_bindgen::JsValue) -> js_sys::Promise>);

    let _ = js_sys::Reflect::set(&window, &"fetch".into(), wrapper.as_ref());
    wrapper.forget();
}

pub fn redirect_to_login() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let location = window.location();
    let pathname = location.pathname().unwrap_or_else(|_| "/".to_string());
    if is_public_path(&pathname) {
        return;
    }
    let search = location.search().unwrap_or_default();
    let href = login_href_with_search(&pathname, &search);
    let _ = location.set_href(&href);
}

fn request_url(input: &wasm_bindgen::JsValue) -> String {
    if let Some(url) = input.as_string() {
        return url;
    }
    input
        .dyn_ref::<web_sys::Request>()
        .map(|request| request.url())
        .unwrap_or_default()
}

async fn redirect_if_unauthenticated(url: &str, response: &web_sys::Response) {
    if !url.contains("/api/") || url.contains("/api/login") {
        return;
    }
    let Ok(clone) = response.clone() else {
        return;
    };
    let Ok(text_promise) = clone.text() else {
        return;
    };
    let Ok(text) = JsFuture::from(text_promise).await else {
        return;
    };
    if text
        .as_string()
        .is_some_and(|body| body.contains(UNAUTHENTICATED))
    {
        redirect_to_login();
    }
}
