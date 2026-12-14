pub fn judge(v:&serde_json::Value)->serde_json::Value {
    use serde_json::json;
    let output=v["output"].as_str().unwrap();
    let entries=match v["platform"].as_str().unwrap() {
        "linux"=>discover_linux(output,&serde_json::from_value::<Vec<String>>(v["labels"].clone()).unwrap(),
            &serde_json::from_value::<Vec<String>>(v["targets"].clone()).unwrap().iter().map(|s|basename(s)).collect::<Vec<_>>()),
        "win32"=>discover_windows(output),
        _=>mac_entry(output,v["info"].as_str().unwrap(),v["system"].as_str().unwrap()).into_iter().collect(),
    };
    let stats=&v["stats"];
    json!(entries.into_iter().filter_map(|e|volume(v["dev"].as_i64().unwrap(),Stats{
        dev:stats["dev"].as_i64().unwrap(),blocks:stats["blocks"].as_f64().unwrap(),bfree:stats["bfree"].as_f64().unwrap(),
        bavail:stats["bavail"].as_f64().unwrap(),bsize:stats["bsize"].as_f64().unwrap()})
        .map(|s|json!({"name":e.name,"free":s.free,"total":s.total}))).collect::<Vec<_>>())
}
