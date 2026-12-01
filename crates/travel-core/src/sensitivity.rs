//! Sensitivity analysis with respect to the value of time `lambda`.
//!
//! Every itinerary's generalized cost is an affine function of `lambda`
//! ([`crate::cost::LinearCost`]): `J(lambda) = intercept + lambda * slope`, where `intercept`
//! folds in monetary cost and the constant part of connection risk, and `slope` folds in
//! weighted duration and the delay-hours part of connection risk. This module computes
//! break-even points between pairs of itineraries, and the lower envelope across any number
//! of them.

use crate::cost::LinearCost;

/// Outcome of comparing two linear costs `a` and `b` over `lambda >= 0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BreakEven {
    /// The two costs are equal for every `lambda` (identical intercept and slope).
    AlwaysEqual,
    /// `a` is cheaper (or equal) than `b` for every `lambda >= 0`; they never cross within
    /// the valid domain.
    ADominatesAlways,
    /// `b` is cheaper (or equal) than `a` for every `lambda >= 0`.
    BDominatesAlways,
    /// The costs cross at this (non-negative) value of time: `a` is cheaper below it, `b`
    /// above it (or vice versa, see `a_cheaper_below`).
    Crosses {
        lambda_crit: f64,
        /// `true` if `a` is the cheaper alternative for `lambda < lambda_crit`.
        a_cheaper_below: bool,
    },
}

/// Computes the break-even value of time between two itineraries' linear costs.
///
/// For the simple case (no risk, so `a.intercept = C_a`, `a.slope = T_a_weighted`), this
/// reduces exactly to the textbook formula
/// `lambda_crit = (C_A - C_B) / (T_B_weighted - T_A_weighted)`.
/// With risk included, `intercept`/`slope` already fold in the risk term's constant and
/// value-of-time-dependent parts, so the same formula generalizes automatically.
pub fn break_even(a: LinearCost, b: LinearCost) -> BreakEven {
    let slope_diff = b.slope - a.slope; // denominator of the generalized formula
    let intercept_diff = a.intercept - b.intercept; // numerator

    if slope_diff.abs() < 1e-12 {
        // Equal slopes: the two lines are parallel, so they either never cross or coincide.
        return if intercept_diff.abs() < 1e-9 {
            BreakEven::AlwaysEqual
        } else if intercept_diff < 0.0 {
            // a.intercept < b.intercept and slopes equal => a cheaper for all lambda.
            BreakEven::ADominatesAlways
        } else {
            BreakEven::BDominatesAlways
        };
    }

    let lambda_crit = intercept_diff / slope_diff;

    if lambda_crit <= 0.0 {
        // The crossover lies outside the physically valid domain (lambda >= 0): one
        // alternative dominates throughout. Determine which by evaluating at lambda = 0.
        return if a.intercept <= b.intercept {
            BreakEven::ADominatesAlways
        } else {
            BreakEven::BDominatesAlways
        };
    }

    // J_a(lambda) - J_b(lambda) = intercept_diff - lambda * slope_diff. This difference is
    // zero at lambda_crit and has slope `-slope_diff` in lambda, so for lambda < lambda_crit
    // it has the opposite sign from `-slope_diff`, i.e. the same sign as `slope_diff`.
    // a is cheaper below the crossover exactly when that difference is negative there, i.e.
    // when slope_diff < 0.
    let a_cheaper_below = slope_diff < 0.0;

    BreakEven::Crosses {
        lambda_crit,
        a_cheaper_below,
    }
}

/// One interval of the lower envelope: `item` is optimal (has the minimal generalized cost)
/// for `lambda` in `[lambda_start, lambda_end]`.
#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeSegment<T> {
    pub item: T,
    pub lambda_start: f64,
    pub lambda_end: f64,
}

/// Computes the lower envelope of a set of linear costs over `[lambda_min, lambda_max]`:
/// the sequence of itineraries that are optimal (minimal generalized cost) as `lambda`
/// sweeps across the range, and the breakpoints between them.
///
/// Implementation: every pairwise intersection of two lines within the domain is a
/// candidate breakpoint; between consecutive candidate breakpoints the identity of the
/// minimizer cannot change (lines don't cross there), so sampling the midpoint of each
/// candidate interval and evaluating every line directly identifies the winner. This is
/// `O(n^2 log n)`, which is appropriate given the small number of itineraries a journey is
/// expected to have, and is far simpler to get right than an incremental convex-hull-trick
/// stack.
pub fn lower_envelope<T: Clone>(
    items: &[(T, LinearCost)],
    lambda_min: f64,
    lambda_max: f64,
) -> Vec<EnvelopeSegment<T>> {
    if items.is_empty() || lambda_min > lambda_max {
        return Vec::new();
    }
    if items.len() == 1 {
        return vec![EnvelopeSegment {
            item: items[0].0.clone(),
            lambda_start: lambda_min,
            lambda_end: lambda_max,
        }];
    }

    let mut breakpoints = vec![lambda_min, lambda_max];
    for i in 0..items.len() {
        for j in (i + 1)..items.len() {
            let a = &items[i].1;
            let b = &items[j].1;
            let slope_diff = a.slope - b.slope;
            if slope_diff.abs() > 1e-12 {
                let x = (b.intercept - a.intercept) / slope_diff;
                if x > lambda_min && x < lambda_max {
                    breakpoints.push(x);
                }
            }
        }
    }
    breakpoints.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
    breakpoints.dedup_by(|p, q| (*p - *q).abs() < 1e-9);

    // (winner index, interval start, interval end), with adjacent same-winner intervals
    // merged as we go.
    let mut raw: Vec<(usize, f64, f64)> = Vec::new();
    for w in breakpoints.windows(2) {
        let (lo, hi) = (w[0], w[1]);
        if hi - lo < 1e-9 {
            continue;
        }
        let mid = (lo + hi) / 2.0;
        let mut best = 0usize;
        let mut best_val = items[0].1.evaluate(mid);
        for (idx, (_, lc)) in items.iter().enumerate().skip(1) {
            let v = lc.evaluate(mid);
            if v < best_val {
                best = idx;
                best_val = v;
            }
        }

        if let Some(last) = raw.last_mut()
            && last.0 == best
        {
            last.2 = hi;
            continue;
        }
        raw.push((best, lo, hi));
    }

    raw.into_iter()
        .map(|(idx, start, end)| EnvelopeSegment {
            item: items[idx].0.clone(),
            lambda_start: start,
            lambda_end: end,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lc(intercept: f64, slope: f64) -> LinearCost {
        LinearCost { intercept, slope }
    }

    #[test]
    fn break_even_matches_textbook_formula_without_risk() {
        // C_A=100, T_A=2h; C_B=60, T_B=5h -> lambda_crit = (100-60)/(5-2) = 40/3
        let a = lc(100.0, 2.0);
        let b = lc(60.0, 5.0);
        match break_even(a, b) {
            BreakEven::Crosses {
                lambda_crit,
                a_cheaper_below,
            } => {
                assert!((lambda_crit - 40.0 / 3.0).abs() < 1e-9);
                // a has higher cost but lower time -> a cheaper above the crossover, not below
                assert!(!a_cheaper_below);
            }
            other => panic!("expected a crossing, got {other:?}"),
        }
    }

    #[test]
    fn break_even_handles_equal_weighted_durations() {
        // Equal slope, different intercept -> one dominates for all lambda, no crossover.
        let a = lc(80.0, 3.0);
        let b = lc(100.0, 3.0);
        assert_eq!(break_even(a, b), BreakEven::ADominatesAlways);
    }

    #[test]
    fn break_even_handles_identical_lines() {
        let a = lc(80.0, 3.0);
        let b = lc(80.0, 3.0);
        assert_eq!(break_even(a, b), BreakEven::AlwaysEqual);
    }

    #[test]
    fn break_even_handles_negative_crossover_as_whole_domain_dominance() {
        // a is both cheaper and has lower slope => they'd only cross at negative lambda.
        let a = lc(50.0, 1.0);
        let b = lc(100.0, 5.0);
        assert_eq!(break_even(a, b), BreakEven::ADominatesAlways);
    }

    #[test]
    fn break_even_generalizes_with_risk_terms() {
        // Two itineraries, same monetary+weighted time, but different risk profiles folded
        // into intercept/slope already by `itinerary_linear_cost`. Just verify the formula
        // operates purely on intercept/slope regardless of where they came from.
        let a = lc(120.0 + 10.0, 2.0 + 0.5); // monetary 120, risk-constant 10, weighted 2h, risk-slope 0.5
        let b = lc(90.0 + 0.0, 2.0 + 3.0);
        match break_even(a, b) {
            BreakEven::Crosses { lambda_crit, .. } => {
                assert!((lambda_crit - (130.0 - 90.0) / (5.0 - 2.5)).abs() < 1e-9);
            }
            other => panic!("expected crossing, got {other:?}"),
        }
    }

    #[test]
    fn lower_envelope_of_two_lines_has_one_breakpoint() {
        let items = vec![("A", lc(100.0, 2.0)), ("B", lc(60.0, 5.0))];
        let env = lower_envelope(&items, 0.0, 100.0);
        // B cheaper at low lambda (lower intercept), A cheaper at high lambda (lower slope).
        assert_eq!(env.len(), 2);
        assert_eq!(env[0].item, "B");
        assert_eq!(env[1].item, "A");
        assert!((env[0].lambda_end - env[1].lambda_start).abs() < 1e-9);
        assert!((env[0].lambda_start - 0.0).abs() < 1e-9);
        assert!((env[1].lambda_end - 100.0).abs() < 1e-9);
    }

    #[test]
    fn lower_envelope_drops_dominated_lines() {
        // C is dominated everywhere by A (higher intercept, higher slope).
        let items = vec![
            ("A", lc(50.0, 1.0)),
            ("B", lc(100.0, 0.2)),
            ("C", lc(80.0, 2.0)),
        ];
        let env = lower_envelope(&items, 0.0, 200.0);
        let items_in_envelope: Vec<&str> = env.iter().map(|s| s.item).collect();
        assert!(!items_in_envelope.contains(&"C"));
    }

    #[test]
    fn lower_envelope_handles_single_item() {
        let items = vec![("A", lc(50.0, 1.0))];
        let env = lower_envelope(&items, 0.0, 200.0);
        assert_eq!(env.len(), 1);
        assert_eq!(env[0].lambda_start, 0.0);
        assert_eq!(env[0].lambda_end, 200.0);
    }

    #[test]
    fn lower_envelope_handles_empty_input() {
        let items: Vec<(&str, LinearCost)> = Vec::new();
        assert!(lower_envelope(&items, 0.0, 200.0).is_empty());
    }

    #[test]
    fn lower_envelope_merges_equal_lines_keeping_cheapest_intercept() {
        let items = vec![("A", lc(50.0, 1.0)), ("B", lc(50.0, 1.0))];
        let env = lower_envelope(&items, 0.0, 10.0);
        assert_eq!(env.len(), 1);
    }
}
