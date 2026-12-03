// LMAP-Y hand Rust, host entries of piece 1 (the Pruv twin is cmp.pruv).
// A Pruv entry cannot take a user enum (LMAPK-N2), so the platform comes in as a code (form::platform_of) and the
// comparison goes out as a code: 0 same, 1 case, 2 different.
use super::form::{self, PathComparison};

pub fn windows_form(path: &str) -> Option<String> {
    form::windows_form(path)
}

pub fn compare_paths(actual: &str, given: &str, platform: i64) -> i64 {
    match form::compare_paths(actual, given, form::platform_of(platform)) {
        PathComparison::Same => 0,
        PathComparison::Case => 1,
        PathComparison::Different => 2,
    }
}

pub fn same_path(actual: &str, given: &str, platform: i64) -> bool {
    form::same_path(actual, given, form::platform_of(platform))
}

pub fn within_key(root_key: &str, path_key: &str, allow_same: bool, platform: i64) -> bool {
    form::within_key(root_key, path_key, allow_same, form::platform_of(platform))
}
