pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::json;
    let raw = &v["raw"];
    let obs = &v["obs"];
    let text = |k: &str| raw[k].as_str().unwrap().to_owned();
    let cards = raw["cards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            let get = |k: &str| x[k].as_str().map(String::from);
            Card {
                card: get("card").unwrap(),
                vendor: get("vendor"),
                device: get("device"),
                product: get("product_name"),
                vram: get("mem_info_vram_total"),
                gtt: get("mem_info_gtt_total"),
                busy: get("gpu_busy_percent"),
                used: get("mem_info_vram_used"),
                gtt_used: get("mem_info_gtt_used"),
            }
        })
        .collect();
    let capture = Capture {
        arm: raw["arm"] == true,
        ioreg: text("ioreg"),
        counters: text("counters"),
        registry: text("registry"),
        usage: raw["usage"].as_str().map(String::from),
        inventory: text("inventory"),
    };
    let input = Observation {
        directory: obs["directory"].as_str().unwrap().into(),
        at: obs["at"].as_i64().unwrap(),
        cached: false,
        resumed: false,
        platform: obs["platform"].as_str().unwrap().into(),
        cores: obs["cores"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                let f = |k: &str| c["times"][k].as_f64().unwrap();
                Core {
                    user: f("user"),
                    sys: f("sys"),
                    idle: f("idle"),
                    irq: f("irq"),
                    nice: f("nice"),
                }
            })
            .collect(),
        disk: Some(Fs {
            blocks: obs["disk"]["blocks"].as_f64().unwrap(),
            bsize: obs["disk"]["bsize"].as_f64().unwrap(),
            bfree: obs["disk"]["bfree"].as_f64().unwrap(),
            bavail: obs["disk"]["bavail"].as_f64().unwrap(),
        }),
        total: obs["total"].as_f64().unwrap(),
        available: obs["available"].as_f64().unwrap(),
        free: obs["free"].as_f64().unwrap(),
        apple: vec![],
        amd: vec![],
        nvidia: vec![],
        windows: vec![],
        windows_without_nvidia: vec![],
    };
    let out = cold(input, &capture, cards, v["shell"].as_str().unwrap());
    let r = out.state.last.unwrap();
    json!({"calls":out.calls.iter().map(|c|json!([c.file,c.args])).collect::<Vec<_>>(),
      "result":{"platform":r.platform,"at":r.at,"cpuPercent":r.cpu_percent,"cpuCores":r.cpu_cores,
        "memoryTotal":r.memory_total,"memoryUsed":r.memory_used,"memoryPressure":r.memory_pressure,
        "diskFree":r.disk_free,"diskTotal":r.disk_total,"gpuKnown":r.gpu_known,
        "gpus":r.gpus.iter().map(|g|json!({"name":g.name,"vendor":g.vendor,"busyPercent":g.busy,
        "memoryUsed":g.used,"memoryTotal":g.total,"unified":g.unified})).collect::<Vec<_>>()}})
}
