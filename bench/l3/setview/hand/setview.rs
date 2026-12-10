// LMAP-YT. Settings view tables and search. See README for the host ABI.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Alias { General, McpSkills, DataAbout, Remote }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Git { Communication, Credentials, Author, Services, Ai }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Recovery { Resume, Limit, Overload, Order }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Model { NewChat, Delegation }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TitleKey { Empty, QuickSetup, Keyboard, Git(Git), WebNotify, ConversationColor, Model(Model), RolePolicy, AppActions, Recovery(Recovery), Literal, SearchKey }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WordsKey { Empty, QuickSetup, Keyboard, ConversationColor, Git(Git), Model(Model), RolePolicy, AppActions, WebNotify(bool), SearchKey }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode { Any, Local, Remote }
pub struct Item { pub page: String, pub row: String, pub mode: Mode, pub hidden: bool }
#[derive(Clone, Copy)]
pub struct Flags {
  pub remote: bool, pub share_available: bool, pub org_allowed: bool, pub web: bool, pub host_dictation: bool, pub host_output_folder: bool,
  pub host_save_locations: bool, pub notify_host_hidden: bool, pub git_available: bool, pub host_library_available: bool, pub has_migrate: bool, pub participant: bool,
}
pub struct Found { pub row: String, pub detail: String }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scope { Global, Project, Session }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Apply { Request, Open }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { Choice, Toggle, NoValue }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SettingPage { General, McpSkills, Remote, Conversation, Delegation, Notify, Engines, Workspace, Terminal, Speech }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Values { AnswerLanguage, AnswerDetails, EmptyPaneOpens, Approval, AutoCompact, OnLimit, Presets }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dynamic { NewChatModel }

fn alias(s: &str) -> Option<Alias> {
  if s == "mcp" || s == "skills" { return Some(Alias::McpSkills); }
  if s == "data-diagnostics" { return Some(Alias::DataAbout); }
  if s == "remote-pair" || s == "remote-route" { return Some(Alias::Remote); }
  return None;
}

fn host_page_at(i: usize, s: &str) -> bool {
  if i == 0 { return s == "engines"; }
  if i == 1 { return s == "mcp-skills"; }
  if i == 2 { return s == "migrate"; }
  if i == 3 { return s == "conversation"; }
  if i == 4 { return s == "delegation"; }
  if i == 5 { return s == "workspace"; }
  if i == 6 { return s == "git"; }
  if i == 7 { return s == "browser"; }
  if i == 8 { return s == "remote"; }
  if i == 9 { return s == "remote-share"; }
  if i == 10 { return s == "org-policy"; }
  if i == 11 { return s == "org-audit"; }
  if i == 12 { return s == "data-backup"; }
  if i == 13 { return s == "data-diagnostics"; }
  if i == 14 { return s == "data-about"; }
  return false;
}

fn host_page(s: &str) -> bool {
  let mut i: usize = 0;
  while i < 15
  {
    if host_page_at(i, s) { return true; }
    i = i + 1;
  }
  return false;
}

fn toc_gated_at(i: usize, s: &str) -> bool {
  if i == 0 { return s == "browser"; }
  if i == 1 { return s == "migrate"; }
  if i == 2 { return s == "remote-people"; }
  if i == 3 { return s == "remote-share"; }
  if i == 4 { return s == "org-policy"; }
  if i == 5 { return s == "org-audit"; }
  return false;
}

fn toc_gated(s: &str) -> bool {
  let mut i: usize = 0;
  while i < 6
  {
    if toc_gated_at(i, s) { return true; }
    i = i + 1;
  }
  return false;
}

fn dictation_row_at(i: usize, s: &str) -> bool {
  if i == 0 { return s == "speech-runner-row"; }
  if i == 1 { return s == "speech-microphone-row"; }
  if i == 2 { return s == "speech-language-row"; }
  if i == 3 { return s == "row-speech-model"; }
  return false;
}

fn dictation_row(s: &str) -> bool {
  let mut i: usize = 0;
  while i < 4
  {
    if dictation_row_at(i, s) { return true; }
    i = i + 1;
  }
  return false;
}

fn participant_page(s: &str) -> bool {
  return s == "general" || s == "about-device";
}

pub fn page_target(page: &str) -> bool {
  return host_page(page);
}

fn alias_matches(wanted: Option<Alias>, page: &str, entry: &str) -> bool {
  match wanted {
    Some(a) => {
      match a {
        Alias::General => { return entry == "general"; }
        Alias::McpSkills => { return entry == "mcp-skills"; }
        Alias::DataAbout => { return entry == "data-about"; }
        Alias::Remote => { return entry == "remote"; }
      }
    }
    None => { return entry == page; }
  }
}

pub fn settings_has_page(page: &str, toc_pages: &Vec<String>) -> bool {
  let wanted: Option<Alias> = alias(page);
  let mut i: usize = 0;
  while i < toc_pages.len()
  {
    if alias_matches(wanted, page, &toc_pages[i]) { return true; }
    i = i + 1;
  }
  return false;
}

pub fn normalize_page(page: &str, toc_pages: &Vec<String>) -> Option<Alias> {
  let wanted: Option<Alias> = alias(page);
  match wanted {
    Some(a) => { return Some(a); }
    None => {
      if toc_gated(page) && !settings_has_page(page, toc_pages) { return Some(Alias::General); }
      return None;
    }
  }
}

fn git_row(s: &str) -> Option<Git> {
  if s == "row-git-comm" { return Some(Git::Communication); }
  if s == "row-git-cred" { return Some(Git::Credentials); }
  if s == "row-git-author" { return Some(Git::Author); }
  if s == "row-git-services" { return Some(Git::Services); }
  if s == "row-git-ai" { return Some(Git::Ai); }
  return None;
}

fn recovery_title(s: &str) -> Option<Recovery> {
  if s == "recoveryResume" { return Some(Recovery::Resume); }
  if s == "recoveryLimit" { return Some(Recovery::Limit); }
  if s == "recoveryOverload" { return Some(Recovery::Overload); }
  if s == "recoveryOrder" { return Some(Recovery::Order); }
  return None;
}

fn model_row(row: &str) -> Option<Model> {
  if row == "row-new-chat-model" { return Some(Model::NewChat); }
  if row == "row-delegation-models" { return Some(Model::Delegation); }
  return None;
}

pub fn title_key(row: &str, web: bool, has_title: bool, k: &str) -> TitleKey {
  if row == "row-settings-assistant" { return TitleKey::QuickSetup; }
  if row == "row-keyboard" { return TitleKey::Keyboard; }
  match git_row(row) {
    Some(git) => { return TitleKey::Git(git); }
    None => {}
  }
  if row == "row-notify-os" && web { return TitleKey::WebNotify; }
  if row == "row-conv-color" { return TitleKey::ConversationColor; }
  match model_row(row) {
    Some(model) => { return TitleKey::Model(model); }
    None => {}
  }
  if row == "row-role-policy" { return TitleKey::RolePolicy; }
  if row == "row-app-actions" { return TitleKey::AppActions; }
  match recovery_title(k) {
    Some(recovery) => { return TitleKey::Recovery(recovery); }
    None => {}
  }
  if has_title { return TitleKey::Literal; }
  if k.len() != 0 { return TitleKey::SearchKey; }
  return TitleKey::Empty;
}

pub fn words_key(row: &str, web: bool, has_title: bool, k: &str) -> WordsKey {
  if row == "row-settings-assistant" { return WordsKey::QuickSetup; }
  if row == "row-keyboard" { return WordsKey::Keyboard; }
  if row == "row-conv-color" { return WordsKey::ConversationColor; }
  match git_row(row) {
    Some(git) => { return WordsKey::Git(git); }
    None => {}
  }
  match model_row(row) {
    Some(model) => { return WordsKey::Model(model); }
    None => {}
  }
  if row == "row-role-policy" { return WordsKey::RolePolicy; }
  if row == "row-app-actions" { return WordsKey::AppActions; }
  if row == "row-notify-os" && web { return WordsKey::WebNotify(k.len() != 0); }
  if k.len() != 0 { return WordsKey::SearchKey; }
  return WordsKey::Empty;
}

fn keep_item(item: &Item, flags: Flags) -> bool {
  match item.mode {
    Mode::Any => {}
    Mode::Local => { if flags.remote { return false; } }
    Mode::Remote => { if !flags.remote { return false; } }
  }
  if item.hidden { return false; }
  if !flags.remote && (item.page == "remote-device" || item.page == "about-device") { return false; }
  if item.page == "remote-share" && !flags.share_available { return false; }
  if (item.page == "org-policy" || item.page == "org-audit") && !flags.org_allowed { return false; }
  if flags.web && !flags.host_dictation && item.page == "speech" && dictation_row(&item.row) { return false; }
  if item.row == "row-output-folder" && !flags.host_output_folder { return false; }
  if (item.row == "row-output-root" || item.row == "row-worktree-root") && !flags.host_save_locations { return false; }
  if flags.web && item.row == "row-device-logs" { return false; }
  if item.row == "row-notify-host" && flags.notify_host_hidden { return false; }
  if item.page == "git" && !flags.git_available { return false; }
  if item.page == "browser" && flags.remote && !flags.host_library_available { return false; }
  if item.page == "migrate" && !flags.has_migrate { return false; }
  if flags.participant && !participant_page(&item.page) { return false; }
  return true;
}

pub fn search_filter(items: &Vec<Item>, flags: Flags) -> Vec<usize> {
  let mut out: Vec<usize> = Vec::new();
  let mut i: usize = 0;
  while i < items.len()
  {
    if keep_item(&items[i], flags) {
      out.push(i);
    }
    i = i + 1;
  }
  return out;
}

fn setting_index_at(i: usize, s: &str) -> bool {
  if i == 0 { return s == "answer-language"; }
  if i == 1 { return s == "answer-detail"; }
  if i == 2 { return s == "change-marks"; }
  if i == 3 { return s == "empty-pane-open"; }
  if i == 4 { return s == "new-chat-model"; }
  if i == 5 { return s == "approval"; }
  if i == 6 { return s == "notifications"; }
  if i == 7 { return s == "auto-compact"; }
  if i == 8 { return s == "recovery-auto-resume"; }
  if i == 9 { return s == "recovery-on-limit"; }
  if i == 10 { return s == "recovery-overload-fallback"; }
  if i == 11 { return s == "delegation"; }
  if i == 12 { return s == "delegation-preset"; }
  if i == 13 { return s == "claude-user-mcp"; }
  if i == 14 { return s == "codex-user-mcp"; }
  if i == 15 { return s == "project-delegation-preset"; }
  if i == 16 { return s == "session-delegation-preset"; }
  if i == 17 { return s == "session-memory"; }
  if i == 18 { return s == "engine-login"; }
  if i == 19 { return s == "remote-door"; }
  if i == 20 { return s == "mcp-servers"; }
  if i == 21 { return s == "workspace"; }
  if i == 22 { return s == "folder-root"; }
  if i == 23 { return s == "save-locations"; }
  if i == 24 { return s == "theme"; }
  if i == 25 { return s == "ui-language"; }
  if i == 26 { return s == "terminal"; }
  if i == 27 { return s == "speech"; }
  if i == 28 { return s == "common-rules"; }
  if i == 29 { return s == "code-completion"; }
  if i == 30 { return s == "delegation-models"; }
  if i == 31 { return s == "recovery-order"; }
  if i == 32 { return s == "skills"; }
  if i == 33 { return s == "app-actions"; }
  return false;
}

pub fn setting_index(s: &str) -> Option<usize> {
  let mut i: usize = 0;
  while i < 34
  {
    if setting_index_at(i, s) { return Some(i); }
    i = i + 1;
  }
  return None;
}

pub fn is_setting_id(id: &str) -> bool {
  match setting_index(id) {
    Some(_) => { return true; }
    None => { return false; }
  }
}

pub fn setting_scope(index: usize) -> Scope {
  if index == 15 { return Scope::Project; }
  if index == 16 || index == 17 { return Scope::Session; }
  return Scope::Global;
}

pub fn setting_apply(index: usize) -> Apply {
  if index <= 17 { return Apply::Request; }
  return Apply::Open;
}

pub fn setting_type(index: usize) -> Kind {
  if index <= 1 || (3 <= index && index <= 5) || index == 7 || index == 9 || index == 12 || (15 <= index && index <= 16) { return Kind::Choice; }
  if index <= 17 { return Kind::Toggle; }
  return Kind::NoValue;
}

pub fn setting_page(index: usize) -> SettingPage {
  if index <= 5 || (7 <= index && index <= 10) || index == 17 || index == 31 || index == 33 { return SettingPage::Conversation; }
  if index == 6 { return SettingPage::Notify; }
  if (11 <= index && index <= 12) || (15 <= index && index <= 16) || index == 30 { return SettingPage::Delegation; }
  if (13 <= index && index <= 14) || index == 20 || index == 32 { return SettingPage::McpSkills; }
  if index == 18 { return SettingPage::Engines; }
  if index == 19 { return SettingPage::Remote; }
  if (21 <= index && index <= 23) || (28 <= index && index <= 29) { return SettingPage::Workspace; }
  if 24 <= index && index <= 25 { return SettingPage::General; }
  if index == 26 { return SettingPage::Terminal; }
  return SettingPage::Speech;
}

pub fn setting_row(index: usize) -> String {
  if index == 0 { return String::from("row-answer-language"); }
  if index == 1 { return String::from("row-answer-detail"); }
  if index == 2 { return String::from("row-change-marks"); }
  if index == 3 { return String::from("row-empty-pane-open"); }
  if index == 4 { return String::from("row-new-chat-model"); }
  if index == 5 { return String::from("row-new-chat-approval"); }
  if index == 6 { return String::from("row-notify-os"); }
  if index == 7 { return String::from("row-auto-compact"); }
  if index == 8 { return String::from("row-recovery-resume"); }
  if index == 9 { return String::from("row-recovery-limit"); }
  if index == 10 { return String::from("row-recovery-overload"); }
  if index == 11 { return String::from("row-delegation"); }
  if index == 12 || (15 <= index && index <= 16) { return String::from("row-role-policy"); }
  if index == 13 { return String::from("row-user-mcp"); }
  if index == 14 { return String::from("row-codex-user-mcp"); }
  if index == 19 { return String::from("row-remote-door"); }
  if index == 21 { return String::from("row-workspace"); }
  if index == 22 { return String::from("row-folder-root"); }
  if index == 23 { return String::from("row-output-root"); }
  if index == 24 { return String::from("row-theme"); }
  if index == 25 { return String::from("row-ui-language"); }
  if index == 28 { return String::from("row-common-rules"); }
  if index == 29 { return String::from("row-cc-enabled"); }
  if index == 30 { return String::from("row-delegation-models"); }
  if index == 31 { return String::from("row-recovery-order"); }
  if index == 33 { return String::from("row-app-actions"); }
  return String::from("");
}

pub fn setting_values(index: usize) -> Option<Values> {
  if index == 0 { return Some(Values::AnswerLanguage); }
  if index == 1 { return Some(Values::AnswerDetails); }
  if index == 3 { return Some(Values::EmptyPaneOpens); }
  if index == 5 { return Some(Values::Approval); }
  if index == 7 { return Some(Values::AutoCompact); }
  if index == 9 { return Some(Values::OnLimit); }
  if index == 12 || (15 <= index && index <= 16) { return Some(Values::Presets); }
  return None;
}

pub fn setting_dynamic(index: usize) -> Option<Dynamic> {
  if index == 4 { return Some(Dynamic::NewChatModel); }
  return None;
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

fn has_detail_parent(found: &Vec<Found>, detail: &str) -> bool {
  if detail.len() == 0 { return false; }
  let mut i: usize = 0;
  while i < found.len()
  {
    if detail_matches(&found[i].row, detail) { return true; }
    i = i + 1;
  }
  return false;
}

pub fn account_first(found: &Vec<Found>, words: &Vec<String>, known: &Vec<String>) -> Vec<usize> {
  let reorder: bool = account_query(words, known);
  let mut out: Vec<usize> = Vec::new();
  let mut i: usize = 0;
  while i < found.len()
  {
    if !reorder || !has_detail_parent(found, &found[i].detail) {
      if reorder {
        let mut j: usize = 0;
        while j < found.len()
        {
          if detail_matches(&found[i].row, &found[j].detail) {
            out.push(j);
          }
          j = j + 1;
        }
      }
      out.push(i);
    }
    i = i + 1;
  }
  return out;
}
