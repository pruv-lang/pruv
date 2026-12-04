// LMAP-DC hand Rust, shared piece: src/backend/sensitive-paths.ts at Lair 0db0d8f2
//   folded (32); the tables live in list.rs, their only user.
// withinKey (path-compare.ts 98) and PathPlatform are copied unchanged from bench/l3/pathcmp/hand/form.rs.
// Strings are UTF-8 and read as bytes. Case folding is ASCII only (TS toLowerCase is Unicode, KD-1).

// ---------------------------------------------------------------- copied unchanged from pathcmp/hand/form.rs
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PathPlatform {
    Win32,
    Darwin,
    Other,
}

// withinKey: equal keys -> allow_same; else path_key starts with root_key plus one separator (root_key itself when it
// already ends with the separator).
pub fn within_key(root_key: &str, path_key: &str, allow_same: bool, platform: PathPlatform) -> bool {
    if root_key == path_key {
        return allow_same;
    }
    let sep = if platform == PathPlatform::Win32 { b'\\' } else { b'/' };
    let r = root_key.as_bytes();
    let p = path_key.as_bytes();
    if !r.is_empty() && r[r.len() - 1] == sep {
        return p.starts_with(r);
    }
    p.len() > r.len() && p.starts_with(r) && p[r.len()] == sep
}
// ---------------------------------------------------------------- end of the copy

// Platform code of this bundle's entries: 0 darwin, 1 win32, 2 linux, 3 (or anything else) other.
pub fn platform_of(code: i64) -> PathPlatform {
    if code == 1 {
        PathPlatform::Win32
    } else if code == 0 {
        PathPlatform::Darwin
    } else {
        PathPlatform::Other
    }
}

// folded: ASCII lower case on darwin / win32, the path as given elsewhere.
pub fn folded(path: &str, platform: i64) -> String {
    if platform == 0 || platform == 1 {
        return path.to_ascii_lowercase();
    }
    path.to_string()
}
