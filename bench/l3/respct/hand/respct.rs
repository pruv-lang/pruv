// Hand Rust of Lair src/logic/resource-percents.ts (edf5b7659): resource summary percents.

pub struct Gpu { pub busy: Option<f64> }

pub struct Summary {
    pub cpu: Option<f64>,
    pub memory_used: f64,
    pub memory_total: f64,
    pub gpu_known: bool,
    pub gpus: Vec<Gpu>,
    pub disk_free: Option<f64>,
    pub disk_total: Option<f64>,
}

#[derive(Debug, PartialEq)]
pub struct Percents { pub cpu: Option<i64>, pub memory: i64, pub gpu: Option<i64>, pub disk: Option<i64> }

// JS Math.max(0, Math.min(100, v)): -0 gives +0 (NaN is a known difference, see README).
pub fn clamp_percent(v: f64) -> f64 {
    if v >= 100.0 { 100.0 } else if v > 0.0 { v } else { 0.0 }
}

pub fn used_percent(used: f64, total: f64) -> f64 {
    if total > 0.0 { clamp_percent(used / total * 100.0) } else { 0.0 }
}

pub fn memory_percent(s: &Summary) -> f64 { used_percent(s.memory_used, s.memory_total) }

pub fn primary_gpu(s: &Summary) -> Option<&Gpu> { if s.gpu_known { s.gpus.first() } else { None } }

pub fn disk_used_percent(free: Option<f64>, total: Option<f64>) -> Option<f64> {
    match (free, total) {
        (Some(free), Some(total)) if !(total <= 0.0) => Some(used_percent(total - free, total)),
        _ => None,
    }
}

// JS Math.round: floor plus one when the fraction is at least 1/2 (ties toward +inf, 0.49999999999999994 -> 0).
fn js_round(x: f64) -> f64 {
    let r = x.floor();
    if x - r >= 0.5 { r + 1.0 } else { r }
}

// The integer cell; the host's values are within +-2^52 (README), and -0 is 0 here.
fn cell(x: f64) -> i64 { js_round(x) as i64 }

pub fn resource_percents(s: &Summary) -> Percents {
    let gpu = primary_gpu(s);
    let disk = disk_used_percent(s.disk_free, s.disk_total);
    Percents {
        cpu: s.cpu.map(cell),
        memory: cell(memory_percent(s)),
        gpu: gpu.and_then(|g| g.busy).map(cell),
        disk: disk.map(cell),
    }
}
