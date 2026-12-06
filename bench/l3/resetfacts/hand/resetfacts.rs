use std::fmt::Write;

fn window_text<'a>(minutes: i64, label: &'a str, has_label: bool, id: &'a str, ko: bool) -> &'a str {
    if minutes == 10080 {
        if ko { return "주간"; }
        return "weekly";
    }
    if minutes == 300 {
        if ko { return "5시간"; }
        return "5-hour";
    }
    if minutes == 1440 {
        if ko { return "하루"; }
        return "daily";
    }
    if has_label { return label; }
    return id;
}

pub fn window_name(minutes: i64, label: &str, has_label: bool, id: &str, ko: bool) -> String {
    return window_text(minutes, label, has_label, id, ko).to_owned();
}

fn append(out: &mut String, text: &str) {
    if out.len() + text.len() <= (1usize << 40) {
        out.push_str(text);
    }
}

fn known<'a>(text: &'a str, unknown: &'a str) -> &'a str {
    if text.is_empty() { return unknown; }
    return text;
}

pub fn facts_text(
    ko: bool, with_balance: bool, near: bool, diff_ms: i64,
    account: &str, has_original: bool, original: &str, count: &str, expiry: &str,
    unlimited: bool, has_credits: bool, balance: &str,
    minutes: &[i64], scopes: &[i64], ranks: &[i64], has_labels: &[i64],
    labels: &[String], ids: &[String], percents: &[String], resets: &[String],
) -> String {
    let table = [
        "unknown", "Account: ", "\nUsed: ", "\nOriginal reset time: ",
        "\nReset credits left: ", "", "\nEarliest expiry: ", "\nCredit balance: ",
        "unlimited", "available (balance unknown)", "The original reset is in ",
        " hour(s). Waiting can save ", "credits", "a reset credit", ".\n",
        "\nThe next scheduled reset may change.",
        "모름", "계정: ", "\n쓴 비율: ", "\n원래 초기화 시각: ",
        "\n남은 초기화권: ", "개", "\n가장 빠른 만료: ", "\n크레딧 잔액: ",
        "무제한", "있음(잔액 모름)", "원래 초기화가 ", "시간 뒤입니다. 기다리면 ",
        "크레딧을", "초기화권을", " 아낄 수 있습니다.\n", "\n다음 초기화 일정이 바뀔 수 있습니다.",
    ];
    let base: usize = if ko { 16 } else { 0 };
    let unknown = table[base];
    let mut out = String::new();
    if near && diff_ms > 0 {
        let rounded = (diff_ms + 1800000) / 3600000;
        let hours = if rounded < 1 { 1 } else { rounded };
        append(&mut out, table[base + 10]);
        write!(out, "{hours}").unwrap();
        append(&mut out, table[base + 11]);
        if with_balance {
            append(&mut out, table[base + 12]);
        } else {
            append(&mut out, table[base + 13]);
        }
        append(&mut out, table[base + 14]);
    }
    append(&mut out, table[base + 1]);
    append(&mut out, account);
    append(&mut out, table[base + 2]);

    let n: usize = minutes.len();
    let mut fullest: usize = n;
    let mut i: usize = 0;
    while i < n {
        if scopes[i] == 0 {
            if fullest != n {
                append(&mut out, " · ");
            }
            if fullest == n || ranks[i] > ranks[fullest] {
                fullest = i;
            }
            append(&mut out, window_text(minutes[i], &labels[i], has_labels[i] != 0, &ids[i], ko));
            append(&mut out, " ");
            append(&mut out, &percents[i]);
            append(&mut out, "%");
        }
        i = i + 1;
    }
    if fullest == n {
        append(&mut out, unknown);
    }

    append(&mut out, table[base + 3]);
    if has_original {
        append(&mut out, known(original, unknown));
    } else if fullest != n {
        append(&mut out, known(&resets[fullest], unknown));
    } else {
        append(&mut out, unknown);
    }
    append(&mut out, table[base + 4]);
    append(&mut out, known(count, unknown));
    if !count.is_empty() {
        append(&mut out, table[base + 5]);
    }
    append(&mut out, table[base + 6]);
    append(&mut out, known(expiry, unknown));

    if with_balance {
        append(&mut out, table[base + 7]);
        if unlimited {
            append(&mut out, table[base + 8]);
        } else if !balance.is_empty() {
            append(&mut out, balance);
        } else if has_credits {
            append(&mut out, table[base + 9]);
        } else {
            append(&mut out, unknown);
        }
    } else {
        append(&mut out, table[base + 15]);
    }
    return out;
}
