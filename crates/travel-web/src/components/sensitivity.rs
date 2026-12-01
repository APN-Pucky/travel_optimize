use leptos::prelude::*;
use travel_core::*;

use crate::charts::{self, PALETTE, SensitivityLine};
use crate::format;
use crate::state::AppState;

#[component]
pub fn SensitivityPanel(state: AppState) -> impl IntoView {
    view! {
        <Show
            when=move || state.selected_journey.get().is_some()
            fallback=|| view! { <div class="empty-state">"Select a journey to analyze its sensitivity to the value of time."</div> }
        >
            {move || {
                let journey_id = state.selected_journey.get().unwrap();
                view! { <JourneySensitivity state=state journey_id=journey_id /> }
            }}
        </Show>
    }
}

fn format_break_even(a_name: &str, b_name: &str, be: BreakEven) -> String {
    match be {
        BreakEven::AlwaysEqual => {
            format!("{a_name} and {b_name} always cost the same, for any value of time.")
        }
        BreakEven::ADominatesAlways => {
            format!("{a_name} is cheaper than {b_name} for every value of time ≥ 0.")
        }
        BreakEven::BDominatesAlways => {
            format!("{b_name} is cheaper than {a_name} for every value of time ≥ 0.")
        }
        BreakEven::Crosses {
            lambda_crit,
            a_cheaper_below,
        } => {
            if a_cheaper_below {
                format!(
                    "{a_name} is cheaper below λ≈{lambda_crit:.1} €/h; {b_name} is cheaper above it."
                )
            } else {
                format!(
                    "{b_name} is cheaper below λ≈{lambda_crit:.1} €/h; {a_name} is cheaper above it."
                )
            }
        }
    }
}

#[component]
fn JourneySensitivity(state: AppState, journey_id: JourneyId) -> impl IntoView {
    let lines_data = move || -> Vec<(ItineraryId, String, LinearCost)> {
        let collection = state.collection.get();
        let Some(journey) = collection.journey(journey_id) else {
            return Vec::new();
        };
        let params = collection.effective_parameters(journey);
        journey
            .itineraries
            .iter()
            .map(|it| (it.id, it.name.clone(), itinerary_linear_cost(it, &params)))
            .collect()
    };

    let current_lambda = move || {
        let collection = state.collection.get();
        collection
            .journey(journey_id)
            .map(|j| collection.effective_parameters(j).value_of_time)
            .unwrap_or(30.0)
    };

    let lambda_domain_max = move || (current_lambda() * 2.5).max(100.0);

    let envelope = move || -> Vec<EnvelopeSegment<ItineraryId>> {
        let data = lines_data();
        let items: Vec<(ItineraryId, LinearCost)> =
            data.iter().map(|(id, _, lc)| (*id, *lc)).collect();
        lower_envelope(&items, 0.0, lambda_domain_max())
    };

    let break_even_rows = move || -> Vec<(String, String, String)> {
        let data = lines_data();
        let mut rows = Vec::new();
        for i in 0..data.len() {
            for j in (i + 1)..data.len() {
                let (_, name_a, lc_a) = &data[i];
                let (_, name_b, lc_b) = &data[j];
                let be = break_even(*lc_a, *lc_b);
                rows.push((
                    name_a.clone(),
                    name_b.clone(),
                    format_break_even(name_a, name_b, be),
                ));
            }
        }
        rows
    };

    view! {
        <div class="card">
            <h2>"Break-even analysis"</h2>
            <div class="help-text">
                "For each pair of itineraries, the value of time λ at which one becomes cheaper than the other. "
                "λ_crit = (C_A − C_B) / (T_B,weighted − T_A,weighted), generalized to include connection-risk terms."
            </div>
            <div class="table-scroll">
                <table class="data-table">
                    <thead>
                        <tr><th>"Pair"</th><th>"Result"</th></tr>
                    </thead>
                    <tbody>
                        <For each=break_even_rows key=|r| format!("{}-{}", r.0, r.1) let:row>
                            <tr>
                                <td>{row.0} " vs " {row.1}</td>
                                <td>{row.2}</td>
                            </tr>
                        </For>
                    </tbody>
                </table>
            </div>
            <Show when=move || lines_data().len() < 2>
                <div class="empty-state">"Add at least two itineraries to compare break-even points."</div>
            </Show>
        </div>

        <div class="card">
            <h2>"Optimal ranges by value of time"</h2>
            <div class="help-text">
                "The lower envelope of generalized-cost lines: which itinerary is optimal for each range of λ. "
                "Not every Pareto-optimal itinerary appears here - only those that minimize cost for some λ ≥ 0."
            </div>
            <div class="table-scroll">
                <table class="data-table">
                    <thead>
                        <tr><th>"Itinerary"</th><th>"Optimal for λ in (€/h)"</th></tr>
                    </thead>
                    <tbody>
                        <For each=envelope key=|seg| format!("{}-{}", seg.item, seg.lambda_start) let:seg>
                            <tr>
                                <td>
                                    {move || {
                                        lines_data()
                                            .iter()
                                            .find(|(id, ..)| *id == seg.item)
                                            .map(|(_, name, _)| name.clone())
                                            .unwrap_or_default()
                                    }}
                                </td>
                                <td>{format!("{:.1} – {:.1}", seg.lambda_start, seg.lambda_end)}</td>
                            </tr>
                        </For>
                    </tbody>
                </table>
            </div>
        </div>

        <div class="card chart-wrap">
            <h3>"Generalized cost vs value of time"</h3>
            {move || {
                let data = lines_data();
                let env = envelope();
                let chart_lines: Vec<SensitivityLine> = data
                    .iter()
                    .enumerate()
                    .map(|(i, (id, name, lc))| {
                        let ranges: Vec<(f64, f64)> = env
                            .iter()
                            .filter(|seg| seg.item == *id)
                            .map(|seg| (seg.lambda_start, seg.lambda_end))
                            .collect();
                        SensitivityLine {
                            label: name.clone(),
                            intercept: lc.intercept,
                            slope: lc.slope,
                            color: PALETTE[i % PALETTE.len()].to_string(),
                            envelope_ranges: ranges,
                        }
                    })
                    .collect();
                view! {
                    <charts::SensitivityChart lines=chart_lines lambda_max=lambda_domain_max() current_lambda=current_lambda() />
                }
            }}
            <div class="help-text">
                "Thick segments mark where each itinerary is optimal; the dashed line marks the current value of time ("
                {move || format::eur(current_lambda())} "/h)."
            </div>
        </div>
    }
}
