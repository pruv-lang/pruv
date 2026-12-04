// LMAP-DC hand Rust, check piece: src/backend/sensitive-paths.ts at Lair 0db0d8f2
//   folded (32) as an entry, sensitivePath (83), sensitiveFolderCheck (96), isToolResultFile (73).
// The host makes the keys (target list -> realOr -> folded -> insideKey, nulls dropped) and the subject key
// (insideKey(folded(realPath))); a null subject key is `false` in the host and never reaches these entries.
use super::paths::{folded, platform_of, within_key};

pub fn fold(path: &str, platform: i64) -> String {
    folded(path, platform)
}

// keys.some(target => withinKey(target, subjectKey, true, platform))
pub fn sensitive_path(keys: &Vec<String>, subject_key: &str, platform: i64) -> bool {
    let p = platform_of(platform);
    for target in keys.iter() {
        if within_key(target, subject_key, true, p) {
            return true;
        }
    }
    false
}

// the closure of sensitiveFolderCheck: a target inside the folder counts too
pub fn sensitive_folder(keys: &Vec<String>, subject_key: &str, platform: i64) -> bool {
    let p = platform_of(platform);
    for target in keys.iter() {
        if within_key(target, subject_key, true, p) || within_key(subject_key, target, true, p) {
            return true;
        }
    }
    false
}

// /\.(?:png|jpe?g|gif|webp)$/i on bytes (ASCII case folding, as the non-unicode /i regex does for these letters)
fn image_name(path: &str) -> bool {
    let b = path.as_bytes();
    let ends = |ext: &[u8]| b.len() >= ext.len() && b[b.len() - ext.len()..].eq_ignore_ascii_case(ext);
    ends(b".png") || ends(b".jpg") || ends(b".jpeg") || ends(b".gif") || ends(b".webp")
}

// parts = rel.split(sep): parts[0] === 'engine-homes' && parts.length >= 4
//   && parts.slice(2, -1).includes('tool-results') && !parts.includes('..'), in one scan.
fn tool_result_rel(rel: &str, sep: u8) -> bool {
    let b = rel.as_bytes();
    let mut index = 0usize; // part number
    let mut start = 0usize; // first byte of the current part
    let mut first = false;
    let mut tool = 0usize; // number of 'tool-results' parts seen at index >= 2 (the last part is removed at the end)
    let mut last_tool = false;
    for i in 0..=b.len() {
        if i < b.len() && b[i] != sep {
            continue;
        }
        let part = &b[start..i];
        if part == b".." {
            return false;
        }
        if index == 0 {
            first = part == b"engine-homes";
        }
        last_tool = index >= 2 && part == b"tool-results";
        if last_tool {
            tool += 1;
        }
        index += 1;
        start = i + 1;
    }
    let inner = if last_tool { tool - 1 } else { tool };
    first && index >= 4 && inner > 0
}

pub fn is_tool_result_file(real_path: &str, data_dir: &Option<String>, rel_a: &str, rel_b: &Option<String>,
    platform: i64) -> bool {
    match data_dir {
        Some(dir) if !dir.is_empty() => {}
        _ => return false,
    }
    if !image_name(real_path) {
        return false;
    }
    let sep = if platform == 1 { b'\\' } else { b'/' };
    if tool_result_rel(rel_a, sep) {
        return true;
    }
    match rel_b {
        Some(rel) => tool_result_rel(rel, sep),
        None => false,
    }
}
