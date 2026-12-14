pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::json;
    let memory = |v: &serde_json::Value| Memory {
        total: v["total"].as_f64().unwrap(),
        available: v["available"].as_f64().unwrap(),
        free: v["available"].as_f64().unwrap(),
        physical: v["physical"].as_f64().unwrap(),
        swap: v["swap"].as_f64(),
        level: v["level"].as_str().unwrap().into(),
        info: v["info"].as_str().unwrap().into(),
        psi: v["psi"].as_str().unwrap().into(),
    };
    let r = &v["request"];
    let req = Request {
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
    };
    let (h, user, retry, ok) = admission(
        v["platform"].as_str().unwrap(),
        &memory(&v["first"]),
        &memory(&v["second"]),
        &req,
        r["sentFrom"]["via"].as_str().unwrap_or(""),
        !r["parent"].is_null(),
        v["count"].as_f64().unwrap(),
        v["closed"] == true,
    );
    let label = |p| match p {
        Pressure::Unknown => None,
        Pressure::Normal => Some("normal"),
        Pressure::Warn => Some("warn"),
        Pressure::Critical => Some("critical"),
    };
    json!({"h":{"kernel":label(h.kernel),"pressure":label(h.pressure),"limit":h.limit,"maximum":h.maximum},
        "direct":user,"retry":retry,"ready":ok})
}
