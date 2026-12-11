use std::cmp::Ordering;

fn numeric_order(a: &f64, b: &f64) -> Ordering {
    if a < b {
        return Ordering::Less;
    }
    if a > b {
        return Ordering::Greater;
    }
    // Equal finite values, including signed zero, keep their input order.
    // Place any NaN after the numeric values to define the order for all f64s.
    a.is_nan().cmp(&b.is_nan())
}

pub fn median_level(levels: &[f64], from: i64) -> f64 {
    let start = from.max(0);
    if start >= levels.len() as i64 {
        return 0.0;
    }
    let start = start as usize;
    let mut sorted = levels[start..].to_vec();
    sorted.sort_by(numeric_order);
    sorted[sorted.len() / 2]
}
