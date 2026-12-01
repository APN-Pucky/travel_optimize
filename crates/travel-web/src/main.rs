// Many state-mutation helpers chain `find journey -> find itinerary -> find segment`
// as nested `if let Some(...) = ...` blocks; collapsing them into a single `&&`
// let-chain (as clippy suggests under edition 2024) reads worse for this depth, so
// this lint is disabled crate-wide rather than one-off `#[allow]`s everywhere.
#![allow(clippy::collapsible_if)]

mod charts;
mod components;
mod files;
mod format;
mod state;
mod storage;

use leptos::prelude::*;
use state::AppState;

#[component]
fn App() -> impl IntoView {
    let state = AppState::new();
    provide_context(state);

    view! {
        <components::Shell />
    }
}

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(App);
}
