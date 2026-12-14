pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::json;
    let host = v["host"].as_str().unwrap();
    let providers = v["providers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| Provider {
            kind: p["kind"].as_str().unwrap().into(),
            url: p["baseUrl"].as_str().unwrap().into(),
        })
        .collect();
    let lists = v["lists"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| List {
            origin: l["origin"].as_str().unwrap().into(),
            models: l["models"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| Model {
                    name: m["name"].as_str().unwrap().into(),
                    size: m["size"].as_f64().unwrap(),
                    vram: m["sizeVram"].as_f64().unwrap(),
                })
                .collect(),
        })
        .collect();
    let urls = servers(host, &providers);
    let models = loaded(&urls, &lists);
    let action = unload(
        &urls,
        host,
        &v["baseUrl"].as_str().map(String::from),
        v["model"].as_str().unwrap(),
        &lists,
        v["success"] == true,
    );
    json!({"limits":limits(),"urls":urls.iter().map(|s|&s.origin).collect::<Vec<_>>(),
        "loaded":models.iter().map(|m|json!({"name":m.name,"size":m.size,"sizeVram":m.vram,"baseUrl":m.base})).collect::<Vec<_>>(),
        "target":action.target,"sent":action.sent,"ok":action.ok})
}
