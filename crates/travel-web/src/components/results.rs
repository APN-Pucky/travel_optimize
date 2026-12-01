use leptos::prelude::*;
use travel_core::*;

use crate::charts::{self, ScatterPoint, StackedBarItem, TimelineChart, TimelineSegment};
use crate::format;
use crate::state::AppState;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortKey {
    Generalized,
    Monetary,
    ActualDuration,
    WeightedDuration,
    Risk,
    Transfers,
}

#[component]
pub fn ResultsDashboard(state: AppState) -> impl IntoView {
    let sort_key = RwSignal::new(SortKey::Generalized);

    view! {
        <Show
            when=move || state.selected_journey.get().is_some()
            fallback=|| view! { <div class="empty-state">"Select a journey to see its results."</div> }
        >
            {move || {
                let journey_id = state.selected_journey.get().unwrap();
                view! { <JourneyResults state=state journey_id=journey_id sort_key=sort_key /> }
            }}
        </Show>
    }
}

#[component]
fn JourneyResults(
    state: AppState,
    journey_id: JourneyId,
    sort_key: RwSignal<SortKey>,
) -> impl IntoView {
    let ranked_names_and_metrics =
        move || -> Vec<(ItineraryId, String, CostBreakdown, bool, bool, bool, f64)> {
            let collection = state.collection.get();
            let Some(journey) = collection.journey(journey_id) else {
                return Vec::new();
            };
            let params = collection.effective_parameters(journey);
            rank_itineraries(&journey.itineraries, &params)
                .into_iter()
                .map(|r| {
                    (
                        r.itinerary.id,
                        r.itinerary.name.clone(),
                        r.breakdown.clone(),
                        r.is_optimal,
                        r.is_cheapest,
                        r.is_fastest,
                        r.delta_vs_optimal_eur,
                    )
                })
                .collect()
        };

    let sorted_rows = move || {
        let mut rows = ranked_names_and_metrics();
        match sort_key.get() {
            SortKey::Generalized => rows.sort_by(|a, b| {
                a.2.generalized_cost_eur
                    .partial_cmp(&b.2.generalized_cost_eur)
                    .unwrap()
            }),
            SortKey::Monetary => rows.sort_by(|a, b| {
                a.2.monetary_cost_eur
                    .partial_cmp(&b.2.monetary_cost_eur)
                    .unwrap()
            }),
            SortKey::ActualDuration => rows.sort_by(|a, b| {
                a.2.actual_duration_hours
                    .partial_cmp(&b.2.actual_duration_hours)
                    .unwrap()
            }),
            SortKey::WeightedDuration => rows.sort_by(|a, b| {
                a.2.weighted_duration_hours
                    .partial_cmp(&b.2.weighted_duration_hours)
                    .unwrap()
            }),
            SortKey::Risk => {
                rows.sort_by(|a, b| a.2.risk_cost_eur.partial_cmp(&b.2.risk_cost_eur).unwrap())
            }
            SortKey::Transfers => rows.sort_by_key(|a| a.2.transfer_count),
        }
        rows
    };

    let th = move |key: SortKey, label: &'static str| {
        view! {
            <th class:sorted=move || sort_key.get() == key on:click=move |_| sort_key.set(key)>
                {label}
            </th>
        }
    };

    view! {
        <div class="card">
            <h2>"Ranked itineraries"</h2>
            <div class="help-text">"Click a column header to sort. The optimal (lowest generalized cost) itinerary is highlighted."</div>
            <div class="table-scroll">
                <table class="data-table">
                    <thead>
                        <tr>
                            <th>"Itinerary"</th>
                            {th(SortKey::Monetary, "Monetary (€)")}
                            {th(SortKey::ActualDuration, "Duration")}
                            {th(SortKey::WeightedDuration, "Weighted")}
                            <th>"Time cost (€)"</th>
                            {th(SortKey::Risk, "Risk (€)")}
                            {th(SortKey::Generalized, "Generalized (€)")}
                            <th>"Δ vs optimal"</th>
                            {th(SortKey::Transfers, "Transfers")}
                            <th>"Badges"</th>
                        </tr>
                    </thead>
                    <tbody>
                        <For each=sorted_rows key=|row| row.0 let:row>
                            {
                                let (_, name, b, is_optimal, is_cheapest, is_fastest, delta) = row;
                                view! {
                                    <tr class:optimal=is_optimal>
                                        <td>{name}</td>
                                        <td>{format::eur(b.monetary_cost_eur)}</td>
                                        <td>{format::hours(b.actual_duration_hours)}</td>
                                        <td>{format::hours(b.weighted_duration_hours)}</td>
                                        <td>{format::eur(b.time_cost_eur)}</td>
                                        <td>{format::eur(b.risk_cost_eur)}</td>
                                        <td><strong>{format::eur(b.generalized_cost_eur)}</strong></td>
                                        <td>{format::eur_signed(delta)}</td>
                                        <td>{b.transfer_count}</td>
                                        <td>
                                            <div class="btn-row">
                                                {is_optimal.then(|| view! { <span class="badge optimal">"Optimal"</span> })}
                                                {is_cheapest.then(|| view! { <span class="badge cheapest">"Cheapest"</span> })}
                                                {is_fastest.then(|| view! { <span class="badge fastest">"Fastest"</span> })}
                                            </div>
                                        </td>
                                    </tr>
                                }
                            }
                        </For>
                    </tbody>
                </table>
            </div>
            <Show when=move || ranked_names_and_metrics().is_empty()>
                <div class="empty-state">"This journey has no itineraries yet. Add one in the Itineraries tab."</div>
            </Show>
        </div>

        <div class="card chart-wrap">
            <h3>"Cost breakdown"</h3>
            {move || {
                let items: Vec<StackedBarItem> = ranked_names_and_metrics()
                    .into_iter()
                    .map(|(_, name, b, is_optimal, ..)| StackedBarItem {
                        label: name,
                        monetary: b.monetary_cost_eur,
                        time_cost: b.time_cost_eur,
                        risk_cost: b.risk_cost_eur,
                        is_optimal,
                    })
                    .collect();
                view! { <charts::StackedBarChart items=items /> }
            }}
        </div>

        <div class="field-row">
            <div class="card chart-wrap" style="flex:1;min-width:320px;">
                <h3>"Actual duration vs monetary cost"</h3>
                {move || {
                    let rows = ranked_names_and_metrics();
                    let points: Vec<(String, f64, f64, bool)> = rows
                        .iter()
                        .map(|(_, name, b, is_optimal, ..)| (name.clone(), b.actual_duration_hours, b.monetary_cost_eur, *is_optimal))
                        .collect();
                    let pareto_input: Vec<ParetoPoint<usize>> = points
                        .iter()
                        .enumerate()
                        .map(|(i, (_, x, y, _))| ParetoPoint { item: i, x: *y, y: *x })
                        .collect();
                    let frontier_idx: Vec<usize> = pareto_front(&pareto_input).into_iter().map(|p| p.item).collect();
                    let scatter: Vec<ScatterPoint> = points
                        .into_iter()
                        .enumerate()
                        .map(|(i, (label, x, y, is_optimal))| ScatterPoint {
                            label,
                            x,
                            y,
                            is_optimal,
                            on_frontier: frontier_idx.contains(&i),
                        })
                        .collect();
                    view! { <charts::ScatterChart points=scatter x_label="Actual duration (h)" y_label="Monetary cost (€)" /> }
                }}
            </div>
            <div class="card chart-wrap" style="flex:1;min-width:320px;">
                <h3>"Weighted duration vs monetary cost (Pareto frontier)"</h3>
                {move || {
                    let rows = ranked_names_and_metrics();
                    let points: Vec<(String, f64, f64, bool)> = rows
                        .iter()
                        .map(|(_, name, b, is_optimal, ..)| (name.clone(), b.weighted_duration_hours, b.monetary_cost_eur, *is_optimal))
                        .collect();
                    let pareto_input: Vec<ParetoPoint<usize>> = points
                        .iter()
                        .enumerate()
                        .map(|(i, (_, x, y, _))| ParetoPoint { item: i, x: *y, y: *x })
                        .collect();
                    let frontier_idx: Vec<usize> = pareto_front(&pareto_input).into_iter().map(|p| p.item).collect();
                    let scatter: Vec<ScatterPoint> = points
                        .into_iter()
                        .enumerate()
                        .map(|(i, (label, x, y, is_optimal))| ScatterPoint {
                            label,
                            x,
                            y,
                            is_optimal,
                            on_frontier: frontier_idx.contains(&i),
                        })
                        .collect();
                    view! { <charts::ScatterChart points=scatter x_label="Weighted duration (h)" y_label="Monetary cost (€)" /> }
                }}
            </div>
        </div>

        <h2>"Itinerary timelines"</h2>
        {move || {
            let collection = state.collection.get();
            collection
                .journey(journey_id)
                .map(|j| j.itineraries.clone())
                .unwrap_or_default()
                .into_iter()
                .map(|itinerary| {
                    let mut cursor = 0.0;
                    let segments: Vec<TimelineSegment> = itinerary
                        .segments
                        .iter()
                        .map(|s| {
                            let seg = TimelineSegment {
                                label: s.name.clone(),
                                mode: s.mode,
                                start_hours: cursor,
                                duration_hours: s.duration_hours,
                            };
                            cursor += s.duration_hours;
                            seg
                        })
                        .collect();
                    view! {
                        <div class="card chart-wrap">
                            <h3>{itinerary.name.clone()}</h3>
                            <TimelineChart segments=segments />
                        </div>
                    }
                })
                .collect::<Vec<_>>()
        }}
    }
}
