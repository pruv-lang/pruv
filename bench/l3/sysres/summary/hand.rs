// Replay one settled request at a time. Keep the latest summary in the sampler.
#[derive(Clone, Copy)]
pub struct Core {
    pub user: f64,
    pub nice: f64,
    pub sys: f64,
    pub idle: f64,
    pub irq: f64,
}
#[derive(Clone, Copy)]
pub struct Fs {
    pub blocks: f64,
    pub bfree: f64,
    pub bavail: f64,
    pub bsize: f64,
}
#[derive(Clone, Copy)]
pub struct Cpu {
    pub idle: f64,
    pub total: f64,
}
#[derive(Clone)]
pub struct GpuSample {
    pub name: String,
    pub vendor: String,
    pub busy: Option<f64>,
    pub used: Option<f64>,
    pub total: Option<f64>,
    pub unified: bool,
}
pub struct Summary {
    pub at: i64,
    pub platform: String,
    pub cpu_percent: Option<f64>,
    pub cpu_cores: i64,
    pub memory_used: f64,
    pub memory_total: f64,
    pub memory_pressure: Option<String>,
    pub gpus: Vec<GpuSample>,
    pub gpu_known: bool,
    pub disk_free: Option<f64>,
    pub disk_total: Option<f64>,
}
pub struct Sampler {
    pub directory: String,
    pub hardware_at: i64,
    pub previous: Option<Cpu>,
    pub last: Option<Summary>,
}
pub fn new_sampler() -> Sampler {
    Sampler {
        directory: String::new(),
        hardware_at: 0,
        previous: None,
        last: None,
    }
}
pub struct Observation {
    pub directory: String,
    pub at: i64,
    pub cached: bool,
    pub resumed: bool,
    pub platform: String,
    pub cores: Vec<Core>,
    pub total: f64,
    pub available: f64,
    pub free: f64,
    pub disk: Option<Fs>,
    pub apple: Vec<GpuSample>,
    pub nvidia: Vec<GpuSample>,
    pub windows: Vec<GpuSample>,
    pub windows_without_nvidia: Vec<GpuSample>,
    pub amd: Vec<GpuSample>,
}

fn cached(state: &Sampler, obs: &Observation) -> bool {
    if obs.resumed || obs.directory != state.directory {
        return false;
    }
    match &state.last {
        Some(last) => obs.cached || last.at > obs.at - 1000,
        None => false,
    }
}
fn fresh_memory(state: &Sampler, obs: &Observation) -> Option<f64> {
    if state.hardware_at <= obs.at - 86400000 {
        return None;
    }
    match &state.last {
        Some(last) if last.cpu_cores == obs.cores.len() as i64 => Some(last.memory_total),
        None if obs.cores.is_empty() => Some(0.),
        _ => None,
    }
}
fn cpu_percent(state: &mut Sampler, cores: &[Core]) -> Option<f64> {
    let mut idle = 0.;
    let mut total = 0.;
    for c in cores {
        idle += c.idle;
        total += c.user + c.nice + c.sys + c.idle + c.irq;
    }
    let previous = state.previous;
    state.previous = Some(Cpu { idle, total });
    let before = previous?;
    if total <= before.total {
        return None;
    }
    let pct = (100. * (1. - (idle - before.idle) / (total - before.total)))
        .max(0.)
        .min(100.);
    Some((pct * 10.).round() / 10.)
}
fn software(name: &str) -> bool {
    name.as_bytes()
        .windows(22)
        .any(|s| s.eq_ignore_ascii_case(b"microsoft basic render"))
}
fn has_real(gpus: &[GpuSample]) -> bool {
    gpus.iter().any(|g| !software(&g.name))
}
fn append(rows: &mut Vec<GpuSample>, gpus: &[GpuSample], skip_software: bool) {
    for gpu in gpus {
        if !skip_software || !software(&gpu.name) {
            rows.push(gpu.clone());
        }
    }
}
fn score(v: Option<f64>) -> f64 {
    v.unwrap_or(-1.)
}
fn bigger(a: &GpuSample, b: &GpuSample) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    if score(a.total) > score(b.total) {
        return Less;
    }
    if score(a.total) < score(b.total) {
        return Greater;
    }
    if score(a.busy) > score(b.busy) {
        return Less;
    }
    if score(a.busy) < score(b.busy) {
        return Greater;
    }
    Equal
}
fn windows(rows: &mut Vec<GpuSample>, nvidia: &[GpuSample], additional: &[GpuSample]) {
    let skip = has_real(nvidia) || has_real(additional);
    append(rows, nvidia, skip);
    append(rows, additional, skip);
}
pub fn sample(state: &mut Sampler, obs: &Observation) {
    if cached(state, obs) {
        return;
    }
    if state.directory != obs.directory {
        state.directory = obs.directory.clone();
    }
    if obs.resumed {
        state.hardware_at = 0;
        state.previous = None;
    }
    let total = match fresh_memory(state, obs) {
        Some(v) => v,
        None => {
            state.hardware_at = obs.at;
            obs.total
        }
    };
    let cpu = cpu_percent(state, &obs.cores);
    let available = if obs.platform == "win32" {
        obs.free
    } else {
        obs.available
    };
    let memory_used = (total - available).max(0.);
    let memory_pressure = if total > 0. && memory_used * 100. >= total * 90. {
        Some("critical".into())
    } else {
        None
    };
    let mut disk_free = None;
    let mut disk_total = None;
    if let Some(s) = obs.disk {
        disk_free = Some(s.bavail * s.bsize);
        disk_total = Some((s.blocks - s.bfree + s.bavail) * s.bsize);
    }
    let mut gpus = Vec::new();
    let platform = match obs.platform.as_str() {
        "darwin" => {
            append(&mut gpus, &obs.apple, false);
            "darwin"
        }
        "linux" => {
            append(&mut gpus, &obs.nvidia, false);
            append(&mut gpus, &obs.amd, false);
            "linux"
        }
        "win32" => {
            if obs.nvidia.is_empty() {
                windows(&mut gpus, &obs.nvidia, &obs.windows);
            } else {
                windows(&mut gpus, &obs.nvidia, &obs.windows_without_nvidia);
            }
            "win32"
        }
        _ => "other",
    };
    gpus.sort_by(bigger);
    state.last = Some(Summary {
        at: obs.at,
        platform: platform.into(),
        cpu_percent: cpu,
        cpu_cores: obs.cores.len() as i64,
        memory_used,
        memory_total: total,
        memory_pressure,
        gpu_known: !gpus.is_empty(),
        gpus,
        disk_free,
        disk_total,
    });
}
