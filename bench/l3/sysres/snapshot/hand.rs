pub use cards::Card;

pub struct Capture {
    pub arm: bool,
    pub ioreg: Option<String>,
    pub usage: Option<String>,
    pub inventory: Option<String>,
    pub counters: Option<String>,
    pub registry: Option<String>,
}
pub struct Cold {
    pub state: Sampler,
    pub calls: Vec<Command>,
}

fn real(n: Option<i64>) -> Option<f64> {
    n.map(|x| x as f64)
}
fn devices(rows: &[cards::GpuSample]) -> Vec<GpuSample> {
    let mut out = Vec::new();
    for r in rows {
        out.push(GpuSample {
            name: r.name.clone(),
            vendor: r.vendor.clone(),
            busy: real(r.busy),
            used: real(r.used),
            total: real(r.total),
            unified: r.unified,
        });
    }
    out
}
fn adapters(rows: &[cim::GpuSample]) -> Vec<GpuSample> {
    let mut out = Vec::new();
    for r in rows {
        out.push(GpuSample {
            name: r.name.clone(),
            vendor: r.vendor.clone(),
            busy: r.busy_percent,
            used: r.memory_used,
            total: r.memory_total,
            unified: r.unified,
        });
    }
    out
}
fn request(calls: &mut Vec<Command>, kind: &str, platform: &str, shell: &str) {
    if let Some(cmd) = command(kind, platform, shell, "", 0) {
        calls.push(cmd);
    }
}
pub fn cold(mut obs: Observation, raw: &Capture, sysfs: Vec<Card>, shell: &str) -> Cold {
    let mut calls = Vec::new();
    if obs.platform == "darwin" && raw.arm {
        request(&mut calls, "apple", &obs.platform, shell);
        if let Some(text) = &raw.ioreg {
            obs.apple = devices(&cards::apple_gpus(text, raw.arm));
        }
    } else if obs.platform == "win32" || obs.platform == "linux" {
        request(&mut calls, "usage", &obs.platform, shell);
        if let Some(usage) = &raw.usage {
            request(&mut calls, "devices", &obs.platform, shell);
            obs.nvidia = devices(&cards::nvidia_gpus(
                usage,
                raw.inventory.as_deref().unwrap_or(""),
            ));
        }
        if obs.platform == "linux" {
            obs.amd = devices(&cards::amd_gpus(sysfs).gpus);
        } else {
            request(&mut calls, "counters", &obs.platform, shell);
            request(&mut calls, "inventory", &obs.platform, shell);
            let skip = !obs.nvidia.is_empty();
            let read = cim::windows_gpu(raw.counters.as_deref(), raw.registry.as_deref(), skip);
            if skip {
                obs.windows_without_nvidia = adapters(&read.gpus);
            } else {
                obs.windows = adapters(&read.gpus);
            }
        }
    }
    let mut state = new_sampler();
    sample(&mut state, &obs);
    Cold { state, calls }
}
