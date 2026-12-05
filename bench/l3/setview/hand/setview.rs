// LMAP-IM. Page code 0 means keep the input. See README for the host ABI.

fn alias_at(i: usize, s: &str) -> bool {
  if i == 0 { return (s == "mcp"); }
  if i == 1 { return (s == "skills"); }
  if i == 2 { return (s == "data-diagnostics"); }
  if i == 3 { return (s == "remote-pair"); }
  if i == 4 { return (s == "remote-route"); }
  return false;
}

fn alias_code(i: usize) -> i64 {
  if i == 0 { return 2; }
  if i == 1 { return 2; }
  if i == 2 { return 3; }
  if i == 3 { return 4; }
  if i == 4 { return 4; }
  return 0;
}

fn alias(s: &str) -> i64 {
  let mut i: usize = 0;
  while i < 5
  {
    if alias_at(i, s) { return alias_code(i); }
    i = i + 1;
  }
  return 0;
}

fn host_page_at(i: usize, s: &str) -> bool {
  if i == 0 { return (s == "engines"); }
  if i == 1 { return (s == "mcp-skills"); }
  if i == 2 { return (s == "migrate"); }
  if i == 3 { return (s == "conversation"); }
  if i == 4 { return (s == "delegation"); }
  if i == 5 { return (s == "workspace"); }
  if i == 6 { return (s == "git"); }
  if i == 7 { return (s == "browser"); }
  if i == 8 { return (s == "remote"); }
  if i == 9 { return (s == "remote-share"); }
  if i == 10 { return (s == "org-policy"); }
  if i == 11 { return (s == "org-audit"); }
  if i == 12 { return (s == "data-backup"); }
  if i == 13 { return (s == "data-diagnostics"); }
  if i == 14 { return (s == "data-about"); }
  return false;
}

fn host_page(s: &str) -> i64 {
  let mut i: usize = 0;
  while i < 15
  {
    if host_page_at(i, s) { return i as i64; }
    i = i + 1;
  }
  return -1;
}

fn toc_gated_at(i: usize, s: &str) -> bool {
  if i == 0 { return (s == "browser"); }
  if i == 1 { return (s == "migrate"); }
  if i == 2 { return (s == "remote-people"); }
  if i == 3 { return (s == "remote-share"); }
  if i == 4 { return (s == "org-policy"); }
  if i == 5 { return (s == "org-audit"); }
  return false;
}

fn toc_gated(s: &str) -> i64 {
  let mut i: usize = 0;
  while i < 6
  {
    if toc_gated_at(i, s) { return i as i64; }
    i = i + 1;
  }
  return -1;
}

fn dictation_row_at(i: usize, s: &str) -> bool {
  if i == 0 { return (s == "speech-runner-row"); }
  if i == 1 { return (s == "speech-microphone-row"); }
  if i == 2 { return (s == "speech-language-row"); }
  if i == 3 { return (s == "row-speech-model"); }
  return false;
}

fn dictation_row(s: &str) -> i64 {
  let mut i: usize = 0;
  while i < 4
  {
    if dictation_row_at(i, s) { return i as i64; }
    i = i + 1;
  }
  return -1;
}

fn participant_page_at(i: usize, s: &str) -> bool {
  if i == 0 { return (s == "general"); }
  if i == 1 { return (s == "about-device"); }
  return false;
}

fn participant_page(s: &str) -> i64 {
  let mut i: usize = 0;
  while i < 2
  {
    if participant_page_at(i, s) { return i as i64; }
    i = i + 1;
  }
  return -1;
}

pub fn page_target(page: &str) -> bool {
  return host_page(page) >= 0;
}

fn alias_matches(wanted: i64, page: &str, entry: &str) -> bool {
  if wanted == 2 { return (entry == "mcp-skills"); }
  if wanted == 3 { return (entry == "data-about"); }
  if wanted == 4 { return (entry == "remote"); }
  return (entry == page);
}

pub fn settings_has_page(page: &str, toc_pages: &Vec<String>) -> bool {
  let wanted: i64 = alias(page);
  let mut i: usize = 0;
  while i < toc_pages.len()
  {
    if alias_matches(wanted, page, &toc_pages[i]) { return true; }
    i = i + 1;
  }
  return false;
}

pub fn normalize_page(page: &str, toc_pages: &Vec<String>) -> i64 {
  let wanted: i64 = alias(page);
  if wanted == 0 && toc_gated(page) >= 0 && !settings_has_page(page, toc_pages) { return 1; }
  return wanted;
}

fn git_row_at(i: usize, s: &str) -> bool {
  if i == 0 { return (s == "row-git-comm"); }
  if i == 1 { return (s == "row-git-cred"); }
  if i == 2 { return (s == "row-git-author"); }
  if i == 3 { return (s == "row-git-services"); }
  if i == 4 { return (s == "row-git-ai"); }
  return false;
}

fn git_row(s: &str) -> i64 {
  let mut i: usize = 0;
  while i < 5
  {
    if git_row_at(i, s) { return i as i64; }
    i = i + 1;
  }
  return -1;
}

fn recovery_title_at(i: usize, s: &str) -> bool {
  if i == 0 { return (s == "recoveryResume"); }
  if i == 1 { return (s == "recoveryLimit"); }
  if i == 2 { return (s == "recoveryOverload"); }
  if i == 3 { return (s == "recoveryOrder"); }
  return false;
}

fn recovery_title_code(i: usize) -> i64 {
  if i == 0 { return 21; }
  if i == 1 { return 22; }
  if i == 2 { return 23; }
  if i == 3 { return 24; }
  return 0;
}

fn recovery_title(s: &str) -> i64 {
  let mut i: usize = 0;
  while i < 4
  {
    if recovery_title_at(i, s) { return recovery_title_code(i); }
    i = i + 1;
  }
  return 0;
}

fn model_row(row: &str) -> i64 {
  if (row == "row-new-chat-model") { return 17; }
  if (row == "row-delegation-models") { return 18; }
  return 0;
}

pub fn title_key(row: &str, web: bool, has_title: bool, k: &str) -> i64 {
  if (row == "row-settings-assistant") { return 1; }
  if (row == "row-keyboard") { return 2; }
  let git: i64 = git_row(row);
  if git >= 0 { return git + 10; }
  if (row == "row-notify-os") && web { return 15; }
  if (row == "row-conv-color") { return 16; }
  let model: i64 = model_row(row);
  if model != 0 { return model; }
  if (row == "row-role-policy") { return 19; }
  if (row == "row-app-actions") { return 20; }
  let recovery: i64 = recovery_title(k);
  if recovery != 0 { return recovery; }
  if has_title { return 25; }
  if k.len() != 0 { return 26; }
  return 0;
}

pub fn words_key(row: &str, web: bool, has_title: bool, k: &str) -> i64 {
  if (row == "row-settings-assistant") { return 1; }
  if (row == "row-keyboard") { return 2; }
  if (row == "row-conv-color") { return 16; }
  let git: i64 = git_row(row);
  if git >= 0 { return git + 10; }
  let model: i64 = model_row(row);
  if model != 0 { return model; }
  if (row == "row-role-policy") { return 19; }
  if (row == "row-app-actions") { return 20; }
  if (row == "row-notify-os") && web {
    if k.len() != 0 { return 27; }
    return 28;
  }
  if k.len() != 0 { return 26; }
  return 0;
}

fn keep_item(page: &str, row: &str, mode: i64, hidden: bool, remote: bool, share_available: bool, org_allowed: bool, web: bool, host_dictation: bool, host_output_folder: bool, host_save_locations: bool, notify_host_hidden: bool, git_available: bool, host_library_available: bool, has_migrate: bool, participant: bool) -> bool {
  if mode != 0 && ((remote && mode != 2) || (!remote && mode != 1)) { return false; }
  if hidden { return false; }
  if !remote && ((page == "remote-device") || (page == "about-device")) { return false; }
  if (page == "remote-share") && !share_available { return false; }
  if ((page == "org-policy") || (page == "org-audit")) && !org_allowed { return false; }
  if web && !host_dictation && (page == "speech") && dictation_row(row) >= 0 { return false; }
  if (row == "row-output-folder") && !host_output_folder { return false; }
  if ((row == "row-output-root") || (row == "row-worktree-root")) && !host_save_locations { return false; }
  if web && (row == "row-device-logs") { return false; }
  if (row == "row-notify-host") && notify_host_hidden { return false; }
  if (page == "git") && !git_available { return false; }
  if (page == "browser") && remote && !host_library_available { return false; }
  if (page == "migrate") && !has_migrate { return false; }
  if participant && participant_page(page) < 0 { return false; }
  return true;
}

pub fn search_filter(pages: &Vec<String>, rows: &Vec<String>, modes: &[i64], hidden: &[bool], remote: bool, share_available: bool, org_allowed: bool, web: bool, host_dictation: bool, host_output_folder: bool, host_save_locations: bool, notify_host_hidden: bool, git_available: bool, host_library_available: bool, has_migrate: bool, participant: bool) -> Vec<i64> {
  let mut out: Vec<i64> = Vec::new();
  let mut i: usize = 0;
  while i < pages.len()
  {
    if keep_item(&pages[i], &rows[i], modes[i], hidden[i], remote, share_available, org_allowed, web, host_dictation, host_output_folder, host_save_locations, notify_host_hidden, git_available, host_library_available, has_migrate, participant) {
      out.push(i as i64);
    }
    i = i + 1;
  }
  return out;
}

fn setting_index_at(i: usize, s: &str) -> bool {
  if i == 0 { return (s == "answer-language"); }
  if i == 1 { return (s == "answer-detail"); }
  if i == 2 { return (s == "change-marks"); }
  if i == 3 { return (s == "empty-pane-open"); }
  if i == 4 { return (s == "new-chat-model"); }
  if i == 5 { return (s == "approval"); }
  if i == 6 { return (s == "tool-ask"); }
  if i == 7 { return (s == "notifications"); }
  if i == 8 { return (s == "auto-compact"); }
  if i == 9 { return (s == "auto-restart"); }
  if i == 10 { return (s == "recovery-auto-resume"); }
  if i == 11 { return (s == "recovery-on-limit"); }
  if i == 12 { return (s == "recovery-overload-fallback"); }
  if i == 13 { return (s == "delegation"); }
  if i == 14 { return (s == "delegation-preset"); }
  if i == 15 { return (s == "claude-user-mcp"); }
  if i == 16 { return (s == "codex-user-mcp"); }
  if i == 17 { return (s == "project-delegation-preset"); }
  if i == 18 { return (s == "session-delegation-preset"); }
  if i == 19 { return (s == "session-memory"); }
  if i == 20 { return (s == "engine-login"); }
  if i == 21 { return (s == "remote-door"); }
  if i == 22 { return (s == "mcp-servers"); }
  if i == 23 { return (s == "workspace"); }
  if i == 24 { return (s == "folder-root"); }
  if i == 25 { return (s == "save-locations"); }
  if i == 26 { return (s == "theme"); }
  if i == 27 { return (s == "ui-language"); }
  if i == 28 { return (s == "terminal"); }
  if i == 29 { return (s == "speech"); }
  if i == 30 { return (s == "common-rules"); }
  if i == 31 { return (s == "code-completion"); }
  if i == 32 { return (s == "delegation-models"); }
  if i == 33 { return (s == "recovery-order"); }
  if i == 34 { return (s == "skills"); }
  if i == 35 { return (s == "app-actions"); }
  return false;
}

pub fn setting_index(s: &str) -> i64 {
  let mut i: usize = 0;
  while i < 36
  {
    if setting_index_at(i, s) { return i as i64; }
    i = i + 1;
  }
  return -1;
}

pub fn is_setting_id(id: &str) -> bool {
  return setting_index(id) >= 0;
}

pub fn setting_scope(index: i64) -> i64 {
  if (0 <= index && index <= 16) || (20 <= index && index <= 35) { return 1; }
  if index == 17 { return 2; }
  if (18 <= index && index <= 19) { return 3; }
  return -1;
}

pub fn setting_apply(index: i64) -> i64 {
  if (0 <= index && index <= 19) { return 1; }
  if (20 <= index && index <= 35) { return 2; }
  return -1;
}

pub fn setting_type(index: i64) -> i64 {
  if (0 <= index && index <= 1) || (3 <= index && index <= 6) || index == 8 || index == 11 || index == 14 || (17 <= index && index <= 18) { return 1; }
  if index == 2 || index == 7 || (9 <= index && index <= 10) || (12 <= index && index <= 13) || (15 <= index && index <= 16) || index == 19 { return 2; }
  if (20 <= index && index <= 35) { return 3; }
  return -1;
}

pub fn setting_page(index: i64) -> i64 {
  if (0 <= index && index <= 6) || (8 <= index && index <= 12) || index == 19 || index == 33 || index == 35 { return 5; }
  if index == 7 { return 7; }
  if (13 <= index && index <= 14) || (17 <= index && index <= 18) || index == 32 { return 6; }
  if (15 <= index && index <= 16) || index == 22 || index == 34 { return 2; }
  if index == 20 { return 8; }
  if index == 21 { return 4; }
  if (23 <= index && index <= 25) || (30 <= index && index <= 31) { return 9; }
  if (26 <= index && index <= 27) { return 1; }
  if index == 28 { return 10; }
  if index == 29 { return 11; }
  return -1;
}

pub fn setting_row(index: i64) -> i64 {
  if index == 0 { return 1; }
  if index == 1 { return 2; }
  if index == 2 { return 3; }
  if index == 3 { return 4; }
  if index == 4 { return 5; }
  if index == 5 { return 6; }
  if index == 6 { return 7; }
  if index == 7 { return 8; }
  if index == 8 { return 9; }
  if index == 9 { return 10; }
  if index == 10 { return 11; }
  if index == 11 { return 12; }
  if index == 12 { return 13; }
  if index == 13 { return 14; }
  if index == 14 || (17 <= index && index <= 18) { return 15; }
  if index == 15 { return 16; }
  if index == 16 { return 17; }
  if (19 <= index && index <= 20) || index == 22 || (28 <= index && index <= 29) || index == 34 { return 0; }
  if index == 21 { return 18; }
  if index == 23 { return 19; }
  if index == 24 { return 20; }
  if index == 25 { return 21; }
  if index == 26 { return 22; }
  if index == 27 { return 23; }
  if index == 30 { return 24; }
  if index == 31 { return 25; }
  if index == 32 { return 26; }
  if index == 33 { return 27; }
  if index == 35 { return 28; }
  return -1;
}

pub fn setting_values(index: i64) -> i64 {
  if index == 0 { return 1; }
  if index == 1 { return 2; }
  if index == 2 || index == 4 || index == 7 || (9 <= index && index <= 10) || (12 <= index && index <= 13) || (15 <= index && index <= 16) || (19 <= index && index <= 35) { return 0; }
  if index == 3 { return 3; }
  if index == 5 { return 4; }
  if index == 6 { return 5; }
  if index == 8 { return 6; }
  if index == 11 { return 7; }
  if index == 14 || (17 <= index && index <= 18) { return 8; }
  return -1;
}

pub fn setting_dynamic(index: i64) -> i64 {
  if (0 <= index && index <= 3) || (5 <= index && index <= 35) { return 0; }
  if index == 4 { return 1; }
  return -1;
}

fn matches_at(hay: &[u8], needle: &[u8], at: usize) -> bool {
  let mut j: usize = 0;
  while j < needle.len()
  {
    if hay[at + j] != needle[j] { return false; }
    j = j + 1;
  }
  return true;
}

fn includes(hay: &str, needle: &str) -> bool {
  let h = hay.as_bytes();
  let n = needle.as_bytes();
  if n.len() > h.len() { return false; }
  let last: usize = h.len() - n.len();
  let mut i: usize = 0;
  while i < last
  {
    if matches_at(h, n, i) { return true; }
    i = i + 1;
  }
  return matches_at(h, n, last);
}

pub fn match_all(words: &Vec<String>, hay: &str) -> bool {
  let mut i: usize = 0;
  while i < words.len()
  {
    if !includes(hay, &words[i]) { return false; }
    i = i + 1;
  }
  return true;
}

fn account_query(words: &Vec<String>, known: &Vec<String>) -> bool {
  let mut i: usize = 0;
  while i < words.len()
  {
    let mut j: usize = 0;
    while j < known.len()
    {
      if includes(&words[i], &known[j]) { return true; }
      j = j + 1;
    }
    i = i + 1;
  }
  return false;
}

fn detail_matches(row: &str, detail: &str) -> bool {
  let r = row.as_bytes();
  let d = detail.as_bytes();
  if d.len() == 0 || r.len() < 4 || r.len() - 4 != d.len() { return false; }
  return matches_at(r, "row-".as_bytes(), 0) && matches_at(r, d, 4);
}

fn has_detail_parent(rows: &Vec<String>, detail: &str) -> bool {
  if detail.len() == 0 { return false; }
  let mut i: usize = 0;
  while i < rows.len()
  {
    if detail_matches(&rows[i], detail) { return true; }
    i = i + 1;
  }
  return false;
}

pub fn account_first(rows: &Vec<String>, details: &Vec<String>, words: &Vec<String>, known: &Vec<String>) -> Vec<i64> {
  let reorder: bool = account_query(words, known);
  let mut out: Vec<i64> = Vec::new();
  let mut i: usize = 0;
  while i < rows.len()
  {
    if !reorder || !has_detail_parent(rows, &details[i]) {
      if reorder {
        let mut j: usize = 0;
        while j < rows.len()
        {
          if detail_matches(&rows[i], &details[j]) {
            out.push(j as i64);
          }
          j = j + 1;
        }
      }
      out.push(i as i64);
    }
    i = i + 1;
  }
  return out;
}
