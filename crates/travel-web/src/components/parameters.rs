use leptos::prelude::*;
use travel_core::*;

use crate::state::AppState;

fn slider_row(
    label: &'static str,
    min: f64,
    max: f64,
    step: f64,
    value: impl Fn() -> f64 + Copy + Send + Sync + 'static,
    on_input: impl Fn(f64) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <div class="slider-row">
            <label>{label}</label>
            <input
                type="range"
                min=min
                max=max
                step=step
                prop:value=move || value().to_string()
                on:input=move |ev| {
                    if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                        on_input(v);
                    }
                }
            />
            <div class="value-box">
                <input
                    type="number"
                    min=min
                    max=max
                    step=step
                    prop:value=move || value().to_string()
                    on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                            on_input(v);
                        }
                    }
                />
            </div>
        </div>
    }
}

#[component]
pub fn ParametersPanel(state: AppState) -> impl IntoView {
    let get_global = move || state.collection.get().global_parameters;
    let set_penalty = move |mode: TransportMode, v: f64| {
        state
            .collection
            .update(|c| c.global_parameters.penalties.set(mode, v));
    };

    view! {
        <div class="card">
            <h2>"Global optimization parameters"</h2>
            <div class="help-text">
                "These defaults apply to every journey unless overridden below. "
                "A penalty of 0 means that time is not considered lost at all; 1 is the standard value of time."
            </div>

            {slider_row(
                "Value of time (€/h)",
                0.0,
                200.0,
                1.0,
                move || get_global().value_of_time,
                move |v| state.collection.update(|c| c.global_parameters.value_of_time = v),
            )}
            {slider_row(
                "Overnight multiplier",
                0.0,
                5.0,
                0.1,
                move || get_global().overnight_multiplier,
                move |v| state.collection.update(|c| c.global_parameters.overnight_multiplier = v),
            )}

            <div class="field" style="margin-top:0.5rem;">
                <label style="text-transform:none;font-size:0.85rem;">
                    <input
                        type="checkbox"
                        prop:checked=move || get_global().include_risk
                        on:change=move |ev| {
                            let checked = event_target_checked(&ev);
                            state.collection.update(|c| c.global_parameters.include_risk = checked);
                        }
                    />
                    " Include connection-risk cost R(r) in the generalized cost"
                </label>
            </div>

            <h3 style="margin-top:1rem;">"Per-mode time penalty factors (w_i)"</h3>
            {TransportMode::ALL
                .iter()
                .map(|mode| {
                    let mode = *mode;
                    slider_row(
                        mode.label(),
                        0.0,
                        3.0,
                        0.05,
                        move || get_global().penalties.get(mode),
                        move |v| set_penalty(mode, v),
                    )
                })
                .collect::<Vec<_>>()}

            <div class="btn-row" style="margin-top:1rem;">
                <button class="btn" on:click=move |_| state.reset_global_parameters()>
                    "Reset to defaults"
                </button>
            </div>
        </div>

        <Show when=move || state.selected_journey.get().is_some()>
            {move || {
                let journey_id = state.selected_journey.get().unwrap();
                view! { <JourneyOverridePanel state=state journey_id=journey_id /> }
            }}
        </Show>
    }
}

#[component]
fn JourneyOverridePanel(state: AppState, journey_id: JourneyId) -> impl IntoView {
    let journey_name = move || {
        state
            .collection
            .get()
            .journey(journey_id)
            .map(|j| j.name.clone())
            .unwrap_or_default()
    };

    let has_override = move || {
        state
            .collection
            .get()
            .journey(journey_id)
            .map(|j| !j.parameter_overrides.is_empty())
            .unwrap_or(false)
    };

    let value_of_time_override = move || {
        state
            .collection
            .get()
            .journey(journey_id)
            .and_then(|j| j.parameter_overrides.value_of_time)
    };

    let overnight_override = move || {
        state
            .collection
            .get()
            .journey(journey_id)
            .and_then(|j| j.parameter_overrides.overnight_multiplier)
    };

    let global_value_of_time = move || state.collection.get().global_parameters.value_of_time;
    let global_overnight = move || {
        state
            .collection
            .get()
            .global_parameters
            .overnight_multiplier
    };

    view! {
        <div class="card">
            <h2>"Overrides for \"" {journey_name} "\""</h2>
            <div class="help-text">"Leave a box unchecked to inherit the global default."</div>

            <div class="field-row">
                <div class="field">
                    <label style="text-transform:none;font-size:0.85rem;">
                        <input
                            type="checkbox"
                            prop:checked=move || value_of_time_override().is_some()
                            on:change=move |ev| {
                                let checked = event_target_checked(&ev);
                                state.collection.update(|c| {
                                    if let Some(j) = c.journey_mut(journey_id) {
                                        j.parameter_overrides.value_of_time = checked.then(global_value_of_time);
                                    }
                                });
                            }
                        />
                        " Override value of time"
                    </label>
                    <Show when=move || value_of_time_override().is_some()>
                        <input
                            type="number"
                            min="0"
                            max="200"
                            step="1"
                            prop:value=move || value_of_time_override().unwrap_or_default().to_string()
                            on:change=move |ev| {
                                if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                                    state.collection.update(|c| {
                                        if let Some(j) = c.journey_mut(journey_id) {
                                            j.parameter_overrides.value_of_time = Some(v);
                                        }
                                    });
                                }
                            }
                        />
                    </Show>
                </div>
                <div class="field">
                    <label style="text-transform:none;font-size:0.85rem;">
                        <input
                            type="checkbox"
                            prop:checked=move || overnight_override().is_some()
                            on:change=move |ev| {
                                let checked = event_target_checked(&ev);
                                state.collection.update(|c| {
                                    if let Some(j) = c.journey_mut(journey_id) {
                                        j.parameter_overrides.overnight_multiplier = checked.then(global_overnight);
                                    }
                                });
                            }
                        />
                        " Override overnight multiplier"
                    </label>
                    <Show when=move || overnight_override().is_some()>
                        <input
                            type="number"
                            min="0"
                            max="5"
                            step="0.1"
                            prop:value=move || overnight_override().unwrap_or_default().to_string()
                            on:change=move |ev| {
                                if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                                    state.collection.update(|c| {
                                        if let Some(j) = c.journey_mut(journey_id) {
                                            j.parameter_overrides.overnight_multiplier = Some(v);
                                        }
                                    });
                                }
                            }
                        />
                    </Show>
                </div>
            </div>

            <Show when=has_override>
                <button
                    class="btn small"
                    on:click=move |_| {
                        state.collection.update(|c| {
                            if let Some(j) = c.journey_mut(journey_id) {
                                j.parameter_overrides = ParameterOverrides::default();
                            }
                        });
                    }
                >
                    "Clear all overrides for this journey"
                </button>
            </Show>
        </div>
    }
}
