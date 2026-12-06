pub fn closed_backup_kind(is_backup: bool, has_error: bool, outcome_kind: &str, confirmed: bool) -> i64 {
  if !is_backup || !has_error { return 0; }
  if outcome_kind.as_bytes() == b"aborted" { return 1; }
  if outcome_kind.as_bytes() == b"failed" { return 2; }
  if outcome_kind.as_bytes() == b"unknown" || (outcome_kind.is_empty() && !confirmed) { return 3; }
  0
}

pub fn closed_backup_cause_source(kind: i64, detail_nonempty: bool) -> i64 {
  if kind == 2 { return 1; }
  if kind == 3 && detail_nonempty { return 2; }
  0
}

pub fn closed_request_message(has_error: bool, error: &str, outcome_kind: &str, folder: &str,
                              deleted: bool, has_detail: bool, detail: &str, confirmed: bool) -> String {
  if outcome_kind.as_bytes() == b"aborted" {
    let prefix: &str = "이 서버가 종료되면서 백업이 중단됐어.";
    if folder.is_empty() { return prefix.to_owned(); }
    let label: &str = " 미완성 백업 폴더 ";
    let mut suffix = " 는 지우지 못했어. 직접 확인해 줘.";
    if deleted { suffix = " 는 지웠어."; }
    let mut out = String::with_capacity(prefix.len() + label.len() + folder.len() + suffix.len());
    out.push_str(prefix);
    out.push_str(label);
    out.push_str(folder);
    out.push_str(suffix);
    return out;
  }
  if outcome_kind.as_bytes() == b"failed" {
    if has_error { return error.to_owned(); }
    if has_detail { return detail.to_owned(); }
    return "백업이 실패했어.".to_owned();
  }
  if outcome_kind.as_bytes() == b"unknown" || (outcome_kind.is_empty() && has_error && !confirmed) {
    return "결과를 확인하지 못했어. 백업 폴더에 완성 표지(manifest.json)가 있는지 확인해 줘.".to_owned();
  }
  let prefix: &str = "이 서버가 끝나 요청을 마치지 못했어.";
  if !has_error || error.is_empty() { return prefix.to_owned(); }
  let mut out = String::with_capacity(prefix.len() + 2 + error.len() + 1);
  out.push_str(prefix);
  out.push_str(" (");
  out.push_str(error);
  out.push_str(")");
  out
}
