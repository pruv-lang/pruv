pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::json;
    let probes = v["probes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| Probe {
            path: x["path"].as_str().unwrap().into(),
            info: x["info"].as_str().unwrap().into(),
            dev: x["dev"].as_i64(),
            stat: x["stats"].as_object().map(|s| Stats {
                dev: s["dev"].as_i64().unwrap(),
                blocks: s["blocks"].as_f64().unwrap(),
                bfree: s["bfree"].as_f64().unwrap(),
                bavail: s["bavail"].as_f64().unwrap(),
                bsize: s["bsize"].as_f64().unwrap(),
            }),
        })
        .collect::<Vec<_>>();
    let labels: Vec<String> = serde_json::from_value(v["labels"].clone()).unwrap();
    let targets: Vec<String> = serde_json::from_value(v["targets"].clone()).unwrap();
    let result = read!(
        v["platform"].as_str().unwrap(),
        v["output"].as_str().unwrap(),
        v["system"].as_str().unwrap(),
        &labels,
        &targets,
        &probes,
    );
    json!(result
        .iter()
        .map(|d| json!({"name":d.name,"free":d.free,"total":d.total}))
        .collect::<Vec<_>>())
}
