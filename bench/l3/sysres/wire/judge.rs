pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::{json, Value};
    fn text(v: &Value) -> Option<String> {
        v.as_str().map(str::to_owned)
    }
    fn string(v: &Value) -> String {
        text(v).unwrap()
    }
    fn number(v: &Value) -> i64 {
        v.as_i64().unwrap()
    }
    fn rows<T>(v: &Value, f: impl Fn(&Value) -> T) -> Option<Vec<T>> {
        v.as_array().map(|a| a.iter().map(f).collect())
    }
    fn emit_row(row: &Row) -> Value {
        let mut line = json!({"kind":row.kind,"title":row.title,"processCount":row.process_count,
            "cpuPercent":row.cpu_percent,"memory":row.memory,"gpuPercent":row.gpu_percent,"gpuMemory":row.gpu_memory});
        if let Some(x) = &row.session_id {
            line["sessionId"] = json!(x);
        }
        if let Some(x) = &row.delegation_id {
            line["delegationId"] = json!(x);
        }
        if let Some(x) = &row.provider {
            line["provider"] = json!(x);
        }
        if let Some(x) = &row.base_url {
            line["baseUrl"] = json!(x);
        }
        if let Some(x) = row.running {
            line["running"] = json!(x);
        }
        if let Some(x) = row.model_size {
            line["modelSize"] = json!(x);
        }
        line
    }
    let mut state = empty_cache();
    let mut output = Vec::new();
    for input in v.as_array().unwrap() {
        let s = &input["summary"];
        let summary = Summary {
            platform: string(&s["platform"]),
            cpu_cores: number(&s["cpuCores"]),
            memory_total: number(&s["memoryTotal"]),
            gpus: rows(&s["gpus"], |g| Gpu {
                name: string(&g["name"]),
                vendor: string(&g["vendor"]),
                busy_percent: g["busyPercent"].as_f64(),
                memory_used: g["memoryUsed"].as_i64(),
                memory_total: g["memoryTotal"].as_i64(),
                unified: g["unified"].as_bool().unwrap(),
            })
            .unwrap(),
        };
        let sample = Usage {
            at: number(&s["at"]),
            cpu_percent: s["cpuPercent"].as_f64(),
            memory_used: number(&s["memoryUsed"]),
            memory_pressure: text(&s["memoryPressure"]),
            gpu_known: s["gpuKnown"].as_bool().unwrap(),
            disk_free: s["diskFree"].as_i64(),
            disk_total: s["diskTotal"].as_i64(),
            disks: rows(&s["disks"], |d| Disk {
                name: string(&d["name"]),
                free: number(&d["free"]),
                total: number(&d["total"]),
            }),
            memory_waiting: rows(&s["memoryWaiting"], |r| Waiting {
                session_id: string(&r["sessionId"]),
                title: string(&r["title"]),
            }),
            leftovers: s["leftovers"].as_object().map(|r| Leftovers {
                count: number(&r["count"]),
                memory: number(&r["memory"]),
            }),
            rows: rows(&s["rows"], |r| Row {
                kind: string(&r["kind"]),
                title: string(&r["title"]),
                session_id: text(&r["sessionId"]),
                delegation_id: text(&r["delegationId"]),
                provider: text(&r["provider"]),
                base_url: text(&r["baseUrl"]),
                running: r["running"].as_bool(),
                process_count: number(&r["processCount"]),
                cpu_percent: r["cpuPercent"].as_f64(),
                memory: r["memory"].as_i64(),
                gpu_percent: r["gpuPercent"].as_f64(),
                gpu_memory: r["gpuMemory"].as_i64(),
                model_size: r["modelSize"].as_i64(),
            }),
        };
        let Reply { usage, fields } = for_peer(&mut state, summary, sample, &text(&input["known"]));
        let mut result = json!({"at":usage.at,"cpuPercent":usage.cpu_percent,"memoryUsed":usage.memory_used,
           "memoryPressure":usage.memory_pressure,"gpuKnown":usage.gpu_known,"diskFree":usage.disk_free,"diskTotal":usage.disk_total});
        if let Some(items) = usage.disks {
            result["disks"] = Value::Array(
                items
                    .iter()
                    .map(|d| json!({"name":d.name,"free":d.free,"total":d.total}))
                    .collect(),
            );
        }
        if let Some(items) = usage.rows {
            result["rows"] = Value::Array(items.iter().map(emit_row).collect());
        }
        if let Some(items) = usage.memory_waiting {
            result["memoryWaiting"] = Value::Array(
                items
                    .iter()
                    .map(|r| json!({"sessionId":r.session_id,"title":r.title}))
                    .collect(),
            );
        }
        if let Some(x) = usage.leftovers {
            result["leftovers"] = json!({"count":x.count,"memory":x.memory});
        }
        match fields {
            Fields::Full(s, tag) => {
                result["platform"] = json!(s.platform);
                result["cpuCores"] = json!(s.cpu_cores);
                result["memoryTotal"] = json!(s.memory_total);
                if let Some(tag) = tag {
                    result["hardwareTag"] = json!(tag);
                }
                result["gpus"]=Value::Array(s.gpus.iter().map(|g|json!({
                    "name":g.name,"vendor":g.vendor,"memoryTotal":g.memory_total,"unified":g.unified,
                    "busyPercent":g.busy_percent,"memoryUsed":g.memory_used,
                })).collect());
            }
            Fields::Update(tag, slots) => {
                result["hardwareTag"] = json!(tag);
                result["gpus"]=Value::Array(slots.iter().map(|r|json!({
                    "slot":r.slot,"busyPercent":r.busy_percent,"memoryUsed":r.memory_used,
                })).collect());
            }
        }
        output.push(result);
    }
    Value::Array(output)
}
