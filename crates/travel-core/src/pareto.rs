//! Pareto dominance over a two-dimensional objective space (e.g. monetary cost vs. some
//! notion of duration), where lower is better on both axes.
//!
//! Important: the Pareto frontier is **not** the same thing as the lower envelope of
//! generalized-cost lines computed in [`crate::sensitivity`]. Every point that minimizes
//! `cost + lambda * duration` for some `lambda >= 0` is Pareto-optimal, but the converse is
//! false: a Pareto-optimal point that lies strictly inside the convex hull of the point set
//! (a "concave" vertex) is dominated, in the linear-scalarization sense, by a mixture of its
//! neighbors and will never be optimal for any single value of time. Callers must not assume
//! every item returned by [`pareto_front`] appears in a [`crate::sensitivity::lower_envelope`].

/// A labeled 2D point in objective space, lower-is-better on both axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParetoPoint<T> {
    pub item: T,
    pub x: f64,
    pub y: f64,
}

/// Returns `true` if `a` dominates `b`: no worse in either dimension, and strictly better in
/// at least one.
pub fn dominates(ax: f64, ay: f64, bx: f64, by: f64) -> bool {
    let no_worse = ax <= bx && ay <= by;
    let strictly_better = ax < bx || ay < by;
    no_worse && strictly_better
}

/// Computes the Pareto frontier (non-dominated points) of a point set, lower-is-better on
/// both axes. Ties (equal on both axes) are all kept, since neither dominates the other.
///
/// Runs in `O(n^2)`, which is appropriate for the small number of itineraries a journey is
/// expected to have.
pub fn pareto_front<T: Clone>(points: &[ParetoPoint<T>]) -> Vec<ParetoPoint<T>> {
    points
        .iter()
        .filter(|candidate| {
            !points
                .iter()
                .any(|other| dominates(other.x, other.y, candidate.x, candidate.y))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dominance_requires_no_worse_and_one_strictly_better() {
        assert!(dominates(1.0, 1.0, 2.0, 2.0));
        assert!(dominates(1.0, 2.0, 2.0, 2.0));
        assert!(!dominates(1.0, 2.0, 2.0, 1.0)); // trade-off, neither dominates
        assert!(!dominates(2.0, 2.0, 2.0, 2.0)); // identical, not strictly better
    }

    #[test]
    fn pareto_front_filters_dominated_points() {
        let points = vec![
            ParetoPoint {
                item: "A",
                x: 100.0,
                y: 10.0,
            },
            ParetoPoint {
                item: "B",
                x: 150.0,
                y: 5.0,
            },
            ParetoPoint {
                item: "C",
                x: 200.0,
                y: 20.0,
            }, // dominated by A on both axes
        ];
        let front = pareto_front(&points);
        let labels: Vec<&str> = front.iter().map(|p| p.item).collect();
        assert!(labels.contains(&"A"));
        assert!(labels.contains(&"B"));
        assert!(!labels.contains(&"C"));
    }

    #[test]
    fn pareto_front_keeps_ties() {
        let points = vec![
            ParetoPoint {
                item: "A",
                x: 100.0,
                y: 10.0,
            },
            ParetoPoint {
                item: "B",
                x: 100.0,
                y: 10.0,
            },
        ];
        let front = pareto_front(&points);
        assert_eq!(front.len(), 2);
    }

    #[test]
    fn concave_point_is_pareto_optimal_but_not_hull_vertex() {
        // A sits strictly between B and C on a concave ("bowed out") curve: it is not
        // dominated by either, so it belongs on the Pareto front, even though it would never
        // minimize a linear combination cost+lambda*duration (that's a lower-envelope
        // question, handled in `sensitivity`, not here).
        let points = vec![
            ParetoPoint {
                item: "B",
                x: 0.0,
                y: 10.0,
            },
            ParetoPoint {
                item: "A",
                x: 4.0,
                y: 4.0,
            },
            ParetoPoint {
                item: "C",
                x: 10.0,
                y: 0.0,
            },
        ];
        let front = pareto_front(&points);
        assert_eq!(front.len(), 3);
    }

    #[test]
    fn empty_input_yields_empty_front() {
        let points: Vec<ParetoPoint<&str>> = Vec::new();
        assert!(pareto_front(&points).is_empty());
    }
}
