#[derive(Clone, Copy)]
pub struct Stats {
    pub dev: i64,
    pub blocks: f64,
    pub bfree: f64,
    pub bavail: f64,
    pub bsize: f64,
}
pub struct Volume {
    pub free: f64,
    pub total: f64,
}

pub fn volume(dev: i64, stat: Stats) -> Option<Volume> {
    if dev != stat.dev {
        return None;
    }
    let total = (stat.blocks - stat.bfree + stat.bavail) * stat.bsize;
    if total > 0.0 {
        return Some(Volume {
            free: stat.bavail * stat.bsize,
            total,
        });
    }
    None
}

pub fn basename(path: &str) -> String {
    let span = base_span(path, 0, path.len());
    path[span.start..span.end].to_owned()
}

pub struct Probe {
    pub path: String,
    pub info: String,
    pub dev: Option<i64>,
    pub stat: Option<Stats>,
}
pub struct Disk {
    pub name: String,
    pub free: f64,
    pub total: f64,
}
fn discover(
    os: &str,
    output: &str,
    system: &str,
    labels: &Vec<String>,
    targets: &Vec<String>,
    probes: &Vec<Probe>,
) -> Vec<DiskEntry> {
    if os == "win32" {
        return discover_windows(output);
    }
    if os == "linux" {
        let mut bases = Vec::new();
        for target in targets {
            bases.push(basename(target));
        }
        return discover_linux(output, labels, &bases);
    }
    let mut entries = Vec::new();
    if os == "darwin" {
        for line in output.lines() {
            let Some(path) = mac_df_mount(line) else {
                continue;
            };
            if !mac_wanted(&path) {
                continue;
            }
            for p in probes {
                if p.path != path {
                    continue;
                }
                if mac_keep(&path, &p.info) {
                    entries.push(DiskEntry {
                        name: mac_name(&path, &p.info, system),
                        path,
                    });
                }
                break;
            }
        }
    }
    entries
}
pub fn read_disks(
    os: &str,
    output: &str,
    system: &str,
    labels: &Vec<String>,
    targets: &Vec<String>,
    probes: &Vec<Probe>,
) -> Vec<Disk> {
    let entries = discover(os, output, system, labels, targets, probes);
    let mut disks = Vec::new();
    for entry in &entries {
        for p in probes {
            if p.path != entry.path {
                continue;
            }
            if let (Some(dev), Some(stat)) = (p.dev, p.stat) {
                if let Some(v) = volume(dev, stat) {
                    disks.push(Disk {
                        name: entry.name.clone(),
                        free: v.free,
                        total: v.total,
                    });
                }
            }
            break;
        }
    }
    disks
}
