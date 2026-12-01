//! Multiple-journey aggregation: combining several independent journeys (each with its own,
//! mutually exclusive set of alternative itineraries) into combined and annualized
//! statistics.
//!
//! A [`Journey`]'s alternatives are mutually exclusive (you pick exactly one itinerary per
//! journey); journeys themselves are independent of one another (e.g. an outbound and a
//! return leg, or unrelated trips), so their costs simply add.

use crate::cost::{CostBreakdown, itinerary_cost_breakdown, rank_itineraries};
use crate::model::{Itinerary, Journey, OptimizationParameters};

/// Aggregate statistics for one journey within a multi-journey comparison: its optimal
/// itinerary (by generalized cost) and that itinerary's breakdown.
#[derive(Debug, Clone, PartialEq)]
pub struct JourneyOptimum<'a> {
    pub journey: &'a Journey,
    pub optimal_itinerary: Option<&'a Itinerary>,
    pub breakdown: Option<CostBreakdown>,
}

/// Computes the optimal itinerary for a single journey, under its effective parameters.
pub fn journey_optimum<'a>(
    journey: &'a Journey,
    global_parameters: &OptimizationParameters,
) -> JourneyOptimum<'a> {
    let params = journey.parameter_overrides.effective(global_parameters);
    let ranked = rank_itineraries(&journey.itineraries, &params);
    match ranked.into_iter().next() {
        Some(top) => JourneyOptimum {
            journey,
            optimal_itinerary: Some(top.itinerary),
            breakdown: Some(top.breakdown),
        },
        None => JourneyOptimum {
            journey,
            optimal_itinerary: None,
            breakdown: None,
        },
    }
}

/// Combined totals across a set of journeys, each contributing its optimal itinerary.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CombinedTotals {
    pub monetary_cost_eur: f64,
    pub actual_duration_hours: f64,
    pub weighted_duration_hours: f64,
    pub generalized_cost_eur: f64,
    pub risk_cost_eur: f64,
}

impl CombinedTotals {
    fn add_breakdown(&mut self, breakdown: &CostBreakdown) {
        self.monetary_cost_eur += breakdown.monetary_cost_eur;
        self.actual_duration_hours += breakdown.actual_duration_hours;
        self.weighted_duration_hours += breakdown.weighted_duration_hours;
        self.generalized_cost_eur += breakdown.generalized_cost_eur;
        self.risk_cost_eur += breakdown.risk_cost_eur;
    }
}

/// Combined totals using each journey's *optimal* itinerary.
pub fn combined_optimal_totals(
    journeys: &[&Journey],
    global_parameters: &OptimizationParameters,
) -> CombinedTotals {
    let mut totals = CombinedTotals::default();
    for journey in journeys {
        if let Some(breakdown) = journey_optimum(journey, global_parameters).breakdown {
            totals.add_breakdown(&breakdown);
        }
    }
    totals
}

/// Combined totals using each journey's manually `selected_itinerary` (falling back to the
/// optimal one if nothing is selected, or skipping journeys with no itineraries at all).
pub fn combined_selected_totals(
    journeys: &[&Journey],
    global_parameters: &OptimizationParameters,
) -> CombinedTotals {
    let mut totals = CombinedTotals::default();
    for journey in journeys {
        let params = journey.parameter_overrides.effective(global_parameters);
        let chosen = journey
            .selected_itinerary
            .and_then(|id| journey.itinerary(id))
            .or_else(|| {
                rank_itineraries(&journey.itineraries, &params)
                    .into_iter()
                    .next()
                    .map(|r| r.itinerary)
            });
        if let Some(itinerary) = chosen {
            totals.add_breakdown(&itinerary_cost_breakdown(itinerary, &params));
        }
    }
    totals
}

/// Savings of picking each journey's optimal itinerary instead of the manually selected one.
/// Positive means the optimal choice is cheaper (in generalized cost) than what was manually
/// picked.
pub fn savings_vs_selected(
    journeys: &[&Journey],
    global_parameters: &OptimizationParameters,
) -> f64 {
    let selected = combined_selected_totals(journeys, global_parameters);
    let optimal = combined_optimal_totals(journeys, global_parameters);
    selected.generalized_cost_eur - optimal.generalized_cost_eur
}

/// Annualized totals, scaling each journey's contribution by its `frequency_per_year` (a
/// journey without a frequency is treated as a one-off and does not contribute to the
/// annualized figures).
pub fn annualized_optimal_totals(
    journeys: &[&Journey],
    global_parameters: &OptimizationParameters,
) -> CombinedTotals {
    let mut totals = CombinedTotals::default();
    for journey in journeys {
        let Some(frequency) = journey.frequency_per_year else {
            continue;
        };
        if let Some(breakdown) = journey_optimum(journey, global_parameters).breakdown {
            totals.monetary_cost_eur += breakdown.monetary_cost_eur * frequency;
            totals.actual_duration_hours += breakdown.actual_duration_hours * frequency;
            totals.weighted_duration_hours += breakdown.weighted_duration_hours * frequency;
            totals.generalized_cost_eur += breakdown.generalized_cost_eur * frequency;
            totals.risk_cost_eur += breakdown.risk_cost_eur * frequency;
        }
    }
    totals
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn journey_with(id: u64, cost: f64, hours: f64, frequency: Option<f64>) -> Journey {
        let mut journey = Journey::new(JourneyId(id), format!("Journey {id}"));
        let mut itinerary = Itinerary::new(ItineraryId(id * 10), "Only option");
        itinerary.segments.push(Segment::new(
            SegmentId(id * 100),
            "Leg",
            TransportMode::Train,
        ));
        itinerary.segments[0].cost_eur = cost;
        itinerary.segments[0].duration_hours = hours;
        journey.itineraries.push(itinerary);
        journey.frequency_per_year = frequency;
        journey
    }

    #[test]
    fn combined_totals_sum_independent_journeys() {
        let a = journey_with(1, 50.0, 2.0, None);
        let b = journey_with(2, 30.0, 1.0, None);
        let params = OptimizationParameters::default();
        let totals = combined_optimal_totals(&[&a, &b], &params);
        assert_eq!(totals.monetary_cost_eur, 80.0);
        assert!((totals.actual_duration_hours - 3.0).abs() < 1e-9);
    }

    #[test]
    fn annualized_totals_scale_by_frequency_and_skip_one_offs() {
        let commute = journey_with(1, 10.0, 1.0, Some(200.0));
        let one_off = journey_with(2, 500.0, 5.0, None);
        let params = OptimizationParameters::default();
        let totals = annualized_optimal_totals(&[&commute, &one_off], &params);
        assert_eq!(totals.monetary_cost_eur, 2000.0);
    }

    #[test]
    fn savings_vs_selected_is_zero_when_selection_matches_optimal() {
        let mut journey = journey_with(1, 10.0, 1.0, None);
        let optimal_id = journey.itineraries[0].id;
        journey.selected_itinerary = Some(optimal_id);
        let params = OptimizationParameters::default();
        assert_eq!(savings_vs_selected(&[&journey], &params), 0.0);
    }

    #[test]
    fn savings_vs_selected_is_positive_when_a_worse_alternative_is_picked() {
        let mut journey = journey_with(1, 10.0, 1.0, None);
        let mut worse = Itinerary::new(ItineraryId(999), "Worse");
        worse
            .segments
            .push(Segment::new(SegmentId(9999), "Leg", TransportMode::Plane));
        worse.segments[0].cost_eur = 500.0;
        worse.segments[0].duration_hours = 5.0;
        let worse_id = worse.id;
        journey.itineraries.push(worse);
        journey.selected_itinerary = Some(worse_id);

        let params = OptimizationParameters::default();
        let savings = savings_vs_selected(&[&journey], &params);
        assert!(savings > 0.0);
    }

    #[test]
    fn empty_journey_list_yields_zero_totals() {
        let params = OptimizationParameters::default();
        let totals = combined_optimal_totals(&[], &params);
        assert_eq!(totals, CombinedTotals::default());
    }

    #[test]
    fn journey_with_no_itineraries_has_no_optimum() {
        let journey = Journey::new(JourneyId(1), "Empty");
        let params = OptimizationParameters::default();
        let optimum = journey_optimum(&journey, &params);
        assert!(optimum.optimal_itinerary.is_none());
    }
}
