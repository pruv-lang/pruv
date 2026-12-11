// Hand Rust for the pure decisions of Lair fc7754176 (task operation gate).
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Op { Read, Click, Wait, Evaluate, Fetch, Fill, Press, Goto, HandoffShow, ClearSiteData, Screenshot, Cookies, Other }
#[derive(Clone, Copy)]
pub struct TextList { pub count: usize, pub max_len: usize, pub all_nonempty: bool }
pub struct Headers { pub count: usize, pub max_name: usize, pub max_value: usize, pub all_names_nonempty: bool }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SentFlag { True, False, Other }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ErrKind { Ambiguous, Timeout, Other }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outcome { Sent(usize), Ambiguous(usize), Timeout, NotFound, Failed }


fn text(n: usize, max: usize) -> bool { n > 0 && n <= max }
fn count(value: Option<i64>, max: i64) -> bool { value.is_none_or(|n| n >= 0 && n <= max) }

pub fn read_op_valid(shape: bool, selectors: TextList, attrs: TextList, offset: Option<i64>, limit: Option<i64>) -> bool {
    shape && selectors.count <= 200 && selectors.max_len <= 1000 && selectors.all_nonempty
        && attrs.count <= 20 && attrs.max_len <= 100 && attrs.all_nonempty
        && count(offset, 9007199254740991) && count(limit, 500)
}

pub fn evaluate_op_valid(expression: usize) -> bool {
    text(expression, 100000)
}

pub fn fetch_op_valid(shape: bool, url: usize, method_allowed: bool, body: Option<usize>, headers: Headers) -> bool {
    shape && text(url, 10000) && method_allowed && body.is_none_or(|len| len <= 1048576)
        && headers.count <= 50 && headers.max_name <= 200 && headers.max_value <= 8000 && headers.all_names_nonempty
}

pub fn fill_op_valid(value_is_text: bool, selector: usize, value: usize) -> bool {
    value_is_text && text(selector, 1000) && value <= 10000
}

pub fn press_op_valid(key: usize) -> bool {
    text(key, 40)
}

pub fn goto_op_valid(url: usize) -> bool {
    text(url, 10000)
}

pub fn handoff_show_op_valid(title: usize) -> bool {
    text(title, 10000)
}

pub fn clear_site_data_op_valid(kinds_allowed: bool) -> bool {
    kinds_allowed
}

pub fn screenshot_op_valid() -> bool {
    true
}

pub fn cookies_op_valid() -> bool {
    true
}

pub fn other_op_valid() -> bool {
    false
}

pub fn fit_result(size: usize) -> bool {
    size <= 262144
}

pub fn click_op_valid(shape: bool, selector: Option<usize>, index: Option<i64>, x: Option<i64>, y: Option<i64>) -> bool {
    if let Some(len) = selector {
        return shape && text(len, 1000) && (index == Some(-1) || count(index, 10000));
    }
    shape && x.is_some() && y.is_some() && count(x, 100000) && count(y, 100000)
}

pub fn wait_op_valid(shape: bool, selector: Option<usize>, url: Option<usize>, expression: Option<usize>, timeout: Option<i64>) -> bool {
    let one = if let Some(len) = selector {
        text(len, 1000) && url.is_none() && expression.is_none()
    } else if let Some(len) = url {
        text(len, 4000) && expression.is_none()
    } else {
        expression.is_some_and(|len| text(len, 100000))
    };
    shape && one && count(timeout, 60000) && timeout != Some(0)
}

pub fn label_max() -> usize {
    60
}

/// `label` is the UTF-16 length of the element name; 0 means Lair attaches none.
pub fn outcome_of(sent: SentFlag, error: ErrKind, matched: Option<usize>, label: usize) -> Outcome {
    if sent == SentFlag::True { return Outcome::Sent(label.min(label_max())); }
    if sent == SentFlag::False {
        if error == ErrKind::Ambiguous {
            if let Some(n) = matched { return Outcome::Ambiguous(n); }
        }
        if error == ErrKind::Timeout { return Outcome::Timeout; }
        return Outcome::NotFound;
    }
    Outcome::Failed
}

pub fn guard_script(deadline: f64) -> String {
    const PREFIX: &str = "if (Date.now() >= ";
    const SUFFIX: &str = ") return { sent: false, error: 'timeout' };";
    let mut script = String::with_capacity(96);
    script.push_str(PREFIX);
    write!(script, "{}", deadline.floor() as i64).unwrap();
    script.push_str(SUFFIX);
    script
}
