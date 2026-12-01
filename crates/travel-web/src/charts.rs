//! SVG visualization components. Each chart recomputes its whole markup from the data it is
//! given (small data sets - a handful of itineraries/segments - so this is cheap), which the
//! caller should wrap in a reactive `move || view! { ... }` block so it updates when the
//! underlying signals change.

use leptos::prelude::*;
use travel_core::TransportMode;

pub fn mode_color(mode: TransportMode) -> &'static str {
    match mode {
        TransportMode::Train => "var(--mode-train)",
        TransportMode::Plane => "var(--mode-plane)",
        TransportMode::CarDriver => "var(--mode-car-driver)",
        TransportMode::CarPassenger => "var(--mode-car-passenger)",
        TransportMode::Bus => "var(--mode-bus)",
        TransportMode::Ferry => "var(--mode-ferry)",
        TransportMode::Walking => "var(--mode-walking)",
        TransportMode::Waiting => "var(--mode-waiting)",
        TransportMode::AirportSecurity => "var(--mode-airport-security)",
        TransportMode::Transfer => "var(--mode-transfer)",
        TransportMode::Other => "var(--mode-other)",
    }
}

pub const PALETTE: [&str; 8] = [
    "var(--accent)",
    "var(--good)",
    "var(--warn)",
    "var(--bad)",
    "var(--mode-ferry)",
    "var(--mode-car-driver)",
    "var(--mode-airport-security)",
    "var(--mode-transfer)",
];

fn lerp(v: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
    if (b - a).abs() < 1e-9 {
        return (c + d) / 2.0;
    }
    c + (v - a) / (b - a) * (d - c)
}

// ---------------------------------------------------------------------------------------
// Stacked horizontal bar: monetary / time / risk cost per itinerary.
// ---------------------------------------------------------------------------------------

#[derive(Clone)]
pub struct StackedBarItem {
    pub label: String,
    pub monetary: f64,
    pub time_cost: f64,
    pub risk_cost: f64,
    pub is_optimal: bool,
}

#[component]
pub fn StackedBarChart(items: Vec<StackedBarItem>) -> impl IntoView {
    if items.is_empty() {
        return view! { <div class="empty-state">"No itineraries to chart yet."</div> }.into_any();
    }

    let max_total = items
        .iter()
        .map(|i| i.monetary + i.time_cost + i.risk_cost)
        .fold(1.0_f64, f64::max)
        .max(1.0);
    let row_h = 26.0;
    let gap = 12.0;
    let left_pad = 150.0;
    let chart_w = 380.0;
    let right_pad = 70.0;
    let height = items.len() as f64 * (row_h + gap) + gap;
    let width = left_pad + chart_w + right_pad;

    let rows = items
        .into_iter()
        .enumerate()
        .map(|(i, item)| {
            let y = gap + i as f64 * (row_h + gap);
            let m_w = (item.monetary / max_total * chart_w).max(0.0);
            let t_w = (item.time_cost / max_total * chart_w).max(0.0);
            let r_w = (item.risk_cost / max_total * chart_w).max(0.0);
            let x_t = left_pad + m_w;
            let x_r = x_t + t_w;
            let total = item.monetary + item.time_cost + item.risk_cost;
            let weight = if item.is_optimal { "700" } else { "400" };
            view! {
                <g>
                    <text x=left_pad - 8.0 y=y + row_h / 2.0 + 4.0 text-anchor="end" font-size="11" class="muted-text">
                        {item.label.clone()}
                    </text>
                    <rect x=left_pad y=y width=m_w height=row_h fill="var(--accent)" rx="2">
                        <title>{format!("Monetary cost: €{:.2}", item.monetary)}</title>
                    </rect>
                    <rect x=x_t y=y width=t_w height=row_h fill="var(--warn)" rx="2">
                        <title>{format!("Time cost: €{:.2}", item.time_cost)}</title>
                    </rect>
                    <rect x=x_r y=y width=r_w height=row_h fill="var(--bad)" rx="2">
                        <title>{format!("Risk cost: €{:.2}", item.risk_cost)}</title>
                    </rect>
                    <text x=x_r + r_w + 8.0 y=y + row_h / 2.0 + 4.0 font-size="11" font-weight=weight>
                        {format!("€{total:.0}")}
                    </text>
                </g>
            }
        })
        .collect::<Vec<_>>();

    view! {
        <div>
            <div class="legend">
                <span><span class="swatch" style="background:var(--accent);"></span>"Monetary"</span>
                <span><span class="swatch" style="background:var(--warn);"></span>"Time (λ·weighted hours)"</span>
                <span><span class="swatch" style="background:var(--bad);"></span>"Connection risk"</span>
            </div>
            <svg class="viz" viewBox=format!("0 0 {width} {height}")>{rows}</svg>
        </div>
    }
    .into_any()
}

// ---------------------------------------------------------------------------------------
// Scatter plot (duration vs cost), optionally with a Pareto frontier overlay.
// ---------------------------------------------------------------------------------------

#[derive(Clone)]
pub struct ScatterPoint {
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub is_optimal: bool,
    pub on_frontier: bool,
}

#[component]
pub fn ScatterChart(
    points: Vec<ScatterPoint>,
    x_label: &'static str,
    y_label: &'static str,
) -> impl IntoView {
    if points.is_empty() {
        return view! { <div class="empty-state">"No itineraries to chart yet."</div> }.into_any();
    }

    let width = 480.0;
    let height = 300.0;
    let pad_left = 55.0;
    let pad_bottom = 40.0;
    let pad_top = 16.0;
    let pad_right = 16.0;

    let x_min = 0.0_f64;
    let x_max = points.iter().map(|p| p.x).fold(0.0_f64, f64::max).max(1.0) * 1.15;
    let y_min = 0.0_f64;
    let y_max = points.iter().map(|p| p.y).fold(0.0_f64, f64::max).max(1.0) * 1.15;

    let sx = move |x: f64| lerp(x, x_min, x_max, pad_left, width - pad_right);
    let sy = move |y: f64| lerp(y, y_min, y_max, height - pad_bottom, pad_top);

    let mut frontier: Vec<&ScatterPoint> = points.iter().filter(|p| p.on_frontier).collect();
    frontier.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
    let frontier_path = if frontier.len() > 1 {
        let mut d = format!("M {} {}", sx(frontier[0].x), sy(frontier[0].y));
        for p in &frontier[1..] {
            d.push_str(&format!(" L {} {}", sx(p.x), sy(p.y)));
        }
        Some(d)
    } else {
        None
    };

    let dots = points
        .iter()
        .map(|p| {
            let cx = sx(p.x);
            let cy = sy(p.y);
            let (fill, r) = if p.is_optimal {
                ("var(--good)", 6.0)
            } else if p.on_frontier {
                ("var(--accent)", 5.0)
            } else {
                ("var(--text-muted)", 4.0)
            };
            let label = p.label.clone();
            let title = format!("{label}\n{x_label}: {:.2}\n{y_label}: {:.2}", p.x, p.y);
            view! {
                <g>
                    <circle cx=cx cy=cy r=r fill=fill stroke="var(--bg-elevated)" stroke-width="1.5">
                        <title>{title}</title>
                    </circle>
                    <text x=cx + 8.0 y=cy - 8.0 font-size="10" class="muted-text">{label}</text>
                </g>
            }
        })
        .collect::<Vec<_>>();

    view! {
        <svg class="viz" viewBox=format!("0 0 {width} {height}")>
            <line class="axis-line" x1=pad_left y1=height - pad_bottom x2=width - pad_right y2=height - pad_bottom stroke-width="1" />
            <line class="axis-line" x1=pad_left y1=pad_top x2=pad_left y2=height - pad_bottom stroke-width="1" />
            <text x=(width) / 2.0 y=height - 6.0 font-size="11" text-anchor="middle" class="muted-text">{x_label}</text>
            <text x=14.0 y=height / 2.0 font-size="11" text-anchor="middle" class="muted-text" transform=format!("rotate(-90 14 {})", height / 2.0)>
                {y_label}
            </text>
            {frontier_path.map(|d| view! {
                <path d=d fill="none" stroke="var(--accent)" stroke-width="1.5" stroke-dasharray="4 3" />
            })}
            {dots}
        </svg>
    }
    .into_any()
}

// ---------------------------------------------------------------------------------------
// Sensitivity chart: generalized cost as a function of lambda, one line per itinerary.
// ---------------------------------------------------------------------------------------

#[derive(Clone)]
pub struct SensitivityLine {
    pub label: String,
    pub intercept: f64,
    pub slope: f64,
    pub color: String,
    pub envelope_ranges: Vec<(f64, f64)>,
}

#[component]
pub fn SensitivityChart(
    lines: Vec<SensitivityLine>,
    lambda_max: f64,
    current_lambda: f64,
) -> impl IntoView {
    if lines.is_empty() {
        return view! { <div class="empty-state">"No itineraries to chart yet."</div> }.into_any();
    }

    let width = 560.0;
    let height = 300.0;
    let pad_left = 60.0;
    let pad_bottom = 36.0;
    let pad_top = 16.0;
    let pad_right = 16.0;
    let lambda_max = lambda_max.max(1.0);

    let eval = |intercept: f64, slope: f64, x: f64| intercept + slope * x;
    let y_max = lines
        .iter()
        .map(|l| eval(l.intercept, l.slope, lambda_max).max(l.intercept))
        .fold(1.0_f64, f64::max)
        * 1.1;

    let sx = move |x: f64| lerp(x, 0.0, lambda_max, pad_left, width - pad_right);
    let sy = move |y: f64| lerp(y, 0.0, y_max, height - pad_bottom, pad_top);

    let lines_view = lines
        .iter()
        .map(|line| {
            let x0 = 0.0;
            let x1 = lambda_max;
            let y0 = eval(line.intercept, line.slope, x0);
            let y1 = eval(line.intercept, line.slope, x1);
            let color = line.color.clone();
            let thick_segments = line
                .envelope_ranges
                .iter()
                .map(|&(a, b)| {
                    let ya = eval(line.intercept, line.slope, a);
                    let yb = eval(line.intercept, line.slope, b);
                    view! {
                        <line x1=sx(a) y1=sy(ya) x2=sx(b) y2=sy(yb) stroke=color.clone() stroke-width="4" stroke-linecap="round" />
                    }
                })
                .collect::<Vec<_>>();
            view! {
                <g>
                    <line x1=sx(x0) y1=sy(y0) x2=sx(x1) y2=sy(y1) stroke=line.color.clone() stroke-width="1.5" opacity="0.5" />
                    {thick_segments}
                    <text x=sx(x1) - 4.0 y=sy(y1) - 6.0 font-size="10" fill=line.color.clone() text-anchor="end">
                        {line.label.clone()}
                    </text>
                </g>
            }
        })
        .collect::<Vec<_>>();

    let marker_x = sx(current_lambda.clamp(0.0, lambda_max));

    view! {
        <svg class="viz" viewBox=format!("0 0 {width} {height}")>
            <line class="axis-line" x1=pad_left y1=height - pad_bottom x2=width - pad_right y2=height - pad_bottom stroke-width="1" />
            <line class="axis-line" x1=pad_left y1=pad_top x2=pad_left y2=height - pad_bottom stroke-width="1" />
            <text x=(width) / 2.0 y=height - 4.0 font-size="11" text-anchor="middle" class="muted-text">
                "Value of time λ (€/h)"
            </text>
            <line x1=marker_x y1=pad_top x2=marker_x y2=height - pad_bottom stroke="var(--text-muted)" stroke-width="1" stroke-dasharray="3 3" />
            <text x=marker_x + 4.0 y=pad_top + 10.0 font-size="10" class="muted-text">{format!("λ={current_lambda:.0}")}</text>
            {lines_view}
        </svg>
    }
    .into_any()
}

// ---------------------------------------------------------------------------------------
// Timeline: one row of horizontal bars, one per segment, colored by mode.
// ---------------------------------------------------------------------------------------

#[derive(Clone)]
pub struct TimelineSegment {
    pub label: String,
    pub mode: TransportMode,
    pub start_hours: f64,
    pub duration_hours: f64,
}

#[component]
pub fn TimelineChart(segments: Vec<TimelineSegment>) -> impl IntoView {
    if segments.is_empty() {
        return view! { <div class="empty-state">"No segments yet."</div> }.into_any();
    }

    let total = segments
        .iter()
        .map(|s| s.start_hours + s.duration_hours)
        .fold(0.0_f64, f64::max)
        .max(0.1);
    let width = 640.0;
    let height = 70.0;
    let bar_y = 16.0;
    let bar_h = 32.0;

    let bars = segments
        .iter()
        .map(|seg| {
            let x = seg.start_hours / total * width;
            let w = (seg.duration_hours / total * width).max(1.5);
            let color = mode_color(seg.mode);
            let title = format!(
                "{} ({})\n{:.2}h",
                seg.label,
                seg.mode.label(),
                seg.duration_hours
            );
            view! {
                <g>
                    <rect x=x y=bar_y width=w height=bar_h fill=color rx="3">
                        <title>{title}</title>
                    </rect>
                </g>
            }
        })
        .collect::<Vec<_>>();

    let used_modes: Vec<TransportMode> = {
        let mut modes = Vec::new();
        for seg in &segments {
            if !modes.contains(&seg.mode) {
                modes.push(seg.mode);
            }
        }
        modes
    };

    view! {
        <div>
            <svg class="viz" viewBox=format!("0 0 {width} {height}")>{bars}</svg>
            <div class="legend">
                {used_modes
                    .into_iter()
                    .map(|mode| {
                        view! {
                            <span>
                                <span class="swatch" style=format!("background:{};", mode_color(mode))></span>
                                {mode.label()}
                            </span>
                        }
                    })
                    .collect::<Vec<_>>()}
            </div>
        </div>
    }
    .into_any()
}
