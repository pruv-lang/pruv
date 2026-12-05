use std::collections::HashMap;
use std::fmt::Write;

pub struct Rgba { pub ok: bool, pub r: i64, pub g: i64, pub b: i64, pub a: i64 }
struct Decimal { end: usize, micro: i64 }

fn invalid() -> Rgba {
    Rgba { ok: false, r: 0, g: 0, b: 0, a: 0 }
}

fn ascii_space(byte: u8) -> bool {
    byte == 32 || (9 <= byte && byte <= 13)
}

fn skip_space(bytes: &[u8], mut at: usize, end: usize) -> usize {
    while at < end && ascii_space(bytes[at]) { at += 1; }
    at
}

fn fold(byte: u8) -> u8 {
    if 65 <= byte && byte <= 90 { return byte + 32; }
    byte
}

fn hex_digit(byte: u8) -> i64 {
    let lower = fold(byte);
    if 48 <= lower && lower <= 57 { return i64::from(lower - 48); }
    if 97 <= lower && lower <= 102 { return i64::from(lower - 87); }
    -1
}

fn hex_color(bytes: &[u8]) -> Rgba {
    let n = bytes.len();
    if n != 4 && n != 5 && n != 7 && n != 9 { return invalid(); }
    let mut channels = [0, 0, 0, 255];
    let mut at = 1;
    let mut channel = 0;
    while at < n {
        let hi = hex_digit(bytes[at]);
        if hi < 0 { return invalid(); }
        at += 1;
        let mut lo = hi;
        if n >= 7 {
            lo = hex_digit(bytes[at]);
            if lo < 0 { return invalid(); }
            at += 1;
        }
        channels[channel] = hi * 16 + lo;
        channel += 1;
    }
    Rgba { ok: true, r: channels[0], g: channels[1], b: channels[2], a: channels[3] }
}

fn decimal(bytes: &[u8], start: usize, end: usize) -> Decimal {
    let mut at = start;
    let mut whole = 0;
    while at < end && at - start < 3 && 48 <= bytes[at] && bytes[at] <= 57 {
        whole = whole * 10 + i64::from(bytes[at] - 48);
        at += 1;
    }
    let mut micro = whole * 1000000;
    if at < end && bytes[at] == 46 {
        at += 1;
        let first = at;
        let mut weight = 100000;
        while at < end && weight > 0 && 48 <= bytes[at] && bytes[at] <= 57 {
            micro += i64::from(bytes[at] - 48) * weight;
            weight /= 10;
            at += 1;
        }
        if at == first { return Decimal { end: at, micro: -1 }; }
    }
    if at == start { return Decimal { end: at, micro: -1 }; }
    Decimal { end: at, micro }
}

pub fn parse_color(s: &str) -> Rgba {
    let bytes = s.as_bytes();
    let n = bytes.len();
    if n == 0 { return invalid(); }
    if bytes[0] == 35 { return hex_color(bytes); }
    let start = skip_space(bytes, 0, n);
    let mut end = n;
    while end > start && ascii_space(bytes[end - 1]) { end -= 1; }
    if end - start < 6 || end - start > 66 || bytes[end - 1] != 41 { return invalid(); }
    if fold(bytes[start]) != 114 || fold(bytes[start + 1]) != 103 || fold(bytes[start + 2]) != 98 {
        return invalid();
    }
    let mut at = start + 3;
    if fold(bytes[at]) == 97 { at += 1; }
    end -= 1;
    if bytes[at] != 40 || end - at < 2 || end - at > 61 { return invalid(); }
    at = skip_space(bytes, at + 1, end);
    let mut channels = [0, 0, 0, 255];
    let mut comma = false;
    let mut channel = 0;
    while channel < 3 {
        let number = decimal(bytes, at, end);
        if number.micro < 0 || number.micro > 255000000 { return invalid(); }
        channels[channel] = (number.micro + 500000) / 1000000;
        at = skip_space(bytes, number.end, end);
        if channel == 0 { comma = at < end && bytes[at] == 44; }
        if channel < 2 {
            if comma {
                if at == end || bytes[at] != 44 { return invalid(); }
                at = skip_space(bytes, at + 1, end);
            } else if at == number.end {
                return invalid();
            }
        }
        channel += 1;
    }
    if at < end {
        if (comma && bytes[at] != 44) || (!comma && bytes[at] != 47) { return invalid(); }
        at = skip_space(bytes, at + 1, end);
        let alpha = decimal(bytes, at, end);
        if alpha.micro < 0 { return invalid(); }
        at = alpha.end;
        let mut unit = 1000000;
        if at < end && bytes[at] == 37 {
            at += 1;
            unit = 100000000;
        }
        if skip_space(bytes, at, end) != end { return invalid(); }
        let mut micro = alpha.micro;
        if micro > unit { micro = unit; }
        channels[3] = (micro * 255 + unit / 2) / unit;
    }
    Rgba { ok: true, r: channels[0], g: channels[1], b: channels[2], a: channels[3] }
}

fn token_key(index: usize) -> &'static str {
    if index == 0 { return "surface.frame"; }
    if index == 1 { return "surface.paper"; }
    if index == 2 { return "surface.pop"; }
    if index == 3 { return "surface.hover"; }
    if index == 4 { return "surface.sunken"; }
    if index == 5 { return "bubble.user"; }
    if index == 6 { return "area.sidebar.bg"; }
    if index == 7 { return "area.header.bg"; }
    if index == 8 { return "area.status.bg"; }
    if index == 9 { return "area.chat.bg"; }
    if index == 10 { return "area.input.bg"; }
    if index == 11 { return "area.panel.bg"; }
    if index == 12 { return "area.sidebar.border"; }
    if index == 13 { return "area.header.border"; }
    if index == 14 { return "area.status.border"; }
    if index == 15 { return "area.input.border"; }
    if index == 16 { return "area.panel.border"; }
    if index == 17 { return "area.panelHead.bg"; }
    if index == 18 { return "area.panelHead.border"; }
    if index == 19 { return "text.primary"; }
    if index == 20 { return "text.secondary"; }
    if index == 21 { return "text.tertiary"; }
    if index == 22 { return "text.onAccent"; }
    if index == 23 { return "title.sidebar"; }
    if index == 24 { return "title.pane"; }
    if index == 25 { return "title.terminalPane"; }
    if index == 26 { return "text.onSolid"; }
    if index == 27 { return "accent.action"; }
    if index == 28 { return "accent.pick"; }
    if index == 29 { return "selection.bg"; }
    if index == 30 { return "accent.brand"; }
    if index == 31 { return "link"; }
    if index == 32 { return "focus.ring"; }
    if index == 33 { return "status.danger"; }
    if index == 34 { return "status.success"; }
    if index == 35 { return "status.warn"; }
    if index == 36 { return "status.info"; }
    if index == 37 { return "border.normal"; }
    if index == 38 { return "border.strong"; }
    if index == 39 { return "shadow.color"; }
    if index == 40 { return "shadow.strength"; }
    if index == 41 { return "shadow.softness"; }
    if index == 42 { return "shadow.hard"; }
    if index == 43 { return "control.bg"; }
    if index == 44 { return "control.border"; }
    if index == 45 { return "control.hover"; }
    if index == 46 { return "control.press"; }
    if index == 47 { return "control.lift"; }
    if index == 48 { return "control.borderWidth"; }
    if index == 49 { return "input.border"; }
    if index == 50 { return "input.bg"; }
    if index == 51 { return "switch.on"; }
    if index == 52 { return "overlay.bg"; }
    if index == 53 { return "overlay.fg"; }
    if index == 54 { return "media.button"; }
    if index == 55 { return "fileKind.video"; }
    if index == 56 { return "fileKind.audio"; }
    if index == 57 { return "fileKind.doc"; }
    if index == 58 { return "fileKind.code"; }
    if index == 59 { return "fileKind.broken"; }
    if index == 60 { return "tag.red"; }
    if index == 61 { return "tag.orange"; }
    if index == 62 { return "tag.amber"; }
    if index == 63 { return "tag.yellow"; }
    if index == 64 { return "tag.lime"; }
    if index == 65 { return "tag.green"; }
    if index == 66 { return "tag.emerald"; }
    if index == 67 { return "tag.teal"; }
    if index == 68 { return "tag.sky"; }
    if index == 69 { return "tag.blue"; }
    if index == 70 { return "tag.indigo"; }
    if index == 71 { return "tag.violet"; }
    if index == 72 { return "tag.purple"; }
    if index == 73 { return "tag.pink"; }
    if index == 74 { return "tag.brown"; }
    if index == 75 { return "tag.gray"; }
    if index == 76 { return "tag.sand"; }
    if index == 77 { return "tag.moss"; }
    if index == 78 { return "tag.slate"; }
    if index == 79 { return "tag.lavender"; }
    if index == 80 { return "tag.rose"; }
    if index == 81 { return "tag.stone"; }
    if index == 82 { return "tag.clay"; }
    if index == 83 { return "tag.olive"; }
    if index == 84 { return "tag.plum"; }
    if index == 85 { return "tag.radius"; }
    if index == 86 { return "tag.border"; }
    if index == 87 { return "tag.text"; }
    if index == 88 { return "tab.border"; }
    if index == 89 { return "tab.activeBg"; }
    if index == 90 { return "radius.row"; }
    if index == 91 { return "radius.control"; }
    if index == 92 { return "radius.float"; }
    if index == 93 { return "radius.modal"; }
    if index == 94 { return "radius.chip"; }
    if index == 95 { return "radius.round"; }
    if index == 96 { return "font.ui"; }
    if index == 97 { return "font.body"; }
    if index == 98 { return "font.mono"; }
    if index == 99 { return "font.terminal"; }
    if index == 100 { return "text.scale"; }
    if index == 101 { return "text.bodyScale"; }
    if index == 102 { return "text.monoScale"; }
    if index == 103 { return "terminal.ansi0"; }
    if index == 104 { return "terminal.ansi1"; }
    if index == 105 { return "terminal.ansi2"; }
    if index == 106 { return "terminal.ansi3"; }
    if index == 107 { return "terminal.ansi4"; }
    if index == 108 { return "terminal.ansi5"; }
    if index == 109 { return "terminal.ansi6"; }
    if index == 110 { return "terminal.ansi7"; }
    if index == 111 { return "terminal.ansi8"; }
    if index == 112 { return "terminal.ansi9"; }
    if index == 113 { return "terminal.ansi10"; }
    if index == 114 { return "terminal.ansi11"; }
    if index == 115 { return "terminal.ansi12"; }
    if index == 116 { return "terminal.ansi13"; }
    if index == 117 { return "terminal.ansi14"; }
    if index == 118 { return "terminal.ansi15"; }
    if index == 119 { return "terminal.selection"; }
    if index == 120 { return "terminal.background"; }
    if index == 121 { return "terminal.foreground"; }
    if index == 122 { return "terminal.cursor"; }
    if index == 123 { return "code.kw"; }
    if index == 124 { return "code.str"; }
    if index == 125 { return "code.com"; }
    if index == 126 { return "code.num"; }
    if index == 127 { return "code.fn"; }
    if index == 128 { return "code.type"; }
    if index == 129 { return "code.tag"; }
    if index == 130 { return "code.bad"; }
    if index == 131 { return "code.add"; }
    if index == 132 { return "code.addText"; }
    if index == 133 { return "code.del"; }
    if index == 134 { return "code.delText"; }
    if index == 135 { return "code.selection"; }
    if index == 136 { return "code.activeLine"; }
    if index == 137 { return "code.match"; }
    if index == 138 { return "code.matchSelected"; }
    if index == 139 { return "code.commentFlash"; }
    if index == 140 { return "icons.set"; }
    if index == 141 { return "icons.scale"; }
    ""
}

fn token_kind(index: usize) -> i64 {
    let table = [
        0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 2, 2,
        1, 0, 0, 0, 0, 0,
        1, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0,
        0, 1, 0, 0, 0, 0,
        1, 1, 1, 1, 1, 1,
        3, 3, 3, 3, 2, 2,
        2, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0,
        0, 0, 4, 2,
    ];
    table[index]
}

fn first_name(index: usize, scheme: i64) -> &'static str {
    if scheme != 0 && index == 103 { return "--term-dark-ansi-0"; }
    if scheme != 0 && index == 104 { return "--term-dark-ansi-1"; }
    if scheme != 0 && index == 105 { return "--term-dark-ansi-2"; }
    if scheme != 0 && index == 106 { return "--term-dark-ansi-3"; }
    if scheme != 0 && index == 107 { return "--term-dark-ansi-4"; }
    if scheme != 0 && index == 108 { return "--term-dark-ansi-5"; }
    if scheme != 0 && index == 109 { return "--term-dark-ansi-6"; }
    if scheme != 0 && index == 110 { return "--term-dark-ansi-7"; }
    if scheme != 0 && index == 111 { return "--term-dark-ansi-8"; }
    if scheme != 0 && index == 112 { return "--term-dark-ansi-9"; }
    if scheme != 0 && index == 113 { return "--term-dark-ansi-10"; }
    if scheme != 0 && index == 114 { return "--term-dark-ansi-11"; }
    if scheme != 0 && index == 115 { return "--term-dark-ansi-12"; }
    if scheme != 0 && index == 116 { return "--term-dark-ansi-13"; }
    if scheme != 0 && index == 117 { return "--term-dark-ansi-14"; }
    if scheme != 0 && index == 118 { return "--term-dark-ansi-15"; }
    if scheme != 0 && index == 119 { return "--term-dark-selection"; }
    if scheme != 0 && index == 120 { return "--term-dark-bg"; }
    if scheme != 0 && index == 121 { return "--term-dark-fg"; }
    if scheme != 0 && index == 122 { return "--term-dark-cursor"; }
    if index == 0 { return "--ui-frame"; }
    if index == 1 { return "--ui-paper"; }
    if index == 2 { return "--ui-pop"; }
    if index == 3 { return "--bg-hover"; }
    if index == 4 { return "--bg-sunken"; }
    if index == 5 { return "--user-bubble"; }
    if index == 6 { return "--area-sidebar-bg"; }
    if index == 7 { return "--area-header-bg"; }
    if index == 8 { return "--area-status-bg"; }
    if index == 9 { return "--area-chat-bg"; }
    if index == 10 { return "--area-input-bg"; }
    if index == 11 { return "--area-panel-bg"; }
    if index == 12 { return "--area-sidebar-border"; }
    if index == 13 { return "--area-header-border"; }
    if index == 14 { return "--area-status-border"; }
    if index == 15 { return "--area-input-border"; }
    if index == 16 { return "--area-panel-border"; }
    if index == 17 { return "--area-panelhead-bg"; }
    if index == 18 { return "--area-panelhead-border"; }
    if index == 19 { return "--text-primary"; }
    if index == 20 { return "--text-secondary"; }
    if index == 21 { return "--text-tertiary"; }
    if index == 22 { return "--text-on-accent"; }
    if index == 23 { return "--title-sidebar-fg"; }
    if index == 24 { return "--title-pane-fg"; }
    if index == 25 { return "--title-term-pane-fg"; }
    if index == 26 { return "--on-solid-fg"; }
    if index == 27 { return "--action"; }
    if index == 28 { return "--pick-accent"; }
    if index == 29 { return "--selection-bg"; }
    if index == 30 { return "--brand"; }
    if index == 31 { return "--link"; }
    if index == 32 { return "--ux-focus-ring"; }
    if index == 33 { return "--danger"; }
    if index == 34 { return "--success"; }
    if index == 35 { return "--warn"; }
    if index == 36 { return "--info"; }
    if index == 37 { return "--border"; }
    if index == 38 { return "--border-strong"; }
    if index == 39 { return "--shadow-user-color"; }
    if index == 40 { return "--shadow-k"; }
    if index == 41 { return "--shadow-k-blur"; }
    if index == 42 { return "--shadow-hard"; }
    if index == 43 { return "--ctl-bg"; }
    if index == 44 { return "--ctl-border"; }
    if index == 45 { return "--ctl-hover"; }
    if index == 46 { return "--ctl-press"; }
    if index == 47 { return "--ctl-lift"; }
    if index == 48 { return "--ctl-bw"; }
    if index == 49 { return "--input-border"; }
    if index == 50 { return "--input-bg"; }
    if index == 51 { return "--switch-on"; }
    if index == 52 { return "--overlay-bg"; }
    if index == 53 { return "--overlay-fg"; }
    if index == 54 { return "--media-button-bg"; }
    if index == 55 { return "--kind-video-bg"; }
    if index == 56 { return "--kind-audio-bg"; }
    if index == 57 { return "--kind-doc-bg"; }
    if index == 58 { return "--kind-code-bg"; }
    if index == 59 { return "--kind-broken-bg"; }
    if index == 60 { return "--conv-red"; }
    if index == 61 { return "--conv-orange"; }
    if index == 62 { return "--conv-amber"; }
    if index == 63 { return "--conv-yellow"; }
    if index == 64 { return "--conv-lime"; }
    if index == 65 { return "--conv-green"; }
    if index == 66 { return "--conv-emerald"; }
    if index == 67 { return "--conv-teal"; }
    if index == 68 { return "--conv-sky"; }
    if index == 69 { return "--conv-blue"; }
    if index == 70 { return "--conv-indigo"; }
    if index == 71 { return "--conv-violet"; }
    if index == 72 { return "--conv-purple"; }
    if index == 73 { return "--conv-pink"; }
    if index == 74 { return "--conv-brown"; }
    if index == 75 { return "--conv-gray"; }
    if index == 76 { return "--conv-sand"; }
    if index == 77 { return "--conv-moss"; }
    if index == 78 { return "--conv-slate"; }
    if index == 79 { return "--conv-lavender"; }
    if index == 80 { return "--conv-rose"; }
    if index == 81 { return "--conv-stone"; }
    if index == 82 { return "--conv-clay"; }
    if index == 83 { return "--conv-olive"; }
    if index == 84 { return "--conv-plum"; }
    if index == 85 { return "--tag-r"; }
    if index == 86 { return "--tag-border"; }
    if index == 87 { return "--tag-fg"; }
    if index == 88 { return "--tab-border"; }
    if index == 89 { return "--tab-active-bg"; }
    if index == 90 { return "--ux-r-row"; }
    if index == 91 { return "--ux-r-control"; }
    if index == 92 { return "--ux-r-float"; }
    if index == 93 { return "--ux-r-modal"; }
    if index == 94 { return "--ux-r-chip"; }
    if index == 95 { return "--ux-r-round"; }
    if index == 96 { return "--font-sans"; }
    if index == 97 { return "--font-body"; }
    if index == 98 { return "--font-mono"; }
    if index == 100 { return "--text-ui-k"; }
    if index == 101 { return "--text-body-k"; }
    if index == 102 { return "--text-mono-k"; }
    if index == 103 { return "--term-light-ansi-0"; }
    if index == 104 { return "--term-light-ansi-1"; }
    if index == 105 { return "--term-light-ansi-2"; }
    if index == 106 { return "--term-light-ansi-3"; }
    if index == 107 { return "--term-light-ansi-4"; }
    if index == 108 { return "--term-light-ansi-5"; }
    if index == 109 { return "--term-light-ansi-6"; }
    if index == 110 { return "--term-light-ansi-7"; }
    if index == 111 { return "--term-light-ansi-8"; }
    if index == 112 { return "--term-light-ansi-9"; }
    if index == 113 { return "--term-light-ansi-10"; }
    if index == 114 { return "--term-light-ansi-11"; }
    if index == 115 { return "--term-light-ansi-12"; }
    if index == 116 { return "--term-light-ansi-13"; }
    if index == 117 { return "--term-light-ansi-14"; }
    if index == 118 { return "--term-light-ansi-15"; }
    if index == 119 { return "--term-light-selection"; }
    if index == 120 { return "--term-light-bg"; }
    if index == 121 { return "--term-light-fg"; }
    if index == 122 { return "--term-light-cursor"; }
    if index == 123 { return "--code-kw"; }
    if index == 124 { return "--code-str"; }
    if index == 125 { return "--code-com"; }
    if index == 126 { return "--code-num"; }
    if index == 127 { return "--code-fn"; }
    if index == 128 { return "--code-type"; }
    if index == 129 { return "--code-tag"; }
    if index == 130 { return "--code-bad"; }
    if index == 131 { return "--code-add"; }
    if index == 132 { return "--code-add-text"; }
    if index == 133 { return "--code-del"; }
    if index == 134 { return "--code-del-text"; }
    if index == 135 { return "--code-selection"; }
    if index == 136 { return "--code-active-line"; }
    if index == 137 { return "--code-match"; }
    if index == 138 { return "--code-match-selected"; }
    if index == 139 { return "--code-comment-flash"; }
    ""
}


fn token_second(index: usize) -> &'static str {
    if index == 60 { return "--conv-face-red"; }
    if index == 61 { return "--conv-face-orange"; }
    if index == 62 { return "--conv-face-amber"; }
    if index == 63 { return "--conv-face-yellow"; }
    if index == 64 { return "--conv-face-lime"; }
    if index == 65 { return "--conv-face-green"; }
    if index == 66 { return "--conv-face-emerald"; }
    if index == 67 { return "--conv-face-teal"; }
    if index == 68 { return "--conv-face-sky"; }
    if index == 69 { return "--conv-face-blue"; }
    if index == 70 { return "--conv-face-indigo"; }
    if index == 71 { return "--conv-face-violet"; }
    if index == 72 { return "--conv-face-purple"; }
    if index == 73 { return "--conv-face-pink"; }
    if index == 74 { return "--conv-face-brown"; }
    if index == 75 { return "--conv-face-gray"; }
    ""
}

fn background_name(index: usize) -> &'static str {
    if index == 0 { return "--bg-window-image"; }
    if index == 1 { return "--bg-window-opacity"; }
    if index == 2 { return "--bg-window-size"; }
    if index == 3 { return "--bg-window-repeat"; }
    if index == 4 { return "--bg-window-pos"; }
    if index == 5 { return "--bg-window-blur"; }
    if index == 6 { return "--bg-sidebar-image"; }
    if index == 7 { return "--bg-sidebar-opacity"; }
    if index == 8 { return "--bg-sidebar-size"; }
    if index == 9 { return "--bg-sidebar-repeat"; }
    if index == 10 { return "--bg-sidebar-pos"; }
    if index == 11 { return "--bg-sidebar-blur"; }
    if index == 12 { return "--bg-chat-image"; }
    if index == 13 { return "--bg-chat-opacity"; }
    if index == 14 { return "--bg-chat-size"; }
    if index == 15 { return "--bg-chat-repeat"; }
    if index == 16 { return "--bg-chat-pos"; }
    if index == 17 { return "--bg-chat-blur"; }
    if index == 18 { return "--bg-panel-image"; }
    if index == 19 { return "--bg-panel-opacity"; }
    if index == 20 { return "--bg-panel-size"; }
    if index == 21 { return "--bg-panel-repeat"; }
    if index == 22 { return "--bg-panel-pos"; }
    if index == 23 { return "--bg-panel-blur"; }
    ""
}

fn action_name(index: usize) -> &'static str {
    if index == 0 { return "--action-rgb"; }
    if index == 1 { return "--accent-rgb"; }
    if index == 2 { return "--focus-rgb"; }
    ""
}

fn icon_name(index: usize) -> &'static str {
    if index == 0 { return "regular"; }
    if index == 1 { return "thin"; }
    if index == 2 { return "light"; }
    if index == 3 { return "bold"; }
    if index == 4 { return "fill"; }
    if index == 5 { return "duotone"; }
    ""
}

fn asset_kind(index: usize) -> &'static str {
    if index == 0 { return "img"; }
    if index == 1 { return "font"; }
    if index == 2 { return "target"; }
    if index == 3 { return "icons"; }
    ""
}

fn fit_size(index: usize) -> &'static str {
    if index == 0 { return "cover"; }
    if index == 1 { return "contain"; }
    if index == 2 { return "auto"; }
    if index == 3 { return "auto"; }
    ""
}


fn font_fallback(key: &str) -> &'static str {
    if key == "font.body" { return "var(--font-sans)"; }
    if key == "font.mono" || key == "font.terminal" {
        return "ui-monospace, SFMono-Regular, 'SF Mono', Menlo, Consolas, 'Liberation Mono', monospace";
    }
    "-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif"
}

fn push_text(mut out: String, text: &str) -> String {
    if text.len() > 65536 { return out; }
    out.push_str(text);
    out
}

pub fn css_value(row_kind: i64, kind: i64, text: &str, integer: i64,
                 start: i64, count: i64, local: &[bool], names: &[String]) -> String {
    let mut out = String::new();
    if row_kind == 3 {
        let mut i = start;
        while i < start + count {
            if i > start { out.push_str(", "); }
            out.push_str("\"");
            if !local[i as usize] { out.push_str("lair-f-"); }
            out = push_text(out, &names[i as usize]);
            out.push_str("\"");
            i += 1;
        }
    } else {
        if kind == 1 { write!(out, "{integer}").unwrap(); }
        else { out = push_text(out, text); }
        if row_kind == 1 { out.push_str("px"); }
    }
    out
}

pub fn terminal_font(kind: i64, start: i64, count: i64,
                     local: &[bool], names: &[String]) -> Option<String> {
    if kind != 3 { return None; }
    Some(css_value(3, kind, "", 0, start, count, local, names))
}

pub fn asset_url(kind: i64, name: &str, theme_id: &str, web: bool) -> String {
    let mut out = String::new();
    if web { out.push_str("/lair/web/theme/"); }
    else { out.push_str("lair-theme://"); }
    out.push_str(asset_kind(kind as usize));
    out.push_str("/");
    if kind != 2 {
        out.push_str(theme_id);
        out.push_str("/");
    }
    out.push_str(name);
    out
}

fn pair(mut out: Vec<String>, name: &str, value: &str) -> Vec<String> {
    out.push(name.to_owned());
    out.push(value.to_owned());
    out
}

fn background_area(mut out: Vec<String>, area: usize, image: &str, opacity: &str,
                   fit: i64, position: &str, blur: &str, theme_id: &str, web: bool) -> Vec<String> {
    if image.is_empty() || image.len() > 4096 || blur.len() > 4096 { return out; }
    let mut fit_index = 0;
    if 0 <= fit && fit < 4 { fit_index = fit as usize; }
    let base = area * 6;
    let url = asset_url(0, image, theme_id, web);
    let mut image_css = String::from("url(\"");
    image_css = push_text(image_css, &url);
    image_css.push_str("\")");
    out = pair(out, background_name(base), &image_css);
    out = pair(out, background_name(base + 1), opacity);
    out = pair(out, background_name(base + 2), fit_size(fit_index));
    let mut repeat = "no-repeat";
    if fit_index == 2 { repeat = "repeat"; }
    out = pair(out, background_name(base + 3), repeat);
    out = pair(out, background_name(base + 4), position);
    let mut blur_css = String::from(blur);
    blur_css.push_str("px");
    pair(out, background_name(base + 5), &blur_css)
}

fn scheme_values<'a>(keys: &'a [String], layer: &[i64], scheme: i64) -> HashMap<&'a str, usize> {
    let mut index = HashMap::new();
    let mut i = 0;
    while i < keys.len() {
        if layer[i] == 0 || layer[i] == scheme + 1 {
            index.insert(keys[i].as_str(), i);
        }
        i += 1;
    }
    index
}

fn starts_with(text: &str, prefix: &str) -> bool {
    if prefix.len() > text.len() { return false; }
    let bytes = text.as_bytes();
    let head = prefix.as_bytes();
    let mut i = 0;
    while i < head.len() {
        if bytes[i] != head[i] { return false; }
        i += 1;
    }
    true
}

fn terminal_var(name: &str) -> bool {
    starts_with(name, "--term-")
}

fn rgb_text(color: Rgba) -> String {
    let mut rgb = String::new();
    write!(rgb, "{}", color.r).unwrap();
    rgb.push_str(", ");
    write!(rgb, "{}", color.g).unwrap();
    rgb.push_str(", ");
    write!(rgb, "{}", color.b).unwrap();
    rgb
}

fn derived_rgb(mut out: Vec<String>, key: &str, kind: i64, text: &str) -> Vec<String> {
    if kind != 0 || (key != "status.warn" && key != "accent.action") { return out; }
    let color = parse_color(text);
    if !color.ok { return out; }
    let rgb = rgb_text(color);
    if key == "status.warn" { out = pair(out, "--warn-rgb", &rgb); }
    else {
        let mut i = 0;
        while i < 3 {
            out = pair(out, action_name(i), &rgb);
            i += 1;
        }
    }
    out
}

fn lookup(index: &HashMap<&str, usize>, key: &str) -> Option<usize> {
    index.get(key).copied()
}

fn variable_rows(mut out: Vec<String>, index: &HashMap<&str, usize>, scheme: i64, other: bool,
                 kind: &[i64], texts: &[String], ints: &[i64], font_start: &[i64],
                 font_count: &[i64], font_local: &[bool], font_names: &[String]) -> Vec<String> {
    let mut row = 0;
    while row < 142 {
        let key = token_key(row);
        let first = first_name(row, scheme);
        if !first.is_empty() && (!other || terminal_var(first)) {
            if let Some(i) = lookup(index, key) {
                if i < kind.len() {
                    let start = font_start[i];
                    let count = font_count[i];
                    let total = font_names.len() as i64;
                    if 0 <= start && start <= total && 0 <= count && count <= 4 && count <= total - start {
                        let row_kind = token_kind(row);
                        let mut css = css_value(row_kind, kind[i], &texts[i], ints[i],
                                                start, count, font_local, font_names);
                        if row_kind == 3 && !other {
                            css.push_str(", ");
                            css.push_str(font_fallback(key));
                        }
                        out = pair(out, first, &css);
                        let second = token_second(row);
                        if !other && !second.is_empty() { out = pair(out, second, &css); }
                        if !other { out = derived_rgb(out, key, kind[i], &texts[i]); }
                    }
                }
            }
        }
        row += 1;
    }
    out
}

pub fn theme_vars(keys: &[String], layer: &[i64], kind: &[i64], texts: &[String], ints: &[i64],
                  font_start: &[i64], font_count: &[i64], font_local: &[bool], font_names: &[String],
                  images: &[String], opacity: &[String], fit: &[i64], position: &[String],
                  blur: &[String], theme_id: &str, scheme: i64, web: bool) -> Vec<String> {
    let own = scheme_values(keys, layer, scheme);
    let other = scheme_values(keys, layer, 1 - scheme);
    let mut out = Vec::new();
    out = variable_rows(out, &own, scheme, false, kind, texts, ints, font_start, font_count, font_local, font_names);
    let mut area = 0;
    while area < 4 {
        out = background_area(out, area, &images[area], &opacity[area], fit[area],
                        &position[area], &blur[area], theme_id, web);
        area += 1;
    }
    variable_rows(out, &other, 1 - scheme, true, kind, texts, ints, font_start, font_count, font_local, font_names)
}

pub fn is_apply_var(name: &str) -> bool {
    if name.is_empty() { return false; }
    if name == "--warn-rgb" { return true; }
    let mut i = 0;
    while i < 3 {
        if name == action_name(i) { return true; }
        i += 1;
    }
    i = 0;
    while i < 142 {
        if name == first_name(i, 0) || name == first_name(i, 1) || name == token_second(i) {
            return true;
        }
        i += 1;
    }
    i = 0;
    while i < 24 {
        if name == background_name(i) { return true; }
        i += 1;
    }
    false
}

pub fn theme_attrs(window: bool, sidebar: bool, chat: bool, panel: bool,
                   title_sidebar: bool, title_pane: bool, text_scale: bool,
                   body_scale: bool, mono_scale: bool) -> i64 {
    let mut bits = 0;
    if window || sidebar || chat || panel { bits += 1; }
    if window { bits += 2; }
    if title_sidebar || title_pane { bits += 4; }
    if text_scale || body_scale || mono_scale { bits += 8; }
    if chat { bits += 16; }
    if sidebar { bits += 32; }
    if panel { bits += 64; }
    bits
}

fn color_key_name(key: &str) -> bool {
    starts_with(key, "terminal.") || starts_with(key, "code.")
}

fn key_before(left: &str, right: &str) -> bool {
    left < right
}

fn append_key(mut out: String, key: &str, json: &str) -> String {
    if key.len() > 4096 || json.len() > 4096 { return out; }
    if !out.is_empty() { out.push_str(";"); }
    out.push_str(key);
    out.push_str("=");
    out.push_str(json);
    out
}

pub fn color_key(keys: &[String], jsons: &[String]) -> String {
    let n = keys.len();
    let mut order = vec![0; n];
    let mut count = 0;
    let mut i = 0;
    while i < n {
        if color_key_name(&keys[i]) {
            let mut at = count;
            while at > 0 && key_before(&keys[i], &keys[order[at - 1]]) {
                order[at] = order[at - 1];
                at -= 1;
            }
            order[at] = i;
            count += 1;
        }
        i += 1;
    }
    let mut out = String::new();
    i = 0;
    while i < count {
        let at = order[i];
        if i == 0 || key_before(&keys[order[i - 1]], &keys[at]) {
            out = append_key(out, &keys[at], &jsons[at]);
        }
        i += 1;
    }
    out
}

pub fn icon_set_code(is_string: bool, value: &str) -> i64 {
    if !is_string { return 0; }
    let mut i = 1;
    while i < 6 {
        if value == icon_name(i) { return i as i64; }
        i += 1;
    }
    0
}

pub fn icon_scale_present(is_number: bool, is_finite: bool) -> bool {
    is_number && is_finite
}
