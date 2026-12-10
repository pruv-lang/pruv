// LMAP-H / LMAP-AAD hand Rust (written first): three small shared decisions from Lair dc75b4738.
//   src/shared/requests/answer-detail.ts:1-15   ANSWER_DETAILS table, default simple
//   src/shared/i18n/core.ts:12-35,57-59         isUiLanguageSetting, languageFromPreferred, resolveUiLanguage, uiLocale
//   src/desktop/theme/targets.ts:28-29          validRef (isTargetHost, isTargetRef from src/logic/theme-values.ts:24-27,
//                                               THEME_TARGET_KINDS from src/shared/theme-catalog.ts:132)
#![allow(dead_code)]

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnswerDetail { Simple, Standard, Full }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UiLanguage { Ko, En }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UiLanguageSetting { System, Ko, En }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UiLocale { KoKr, EnUs }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeTargetKind { Set, Session }

// ---------------------------------------------------------------- tables
fn index_in<const N: usize>(table: [&str; N], value: &str) -> Option<usize> {
    let mut i = 0;
    while i < table.len() {
        if table[i] == value {
            return Some(i);
        }
        i += 1;
    }
    None
}

// ---------------------------------------------------------------- shared/requests/answer-detail.ts
pub fn answer_detail_of(value: &str) -> Option<AnswerDetail> {
    let names: [&str; 3] = ["simple", "standard", "full"];
    match index_in(names, value) {
        Some(0) => Some(AnswerDetail::Simple),
        Some(1) => Some(AnswerDetail::Standard),
        Some(2) => Some(AnswerDetail::Full),
        _ => None,
    }
}

/// The Snapshot field: missing means simple.
pub fn answer_detail_or_default(field: Option<AnswerDetail>) -> AnswerDetail {
    match field {
        Some(d) => d,
        None => AnswerDetail::Simple,
    }
}

// ---------------------------------------------------------------- shared/i18n/core.ts
pub fn ui_language_setting_of(value: &str) -> Option<UiLanguageSetting> {
    let names: [&str; 3] = ["system", "ko", "en"];
    match index_in(names, value) {
        Some(0) => Some(UiLanguageSetting::System),
        Some(1) => Some(UiLanguageSetting::Ko),
        Some(2) => Some(UiLanguageSetting::En),
        _ => None,
    }
}

fn is_space(c: u8) -> bool {
    c == 32 || (c >= 9 && c <= 13)
}

fn fold(c: u8) -> u8 {
    if c >= 65 && c <= 90 { c + 32 } else { c }
}

/// `lower === code || lower.startsWith(code + '-') || lower.startsWith(code + '_')` on the ASCII-trimmed,
/// ASCII-folded tag, compared in place (TS allocates the trimmed and lowered copies).
fn tag_is(tag: &str, code: &str) -> bool {
    let (t, c) = (tag.as_bytes(), code.as_bytes());
    let mut a = 0;
    while a < t.len() && is_space(t[a]) {
        a += 1;
    }
    let mut b = t.len();
    while b > a && is_space(t[b - 1]) {
        b -= 1;
    }
    if b - a < c.len() {
        return false;
    }
    let mut k = 0;
    while k < c.len() {
        if fold(t[a + k]) != c[k] {
            return false;
        }
        k += 1;
    }
    if b - a == c.len() {
        return true;
    }
    t[a + c.len()] == 45 || t[a + c.len()] == 95
}

pub fn language_from_preferred(preferred: &[String]) -> UiLanguage {
    let codes: [&str; 2] = ["ko", "en"];
    let mut i = 0;
    while i < preferred.len() {
        let mut j = 0;
        while j < codes.len() {
            if tag_is(&preferred[i], codes[j]) {
                if j == 0 {
                    return UiLanguage::Ko;
                } else {
                    return UiLanguage::En;
                }
            }
            j += 1;
        }
        i += 1;
    }
    UiLanguage::En
}

pub fn resolve_ui_language(setting: Option<UiLanguageSetting>, preferred: &[String]) -> UiLanguage {
    match setting {
        Some(UiLanguageSetting::Ko) => UiLanguage::Ko,
        Some(UiLanguageSetting::En) => UiLanguage::En,
        _ => language_from_preferred(preferred),
    }
}

pub fn ui_locale(language: UiLanguage) -> UiLocale {
    match language {
        UiLanguage::En => UiLocale::EnUs,
        UiLanguage::Ko => UiLocale::KoKr,
    }
}

// ---------------------------------------------------------------- desktop/theme/targets.ts validRef
fn id_byte(c: u8) -> bool {
    (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c == 95 || c == 45
}

/// `^(?:local|h-[0-9A-Za-z_-]{1,64})$`
pub fn is_target_host(host: &str) -> bool {
    if host == "local" {
        return true;
    }
    let h = host.as_bytes();
    if h.len() < 3 || h.len() > 66 || h[0] != 104 || h[1] != 45 {
        return false;
    }
    let mut k = 2;
    while k < h.len() {
        if !id_byte(h[k]) {
            return false;
        }
        k += 1;
    }
    true
}

/// `^[0-9A-Za-z_.:-]{1,128}$`
pub fn is_target_ref(id: &str) -> bool {
    let d = id.as_bytes();
    if d.len() < 1 || d.len() > 128 {
        return false;
    }
    let mut k = 0;
    while k < d.len() {
        if !id_byte(d[k]) && d[k] != 46 && d[k] != 58 {
            return false;
        }
        k += 1;
    }
    true
}

pub fn target_kind_of(kind: &str) -> Option<ThemeTargetKind> {
    let names: [&str; 2] = ["set", "session"];
    match index_in(names, kind) {
        Some(0) => Some(ThemeTargetKind::Set),
        Some(1) => Some(ThemeTargetKind::Session),
        _ => None,
    }
}

pub fn valid_target_ref(host: &str, kind: &str, id: &str) -> bool {
    if !is_target_host(host) || !is_target_ref(id) {
        return false;
    }
    match target_kind_of(kind) {
        Some(_) => true,
        None => false,
    }
}
