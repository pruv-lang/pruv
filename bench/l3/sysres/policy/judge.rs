pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::json;
    let memory = |key: &str| Memory {
        total: v["total"].as_f64().unwrap(),
        available: v[key].as_f64().unwrap(),
        free: v[key].as_f64().unwrap(),
        physical: v["physical"].as_f64().unwrap(),
        swap: v["swap"].as_f64(),
    };
    let r = &v["request"];
    let req = Request {
        parent: !r["parent"].is_null(),
        auto: r["autoContinue"] == true,
        written: r["aiWritten"] == true,
        execution: !r["execution"].is_null(),
        message: !r["requestSource"]["message"].is_null(),
        continuation: !r["continuation"].is_null(),
        delivery: !r["delivery"].is_null(),
        scheduled: r["sentFrom"]["scheduled"] == true,
        ai: r["sentFrom"]["ai"] == true,
    };
    let (h, user, retry, ok) = admission(
        v["platform"].as_str().unwrap(),
        memory("available"),
        v["level"].as_str().unwrap(),
        v["info"].as_str().unwrap(),
        v["psi"].as_str().unwrap(),
        memory("next"),
        req,
        r["sentFrom"]["via"].as_str().unwrap_or(""),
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
