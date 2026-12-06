// LMAP-OU hand Rust: Lair ebf521df src/backend/claude-session-end-hooks.ts, the pure parts (SessionEnd shape verdict,
// enabled-plugin fold, absolute install path rule, the hook ladder, managed settings path choice), written as a Rust
// programmer would. The host reads files, parses JSON, narrows `unknown` to shape facts and holds the path texts
// (LMAPIW-P1: the managed path is a code). Bytes are walked as u8 / usize, never widened to i64 (LMAPHE-S1).

// declaresSessionEnd l30-35: `hooks = object(body?.hooks) ?? body`, `Array.isArray(list) && list.length > 0`.
// `hooks_len` / `body_len` are the length of `SessionEnd` in `body.hooks` / in `body`, -1 when absent or not an array.
pub fn declares_end(body_is_obj: bool, hooks_is_obj: bool, hooks_len: i64, body_len: i64) -> bool {
    if !body_is_obj { return false; }
    let len = if hooks_is_obj { hooks_len } else { body_len };
    len >= 1
}

// index in `out` of the entry whose id equals ids[i], -1 when none
fn position_of(ids: &[String], out: &[i64], i: usize) -> i64 {
    let mut j = 0;
    while j < out.len() {
        if ids[out[j] as usize] == ids[i] { return j as i64; }
        j += 1;
    }
    -1
}

// enabledPluginPaths l39-44: the Set fold over the `enabledPlugins` entries of every setting in order. `ons[i]` is 1 for
// `true`, 0 for `false`, 2 for anything else. Returns, in set order, the index of the add that put each surviving id in
// (a delete then a re-add moves it to the end; adding a present id keeps its place).
pub fn enabled_order(ids: &[String], ons: &[i64]) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::new();
    let mut i = 0;
    while i < ons.len() {
        if ons[i] == 1 || ons[i] == 0 {
            let at = position_of(ids, &out, i);
            if ons[i] == 1 {
                if at < 0 { out.push(i as i64); }
            } else if at >= 0 {
                out.remove(at as usize);
            }
        }
        i += 1;
    }
    out
}

// `isAbsolute(path)` of node:path at l52: posix (win32 false) or win32 rules
pub fn install_path_ok(path: &str, win32: bool) -> bool {
    let b = path.as_bytes();
    if b.is_empty() { return false; }
    if !win32 { return b[0] == b'/'; }
    if b[0] == b'/' || b[0] == b'\\' { return true; }
    b.len() > 2 && is_alpha(b[0]) && b[1] == b':' && (b[2] == b'/' || b[2] == b'\\')
}

fn is_alpha(b: u8) -> bool { b.is_ascii_alphabetic() }

// claudeHasSessionEndHook l58-80. `settings_errored`: a settings file failed to read or parse (l63, true at l80);
// `plugin_true`: a plugin phase file declared SessionEnd or any plugin phase read failed (both give true)
pub fn hook_verdict(settings_errored: bool, disable_all: bool, any_declares: bool, plugin_true: bool) -> bool {
    if settings_errored { return true; }
    if disable_all { return false; }
    if any_declares { return true; }
    plugin_true
}

// MANAGED_SETTINGS l11-12: platform darwin 0, win32 1, linux 2, other 3..; result 0 /Library/Application Support/..., 1 C:\Program Files\..., 2 /etc/claude-code/...
pub fn managed_kind(platform: i64) -> i64 {
    if platform == 0 { return 0; }
    if platform == 1 { return 1; }
    2
}
