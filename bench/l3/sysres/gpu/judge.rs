fn samples(rows: Vec<GpuSample>) -> serde_json::Value {
    serde_json::Value::Array(
        rows.into_iter()
            .map(|r| {
                serde_json::json!({
                    "name":r.name, "vendor":r.vendor, "busyPercent":r.busy, "memoryUsed":r.used,
                    "memoryTotal":r.total, "unified":r.unified
                })
            })
            .collect(),
    )
}

pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::json;
    match v["kind"].as_str().unwrap() {
        "nvidia" => samples(nvidia_gpus(
            v["usage"].as_str().unwrap_or_default(),
            v["inventory"].as_str().unwrap_or_default(),
        )),
        "apps" => serde_json::Value::Array(
            nvidia_apps(v["output"].as_str().unwrap_or_default())
                .into_iter()
                .map(|r| json!({"pid":r.pid, "memory":r.memory, "name":r.name}))
                .collect(),
        ),
        "apple" => samples(apple_gpus(
            v["output"].as_str().unwrap_or_default(),
            v["arm"].as_bool().unwrap(),
        )),
        "amd" => {
            let cards = v["cards"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| {
                    let value = |key: &str| c[key].as_str().map(str::to_owned);
                    Card {
                        card: value("card").unwrap(),
                        vendor: value("vendor"),
                        product: value("product_name"),
                        device: value("device"),
                        busy: value("gpu_busy_percent"),
                        vram: value("mem_info_vram_total"),
                        used: value("mem_info_vram_used"),
                        gtt: value("mem_info_gtt_total"),
                        gtt_used: value("mem_info_gtt_used"),
                    }
                })
                .collect();
            let r = amd_gpus(cards);
            json!({"gpus":samples(r.gpus),"incomplete":r.incomplete})
        }
        "fd" => {
            json!(parse_fdinfo(v["text"].as_str().unwrap())
                .map(|r| json!({"key":r.key,"vram":r.vram})))
        }
        "clients" => {
            let files: Vec<_> = v["files"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s.as_str().map(str::to_owned))
                .collect();
            json!(amd_clients(&files))
        }
        _ => unreachable!(),
    }
}
