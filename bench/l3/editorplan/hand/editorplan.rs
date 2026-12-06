// LMAP-OF hand Rust: pure parts of src/desktop/editors.ts at Lair 33d3e35c (the open route ladder, the spawn argv, the
// mac line flag, the JetBrains id text and the first-existing pick). Host (not ported): existsSync, join / homedir,
// process.platform branches, spawn / execFile / launch, dialog, BrowserWindow, t(...) texts, shell.*, listEditors.
// Positions are usize and bytes u8, never widened to i64 beyond the entry boundary (LMAPHE-S1).
// Style codes: goto 0, colon 1, jetbrains 2. Route codes: 0 nothing, 1 reveal, 2 choose, 3 browser, 4 default,
// 5 not found, 6 open -na app --args --line N abs, 7 open -a app abs, 8 exe -g abs:N, 9 exe abs:N, 10 exe abs.

// openInEditor id ladder (155-164): 0 look the id up, 1 reveal, 2 choose (CHOOSE_EDITOR_ID), 3 browser
// (BROWSER_EDITOR_ID), 4 default.
pub fn editor_kind(id: &str) -> i64 {
    if id == "reveal" { return 1; }
    if id == "choose" { return 2; }
    if id == "browser" { return 3; }
    if id == "default" { return 4; }
    0
}

// openInEditor route (163-173): `at` is the line only when it is an integer above zero (the host passes the integer
// test as `line_given`).
pub fn open_route(editor_kind: i64, found: bool, has_exe: bool, has_app: bool, style: i64, line_given: bool, line_value: i64) -> i64 {
    if editor_kind != 0 { return editor_kind; }
    if !found { return 5; }
    let at = line_given && line_value > 0;
    if style == 2 && has_app {
        return if at { 6 } else { 7 };
    }
    if has_exe {
        if at { return if style == 0 { 8 } else { 9 }; }
        return 10;
    }
    if has_app { return 7; }
    0
}

// `abs:N` in one owned builder.
fn target_text(abs: &str, line_value: i64) -> String {
    let mut target = String::with_capacity(abs.len() + 21);
    target.push_str(abs);
    target.push(':');
    target.push_str(&line_value.to_string());
    target
}

// The argv the host spawns (167 / 170 / 172): one owned builder per element.
pub fn open_argv(route: i64, app: &str, abs: &str, line_value: i64) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    match route {
        6 => {
            out.push(String::from("-na"));
            out.push(String::from(app));
            out.push(String::from("--args"));
            out.push(String::from("--line"));
            let mut at = String::with_capacity(20);
            at.push_str(&line_value.to_string());
            out.push(at);
            out.push(String::from(abs));
        }
        7 => {
            out.push(String::from("-a"));
            out.push(String::from(app));
            out.push(String::from(abs));
        }
        8 | 9 => {
            if route == 8 { out.push(String::from("-g")); }
            out.push(target_text(abs, line_value));
        }
        10 => out.push(String::from(abs)),
        _ => {}
    }
    out
}

// macEditors line flag (35-36): `style jetbrains` or the cli exists.
pub fn mac_line_flag(style: i64, cli_exists: bool) -> i64 {
    (style == 2 || cli_exists) as i64
}

fn is_space(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

// The byte at `i` is ASCII (the proof's boundary fact): 1 when it is.
fn ascii_end(b: &[u8], i: usize) -> usize {
    (b[i] < 128) as usize
}

// End of the whitespace run that starts at the ASCII whitespace byte `i`.
fn space_end(b: &[u8], i: usize) -> usize {
    let n = b.len();
    let mut j = i + 1;
    while j < n && is_space(b[j]) && ascii_end(b, j) == 1 { j += 1; }
    j
}

// MAC_EDITORS JetBrains id (25): `jetbrains-` + the lowercased name, each whitespace run one `-`. ASCII only (KD-2):
// letters A-Z fold, the ASCII whitespace bytes 9-13 and 32 form runs, every other byte is copied.
pub fn jetbrains_id(name: &str) -> String {
    let b = name.as_bytes();
    let n = b.len();
    let mut out = String::with_capacity(n + 10);
    out.push_str("jetbrains-");
    let mut run = 0usize;
    let mut i = 0usize;
    while i < n {
        let c = b[i];
        let a = ascii_end(b, i);
        if c >= 65 && c <= 90 && a == 1 {
            out.push_str(&name[run..i]);
            out.push((c + 32) as char);
            i += 1;
            run = i;
        } else if is_space(c) && a == 1 {
            out.push_str(&name[run..i]);
            i = space_end(b, i);
            out.push('-');
            run = i;
        } else {
            i += 1;
        }
    }
    out.push_str(&name[run..n]);
    out
}

// windowsEditors / linuxEditors first-existing pick (52 / 59): the index of the first existing path, -1 = none.
pub fn first_existing(flags: &[i64]) -> i64 {
    let mut i = 0;
    while i < flags.len() {
        if flags[i] != 0 { return i as i64; }
        i += 1;
    }
    -1
}
