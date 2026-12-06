// LMAP-NV hand Rust: the pure decisions of src/backend/session-file-checks.ts at Lair ec8f9b03 (the Pruv twin is
// root.pruv). The host does every disk call and memo, maps errno strings to small ints, answers the callees (within,
// outsideProject, sensitivePath, pathState, withinPath) as flags and applies the codes to the SessionFileItem. Inputs
// and results are packed i64 (README has the bit layout). Text positions are usize (LMAPHE-S1).

// ------------------------------------------------------------------ checkSessionFileItems (38-63)
/// The verdict ladder of one item. Input bits: 0 for_restart, 1 kind_attachment, 2 mode_copy, 3 root_known, 4 in_root,
/// 5 outside_project, 6 has_info (lstat succeeded), 7 info_is_file, 8 info_is_link, 9-10 errno (0 other, 1 denied,
/// 2 missing; only read when there is no info), 11 read_denied, 12 via_generated, 13 sensitive, 14 path_state_ok,
/// 15 kind_result. Result bits: 0 available, 1-2 problem (0 none, 1 denied, 2 missing), 3-4 note (0 none, 1 sensitive,
/// 2 outside), 5 modified_at set, 6 size set.
pub fn file_verdict(flags: i64) -> i64 {
    let for_restart = (flags & 1) != 0;
    let kind_attachment = (flags & 2) != 0;
    let mode_copy = (flags & 4) != 0;
    let root_known = (flags & 8) != 0;
    let in_root = (flags & 16) != 0;
    let outside_project = (flags & 32) != 0;
    let has_info = (flags & 64) != 0;
    let info_is_file = (flags & 128) != 0;
    let info_is_link = (flags & 256) != 0;
    let errno = (flags >> 9) & 3;
    let read_denied = (flags & 2048) != 0;
    let via_generated = (flags & 4096) != 0;
    let sensitive = (flags & 8192) != 0;
    let path_state_ok = (flags & 16384) != 0;
    let kind_result = (flags & 32768) != 0;
    let outside = !for_restart && !(kind_attachment && mode_copy) && !(root_known && (in_root || outside_project));
    let mut available = has_info && info_is_file && !info_is_link;
    let mut problem = 0;
    if !has_info {
        if errno == 1 {
            problem = 1;
        } else if errno == 2 {
            problem = 2;
        }
    }
    if available && read_denied {
        available = false;
        problem = 1;
    }
    let copied = kind_attachment && mode_copy;
    let mut note = 0;
    if !via_generated {
        if available && !copied {
            if sensitive {
                available = false;
                note = 1;
            } else if outside && !path_state_ok {
                available = false;
            } else if outside {
                note = 2;
            }
        } else if outside && available {
            note = 2;
        }
    }
    let mut code = problem * 2 + note * 8;
    if available {
        code += 1;
    }
    if has_info {
        code += 32;
    }
    if available && kind_result {
        code += 64;
    }
    code
}

// ------------------------------------------------------------------ placeFileItems (71-90)
/// Input bits: 0 has_root, 1 within_root (withinPath(root, folder)), 2 under_temp (some temp folder holds the folder).
/// Result bits: 0 inside, 1 temporary (not inside and under a temp folder).
pub fn place_flags(bits: i64) -> i64 {
    let inside = (bits & 1) != 0 && (bits & 2) != 0;
    let under_temp = (bits & 4) != 0;
    if inside {
        return 1;
    }
    if under_temp {
        return 2;
    }
    0
}

/// The place folder: inside -> the folder relative to the root with '/' separators ('' for the root itself); else the
/// real folder as is. `relative` of two real paths is the tail after the root and its separator. A malformed pair
/// (the host never passes one) gives ''.
pub fn place_folder(inside: i64, root: &str, folder: &str, sep_is_slash: i64) -> String {
    if inside == 0 {
        return String::from(folder);
    }
    let sep: u8 = if sep_is_slash != 0 { b'/' } else { b'\\' };
    let rb = root.as_bytes();
    let fb = folder.as_bytes();
    let mut start = rb.len();
    if !rb.is_empty() && rb[rb.len() - 1] != sep {
        start += 1;
    }
    if start >= fb.len() || !folder.is_char_boundary(start) {
        return String::new();
    }
    let mut out = String::with_capacity(fb.len() - start);
    let mut a = start;
    let mut k = start;
    while k < fb.len() {
        if fb[k] == b'\\' && sep_is_slash == 0 {
            out.push_str(&folder[a..k]);
            out.push('/');
            a = k + 1;
        }
        k += 1;
    }
    out.push_str(&folder[a..]);
    out
}
