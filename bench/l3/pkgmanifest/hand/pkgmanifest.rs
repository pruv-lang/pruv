use std::collections::HashSet;

fn dot_segment(bytes: &[u8], start: usize, end: usize, single: bool) -> bool {
    let width = end - start;
    (single && width == 1 && bytes[start] == b'.')
        || (width == 2 && bytes[start] == b'.' && bytes[end - 1] == b'.')
}

pub fn safe_relative(p: &str) -> bool {
    let bytes = p.as_bytes();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte == 0 || byte == b'\\' { return false; }
        if byte == b'/' {
            if start == i || dot_segment(bytes, start, i, true) { return false; }
            start = i + 1;
        }
        i += 1;
    }
    start < i && !dot_segment(bytes, start, i, true)
}

fn valid_sha(sha: &str) -> bool {
    let bytes = sha.as_bytes();
    if bytes.len() != 64 { return false; }
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if !(b'0' <= byte && byte <= b'9' || b'a' <= byte && byte <= b'f') { return false; }
        i += 1;
    }
    true
}

pub fn item_errors(
    flags: &[i64], paths: &[String], sizes: &[i64], shas: &[String], modes: &[i64],
) -> Vec<i64> {
    let n = paths.len();
    let mut out = Vec::new();
    if flags.len() != n || sizes.len() != n || shas.len() != n || modes.len() != n {
        out.push(-1);
        return out;
    }
    let mut listed: HashSet<&str> = HashSet::new();
    let mut i = 0;
    while i < n && out.len() < 20 {
        let path = paths[i].as_str();
        if flags[i] & 15 != 15 || !safe_relative(path) || path == "manifest.json"
            || sizes[i] < 0 || !valid_sha(&shas[i]) || modes[i] < 0 || modes[i] > 4095
        {
            out.push(i as i64 * 16 + 1);
        } else if !listed.insert(path) {
            out.push(i as i64 * 16 + 2);
        }
        i += 1;
    }
    out
}

pub fn walk_errors(
    prior: i64, present: &[String], paths: &[String], sizes: &[i64], shas: &[String],
    modes: &[i64], found_sizes: &[i64], found_modes: &[i64], found_shas: &[String],
) -> Vec<i64> {
    let n = paths.len();
    let mut out = Vec::new();
    if sizes.len() != n || shas.len() != n || modes.len() != n
        || found_sizes.len() != n || found_modes.len() != n || found_shas.len() != n
    {
        out.push(-1);
        return out;
    }
    out.push(0);
    let mut budget = 0;
    if prior < 20 { budget = 20 - prior; }
    let mut listed: HashSet<&str> = HashSet::new();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut i = 0;
    while i < n {
        listed.insert(paths[i].as_str());
        i += 1;
    }
    let mut j = 0;
    while j < present.len() {
        let path = present[j].as_str();
        seen.insert(path);
        if path != "manifest.json" && !listed.contains(path) && out.len() as i64 <= budget {
            out.push(j as i64 * 16 + 3);
        }
        j += 1;
    }
    let mut total = 0;
    i = 0;
    while i < n && out.len() as i64 <= budget {
        let mut code = 0;
        if !seen.contains(paths[i].as_str()) {
            code = 4;
        } else if found_sizes[i] != sizes[i] {
            code = 5;
        } else if (found_modes[i] & 511) != (modes[i] & 511) {
            code = 6;
        } else if found_shas[i] != shas[i] {
            code = 7;
        } else {
            let size = found_sizes[i];
            if size < 0 || size > i64::MAX - total {
                out[0] = -1;
                return out;
            }
            total += size;
        }
        if code != 0 { out.push(i as i64 * 16 + code); }
        i += 1;
    }
    out[0] = total;
    out
}

pub fn required_count() -> i64 {
    30
}

pub fn required_path(slot: i64) -> String {
    if slot == 0 { return "bin/lair".to_owned(); }
    if slot == 1 { return "node/bin/node".to_owned(); }
    if slot == 2 { return "app/dist/server/cli.cjs".to_owned(); }
    if slot == 3 { return "app/dist/server/backend-worker.cjs".to_owned(); }
    if slot == 4 { return "app/dist/server/remote-worker.cjs".to_owned(); }
    if slot == 5 { return "app/dist/server/terminal-child.cjs".to_owned(); }
    if slot == 6 { return "app/dist/server/model-worker.cjs".to_owned(); }
    if slot == 7 { return "app/dist/server/codex-account-watcher.cjs".to_owned(); }
    if slot == 8 { return "app/dist/server/command-supervisor.cjs".to_owned(); }
    if slot == 9 { return "app/dist/web/manifest.json".to_owned(); }
    if slot == 10 { return "app/dist/web/index.html".to_owned(); }
    if slot == 11 { return "app/dist/web/work.html".to_owned(); }
    if slot == 12 { return "app/dist/documents/worker.cjs".to_owned(); }
    if slot == 13 { return "app/dist/documents/ocr-worker.cjs".to_owned(); }
    if slot == 14 { return "app/dist/documents/pdfjs/pdf.mjs".to_owned(); }
    if slot == 15 { return "app/dist/documents/pdfjs/pdf.worker.mjs".to_owned(); }
    if slot == 16 { return "app/dist/documents/lang/eng.traineddata.gz".to_owned(); }
    if slot == 17 { return "app/dist/documents/lang/kor.traineddata.gz".to_owned(); }
    if slot == 18 { return "app/dist/documents/node_modules/tesseract.js-core/package.json".to_owned(); }
    if slot == 19 { return "app/dist/documents/node_modules/tesseract.js-core/tesseract-core.js".to_owned(); }
    if slot == 20 { return "app/dist/documents/node_modules/tesseract.js-core/tesseract-core.wasm".to_owned(); }
    if slot == 21 { return "app/node_modules/node-pty/package.json".to_owned(); }
    if slot == 22 { return "app/node_modules/node-pty/".to_owned(); }
    if slot == 23 { return "app/node_modules/node-pty/lib/terminal.js".to_owned(); }
    if slot == 24 { return "app/node_modules/node-pty/lib/unixTerminal.js".to_owned(); }
    if slot == 25 { return "app/node_modules/node-pty/lib/utils.js".to_owned(); }
    if slot == 26 { return "app/node_modules/node-pty/lib/eventEmitter2.js".to_owned(); }
    if slot == 27 { return "app/node_modules/node-pty/lib/types.js".to_owned(); }
    if slot == 28 { return "app/node_modules/node-pty/lib/interfaces.js".to_owned(); }
    if slot == 29 { return "app/node_modules/node-pty/prebuilds/".to_owned(); }
    String::new()
}

pub fn pty_main_choice(main: &str) -> i64 {
    let bytes = main.as_bytes();
    if bytes.is_empty() { return -2; }
    let mut offset = 0;
    if bytes.len() >= 2 && bytes[0] == b'.' && bytes[1] == b'/' { offset = 2; }
    if offset < bytes.len() && bytes[offset] == b'/' { return -1; }
    let mut start = offset;
    let mut i = offset;
    while i < bytes.len() {
        if bytes[i] == b'/' {
            if dot_segment(bytes, start, i, false) { return -1; }
            start = i + 1;
        }
        i += 1;
    }
    if dot_segment(bytes, start, i, false) { return -1; }
    offset as i64
}

pub fn layout_errors(kinds: &[i64], sizes: &[i64], modes: &[i64], pty_outside: bool) -> Vec<i64> {
    let mut out = Vec::new();
    if kinds.len() != 30 || sizes.len() != 30 || modes.len() != 30 {
        out.push(-1);
        return out;
    }
    let mut i = 0;
    while i < 30 && out.len() < 20 {
        let mut code = 0;
        if i == 22 && pty_outside {
            code = 5;
        } else if kinds[i] == 0 {
            code = 1;
        } else if kinds[i] != 1 {
            code = 2;
        } else if sizes[i] == 0 {
            code = 3;
        } else if i < 2 && (modes[i] & 511) != 493 {
            code = 4;
        }
        if code != 0 { out.push(i as i64 * 16 + code); }
        i += 1;
    }
    out
}
