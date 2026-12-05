fn unit_width(byte: u8) -> usize {
    if byte >= 240 { return 2; }
    if byte >= 128 && byte < 192 { return 0; }
    1
}

fn find(name: &str, names: &[String]) -> i64 {
    let mut i = 0;
    while i < names.len() {
        if name == names[i] { return i as i64; }
        i += 1;
    }
    -1
}

fn lookup(name: &str, row: i64, names: &[String]) -> i64 {
    let direct = find(name, names);
    if direct >= 0 { return direct; }
    let count = pair_count(row);
    let mut pair = 0;
    while pair < count {
        let new = new_name(row + pair);
        if name == new {
            let old = old_name(row + pair);
            return find(old, names);
        }
        pair += 1;
    }
    -1
}

pub fn render(valid: bool, known: bool, key: &str, template: &str, names: &[String], values: &[String]) -> Option<String> {
    if !valid || !known || names.len() != values.len() { return None; }
    let row = legacy_row(key);
    let bytes = template.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    // open is the byte after the most recent opening brace, or zero.
    let mut open = 0;
    let mut literal = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte == b'{' {
            open = i + 1;
        } else if byte == b'}' && open > 0 {
            if open < i {
                let src = lookup(&template[open..i], row, names);
                if src < 0 { return None; }
                let value: &str = &values[src as usize];
                if out.len() + (open - 1 - literal) + value.len() > 1 << 40 { return None; }
                out.push_str(&template[literal..open - 1]);
                out.push_str(value);
                literal = i + 1;
            }
            open = 0;
        }
        i += 1;
    }
    if out.len() + (template.len() - literal) > 1 << 40 { return None; }
    out.push_str(&template[literal..]);
    Some(out)
}

pub fn wire_local(valid: bool, known: bool, key: &str, template: &str, names: &[String], values: &[String], fallback: &str) -> String {
    match render(valid, known, key, template, names, values) {
        Some(text) => text,
        None => fallback.to_owned(),
    }
}

// Generated from Lair 8bd72631 wire.ts lines 52–144.

fn legacy_row(key: &str) -> i64 {
    if key == "wireRemote.blocked.restart" { return 0; }
    if key == "wireRemote.blocked.backup" { return 2; }
    if key == "wireRemote.blocked.restore" { return 4; }
    if key == "wireRemote.blocked.import" { return 6; }
    if key == "wireWork.held.nextStartFailed" { return 8; }
    if key == "wireWork.policy.reason.accountBlocked" { return 9; }
    if key == "wireWork.sync.failed" { return 10; }
    if key == "wireEngine.detail.accountUnknown" { return 11; }
    if key == "wireEngine.detail.agyLoginUnknown" { return 12; }
    if key == "wireWork.change.copyRemoveRecordFailed" { return 13; }
    if key == "wireWork.change.discardRecordFailed" { return 14; }
    if key == "wireWork.change.scheduleSaveFailed" { return 15; }
    if key == "wireRequests.service.compareNotRecorded" { return 16; }
    if key == "wireWork.held.folderWaitStartFailed" { return 17; }
    if key == "wireDoor.web.providerConnectFailed" { return 18; }
    if key == "wireWork.worktree.err.undoOutside" { return 19; }
    if key == "wireWork.worktree.err.undoCommand" { return 20; }
    if key == "wireWork.worktree.err.createFailed" { return 22; }
    if key == "wireWork.worktree.err.compareFailed" { return 23; }
    if key == "wireWork.worktree.err.removeFailed" { return 24; }
    if key == "wireWork.worktree.err.branchListFailed" { return 25; }
    if key == "wireWork.worktree.err.statusReadFailed" { return 26; }
    if key == "wireWork.worktree.err.branchCreateFailed" { return 27; }
    if key == "wireWork.worktree.err.branchSwitchFailed" { return 28; }
    if key == "wireWork.worktree.err.branchRenameFailed" { return 29; }
    if key == "wireWork.worktree.err.mergeBaseNotFound" { return 30; }
    if key == "wireWork.worktree.err.baseDiffReadFailed" { return 31; }
    if key == "wireWork.worktree.err.fileReadFailed" { return 32; }
    if key == "wireWork.worktree.err.plannedReadFailed" { return 33; }
    if key == "wireWork.worktree.err.incomingReadFailed" { return 34; }
    if key == "wireWork.worktree.err.sourceSameNameFailed" { return 35; }
    if key == "wireWork.worktree.cleanedBranchFailed" { return 36; }
    if key == "wireWork.deleg.prepare.worktreeFailed" { return 37; }
    if key == "wireWork.deleg.prepare.filesFailed" { return 38; }
    if key == "wireRequests.service.restoreSkipped" { return 39; }
    if key == "wireWork.worktree.err.undoHeadMoved" { return 40; }
    if key == "wireWork.worktree.err.undoLeftover" { return 41; }
    if key == "wireWork.worktree.err.undoUnverified" { return 42; }
    if key == "wireWork.worktree.err.manifestSaveFailed" { return 44; }
    if key == "wireWork.worktree.note.includeFailed" { return 45; }
    if key == "wireWork.worktree.copy.reasonCopyFailed" { return 46; }
    if key == "wireWork.worktree.copy.msgStopped" { return 47; }
    if key == "wireWork.worktree.copy.msgStoppedBackup" { return 48; }
    if key == "wireRecords.restore.result.interruptedStuck" { return 49; }
    if key == "wireRecords.restore.result.failedStuck" { return 50; }
    if key == "wireRecords.restore.result.failedRolledBack" { return 51; }
    if key == "wireEngine.detail.versionFailed" { return 52; }
    if key == "wireEngine.detail.grokPrepareApp" { return 53; }
    if key == "wireEngine.detail.grokPrepareAccount" { return 54; }
    if key == "wireEngine.detail.grokLoginUnknown" { return 55; }
    if key == "wireEngine.notice.grokNoAppTools" { return 56; }
    if key == "wireWork.deleg.item.snapshotUnreadable" { return 57; }
    if key == "wireEngine.detail.readyWho" { return 58; }
    if key == "wireEngine.detail.readyNoLogin" { return 59; }
    if key == "wireEngine.detail.readyApiKey" { return 60; }
    if key == "wireEngine.detail.readyOther" { return 61; }
    if key == "wireEngine.detail.loginSignedOut" { return 62; }
    if key == "wireEngine.detail.codexDamaged" { return 63; }
    if key == "wireEngine.detail.codexUnsupportedFile" { return 64; }
    if key == "wireEngine.detail.usageLimit" { return 65; }
    if key == "wireEngine.detail.usageLimitUntil" { return 66; }
    if key == "wireEngine.detail.modelsUnknownReason" { return 67; }
    if key == "wireEngine.detail.accountUnknownReason" { return 69; }
    if key == "wireEngine.detail.codexAccountCheckFailedReason" { return 71; }
    if key == "wireRecords.sync.keyNotKept" { return 73; }
    if key == "wireEngine.mcp.connectFailed" { return 74; }
    if key == "wireRequests.service.storageIncomplete" { return 75; }
    if key == "wireWork.unused.storageFailed" { return 76; }
    if key == "wireExtra.import.storageError" { return 77; }
    if key == "wireWork.undo.storageFailed" { return 78; }
    if key == "wireWork.worktree.err.recordSaveFailed" { return 79; }
    if key == "wireWork.worktree.note.setupRecordFailed" { return 80; }
    if key == "wireWork.notice.worktreePrepNotSaved" { return 81; }
    if key == "wireWork.notice.branchDraftNotFilled" { return 82; }
    if key == "wireWork.notice.scheduleCleanFailed" { return 83; }
    if key == "wireWork.schedule.endFailed" { return 84; }
    if key == "wireRecords.backup.upgradeFailed" { return 85; }
    if key == "wireWork.deleg.prepare.failed" { return 86; }
    if key == "wireWork.rules.projectFolder" { return 87; }
    if key == "wireWork.notice.memoryAutoSaveFailed" { return 88; }
    if key == "wireWork.notice.memoryAutoSaveResumeFailed" { return 89; }
    if key == "wireGithub.create.readFail" { return 90; }
    if key == "wireWork.held.engineNotReady" { return 91; }
    if key == "wireWork.appAction.approvalBody" { return 92; }
    if key == "wireWork.attention.appAction" { return 93; }
    if key == "wireWork.appAction.planLineAll" { return 94; }
    if key == "wireWork.appAction.planLineAllSkipped" { return 96; }
    if key == "wireWork.appAction.planLineUser" { return 98; }
    if key == "wireWork.appAction.planLineAborted" { return 99; }
    if key == "wireWork.appAction.planLineStopped" { return 100; }
    -1
}

fn pair_count(row: i64) -> i64 {
    if row < 0 { return 0; }
    if row == 0 || row == 2 || row == 4 || row == 6 || row == 20 || row == 42 || row == 67 || row == 69 || row == 71 || row == 94 || row == 96 { return 2; }
    1
}

fn new_name(pair: i64) -> &'static str {
    if pair == 0 { return "listKo"; }
    if pair == 1 { return "listEn"; }
    if pair == 2 { return "listKo"; }
    if pair == 3 { return "listEn"; }
    if pair == 4 { return "listKo"; }
    if pair == 5 { return "listEn"; }
    if pair == 6 { return "listKo"; }
    if pair == 7 { return "listEn"; }
    if pair == 8 { return "reasonEn"; }
    if pair == 9 { return "blockedEn"; }
    if pair == 10 { return "reasonEn"; }
    if pair == 11 { return "reasonEn"; }
    if pair == 12 { return "reasonEn"; }
    if pair == 13 { return "detailEn"; }
    if pair == 14 { return "detailEn"; }
    if pair == 15 { return "detailEn"; }
    if pair == 16 { return "reasonEn"; }
    if pair == 17 { return "reasonEn"; }
    if pair == 18 { return "reasonEn"; }
    if pair == 19 { return "reasonEn"; }
    if pair == 20 { return "reasonEn"; }
    if pair == 21 { return "detailEn"; }
    if pair == 22 { return "reasonEn"; }
    if pair == 23 { return "reasonEn"; }
    if pair == 24 { return "reasonEn"; }
    if pair == 25 { return "reasonEn"; }
    if pair == 26 { return "reasonEn"; }
    if pair == 27 { return "reasonEn"; }
    if pair == 28 { return "reasonEn"; }
    if pair == 29 { return "reasonEn"; }
    if pair == 30 { return "reasonEn"; }
    if pair == 31 { return "reasonEn"; }
    if pair == 32 { return "reasonEn"; }
    if pair == 33 { return "reasonEn"; }
    if pair == 34 { return "reasonEn"; }
    if pair == 35 { return "reasonEn"; }
    if pair == 36 { return "reasonEn"; }
    if pair == 37 { return "detailEn"; }
    if pair == 38 { return "detailEn"; }
    if pair == 39 { return "listEn"; }
    if pair == 40 { return "reasonEn"; }
    if pair == 41 { return "reasonEn"; }
    if pair == 42 { return "reasonEn"; }
    if pair == 43 { return "detailEn"; }
    if pair == 44 { return "reasonEn"; }
    if pair == 45 { return "reasonEn"; }
    if pair == 46 { return "reasonEn"; }
    if pair == 47 { return "reasonEn"; }
    if pair == 48 { return "reasonEn"; }
    if pair == 49 { return "reasonEn"; }
    if pair == 50 { return "reasonEn"; }
    if pair == 51 { return "reasonEn"; }
    if pair == 52 { return "reasonEn"; }
    if pair == 53 { return "reasonEn"; }
    if pair == 54 { return "reasonEn"; }
    if pair == 55 { return "reasonEn"; }
    if pair == 56 { return "reasonEn"; }
    if pair == 57 { return "detailEn"; }
    if pair == 58 { return "headEn"; }
    if pair == 59 { return "headEn"; }
    if pair == 60 { return "headEn"; }
    if pair == 61 { return "headEn"; }
    if pair == 62 { return "headEn"; }
    if pair == 63 { return "headEn"; }
    if pair == 64 { return "headEn"; }
    if pair == 65 { return "headEn"; }
    if pair == 66 { return "headEn"; }
    if pair == 67 { return "headEn"; }
    if pair == 68 { return "reasonEn"; }
    if pair == 69 { return "headEn"; }
    if pair == 70 { return "reasonEn"; }
    if pair == 71 { return "headEn"; }
    if pair == 72 { return "reasonEn"; }
    if pair == 73 { return "reasonEn"; }
    if pair == 74 { return "reasonEn"; }
    if pair == 75 { return "reasonEn"; }
    if pair == 76 { return "detailEn"; }
    if pair == 77 { return "errorEn"; }
    if pair == 78 { return "detailEn"; }
    if pair == 79 { return "reasonEn"; }
    if pair == 80 { return "reasonEn"; }
    if pair == 81 { return "reasonEn"; }
    if pair == 82 { return "reasonEn"; }
    if pair == 83 { return "reasonEn"; }
    if pair == 84 { return "reasonEn"; }
    if pair == 85 { return "reasonEn"; }
    if pair == 86 { return "detailEn"; }
    if pair == 87 { return "detailEn"; }
    if pair == 88 { return "reasonEn"; }
    if pair == 89 { return "reasonEn"; }
    if pair == 90 { return "reasonEn"; }
    if pair == 91 { return "problemEn"; }
    if pair == 92 { return "actionEn"; }
    if pair == 93 { return "actionEn"; }
    if pair == 94 { return "titleEn"; }
    if pair == 95 { return "namesEn"; }
    if pair == 96 { return "titleEn"; }
    if pair == 97 { return "namesEn"; }
    if pair == 98 { return "titleEn"; }
    if pair == 99 { return "titleEn"; }
    if pair == 100 { return "titleEn"; }
    ""
}

fn old_name(pair: i64) -> &'static str {
    if pair == 0 { return "list"; }
    if pair == 1 { return "list"; }
    if pair == 2 { return "list"; }
    if pair == 3 { return "list"; }
    if pair == 4 { return "list"; }
    if pair == 5 { return "list"; }
    if pair == 6 { return "list"; }
    if pair == 7 { return "list"; }
    if pair == 8 { return "reason"; }
    if pair == 9 { return "blocked"; }
    if pair == 10 { return "reason"; }
    if pair == 11 { return "reason"; }
    if pair == 12 { return "reason"; }
    if pair == 13 { return "detail"; }
    if pair == 14 { return "detail"; }
    if pair == 15 { return "detail"; }
    if pair == 16 { return "reason"; }
    if pair == 17 { return "reason"; }
    if pair == 18 { return "reason"; }
    if pair == 19 { return "reason"; }
    if pair == 20 { return "reason"; }
    if pair == 21 { return "detail"; }
    if pair == 22 { return "reason"; }
    if pair == 23 { return "reason"; }
    if pair == 24 { return "reason"; }
    if pair == 25 { return "reason"; }
    if pair == 26 { return "reason"; }
    if pair == 27 { return "reason"; }
    if pair == 28 { return "reason"; }
    if pair == 29 { return "reason"; }
    if pair == 30 { return "reason"; }
    if pair == 31 { return "reason"; }
    if pair == 32 { return "reason"; }
    if pair == 33 { return "reason"; }
    if pair == 34 { return "reason"; }
    if pair == 35 { return "reason"; }
    if pair == 36 { return "reason"; }
    if pair == 37 { return "detail"; }
    if pair == 38 { return "detail"; }
    if pair == 39 { return "list"; }
    if pair == 40 { return "reason"; }
    if pair == 41 { return "reason"; }
    if pair == 42 { return "reason"; }
    if pair == 43 { return "detail"; }
    if pair == 44 { return "reason"; }
    if pair == 45 { return "reason"; }
    if pair == 46 { return "reason"; }
    if pair == 47 { return "reason"; }
    if pair == 48 { return "reason"; }
    if pair == 49 { return "reason"; }
    if pair == 50 { return "reason"; }
    if pair == 51 { return "reason"; }
    if pair == 52 { return "reason"; }
    if pair == 53 { return "reason"; }
    if pair == 54 { return "reason"; }
    if pair == 55 { return "reason"; }
    if pair == 56 { return "reason"; }
    if pair == 57 { return "detail"; }
    if pair == 58 { return "head"; }
    if pair == 59 { return "head"; }
    if pair == 60 { return "head"; }
    if pair == 61 { return "head"; }
    if pair == 62 { return "head"; }
    if pair == 63 { return "head"; }
    if pair == 64 { return "head"; }
    if pair == 65 { return "head"; }
    if pair == 66 { return "head"; }
    if pair == 67 { return "head"; }
    if pair == 68 { return "reason"; }
    if pair == 69 { return "head"; }
    if pair == 70 { return "reason"; }
    if pair == 71 { return "head"; }
    if pair == 72 { return "reason"; }
    if pair == 73 { return "reason"; }
    if pair == 74 { return "reason"; }
    if pair == 75 { return "reason"; }
    if pair == 76 { return "detail"; }
    if pair == 77 { return "error"; }
    if pair == 78 { return "detail"; }
    if pair == 79 { return "reason"; }
    if pair == 80 { return "reason"; }
    if pair == 81 { return "reason"; }
    if pair == 82 { return "reason"; }
    if pair == 83 { return "reason"; }
    if pair == 84 { return "reason"; }
    if pair == 85 { return "reason"; }
    if pair == 86 { return "detail"; }
    if pair == 87 { return "detail"; }
    if pair == 88 { return "reason"; }
    if pair == 89 { return "reason"; }
    if pair == 90 { return "reason"; }
    if pair == 91 { return "problem"; }
    if pair == 92 { return "action"; }
    if pair == 93 { return "action"; }
    if pair == 94 { return "title"; }
    if pair == 95 { return "names"; }
    if pair == 96 { return "title"; }
    if pair == 97 { return "names"; }
    if pair == 98 { return "title"; }
    if pair == 99 { return "title"; }
    if pair == 100 { return "title"; }
    ""
}
fn space_len(b: &[u8], k: usize) -> usize {
    let n = b.len();
    let c = b[k];
    if c == 32 || (c >= 9 && c <= 13) {
        return 1;
    }
    if c == 194 && k + 1 < n && b[k + 1] == 160 {
        return 2;
    }
    if k + 2 >= n {
        return 0;
    }
    let (c1, c2) = (b[k + 1], b[k + 2]);
    if c == 225 && c1 == 154 && c2 == 128 {
        return 3;
    }
    if c == 226 && c1 == 128 && (c2 <= 138 || c2 == 168 || c2 == 169 || c2 == 175) && c2 >= 128 {
        return 3;
    }
    if c == 226 && c1 == 129 && c2 == 159 {
        return 3;
    }
    if c == 227 && c1 == 128 && c2 == 128 {
        return 3;
    }
    if c == 239 && c1 == 187 && c2 == 191 {
        return 3;
    }
    0
}

fn space_before(s: &[u8], e: usize) -> usize {
    if e >= 1 && space_len(s, e - 1) == 1 { return 1; }
    if e >= 2 && space_len(s, e - 2) == 2 { return 2; }
    if e >= 3 && space_len(s, e - 3) == 3 { return 3; }
    0
}

pub struct Reasons {
    pub reason: String,
    pub reason_en: String,
}

pub fn wire_reason(has_i18n: bool, valid: bool, known: bool, key: &str,
                   template_ko: &str, template_en: &str, names: &[String],
                   values: &[String], fallback: &str) -> Reasons {
    if !has_i18n {
        return Reasons { reason: fallback.to_owned(), reason_en: fallback.to_owned() };
    }
    let reason = wire_local(valid, known, key, template_ko, names, values, fallback);
    let reason_en = wire_local(valid, known, key, template_en, names, values, fallback);
    Reasons { reason, reason_en }
}

pub struct Held {
    pub present: bool,
    pub reason: String,
    pub reason_en: String,
}

pub fn held_notice(has_reason_i18n: bool, valid: bool, known: bool, key: &str,
                   template_ko: &str, template_en: &str, names: &[String],
                   values: &[String], reason: &str) -> Held {
    if !has_reason_i18n {
        return Held { present: false, reason: String::new(), reason_en: String::new() };
    }
    let drawn = wire_reason(valid, valid, known, key, template_ko, template_en, names, values, reason);
    let reason = drawn.reason;
    let reason_en = drawn.reason_en;
    Held { present: true, reason, reason_en }
}

// Mirrors the Pruv helper (LMAPIQ-G1).
fn pick_src<'a>(err: &'a str, out: &'a str) -> &'a str {
    if err.is_empty() { return out; }
    err
}

// Mirrors the Pruv helper (a proof split).
fn push_tail(mut output: String, src: &str, run: usize, i: usize) -> String {
    output.push_str(&src[run..i]);
    output
}

pub fn git_reason_en(err: &str, out: &str, timed_out: bool, timeout_text: &str,
                     empty_text: &str) -> String {
    if timed_out { return timeout_text.to_owned(); }
    let src = pick_src(err, out);
    let bytes = src.as_bytes();
    let mut start = 0;
    while start < bytes.len() {
        let w = space_len(bytes, start);
        if w == 0 { break; }
        start += w;
    }
    if start == bytes.len() { return empty_text.to_owned(); }
    let mut end = bytes.len();
    while end > start {
        let w = space_before(bytes, end);
        if w == 0 || w > end - start { break; }
        end -= w;
    }

    let mut from = start;
    let mut scan = end;
    let mut lines: usize = 0;
    // The LF also marks the end of a CRLF separator.
    while scan > start {
        scan -= 1;
        if bytes[scan] == b'\n' {
            lines += 1;
            if lines == 3 {
                from = scan + 1;
                break;
            }
        }
    }

    let capacity = if end - from < 900 { end - from } else { 900 };
    let mut result = String::with_capacity(capacity);
    let mut i = from;
    let mut run = from;
    let mut units = 0;
    while i < end {
        let w = space_len(bytes, i);
        // Charge a scalar at its lead byte, even if it needs two UTF-16 units.
        let step = if w > 0 { 1 } else { unit_width(bytes[i]) };
        if units + step > 300 { break; }
        units += step;
        if w > 0 {
            if w > end - i { break; }
            result.push_str(&src[run..i]);
            result.push_str(" ");
            i += w;
            while i < end {
                let next = space_len(bytes, i);
                if next == 0 || next > end - i { break; }
                i += next;
            }
            run = i;
        } else {
            i += 1;
        }
    }
    result = push_tail(result, src, run, i);
    result
}

const fn held_prefix() -> &'static str {
    "대기를 멈춰 뒀어 · "
}

pub fn held_body(reason: &str) -> String {
    let prefix = held_prefix();
    let mut body = String::with_capacity(prefix.len() + reason.len());
    body.push_str(prefix);
    body.push_str(reason);
    body
}
