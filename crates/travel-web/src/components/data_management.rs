use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::files;
use crate::state::AppState;

#[component]
pub fn DataManagementPanel(state: AppState) -> impl IntoView {
    let json_file_input: NodeRef<leptos::html::Input> = NodeRef::new();
    let csv_file_input: NodeRef<leptos::html::Input> = NodeRef::new();
    let confirm_reset = RwSignal::new(false);

    let export_json = move |_| {
        files::trigger_download(
            "travel-optimizer-export.json",
            "application/json",
            &state.export_json(),
        );
    };
    let export_csv = move |_| {
        files::trigger_download(
            "travel-optimizer-itineraries.csv",
            "text/csv",
            &state.export_csv(),
        );
    };

    let on_json_change = move |ev: leptos::ev::Event| {
        if let Some(target) = ev.target() {
            if let Ok(input) = target.dyn_into::<web_sys::HtmlInputElement>() {
                files::read_input_file_as_text(&input, move |text| state.import_json(&text));
                input.set_value("");
            }
        }
    };
    let on_csv_change = move |ev: leptos::ev::Event| {
        if let Some(target) = ev.target() {
            if let Ok(input) = target.dyn_into::<web_sys::HtmlInputElement>() {
                files::read_input_file_as_text(&input, move |text| state.import_csv(&text));
                input.set_value("");
            }
        }
    };

    view! {
        <div class="card">
            <h2>"JSON (full state)"</h2>
            <div class="help-text">
                "JSON export/import is lossless: it includes every journey, itinerary, segment, additional cost, "
                "connection risk and parameter override, with a versioned schema."
            </div>
            <div class="btn-row">
                <button class="btn primary" on:click=export_json>"Export JSON"</button>
                <button class="btn" on:click=move |_| { if let Some(i) = json_file_input.get() { i.click(); } }>
                    "Import JSON"
                </button>
                <input
                    type="file"
                    accept="application/json,.json"
                    node_ref=json_file_input
                    style="display:none;"
                    on:change=on_json_change
                />
            </div>
        </div>

        <div class="card">
            <h2>"CSV (itinerary data)"</h2>
            <div class="help-text">
                "CSV export is one row per segment, for easy editing in a spreadsheet. Importing a CSV always adds "
                "new journeys (additional costs, risks and IDs are not part of this format - use JSON for a full round trip)."
            </div>
            <div class="btn-row">
                <button class="btn primary" on:click=export_csv>"Export CSV"</button>
                <button class="btn" on:click=move |_| { if let Some(i) = csv_file_input.get() { i.click(); } }>
                    "Import CSV"
                </button>
                <input
                    type="file"
                    accept="text/csv,.csv"
                    node_ref=csv_file_input
                    style="display:none;"
                    on:change=on_csv_change
                />
            </div>
        </div>

        <div class="card">
            <h2>"Example data"</h2>
            <div class="help-text">
                "Loads a small set of illustrative journeys and itineraries. Costs and durations are approximations for demonstration, not live ticket prices."
            </div>
            <div class="btn-row">
                <button class="btn" on:click=move |_| state.load_example_data()>"Load example data"</button>
            </div>
        </div>

        <div class="card">
            <h2>"Reset"</h2>
            <div class="help-text">"Permanently clears every journey, itinerary and segment from this browser."</div>
            <Show
                when=move || !confirm_reset.get()
                fallback=move || {
                    view! {
                        <div class="btn-row">
                            <span class="error-text">"Are you sure? This cannot be undone."</span>
                            <button
                                class="btn danger"
                                on:click=move |_| {
                                    state.reset_all_data();
                                    confirm_reset.set(false);
                                }
                            >
                                "Yes, clear everything"
                            </button>
                            <button class="btn" on:click=move |_| confirm_reset.set(false)>"Cancel"</button>
                        </div>
                    }
                }
            >
                <button class="btn danger" on:click=move |_| confirm_reset.set(true)>
                    "Reset all data"
                </button>
            </Show>
        </div>
    }
}
