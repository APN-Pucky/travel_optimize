//! Validation of user-entered data.
//!
//! All monetary costs and durations must be finite and non-negative; probabilities must lie
//! in `[0, 1]`. Validation collects every problem found (rather than stopping at the first)
//! so the UI can show all errors at once.

use crate::datetime::NaiveDateTime;
use crate::model::{
    AdditionalCost, ConnectionRisk, Itinerary, Journey, OptimizationParameters, Segment,
    TravelCollection,
};

#[derive(Debug, Clone, PartialEq)]
pub struct ValidationError {
    /// Dotted path to the offending field, e.g. `journeys[2].itineraries[0].segments[1].cost_eur`.
    pub path: String,
    pub message: String,
}

impl ValidationError {
    fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        ValidationError {
            path: path.into(),
            message: message.into(),
        }
    }
}

fn check_finite_nonnegative(path: &str, value: f64, errors: &mut Vec<ValidationError>) {
    if !value.is_finite() {
        errors.push(ValidationError::new(path, "must be a finite number"));
    } else if value < 0.0 {
        errors.push(ValidationError::new(path, "must not be negative"));
    }
}

fn check_finite(path: &str, value: f64, errors: &mut Vec<ValidationError>) {
    if !value.is_finite() {
        errors.push(ValidationError::new(path, "must be a finite number"));
    }
}

fn check_probability(path: &str, value: f64, errors: &mut Vec<ValidationError>) {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        errors.push(ValidationError::new(
            path,
            "must be a probability between 0 and 1",
        ));
    }
}

fn check_timestamp(path: &str, value: &Option<String>, errors: &mut Vec<ValidationError>) {
    if let Some(ts) = value
        && NaiveDateTime::parse(ts).is_err()
    {
        errors.push(ValidationError::new(
            path,
            "must be a valid YYYY-MM-DDTHH:MM timestamp",
        ));
    }
}

pub fn validate_segment(path: &str, segment: &Segment, errors: &mut Vec<ValidationError>) {
    if segment.name.trim().is_empty() {
        errors.push(ValidationError::new(
            format!("{path}.name"),
            "must not be empty",
        ));
    }
    check_finite_nonnegative(
        &format!("{path}.duration_hours"),
        segment.duration_hours,
        errors,
    );
    check_finite_nonnegative(&format!("{path}.cost_eur"), segment.cost_eur, errors);
    if let Some(p) = segment.penalty_override {
        check_finite_nonnegative(&format!("{path}.penalty_override"), p, errors);
    }
    check_timestamp(&format!("{path}.departure"), &segment.departure, errors);
    check_timestamp(&format!("{path}.arrival"), &segment.arrival, errors);

    if let (Some(dep), Some(arr)) = (&segment.departure, &segment.arrival)
        && let (Ok(dep), Ok(arr)) = (NaiveDateTime::parse(dep), NaiveDateTime::parse(arr))
        && arr.hours_since(&dep) < 0.0
    {
        errors.push(ValidationError::new(
            format!("{path}.arrival"),
            "must not be before departure",
        ));
    }
}

pub fn validate_additional_cost(
    path: &str,
    cost: &AdditionalCost,
    errors: &mut Vec<ValidationError>,
) {
    check_finite_nonnegative(&format!("{path}.amount_eur"), cost.amount_eur, errors);
}

pub fn validate_risk(path: &str, risk: &ConnectionRisk, errors: &mut Vec<ValidationError>) {
    check_probability(&format!("{path}.probability"), risk.probability, errors);
    check_finite_nonnegative(
        &format!("{path}.recovery_cost_eur"),
        risk.recovery_cost_eur,
        errors,
    );
    check_finite_nonnegative(&format!("{path}.delay_hours"), risk.delay_hours, errors);
}

pub fn validate_itinerary(path: &str, itinerary: &Itinerary, errors: &mut Vec<ValidationError>) {
    if itinerary.name.trim().is_empty() {
        errors.push(ValidationError::new(
            format!("{path}.name"),
            "must not be empty",
        ));
    }
    for (i, segment) in itinerary.segments.iter().enumerate() {
        validate_segment(&format!("{path}.segments[{i}]"), segment, errors);
    }
    for (i, cost) in itinerary.additional_costs.iter().enumerate() {
        validate_additional_cost(&format!("{path}.additional_costs[{i}]"), cost, errors);
    }
    for (i, risk) in itinerary.risks.iter().enumerate() {
        validate_risk(&format!("{path}.risks[{i}]"), risk, errors);
    }
}

pub fn validate_penalty_factors(
    path: &str,
    params: &OptimizationParameters,
    errors: &mut Vec<ValidationError>,
) {
    check_finite(
        &format!("{path}.value_of_time"),
        params.value_of_time,
        errors,
    );
    if params.value_of_time < 0.0 {
        errors.push(ValidationError::new(
            format!("{path}.value_of_time"),
            "must not be negative",
        ));
    }
    check_finite_nonnegative(
        &format!("{path}.overnight_multiplier"),
        params.overnight_multiplier,
        errors,
    );
    for mode in crate::model::TransportMode::ALL {
        let v = params.penalties.get(mode);
        check_finite_nonnegative(&format!("{path}.penalties.{}", mode.label()), v, errors);
    }
}

pub fn validate_journey(path: &str, journey: &Journey, errors: &mut Vec<ValidationError>) {
    if journey.name.trim().is_empty() {
        errors.push(ValidationError::new(
            format!("{path}.name"),
            "must not be empty",
        ));
    }
    if let Some(freq) = journey.frequency_per_year {
        check_finite_nonnegative(&format!("{path}.frequency_per_year"), freq, errors);
    }
    for (i, itinerary) in journey.itineraries.iter().enumerate() {
        validate_itinerary(&format!("{path}.itineraries[{i}]"), itinerary, errors);
    }
}

pub fn validate_collection(collection: &TravelCollection) -> Vec<ValidationError> {
    let mut errors = Vec::new();
    validate_penalty_factors(
        "global_parameters",
        &collection.global_parameters,
        &mut errors,
    );
    for (i, journey) in collection.journeys.iter().enumerate() {
        validate_journey(&format!("journeys[{i}]"), journey, &mut errors);
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn valid_segment() -> Segment {
        Segment::new(SegmentId(1), "Train leg", TransportMode::Train)
    }

    #[test]
    fn rejects_negative_cost_and_duration() {
        let mut s = valid_segment();
        s.cost_eur = -1.0;
        s.duration_hours = -2.0;
        let mut errors = Vec::new();
        validate_segment("segment", &s, &mut errors);
        assert_eq!(errors.len(), 2);
    }

    #[test]
    fn rejects_non_finite_values() {
        let mut s = valid_segment();
        s.cost_eur = f64::NAN;
        s.duration_hours = f64::INFINITY;
        let mut errors = Vec::new();
        validate_segment("segment", &s, &mut errors);
        assert_eq!(errors.len(), 2);
    }

    #[test]
    fn rejects_invalid_probability() {
        let risk = ConnectionRisk {
            id: RiskId(1),
            label: "Missed train".into(),
            probability: 1.5,
            recovery_cost_eur: 10.0,
            delay_hours: 2.0,
        };
        let mut errors = Vec::new();
        validate_risk("risk", &risk, &mut errors);
        assert_eq!(errors.len(), 1);
    }

    #[test]
    fn rejects_negative_probability() {
        let risk = ConnectionRisk {
            id: RiskId(1),
            label: "Missed train".into(),
            probability: -0.1,
            recovery_cost_eur: 10.0,
            delay_hours: 2.0,
        };
        let mut errors = Vec::new();
        validate_risk("risk", &risk, &mut errors);
        assert_eq!(errors.len(), 1);
    }

    #[test]
    fn rejects_empty_name() {
        let mut s = valid_segment();
        s.name = "   ".into();
        let mut errors = Vec::new();
        validate_segment("segment", &s, &mut errors);
        assert!(errors.iter().any(|e| e.path.ends_with(".name")));
    }

    #[test]
    fn rejects_arrival_before_departure() {
        let mut s = valid_segment();
        s.departure = Some("2026-03-05T10:00".into());
        s.arrival = Some("2026-03-05T09:00".into());
        let mut errors = Vec::new();
        validate_segment("segment", &s, &mut errors);
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("before departure"))
        );
    }

    #[test]
    fn accepts_valid_segment() {
        let s = valid_segment();
        let mut errors = Vec::new();
        validate_segment("segment", &s, &mut errors);
        assert!(errors.is_empty());
    }

    #[test]
    fn empty_collection_has_no_errors() {
        let collection = TravelCollection::default();
        assert!(validate_collection(&collection).is_empty());
    }
}
