#[derive(Copy, Clone, PartialEq)]
pub enum Pressure {
    Unknown,
    Normal,
    Warn,
    Critical,
}
#[derive(Copy, Clone)]
pub struct Headroom {
    pub pressure: Pressure,
    pub kernel: Pressure,
    pub limit: f64,
    pub maximum: f64,
}
pub struct Memory {
    pub total: f64,
    pub available: f64,
    pub free: f64,
    pub physical: f64,
    pub swap: Option<f64>,
    pub level: String,
    pub info: String,
    pub psi: String,
}
pub struct Request {
    pub auto: bool,
    pub written: bool,
    pub execution: bool,
    pub message: Option<String>,
    pub continuation: bool,
    pub delivery: bool,
    pub scheduled: bool,
    pub ai: bool,
}

fn reading(text: &str, key: &str, decimal: bool) -> f64 {
    for line in text.lines() {
        if !line.starts_with(key) {
            continue;
        }
        let mut i = key.len();
        if !decimal {
            let begin = i;
            while i < line.len() && matches!(line.as_bytes()[i], b' ' | 9..=13) {
                i += 1;
            }
            if i == begin {
                continue;
            }
        }
        let mut j = i;
        while j < line.len()
            && (line.as_bytes()[j].is_ascii_digit() || decimal && line.as_bytes()[j] == 46)
        {
            j += 1;
        }
        if j > i {
            return line[i..j].parse().unwrap_or(-1.0);
        }
    }
    -1.0
}

pub fn sample(os: &str, m: &Memory) -> Headroom {
    let mut available = m.free;
    let mut kernel = Pressure::Unknown;
    if os == "darwin" {
        available = m.available;
        let code = m.level.trim();
        if code == "1" {
            kernel = Pressure::Normal;
        }
        if code == "2" {
            kernel = Pressure::Warn;
        }
        if code == "4" {
            kernel = Pressure::Critical;
        }
    } else if os == "linux" {
        let kib = reading(&m.info, "MemAvailable:", false);
        available = if kib >= 0.0 && kib.is_finite() {
            kib * 1024.0
        } else {
            m.available
        };
        let full = reading(&m.psi, "full avg10=", true);
        let some = reading(&m.psi, "some avg10=", true);
        if full >= 5.0 {
            kernel = Pressure::Critical;
        } else if full >= 1.0 || some >= 10.0 {
            kernel = Pressure::Warn;
        } else if full >= 0.0 {
            kernel = Pressure::Normal;
        }
    } else if os == "win32" {
        if let Some(swap) = m.swap {
            if swap.is_finite() {
                available = m.physical.min(swap) * 1024.0;
            }
        }
    }
    let normal_mac = os == "darwin" && kernel == Pressure::Normal;
    let floor = 1073741824.0_f64.min(m.total * 0.06);
    let margin = 3221225472.0_f64.min(m.total * 0.2);
    let mut pressure = kernel;
    if !available.is_finite() || available < floor / 2.0 {
        pressure = Pressure::Critical;
    } else if !normal_mac && available < floor + margin && pressure != Pressure::Critical {
        pressure = Pressure::Warn;
    }
    let maximum = 4.0_f64.max((m.total / 4294967296.0).floor());
    let slots = if normal_mac {
        maximum
    } else {
        1.0 + ((available - floor - margin) / 2576980377.6).floor()
    };
    Headroom {
        pressure,
        kernel,
        limit: maximum.min(slots),
        maximum,
    }
}
pub fn direct(r: &Request, via: &str, parent: bool) -> bool {
    if r.message.as_ref().is_some_and(|m| !m.is_empty()) {
        return false;
    }
    !parent
        && !r.auto
        && !r.written
        && !r.execution
        && !r.continuation
        && !r.delivery
        && via != "ai"
        && !(via == "local" && r.scheduled)
        && !(via == "remote" && r.ai)
}
pub fn confirm(first: Headroom, user: bool, count: f64) -> bool {
    if first.kernel == Pressure::Critical
        || (first.kernel == Pressure::Warn && first.pressure != Pressure::Critical)
    {
        return false;
    }
    first.pressure == Pressure::Critical
        || (!user
            && (first.pressure == Pressure::Warn
                || (count >= first.limit && count < first.maximum)))
}
pub fn combine(first: Headroom, next: Headroom) -> Headroom {
    let mut pressure = next.kernel;
    if first.pressure == Pressure::Critical && next.pressure == Pressure::Critical {
        pressure = Pressure::Critical;
    } else if pressure != Pressure::Critical
        && (first.pressure == Pressure::Critical || first.pressure == Pressure::Warn)
        && (next.pressure == Pressure::Critical || next.pressure == Pressure::Warn)
    {
        pressure = Pressure::Warn;
    }
    Headroom {
        pressure,
        kernel: next.kernel,
        limit: first.limit.max(next.limit),
        maximum: next.maximum,
    }
}
pub fn ready(h: Headroom, user: bool, count: f64, closed: bool) -> bool {
    !closed
        && h.pressure != Pressure::Critical
        && (user || (h.pressure != Pressure::Warn && count < h.limit))
}
pub fn admission(
    os: &str,
    m: &Memory,
    next: &Memory,
    r: &Request,
    via: &str,
    parent: bool,
    count: f64,
    closed: bool,
) -> (Headroom, bool, bool, bool) {
    let first = sample(os, m);
    let user = direct(r, via, parent);
    let retry = confirm(first, user, count);
    let h = if retry {
        combine(first, sample(os, next))
    } else {
        first
    };
    (h, user, retry, ready(h, user, count, closed))
}
