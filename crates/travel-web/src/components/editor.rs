use leptos::prelude::*;
use travel_core::*;

use crate::state::AppState;

#[component]
pub fn ItineraryEditor(state: AppState) -> impl IntoView {
    view! {
        <Show
            when=move || state.selected_journey.get().is_some()
            fallback=|| view! { <div class="empty-state">"Select or create a journey on the left to start editing."</div> }
        >
            {move || {
                let journey_id = state.selected_journey.get().unwrap();
                view! { <JourneyDetail state=state journey_id=journey_id /> }
            }}
        </Show>
    }
}

#[component]
fn JourneyDetail(state: AppState, journey_id: JourneyId) -> impl IntoView {
    let field = move |getter: fn(&Journey) -> String| -> String {
        state
            .collection
            .get()
            .journey(journey_id)
            .map(getter)
            .unwrap_or_default()
    };

    let update_journey = move |f: Box<dyn Fn(&mut Journey)>| {
        state.collection.update(|c| {
            if let Some(journey) = c.journey_mut(journey_id) {
                f(journey);
            }
        });
    };

    let itinerary_ids = move || {
        state
            .collection
            .get()
            .journey(journey_id)
            .map(|j| j.itineraries.iter().map(|it| it.id).collect::<Vec<_>>())
            .unwrap_or_default()
    };

    view! {
        <div class="card">
            <h2>"Journey details"</h2>
            <div class="field-row">
                <div class="field">
                    <label>"Name"</label>
                    <input
                        type="text"
                        prop:value=move || field(|j| j.name.clone())
                        on:change=move |ev| {
                            let v = event_target_value(&ev);
                            update_journey(Box::new(move |j| j.name = v.clone()));
                        }
                    />
                </div>
                <div class="field">
                    <label>"Origin"</label>
                    <input
                        type="text"
                        prop:value=move || field(|j| j.origin.clone())
                        on:change=move |ev| {
                            let v = event_target_value(&ev);
                            update_journey(Box::new(move |j| j.origin = v.clone()));
                        }
                    />
                </div>
                <div class="field">
                    <label>"Destination"</label>
                    <input
                        type="text"
                        prop:value=move || field(|j| j.destination.clone())
                        on:change=move |ev| {
                            let v = event_target_value(&ev);
                            update_journey(Box::new(move |j| j.destination = v.clone()));
                        }
                    />
                </div>
                <div class="field">
                    <label>"Date"</label>
                    <input
                        type="date"
                        prop:value=move || field(|j| j.date.clone().unwrap_or_default())
                        on:change=move |ev| {
                            let v = event_target_value(&ev);
                            update_journey(Box::new(move |j| {
                                j.date = if v.is_empty() { None } else { Some(v.clone()) };
                            }));
                        }
                    />
                </div>
                <div class="field">
                    <label>"Direction"</label>
                    <select
                        on:change=move |ev| {
                            let v = event_target_value(&ev);
                            let direction = match v.as_str() {
                                "outbound" => JourneyDirection::Outbound,
                                "return" => JourneyDirection::Return,
                                _ => JourneyDirection::OneWay,
                            };
                            update_journey(Box::new(move |j| j.direction = direction));
                        }
                    >
                        <option value="one-way" prop:selected=move || field(|j| format!("{:?}", j.direction)) == "OneWay">
                            "One-way"
                        </option>
                        <option value="outbound" prop:selected=move || field(|j| format!("{:?}", j.direction)) == "Outbound">
                            "Outbound"
                        </option>
                        <option value="return" prop:selected=move || field(|j| format!("{:?}", j.direction)) == "Return">
                            "Return"
                        </option>
                    </select>
                </div>
                <div class="field">
                    <label>"Occurrences / year"</label>
                    <input
                        type="number"
                        min="0"
                        step="1"
                        prop:value=move || {
                            state
                                .collection
                                .get()
                                .journey(journey_id)
                                .and_then(|j| j.frequency_per_year)
                                .map(|v| v.to_string())
                                .unwrap_or_default()
                        }
                        on:change=move |ev| {
                            let v = event_target_value(&ev);
                            let parsed = v.parse::<f64>().ok();
                            update_journey(Box::new(move |j| j.frequency_per_year = parsed));
                        }
                    />
                </div>
            </div>
        </div>

        <div class="btn-row" style="margin-bottom:0.75rem;">
            <button class="btn primary" on:click=move |_| state.add_itinerary(journey_id)>
                "+ Add itinerary"
            </button>
        </div>

        <For each=itinerary_ids key=|id| *id let:itinerary_id>
            <ItineraryCard state=state journey_id=journey_id itinerary_id=itinerary_id />
        </For>
    }
}

#[component]
fn ItineraryCard(
    state: AppState,
    journey_id: JourneyId,
    itinerary_id: ItineraryId,
) -> impl IntoView {
    let name = move || {
        state
            .collection
            .get()
            .journey(journey_id)
            .and_then(|j| j.itinerary(itinerary_id))
            .map(|it| it.name.clone())
            .unwrap_or_default()
    };

    let update_itinerary = move |f: Box<dyn Fn(&mut Itinerary)>| {
        state.collection.update(|c| {
            if let Some(journey) = c.journey_mut(journey_id) {
                if let Some(it) = journey
                    .itineraries
                    .iter_mut()
                    .find(|it| it.id == itinerary_id)
                {
                    f(it);
                }
            }
        });
    };

    let segment_ids = move || {
        state
            .collection
            .get()
            .journey(journey_id)
            .and_then(|j| j.itinerary(itinerary_id))
            .map(|it| it.segments.iter().map(|s| s.id).collect::<Vec<_>>())
            .unwrap_or_default()
    };

    let errors = move || {
        let collection = state.collection.get();
        let mut errs = Vec::new();
        if let Some(it) = collection
            .journey(journey_id)
            .and_then(|j| j.itinerary(itinerary_id))
        {
            validation::validate_itinerary("itinerary", it, &mut errs);
        }
        errs
    };

    view! {
        <div class="card">
            <div class="field-row" style="align-items:center;">
                <div class="field" style="flex:2;">
                    <label>"Itinerary name"</label>
                    <input
                        type="text"
                        prop:value=name
                        on:change=move |ev| {
                            let v = event_target_value(&ev);
                            update_itinerary(Box::new(move |it| it.name = v.clone()));
                        }
                    />
                </div>
                <div class="btn-row">
                    <button class="btn small" on:click=move |_| state.duplicate_itinerary(journey_id, itinerary_id)>
                        "Duplicate"
                    </button>
                    <button
                        class="btn small danger"
                        on:click=move |_| state.delete_itinerary(journey_id, itinerary_id)
                    >
                        "Delete itinerary"
                    </button>
                </div>
            </div>

            <Show when=move || !errors().is_empty()>
                <div class="error-text">
                    <For each=errors key=|e| e.path.clone() let:e>
                        <div>{e.path} ": " {e.message}</div>
                    </For>
                </div>
            </Show>

            <h3>"Segments"</h3>
            <div class="table-scroll">
                <table class="data-table">
                    <thead>
                        <tr>
                            <th></th>
                            <th>"Name"</th>
                            <th>"Mode"</th>
                            <th>"Origin"</th>
                            <th>"Destination"</th>
                            <th>"Duration (h)"</th>
                            <th>"Cost (€)"</th>
                            <th>"Departure"</th>
                            <th>"Arrival"</th>
                            <th>"Overnight"</th>
                            <th>"Penalty override"</th>
                            <th>"Notes"</th>
                            <th></th>
                        </tr>
                    </thead>
                    <tbody>
                        <For each=segment_ids key=|id| *id let:segment_id>
                            <SegmentRow state=state journey_id=journey_id itinerary_id=itinerary_id segment_id=segment_id />
                        </For>
                    </tbody>
                </table>
            </div>
            <div class="btn-row" style="margin-top:0.5rem;">
                <button class="btn small" on:click=move |_| state.add_segment(journey_id, itinerary_id)>
                    "+ Add segment"
                </button>
            </div>

            <AdditionalCostsEditor state=state journey_id=journey_id itinerary_id=itinerary_id />
            <RisksEditor state=state journey_id=journey_id itinerary_id=itinerary_id />
        </div>
    }
}

#[component]
fn SegmentRow(
    state: AppState,
    journey_id: JourneyId,
    itinerary_id: ItineraryId,
    segment_id: SegmentId,
) -> impl IntoView {
    let get_segment = move || -> Option<Segment> {
        state
            .collection
            .get()
            .journey(journey_id)
            .and_then(|j| j.itinerary(itinerary_id))
            .and_then(|it| it.segments.iter().find(|s| s.id == segment_id).cloned())
    };

    let update_segment = move |f: Box<dyn Fn(&mut Segment)>| {
        state.collection.update(|c| {
            if let Some(journey) = c.journey_mut(journey_id) {
                if let Some(it) = journey
                    .itineraries
                    .iter_mut()
                    .find(|it| it.id == itinerary_id)
                {
                    if let Some(segment) = it.segments.iter_mut().find(|s| s.id == segment_id) {
                        f(segment);
                    }
                }
            }
        });
    };

    let index = move || {
        state
            .collection
            .get()
            .journey(journey_id)
            .and_then(|j| j.itinerary(itinerary_id))
            .and_then(|it| it.segments.iter().position(|s| s.id == segment_id))
            .unwrap_or(0)
    };

    view! {
        <tr>
            <td>
                <div class="btn-row">
                    <button class="btn small" title="Move up" on:click=move |_| state.move_segment(journey_id, itinerary_id, index(), -1)>
                        "↑"
                    </button>
                    <button class="btn small" title="Move down" on:click=move |_| state.move_segment(journey_id, itinerary_id, index(), 1)>
                        "↓"
                    </button>
                </div>
            </td>
            <td>
                <input
                    type="text"
                    prop:value=move || get_segment().map(|s| s.name).unwrap_or_default()
                    on:change=move |ev| {
                        let v = event_target_value(&ev);
                        update_segment(Box::new(move |s| s.name = v.clone()));
                    }
                />
            </td>
            <td>
                <select on:change=move |ev| {
                    let v = event_target_value(&ev);
                    if let Some(mode) = TransportMode::parse_label(&v) {
                        update_segment(Box::new(move |s| s.mode = mode));
                    }
                }>
                    {TransportMode::ALL.iter().map(|mode| {
                        let label = mode.label();
                        let mode = *mode;
                        view! {
                            <option
                                value=label
                                prop:selected=move || get_segment().map(|s| s.mode) == Some(mode)
                            >
                                {label}
                            </option>
                        }
                    }).collect::<Vec<_>>()}
                </select>
            </td>
            <td>
                <input
                    type="text"
                    prop:value=move || get_segment().and_then(|s| s.origin).unwrap_or_default()
                    on:change=move |ev| {
                        let v = event_target_value(&ev);
                        update_segment(Box::new(move |s| s.origin = if v.is_empty() { None } else { Some(v.clone()) }));
                    }
                />
            </td>
            <td>
                <input
                    type="text"
                    prop:value=move || get_segment().and_then(|s| s.destination).unwrap_or_default()
                    on:change=move |ev| {
                        let v = event_target_value(&ev);
                        update_segment(Box::new(move |s| s.destination = if v.is_empty() { None } else { Some(v.clone()) }));
                    }
                />
            </td>
            <td>
                <input
                    type="number"
                    step="0.05"
                    min="0"
                    prop:value=move || get_segment().map(|s| s.duration_hours.to_string()).unwrap_or_default()
                    on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                            update_segment(Box::new(move |s| s.duration_hours = v));
                        }
                    }
                />
            </td>
            <td>
                <input
                    type="number"
                    step="0.5"
                    min="0"
                    prop:value=move || get_segment().map(|s| s.cost_eur.to_string()).unwrap_or_default()
                    on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                            update_segment(Box::new(move |s| s.cost_eur = v));
                        }
                    }
                />
            </td>
            <td>
                <input
                    type="datetime-local"
                    prop:value=move || get_segment().and_then(|s| s.departure).unwrap_or_default()
                    on:change=move |ev| {
                        let v = event_target_value(&ev);
                        update_segment(Box::new(move |s| s.departure = if v.is_empty() { None } else { Some(v.clone()) }));
                    }
                />
            </td>
            <td>
                <input
                    type="datetime-local"
                    prop:value=move || get_segment().and_then(|s| s.arrival).unwrap_or_default()
                    on:change=move |ev| {
                        let v = event_target_value(&ev);
                        update_segment(Box::new(move |s| s.arrival = if v.is_empty() { None } else { Some(v.clone()) }));
                    }
                />
            </td>
            <td style="text-align:center;">
                <input
                    type="checkbox"
                    prop:checked=move || get_segment().map(|s| s.overnight).unwrap_or(false)
                    on:change=move |ev| {
                        let checked = event_target_checked(&ev);
                        update_segment(Box::new(move |s| s.overnight = checked));
                    }
                />
            </td>
            <td>
                <input
                    type="number"
                    step="0.1"
                    min="0"
                    placeholder="mode default"
                    prop:value=move || get_segment().and_then(|s| s.penalty_override).map(|v| v.to_string()).unwrap_or_default()
                    on:change=move |ev| {
                        let text = event_target_value(&ev);
                        let parsed = text.trim().parse::<f64>().ok();
                        update_segment(Box::new(move |s| s.penalty_override = parsed));
                    }
                />
            </td>
            <td>
                <input
                    type="text"
                    prop:value=move || get_segment().map(|s| s.notes).unwrap_or_default()
                    on:change=move |ev| {
                        let v = event_target_value(&ev);
                        update_segment(Box::new(move |s| s.notes = v.clone()));
                    }
                />
            </td>
            <td>
                <button
                    class="btn small danger"
                    on:click=move |_| state.remove_segment(journey_id, itinerary_id, segment_id)
                >
                    "✕"
                </button>
            </td>
        </tr>
    }
}

#[component]
fn AdditionalCostsEditor(
    state: AppState,
    journey_id: JourneyId,
    itinerary_id: ItineraryId,
) -> impl IntoView {
    let costs = move || {
        state
            .collection
            .get()
            .journey(journey_id)
            .and_then(|j| j.itinerary(itinerary_id))
            .map(|it| it.additional_costs.iter().map(|c| c.id).collect::<Vec<_>>())
            .unwrap_or_default()
    };

    let add_cost = move |_| {
        state.collection.update(|c| {
            let id = AdditionalCostId(c.id_generator.next_id());
            if let Some(journey) = c.journey_mut(journey_id) {
                if let Some(it) = journey
                    .itineraries
                    .iter_mut()
                    .find(|it| it.id == itinerary_id)
                {
                    it.additional_costs.push(AdditionalCost {
                        id,
                        label: "Extra cost".into(),
                        category: AdditionalCostCategory::Other,
                        amount_eur: 0.0,
                    });
                }
            }
        });
    };

    view! {
        <h3>"Additional costs"</h3>
        <div class="help-text">"Baggage, parking, fuel, tolls, accommodation, booking fees, etc."</div>
        <div class="table-scroll">
            <table class="data-table">
                <thead>
                    <tr>
                        <th>"Label"</th>
                        <th>"Category"</th>
                        <th>"Amount (€)"</th>
                        <th></th>
                    </tr>
                </thead>
                <tbody>
                    <For each=costs key=|id| *id let:cost_id>
                        <AdditionalCostRow state=state journey_id=journey_id itinerary_id=itinerary_id cost_id=cost_id />
                    </For>
                </tbody>
            </table>
        </div>
        <div class="btn-row" style="margin-top:0.5rem;">
            <button class="btn small" on:click=add_cost>"+ Add cost"</button>
        </div>
    }
}

#[component]
fn AdditionalCostRow(
    state: AppState,
    journey_id: JourneyId,
    itinerary_id: ItineraryId,
    cost_id: AdditionalCostId,
) -> impl IntoView {
    let get_cost = move || -> Option<AdditionalCost> {
        state
            .collection
            .get()
            .journey(journey_id)
            .and_then(|j| j.itinerary(itinerary_id))
            .and_then(|it| {
                it.additional_costs
                    .iter()
                    .find(|c| c.id == cost_id)
                    .cloned()
            })
    };
    let update_cost = move |f: Box<dyn Fn(&mut AdditionalCost)>| {
        state.collection.update(|c| {
            if let Some(journey) = c.journey_mut(journey_id) {
                if let Some(it) = journey
                    .itineraries
                    .iter_mut()
                    .find(|it| it.id == itinerary_id)
                {
                    if let Some(cost) = it.additional_costs.iter_mut().find(|c| c.id == cost_id) {
                        f(cost);
                    }
                }
            }
        });
    };
    let remove_cost = move |_| {
        state.collection.update(|c| {
            if let Some(journey) = c.journey_mut(journey_id) {
                if let Some(it) = journey
                    .itineraries
                    .iter_mut()
                    .find(|it| it.id == itinerary_id)
                {
                    it.additional_costs.retain(|c| c.id != cost_id);
                }
            }
        });
    };

    view! {
        <tr>
            <td>
                <input
                    type="text"
                    prop:value=move || get_cost().map(|c| c.label).unwrap_or_default()
                    on:change=move |ev| {
                        let v = event_target_value(&ev);
                        update_cost(Box::new(move |c| c.label = v.clone()));
                    }
                />
            </td>
            <td>
                <select on:change=move |ev| {
                    let v = event_target_value(&ev);
                    let category = AdditionalCostCategory::ALL.iter().find(|c| c.label() == v).copied();
                    if let Some(category) = category {
                        update_cost(Box::new(move |c| c.category = category));
                    }
                }>
                    {AdditionalCostCategory::ALL.iter().map(|cat| {
                        let label = cat.label();
                        let cat = *cat;
                        view! {
                            <option value=label prop:selected=move || get_cost().map(|c| c.category) == Some(cat)>
                                {label}
                            </option>
                        }
                    }).collect::<Vec<_>>()}
                </select>
            </td>
            <td>
                <input
                    type="number"
                    step="0.5"
                    min="0"
                    prop:value=move || get_cost().map(|c| c.amount_eur.to_string()).unwrap_or_default()
                    on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                            update_cost(Box::new(move |c| c.amount_eur = v));
                        }
                    }
                />
            </td>
            <td>
                <button class="btn small danger" on:click=remove_cost>"✕"</button>
            </td>
        </tr>
    }
}

#[component]
fn RisksEditor(state: AppState, journey_id: JourneyId, itinerary_id: ItineraryId) -> impl IntoView {
    let risks = move || {
        state
            .collection
            .get()
            .journey(journey_id)
            .and_then(|j| j.itinerary(itinerary_id))
            .map(|it| it.risks.iter().map(|r| r.id).collect::<Vec<_>>())
            .unwrap_or_default()
    };

    let add_risk = move |_| {
        state.collection.update(|c| {
            let id = RiskId(c.id_generator.next_id());
            if let Some(journey) = c.journey_mut(journey_id) {
                if let Some(it) = journey
                    .itineraries
                    .iter_mut()
                    .find(|it| it.id == itinerary_id)
                {
                    it.risks.push(ConnectionRisk {
                        id,
                        label: "Missed connection".into(),
                        probability: 0.05,
                        recovery_cost_eur: 0.0,
                        delay_hours: 0.0,
                    });
                }
            }
        });
    };

    view! {
        <h3>"Connection risks"</h3>
        <div class="help-text">
            "Expected cost R(r) = Σ p·(recovery cost + λ·delay hours), shown in the results dashboard."
        </div>
        <div class="table-scroll">
            <table class="data-table">
                <thead>
                    <tr>
                        <th>"Label"</th>
                        <th>"Probability"</th>
                        <th>"Recovery cost (€)"</th>
                        <th>"Delay (h)"</th>
                        <th></th>
                    </tr>
                </thead>
                <tbody>
                    <For each=risks key=|id| *id let:risk_id>
                        <RiskRow state=state journey_id=journey_id itinerary_id=itinerary_id risk_id=risk_id />
                    </For>
                </tbody>
            </table>
        </div>
        <div class="btn-row" style="margin-top:0.5rem;">
            <button class="btn small" on:click=add_risk>"+ Add risk"</button>
        </div>
    }
}

#[component]
fn RiskRow(
    state: AppState,
    journey_id: JourneyId,
    itinerary_id: ItineraryId,
    risk_id: RiskId,
) -> impl IntoView {
    let get_risk = move || -> Option<ConnectionRisk> {
        state
            .collection
            .get()
            .journey(journey_id)
            .and_then(|j| j.itinerary(itinerary_id))
            .and_then(|it| it.risks.iter().find(|r| r.id == risk_id).cloned())
    };
    let update_risk = move |f: Box<dyn Fn(&mut ConnectionRisk)>| {
        state.collection.update(|c| {
            if let Some(journey) = c.journey_mut(journey_id) {
                if let Some(it) = journey
                    .itineraries
                    .iter_mut()
                    .find(|it| it.id == itinerary_id)
                {
                    if let Some(risk) = it.risks.iter_mut().find(|r| r.id == risk_id) {
                        f(risk);
                    }
                }
            }
        });
    };
    let remove_risk = move |_| {
        state.collection.update(|c| {
            if let Some(journey) = c.journey_mut(journey_id) {
                if let Some(it) = journey
                    .itineraries
                    .iter_mut()
                    .find(|it| it.id == itinerary_id)
                {
                    it.risks.retain(|r| r.id != risk_id);
                }
            }
        });
    };

    view! {
        <tr>
            <td>
                <input
                    type="text"
                    prop:value=move || get_risk().map(|r| r.label).unwrap_or_default()
                    on:change=move |ev| {
                        let v = event_target_value(&ev);
                        update_risk(Box::new(move |r| r.label = v.clone()));
                    }
                />
            </td>
            <td>
                <input
                    type="number"
                    step="0.01"
                    min="0"
                    max="1"
                    prop:value=move || get_risk().map(|r| r.probability.to_string()).unwrap_or_default()
                    on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                            update_risk(Box::new(move |r| r.probability = v));
                        }
                    }
                />
            </td>
            <td>
                <input
                    type="number"
                    step="1"
                    min="0"
                    prop:value=move || get_risk().map(|r| r.recovery_cost_eur.to_string()).unwrap_or_default()
                    on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                            update_risk(Box::new(move |r| r.recovery_cost_eur = v));
                        }
                    }
                />
            </td>
            <td>
                <input
                    type="number"
                    step="0.5"
                    min="0"
                    prop:value=move || get_risk().map(|r| r.delay_hours.to_string()).unwrap_or_default()
                    on:change=move |ev| {
                        if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                            update_risk(Box::new(move |r| r.delay_hours = v));
                        }
                    }
                />
            </td>
            <td>
                <button class="btn small danger" on:click=remove_risk>"✕"</button>
            </td>
        </tr>
    }
}
