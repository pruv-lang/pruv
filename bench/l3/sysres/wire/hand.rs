use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::fmt::Write;

pub struct Gpu {
    pub name: String,
    pub vendor: String,
    pub busy_percent: Option<f64>,
    pub memory_used: Option<i64>,
    pub memory_total: Option<i64>,
    pub unified: bool,
}
pub struct Device {
    pub name: String,
    pub vendor: String,
    pub memory_total: Option<i64>,
    pub unified: bool,
}
pub struct Slot {
    pub slot: i64,
    pub busy_percent: Option<f64>,
    pub memory_used: Option<i64>,
}
pub struct Hardware {
    pub platform: String,
    pub cpu_cores: i64,
    pub memory_total: i64,
    pub devices: Vec<Device>,
    pub tag: String,
}
pub struct Disk {
    pub name: String,
    pub free: i64,
    pub total: i64,
}
pub struct Waiting {
    pub session_id: String,
    pub title: String,
}
pub struct Leftovers {
    pub count: i64,
    pub memory: i64,
}
pub struct Row {
    pub kind: String,
    pub title: String,
    pub session_id: Option<String>,
    pub delegation_id: Option<String>,
    pub provider: Option<String>,
    pub base_url: Option<String>,
    pub running: Option<bool>,
    pub process_count: i64,
    pub cpu_percent: Option<f64>,
    pub memory: Option<i64>,
    pub gpu_percent: Option<f64>,
    pub gpu_memory: Option<i64>,
    pub model_size: Option<i64>,
}
pub struct Usage {
    pub at: i64,
    pub cpu_percent: Option<f64>,
    pub memory_used: i64,
    pub memory_pressure: Option<String>,
    pub gpu_known: bool,
    pub disk_free: Option<i64>,
    pub disk_total: Option<i64>,
    pub disks: Option<Vec<Disk>>,
    pub rows: Option<Vec<Row>>,
    pub memory_waiting: Option<Vec<Waiting>>,
    pub leftovers: Option<Leftovers>,
}
pub struct Summary {
    pub platform: String,
    pub cpu_cores: i64,
    pub memory_total: i64,
    pub gpus: Vec<Gpu>,
}
pub enum Fields {
    Full(Summary, Option<String>),
    Update(String, Vec<Slot>),
}
pub struct Reply {
    pub usage: Usage,
    pub fields: Fields,
}
struct Key {
    index: usize,
    json: String,
}

fn hex_digit(n: u8) -> char {
    if n < 10 {
        (48 + n) as char
    } else {
        (87 + n) as char
    }
}

fn quote(mut out: String, text: &str) -> String {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => {
                out.push_str("\\u00");
                out.push(hex_digit(c as u8 / 16));
                out.push(hex_digit(c as u8 % 16));
            }
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn device_key(gpu: &Gpu) -> String {
    let mut out = quote(String::from("{\"name\":"), &gpu.name);
    out.push_str(",\"vendor\":");
    out = quote(out, &gpu.vendor);
    out.push_str(",\"memoryTotal\":");
    match gpu.memory_total {
        Some(n) => write!(&mut out, "{n}").unwrap(),
        None => out.push_str("null"),
    }
    out.push_str(if gpu.unified {
        ",\"unified\":true}"
    } else {
        ",\"unified\":false}"
    });
    out
}

// Sort supplementary scalars before U+E000..U+FFFF as JavaScript does.
fn byte_rank(b: u8) -> u8 {
    if b == 238 || b == 239 {
        b + 8
    } else {
        b
    }
}
fn compare(a: &Key, b: &Key) -> Ordering {
    for i in 0..a.json.len().min(b.json.len()) {
        let x = byte_rank(a.json.as_bytes()[i]);
        let y = byte_rank(b.json.as_bytes()[i]);
        if x < y {
            return Ordering::Less;
        }
        if x > y {
            return Ordering::Greater;
        }
    }
    a.json.len().cmp(&b.json.len())
}

fn digest(text: &str) -> String {
    let hash = Sha256::digest(text.as_bytes());
    let mut out = String::with_capacity(64);
    for byte in hash {
        out.push(hex_digit(byte / 16));
        out.push(hex_digit(byte % 16));
    }
    out
}

fn measurement(gpu: &Gpu, slot: usize) -> Slot {
    Slot {
        slot: slot as i64,
        busy_percent: gpu.busy_percent,
        memory_used: gpu.memory_used,
    }
}

fn refresh(state: &mut Hardware, summary: &Summary) -> Vec<Slot> {
    let mut keys = Vec::with_capacity(summary.gpus.len());
    let mut slots = Vec::with_capacity(summary.gpus.len());
    for (index, gpu) in summary.gpus.iter().enumerate() {
        keys.push(Key {
            index,
            json: device_key(gpu),
        });
        slots.push(measurement(gpu, 0));
    }
    keys.sort_by(compare);
    let mut text = quote(String::from("["), &summary.platform);
    write!(
        &mut text,
        ",{},{},[",
        summary.cpu_cores, summary.memory_total
    )
    .unwrap();
    state.devices.clear();
    for (slot, item) in keys.iter().enumerate() {
        if slot != 0 {
            text.push(',');
        }
        text = quote(text, &item.json);
        let gpu = &summary.gpus[item.index];
        state.devices.push(Device {
            name: gpu.name.clone(),
            vendor: gpu.vendor.clone(),
            memory_total: gpu.memory_total,
            unified: gpu.unified,
        });
        if let Some(row) = slots.get_mut(item.index) {
            row.slot = slot as i64;
        }
    }
    text.push_str("]]");
    state.tag = digest(&text);
    state.platform = summary.platform.clone();
    state.cpu_cores = summary.cpu_cores;
    state.memory_total = summary.memory_total;
    slots
}

fn slots_for(state: &Hardware, summary: &Summary) -> Option<Vec<Slot>> {
    if state.tag.is_empty()
        || state.platform != summary.platform
        || state.cpu_cores != summary.cpu_cores
        || state.memory_total != summary.memory_total
        || state.devices.len() != summary.gpus.len()
    {
        return None;
    }
    let mut used = vec![false; state.devices.len()];
    let mut slots = Vec::with_capacity(summary.gpus.len());
    for gpu in &summary.gpus {
        let mut found = false;
        for (slot, device) in state.devices.iter().enumerate() {
            if !used[slot]
                && device.name == gpu.name
                && device.vendor == gpu.vendor
                && device.memory_total == gpu.memory_total
                && device.unified == gpu.unified
            {
                used[slot] = true;
                slots.push(measurement(gpu, slot));
                found = true;
                break;
            }
        }
        if !found {
            return None;
        }
    }
    Some(slots)
}

pub fn for_peer(
    state: &mut Hardware,
    summary: Summary,
    usage: Usage,
    known: &Option<String>,
) -> Reply {
    if let Some(tag) = known {
        let slots = match slots_for(state, &summary) {
            Some(slots) => slots,
            None => refresh(state, &summary),
        };
        if *tag == state.tag {
            return Reply {
                usage,
                fields: Fields::Update(state.tag.clone(), slots),
            };
        }
        return Reply {
            usage,
            fields: Fields::Full(summary, Some(state.tag.clone())),
        };
    }
    Reply {
        usage,
        fields: Fields::Full(summary, None),
    }
}

pub fn empty_cache() -> Hardware {
    Hardware {
        platform: String::new(),
        cpu_cores: 0,
        memory_total: 0,
        devices: Vec::new(),
        tag: String::new(),
    }
}
