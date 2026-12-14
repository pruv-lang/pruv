pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::{json, Value};
    fn text(v: &Value) -> String {
        v.as_str().unwrap_or_default().to_owned()
    }
    fn list(v: &Value) -> &[Value] {
        v.as_array().map(Vec::as_slice).unwrap_or_default()
    }
    fn item(r: &Value) -> Item {
        Item {
            request: Request {
                auto: r["autoContinue"] == true,
                written: r["aiWritten"] == true,
                execution: !r["execution"].is_null(),
                message: r["requestSource"]["message"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                continuation: !r["continuation"].is_null(),
                delivery: !r["delivery"].is_null(),
                scheduled: r["sentFrom"]["scheduled"] == true,
                ai: r["sentFrom"]["ai"] == true,
            },
            via: text(&r["sentFrom"]["via"]),
            waiting: r["state"] == "waiting",
            memory: r["waitingFor"]["memory"] == true,
            batch: text(&r["waitingFor"]["batchId"]),
        }
    }
    if let Some(id) = v["sessionId"].as_str() {
        let wait = memory_wait(id, v["translated"].as_str().unwrap());
        return json!({"sessionId":wait.session_id,"memory":wait.memory,"title":wait.title,"admin":wait.admin,
            "titleI18n":{"key":wait.title_i18n.key}});
    }
    let mut state = new_gate();
    let mut results = Vec::new();
    for step in list(v) {
        let sessions: Vec<_> = list(&step["sessions"])
            .iter()
            .map(|s| Session {
                id: text(&s["id"]),
                parent: !s["parent"].is_null(),
                queue: list(&s["queue"]).iter().map(item).collect(),
            })
            .collect();
        let e = &step["event"];
        let id = text(&e["id"]);
        let ticket = || e["ticket"].as_i64().unwrap();
        let event = match e["kind"].as_str().unwrap() {
            "restore" => Event::Restore,
            "sync" => Event::Sync(id),
            "admit" => Event::Admit(
                id,
                item(&e["spec"]),
                list(&e["spec"]["fromQueue"]).iter().map(item).collect(),
                e["spec"]["recovery"] == true,
            ),
            "finish" => Event::FinishPreparation(id),
            "started" => Event::Started(id),
            "setup" => Event::Setup(
                text(&e["key"]),
                list(&e["owners"]).iter().map(text).collect(),
                text(&e["owner"]),
                ticket(),
            ),
            "done" => Event::SetupDone(text(&e["key"])),
            "delegate" => Event::Delegate(id, ticket(), e["aborted"] == true),
            "abort" => Event::Abort(ticket()),
            "tick" => Event::Tick,
            "canWake" => Event::CanWake(id, item(&e["item"])),
            "waiting" => Event::Waiting,
            "cancel" => Event::CancelWorkers,
            "dispose" => Event::Dispose,
            _ => panic!("unknown event"),
        };
        let value = &step["headroom"];
        let pressure = match value["pressure"].as_str() {
            Some("critical") => Pressure::Critical,
            Some("warn") => Pressure::Warn,
            Some("normal") => Pressure::Normal,
            None => Pressure::Unknown,
            _ => panic!("unknown pressure"),
        };
        let h = Headroom {
            pressure,
            kernel: pressure,
            limit: value["limit"].as_f64().unwrap(),
            maximum: value["maximum"].as_f64().unwrap(),
        };
        let out = advance(
            &mut state,
            &sessions,
            &event,
            step["now"].as_i64().unwrap(),
            h,
        );
        let pressure = match out.pressure {
            Pressure::Critical => Some("critical"),
            Pressure::Warn => Some("warn"),
            Pressure::Normal => Some("normal"),
            Pressure::Unknown => None,
        };
        let finished: Vec<_> = out
            .finished
            .iter()
            .map(|x| json!({"ticket":x.ticket,"ok":x.ok}))
            .collect();
        results.push(json!({"accepted":out.accepted,"pending":out.pending,"finished":finished,"wake":out.wake,
            "ids":out.ids,"pressure":pressure,"count":out.count,"timer":out.timer,"closed":out.closed}));
    }
    Value::Array(results)
}
