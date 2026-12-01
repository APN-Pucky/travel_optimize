//! Thin wrapper around `window.localStorage`, isolating the only browser-storage API calls
//! in the app.

pub const STATE_KEY: &str = "travel-optimizer:state:v1";
pub const THEME_KEY: &str = "travel-optimizer:theme:v1";

fn local_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

pub fn load(key: &str) -> Option<String> {
    local_storage()?.get_item(key).ok()?
}

pub fn save(key: &str, value: &str) {
    if let Some(storage) = local_storage() {
        let _ = storage.set_item(key, value);
    }
}

pub fn remove(key: &str) {
    if let Some(storage) = local_storage() {
        let _ = storage.remove_item(key);
    }
}
