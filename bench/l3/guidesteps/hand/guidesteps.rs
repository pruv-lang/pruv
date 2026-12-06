#[derive(Clone, Copy)]
pub enum TextFact {
    Absent,
    NotString,
    Str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepVerdict {
    WithText,
    WithoutText,
    Bad,
    UnknownTarget,
}

pub const fn bad_max() -> usize {
    6
}

pub fn steps_count_ok(n: usize) -> bool {
    (1..=bad_max()).contains(&n)
}

pub fn step_verdict(
    extra_keys: bool,
    target_is_string: bool,
    target: &str,
    text: TextFact,
    text_len: usize,
) -> StepVerdict {
    if extra_keys || !target_is_string {
        return StepVerdict::Bad;
    }
    if !matches!(
        target,
        "settings"
            | "sidebar"
            | "new-chat"
            | "split"
            | "prompt"
            | "send"
            | "model"
            | "add-menu"
            | "palette"
            | "browser"
            | "notepad"
            | "board"
            | "settings.ui-language"
            | "settings.workspace"
            | "settings.engines"
            | "settings.conversation"
            | "settings.delegation"
            | "settings.terminal"
            | "settings.speech"
            | "settings.remote"
            | "settings.notify"
            | "settings.data-backup"
    ) {
        return StepVerdict::UnknownTarget;
    }
    match text {
        TextFact::NotString => StepVerdict::Bad,
        TextFact::Str if text_len > 160 => StepVerdict::Bad,
        TextFact::Str if text_len != 0 => StepVerdict::WithText,
        _ => StepVerdict::WithoutText,
    }
}

#[derive(Clone, Copy)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    fn right(self) -> f64 {
        self.left + self.width
    }

    fn bottom(self) -> f64 {
        self.top + self.height
    }
}

pub fn in_window(rect: Rect, win_w: f64, win_h: f64) -> bool {
    rect.right() > 0.0 && rect.bottom() > 0.0 && rect.left < win_w && rect.top < win_h
}

pub fn in_view(rect: Rect, clip: Option<Rect>, win_w: f64, win_h: f64) -> bool {
    let x = rect.left + rect.width / 2.0;
    let y = rect.top + rect.height / 2.0;
    x >= 0.0 && x <= win_w && y >= 0.0 && y <= win_h
        && clip.is_none_or(|bounds| {
            x >= bounds.left && x <= bounds.right() && y >= bounds.top && y <= bounds.bottom()
        })
}
