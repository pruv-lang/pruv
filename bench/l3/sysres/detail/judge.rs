pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::{json, Value};
    fn opt(x: &Value) -> Option<String> {
        x.as_str().map(str::to_owned)
    }
    fn text(x: &Value) -> String {
        opt(x).unwrap()
    }
    fn int(x: &Value) -> i64 {
        x.as_i64().unwrap()
    }
    fn list(x: &Value) -> &[Value] {
        x.as_array().unwrap()
    }
    fn row_json(row: &ResourceRow) -> Value {
        let mut value = json!({"kind":row_kind_text(row.kind),"title":row.title,"processCount":row.process_count,
            "cpuPercent":row.cpu_percent,"memory":row.memory,"gpuPercent":row.gpu_percent,"gpuMemory":row.gpu_memory});
        if let Some(id) = &row.session_id {
            value["sessionId"] = json!(id);
        }
        if let Some(id) = &row.delegation_id {
            value["delegationId"] = json!(id);
        }
        if let Some(running) = row.running {
            value["running"] = json!(running);
        }
        if let Some(provider) = &row.provider {
            value["provider"] = json!(provider);
        }
        if let Some(base) = &row.base_url {
            value["baseUrl"] = json!(base);
        }
        if let Some(size) = row.model_size {
            value["modelSize"] = json!(size);
        }
        value
    }
    if let Some(root) = v["root"].as_i64() {
        let table = parse_table(v["text"].as_str().unwrap(), false);
        return json!(tree_pids(&table, root));
    }
    let mut state = CpuState {
        samples: Default::default(),
    };
    let mut frames = Vec::new();
    for frame in list(&v["frames"]) {
        let deps = DetailInput {
            platform: text(&frame["platform"]),
            app_pid: int(&frame["pid"]),
            app_parent: int(&frame["ppid"]),
            parent_port: frame["desktop"].as_bool().unwrap(),
            pressure: opt(&frame["pressure"]),
            gpu_vendors: list(&frame["vendors"]).iter().map(text).collect(),
            workers: list(&frame["workers"])
                .iter()
                .map(|w| Worker {
                    session_id: text(&w["sessionId"]),
                    delegation_id: text(&w["delegationId"]),
                    task: text(&w["task"]),
                    pid: int(&w["pid"]),
                    started_at: opt(&w["startedAt"]),
                })
                .collect(),
            roots: list(&frame["roots"])
                .iter()
                .map(|r| EngineRoot {
                    token: int(&r["token"]),
                    pid: int(&r["pid"]),
                    start_id: opt(&r["startId"]),
                    owner: opt(&r["owner"]),
                    engine: text(&r["engine"]),
                    started_at_ms: int(&r["startedAtMs"]),
                    group_leader: r["groupLeader"].as_bool().unwrap(),
                    ended_at_ms: r["endedAtMs"].as_i64(),
                })
                .collect(),
            sessions: list(&frame["sessions"])
                .iter()
                .map(|s| SessionInfo {
                    id: text(&s["id"]),
                    title: text(&s["title"]),
                    running: s["running"].as_bool().unwrap(),
                })
                .collect(),
            apps: list(&frame["apps"])
                .iter()
                .map(|a| NvidiaApp {
                    pid: int(&a["pid"]),
                    name: text(&a["name"]),
                    memory: a["memory"].as_f64(),
                })
                .collect(),
            models: list(&frame["models"])
                .iter()
                .map(|m| Loaded {
                    name: text(&m["name"]),
                    base_url: text(&m["baseUrl"]),
                    size: m["size"].as_f64().unwrap(),
                    size_vram: m["sizeVram"].as_f64().unwrap(),
                })
                .collect(),
            reads: list(&frame["reads"])
                .iter()
                .map(|r| StatRead {
                    text: opt(&r["text"]),
                    error: text(&r["error"]),
                })
                .collect(),
            amd: list(&frame["amd"])
                .iter()
                .map(|a| AmdRead {
                    clients: list(a)
                        .iter()
                        .map(|c| Client {
                            key: text(&c["key"]),
                            vram: c["vram"].as_f64().unwrap(),
                        })
                        .collect(),
                })
                .collect(),
        };
        let result = read_detail(
            &mut state,
            &deps,
            &opt(&frame["text"]),
            frame["now"].as_f64().unwrap(),
        );
        frames.push(json!({"rows":result.rows.iter().map(row_json).collect::<Vec<_>>(),"statQueries":result.stat_queries,
            "amdQueries":result.amd_queries,"nvidiaRequested":result.nvidia_requested,"amdRequested":result.amd_requested,
            "leftoversRequested":result.leftovers_requested}));
    }
    json!(frames)
}
