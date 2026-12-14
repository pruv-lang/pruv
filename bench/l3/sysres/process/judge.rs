pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::{json, Value};
    let opt = |x: &Value| x.as_str().map(str::to_owned);
    let row_json = |r: &ProcessRow| {
        let mut value = json!({"pid":r.pid,"ppid":r.ppid,"pgid":r.pgid,"cpu":r.cpu,"memory":r.memory,"start":r.start,"startText":r.start_text});
        if let Some(id) = &r.start_id {
            value["startId"] = json!(id);
        }
        value
    };
    let root_json = |r: &EngineRoot| {
        let mut value = json!({"pid":r.pid,"startId":r.start_id,"engine":r.engine,"startedAtMs":r.started_at_ms,"groupLeader":r.group_leader});
        if let Some(owner) = &r.owner {
            value["owner"] = json!(owner);
        }
        if let Some(end) = r.ended_at_ms {
            value["endedAtMs"] = json!(end);
        }
        value
    };
    let platform = v["platform"].as_str().unwrap_or("linux");
    let text = v["text"].as_str().unwrap_or_default();
    match v["op"].as_str().unwrap() {
        "date" => json!([normalize_start(text), parse_lstart(text)]),
        "table" => json!(read_table(platform, &opt(&v["text"]))
            .map(|rows| rows.iter().map(row_json).collect::<Vec<_>>())),
        "stat" => json!(parse_proc_stat(text).map(|s| json!({"start":s.start,"ticks":s.ticks}))),
        "same" => {
            let r = &v["row"];
            let row = ProcessRow {
                pid: r["pid"].as_i64().unwrap(),
                ppid: r["ppid"].as_i64().unwrap(),
                pgid: r["pgid"].as_i64().unwrap(),
                cpu: r["cpu"].as_f64(),
                memory: r["memory"].as_f64().unwrap(),
                start: r["start"].as_f64(),
                start_text: opt(&r["startText"]).unwrap(),
                start_id: opt(&r["startId"]),
            };
            json!(same_start(platform, &row, v["recorded"].as_str().unwrap()))
        }
        "frames" => {
            let mut state = CpuState {
                samples: Default::default(),
            };
            let mut frames = vec![];
            for frame in v["frames"].as_array().unwrap() {
                let rows = parse_table(frame["text"].as_str().unwrap(), false);
                let reads = frame["reads"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|r| StatRead {
                        text: opt(&r["text"]),
                        error: opt(&r["error"]).unwrap(),
                    })
                    .collect();
                let result =
                    linux_snapshot(&mut state, rows, &reads, frame["now"].as_f64().unwrap());
                frames.push(json!({"rows":result.rows.iter().map(row_json).collect::<Vec<_>>(),"gone":result.gone}));
            }
            json!(frames)
        }
        "id" => {
            let mut value = json!({"id":owner_start_id(platform,&opt(&v["text"]))});
            if let Some(path) = owner_stat_path(platform, v["pid"].as_i64().unwrap()) {
                value["path"] = json!(path);
            }
            value
        }
        "owners" => {
            let mut state = Owners {
                live: vec![],
                replaced: vec![],
                ended: vec![],
            };
            let now = v["now"].as_i64().unwrap();
            for (token, e) in v["events"].as_array().unwrap().iter().enumerate() {
                match e["op"].as_str().unwrap() {
                    "spawn" => record_engine_root(
                        &mut state,
                        token as i64,
                        e["pid"].as_i64(),
                        &opt(&e["owner"]),
                        opt(&e["engine"]).unwrap(),
                        e["detached"].as_bool().unwrap(),
                        platform,
                        now,
                    ),
                    "exit" => engine_exit(&mut state, e["token"].as_i64().unwrap(), now),
                    "id" => start_arrived(
                        &mut state,
                        e["token"].as_i64().unwrap(),
                        platform,
                        &opt(&e["text"]),
                    ),
                    _ => unreachable!(),
                }
            }
            json!({"live":state.live.iter().map(root_json).collect::<Vec<_>>(),"ended":state.ended.iter().map(root_json).collect::<Vec<_>>()})
        }
        _ => unreachable!(),
    }
}
