//! Cost calculations: the generalized travel cost
//!
//! ```text
//! J(r) = sum_i C_i + lambda * sum_i w_i * T_i + R(r)
//! ```
//!
//! This module carefully distinguishes four related quantities for every itinerary:
//!
//! - **actual monetary cost**: `sum_i C_i` plus itinerary-level additional costs, in EUR.
//! - **actual travel time**: door-to-door duration, in hours (see
//!   [`itinerary_actual_duration_hours`] for how this is derived without double-counting).
//! - **weighted travel time**: `sum_i w_i * T_i`, in hours, where `w_i` is the per-segment
//!   time penalty (mode default or override), scaled by the overnight multiplier for
//!   segments flagged overnight.
//! - **generalized cost**: the full `J(r)`, combining monetary cost, the monetary-equivalent
//!   of weighted time (`lambda * weighted time`), and the expected risk cost `R(r)`.

use crate::datetime::NaiveDateTime;
use crate::model::{Itinerary, OptimizationParameters, Segment, TransportMode};

/// A cost that is an affine function of the value of time `lambda`:
/// `value(lambda) = intercept + lambda * slope`.
///
/// This is the key structure that makes sensitivity analysis (break-even points, lower
/// envelopes) tractable: both the time term and the value-of-time-dependent part of the risk
/// term are linear in `lambda`, so the whole generalized cost is a single line per itinerary.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearCost {
    /// Value at `lambda = 0`: monetary cost plus the constant (non-time) part of risk.
    pub intercept: f64,
    /// Rate of change per EUR/hour of `lambda`: weighted duration plus the delay-hours part
    /// of risk.
    pub slope: f64,
}

impl LinearCost {
    pub fn evaluate(&self, lambda: f64) -> f64 {
        self.intercept + lambda * self.slope
    }
}

/// Monetary cost of a single segment, in EUR.
pub fn segment_monetary_cost(segment: &Segment) -> f64 {
    segment.cost_eur
}

/// Weighted (subjective) duration of a single segment, in hours: `w_i * T_i`, where `w_i` is
/// the segment's effective penalty factor, scaled by the overnight multiplier if the segment
/// is flagged overnight.
pub fn segment_weighted_hours(segment: &Segment, params: &OptimizationParameters) -> f64 {
    let base_penalty = segment.effective_penalty(&params.penalties);
    let penalty = if segment.overnight {
        base_penalty * params.overnight_multiplier
    } else {
        base_penalty
    };
    segment.duration_hours * penalty
}

/// Sum of all segment monetary costs plus itinerary-level additional costs, in EUR.
pub fn itinerary_monetary_cost(itinerary: &Itinerary) -> f64 {
    let segments: f64 = itinerary.segments.iter().map(segment_monetary_cost).sum();
    let additional: f64 = itinerary
        .additional_costs
        .iter()
        .map(|c| c.amount_eur)
        .sum();
    segments + additional
}

/// Door-to-door actual travel duration, in hours.
///
/// If every segment carries both a departure and an arrival timestamp, the duration is the
/// envelope from the earliest departure to the latest arrival. This avoids double-counting
/// explicit `Waiting`/`Transfer` segments: their duration is already implied by the gap
/// between surrounding segments' timestamps, so it must not *also* be summed in separately.
///
/// Otherwise (any segment is missing a timestamp), the duration falls back to the sum of
/// each segment's own `duration_hours`, which is the authoritative per-segment figure and
/// counts every segment, including waiting and transfers, exactly once.
pub fn itinerary_actual_duration_hours(itinerary: &Itinerary) -> f64 {
    if itinerary.segments.is_empty() {
        return 0.0;
    }

    let all_timestamped = itinerary
        .segments
        .iter()
        .all(|s| s.departure.is_some() && s.arrival.is_some());

    if all_timestamped {
        let parsed: Option<Vec<(NaiveDateTime, NaiveDateTime)>> = itinerary
            .segments
            .iter()
            .map(|s| {
                let dep = NaiveDateTime::parse(s.departure.as_ref().unwrap()).ok()?;
                let arr = NaiveDateTime::parse(s.arrival.as_ref().unwrap()).ok()?;
                Some((dep, arr))
            })
            .collect();

        if let Some(spans) = parsed {
            let earliest = spans.iter().map(|(dep, _)| *dep).min().unwrap();
            let latest = spans.iter().map(|(_, arr)| *arr).max().unwrap();
            return latest.hours_since(&earliest).max(0.0);
        }
    }

    itinerary.segments.iter().map(|s| s.duration_hours).sum()
}

/// Sum of `w_i * T_i` across all segments, in hours.
pub fn itinerary_weighted_duration_hours(
    itinerary: &Itinerary,
    params: &OptimizationParameters,
) -> f64 {
    itinerary
        .segments
        .iter()
        .map(|s| segment_weighted_hours(s, params))
        .sum()
}

/// Constant (lambda-independent) and lambda-linear parts of the connection risk term
/// `R(r) = sum_j p_j * (C_recovery_j + lambda * T_delay_j)`.
///
/// Returns `(constant_part, lambda_coefficient)` such that `R(r) = constant_part + lambda *
/// lambda_coefficient`.
pub fn itinerary_risk_linear(itinerary: &Itinerary) -> (f64, f64) {
    itinerary.risks.iter().fold((0.0, 0.0), |(c, l), risk| {
        (
            c + risk.probability * risk.recovery_cost_eur,
            l + risk.probability * risk.delay_hours,
        )
    })
}

/// Expected connection risk cost `R(r)` at a specific value of time.
pub fn itinerary_risk_cost(itinerary: &Itinerary, params: &OptimizationParameters) -> f64 {
    if !params.include_risk {
        return 0.0;
    }
    let (constant, coefficient) = itinerary_risk_linear(itinerary);
    constant + params.value_of_time * coefficient
}

/// Number of explicit `Transfer` segments in the itinerary.
pub fn itinerary_transfer_count(itinerary: &Itinerary) -> usize {
    itinerary
        .segments
        .iter()
        .filter(|s| s.mode == TransportMode::Transfer)
        .count()
}

/// The itinerary's generalized cost as an affine function of `lambda`, folding in the
/// constant monetary cost, the weighted-duration time term, and (if enabled) the risk term.
pub fn itinerary_linear_cost(itinerary: &Itinerary, params: &OptimizationParameters) -> LinearCost {
    let monetary = itinerary_monetary_cost(itinerary);
    let weighted_duration = itinerary_weighted_duration_hours(itinerary, params);

    let (risk_constant, risk_coefficient) = if params.include_risk {
        itinerary_risk_linear(itinerary)
    } else {
        (0.0, 0.0)
    };

    LinearCost {
        intercept: monetary + risk_constant,
        slope: weighted_duration + risk_coefficient,
    }
}

/// Full, human-readable cost breakdown for one itinerary at the itinerary's effective
/// parameters (i.e. at `lambda = params.value_of_time`).
#[derive(Debug, Clone, PartialEq)]
pub struct CostBreakdown {
    pub monetary_cost_eur: f64,
    pub actual_duration_hours: f64,
    pub weighted_duration_hours: f64,
    pub time_cost_eur: f64,
    pub risk_cost_eur: f64,
    pub generalized_cost_eur: f64,
    pub transfer_count: usize,
    pub linear_cost: LinearCost,
}

pub fn itinerary_cost_breakdown(
    itinerary: &Itinerary,
    params: &OptimizationParameters,
) -> CostBreakdown {
    let monetary_cost_eur = itinerary_monetary_cost(itinerary);
    let actual_duration_hours = itinerary_actual_duration_hours(itinerary);
    let weighted_duration_hours = itinerary_weighted_duration_hours(itinerary, params);
    let time_cost_eur = params.value_of_time * weighted_duration_hours;
    let risk_cost_eur = itinerary_risk_cost(itinerary, params);
    let linear_cost = itinerary_linear_cost(itinerary, params);
    let generalized_cost_eur = linear_cost.evaluate(params.value_of_time);

    CostBreakdown {
        monetary_cost_eur,
        actual_duration_hours,
        weighted_duration_hours,
        time_cost_eur,
        risk_cost_eur,
        generalized_cost_eur,
        transfer_count: itinerary_transfer_count(itinerary),
        linear_cost,
    }
}

/// An itinerary's breakdown, plus its difference relative to the cheapest (by generalized
/// cost) alternative in the same comparison set.
#[derive(Debug, Clone, PartialEq)]
pub struct RankedItinerary<'a> {
    pub itinerary: &'a Itinerary,
    pub breakdown: CostBreakdown,
    pub rank: usize,
    pub delta_vs_optimal_eur: f64,
    pub is_optimal: bool,
    pub is_cheapest: bool,
    pub is_fastest: bool,
}

/// Ranks all itineraries in a journey by generalized cost (ascending), and flags the
/// optimal, cheapest (by monetary cost) and fastest (by actual duration) alternatives.
pub fn rank_itineraries<'a>(
    itineraries: &'a [Itinerary],
    params: &OptimizationParameters,
) -> Vec<RankedItinerary<'a>> {
    if itineraries.is_empty() {
        return Vec::new();
    }

    let mut breakdowns: Vec<(&Itinerary, CostBreakdown)> = itineraries
        .iter()
        .map(|it| (it, itinerary_cost_breakdown(it, params)))
        .collect();

    breakdowns.sort_by(|a, b| {
        a.1.generalized_cost_eur
            .partial_cmp(&b.1.generalized_cost_eur)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let optimal_cost = breakdowns[0].1.generalized_cost_eur;

    let cheapest_cost = breakdowns
        .iter()
        .map(|(_, b)| b.monetary_cost_eur)
        .fold(f64::INFINITY, f64::min);
    let fastest_duration = breakdowns
        .iter()
        .map(|(_, b)| b.actual_duration_hours)
        .fold(f64::INFINITY, f64::min);

    breakdowns
        .into_iter()
        .enumerate()
        .map(|(idx, (itinerary, breakdown))| {
            let is_cheapest = (breakdown.monetary_cost_eur - cheapest_cost).abs() < 1e-9;
            let is_fastest = (breakdown.actual_duration_hours - fastest_duration).abs() < 1e-9;
            let delta_vs_optimal_eur = breakdown.generalized_cost_eur - optimal_cost;
            RankedItinerary {
                itinerary,
                is_optimal: idx == 0,
                is_cheapest,
                is_fastest,
                delta_vs_optimal_eur,
                rank: idx + 1,
                breakdown,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn seg(mode: TransportMode, hours: f64, cost: f64) -> Segment {
        Segment {
            id: SegmentId(0),
            name: "leg".into(),
            mode,
            origin: None,
            destination: None,
            duration_hours: hours,
            cost_eur: cost,
            departure: None,
            arrival: None,
            penalty_override: None,
            overnight: false,
            notes: String::new(),
        }
    }

    #[test]
    fn monetary_cost_sums_segments_and_additional_costs() {
        let mut it = Itinerary::new(ItineraryId(1), "A");
        it.segments.push(seg(TransportMode::Train, 2.0, 50.0));
        it.segments.push(seg(TransportMode::Walking, 0.25, 0.0));
        it.additional_costs.push(AdditionalCost {
            id: AdditionalCostId(1),
            label: "Baggage".into(),
            category: AdditionalCostCategory::Baggage,
            amount_eur: 20.0,
        });
        assert_eq!(itinerary_monetary_cost(&it), 70.0);
    }

    #[test]
    fn weighted_duration_uses_mode_default_penalty() {
        let params = OptimizationParameters::default();
        let mut it = Itinerary::new(ItineraryId(1), "A");
        it.segments.push(seg(TransportMode::Train, 4.0, 0.0)); // 0.5
        it.segments.push(seg(TransportMode::Waiting, 1.0, 0.0)); // 1.2
        let weighted = itinerary_weighted_duration_hours(&it, &params);
        assert!((weighted - (4.0 * 0.5 + 1.0 * 1.2)).abs() < 1e-9);
    }

    #[test]
    fn segment_penalty_override_takes_precedence() {
        let params = OptimizationParameters::default();
        let mut s = seg(TransportMode::Train, 4.0, 0.0);
        s.penalty_override = Some(0.0);
        let mut it = Itinerary::new(ItineraryId(1), "A");
        it.segments.push(s);
        assert_eq!(itinerary_weighted_duration_hours(&it, &params), 0.0);
    }

    #[test]
    fn overnight_segment_scales_by_overnight_multiplier() {
        let params = OptimizationParameters::default();
        let mut s = seg(TransportMode::Train, 8.0, 0.0);
        s.overnight = true;
        let mut it = Itinerary::new(ItineraryId(1), "A");
        it.segments.push(s);
        let weighted = itinerary_weighted_duration_hours(&it, &params);
        assert!((weighted - (8.0 * 0.5 * params.overnight_multiplier)).abs() < 1e-9);
    }

    #[test]
    fn actual_duration_falls_back_to_segment_sum_without_timestamps() {
        let mut it = Itinerary::new(ItineraryId(1), "A");
        it.segments.push(seg(TransportMode::Train, 4.0, 0.0));
        it.segments.push(seg(TransportMode::Waiting, 1.0, 0.0));
        it.segments.push(seg(TransportMode::Transfer, 0.5, 0.0));
        assert!((itinerary_actual_duration_hours(&it) - 5.5).abs() < 1e-9);
    }

    #[test]
    fn actual_duration_from_timestamps_does_not_double_count_waiting() {
        let mut it = Itinerary::new(ItineraryId(1), "A");
        let mut leg1 = seg(TransportMode::Train, 2.0, 0.0);
        leg1.departure = Some("2026-03-05T08:00".into());
        leg1.arrival = Some("2026-03-05T10:00".into());
        let mut wait = seg(TransportMode::Waiting, 1.0, 0.0);
        wait.departure = Some("2026-03-05T10:00".into());
        wait.arrival = Some("2026-03-05T11:00".into());
        let mut leg2 = seg(TransportMode::Train, 3.0, 0.0);
        leg2.departure = Some("2026-03-05T11:00".into());
        leg2.arrival = Some("2026-03-05T14:00".into());
        it.segments.push(leg1);
        it.segments.push(wait);
        it.segments.push(leg2);

        // Envelope-derived duration (6h) must equal the naive sum (2+1+3=6h) here because the
        // segments are contiguous with no gaps - this is the "no double counting" invariant:
        // summing per-segment durations and taking the timestamp envelope must agree when the
        // timestamps are consistent with the stated per-segment durations.
        let envelope = itinerary_actual_duration_hours(&it);
        assert!((envelope - 6.0).abs() < 1e-9);
    }

    #[test]
    fn actual_duration_envelope_spans_overnight() {
        let mut it = Itinerary::new(ItineraryId(1), "A");
        let mut leg = seg(TransportMode::Plane, 7.0, 0.0);
        leg.departure = Some("2026-03-05T23:00".into());
        leg.arrival = Some("2026-03-06T06:00".into());
        it.segments.push(leg);
        assert!((itinerary_actual_duration_hours(&it) - 7.0).abs() < 1e-9);
    }

    #[test]
    fn risk_cost_scales_linearly_with_value_of_time() {
        let mut it = Itinerary::new(ItineraryId(1), "A");
        it.risks.push(ConnectionRisk {
            id: RiskId(1),
            label: "Missed connection".into(),
            probability: 0.2,
            recovery_cost_eur: 100.0,
            delay_hours: 4.0,
        });
        let mut params = OptimizationParameters {
            value_of_time: 20.0,
            ..Default::default()
        };
        // R = 0.2 * (100 + 20*4) = 0.2 * 180 = 36
        assert!((itinerary_risk_cost(&it, &params) - 36.0).abs() < 1e-9);

        params.include_risk = false;
        assert_eq!(itinerary_risk_cost(&it, &params), 0.0);
    }

    #[test]
    fn transfer_count_only_counts_transfer_mode() {
        let mut it = Itinerary::new(ItineraryId(1), "A");
        it.segments.push(seg(TransportMode::Train, 1.0, 0.0));
        it.segments.push(seg(TransportMode::Transfer, 0.2, 0.0));
        it.segments.push(seg(TransportMode::Transfer, 0.1, 0.0));
        assert_eq!(itinerary_transfer_count(&it), 2);
    }

    #[test]
    fn ranking_orders_by_generalized_cost_and_flags_extremes() {
        let params = OptimizationParameters::default();
        let mut cheap_slow = Itinerary::new(ItineraryId(1), "Cheap & slow");
        cheap_slow
            .segments
            .push(seg(TransportMode::Bus, 10.0, 20.0));

        let mut fast_expensive = Itinerary::new(ItineraryId(2), "Fast & expensive");
        fast_expensive
            .segments
            .push(seg(TransportMode::Plane, 2.0, 300.0));

        let itineraries = [cheap_slow, fast_expensive];
        let ranked = rank_itineraries(&itineraries, &params);
        assert_eq!(ranked.len(), 2);
        assert!(ranked[0].is_optimal);
        assert_eq!(ranked[0].rank, 1);
        assert_eq!(ranked[1].rank, 2);
        assert!(ranked[1].delta_vs_optimal_eur >= 0.0);

        let cheapest = ranked.iter().find(|r| r.is_cheapest).unwrap();
        assert_eq!(cheapest.itinerary.id, ItineraryId(1));
        let fastest = ranked.iter().find(|r| r.is_fastest).unwrap();
        assert_eq!(fastest.itinerary.id, ItineraryId(2));
    }

    #[test]
    fn ranking_empty_itineraries_returns_empty() {
        let params = OptimizationParameters::default();
        assert!(rank_itineraries(&[], &params).is_empty());
    }
}
