fn ecma_space(c: i64) -> bool {
    return (c >= 9 && c <= 13)
        || c == 32
        || c == 160
        || c == 5760
        || (c >= 8192 && c <= 8202)
        || c == 8232
        || c == 8233
        || c == 8239
        || c == 8287
        || c == 12288
        || c == 65279;
}

fn digit_value(c: i64) -> i64 {
    if c >= 48 && c <= 57 {
        return c - 48;
    }
    if c >= 65 && c <= 70 {
        return c - 55;
    }
    if c >= 97 && c <= 102 {
        return c - 87;
    }
    return -1;
}

fn prefix_radix(c: i64) -> i64 {
    if c == 120 || c == 88 {
        return 16;
    }
    if c == 111 || c == 79 {
        return 8;
    }
    if c == 98 || c == 66 {
        return 2;
    }
    return 10;
}

fn parse_low_word(text: &str) -> Option<i64> {
    let mut started = false;
    let mut negative = false;
    let mut allow_prefix = false;
    let mut has_digit = false;
    let mut trailing = false;
    let mut radix: i64 = 10;
    let mut word: i64 = 0;
    for ch in text.chars() {
        let c = ch as i64;
        if ecma_space(c) {
            if started {
                trailing = true;
            }
            continue;
        }
        if trailing {
            return None;
        }
        if !started {
            started = true;
            if c == 45 || c == 43 {
                negative = c == 45;
                continue;
            }
            if c == 48 {
                allow_prefix = true;
                has_digit = true;
                continue;
            }
        }
        if allow_prefix {
            allow_prefix = false;
            radix = prefix_radix(c);
            if radix != 10 {
                has_digit = false;
                continue;
            }
        }
        let digit = digit_value(c);
        if digit < 0 || digit >= radix {
            return None;
        }
        has_digit = true;
        word = word.wrapping_mul(radix).wrapping_add(digit);
    }
    if started && !has_digit {
        return None;
    }
    if negative {
        word = word.wrapping_mul(-1);
    }
    return Some(word);
}

// Compare the same 64 LUID bits directly in registry and counter records.
use std::collections::HashMap;
struct Device {
    vendor: f64,
    total: f64,
    name: String,
}
struct Engine {
    luid: i64,
    label: String,
    busy: f64,
}
struct Totals {
    engines: Vec<Engine>,
    memory: Option<f64>,
}
struct Groups {
    index: HashMap<i64, Totals>,
    order: Vec<i64>,
}
pub struct GpuSample {
    pub name: String,
    pub vendor: String,
    pub busy_percent: Option<f64>,
    pub memory_used: Option<f64>,
    pub memory_total: Option<f64>,
    pub unified: bool,
}
pub struct WindowsGpuApp {
    pub pid: i64,
    pub busy_percent: Option<f64>,
    pub memory: Option<f64>,
}
pub struct WindowsGpuRead {
    pub gpus: Vec<GpuSample>,
    pub apps: Vec<WindowsGpuApp>,
}

fn cell_end(line: &str, start: usize) -> usize {
    line.as_bytes()[start..]
        .iter()
        .position(|&b| b == b';')
        .map_or(line.len(), |i| start + i)
}

fn number(text: &str) -> Option<f64> {
    let t = text.trim();
    if t.is_empty() {
        return Some(0.0);
    }
    if let Ok(x) = t.parse::<f64>() {
        if x.is_finite() {
            return Some(x);
        }
    }
    None
}

fn hardware(output: &str) -> HashMap<i64, Device> {
    let mut devices = HashMap::new();
    for row in output.lines() {
        let line = row.trim();
        if !line.starts_with("D;") {
            continue;
        }
        let end = cell_end(line, 2);
        let raw = line[2..end].trim();
        if raw.is_empty() {
            continue;
        }
        if let Some(id) = parse_low_word(raw) {
            let mut vendor = 0.0;
            let mut total = 0.0;
            let mut name = String::new();
            if end < line.len() {
                let mid = cell_end(line, end + 1);
                if let Some(x) = number(&line[end + 1..mid]) {
                    vendor = x;
                }
                if mid < line.len() {
                    let last = cell_end(line, mid + 1);
                    if let Some(x) = number(&line[mid + 1..last]) {
                        total = x;
                    }
                    if last < line.len() {
                        name = line[last + 1..].trim().to_owned();
                    }
                }
            }
            devices.insert(
                id,
                Device {
                    vendor,
                    total,
                    name,
                },
            );
        }
    }
    devices
}

fn digits(name: &str, at: usize, radix: i64) -> usize {
    let mut i = at;
    while i < name.len() {
        let d = digit_value(name.as_bytes()[i] as i64);
        if d < 0 || d >= radix {
            break;
        }
        i += 1;
    }
    i
}

fn hex(name: &str, lo: usize, hi: usize) -> i64 {
    let mut value: i64 = 0;
    for i in lo..hi {
        value = value
            .wrapping_mul(16)
            .wrapping_add(digit_value(name.as_bytes()[i] as i64));
    }
    value
}

fn luid(name: &str) -> Option<i64> {
    if let Some(at) = name.find("luid_0x") {
        let hi = at + 7;
        let end = digits(name, hi, 16);
        if end == hi || end - hi > 8 || !name[end..].starts_with("_0x") {
            return None;
        }
        let lo = end + 3;
        let stop = digits(name, lo, 16);
        if stop == lo || stop - lo > 8 || (stop < name.len() && name.as_bytes()[stop] != b'_') {
            return None;
        }
        return Some(hex(name, hi, end).wrapping_mul(4294967296) | hex(name, lo, stop));
    }
    None
}

fn pid(name: &str) -> Option<i64> {
    if let Some(at) = name.find("pid_") {
        if at > 0 && name.as_bytes()[at - 1] != b'_' {
            return None;
        }
        let start = at + 4;
        let end = digits(name, start, 10);
        if end > start && end < name.len() && name.as_bytes()[end] == b'_' {
            return name[start..end].parse().ok();
        }
    }
    None
}

fn engine(name: &str) -> &str {
    if let Some(tag) = name.find("engtype_") {
        let kind = &name[tag + 8..];
        if kind.is_empty() {
            return "";
        }
        if let Some(at) = name.find("phys_") {
            let mid = digits(name, at + 5, 10);
            if mid > at + 5 && name[mid..].starts_with("_eng_") {
                let end = digits(name, mid + 5, 10);
                if end > mid + 5 {
                    return &name[at..end];
                }
            }
        }
        return kind.trim();
    }
    ""
}

fn add(totals: &mut Totals, adapter: i64, label: &str, value: f64) {
    if label.is_empty() {
        let mut sum = value;
        if let Some(old) = totals.memory {
            sum += old;
        }
        totals.memory = Some(sum);
        return;
    }
    for index in 0..totals.engines.len() {
        if let Some(item) = totals.engines.get_mut(index) {
            if item.luid == adapter && item.label == label {
                item.busy += value;
                return;
            }
        }
    }
    if totals.engines.len() < 2097152 {
        totals.engines.push(Engine {
            luid: adapter,
            label: label.to_owned(),
            busy: value,
        });
    }
}

fn update(groups: &mut Groups, key: i64, adapter: i64, label: &str, value: f64) {
    match groups.index.get_mut(&key) {
        Some(row) => add(row, adapter, label, value),
        None => {
            let mut row = Totals {
                engines: Vec::new(),
                memory: None,
            };
            add(&mut row, adapter, label, value);
            groups.index.insert(key, row);
            groups.order.push(key);
        }
    }
}

fn busiest(row: &Totals) -> Option<f64> {
    if row.engines.is_empty() {
        return None;
    }
    let mut peak = 0.0;
    for item in &row.engines {
        if item.busy > peak {
            peak = item.busy;
        }
    }
    if peak > 100.0 {
        peak = 100.0;
    }
    Some((peak * 10.0).round() / 10.0)
}

fn counters(output: &str, adapters: &mut Groups, apps: &mut Groups, engines: bool) {
    for row in output.lines() {
        let line = row.trim();
        if engines {
            if !line.starts_with("E;") {
                continue;
            }
        } else if !line.starts_with("P;") && !line.starts_with("M;") {
            continue;
        }
        let end = cell_end(line, 2);
        if end == line.len() {
            continue;
        }
        let stop = cell_end(line, end + 1);
        if let Some(value) = number(&line[end + 1..stop]) {
            let name = line[2..end].to_lowercase();
            if let Some(id) = luid(&name) {
                if engines {
                    let label = engine(&name);
                    if label.is_empty() {
                        continue;
                    }
                    update(adapters, id, id, label, value);
                    if let Some(p) = pid(&name) {
                        update(apps, p, id, label, value);
                    }
                } else if line.starts_with("M;") {
                    update(adapters, id, id, "", value);
                } else if let Some(p) = pid(&name) {
                    update(apps, p, id, "", value);
                }
            }
        }
    }
}

fn collect(usage: &str, inventory: &str, skip_nvidia: bool) -> WindowsGpuRead {
    let mut adapters = Groups {
        index: HashMap::new(),
        order: Vec::new(),
    };
    let mut processes = Groups {
        index: HashMap::new(),
        order: Vec::new(),
    };
    counters(usage, &mut adapters, &mut processes, true);
    counters(usage, &mut adapters, &mut processes, false);
    let devices = hardware(inventory);
    let mut gpus = Vec::new();
    let mut apps = Vec::new();
    if adapters.order.is_empty() {
        return WindowsGpuRead { gpus, apps };
    }
    for &id in &adapters.order {
        let mut name = String::new();
        let mut total = None;
        if let Some(device) = devices.get(&id) {
            if skip_nvidia && device.vendor == 4318.0 {
                continue;
            }
            if device.total > 0.0 {
                total = Some(device.total);
            }
            name = device.name.clone();
        }
        if name.is_empty() {
            name = "GPU".to_owned();
        }
        if let Some(row) = adapters.index.get(&id) {
            gpus.push(GpuSample {
                name,
                vendor: "windows".to_owned(),
                busy_percent: busiest(row),
                memory_used: row.memory,
                memory_total: total,
                unified: false,
            });
        }
    }
    for &id in &processes.order {
        if let Some(row) = processes.index.get(&id) {
            let mut memory = None;
            if let Some(x) = row.memory {
                let floor = x.floor();
                let value = if x - floor >= 0.5 { floor + 1.0 } else { floor };
                memory = Some(if value == 0.0 {
                    value.copysign(x)
                } else {
                    value
                });
            }
            apps.push(WindowsGpuApp {
                pid: id,
                busy_percent: busiest(row),
                memory,
            });
        }
    }
    WindowsGpuRead { gpus, apps }
}

pub fn windows_gpu(
    usage: Option<&str>,
    inventory: Option<&str>,
    skip_nvidia: bool,
) -> WindowsGpuRead {
    if let Some(counters_text) = usage {
        if counters_text.len() <= 2097152 {
            if let Some(devices_text) = inventory {
                if devices_text.len() <= 2097152 {
                    return collect(counters_text, devices_text, skip_nvidia);
                }
            }
            return collect(counters_text, "", skip_nvidia);
        }
    }
    WindowsGpuRead {
        gpus: Vec::new(),
        apps: Vec::new(),
    }
}
