//! `travel-core`: a pure, deterministic optimization engine for comparing multimodal travel
//! itineraries by monetary cost, travel time, and connection risk.
//!
//! This crate has no dependency on Leptos, the browser, or WASM-specific APIs: it compiles
//! and runs identically natively or under `wasm32-unknown-unknown`, and contains no `unsafe`
//! code. It is meant to be reusable from the `travel-web` frontend, a future CLI, or other
//! bindings.
//!
//! # Mathematical model
//!
//! For an itinerary `r` made of segments `i`, the generalized travel cost is
//!
//! ```text
//! J(r) = sum_i C_i + lambda * sum_i w_i * T_i + R(r)
//! ```
//!
//! - `C_i`: monetary cost of segment `i`, EUR.
//! - `T_i`: duration of segment `i`, hours.
//! - `w_i`: subjective time penalty factor for the segment's transport mode (or an override).
//! - `lambda`: monetary value of time, EUR/hour.
//! - `R(r) = sum_j p_j * (C_recovery_j + lambda * T_delay_j)`: expected monetary cost of
//!   connection risks.
//!
//! See [`cost`] for the implementation, [`pareto`] for non-dominance analysis, and
//! [`sensitivity`] for break-even and lower-envelope analysis across values of `lambda`.

pub mod aggregate;
pub mod cost;
pub mod csv;
pub mod datetime;
pub mod model;
pub mod pareto;
pub mod sensitivity;
pub mod validation;

pub use aggregate::{
    CombinedTotals, JourneyOptimum, annualized_optimal_totals, combined_optimal_totals,
    combined_selected_totals, journey_optimum, savings_vs_selected,
};
pub use cost::{
    CostBreakdown, LinearCost, RankedItinerary, itinerary_actual_duration_hours,
    itinerary_cost_breakdown, itinerary_linear_cost, itinerary_monetary_cost, itinerary_risk_cost,
    itinerary_transfer_count, itinerary_weighted_duration_hours, rank_itineraries,
};
pub use csv::{CSV_HEADER, CsvImportError, csv_to_journeys, journeys_to_csv, parse_csv};
pub use model::*;
pub use pareto::{ParetoPoint, dominates, pareto_front};
pub use sensitivity::{BreakEven, EnvelopeSegment, break_even, lower_envelope};
pub use validation::{
    ValidationError, validate_collection, validate_itinerary, validate_journey, validate_segment,
};

/// Builds a small set of realistic, clearly-labeled example journeys and itineraries, useful
/// as first-run sample data. Costs and durations are illustrative approximations, not live
/// ticket prices.
pub fn example_collection() -> TravelCollection {
    let mut collection = TravelCollection::default();

    // Journey 1: Milan -> Paris, three ways to get there.
    {
        let mut journey = Journey::new(
            JourneyId(collection.id_generator.next_id()),
            "Milan -> Paris (illustrative)",
        );
        journey.origin = "Milan".into();
        journey.destination = "Paris".into();
        journey.direction = JourneyDirection::Outbound;
        journey.frequency_per_year = Some(2.0);

        let mut flight = Itinerary::new(
            ItineraryId(collection.id_generator.next_id()),
            "Direct flight",
        );
        let mut s = Segment::new(
            SegmentId(collection.id_generator.next_id()),
            "Taxi to MXP",
            TransportMode::CarPassenger,
        );
        s.duration_hours = 0.75;
        s.cost_eur = 35.0;
        flight.segments.push(s);
        let mut s = Segment::new(
            SegmentId(collection.id_generator.next_id()),
            "Security + boarding",
            TransportMode::AirportSecurity,
        );
        s.duration_hours = 1.5;
        flight.segments.push(s);
        let mut s = Segment::new(
            SegmentId(collection.id_generator.next_id()),
            "MXP -> CDG",
            TransportMode::Plane,
        );
        s.origin = Some("Milan Malpensa".into());
        s.destination = Some("Paris CDG".into());
        s.duration_hours = 1.9;
        s.cost_eur = 140.0;
        flight.segments.push(s);
        let mut s = Segment::new(
            SegmentId(collection.id_generator.next_id()),
            "RER into Paris",
            TransportMode::Train,
        );
        s.duration_hours = 0.6;
        s.cost_eur = 12.0;
        flight.segments.push(s);
        flight.additional_costs.push(AdditionalCost {
            id: AdditionalCostId(collection.id_generator.next_id()),
            label: "Checked bag".into(),
            category: AdditionalCostCategory::Baggage,
            amount_eur: 30.0,
        });
        flight.risks.push(ConnectionRisk {
            id: RiskId(collection.id_generator.next_id()),
            label: "Missed connection due to security queue".into(),
            probability: 0.05,
            recovery_cost_eur: 150.0,
            delay_hours: 6.0,
        });

        let mut train = Itinerary::new(
            ItineraryId(collection.id_generator.next_id()),
            "High-speed train",
        );
        let mut s = Segment::new(
            SegmentId(collection.id_generator.next_id()),
            "Milano Centrale -> Paris Gare de Lyon",
            TransportMode::Train,
        );
        s.duration_hours = 7.0;
        s.cost_eur = 89.0;
        train.segments.push(s);

        let mut drive = Itinerary::new(
            ItineraryId(collection.id_generator.next_id()),
            "Drive (own car)",
        );
        let mut s = Segment::new(
            SegmentId(collection.id_generator.next_id()),
            "Milan -> Paris by car",
            TransportMode::CarDriver,
        );
        s.duration_hours = 7.5;
        s.cost_eur = 0.0;
        drive.segments.push(s);
        drive.additional_costs.push(AdditionalCost {
            id: AdditionalCostId(collection.id_generator.next_id()),
            label: "Fuel".into(),
            category: AdditionalCostCategory::Fuel,
            amount_eur: 95.0,
        });
        drive.additional_costs.push(AdditionalCost {
            id: AdditionalCostId(collection.id_generator.next_id()),
            label: "Tolls".into(),
            category: AdditionalCostCategory::Tolls,
            amount_eur: 60.0,
        });

        journey.itineraries.push(flight);
        journey.itineraries.push(train);
        journey.itineraries.push(drive);
        collection.journeys.push(journey);
    }

    // Journey 2: a daily commute, to illustrate annualized frequency.
    {
        let mut journey = Journey::new(
            JourneyId(collection.id_generator.next_id()),
            "Monza -> Milan commute (illustrative)",
        );
        journey.origin = "Monza".into();
        journey.destination = "Milan".into();
        journey.frequency_per_year = Some(220.0);

        let mut train = Itinerary::new(
            ItineraryId(collection.id_generator.next_id()),
            "Regional train",
        );
        let mut s = Segment::new(
            SegmentId(collection.id_generator.next_id()),
            "Monza -> Milano Centrale",
            TransportMode::Train,
        );
        s.duration_hours = 0.3;
        s.cost_eur = 2.6;
        train.segments.push(s);

        let mut car = Itinerary::new(
            ItineraryId(collection.id_generator.next_id()),
            "Drive + park",
        );
        let mut s = Segment::new(
            SegmentId(collection.id_generator.next_id()),
            "Monza -> Milan by car",
            TransportMode::CarDriver,
        );
        s.duration_hours = 0.5;
        car.segments.push(s);
        car.additional_costs.push(AdditionalCost {
            id: AdditionalCostId(collection.id_generator.next_id()),
            label: "Parking".into(),
            category: AdditionalCostCategory::Parking,
            amount_eur: 8.0,
        });
        car.additional_costs.push(AdditionalCost {
            id: AdditionalCostId(collection.id_generator.next_id()),
            label: "Fuel".into(),
            category: AdditionalCostCategory::Fuel,
            amount_eur: 4.0,
        });

        journey.itineraries.push(train);
        journey.itineraries.push(car);
        collection.journeys.push(journey);
    }

    collection
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_collection_is_valid() {
        let collection = example_collection();
        assert!(validate_collection(&collection).is_empty());
        assert_eq!(collection.journeys.len(), 2);
    }

    #[test]
    fn example_collection_round_trips_through_json() {
        let collection = example_collection();
        let json = serde_json::to_string(&collection).unwrap();
        let back: TravelCollection = serde_json::from_str(&json).unwrap();
        assert_eq!(collection, back);
    }

    #[test]
    fn example_collection_has_no_duplicate_ids() {
        let collection = example_collection();
        let mut ids = std::collections::HashSet::new();
        for journey in &collection.journeys {
            assert!(ids.insert(journey.id.0));
            for itinerary in &journey.itineraries {
                assert!(ids.insert(itinerary.id.0 + 1_000_000));
                for segment in &itinerary.segments {
                    assert!(ids.insert(segment.id.0 + 2_000_000));
                }
            }
        }
    }
}
