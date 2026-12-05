// LMAP-EU hand Rust (written first): Lair 5ee126a9 src/backend/restore.ts (the decision halves of safeEntry,
// inspectRecordsBackup's manifest shape and file list, findJobUpgradeBackup, applied / applyRestorePlan, leftoverContents,
// listRestoreLeftovers' order, removeRestoreLeftover, readLastRestore) and src/backend/backup.ts (tagOutcome,
// backupOutcomeOf, UPDATE_JOB_ID, upgradeBackupFolder, upgradeBackupName). The host passes per-field values and flags
// (README.md "Entries"). `iso_parse` / `digits` / `days_from_civil` are copied unchanged from
// bench/l3/recordpick/hand/recordpick.rs (the hand side of `ms_from_iso`).
#![allow(dead_code)]

const DAY_MS: i64 = 86_400_000;

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn digits(b: &[u8], at: usize, n: usize) -> Option<i64> {
    let mut v = 0;
    for &c in &b[at..at + n] {
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (c - b'0') as i64;
    }
    Some(v)
}

fn iso_parse(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    let n = b.len();
    if ![10, 20, 24, 25, 29].contains(&n) || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, m, d) = (digits(b, 0, 4)?, digits(b, 5, 2)?, digits(b, 8, 2)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = days_from_civil(y, m, d) * DAY_MS;
    if n == 10 {
        return Some(day);
    }
    if b[10] != b'T' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let (h, mi, s) = (digits(b, 11, 2)?, digits(b, 14, 2)?, digits(b, 17, 2)?);
    if h > 24 || mi > 59 || s > 59 {
        return None;
    }
    let mut zone = 19;
    let mut f = 0;
    if n == 24 || n == 29 {
        if b[19] != b'.' {
            return None;
        }
        f = digits(b, 20, 3)?;
        zone = 23;
    }
    if h == 24 && (mi | s | f) != 0 {
        return None;
    }
    let off = if n == 20 || n == 24 {
        if b[zone] != b'Z' {
            return None;
        }
        0
    } else {
        let sign = match b[zone] { b'+' => 1, b'-' => -1, _ => return None };
        if b[zone + 3] != b':' {
            return None;
        }
        let (oh, om) = (digits(b, zone + 1, 2)?, digits(b, zone + 4, 2)?);
        if oh > 23 || om > 59 {
            return None;
        }
        sign * (oh * 3_600_000 + om * 60_000)
    };
    Some(day + h * 3_600_000 + mi * 60_000 + s * 1000 + f - off)
}

// STORE_VERSION (store.ts:6066)
pub fn store_version() -> i64 {
    66
}

// ARCHIVE_VERSION (migrate/archive-db.ts:10)
pub fn archive_version() -> i64 {
    1
}

// MANIFEST_LIMIT (restore.ts:20), in UTF-16 units of the manifest text
pub fn manifest_limit() -> i64 {
    50 * 1024 * 1024
}

// the UTF-16 length of a UTF-8 text: one unit per non-continuation byte, two for a 4-byte lead
fn utf16_len(b: &[u8]) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] & 0xC0 != 0x80 {
            n += 1;
        }
        if b[i] >= 0xF0 {
            n += 1;
        }
        i += 1;
    }
    n
}

fn hex_lower(c: u8) -> bool {
    c.is_ascii_digit() || (b'a'..=b'f').contains(&c)
}

// `/^[a-f\d]{64}$/` on b[at..at + n] when n == 64
fn hex64(b: &[u8], at: usize, n: usize) -> bool {
    if n != 64 {
        return false;
    }
    let mut k = 0;
    while k < 64 {
        if !hex_lower(b[at + k]) {
            return false;
        }
        k += 1;
    }
    true
}

// safeEntry: a manifest file path under archive/ (when the manifest has an archive) or the four data folders
pub fn safe_entry(path: &str, archive: bool) -> bool {
    let b = path.as_bytes();
    let n = b.len();
    if n == 0 || utf16_len(b) > 4096 || b[0] == b'/' {
        return false;
    }
    let mut i = 0;
    while i < n {
        if b[i] == 0 || b[i] == b'\\' {
            return false;
        }
        i += 1;
    }
    // the first part
    let mut e = 0;
    while e < n && b[e] != b'/' {
        e += 1;
    }
    let first = &b[..e];
    if first == b"archive" {
        if !archive {
            return false;
        }
        if path == "archive/archive.sqlite" {
            return true;
        }
        // archive/files/<2 hex>/<64 hex starting with those 2>, exactly four parts
        if n != 8 + 6 + 3 + 64 || &b[8..14] != b"files/" || b[16] != b'/' {
            return false;
        }
        return hex_lower(b[14]) && hex_lower(b[15]) && hex64(b, 17, 64) && b[17] == b[14] && b[18] == b[15];
    }
    if first != b"attachments" && first != b"outcomes" && first != b"project-sources" && first != b"boards" {
        return false;
    }
    if e == n {
        return false;
    }
    // every later part non-empty and not starting with '.'
    let mut s = e + 1;
    while s <= n {
        if s == n || b[s] == b'/' || b[s] == b'.' {
            return false;
        }
        let mut t = s;
        while t < n && b[t] != b'/' {
            t += 1;
        }
        if t == n {
            return true;
        }
        s = t + 1;
    }
    true
}

// one manifest file item (restore.ts:127): the host passes "" for a non-string path or sha256
pub fn file_item_ok(path: &str, size_safe: bool, sha: &str, archive: bool) -> bool {
    safe_entry(path, archive) && !(archive && path == "archive/archive.sqlite") && size_safe
        && hex64(sha.as_bytes(), 0, sha.len())
}

// `bytes += file.size` over the checked files; -1 past 2^62 (README KD-3)
pub fn bytes_sum(sizes: &[i64]) -> i64 {
    let mut s: i64 = 0;
    let mut k = 0;
    while k < sizes.len() {
        s += sizes[k];
        if s > 4_611_686_018_427_387_904 {
            return -1;
        }
        k += 1;
    }
    s
}

// inspectRecordsBackup's manifest checks in the TS order. Codes: 0 ok, 1 notManifest, 2 notOurManifest,
// 3 backupUnverified, 4 attachmentsShape, 5 newerBackup, 6 archiveShape, 7 archiveNewer, 8 TypeError (a `null` manifest).
// Texts are "" when the field is not a string; `uv_ceil` is ceil(database.userVersion) clamped to i64.
pub fn manifest_code(raw_units: i64, parsed: bool, is_null: bool, format: &str, version_one: bool, db_truthy: bool,
                     db_file: &str, uv_is_num: bool, tables_truthy: bool, files_array: bool, created_is_str: bool,
                     integrity: &str, matches_true: bool, missing_array: bool, uv_ceil: i64, ar_present: bool,
                     ar_object: bool, ar_file: &str, ar_uv_safe: bool, ar_uv: i64, ar_integrity_is_str: bool,
                     ar_integrity: &str, ar_size_safe: bool, ar_sha: &str, ar_files_safe: bool) -> i64 {
    if raw_units > manifest_limit() || !parsed {
        return 1;
    }
    if is_null {
        return 8;
    }
    if format != "lair-next-records-backup" || !version_one || !db_truthy || db_file != "lair.sqlite" || !uv_is_num
        || !tables_truthy || !files_array || !created_is_str {
        return 2;
    }
    if integrity != "ok" || !matches_true {
        return 3;
    }
    if !missing_array {
        return 4;
    }
    if uv_ceil > store_version() {
        return 5;
    }
    if ar_present {
        if !ar_object || ar_file != "archive/archive.sqlite" || !ar_uv_safe || ar_uv < 0 || !ar_integrity_is_str
            || !ar_size_safe || !hex64(ar_sha.as_bytes(), 0, ar_sha.len()) || !ar_files_safe {
            return 6;
        }
        if ar_integrity != "ok" {
            return 3;
        }
        if ar_uv > archive_version() {
            return 7;
        }
    }
    0
}

// the table digest compare (restore.ts:146 and :420): every name of either side has the same rows and sha256.
// a side: rows (i64::MIN undefined, i64::MIN + 1 a non-integer), sha kind (0 undefined, 1 string, 2 other) + text.
// b (the digest) has integer rows and string sha256 for every name it lists.
pub fn tables_match(a_names: &[String], a_rows: &[i64], a_sha_kind: &[i64], a_sha: &[String], b_names: &[String],
                    b_rows: &[i64], b_sha: &[String]) -> bool {
    let mut i = 0;
    while i < a_names.len() {
        let mut j = 0;
        while j < b_names.len() && b_names[j] != a_names[i] {
            j += 1;
        }
        if j == b_names.len() {
            if a_rows[i] != i64::MIN || a_sha_kind[i] != 0 {
                return false;
            }
        } else if a_rows[i] != b_rows[j] || a_sha_kind[i] != 1 || a_sha[i] != b_sha[j] {
            return false;
        }
        i += 1;
    }
    let mut j = 0;
    while j < b_names.len() {
        let mut i = 0;
        while i < a_names.len() && a_names[i] != b_names[j] {
            i += 1;
        }
        if i == a_names.len() {
            return false;
        }
        j += 1;
    }
    true
}

// UPDATE_JOB_ID (backup.ts:520): 8-4-4-4-12 ASCII hex, either case
pub fn update_job_id(id: &str) -> bool {
    let b = id.as_bytes();
    if b.len() != 36 {
        return false;
    }
    let mut k = 0;
    while k < 36 {
        let c = b[k];
        if k == 8 || k == 13 || k == 18 || k == 23 {
            if c != b'-' {
                return false;
            }
        } else if !(c.is_ascii_digit() || (b'a'..=b'f').contains(&c) || (b'A'..=b'F').contains(&c)) {
            return false;
        }
        k += 1;
    }
    true
}

// a digit run starting at `at`: (value saturated at 2^31 - 1, end), end == at when there is none
fn digit_run(b: &[u8], at: usize) -> (i64, usize) {
    let mut v: i64 = 0;
    let mut k = at;
    while k < b.len() && b[k].is_ascii_digit() {
        v = v * 10 + (b[k] - b'0') as i64;
        if v > 2_147_483_647 {
            v = 2_147_483_647;
        }
        k += 1;
    }
    (v, k)
}

// upgradeBackupName: `^lair-backup-\d{8}-\d{6}-format(\d+)-to-(\d+)(?:-\d+)?$` -> from * 2^31 + to, or -1 (README KD-4)
pub fn upgrade_name(name: &str) -> i64 {
    let b = name.as_bytes();
    let n = b.len();
    if n < 12 + 8 + 1 + 6 + 7 || &b[..12] != b"lair-backup-" || b[20] != b'-' || &b[27..34] != b"-format" {
        return -1;
    }
    let (_, e) = digit_run(b, 12);
    if e != 20 {
        return -1;
    }
    let (_, e) = digit_run(b, 21);
    if e != 27 {
        return -1;
    }
    let (from, e) = digit_run(b, 34);
    if e == 34 || e + 4 > n || &b[e..e + 4] != b"-to-" {
        return -1;
    }
    let (to, f) = digit_run(b, e + 4);
    if f == e + 4 {
        return -1;
    }
    if f < n {
        if b[f] != b'-' {
            return -1;
        }
        let (_, g) = digit_run(b, f + 1);
        if g == f + 1 || g != n {
            return -1;
        }
    }
    from * 2_147_483_648 + to
}

// upgradeBackupFolder of a normalized path (no trailing '/', no '.' / '..' part): join(dirname, basename + suffix)
pub fn upgrade_backup_folder(dir: &str) -> String {
    let mut s = String::with_capacity(dir.len() + 24);
    s.push_str(dir);
    s.push_str(" 갱신 전 백업");
    s
}

// findJobUpgradeBackup over the readdir entries in order: the index of the picked backup, or -1.
// `kinds` / `created` / `updates` are "" when not a string; has_manifest 0 when readManifestObject gave null or threw.
pub fn job_backup_pick(job_id: &str, format: i64, names: &[String], is_dir: &[i64], has_manifest: &[i64],
                       kinds: &[String], created: &[String], created_str: &[i64], updates: &[String],
                       update_str: &[i64]) -> i64 {
    if !update_job_id(job_id) {
        return -1;
    }
    let mut best: i64 = -1;
    let mut best_at: i64 = 0;
    let mut has_other = false;
    let mut newest_other: i64 = 0;
    let mut i = 0;
    while i < names.len() {
        if is_dir[i] == 1 {
            let nm = upgrade_name(&names[i]);
            if nm >= 0 && nm % 2_147_483_648 == format && has_manifest[i] == 1 && kinds[i] == "lair-next-records-backup"
                && created_str[i] == 1 {
                if let Some(at) = iso_parse(&created[i]) {
                    if update_str[i] != 1 || updates[i] != job_id {
                        if !has_other || at > newest_other {
                            newest_other = at;
                        }
                        has_other = true;
                    } else if nm / 2_147_483_648 <= store_version() && (best < 0 || at > best_at) {
                        best = i as i64;
                        best_at = at;
                    }
                }
            }
        }
        i += 1;
    }
    if best >= 0 && (!has_other || newest_other <= best_at) {
        return best;
    }
    -1
}

// applyRestorePlan's plan.backup check: posix `isAbsolute(p) && normalize(p) === p`
pub fn plan_path_ok(path: &str) -> bool {
    let b = path.as_bytes();
    let n = b.len();
    if n == 0 || b[0] != b'/' {
        return false;
    }
    let mut s = 1;
    while s < n {
        let mut t = s;
        while t < n && b[t] != b'/' {
            t += 1;
        }
        let len = t - s;
        if len == 0 || (len == 1 && b[s] == b'.') || (len == 2 && b[s] == b'.' && b[s + 1] == b'.') {
            return false;
        }
        s = t + 1;
    }
    true
}

// `backup.path === data || backup.path.startsWith(data + sep)` (posix sep)
pub fn inside_data(path: &str, data: &str) -> bool {
    let (p, d) = (path.as_bytes(), data.as_bytes());
    if p == d {
        return true;
    }
    p.len() > d.len() && &p[..d.len()] == d && p[d.len()] == b'/'
}

// applyRestorePlan's result: -1 null (no plan), else key * 8 + outcome * 2 + ok.
// read: 0 ENOENT, 1 unreadable, 2 parsed; fail_at: 0 none, 1 before the swap, 2 after it.
// keys: 1 planUnreadable, 2 interruptedStuck, 3 interruptedRolledBack, 4 restored, 5 failedRolledBack, 6 failedStuck;
// outcomes: 0 restored, 1 rolled-back, 2 stuck.
pub fn apply_result(read: i64, swapping_phase: bool, fail_at: i64, rollback_failed: bool) -> i64 {
    if read == 0 {
        return -1;
    }
    if read == 1 {
        return 1 * 8 + 1 * 2;
    }
    if swapping_phase {
        if rollback_failed {
            return 2 * 8 + 2 * 2;
        }
        return 3 * 8 + 1 * 2;
    }
    if fail_at == 0 {
        return 4 * 8 + 0 * 2 + 1;
    }
    if fail_at == 2 && rollback_failed {
        return 6 * 8 + 2 * 2;
    }
    5 * 8 + 1 * 2
}

// LEFTOVER: `^\.restore-(old|staging)-(\d{8})-(\d{6})$` -> stamp (14 digits as one number) * 2 + kind (0 old, 1 staging).
// The clamp never fires on 14 digits (it mirrors the port's loop bound).
pub fn leftover_parse(name: &str) -> i64 {
    let b = name.as_bytes();
    let n = b.len();
    if n < 9 || &b[..9] != b".restore-" {
        return -1;
    }
    let (kind, at) = if n >= 13 && &b[9..13] == b"old-" {
        (0, 13)
    } else if n >= 17 && &b[9..17] == b"staging-" {
        (1, 17)
    } else {
        return -1;
    };
    if n != at + 15 || b[at + 8] != b'-' {
        return -1;
    }
    let mut v: i64 = 0;
    let mut k = at;
    while k < n {
        if k != at + 8 {
            if !b[k].is_ascii_digit() {
                return -1;
            }
            v = v * 10 + (b[k] - b'0') as i64;
            if v > 99_999_999_999_999 {
                v = 99_999_999_999_999;
            }
        }
        k += 1;
    }
    v * 2 + kind
}

fn has_prefix(b: &[u8], p: &[u8]) -> bool {
    if b == p {
        return true;
    }
    if b.len() > p.len() && &b[..p.len()] == p && b[p.len()] == b'-' {
        return true;
    }
    b.len() >= p.len() + 5 && &b[..p.len()] == p && &b[p.len()..p.len() + 5] == b".new-"
}

// leftoverContents' `has` per part of one name: bit 0 lair.sqlite, 1 attachments, 2 outcomes, 3 project-sources,
// 4 boards, 5 archive
pub fn leftover_bits(name: &str) -> i64 {
    let b = name.as_bytes();
    let mut bits = 0;
    if has_prefix(b, b"lair.sqlite") {
        bits |= 1;
    }
    if has_prefix(b, b"attachments") {
        bits |= 2;
    }
    if has_prefix(b, b"outcomes") {
        bits |= 4;
    }
    if has_prefix(b, b"project-sources") {
        bits |= 8;
    }
    if has_prefix(b, b"boards") {
        bits |= 16;
    }
    if has_prefix(b, b"archive") {
        bits |= 32;
    }
    bits
}

// leftoverContents: the parts any name of the folder has
pub fn leftover_contents(names: &[String]) -> i64 {
    let mut bits = 0;
    let mut k = 0;
    while k < names.len() {
        bits |= leftover_bits(&names[k]);
        k += 1;
    }
    bits
}

// listRestoreLeftovers' order: indices newest first, ties keep the earlier (stable bottom-up merge sort, README KD-2)
pub fn leftover_order(ms: &[i64]) -> Vec<i64> {
    let n = ms.len();
    let mut order: Vec<i64> = Vec::with_capacity(n);
    let mut k = 0;
    while k < n {
        order.push(k as i64);
        k += 1;
    }
    let mut width = 1;
    while width < n {
        let mut next: Vec<i64> = Vec::with_capacity(n);
        let mut lo = 0;
        while lo < n {
            let mid = if lo + width < n { lo + width } else { n };
            let hi = if lo + 2 * width < n { lo + 2 * width } else { n };
            let (mut a, mut b) = (lo, mid);
            while a < mid || b < hi {
                if b == hi || (a < mid && ms[order[a] as usize] >= ms[order[b] as usize]) {
                    next.push(order[a]);
                    a += 1;
                } else {
                    next.push(order[b]);
                    b += 1;
                }
            }
            lo = hi;
        }
        order = next;
        width *= 2;
    }
    order
}

// removeRestoreLeftover's checks: 1 pick, 2 planned, 3 gone, 4 rethrow, 5 notLeftover, 0 go on.
// lstat_state: 0 ok, 1 ENOENT, 2 another error; the name is "" when it is not a string.
pub fn remove_code(name: &str, plan_exists: bool, lstat_state: i64, is_dir: bool, is_link: bool, real_same: bool) -> i64 {
    if leftover_parse(name) < 0 {
        return 1;
    }
    if plan_exists {
        return 2;
    }
    if lstat_state == 1 {
        return 3;
    }
    if lstat_state != 0 {
        return 4;
    }
    if !is_dir || is_link || !real_same {
        return 5;
    }
    0
}

// readLastRestore's outcome: restored 0, rolled-back 1, stuck 2, else -1 (left out)
pub fn restore_outcome(text: &str) -> i64 {
    if text == "restored" {
        return 0;
    }
    if text == "rolled-back" {
        return 1;
    }
    if text == "stuck" {
        return 2;
    }
    -1
}

// tagOutcome: tag a non-null object that has no `backupOutcome` key yet
pub fn tag_outcome(is_object: bool, has_key: bool) -> bool {
    is_object && !has_key
}

// backupOutcomeOf: the value is used when its `kind` is a string
pub fn outcome_of(kind_is_str: bool) -> bool {
    kind_is_str
}
