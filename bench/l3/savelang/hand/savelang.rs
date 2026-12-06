pub fn text_language_source(has_session: bool) -> i64 {
  if has_session { return 1; }
  return 0;
}

pub fn engine_language_source(follows_screen: bool) -> i64 {
  if follows_screen { return 1; }
  return 0;
}

pub fn lineage_pick(earlier_found: bool, retry_of_present: bool, retry_found: bool) -> i64 {
  if !earlier_found { return 0; }
  if retry_of_present && retry_found { return 2; }
  return 1;
}

pub fn answer_lang_source(has_current: bool, current_lang_present: bool, asked_present: bool) -> i64 {
  if has_current {
    if current_lang_present { return 1; }
    return 0;
  }
  if asked_present { return 2; }
  return 3;
}

pub fn postpone_verdict(id_matches: bool, save_ok: bool) -> i64 {
  if !id_matches { return 0; }
  if save_ok { return 1; }
  return 2;
}

pub fn save_root_control(path: &str) -> bool {
  let bytes = path.as_bytes();
  let n: usize = bytes.len();
  let mut i: usize = 0;
  while i < n {
    let c: u8 = bytes[i];
    if c < 32 || c == 127 {
      return true;
    }
    if c == 194 && n - i >= 2 && 128 <= bytes[i + 1] && bytes[i + 1] <= 159 {
      return true;
    }
    if c == 226 && n - i >= 3 && bytes[i + 1] == 128 && (bytes[i + 2] == 168 || bytes[i + 2] == 169) {
      return true;
    }
    i = i + 1;
  }
  return false;
}

pub fn save_root_check(control: bool, present: bool) -> i64 {
  if control { return 1; }
  if !present { return 2; }
  return 0;
}

pub fn real_root_verdict(resolved: bool, is_dir: bool, same_path: bool) -> i64 {
  if !resolved || !is_dir { return 2; }
  if !same_path { return 1; }
  return 0;
}
