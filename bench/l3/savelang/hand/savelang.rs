#[derive(Clone, Copy, PartialEq)]
pub enum TextSource { Screen, Session }
#[derive(Clone, Copy, PartialEq)]
pub enum EngineSource { English, Text }
#[derive(Clone, Copy, PartialEq)]
pub enum Lineage { Nothing, Earlier, RetryOf }
#[derive(Clone, Copy, PartialEq)]
pub enum AnswerSource { Nothing, Current, Asked, AskHost }
#[derive(Clone, Copy, PartialEq)]
pub enum Postpone { IdMismatch, Saved, SaveThrew }
#[derive(Clone, Copy, PartialEq)]
pub enum RootError { Control, Missing }
#[derive(Clone, Copy, PartialEq)]
pub enum RealRoot { Ok, Link, Missing }

pub fn text_language_source(has_session: bool) -> TextSource {
  if has_session { return TextSource::Session; }
  return TextSource::Screen;
}

pub fn engine_language_source(follows_screen: bool) -> EngineSource {
  if follows_screen { return EngineSource::Text; }
  return EngineSource::English;
}

pub fn lineage_pick(earlier_found: bool, retry_of_present: bool, retry_found: bool) -> Lineage {
  if !earlier_found { return Lineage::Nothing; }
  if retry_of_present && retry_found { return Lineage::RetryOf; }
  return Lineage::Earlier;
}

pub fn answer_lang_source(has_current: bool, current_lang_present: bool, asked_present: bool) -> AnswerSource {
  if has_current {
    if current_lang_present { return AnswerSource::Current; }
    return AnswerSource::Nothing;
  }
  if asked_present { return AnswerSource::Asked; }
  return AnswerSource::AskHost;
}

pub fn postpone_verdict(id_matches: bool, save_ok: bool) -> Postpone {
  if !id_matches { return Postpone::IdMismatch; }
  if save_ok { return Postpone::Saved; }
  return Postpone::SaveThrew;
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

pub fn save_root_check(control: bool, present: bool) -> Option<RootError> {
  if control { return Some(RootError::Control); }
  if !present { return Some(RootError::Missing); }
  return None;
}

pub fn real_root_verdict(resolved: bool, is_dir: bool, same_path: bool) -> RealRoot {
  if !resolved || !is_dir { return RealRoot::Missing; }
  if !same_path { return RealRoot::Link; }
  return RealRoot::Ok;
}
