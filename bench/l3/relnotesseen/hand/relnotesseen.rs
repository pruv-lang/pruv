// LMAP-CN hand Rust: Lair f5eacd9d src/backend/release-notes-state.ts (RELEASE_VERSION_PATTERN, readReleaseNotesSetting,
// releaseNotesView). The host reads the `unknown` value (`isRecord` stays there) and passes per-field params; the object
// results are a kind code plus per-field entries. root.pruv has the same fns in the same order.

// /^\d{1,5}\.\d{1,5}\.\d{1,5}$/ (no `u` flag: `\d` is ASCII 0-9): three runs of 1..5 digits joined by '.', nothing else.
pub fn release_version_ok(s: &str) -> bool {
    let b = s.as_bytes();
    let n = b.len();
    let mut k = 0;
    let mut part = 0;
    while part < 3 {
        let start = k;
        while k < n && b[k] >= 48 && b[k] <= 57 {
            k += 1;
        }
        if k - start < 1 || k - start > 5 {
            return false;
        }
        part += 1;
        if part < 3 {
            if k >= n || b[k] != 46 {
                return false;
            }
            k += 1;
        }
    }
    k == n
}

// typeof value.seen === 'string' && (value.seen === '' || RELEASE_VERSION_PATTERN.test(value.seen)), inside isRecord(value)
fn seen_kept(is_record: bool, seen_is_string: bool, seen: &str) -> bool {
    is_record && seen_is_string && (seen.len() == 0 || release_version_ok(seen))
}

// readReleaseNotesSetting: 0 `{}`, 1 `{ releaseNotes: { seen } }`, 2 `{ releaseNotes: { showAfterUpdate: false } }`, 3 both
pub fn release_notes_read_kind(is_record: bool, seen_is_string: bool, seen: &str, show_is_false: bool) -> i64 {
    if !is_record {
        return 0;
    }
    let mut kind = 0;
    if seen_kept(is_record, seen_is_string, seen) {
        kind += 1;
    }
    if show_is_false {
        kind += 2;
    }
    kind
}

// readReleaseNotesSetting: releaseNotes.seen when kept, else ''
pub fn release_notes_read_seen(is_record: bool, seen_is_string: bool, seen: &str, show_is_false: bool) -> String {
    let _ = show_is_false;
    if seen_kept(is_record, seen_is_string, seen) {
        return seen.to_string();
    }
    String::new()
}

// releaseNotesView: value?.seen ?? null (the host lends the setting's `Option<String>`)
pub fn release_notes_view_seen(seen: &Option<String>) -> Option<String> {
    match seen {
        None => None,
        Some(s) => Some(s.to_string()),
    }
}

// the same as a (has, seen) pair (rs/llvm stand-in while it refuses an `Option<String>` entry param, LGOPTSTR-L1)
pub fn release_notes_view_seen_pair(has: bool, seen: &str) -> Option<String> {
    if !has {
        return None;
    }
    Some(seen.to_string())
}

// releaseNotesView: value?.showAfterUpdate !== false (set: the field is present)
pub fn release_notes_view_show(set: bool, show: bool) -> bool {
    !(set && !show)
}
