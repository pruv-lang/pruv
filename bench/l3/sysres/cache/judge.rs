pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::json;
    let mut cache = empty();
    let kind = match v["kind"].as_str().unwrap() {
        "hardware" => Kind::Hardware,
        "disks" => Kind::Disks,
        _ => Kind::OneSecond,
    };
    json!(v["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            let r = read(
                &mut cache,
                kind,
                x["at"].as_f64().unwrap(),
                x["next"].as_i64(),
                x["match"].as_i64(),
                x["reset"] == true,
                x["race"] == true,
                x["warm"] == true,
            );
            json!({"started":r.started,"value":r.value})
        })
        .collect::<Vec<_>>())
}
