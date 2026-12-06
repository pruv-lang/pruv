pub struct Ago { pub unit: i64, pub count: i64 }
pub struct Line { pub text: i64, pub tone: i64, pub button: i64, pub label: i64, pub bar: i64, pub percent: i64 }

pub fn unit_now() -> i64 { return 0; }
pub fn unit_minute() -> i64 { return 1; }
pub fn unit_hour() -> i64 { return 2; }
pub fn unit_day() -> i64 { return 3; }

pub fn text_finishing_wait() -> i64 { return 0; }
pub fn text_other_window_wait() -> i64 { return 1; }
pub fn text_off_reason() -> i64 { return 2; }
pub fn text_off_default() -> i64 { return 3; }
pub fn text_checking() -> i64 { return 4; }
pub fn text_updated_checked() -> i64 { return 5; }
pub fn text_observing_checked() -> i64 { return 6; }
pub fn text_idle_checked() -> i64 { return 7; }
pub fn text_confirmed() -> i64 { return 8; }
pub fn text_observing() -> i64 { return 9; }
pub fn text_idle_never() -> i64 { return 10; }
pub fn text_saved_sandbox() -> i64 { return 11; }
pub fn text_saved_deb() -> i64 { return 12; }
pub fn text_available_sandbox() -> i64 { return 13; }
pub fn text_available_link() -> i64 { return 14; }
pub fn text_available_version() -> i64 { return 15; }
pub fn text_available_unknown() -> i64 { return 16; }
pub fn text_preparing_percent() -> i64 { return 17; }
pub fn text_preparing() -> i64 { return 18; }
pub fn text_ready_apply() -> i64 { return 19; }
pub fn text_ready_manual() -> i64 { return 20; }
pub fn text_finishing() -> i64 { return 21; }
pub fn text_error() -> i64 { return 22; }
pub fn text_restarting() -> i64 { return 23; }

pub fn tone_ok() -> i64 { return 0; }
pub fn tone_busy() -> i64 { return 1; }
pub fn tone_action() -> i64 { return 2; }
pub fn tone_error() -> i64 { return 3; }
pub fn tone_neutral() -> i64 { return 4; }

pub fn button_none() -> i64 { return 0; }
pub fn button_check() -> i64 { return 1; }
pub fn button_download() -> i64 { return 2; }
pub fn button_cancel() -> i64 { return 3; }
pub fn button_apply() -> i64 { return 4; }
pub fn button_folder() -> i64 { return 5; }

pub fn label_none() -> i64 { return 0; }
pub fn label_check() -> i64 { return 1; }
pub fn label_cancel_check() -> i64 { return 2; }
pub fn label_get() -> i64 { return 3; }
pub fn label_update() -> i64 { return 4; }
pub fn label_restart() -> i64 { return 5; }
pub fn label_retry() -> i64 { return 6; }

pub fn bar_none() -> i64 { return 0; }
pub fn bar_percent() -> i64 { return 1; }
pub fn bar_wait() -> i64 { return 2; }

pub fn template_empty() -> i64 { return 0; }
pub fn template_updated() -> i64 { return 1; }
pub fn template_rolled_back() -> i64 { return 2; }
pub fn template_held() -> i64 { return 3; }
pub fn template_unconfirmed() -> i64 { return 4; }
pub fn template_not_verified() -> i64 { return 5; }

pub fn ago_unit(minutes: i64) -> Ago {
    if minutes < 1 { return Ago { unit: unit_now(), count: 0 }; }
    if minutes < 60 { return Ago { unit: unit_minute(), count: minutes }; }
    let hours = minutes / 60;
    if hours < 24 { return Ago { unit: unit_hour(), count: hours }; }
    return Ago { unit: unit_day(), count: hours / 24 };
}

pub fn result_line(outcome: i64, has_reason: bool, has_log: bool, has_previous: bool) -> i64 {
    if outcome == 0 { return template_empty(); }
    if outcome == 1 { return template_updated() * 8; }
    let detail = (if has_reason { 1 } else { 0 }) + (if has_log { 2 } else { 0 }) + (if has_previous { 4 } else { 0 });
    if outcome == 2 { return template_rolled_back() * 8 + detail; }
    if outcome == 3 { return template_held() * 8 + detail; }
    if has_reason { return template_unconfirmed() * 8 + detail; }
    return template_not_verified() * 8 + detail;
}

pub fn percent(received: i64, total: i64) -> i64 {
    if received >= total { return 100; }
    return received * 100 / total;
}

pub fn update_line(
    phase: i64, waiting: i64, has_disabled_reason: bool, startup: i64,
    has_checked: bool, has_saved: bool, link_sandbox: bool, has_download_url: bool,
    has_version: bool, total: i64, received: i64, can_apply: bool, failed_download: bool
) -> Line {
    if waiting != 0 && (phase == 1 || phase == 2 || phase == 3 || phase == 6 || phase == 8) {
        return Line {
            text: if waiting == 1 { text_finishing_wait() } else { text_other_window_wait() },
            tone: tone_busy(),
            button: button_cancel(),
            label: label_cancel_check(),
            bar: bar_none(),
            percent: 0,
        };
    }
    if phase == 0 {
        return Line {
            text: if has_disabled_reason { text_off_reason() } else { text_off_default() },
            tone: tone_neutral(),
            button: button_none(),
            label: label_none(),
            bar: bar_none(),
            percent: 0,
        };
    }
    if phase == 2 {
        return Line {
            text: text_checking(),
            tone: tone_busy(),
            button: button_none(),
            label: label_none(),
            bar: bar_none(),
            percent: 0,
        };
    }
    if phase == 1 && has_checked && startup != 0 {
        return Line {
            text: if startup == 1 { text_updated_checked() } else { text_observing_checked() },
            tone: tone_ok(),
            button: button_check(),
            label: label_check(),
            bar: bar_none(),
            percent: 0,
        };
    }
    if phase == 1 && has_checked {
        return Line {
            text: text_idle_checked(),
            tone: tone_ok(),
            button: button_check(),
            label: label_check(),
            bar: bar_none(),
            percent: 0,
        };
    }
    if phase == 1 && startup != 0 {
        return Line {
            text: if startup == 1 { text_confirmed() } else { text_observing() },
            tone: tone_ok(),
            button: button_check(),
            label: label_check(),
            bar: bar_none(),
            percent: 0,
        };
    }
    if phase == 1 {
        return Line {
            text: text_idle_never(),
            tone: tone_neutral(),
            button: button_check(),
            label: label_check(),
            bar: bar_none(),
            percent: 0,
        };
    }
    if phase == 3 && has_saved {
        return Line {
            text: if link_sandbox { text_saved_sandbox() } else { text_saved_deb() },
            tone: tone_ok(),
            button: button_folder(),
            label: label_none(),
            bar: bar_none(),
            percent: 0,
        };
    }
    if phase == 3 && has_download_url {
        return Line {
            text: if link_sandbox { text_available_sandbox() } else { text_available_link() },
            tone: tone_action(),
            button: button_download(),
            label: label_get(),
            bar: bar_none(),
            percent: 0,
        };
    }
    if phase == 3 {
        return Line {
            text: if has_version { text_available_version() } else { text_available_unknown() },
            tone: tone_action(),
            button: button_download(),
            label: label_update(),
            bar: bar_none(),
            percent: 0,
        };
    }
    if phase == 4 && total > 0 {
        return Line {
            text: text_preparing_percent(),
            tone: tone_busy(),
            button: button_cancel(),
            label: label_none(),
            bar: bar_percent(),
            percent: percent(received, total),
        };
    }
    if phase == 4 {
        return Line {
            text: text_preparing(),
            tone: tone_busy(),
            button: button_cancel(),
            label: label_none(),
            bar: bar_wait(),
            percent: 0,
        };
    }
    if phase == 5 {
        return Line {
            text: text_preparing(),
            tone: tone_busy(),
            button: button_none(),
            label: label_none(),
            bar: bar_wait(),
            percent: 0,
        };
    }
    if phase == 6 && can_apply {
        return Line {
            text: text_ready_apply(),
            tone: tone_ok(),
            button: button_apply(),
            label: label_restart(),
            bar: bar_none(),
            percent: 0,
        };
    }
    if phase == 6 {
        return Line {
            text: text_ready_manual(),
            tone: tone_ok(),
            button: button_folder(),
            label: label_none(),
            bar: bar_none(),
            percent: 0,
        };
    }
    if phase == 7 {
        return Line {
            text: text_finishing(),
            tone: tone_busy(),
            button: button_none(),
            label: label_none(),
            bar: bar_none(),
            percent: 0,
        };
    }
    return Line {
        text: text_error(),
        tone: tone_error(),
        button: if failed_download { button_download() } else { button_check() },
        label: label_retry(),
        bar: bar_none(),
        percent: 0,
    };
}

pub fn with_restarting(line: Line, restarting: bool) -> Line {
    let mut out = line;
    if restarting && out.button == button_apply() {
        out.text = text_restarting();
        out.tone = tone_busy();
    }
    return out;
}

pub fn shell_quote(s: &str) -> String {
    let mut out = String::new();
    out.push('\'');
    for c in s.chars() {
        if c == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(c);
        }
    }
    out.push('\'');
    return out;
}

pub fn base_name_start(path: &str) -> usize {
    let bytes = path.as_bytes();
    let mut i: usize = bytes.len();
    while i > 0 {
        i = i - 1;
        let byte: u8 = bytes[i];
        if byte == b'/' || byte == b'\\' { return i + 1; }
    }
    return 0;
}
