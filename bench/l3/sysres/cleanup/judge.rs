pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::{json, Value};
    let roots = |key: &str| {
        v[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| EngineRoot {
                token: 0,
                pid: x["pid"].as_i64().unwrap(),
                start_id: x["startId"].as_str().map(String::from),
                owner: x["owner"].as_str().map(String::from),
                engine: x["engine"].as_str().unwrap().into(),
                started_at_ms: x["startedAtMs"].as_i64().unwrap(),
                group_leader: x["groupLeader"] == true,
                ended_at_ms: x["endedAtMs"].as_i64(),
            })
            .collect::<Vec<_>>()
    };
    let ended = roots("ended");
    let rows = parse_table(v["table"].as_str().unwrap_or(""), false);
    let names = |key: &str| serde_json::from_value::<Vec<String>>(v[key].clone()).unwrap();
    let picked = select(&rows, &ended, &roots("live"), &names("running"), 9000);
    let signal = |s: &Value| match s.as_str().unwrap() {
        "sent" => Signal::Sent,
        "denied" => Signal::Denied,
        "gone" => Signal::Gone,
        _ => unreachable!(),
    };
    let probes = v["probes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| Probe {
            pid: x["pid"].as_i64().unwrap(),
            term: signal(&x["term"]),
            alive: signal(&x["alive"]),
            after: x["after"].as_str().unwrap().into(),
            last: signal(&x["last"]),
            final_start: x["finalStart"].as_str().unwrap().into(),
        })
        .collect();
    let c = cleanup(
        v["platform"] == "win32",
        !v["table"].is_null(),
        &rows,
        &ended,
        &picked,
        &serde_json::from_value(v["free"].clone()).unwrap(),
        &v["snapshot"].as_str().map(String::from),
        &probes,
        &names("atTerm"),
        &names("atKill"),
    );
    json!({"summary":{"count":picked.items.len(),"memory":picked.memory},"ids":picked.items.iter().map(|p|rows[p.row].pid).collect::<Vec<_>>(),
        "result":c.as_ref().map(|x|json!({"stopped":x.stopped,"skipped":x.skipped})),
        "grace":c.as_ref().and_then(|x|x.grace),"killWait":c.as_ref().and_then(|x|x.kill_wait),
        "term":c.as_ref().map(|x|&x.term[..]).unwrap_or_default(),"kill":c.as_ref().map(|x|&x.kill[..]).unwrap_or_default()})
}
