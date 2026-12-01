use leptos::prelude::*;
use travel_core::*;

use crate::charts::{self, StackedBarItem};
use crate::format;
use crate::state::AppState;

#[component]
pub fn ComparePanel(state: AppState) -> impl IntoView {
    let selected_ids = move || state.compare_set.get();

    let rows = move || -> Vec<(JourneyId, String, Option<String>, CostBreakdown)> {
        let collection = state.collection.get();
        selected_ids()
            .into_iter()
            .filter_map(|id| {
                let journey = collection.journey(id)?;
                let optimum = journey_optimum(journey, &collection.global_parameters);
                let breakdown = optimum.breakdown?;
                Some((
                    id,
                    journey.name.clone(),
                    optimum.optimal_itinerary.map(|it| it.name.clone()),
                    breakdown,
                ))
            })
            .collect()
    };

    let optimal_totals = move || {
        let collection = state.collection.get();
        let journeys: Vec<&Journey> = collection
            .journeys
            .iter()
            .filter(|j| selected_ids().contains(&j.id))
            .collect();
        combined_optimal_totals(&journeys, &collection.global_parameters)
    };

    let selected_totals = move || {
        let collection = state.collection.get();
        let journeys: Vec<&Journey> = collection
            .journeys
            .iter()
            .filter(|j| selected_ids().contains(&j.id))
            .collect();
        combined_selected_totals(&journeys, &collection.global_parameters)
    };

    let savings = move || {
        let collection = state.collection.get();
        let journeys: Vec<&Journey> = collection
            .journeys
            .iter()
            .filter(|j| selected_ids().contains(&j.id))
            .collect();
        savings_vs_selected(&journeys, &collection.global_parameters)
    };

    let annualized = move || {
        let collection = state.collection.get();
        let journeys: Vec<&Journey> = collection
            .journeys
            .iter()
            .filter(|j| selected_ids().contains(&j.id))
            .collect();
        annualized_optimal_totals(&journeys, &collection.global_parameters)
    };

    view! {
        <div class="card">
            <h2>"Multi-journey comparison"</h2>
            <div class="help-text">
                "Check journeys in the sidebar to include them here. Each journey's alternatives are mutually exclusive "
                "(you pick one per journey); the journeys themselves are independent, so their costs add up."
            </div>

            <Show
                when=move || !selected_ids().is_empty()
                fallback=|| view! { <div class="empty-state">"No journeys selected for comparison yet."</div> }
            >
                <div class="table-scroll">
                    <table class="data-table">
                        <thead>
                            <tr>
                                <th>"Journey"</th>
                                <th>"Optimal itinerary"</th>
                                <th>"Monetary (€)"</th>
                                <th>"Duration"</th>
                                <th>"Weighted"</th>
                                <th>"Generalized (€)"</th>
                            </tr>
                        </thead>
                        <tbody>
                            <For each=rows key=|r| r.0 let:row>
                                <tr>
                                    <td>{row.1}</td>
                                    <td>{row.2.unwrap_or_else(|| "—".into())}</td>
                                    <td>{format::eur(row.3.monetary_cost_eur)}</td>
                                    <td>{format::hours(row.3.actual_duration_hours)}</td>
                                    <td>{format::hours(row.3.weighted_duration_hours)}</td>
                                    <td><strong>{format::eur(row.3.generalized_cost_eur)}</strong></td>
                                </tr>
                            </For>
                        </tbody>
                    </table>
                </div>
            </Show>
        </div>

        <Show when=move || !selected_ids().is_empty()>
            <div class="card">
                <h2>"Combined totals"</h2>
                <div class="metrics-grid">
                    <div class="metric-tile">
                        <div class="label">"Combined monetary cost"</div>
                        <div class="value">{move || format::eur(optimal_totals().monetary_cost_eur)}</div>
                    </div>
                    <div class="metric-tile">
                        <div class="label">"Combined actual duration"</div>
                        <div class="value">{move || format::hours(optimal_totals().actual_duration_hours)}</div>
                    </div>
                    <div class="metric-tile">
                        <div class="label">"Combined weighted duration"</div>
                        <div class="value">{move || format::hours(optimal_totals().weighted_duration_hours)}</div>
                    </div>
                    <div class="metric-tile">
                        <div class="label">"Combined generalized cost"</div>
                        <div class="value">{move || format::eur(optimal_totals().generalized_cost_eur)}</div>
                    </div>
                    <div class="metric-tile">
                        <div class="label">"Manually selected generalized cost"</div>
                        <div class="value">{move || format::eur(selected_totals().generalized_cost_eur)}</div>
                    </div>
                    <div class="metric-tile">
                        <div class="label">"Savings vs. manually selected"</div>
                        <div class="value">{move || format::eur_signed(savings())}</div>
                    </div>
                </div>
                <div class="help-text">
                    "\"Manually selected\" uses each journey's chosen itinerary (set via the journey detail view), falling back to the optimal one if none was chosen."
                </div>

                <h3 style="margin-top:1rem;">"Annualized (journeys with a frequency set)"</h3>
                <div class="metrics-grid">
                    <div class="metric-tile">
                        <div class="label">"Annual monetary cost"</div>
                        <div class="value">{move || format::eur(annualized().monetary_cost_eur)}</div>
                    </div>
                    <div class="metric-tile">
                        <div class="label">"Annual actual hours"</div>
                        <div class="value">{move || format::number(annualized().actual_duration_hours, 0)}</div>
                    </div>
                    <div class="metric-tile">
                        <div class="label">"Annual generalized cost"</div>
                        <div class="value">{move || format::eur(annualized().generalized_cost_eur)}</div>
                    </div>
                </div>
            </div>

            <div class="card chart-wrap">
                <h3>"Cost breakdown across selected journeys"</h3>
                {move || {
                    let items: Vec<StackedBarItem> = rows()
                        .into_iter()
                        .map(|(_, name, _, b)| StackedBarItem {
                            label: name,
                            monetary: b.monetary_cost_eur,
                            time_cost: b.time_cost_eur,
                            risk_cost: b.risk_cost_eur,
                            is_optimal: false,
                        })
                        .collect();
                    view! { <charts::StackedBarChart items=items /> }
                }}
            </div>
        </Show>
    }
}
