use std::collections::HashSet;

fn separator(win32: bool) -> &'static str {
    if win32 { "\\" } else { "/" }
}

fn binary_name(win32: bool) -> &'static str {
    if win32 { "cloudflared.exe" } else { "cloudflared" }
}

fn join_path(base: &str, suffix: &str, win32: bool) -> String {
    let sep = separator(win32);
    let needs_sep = !base.is_empty() && base.as_bytes()[base.len() - 1] != sep.as_bytes()[0];
    let mut out = String::with_capacity(base.len() + suffix.len() + usize::from(needs_sep));
    out.push_str(base);
    if needs_sep {
        out.push_str(sep);
    }
    out.push_str(suffix);
    out
}

pub fn cloudflare_dir_of(data_dir: &str, win32: bool) -> String {
    join_path(data_dir, if win32 { "remote\\cloudflare" } else { "remote/cloudflare" }, win32)
}

pub fn cloudflare_home_of(data_dir: &str, win32: bool) -> String {
    join_path(data_dir, if win32 { "remote\\cloudflare\\home" } else { "remote/cloudflare/home" }, win32)
}

pub fn app_binary_path(data_dir: &str, win32: bool) -> String {
    join_path(data_dir, if win32 { "tools\\cloudflared.exe" } else { "tools/cloudflared" }, win32)
}

fn path_candidates(path_text: &str, win32: bool) -> Vec<String> {
    let delimiter = if win32 { b';' } else { b':' };
    let name = binary_name(win32);
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < path_text.len() {
        if path_text.as_bytes()[i] == delimiter {
            if start < i {
                out.push(join_path(&path_text[start..i], name, win32));
            }
            start = i + 1;
        }
        i += 1;
    }
    if start < i {
        out.push(join_path(&path_text[start..i], name, win32));
    }
    out
}

fn duplicate_flags(candidates: &[String]) -> Vec<bool> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut duplicates = Vec::new();
    let mut i = 0;
    while i < candidates.len() {
        duplicates.push(!seen.insert(candidates[i].as_str()));
        i += 1;
    }
    duplicates
}

fn deduplicate(mut candidates: Vec<String>) -> Vec<String> {
    let duplicates = duplicate_flags(&candidates);
    let mut end = candidates.len();
    while end > 1 {
        let mut start = end;
        while start > 1 && duplicates[start - 1] {
            start -= 1;
        }
        if start < end {
            candidates.drain(start..end);
        }
        end = start - 1;
    }
    candidates
}

pub fn system_candidates(path_text: &str, win32: bool, program_files: &str, program_files_x86: &str) -> Vec<String> {
    let mut candidates = path_candidates(path_text, win32);
    if win32 {
        if !program_files.is_empty() {
            candidates.push(join_path(program_files, "cloudflared\\cloudflared.exe", win32));
        }
        if !program_files_x86.is_empty() {
            candidates.push(join_path(program_files_x86, "cloudflared\\cloudflared.exe", win32));
        }
    } else {
        candidates.push(join_path("/opt/homebrew/bin", "cloudflared", win32));
        candidates.push(join_path("/usr/local/bin", "cloudflared", win32));
        candidates.push(join_path("/usr/bin", "cloudflared", win32));
    }
    deduplicate(candidates)
}

fn continuation(byte: u8) -> bool {
    (128..192).contains(&byte)
}

fn next_boundary(text: &str, start: usize) -> usize {
    let mut i = start;
    while i < text.len() && continuation(text.as_bytes()[i]) {
        i += 1;
    }
    i
}

fn concat(left: &str, right: &str) -> String {
    let mut out = String::with_capacity(left.len() + right.len());
    out.push_str(left);
    out.push_str(right);
    out
}

pub fn tail_cap(prev: &str, chunk: &str) -> String {
    let cut = (prev.len() + chunk.len()).saturating_sub(65536);
    if cut < prev.len() {
        let at = next_boundary(prev, cut);
        return concat(&prev[at..], chunk);
    }
    let at = next_boundary(chunk, cut - prev.len());
    concat("", &chunk[at..])
}

pub fn pick_index(app_ok: i64, oks: &[i64]) -> i64 {
    if app_ok == 1 {
        return 0;
    }
    let mut i = 0;
    while i < oks.len() {
        if oks[i] == 1 {
            return (i + 1) as i64;
        }
        i += 1;
    }
    -1
}
