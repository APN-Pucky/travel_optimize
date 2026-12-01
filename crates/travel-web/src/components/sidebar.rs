use leptos::prelude::*;
use travel_core::JourneyId;

use crate::state::AppState;

#[component]
pub fn JourneySidebar(state: AppState) -> impl IntoView {
    let journey_ids = move || -> Vec<JourneyId> {
        state
            .collection
            .get()
            .journeys
            .iter()
            .map(|j| j.id)
            .collect()
    };

    view! {
        <div class="btn-row">
            <button class="btn primary" on:click=move |_| state.add_journey()>
                "+ New journey"
            </button>
        </div>
        <div class="help-text">
            "Select a journey to edit it. Check the box to include it in multi-journey comparison."
        </div>
        <div class="journey-list">
            <For each=journey_ids key=|id| *id let:journey_id>
                <JourneyRow state=state journey_id=journey_id />
            </For>
        </div>
        <Show when=move || state.collection.get().journeys.is_empty()>
            <div class="empty-state">"No journeys yet. Create one to get started."</div>
        </Show>
    }
}

#[component]
fn JourneyRow(state: AppState, journey_id: JourneyId) -> impl IntoView {
    let name = move || {
        state
            .collection
            .get()
            .journey(journey_id)
            .map(|j| j.name.clone())
            .unwrap_or_default()
    };
    let is_active = move || state.selected_journey.get() == Some(journey_id);
    let is_checked = move || state.compare_set.get().contains(&journey_id);

    view! {
        <div
            class="journey-item"
            class:active=is_active
            on:click=move |_| state.selected_journey.set(Some(journey_id))
        >
            <input
                type="checkbox"
                prop:checked=is_checked
                on:change=move |_| state.toggle_compare(journey_id)
                title="Include in comparison"
            />
            <input
                type="text"
                class="name"
                style="border:none;background:transparent;padding:0;font:inherit;width:100%;"
                prop:value=name
                on:focus=move |_| state.selected_journey.set(Some(journey_id))
                on:change=move |ev| {
                    state.rename_journey(journey_id, event_target_value(&ev));
                }
            />
            <div class="btn-row">
                <button
                    class="btn small"
                    title="Duplicate"
                    on:click=move |_| state.duplicate_journey(journey_id)
                >
                    "⧉"
                </button>
                <button
                    class="btn small danger"
                    title="Delete"
                    on:click=move |_| {
                        if web_sys::window()
                            .and_then(|w| w.confirm_with_message("Delete this journey and all its itineraries?").ok())
                            .unwrap_or(false)
                        {
                            state.delete_journey(journey_id);
                        }
                    }
                >
                    "✕"
                </button>
            </div>
        </div>
    }
}
