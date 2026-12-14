fn devices(items: &serde_json::Value) -> Vec<GpuSample> {
    items
        .as_array()
        .unwrap()
        .iter()
        .map(|g| GpuSample {
            name: g["name"].as_str().unwrap().into(),
            vendor: g["vendor"].as_str().unwrap().into(),
            busy: g["busyPercent"].as_f64(),
            used: g["memoryUsed"].as_f64(),
            total: g["memoryTotal"].as_f64(),
            unified: g["unified"].as_bool().unwrap(),
        })
        .collect()
}
fn observation(row: &serde_json::Value, os: &str) -> Observation {
    let cores = row["cores"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let t = &c["times"];
            Core {
                user: t["user"].as_f64().unwrap(),
                nice: t["nice"].as_f64().unwrap(),
                sys: t["sys"].as_f64().unwrap(),
                idle: t["idle"].as_f64().unwrap(),
                irq: t["irq"].as_f64().unwrap(),
            }
        })
        .collect();
    Observation {
        directory: row["directory"].as_str().unwrap().into(),
        at: row["at"].as_i64().unwrap(),
        cached: row["cached"].as_bool().unwrap(),
        resumed: row["resumed"].as_bool().unwrap(),
        platform: os.into(),
        cores,
        total: row["total"].as_f64().unwrap(),
        available: row["available"].as_f64().unwrap(),
        free: row["free"].as_f64().unwrap(),
        disk: row["disk"].as_object().map(|d| Fs {
            blocks: d["blocks"].as_f64().unwrap(),
            bfree: d["bfree"].as_f64().unwrap(),
            bavail: d["bavail"].as_f64().unwrap(),
            bsize: d["bsize"].as_f64().unwrap(),
        }),
        apple: devices(&row["apple"]),
        nvidia: devices(&row["nvidia"]),
        windows: devices(&row["windows"]),
        windows_without_nvidia: devices(&row["windowsWithoutNvidia"]),
        amd: devices(&row["amd"]),
    }
}
fn encode(r: &Summary) -> serde_json::Value {
    use serde_json::json;
    json!({"platform":r.platform,"at":r.at,"cpuPercent":r.cpu_percent,"cpuCores":r.cpu_cores,
        "memoryTotal":r.memory_total,"memoryUsed":r.memory_used,"memoryPressure":r.memory_pressure,
        "diskFree":r.disk_free,"diskTotal":r.disk_total,"gpuKnown":r.gpu_known,
        "gpus":r.gpus.iter().map(|g|json!({"name":g.name,"vendor":g.vendor,"busyPercent":g.busy,
        "memoryUsed":g.used,"memoryTotal":g.total,"unified":g.unified})).collect::<Vec<_>>()})
}
pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    let mut state = new_sampler();
    let mut out = Vec::new();
    for row in v["steps"].as_array().unwrap() {
        sample(
            &mut state,
            &observation(row, v["platform"].as_str().unwrap()),
        );
        out.push(encode(state.last.as_ref().unwrap()));
    }
    serde_json::Value::Array(out)
}
