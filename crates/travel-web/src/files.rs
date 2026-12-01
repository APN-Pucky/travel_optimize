//! Browser file I/O: triggering a download of generated text content, and reading a
//! user-picked file back in as text. Isolated here so the rest of the app only deals in
//! plain `String`s.

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

pub fn trigger_download(filename: &str, mime: &str, content: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };

    let array = js_sys::Array::new();
    array.push(&JsValue::from_str(content));

    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type(mime);
    let Ok(blob) = web_sys::Blob::new_with_str_sequence_and_options(&array, &opts) else {
        return;
    };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return;
    };

    if let Ok(anchor) = document.create_element("a") {
        if let Ok(anchor) = anchor.dyn_into::<web_sys::HtmlAnchorElement>() {
            anchor.set_href(&url);
            anchor.set_download(filename);
            anchor.click();
        }
    }

    let _ = web_sys::Url::revoke_object_url(&url);
}

/// Reads the first file from a `<input type="file">` change event as text, invoking
/// `on_loaded` with its contents once the browser has finished reading it.
pub fn read_input_file_as_text(
    input: &web_sys::HtmlInputElement,
    on_loaded: impl Fn(String) + 'static,
) {
    let Some(files) = input.files() else { return };
    let Some(file) = files.get(0) else { return };

    let reader = match web_sys::FileReader::new() {
        Ok(r) => r,
        Err(_) => return,
    };

    let reader_clone = reader.clone();
    let onload = Closure::<dyn FnMut()>::new(move || {
        if let Ok(result) = reader_clone.result() {
            if let Some(text) = result.as_string() {
                on_loaded(text);
            }
        }
    });
    reader.set_onload(Some(onload.as_ref().unchecked_ref()));
    onload.forget();

    let _ = reader.read_as_text(&file);
}
