//! Hand Rust for the package / health / prune / rollback / recover picks of Lair 813f560de src/server/update.ts.
//! Bytes are walked as u8 / usize (LMAPHE-S1). Pruv's root.pruv has the same entries.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Special { Unparsed, NotPlain, ModeBits, HardLink }
pub struct SpRow { pub line: usize, pub kind: Special }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plat { LinuxX64, LinuxArm64, DarwinArm64 }
pub struct Root { pub release: i64, pub plat: Plat }

pub struct Info { pub platform: String, pub release: i64, pub build: String, pub version: String, pub store_version: i64 }
pub struct Expect { pub has_asset: bool, pub asset_build: String, pub has_feed: bool, pub release: i64, pub version: String, pub store_version: i64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageBad { NameMismatch, BuildName, AssetBuild, FeedMismatch }

pub enum JVal { Absent, Null, Text(String), Num(i64), NumOther, BoolT, BoolF, Obj, Other }
pub struct Status { pub running: bool, pub boot_nonce: JVal, pub backend_ready: bool, pub build: JVal, pub release: JVal, pub remote_state: JVal, pub web_ready: bool }
pub struct Want { pub build: String, pub release: i64, pub not_boot: Option<String>, pub remote_on: bool }
pub struct Health { pub not_running: bool, pub same_boot: bool, pub backend: bool, pub version: bool, pub remote: bool, pub web: bool }

pub struct VName { pub name: String, pub dir: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PruneAct { Keep, Remove }
pub struct PRow { pub idx: usize, pub act: PruneAct }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollbackPick { TooNew, Settle, StartService }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyBad { StoreLower, NotNewer, Failed, SameFolder }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jr { Absent, Settled, Open }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase { Prepared, Draining, BackedUp, Switched, Restarting, Healthy, RolledBack, Stuck, Aborted }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HState { Running, Stopped, Unknown }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoverPick { NoJournal, SettledJournal, DataDirMismatch, StuckRollback, StuckStay, Abort, StateUnknown, CheckHealth, Unwind, RollbackStopped, SettleSwitched }

/// Byte length of a JS white space / line terminator char starting at k, 0 if none.
fn space_at(t: &[u8], k: usize) -> usize {
    let n = t.len();
    let c = t[k];
    if c == 32 || (9..=13).contains(&c) { return 1; }
    if c == 194 && k + 1 < n && t[k + 1] == 160 { return 2; }
    if k + 2 < n {
        let (d, e) = (t[k + 1], t[k + 2]);
        if (c == 225 && d == 154 && e == 128)
            || (c == 226 && d == 128 && ((128..=138).contains(&e) || e == 168 || e == 169 || e == 175))
            || (c == 226 && d == 129 && e == 159)
            || (c == 227 && d == 128 && e == 128)
            || (c == 239 && d == 187 && e == 191)
        { return 3; }
    }
    0
}

/// `!line.trim()`: every char is JS white space.
fn blank(t: &[u8]) -> bool {
    let mut i = 0;
    while i < t.len() {
        let w = space_at(t, i);
        if w == 0 { return false; }
        i += w;
    }
    true
}

fn type_char(c: u8) -> bool { matches!(c, b'-' | b'd' | b'l' | b'h' | b'c' | b'b' | b'p' | b's') }
fn mode_char(c: u8) -> bool { matches!(c, b'-' | b'r' | b'w' | b'x' | b's' | b'S' | b't' | b'T') }

/// `/^([-dlhcbps])([-rwxsStT]{9})[@+.]?\s/` matches the head of t.
fn head_ok(t: &[u8]) -> bool {
    if t.len() < 11 || !type_char(t[0]) { return false; }
    let mut i = 1;
    while i < 10 {
        if !mode_char(t[i]) { return false; }
        i += 1;
    }
    if matches!(t[10], b'@' | b'+' | b'.') && 11 < t.len() && space_at(t, 11) > 0 { return true; }
    space_at(t, 10) > 0
}

/// `/ link to /.test(line)`.
fn has_link_to(t: &[u8]) -> bool { contains(t, b" link to ") }

/// `includes`: a byte-window search for a non-empty needle.
fn contains(hay: &[u8], needle: &[u8]) -> bool {
    let n = needle.len();
    if n == 0 { return true; }
    if hay.len() < n { return false; }
    let first = needle[0];
    let last = hay.len() - n;
    let mut i = 0;
    while i <= last {
        if hay[i] == first && &hay[i..i + n] == needle { return true; }
        i += 1;
    }
    false
}

/// extractAndVerify listing loop: lines that are blank are skipped; at most 10 rows are returned.
pub fn listing_specials(lines: &[String]) -> Vec<SpRow> {
    let mut out: Vec<SpRow> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let t = lines[i].as_bytes();
        if !blank(t) {
            if !head_ok(t) {
                out.push(SpRow { line: i, kind: Special::Unparsed });
            } else {
                if t[0] != b'-' && t[0] != b'd' {
                    out.push(SpRow { line: i, kind: Special::NotPlain });
                } else {
                    let mut mode = false;
                    let mut k = 1;
                    while k < 10 {
                        if matches!(t[k], b's' | b'S' | b't' | b'T') { mode = true; }
                        k += 1;
                    }
                    if mode { out.push(SpRow { line: i, kind: Special::ModeBits }); }
                    else if has_link_to(t) { out.push(SpRow { line: i, kind: Special::HardLink }); }
                }
                if out.len() >= 10 { break; }
            }
        }
        i += 1;
    }
    out
}

/// `names.length === 1` and the root folder name regex; release digits above 15 are out of range (KD-TW1).
pub fn root_name(names: &[String]) -> Option<Root> {
    if names.len() != 1 { return None; }
    let t = names[0].as_bytes();
    let head = b"lair-server-";
    if t.len() < head.len() || &t[..head.len()] != head { return None; }
    let mut i = head.len();
    let mut release: i64 = 0;
    let mut digits: usize = 0;
    while i < t.len() && t[i].is_ascii_digit() {
        if release < 100_000_000_000_000 { release = release * 10 + (t[i] - b'0') as i64; }
        digits += 1;
        i += 1;
    }
    if digits == 0 || digits > 15 || i >= t.len() || t[i] != b'-' { return None; }
    let rest = &t[i + 1..];
    if rest == b"linux-x64" { Some(Root { release, plat: Plat::LinuxX64 }) }
    else if rest == b"linux-arm64" { Some(Root { release, plat: Plat::LinuxArm64 }) }
    else if rest == b"darwin-arm64" { Some(Root { release, plat: Plat::DarwinArm64 }) }
    else { None }
}

/// `FOLDER_PART = /^[A-Za-z0-9._+-]{1,80}$/`.
pub fn folder_part(build: &str) -> bool {
    let t = build.as_bytes();
    if t.is_empty() || t.len() > 80 { return false; }
    let mut i = 0;
    while i < t.len() {
        let c = t[i];
        if !(c.is_ascii_alphanumeric() || c == b'.' || c == b'_' || c == b'+' || c == b'-') { return false; }
        i += 1;
    }
    true
}

/// `info.platform !== machine` is false.
pub fn stage_machine(platform: &str, machine: &str) -> bool { platform == machine }

/// extractAndVerify verdicts after the layout check, in Lair order.
pub fn stage_check(info: &Info, root_release: i64, root_plat: &str, expect: &Expect) -> Option<StageBad> {
    if info.release != root_release || info.platform != root_plat { return Some(StageBad::NameMismatch); }
    if !folder_part(&info.build) { return Some(StageBad::BuildName); }
    if expect.has_asset && info.build != expect.asset_build { return Some(StageBad::AssetBuild); }
    if expect.has_feed && (info.release != expect.release || info.version != expect.version || info.store_version != expect.store_version) {
        return Some(StageBad::FeedMismatch);
    }
    None
}

fn text_is(v: &JVal, s: &str) -> bool { matches!(v, JVal::Text(t) if t == s) }
fn num_is(v: &JVal, n: i64) -> bool { matches!(v, JVal::Num(m) if *m == n) }

/// waitHealthy problem flags for one status reply.
pub fn health(s: &Status, w: &Want) -> Health {
    let same_boot = match &w.not_boot {
        Some(nb) => !nb.is_empty() && text_is(&s.boot_nonce, nb),
        None => false,
    };
    Health {
        not_running: !s.running,
        same_boot,
        backend: !s.backend_ready,
        version: !text_is(&s.build, &w.build) || !num_is(&s.release, w.release),
        remote: w.remote_on && !text_is(&s.remote_state, "on"),
        web: !s.web_ready,
    }
}

/// pruneVersions loop. Names starting with '.', and non-directory names not in `keep`, have no row.
pub fn prune_rows(names: &[VName], keep: &[String], ps: &[String], versions: &str) -> Vec<PRow> {
    let mut out: Vec<PRow> = Vec::new();
    let mut i = 0;
    while i < names.len() {
        let name = names[i].name.as_bytes();
        i += 1;
        if name.len() > 1_000_000 { continue; }
        if name.first() == Some(&b'.') { continue; }
        let mut kept = false;
        let mut k = 0;
        while k < keep.len() {
            if keep[k].as_bytes() == name { kept = true; break; }
            k += 1;
        }
        if kept { out.push(PRow { idx: i - 1, act: PruneAct::Keep }); continue; }
        if !names[i - 1].dir { continue; }
        let mut sub: Vec<u8> = Vec::with_capacity(name.len() + 11);
        sub.extend_from_slice(b"/versions/");
        sub.extend_from_slice(name);
        sub.push(b'/');
        let mut path: Vec<u8> = Vec::with_capacity(versions.len() + 1 + name.len());
        path.extend_from_slice(versions.as_bytes());
        path.push(b'/');
        path.extend_from_slice(name);
        let mut used = false;
        let mut p = 0;
        while p < ps.len() {
            let line = ps[p].as_bytes();
            if contains(line, &sub) || contains(line, &path) { used = true; break; }
            p += 1;
        }
        out.push(PRow { idx: i - 1, act: if used { PruneAct::Keep } else { PruneAct::Remove } });
    }
    out
}

/// rollback: the data format read back vs the old version, then the service branch.
pub fn rollback_pick(format: i64, from_store: i64, via_service: bool) -> RollbackPick {
    if format > from_store { return RollbackPick::TooNew; }
    if via_service { RollbackPick::StartService } else { RollbackPick::Settle }
}

/// `!Number.isFinite(m) || m <= 0 || m > 24 * 60`.
pub fn wait_bad(minutes: f64) -> bool { !minutes.is_finite() || minutes <= 0.0 || minutes > 1440.0 }

/// cmdApply checks after the package is staged, in Lair order.
pub fn apply_check(to_store: i64, cur_store: i64, to_release: i64, cur_release: i64, force: bool, failed: bool, to_folder: &str, from_folder: &str) -> Option<ApplyBad> {
    if to_store < cur_store { return Some(ApplyBad::StoreLower); }
    if !force && to_release <= cur_release { return Some(ApplyBad::NotNewer); }
    if !force && failed { return Some(ApplyBad::Failed); }
    if to_folder == from_folder { return Some(ApplyBad::SameFolder); }
    None
}

/// cmdRecover branch pick. `systemd` is the host answer of `journal.service === 'systemd' && systemdTarget(..)`.
pub fn recover_pick(jr: Jr, same_dir: bool, phase: Phase, switched: bool, format: Option<i64>, from_store: i64, state: HState, run_matches: bool, systemd: bool) -> RecoverPick {
    match jr {
        Jr::Absent => return RecoverPick::NoJournal,
        Jr::Settled => return RecoverPick::SettledJournal,
        Jr::Open => {}
    }
    if !same_dir { return RecoverPick::DataDirMismatch; }
    if phase == Phase::Stuck {
        return match format {
            Some(f) if f > 0 && f <= from_store => RecoverPick::StuckRollback,
            _ => RecoverPick::StuckStay,
        };
    }
    if phase == Phase::Prepared || ((phase == Phase::Draining || phase == Phase::BackedUp) && !switched) { return RecoverPick::Abort; }
    match state {
        HState::Unknown => RecoverPick::StateUnknown,
        HState::Running => if run_matches { RecoverPick::CheckHealth } else { RecoverPick::Unwind },
        HState::Stopped => if systemd { RecoverPick::RollbackStopped } else { RecoverPick::SettleSwitched },
    }
}
