// LMAP-EU / LMAP-ZI hand Rust (written first): Lair dc75b4738 src/backend/restore.ts (the decision halves of safeEntry,
// inspectRecordsBackup's manifest shape and file list, findJobUpgradeBackup, applied / applyRestorePlan, leftoverContents,
// listRestoreLeftovers' order, removeRestoreLeftover, readLastRestore) and src/backend/backup.ts (tagOutcome,
// backupOutcomeOf, UPDATE_JOB_ID, upgradeBackupFolder, upgradeBackupName). Enums for kinds and verdicts, records for the manifest facts, table rows
// and backup folders, Option for "none" (README.md "Entries"). `iso_parse` / `digits` / `days_from_civil` are copied unchanged from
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ManifestProblem { NotManifest, NotOurManifest, BackupUnverified, AttachmentsShape, NewerBackup, ArchiveShape, ArchiveNewer, TypeError }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowsKind { Undefined, NotInt, Int }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShaKind { Undefined, Str, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlanRead { Missing, Unreadable, Parsed }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FailAt { BeforeSwap, AfterSwap }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ResultKey { PlanUnreadable, InterruptedStuck, InterruptedRolledBack, Restored, FailedRolledBack, FailedStuck }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome { Restored, RolledBack, Stuck }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LeftoverKind { Old, Staging }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LstatState { Ok, Missing, Other }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RemoveStop { Pick, Planned, Gone, Rethrow, NotLeftover }

// what inspectRecordsBackup reads of a manifest. Texts are "" when the field is not a string; `uv_ceil` is
// ceil(database.userVersion) clamped to i64.
pub struct ManifestFacts {
    pub raw_units: usize,
    pub parsed: bool,
    pub is_null: bool,
    pub format: String,
    pub version_one: bool,
    pub db_truthy: bool,
    pub db_file: String,
    pub uv_is_num: bool,
    pub tables_truthy: bool,
    pub files_array: bool,
    pub created_is_str: bool,
    pub integrity: String,
    pub matches_true: bool,
    pub missing_array: bool,
    pub uv_ceil: i64,
    pub ar_present: bool,
    pub ar_object: bool,
    pub ar_file: String,
    pub ar_uv_safe: bool,
    pub ar_uv: i64,
    pub ar_integrity_is_str: bool,
    pub ar_integrity: String,
    pub ar_size_safe: bool,
    pub ar_sha: String,
    pub ar_files_safe: bool,
}

// one table of a digest: `rows` is read when rows_kind is Int, `sha` when sha_kind is Str
pub struct TableRow {
    pub name: String,
    pub rows: i64,
    pub rows_kind: RowsKind,
    pub sha_kind: ShaKind,
    pub sha: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Upgrade {
    pub from: i64,
    pub to: i64,
}

// one readdir entry of the upgrade backup folder with its manifest fields ("" when not a string); has_manifest is false
// when readManifestObject gave null or threw
pub struct BackupDir {
    pub name: String,
    pub is_dir: bool,
    pub has_manifest: bool,
    pub kind: String,
    pub created: String,
    pub created_str: bool,
    pub update: String,
    pub update_str: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ApplyResult {
    pub key: ResultKey,
    pub outcome: Outcome,
    pub ok: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Leftover {
    pub stamp: i64,
    pub kind: LeftoverKind,
}

// leftoverContents' `has` per part
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Parts {
    pub database: bool,
    pub attachments: bool,
    pub outcomes: bool,
    pub project_sources: bool,
    pub boards: bool,
    pub archive: bool,
}

// STORE_VERSION (store.ts:6107)
pub fn store_version() -> i64 {
    67
}

// ARCHIVE_VERSION (migrate/archive-db.ts:10)
pub fn archive_version() -> i64 {
    1
}

// MANIFEST_LIMIT (restore.ts:21), in UTF-16 units of the manifest text
pub fn manifest_limit() -> usize {
    50 * 1024 * 1024
}

// the UTF-16 length of a text
fn utf16_len(s: &str) -> usize {
    let mut n = 0;
    for c in s.chars() {
        n += c.len_utf16();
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
    if n == 0 || utf16_len(path) > 4096 || b[0] == b'/' {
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

// one manifest file item (restore.ts:127-130): the host passes "" for a non-string path or sha256
pub fn file_item_ok(path: &str, size_safe: bool, sha: &str, archive: bool) -> bool {
    safe_entry(path, archive) && !(archive && path == "archive/archive.sqlite") && size_safe
        && hex64(sha.as_bytes(), 0, sha.len())
}

// `bytes += file.size` over the checked files; None past 2^62 (README KD-3)
pub fn bytes_sum(sizes: &[i64]) -> Option<i64> {
    let mut s: i64 = 0;
    let mut k = 0;
    while k < sizes.len() {
        s += sizes[k];
        if s > 4_611_686_018_427_387_904 {
            return None;
        }
        k += 1;
    }
    Some(s)
}

// inspectRecordsBackup's manifest checks in the TS order; None = the manifest passes. TypeError is a `null` manifest.
pub fn manifest_problem(m: &ManifestFacts) -> Option<ManifestProblem> {
    if m.raw_units > manifest_limit() || !m.parsed {
        return Some(ManifestProblem::NotManifest);
    }
    if m.is_null {
        return Some(ManifestProblem::TypeError);
    }
    if m.format != "lair-next-records-backup" || !m.version_one || !m.db_truthy || m.db_file != "lair.sqlite" || !m.uv_is_num
        || !m.tables_truthy || !m.files_array || !m.created_is_str {
        return Some(ManifestProblem::NotOurManifest);
    }
    if m.integrity != "ok" || !m.matches_true {
        return Some(ManifestProblem::BackupUnverified);
    }
    if !m.missing_array {
        return Some(ManifestProblem::AttachmentsShape);
    }
    if m.uv_ceil > store_version() {
        return Some(ManifestProblem::NewerBackup);
    }
    if m.ar_present {
        if !m.ar_object || m.ar_file != "archive/archive.sqlite" || !m.ar_uv_safe || m.ar_uv < 0 || !m.ar_integrity_is_str
            || !m.ar_size_safe || !hex64(m.ar_sha.as_bytes(), 0, m.ar_sha.len()) || !m.ar_files_safe {
            return Some(ManifestProblem::ArchiveShape);
        }
        if m.ar_integrity != "ok" {
            return Some(ManifestProblem::BackupUnverified);
        }
        if m.ar_uv > archive_version() {
            return Some(ManifestProblem::ArchiveNewer);
        }
    }
    None
}

// the table digest compare (restore.ts:154-156 and :435): every name of either side has the same rows and sha256.
// b (the digest) has integer rows and a string sha256 for every name it lists.
pub fn tables_match(a: &[TableRow], b: &[TableRow]) -> bool {
    let mut i = 0;
    while i < a.len() {
        let x = &a[i];
        let mut j = 0;
        while j < b.len() && b[j].name != x.name {
            j += 1;
        }
        if j == b.len() {
            if x.rows_kind != RowsKind::Undefined || x.sha_kind != ShaKind::Undefined {
                return false;
            }
        } else if x.rows_kind != RowsKind::Int || x.rows != b[j].rows || x.sha_kind != ShaKind::Str || x.sha != b[j].sha {
            return false;
        }
        i += 1;
    }
    let mut j = 0;
    while j < b.len() {
        let mut i = 0;
        while i < a.len() && a[i].name != b[j].name {
            i += 1;
        }
        if i == a.len() {
            return false;
        }
        j += 1;
    }
    true
}

// the copied DB compare (restore.ts:435): schema, userVersion and the table digests
pub fn copy_matches(schema_same: bool, version_same: bool, a: &[TableRow], b: &[TableRow]) -> bool {
    schema_same && version_same && tables_match(a, b)
}

// UPDATE_JOB_ID (backup.ts:522): 8-4-4-4-12 ASCII hex, either case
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

// upgradeBackupName: `^lair-backup-\d{8}-\d{6}-format(\d+)-to-(\d+)(?:-\d+)?$` (README KD-4)
pub fn upgrade_name(name: &str) -> Option<Upgrade> {
    let b = name.as_bytes();
    let n = b.len();
    if n < 12 + 8 + 1 + 6 + 7 || &b[..12] != b"lair-backup-" || b[20] != b'-' || &b[27..34] != b"-format" {
        return None;
    }
    let (_, e) = digit_run(b, 12);
    if e != 20 {
        return None;
    }
    let (_, e) = digit_run(b, 21);
    if e != 27 {
        return None;
    }
    let (from, e) = digit_run(b, 34);
    if e == 34 || e + 4 > n || &b[e..e + 4] != b"-to-" {
        return None;
    }
    let (to, f) = digit_run(b, e + 4);
    if f == e + 4 {
        return None;
    }
    if f < n {
        if b[f] != b'-' {
            return None;
        }
        let (_, g) = digit_run(b, f + 1);
        if g == f + 1 || g != n {
            return None;
        }
    }
    Some(Upgrade { from, to })
}

// upgradeBackupFolder of a normalized path (no trailing '/', no '.' / '..' part): join(dirname, basename + suffix)
pub fn upgrade_backup_folder(dir: &str) -> String {
    let mut s = String::with_capacity(dir.len() + 24);
    s.push_str(dir);
    s.push_str(" 갱신 전 백업");
    s
}

// findJobUpgradeBackup over the readdir entries in order: the index of the picked backup
pub fn job_backup_pick(job_id: &str, format: i64, dirs: &[BackupDir]) -> Option<usize> {
    if !update_job_id(job_id) {
        return None;
    }
    let mut best: Option<usize> = None;
    let mut best_at: i64 = 0;
    let mut newest_other: Option<i64> = None;
    let mut i = 0;
    while i < dirs.len() {
        let d = &dirs[i];
        if d.is_dir {
            if let Some(nm) = upgrade_name(&d.name) {
                if nm.to == format && d.has_manifest && d.kind == "lair-next-records-backup" && d.created_str {
                    if let Some(at) = iso_parse(&d.created) {
                        if !d.update_str || d.update != job_id {
                            if newest_other.map_or(true, |n| at > n) {
                                newest_other = Some(at);
                            }
                        } else if nm.from <= store_version() && (best.is_none() || at > best_at) {
                            best = Some(i);
                            best_at = at;
                        }
                    }
                }
            }
        }
        i += 1;
    }
    if newest_other.map_or(false, |n| n > best_at) {
        return None;
    }
    best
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

// inspectRecordsBackup's first check (restore.ts:94-98, posix sep): the folder is the data folder or under it; a `data`
// that already ends in the separator is the prefix as it is
pub fn inside_data(path: &str, data: &str) -> bool {
    let (p, d) = (path.as_bytes(), data.as_bytes());
    if p == d {
        return true;
    }
    if d.ends_with(b"/") {
        return p.starts_with(d);
    }
    p.len() > d.len() && &p[..d.len()] == d && p[d.len()] == b'/'
}

// requireSameRecordsBackup (restore.ts:184-188): the same folder and the same fingerprint (the host computes it)
pub fn same_backup(path: &str, plan_path: &str, fingerprint: &str, plan_fingerprint: &str) -> bool {
    path == plan_path && fingerprint == plan_fingerprint
}

// applyRestorePlan's result; None = no plan
pub fn apply_result(read: PlanRead, swapping_phase: bool, fail_at: Option<FailAt>, rollback_failed: bool) -> Option<ApplyResult> {
    if read == PlanRead::Missing {
        return None;
    }
    if read == PlanRead::Unreadable {
        return Some(ApplyResult { key: ResultKey::PlanUnreadable, outcome: Outcome::RolledBack, ok: false });
    }
    if swapping_phase {
        if rollback_failed {
            return Some(ApplyResult { key: ResultKey::InterruptedStuck, outcome: Outcome::Stuck, ok: false });
        }
        return Some(ApplyResult { key: ResultKey::InterruptedRolledBack, outcome: Outcome::RolledBack, ok: false });
    }
    match fail_at {
        None => Some(ApplyResult { key: ResultKey::Restored, outcome: Outcome::Restored, ok: true }),
        Some(at) => {
            if at == FailAt::AfterSwap && rollback_failed {
                return Some(ApplyResult { key: ResultKey::FailedStuck, outcome: Outcome::Stuck, ok: false });
            }
            Some(ApplyResult { key: ResultKey::FailedRolledBack, outcome: Outcome::RolledBack, ok: false })
        }
    }
}

// LEFTOVER: `^\.restore-(old|staging)-(\d{8})-(\d{6})$` -> the kind and the stamp (14 digits as one number).
// The clamp never fires on 14 digits (it mirrors the port's loop bound).
pub fn leftover_parse(name: &str) -> Option<Leftover> {
    let b = name.as_bytes();
    let n = b.len();
    if n < 9 || &b[..9] != b".restore-" {
        return None;
    }
    let (kind, at) = if n >= 13 && &b[9..13] == b"old-" {
        (LeftoverKind::Old, 13)
    } else if n >= 17 && &b[9..17] == b"staging-" {
        (LeftoverKind::Staging, 17)
    } else {
        return None;
    };
    if n != at + 15 || b[at + 8] != b'-' {
        return None;
    }
    let mut v: i64 = 0;
    let mut k = at;
    while k < n {
        if k != at + 8 {
            if !b[k].is_ascii_digit() {
                return None;
            }
            v = v * 10 + (b[k] - b'0') as i64;
            if v > 99_999_999_999_999 {
                v = 99_999_999_999_999;
            }
        }
        k += 1;
    }
    Some(Leftover { stamp: v, kind })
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

// leftoverContents' `has` per part of one name
pub fn leftover_parts(name: &str) -> Parts {
    let b = name.as_bytes();
    Parts {
        database: has_prefix(b, b"lair.sqlite"),
        attachments: has_prefix(b, b"attachments"),
        outcomes: has_prefix(b, b"outcomes"),
        project_sources: has_prefix(b, b"project-sources"),
        boards: has_prefix(b, b"boards"),
        archive: has_prefix(b, b"archive"),
    }
}

// leftoverContents: the parts any name of the folder has
pub fn leftover_contents(names: &[String]) -> Parts {
    let mut all = Parts { database: false, attachments: false, outcomes: false, project_sources: false, boards: false, archive: false };
    let mut k = 0;
    while k < names.len() {
        let p = leftover_parts(&names[k]);
        all = Parts {
            database: all.database || p.database,
            attachments: all.attachments || p.attachments,
            outcomes: all.outcomes || p.outcomes,
            project_sources: all.project_sources || p.project_sources,
            boards: all.boards || p.boards,
            archive: all.archive || p.archive,
        };
        k += 1;
    }
    all
}

// listRestoreLeftovers' order, removeRestoreLeftover, readLastRestore) and src/backend/backup.ts (tagOutcome,
// backupOutcomeOf, UPDATE_JOB_ID, upgradeBackupFolder, upgradeBackupName). Enums for kinds and verdicts, records for the manifest facts, table rows
// and backup folders, Option for "none" (README.md "Entries"). `iso_parse` / `digits` / `days_from_civil` are copied unchanged from
// bench/l3/recordpick/hand/recordpick.rs (the hand side of `ms_from_iso`).
// listRestoreLeftovers' order: indices newest first, ties keep the earlier (stable bottom-up merge sort, README KD-2)
pub fn leftover_order(ms: &[i64]) -> Vec<usize> {
    let n = ms.len();
    let mut order: Vec<usize> = Vec::with_capacity(n);
    let mut k = 0;
    while k < n {
        order.push(k);
        k += 1;
    }
    let mut width = 1;
    while width < n {
        let mut next: Vec<usize> = Vec::with_capacity(n);
        let mut lo = 0;
        while lo < n {
            let mid = if lo + width < n { lo + width } else { n };
            let hi = if lo + 2 * width < n { lo + 2 * width } else { n };
            let (mut a, mut b) = (lo, mid);
            while a < mid || b < hi {
                if b == hi || (a < mid && ms[order[a]] >= ms[order[b]]) {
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

// removeRestoreLeftover's checks; None = go on. The name is "" when it is not a string.
pub fn remove_stop(name: &str, plan_exists: bool, lstat: LstatState, is_dir: bool, is_link: bool, real_same: bool) -> Option<RemoveStop> {
    if leftover_parse(name).is_none() {
        return Some(RemoveStop::Pick);
    }
    if plan_exists {
        return Some(RemoveStop::Planned);
    }
    if lstat == LstatState::Missing {
        return Some(RemoveStop::Gone);
    }
    if lstat != LstatState::Ok {
        return Some(RemoveStop::Rethrow);
    }
    if !is_dir || is_link || !real_same {
        return Some(RemoveStop::NotLeftover);
    }
    None
}

// readLastRestore's outcome; None is left out
pub fn restore_outcome(text: &str) -> Option<Outcome> {
    if text == "restored" {
        return Some(Outcome::Restored);
    }
    if text == "rolled-back" {
        return Some(Outcome::RolledBack);
    }
    if text == "stuck" {
        return Some(Outcome::Stuck);
    }
    None
}

// tagOutcome: tag a non-null object that has no `backupOutcome` key yet
pub fn tag_outcome(is_object: bool, has_key: bool) -> bool {
    is_object && !has_key
}

// backupOutcomeOf: the value is used when its `kind` is a string
pub fn outcome_of(kind_is_str: bool) -> bool {
    kind_is_str
}
