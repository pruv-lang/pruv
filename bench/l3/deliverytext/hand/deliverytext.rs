pub fn turn_label_code(direct: bool, turn: i64) -> i64 {
    if direct { return 1; }
    if turn > 0 { return 2; }
    return 3;
}

pub fn mode_code(mode: i64) -> i64 {
    if mode >= 1 && mode <= 4 { return mode; }
    return 5;
}

pub fn exit_kind(status: i64, has_exit: bool) -> i64 {
    if status == 6 { return 1; }
    if status == 2 { return 2; }
    if status == 4 { return 3; }
    if !has_exit { return 4; }
    return 5;
}

pub fn result_cut(units_len: i64, cut_long: bool, completed: bool, is_write: bool, high_surrogate_at_head: bool) -> i64 {
    if cut_long && completed && !is_write && units_len > 8000 && high_surrogate_at_head { return 5999; }
    if cut_long && completed && !is_write && units_len > 8000 { return 6000; }
    return units_len;
}

pub fn body_code(status: i64) -> i64 {
    if status >= 1 && status <= 4 { return status; }
    return 5;
}

pub fn truncated_suffix(status: i64, truncated: bool) -> bool {
    return status == 1 && truncated;
}

pub fn failures_extra(n: i64) -> i64 {
    if n > 5 { return n - 5; }
    return 0;
}

pub fn retry_legacy(requested: bool, direct: bool) -> bool {
    return !requested && !direct;
}

pub fn retry_followed(followup_defined: bool, direct_mode_truthy: bool, command: bool) -> bool {
    return followup_defined && !direct_mode_truthy && !command;
}

pub fn retry_source(requested: bool, requested_kept: bool, direct: bool, direct_kept: bool, legacy: bool, legacy_kept: bool, followed: bool, followed_kept: bool) -> i64 {
    if requested && requested_kept { return 1; }
    if !requested && direct && direct_kept { return 2; }
    if !requested && !direct && legacy && legacy_kept { return 3; }
    if !requested && !direct && !legacy && followed && followed_kept { return 4; }
    return 0;
}

// Fields: mode, role, target, folder, timeout. States: absent, falsy, truthy.
pub fn retry_field(field: i64, requested: i64, direct: i64, stored: i64, legacy: bool, followed: bool, command: bool, by_target: bool, engine: bool) -> i64 {
    let keep_falsy: bool = field == 3 || field == 4;
    let old: bool = legacy && ((field == 0 && !command && stored > 0)
        || (field == 2 && by_target && engine)
        || (field == 3 && stored == 2) || (field == 4 && stored > 0));
    let next: bool = followed && (((field == 0 || field == 1) && stored > 0)
        || (field == 2 && engine) || (field == 3 && stored == 2));
    let stored_kept: bool = keep_falsy || stored == 2 || field == 2;
    return retry_source(requested > 0, keep_falsy || requested == 2,
        direct > 0, keep_falsy || direct == 2, old, stored_kept, next, stored_kept);
}

pub fn task_source(direct_task: bool, read_defined: bool) -> i64 {
    if direct_task { return 1; }
    if read_defined { return 2; }
    return 0;
}

pub fn command_over(units: i64) -> bool {
    return units > 500;
}

pub fn no_output(result_text: &str) -> bool {
    return result_text.len() as i64 == 0;
}

pub fn command_end(s: &str) -> i64 {
    return cut_byte(s, 500);
}

pub fn id_end(s: &str) -> i64 {
    return cut_byte(s, 8);
}

pub fn has_partial(completed: bool, partial: &str) -> bool {
    return !completed && space_end(partial, 0) < partial.len() as i64;
}

pub fn section_mask(file: bool, file_error: bool, error: bool, status: i64) -> i64 {
    let mut mask: i64 = 131;
    if file && !file_error { mask = mask + 4; }
    if file_error { mask = mask + 8; }
    if error { mask = mask + 16; }
    if status == 3 { mask = mask + 32; }
    if status == 4 { mask = mask + 64; }
    return mask;
}

pub fn selection_mask(account: bool, role: bool, target: bool, effort: bool, speed: bool, fallback: bool, fallback_i18n: bool, direct: bool) -> i64 {
    let mut mask: i64 = 128;
    if account { mask = mask + 1; }
    if role { mask = mask + 2; }
    if !target { mask = mask + 4; }
    if effort { mask = mask + 8; }
    if speed { mask = mask + 16; }
    if fallback { mask = mask + 32; }
    if fallback && fallback_i18n { mask = mask + 64; }
    if direct { mask = mask + 768; }
    if !direct { mask = mask + 1024; }
    return mask;
}

pub fn retry_target_mask(model: bool, effort: bool, speed: bool, account: bool) -> i64 {
    let mut mask: i64 = 0;
    if model { mask = mask + 1; }
    if effort { mask = mask + 2; }
    if speed { mask = mask + 4; }
    if account { mask = mask + 8; }
    return mask;
}

fn units_at(s: &str, i: i64) -> i64 {
    let byte: i64 = s.as_bytes()[i as usize] as i64;
    if byte < 128 || (byte >= 192 && byte < 240) { return 1; }
    if byte >= 240 { return 2; }
    return 0;
}

pub fn utf16_units(s: &str) -> i64 {
    let mut i: i64 = 0;
    let mut units: i64 = 0;
    while i < s.len() as i64 {
        units = units + units_at(s, i);
        i = i + 1;
    }
    return units;
}

pub fn cut_byte(s: &str, limit: i64) -> i64 {
    let mut i: i64 = 0;
    let mut units: i64 = 0;
    while i < s.len() as i64 {
        let size: i64 = units_at(s, i);
        if units + size > limit { return i; }
        units = units + size;
        i = i + 1;
    }
    return s.len() as i64;
}

pub fn task_end(s: &str) -> i64 {
    let mut i: i64 = 0;
    while i < s.len() as i64 && s.as_bytes()[i as usize] != 10 {
        i = i + 1;
    }
    if !s.is_char_boundary(i as usize) { return 0; }
    return cut_byte(&s[0..i as usize], 200);
}

// ECMAScript whitespace from bench/l3/pkgs/text/text.pruv.
fn ws_at(head: &str, p: i64) -> i64
{
  if p >= head.len() as i64 { return 0; }
  let b: i64 = head.as_bytes()[(p) as usize] as i64;
  if (9 <= b && b <= 13) || b == 32 { return 1; }
  if b == 194 {
    if p + 1 < head.len() as i64 && head.as_bytes()[(p + 1) as usize] as i64 == 160 { return 2; }
    return 0;
  }
  if b != 225 && b != 226 && b != 227 && b != 239 { return 0; }
  if head.len() as i64 - p < 3 { return 0; }
  let c: i64 = head.as_bytes()[(p + 1) as usize] as i64;
  if b == 225 && c == 154 && head.as_bytes()[(p + 2) as usize] as i64 == 128 { return 3; }
  if b == 226 {
    let d: i64 = head.as_bytes()[(p + 2) as usize] as i64;
    if c == 128 && ((128 <= d && d <= 138) || d == 168 || d == 169 || d == 175) { return 3; }
    if c == 129 && d == 159 { return 3; }
  }
  if b == 227 && c == 128 && head.as_bytes()[(p + 2) as usize] as i64 == 128 { return 3; }
  if b == 239 && c == 187 && head.as_bytes()[(p + 2) as usize] as i64 == 191 { return 3; }
  return 0;
}

fn space_end(s: &str, start: i64) -> i64 {
    let mut i: i64 = start;
    while i < s.len() as i64 {
        let width: i64 = ws_at(s, i);
        if width == 0 { return i; }
        i = i + width;
    }
    return i;
}

fn trim_end(s: &str, start: i64) -> i64 {
    let mut i: i64 = start;
    let mut end: i64 = start;
    while i < s.len() as i64 {
        let width: i64 = ws_at(s, i);
        if width == 0 {
            i = i + 1;
            end = i;
        } else {
            i = i + width;
        }
    }
    return end;
}

fn text_eq(a: &str, b: &str) -> bool {
    return a == b;
}

fn continue_index(present: i64) -> i64 {
    if present & 512 != 0 { return 9; }
    if present & 1024 != 0 { return 10; }
    return 0;
}

pub fn same_request(a_task: &str, b_task: &str, a_fields: &Vec<String>, b_fields: &Vec<String>, a_present: i64, b_present: i64) -> bool {
    if a_present % 512 != b_present % 512 || a_fields.len() as i64 != 11 || b_fields.len() as i64 != 11 { return false; }
    let a: i64 = space_end(a_task, 0);
    let b: i64 = space_end(b_task, 0);
    let ae: i64 = trim_end(a_task, a);
    let be: i64 = trim_end(b_task, b);
    if !a_task.is_char_boundary(a as usize) || !a_task.is_char_boundary(ae as usize)
        || !b_task.is_char_boundary(b as usize) || !b_task.is_char_boundary(be as usize) { return false; }
    if !text_eq(&a_task[a as usize..ae as usize], &b_task[b as usize..be as usize]) { return false; }
    let mut i: i64 = 0;
    let mut fields_present: i64 = a_present % 512;
    while i < 9 {
        if fields_present % 2 != 0 && !text_eq(&a_fields[i as usize], &b_fields[i as usize]) { return false; }
        fields_present = fields_present / 2;
        i = i + 1;
    }
    let ac: i64 = continue_index(a_present);
    let bc: i64 = continue_index(b_present);
    if ac == 0 || bc == 0 { return ac == bc; }
    return text_eq(&a_fields[ac as usize], &b_fields[bc as usize]);
}

pub fn escape_close_tag(text: &str, tag: &str) -> String {
    let mut out: String = String::new();
    let mut run: i64 = 0;
    let mut i: i64 = 0;
    let end: i64 = text.len() as i64;
    let width: i64 = tag.len() as i64 + 2;
    while i <= end - width {
        if text.as_bytes()[i as usize] == 60 && text.as_bytes()[(i + 1) as usize] == 47
            && text.is_char_boundary((i + width) as usize) && text.is_char_boundary((i + 2) as usize)
            && text_eq(&text[(i + 2) as usize..(i + width) as usize], tag)
            && text.is_char_boundary(i as usize) {
            out.push_str(&text[run as usize..i as usize]);
            out.push_str("<\\/");
            out.push_str(tag);
            run = i + width;
            i = run;
        } else {
            i = i + 1;
        }
    }
    out.push_str(&text[run as usize..end as usize]);
    return out;
}

pub fn join_sections(parts: &Vec<String>, separator: &str, skip_empty: bool, mask: i64) -> String {
    let mut out: String = String::new();
    let mut i: i64 = 0;
    let mut wrote: bool = false;
    let mut selected: i64 = mask;
    while i < parts.len() as i64 {
        let part: &str = &parts[i as usize];
        if selected % 2 != 0 && (!skip_empty || part.len() as i64 != 0) {
            if wrote { out.push_str(separator); }
            out.push_str(part);
            wrote = true;
        }
        selected = selected / 2;
        i = i + 1;
    }
    return out;
}

pub fn attrs(names: &Vec<String>, values: &Vec<String>) -> String {
    let mut out: String = String::new();
    let mut i: i64 = 0;
    while i < names.len() as i64 && i < values.len() as i64 && i < 5 {
        if i > 0 { out.push_str(" "); }
        let names_text: &str = &names[i as usize];
        out.push_str(names_text);
        out.push_str("=\"");
        let values_text: &str = &values[i as usize];
        out.push_str(values_text);
        out.push_str("\"");
        i = i + 1;
    }
    return out;
}

pub fn wrap_block(tag: &str, attrs: &str, task: &str, body: &str, command: bool) -> String {
    let mut out: String = String::new();
    out.push_str("<");
    out.push_str(tag);
    out.push_str(" ");
    out.push_str(attrs);
    out.push_str(">\n");
    if !command {
        out.push_str(task);
        out.push_str("\n");
    }
    out.push_str(body);
    out.push_str("\n</");
    out.push_str(tag);
    out.push_str(">");
    return out;
}

pub fn delivery_text(head: &str, blocks: &Vec<String>, steer: bool, tail: &str) -> String {
    let mut out: String = String::new();
    out.push_str(head);
    let mut i: i64 = 0;
    while i < blocks.len() as i64 {
        out.push_str("\n\n");
        let blocks_text: &str = &blocks[i as usize];
        out.push_str(blocks_text);
        i = i + 1;
    }
    if steer {
        out.push_str("\n\n");
        out.push_str(tail);
    }
    return out;
}

pub fn failures_text(tools: &Vec<String>, stages: &Vec<String>, kinds: &Vec<String>, messages: &Vec<String>) -> String {
    let mut out: String = String::new();
    let mut i: i64 = 0;
    let n: i64 = messages.len() as i64;
    while i < n && i < 5 && i < tools.len() as i64 && i < stages.len() as i64 && i < kinds.len() as i64 {
        if i > 0 { out.push_str(" | "); }
        let tools_text: &str = &tools[i as usize];
        out.push_str(tools_text);
        out.push_str("/");
        let stages_text: &str = &stages[i as usize];
        out.push_str(stages_text);
        out.push_str("/");
        let kinds_text: &str = &kinds[i as usize];
        out.push_str(kinds_text);
        out.push_str(": ");
        let message: &str = &messages[i as usize];
        let end: i64 = cut_byte(message, 100);
        out.push_str(&message[0..end as usize]);
        i = i + 1;
    }
    let extra: i64 = failures_extra(n);
    if extra > 0 {
        out.push_str(" (+");
        std::fmt::Write::write_fmt(&mut out, format_args!("{}", extra)).unwrap();
        out.push_str(")");
    }
    return out;
}
