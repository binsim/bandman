#[cfg(feature = "hydrate")]
type FormBody = web_sys::FormData;
#[cfg(not(feature = "hydrate"))]
#[allow(dead_code)]
type FormBody = ();

#[cfg(feature = "hydrate")]
pub fn append_target(
    form: &web_sys::FormData,
    item_id: Option<uuid::Uuid>,
    medley_id: Option<uuid::Uuid>,
) -> Result<(), String> {
    if let Some(item_id) = item_id {
        form.append_with_str("item_id", &item_id.to_string())
            .map_err(|_| "Request failed".to_string())?;
    }
    if let Some(medley_id) = medley_id {
        form.append_with_str("medley_id", &medley_id.to_string())
            .map_err(|_| "Request failed".to_string())?;
    }
    Ok(())
}

/// Sends a same-origin request, optionally with multipart form data.
#[cfg_attr(not(feature = "hydrate"), allow(dead_code))]
pub async fn send_form_request(
    method: &str,
    url: &str,
    body: Option<FormBody>,
) -> Result<String, String> {
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;
        use wasm_bindgen_futures::JsFuture;

        let opts = web_sys::RequestInit::new();
        opts.set_method(method);
        opts.set_credentials(web_sys::RequestCredentials::SameOrigin);
        if let Some(body) = body.as_ref() {
            opts.set_body(body);
        }
        let request = web_sys::Request::new_with_str_and_init(url, &opts)
            .map_err(|_| "Request failed".to_string())?;
        let window = web_sys::window().ok_or_else(|| "Request failed".to_string())?;
        let response = JsFuture::from(window.fetch_with_request(&request))
            .await
            .map_err(|_| "Request failed".to_string())?
            .dyn_into::<web_sys::Response>()
            .map_err(|_| "Request failed".to_string())?;
        let text = JsFuture::from(response.text().map_err(|_| "Request failed".to_string())?)
            .await
            .ok()
            .and_then(|value| value.as_string())
            .unwrap_or_default();
        if response.ok() {
            Ok(text)
        } else if text.is_empty() {
            Err("Request failed".into())
        } else {
            Err(text)
        }
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (method, url, body);
        Ok(String::new())
    }
}
