// LMAP-CU hand Rust: Lair 17101ad5 src/logic/update-why.ts (whole file: `MAX_DEPTH` l3, `updateWhyText` l12-14,
// private `whyAt` l16-37) with `UPDATE_WHY_PARAMS` of src/shared/app-update.ts l6-60 as a table fn. The host walks the
// `unknown` value and passes per-level arrays (README "Host part"); the check runs top-down as a loop over at most 3
// levels (index 3 = depth 4 > MAX_DEPTH), then one builder writes the text with the fixed formatter
// `settingsPanels.update.why.<code>` + `|name=value` per name in the table's order (r = the inner text).

// MAX_DEPTH (update-why.ts l3)
pub fn max_depth() -> i64 {
    3
}

// the dictionary key prefix (update-why.ts l36)
fn why_prefix() -> &'static str {
    "settingsPanels.update.why."
}

// TEXT_MAX: the catalog string push cap (2^40 bytes); a push that would cross it is skipped (one guard, the same as
// the Pruv port; no why value reaches it)
fn text_max() -> i64 {
    1099511627776
}

// out + t, unless that would cross TEXT_MAX
fn push_text(mut out: String, t: &str) -> String {
    if t.len() as i64 > text_max() - out.len() as i64 {
        return out;
    }
    out.push_str(t);
    out
}

// UPDATE_WHY_PARAMS[code] as a name-set code (app-update.ts l6-60): 0 [], 1 [a], 2 [r], 3 [a,b,c], 4 [r,a]; -1 when
// the code is not an own key (Object.hasOwn)
fn why_set(code: &str) -> i64 {
    let names: [&str; 53] = [
        "appStillRunning", "sandboxMismatch", "sandboxMove", "manifestMissing", "manifestHash", "appFileMissing",
        "appFileExtra", "appFileHash", "appCheckUnreadable", "signFail", "teamMismatch", "idMismatch",
        "prevFolderMake", "prevFolderPrepare", "prevUnexpected", "moveLogNothing", "stalePrev", "installToPrev",
        "installFolderToPrev", "moveLogRestored", "newToInstall", "stageNotWritten", "swapInterrupted",
        "failedNotEnded", "notEnded", "failedFolder", "clearNew", "prevMissing", "prevMoveFail", "helperCut",
        "swapCutNoRestore", "emptyInstall", "moveLogNoRestore", "swapFailedNoRestore", "healthMissed", "heldCut",
        "helperClaim", "prevHelperCut", "stageSwapped", "stageLaunch", "reported", "reportedDetail",
        "endBeforeHealth", "notStarted", "endNoHealth", "obsReported", "obsReportedDetail", "obsEnded", "obsMark",
        "obsMarkWin", "resumeTail", "failedKept", "registrationsFailed"
    ];
    let sets: [i64; 53] = [
        0, 0, 0, 0, 0, 1, 1, 1, 0, 1, 1, 1, 0, 1, 1, 0, 0, 0, 1, 0, 0, 0, 0, 2, 2, 2, 2, 1, 2, 1, 1, 3, 1, 1, 1, 0,
        0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 4, 1
    ];
    let mut i = 0;
    while i < names.len() {
        if code == names[i] {
            return sets[i];
        }
        i += 1;
    }
    -1
}

// names.includes('r')
fn wants_inner(set: i64) -> bool {
    set == 2 || set == 4
}

// 'a' in names
fn needs_a(set: i64) -> bool {
    set == 1 || set == 3 || set == 4
}

// 'b' in names
fn needs_b(set: i64) -> bool {
    set == 3
}

// 'c' in names
fn needs_c(set: i64) -> bool {
    set == 3
}

// one level of whyAt after the code lookup: inner present iff 'r' is named, and every named arg is an own string
fn level_ok(set: i64, has_inner: bool, arg_ok: &[bool], d: i64) -> bool {
    let b = (3 * d) as usize;
    wants_inner(set) == has_inner && (!needs_a(set) || arg_ok[b]) && (!needs_b(set) || arg_ok[b + 1])
        && (!needs_c(set) || arg_ok[b + 2])
}

// the named args of level d in the table's order, after the inner text
fn push_args(out: String, set: i64, arg_vals: &[String], d: i64) -> String {
    let b = (3 * d) as usize;
    let mut o = out;
    if needs_a(set) {
        o = push_text(o, "|a=");
        o = push_text(o, &arg_vals[b]);
    }
    if needs_b(set) {
        o = push_text(o, "|b=");
        o = push_text(o, &arg_vals[b + 1]);
    }
    if needs_c(set) {
        o = push_text(o, "|c=");
        o = push_text(o, &arg_vals[b + 2]);
    }
    o
}

// updateWhyText(why, text): `why` flattened by the host into per-level arrays
pub fn update_why_text(levels: i64, obj_ok: &[bool], codes: &[String], has_inner: &[bool], arg_ok: &[bool],
                       arg_vals: &[String]) -> Option<String> {
    let _ = levels;
    let mut sets: [i64; 3] = [0, 0, 0];
    let mut deep: i64 = -1;
    let mut d: i64 = 0;
    while d < max_depth() {
        let u = d as usize;
        if !obj_ok[u] {
            return None;
        }
        let set = why_set(&codes[u]);
        if set < 0 {
            return None;
        }
        if !level_ok(set, has_inner[u], arg_ok, d) {
            return None;
        }
        sets[u] = set;
        if !has_inner[u] {
            deep = d;
            break;
        }
        d += 1;
    }
    if deep < 0 {
        return None;
    }
    let mut out = String::new();
    let mut k: i64 = 0;
    while k <= deep {
        let prefix = why_prefix();
        out = push_text(out, prefix);
        out = push_text(out, &codes[k as usize]);
        if k < deep {
            out = push_text(out, "|r=");
        }
        k += 1;
    }
    let mut j: i64 = deep;
    while j >= 0 {
        out = push_args(out, sets[j as usize], arg_vals, j);
        j -= 1;
    }
    Some(out)
}
