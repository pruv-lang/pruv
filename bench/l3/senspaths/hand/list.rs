// LMAP-DC hand Rust, list piece: sensitiveTargets (46) at Lair 0db0d8f2, up to the joined targets before the realOr
// pass over them (realOr, folded, insideKey and the TTL cache stay in the host).
// The host passes home and realOr(home), dataDir (None when absent) and realOr(dataDir). Homes are posix-normalized
// (posix.normalize(h) == h, no trailing '/' but the root '/', never '.'; '' is allowed), so posix join is
// concatenation with one '/' (none after the root '/', none before rel when the base is '').

// tables HOME_RELATIVE (11), BROWSERS (18), WINDOWS_BROWSERS (20), APP_DATA_PARENTS (21), WINDOWS_SECRETS (22),
// LINUX_BROWSERS (24), DATA_RELATIVE (25)
const HOME_RELATIVE: [&str; 21] = [
    ".ssh", ".gnupg", ".aws", ".docker", ".netrc", ".npmrc", ".config/gh",
    "Library/Keychains", ".claude", ".codex", ".grok", ".lair",
    "Library/Safari", "Library/Cookies",
    ".kube", ".config/gcloud", "AppData/Roaming/gcloud", ".gemini", ".qwen", ".kiro", ".config/opencode",
];
const BROWSERS: [&str; 6] = ["Google/Chrome", "Chromium", "Microsoft Edge", "BraveSoftware", "Arc", "Firefox"];
const WINDOWS_BROWSERS: [&str; 3] = ["AppData/Local/Microsoft/Edge", "AppData/Roaming/Mozilla", "AppData/Local/Mozilla"];
const APP_DATA_PARENTS: [&str; 3] = ["Library/Application Support", "AppData/Local", "AppData/Roaming"];
const WINDOWS_SECRETS: [&str; 4] = ["AppData/Local/Microsoft/Credentials", "AppData/Roaming/Microsoft/Credentials",
    "AppData/Local/Microsoft/Protect", "AppData/Roaming/Microsoft/Protect"];
const LINUX_BROWSERS: [&str; 5] = [".config/google-chrome", ".config/chromium", ".config/BraveSoftware",
    ".config/microsoft-edge", ".mozilla"];
const DATA_RELATIVE: [&str; 3] = ["engine-homes", "secrets", "remote"];

// posix join(base, rel) for a normalized base and a relative rel without '.' parts.
fn joined(base: &str, rel: &str) -> String {
    let mut out = String::with_capacity(base.len() + 1 + rel.len());
    out.push_str(base);
    if !base.is_empty() && !base.ends_with('/') {
        out.push('/');
    }
    out.push_str(rel);
    out
}

// posix join(base, parent, name).
fn joined3(base: &str, parent: &str, name: &str) -> String {
    let mut out = String::with_capacity(base.len() + parent.len() + name.len() + 2);
    out.push_str(base);
    if !base.is_empty() && !base.ends_with('/') {
        out.push('/');
    }
    out.push_str(parent);
    out.push('/');
    out.push_str(name);
    out
}

// targets.add: push unless already present (the Set's insertion order).
fn add(out: &mut Vec<String>, target: String) {
    if !out.iter().any(|t| *t == target) {
        out.push(target);
    }
}

// the loop body over one home base
fn add_home(out: &mut Vec<String>, base: &str) {
    for rel in HOME_RELATIVE {
        add(out, joined(base, rel));
    }
    for rel in WINDOWS_SECRETS {
        add(out, joined(base, rel));
    }
    for rel in WINDOWS_BROWSERS {
        add(out, joined(base, rel));
    }
    for rel in LINUX_BROWSERS {
        add(out, joined(base, rel));
    }
    for parent in APP_DATA_PARENTS {
        for name in BROWSERS {
            add(out, joined3(base, parent, name));
        }
    }
}

fn add_data(out: &mut Vec<String>, base: &str) {
    for rel in DATA_RELATIVE {
        add(out, joined(base, rel));
    }
}

pub fn target_list(home: &str, home_real: &str, data_dir: &Option<String>, data_real: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(108);
    add_home(&mut out, home);
    if home_real != home {
        add_home(&mut out, home_real);
    }
    if let Some(dir) = data_dir {
        if !dir.is_empty() {
            add_data(&mut out, dir);
            if data_real != dir.as_str() {
                add_data(&mut out, data_real);
            }
        }
    }
    out
}
