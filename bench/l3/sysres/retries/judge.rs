pub fn judge(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::json;
    let mut mac = Apple {
        retry: 0,
        hardware: 0,
        ids: Vec::new(),
    };
    let mut smi = Nvidia {
        retry: 0,
        apps_retry: 0,
        ids: Vec::new(),
    };
    let mut win = Windows {
        retry: 0,
        last: None,
        ids: Vec::new(),
    };
    let mut drm = Amd {
        expires: 0,
        nodes: Vec::new(),
    };
    let mut out = Vec::new();
    for e in v["steps"].as_array().unwrap() {
        let at = e["at"].as_i64().unwrap();
        let flag = |k: &str| e[k].as_bool().unwrap();
        let ids = e["ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|id| id.as_str().unwrap().to_owned())
            .collect();
        let reset = flag("reset");
        let r = match v["vendor"].as_str().unwrap() {
            "apple" => {
                let a = apple(&mut mac, at, flag("arm"), reset, ids);
                json!({"probe":a.probe,"reload":a.reload,"retry":mac.retry,"hardware":mac.hardware})
            }
            "nvidia" => {
                let a = nvidia(&mut smi, at, flag("apps"), reset, flag("failure"), ids);
                json!({"probe":a.probe,"invalidations":a.invalidate_count,"inventory":a.inventory,
                    "retry":smi.retry,"appsRetry":smi.apps_retry})
            }
            "windows" => {
                let a = windows(&mut win, at, reset, flag("failure"), ids);
                json!({"probe":a.probe,"invalidations":a.invalidate_count,"inventory":a.inventory,
                    "retry":win.retry,"last":win.last})
            }
            "amd" => {
                let nodes = e["nodes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|n| Node {
                        card: n["card"].as_str().unwrap().into(),
                        link: n["link"].as_str().unwrap().into(),
                    })
                    .collect();
                let reload = amd(
                    &mut drm,
                    at,
                    reset,
                    flag("system"),
                    flag("incomplete"),
                    nodes,
                );
                json!({"reload":reload,"expires":drm.expires})
            }
            _ => unreachable!(),
        };
        out.push(r);
    }
    serde_json::Value::Array(out)
}
