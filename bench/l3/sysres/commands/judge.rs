pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::json;
    if v["kind"] == "pressure" {
        return json!(pressure_command(v["platform"].as_str().unwrap())
            .map(|c| json!({"file":c.file,"args":c.args,"timeout":c.timeout})));
    }
    if v["kind"] == "stdout" {
        return json!(stdout(
            v["success"] == true,
            v["output"].as_str().unwrap().into()
        ));
    }
    json!(command(v["kind"].as_str().unwrap(),v["platform"].as_str().unwrap(),v["shell"].as_str().unwrap(),
        v["mount"].as_str().unwrap(),v["pid"].as_u64().unwrap() as usize)
        .map(|c|json!({"file":c.file,"args":c.args,"timeout":c.timeout,"locale":c.locale,"cap":c.cap,"kill":c.kill,"hidden":c.hidden})))
}
