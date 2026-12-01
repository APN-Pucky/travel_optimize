//! Small, shared display-formatting helpers.

pub fn eur(value: f64) -> String {
    format!("€{:.2}", value)
}

pub fn eur_signed(value: f64) -> String {
    if value >= 0.0 {
        format!("+€{:.2}", value)
    } else {
        format!("-€{:.2}", value.abs())
    }
}

pub fn hours(value: f64) -> String {
    let total_minutes = (value * 60.0).round() as i64;
    let h = total_minutes / 60;
    let m = (total_minutes % 60).abs();
    if h == 0 {
        format!("{m}m")
    } else if m == 0 {
        format!("{h}h")
    } else {
        format!("{h}h {m}m")
    }
}

pub fn number(value: f64, decimals: usize) -> String {
    format!("{value:.decimals$}")
}
