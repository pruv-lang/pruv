pub struct Server {
    pub origin: String,
    pub key: String,
}
pub struct Provider {
    pub kind: String,
    pub url: String,
}
pub struct Model {
    pub name: String,
    pub size: f64,
    pub vram: f64,
}
pub struct List {
    pub origin: String,
    pub models: Vec<Model>,
}
pub struct Loaded {
    pub name: String,
    pub size: f64,
    pub vram: f64,
    pub base: String,
}
pub struct Unload {
    pub target: Option<String>,
    pub sent: bool,
    pub ok: bool,
}

fn origin(raw: &str, environment: bool) -> Option<Server> {
    let s = raw.trim().to_lowercase();
    let https = s.starts_with("https://");
    let scheme = https || s.starts_with("http://");
    if !scheme && !environment {
        return None;
    }
    let mut at = if https {
        8
    } else if scheme {
        7
    } else {
        0
    };
    let mut end = s.len();
    for (i, c) in s.char_indices() {
        if i < at {
            continue;
        }
        if c == '@' {
            if !environment {
                return None;
            }
            at = i + 1;
        }
        if matches!(c, '/' | '?' | '#') {
            if !environment && &s[i..] != "/" {
                return None;
            }
            end = i;
            break;
        }
    }
    let mut stop = end;
    let mut port = None;
    if let Some(i) = s[at..end].rfind(':') {
        if !s[at..end].ends_with(']') {
            stop = at + i;
            let number = &s[stop + 1..end];
            if !number.is_empty() {
                if !number.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                let n = number.parse::<i64>().ok()?;
                if n > 65535 {
                    return None;
                }
                if n != if https { 443 } else { 80 } {
                    port = Some(n);
                }
            }
        }
    }
    if !scheme && port.is_none() {
        port = Some(11434);
    }
    let host = &s[at..stop];
    let mut origin = String::from(if https { "https://" } else { "http://" });
    if host == "localhost" || host == "[::1]" {
        origin.push_str(host);
    } else if matches!(host, "127.0.0.1" | "0.0.0.0" | "[::]")
        || (!scheme && host.is_empty() && stop < end)
    {
        origin.push_str("127.0.0.1");
    } else {
        return None;
    }
    if let Some(n) = port {
        use std::fmt::Write;
        write!(origin, ":{}", n).unwrap();
    }
    Some(Server {
        key: origin.replace("//localhost", "//127.0.0.1"),
        origin,
    })
}
pub fn environment(host: &str) -> Server {
    origin(host, true).unwrap_or_else(|| Server {
        origin: "http://127.0.0.1:11434".into(),
        key: "http://127.0.0.1:11434".into(),
    })
}
fn add(urls: &mut Vec<Server>, url: Server) {
    for server in urls.iter() {
        if server.key == url.key {
            return;
        }
    }
    urls.push(url);
}
pub fn servers(host: &str, providers: &Vec<Provider>) -> Vec<Server> {
    let mut urls = Vec::new();
    add(&mut urls, environment(host));
    add(&mut urls, environment(""));
    for p in providers {
        if p.kind == "ollama" {
            if let Some(url) = origin(&p.url, false) {
                add(&mut urls, url);
            }
        }
    }
    urls
}
pub fn loaded(urls: &Vec<Server>, lists: &Vec<List>) -> Vec<Loaded> {
    let mut out = Vec::new();
    for url in urls {
        for list in lists {
            if list.origin != url.origin {
                continue;
            }
            let mut seen = std::collections::HashSet::new();
            for m in &list.models {
                if seen.insert(m.name.as_str()) {
                    out.push(Loaded {
                        name: m.name.clone(),
                        size: m.size,
                        vram: m.vram,
                        base: url.origin.clone(),
                    });
                }
            }
            break;
        }
    }
    out
}
pub fn unload(
    urls: &Vec<Server>,
    host: &str,
    base: &Option<String>,
    name: &str,
    lists: &Vec<List>,
    success: bool,
) -> Unload {
    let requested = match base {
        Some(s) => origin(s, false),
        None => Some(environment(host)),
    };
    if let Some(url) = requested {
        for server in urls {
            if url.key != server.key {
                continue;
            }
            for list in lists {
                if server.origin != list.origin {
                    continue;
                }
                for m in &list.models {
                    if m.name == name {
                        return Unload {
                            target: Some(server.origin.clone()),
                            sent: true,
                            ok: success,
                        };
                    }
                }
                break;
            }
            return Unload {
                target: Some(server.origin.clone()),
                sent: false,
                ok: false,
            };
        }
    }
    Unload {
        target: None,
        sent: false,
        ok: false,
    }
}
