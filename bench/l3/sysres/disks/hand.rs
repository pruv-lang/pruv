pub struct Stats { pub dev: i64, pub blocks: f64, pub bfree: f64, pub bavail: f64, pub bsize: f64 }
pub struct Volume { pub free: f64, pub total: f64 }

pub fn volume(dev: i64, stat: Stats) -> Option<Volume> {
    if dev != stat.dev { return None; }
    let total = (stat.blocks - stat.bfree + stat.bavail) * stat.bsize;
    if total > 0.0 { return Some(Volume { free: stat.bavail * stat.bsize, total }); }
    None
}

pub fn mac_entry(line: &str, info: &str, system: &str) -> Option<DiskEntry> {
    let path = mac_df_mount(line)?;
    if !mac_wanted(&path) || !mac_keep(&path, info) { return None; }
    Some(DiskEntry { name: mac_name(&path, info, system), path })
}

pub fn basename(path: &str) -> String {
    let span=base_span(path,0,path.len());
    path[span.start..span.end].to_owned()
}
