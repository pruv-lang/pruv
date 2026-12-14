pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::json;
    let read = windows_gpu(
        v["usage"].as_str(),
        v["inventory"].as_str(),
        v["skipNvidia"].as_bool().unwrap(),
    );
    let gpus: Vec<_> = read
        .gpus
        .iter()
        .map(|g| {
            json!({
                "name":g.name, "vendor":g.vendor, "busyPercent":g.busy_percent,
                "memoryUsed":g.memory_used, "memoryTotal":g.memory_total, "unified":g.unified
            })
        })
        .collect();
    let apps: Vec<_> = read
        .apps
        .iter()
        .map(|a| {
            json!({
                "pid":a.pid,"busyPercent":a.busy_percent,"memory":a.memory
            })
        })
        .collect();
    json!({"gpus":gpus,"apps":apps})
}
