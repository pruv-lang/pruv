fn select_text<'a>(choose: bool, a: &'a str, b: &'a str) -> &'a str {
    if choose { return a; }
    return b;
}

fn append(out: String, text: &str) -> String {
    let mut out = out;
    if out.len() + text.len() <= 1099511627776 { out.push_str(text); }
    return out;
}

// Measure only the selected prefix before reserving the output buffer.
fn list_size(files: &[String], reasons: &[String], count: usize, paired: bool) -> usize {
    let mut size: usize = 0;
    let mut i: usize = 0;
    while i < count {
        if i != 0 { size += 2; }
        let file = &files[i];
        size += file.len();
        if paired {
            let reason = &reasons[i];
            size += 1;
            size += reason.len();
            size += 1;
        }
        if size > 1099511627776 { return 1099511627776 + 1; }
        i = i + 1;
    }
    return size;
}

// Emit borrowed entries into the reserved buffer.
fn append_list(out: String, files: &[String], reasons: &[String], count: usize, paired: bool) -> String {
    let mut out = out;
    let mut i: usize = 0;
    while i < count {
        if i != 0 { out = append(out, ", "); }
        let file = &files[i];
        out = append(out, file);
        if paired {
            let reason = &reasons[i];
            out = append(out, "(");
            out = append(out, reason);
            out = append(out, ")");
        }
        i = i + 1;
    }
    return out;
}

pub fn names_list(list: &[String], more_head: &str, more_tail: &str) -> String {
    let more = list.len() > 5;
    let count: usize = if more { 5 } else { list.len() };
    let items_size = list_size(list, list, count, false);
    let size = (if more { more_head.len() } else { 0 }) + items_size + (if more { more_tail.len() } else { 0 });
    if size > 1099511627776 { return String::new(); }
    let mut out = String::with_capacity(size);
    if more {
        out = append(out, more_head);
    }
    out = append_list(out, list, list, count, false);
    if more {
        out = append(out, more_tail);
    }
    return out;
}

pub fn backup_type(ok: bool) -> i64 {
    return if ok { 0 } else { 1 };
}

pub fn backup_title(ok: bool, done: &str, mismatch: &str) -> String {
    return select_text(ok, done, mismatch).to_owned();
}

pub fn integrity_text(integrity: &str, ok_label: &str) -> String {
    return select_text(integrity == "ok", ok_label, integrity).to_owned();
}

pub fn match_text(matches: bool, yes: &str, no: &str) -> String {
    return select_text(matches, yes, no).to_owned();
}

pub fn backup_found(copies: i64, missing: i64) -> i64 {
    return copies - missing;
}

pub fn backup_message(
    path: &str,
    counts_line: &str,
    checks_line: &str,
    excluded_head: &str,
    excluded: &[String],
    excluded_tail: &str,
    hint: &str
) -> String {
    let count: usize = excluded.len();
    let items_size = list_size(excluded, excluded, count, false);
    let size = path.len() + 1 + counts_line.len() + 1 + checks_line.len() + 1 + excluded_head.len()
        + items_size
        + excluded_tail.len() + 1 + hint.len();
    if size > 1099511627776 { return String::new(); }
    let mut out = String::with_capacity(size);
    out = append(out, path);
    out = append(out, "\n");
    out = append(out, counts_line);
    out = append(out, "\n");
    out = append(out, checks_line);
    out = append(out, "\n");
    out = append(out, excluded_head);
    out = append_list(out, excluded, excluded, count, false);
    out = append(out, excluded_tail);
    out = append(out, "\n");
    out = append(out, hint);
    return out;
}

pub fn restore_question(
    path: &str,
    info_line: &str,
    current_line: &str,
    missing: i64,
    missing_line: &str,
    changes_line: &str,
    has_archive: i64,
    none_line: &str,
    included_line: &str,
    kept_line: &str,
    procedure_line: &str
) -> String {
    let size = path.len() + 1 + info_line.len() + 1 + current_line.len()
        + (if missing != 0 { 1 + missing_line.len() } else { 0 }) + 1 + changes_line.len()
        + (if has_archive == 1 { 1 + none_line.len() } else { 0 })
        + (if has_archive == 2 { 1 + included_line.len() } else { 0 }) + 1
        + kept_line.len() + 1 + procedure_line.len();
    if size > 1099511627776 { return String::new(); }
    let mut out = String::with_capacity(size);
    out = append(out, path);
    out = append(out, "\n");
    out = append(out, info_line);
    out = append(out, "\n");
    out = append(out, current_line);
    if missing != 0 {
        out = append(out, "\n");
        out = append(out, missing_line);
    }
    out = append(out, "\n");
    out = append(out, changes_line);
    if has_archive == 1 {
        out = append(out, "\n");
        out = append(out, none_line);
    }
    if has_archive == 2 {
        out = append(out, "\n");
        out = append(out, included_line);
    }
    out = append(out, "\n");
    out = append(out, kept_line);
    out = append(out, "\n");
    out = append(out, procedure_line);
    return out;
}

pub fn import_nothing_detail(
    base_line: &str,
    removed: i64,
    removed_line: &str,
    unreadable: i64,
    unreadable_line: &str
) -> String {
    let size = base_line.len()
        + (if removed != 0 { removed_line.len() } else { 0 })
        + (if unreadable != 0 { unreadable_line.len() } else { 0 });
    if size > 1099511627776 { return String::new(); }
    let mut out = String::with_capacity(size);
    out = append(out, base_line);
    if removed != 0 {
        out = append(out, removed_line);
    }
    if unreadable != 0 {
        out = append(out, unreadable_line);
    }
    return out;
}

pub fn unreadable_files(files: &[String]) -> String {
    let more = files.len() > 3;
    let count: usize = if more { 3 } else { files.len() };
    let items_size = list_size(files, files, count, false);
    let size = items_size + (if more { 4 } else { 0 });
    if size > 1099511627776 { return String::new(); }
    let mut out = String::with_capacity(size);
    out = append_list(out, files, files, count, false);
    if more {
        out = append(out, " …");
    }
    return out;
}

pub fn filed_part(
    filed: i64,
    filed_line: &str,
    created: i64,
    created_line: &str,
    merged: i64,
    merged_line: &str
) -> String {
    let size = (if filed != 0 { filed_line.len() } else { 0 })
        + (if filed != 0 && created != 0 { created_line.len() } else { 0 })
        + (if filed != 0 && merged != 0 { merged_line.len() } else { 0 })
        + (if filed != 0 { 4 } else { 0 });
    if size > 1099511627776 { return String::new(); }
    let mut out = String::with_capacity(size);
    if filed != 0 {
        out = append(out, filed_line);
    }
    if filed != 0 && created != 0 {
        out = append(out, created_line);
    }
    if filed != 0 && merged != 0 {
        out = append(out, merged_line);
    }
    if filed != 0 {
        out = append(out, " · ");
    }
    return out;
}

pub fn attach_code(uploads_null: bool, has_found: bool, found: i64, total: i64) -> i64 {
    return if uploads_null { 0 } else if has_found && found == total { 1 } else { 2 };
}

pub fn attach_found(has_found: bool, found: i64) -> i64 {
    return if has_found { found } else { 0 };
}

pub fn attach_lost(has_found: bool, found: i64, total: i64) -> i64 {
    return total - (if has_found { found } else { 0 });
}

pub fn attach_text(code: i64, none_line: &str, all_line: &str, some_line: &str) -> String {
    if code == 0 { return none_line.to_owned(); }
    return select_text(code == 1, all_line, some_line).to_owned();
}

pub fn rest_count(total: i64, filed: i64) -> i64 {
    return total - filed;
}

pub fn import_question(
    folder: &str,
    counts_line: &str,
    removed: i64,
    removed_line: &str,
    unreadable: i64,
    unreadable_line: &str,
    folders_line: &str,
    attach_total: i64,
    attach_line: &str,
    includes_line: &str,
    excludes_line: &str,
    kept_line: &str
) -> String {
    let size = folder.len() + 1 + counts_line.len()
        + (if removed != 0 { removed_line.len() } else { 0 })
        + (if unreadable != 0 { 1 + unreadable_line.len() } else { 0 }) + 1
        + folders_line.len()
        + (if attach_total != 0 { 1 + attach_line.len() } else { 0 }) + 1 + includes_line.len() + 1 + excludes_line.len() + 1
        + kept_line.len();
    if size > 1099511627776 { return String::new(); }
    let mut out = String::with_capacity(size);
    out = append(out, folder);
    out = append(out, "\n");
    out = append(out, counts_line);
    if removed != 0 {
        out = append(out, removed_line);
    }
    if unreadable != 0 {
        out = append(out, "\n");
        out = append(out, unreadable_line);
    }
    out = append(out, "\n");
    out = append(out, folders_line);
    if attach_total != 0 {
        out = append(out, "\n");
        out = append(out, attach_line);
    }
    out = append(out, "\n");
    out = append(out, includes_line);
    out = append(out, "\n");
    out = append(out, excludes_line);
    out = append(out, "\n");
    out = append(out, kept_line);
    return out;
}

pub fn import_result_detail(
    counts_line: &str,
    removed: i64,
    removed_line: &str,
    folders_line: &str,
    attach_line: &str,
    failed_head: &str,
    failed_files: &[String],
    failed_reasons: &[String],
    failed_tail: &str
) -> String {
    let count: usize = if failed_files.len() > 5 { 5 } else { failed_files.len() };
    let items_size = list_size(failed_files, failed_reasons, count, true);
    let size = counts_line.len()
        + (if removed != 0 { removed_line.len() } else { 0 }) + 1
        + folders_line.len() + 1 + attach_line.len()
        + (if count != 0 { 1 + failed_head.len()
        + items_size + failed_tail.len() } else { 0 });
    if size > 1099511627776 { return String::new(); }
    let mut out = String::with_capacity(size);
    out = append(out, counts_line);
    if removed != 0 {
        out = append(out, removed_line);
    }
    out = append(out, "\n");
    out = append(out, folders_line);
    out = append(out, "\n");
    out = append(out, attach_line);
    if count != 0 {
        out = append(out, "\n");
        out = append(out, failed_head);
        out = append_list(out, failed_files, failed_reasons, count, true);
        out = append(out, failed_tail);
    }
    return out;
}
