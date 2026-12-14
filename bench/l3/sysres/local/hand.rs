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

fn local_ipv4(host: &str) -> bool {
    let address = host.strip_suffix('.').unwrap_or(host);
    let mut count = 0;
    let mut first = 0;
    let mut last = 0i64;
    for part in address.split('.') {
        if count == 4 || part.is_empty() || (count > 1 && last != 0) {
            return false;
        }
        let hex = part.starts_with("0x");
        let octal = !hex && part.len() > 1 && part.starts_with('0');
        let radix = if hex {
            16
        } else if octal {
            8
        } else {
            10
        };
        last = 0;
        for i in 0..part.len() {
            if hex && i < 2 {
                continue;
            }
            let c = part.as_bytes()[i] as i64;
            let digit = match c {
                48..=57 => c - 48,
                97..=102 => c - 87,
                _ => -1,
            };
            if digit < 0 || digit >= radix {
                return false;
            }
            last = last * radix + digit;
            if last > 4294967295 {
                return false;
            }
        }
        if count == 0 {
            first = last;
        }
        count += 1;
    }
    if count == 1 {
        return last == 2130706433 || last == 0;
    }
    count > 1 && ((first == 127 && last == 1) || (first == 0 && last == 0))
}

fn origin(raw: &str, environment: bool) -> Option<Server> {
    if raw.len() > 65536 {
        return None;
    }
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
    } else if host == "[::]" || local_ipv4(host) || (!scheme && host.is_empty() && stop < end) {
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

pub fn limits() -> (i64, i64) {
    (1500, 3000)
}
