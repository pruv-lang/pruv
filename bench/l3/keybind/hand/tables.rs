fn named_key(data: &[u8], start: usize, end: usize) -> i64 {
    if fold_eq(data, start, end, "space") { return 60; }
    if fold_eq(data, start, end, "tab") { return 61; }
    if fold_eq(data, start, end, "enter") { return 62; }
    if fold_eq(data, start, end, "backspace") { return 63; }
    if fold_eq(data, start, end, "delete") { return 64; }
    if fold_eq(data, start, end, "insert") { return 65; }
    if fold_eq(data, start, end, "home") { return 66; }
    if fold_eq(data, start, end, "end") { return 67; }
    if fold_eq(data, start, end, "pageup") { return 68; }
    if fold_eq(data, start, end, "pagedown") { return 69; }
    if fold_eq(data, start, end, "up") { return 70; }
    if fold_eq(data, start, end, "down") { return 71; }
    if fold_eq(data, start, end, "left") { return 72; }
    if fold_eq(data, start, end, "right") { return 73; }
    if fold_eq(data, start, end, "escape") { return 74; }
    if fold_eq(data, start, end, "esc") { return 74; }
    if fold_eq(data, start, end, "return") { return 62; }
    if fold_eq(data, start, end, "del") { return 64; }
    if fold_eq(data, start, end, "ins") { return 65; }
    if fold_eq(data, start, end, "pgup") { return 68; }
    if fold_eq(data, start, end, "pgdn") { return 69; }
    if fold_eq(data, start, end, "arrowup") { return 70; }
    if fold_eq(data, start, end, "arrowdown") { return 71; }
    if fold_eq(data, start, end, "arrowleft") { return 72; }
    if fold_eq(data, start, end, "arrowright") { return 73; }
    return -1;
}

fn modifier_name(data: &[u8], start: usize, end: usize) -> i64 {
    if fold_eq(data, start, end, "cmdorctrl") { return 8; }
    if fold_eq(data, start, end, "ctrl") { return 1; }
    if fold_eq(data, start, end, "alt") { return 2; }
    if fold_eq(data, start, end, "shift") { return 4; }
    if fold_eq(data, start, end, "commandorcontrol") { return 8; }
    if fold_eq(data, start, end, "commandorctrl") { return 8; }
    if fold_eq(data, start, end, "cmdorcontrol") { return 8; }
    if fold_eq(data, start, end, "control") { return 1; }
    if fold_eq(data, start, end, "option") { return 2; }
    return -1;
}

fn event_named(text: &str) -> i64 {
    if text == "Space" { return 60; }
    if text == "Tab" { return 61; }
    if text == "Enter" { return 62; }
    if text == "Backspace" { return 63; }
    if text == "Delete" { return 64; }
    if text == "Insert" { return 65; }
    if text == "Home" { return 66; }
    if text == "End" { return 67; }
    if text == "PageUp" { return 68; }
    if text == "PageDown" { return 69; }
    if text == "Escape" { return 74; }
    if text == "ArrowUp" { return 70; }
    if text == "ArrowDown" { return 71; }
    if text == "ArrowLeft" { return 72; }
    if text == "ArrowRight" { return 73; }
    if text == " " { return 60; }
    if text == "NumpadEnter" { return 62; }
    return -1;
}

fn event_symbol(text: &str) -> i64 {
    if text == "Minus" { return 75; }
    if text == "Equal" { return 76; }
    if text == "Comma" { return 77; }
    if text == "Period" { return 78; }
    if text == "Slash" { return 79; }
    if text == "Semicolon" { return 80; }
    if text == "Quote" { return 81; }
    if text == "BracketLeft" { return 82; }
    if text == "BracketRight" { return 83; }
    if text == "Backslash" { return 84; }
    if text == "Backquote" { return 85; }
    return -1;
}

fn modifier_only(text: &str) -> i64 {
    if text == "Control" { return 1; }
    if text == "Shift" { return 1; }
    if text == "Alt" { return 1; }
    if text == "Meta" { return 1; }
    if text == "AltGraph" { return 1; }
    if text == "OS" { return 1; }
    if text == "CapsLock" { return 1; }
    if text == "NumLock" { return 1; }
    if text == "ScrollLock" { return 1; }
    if text == "Fn" { return 1; }
    if text == "FnLock" { return 1; }
    if text == "Hyper" { return 1; }
    if text == "Super" { return 1; }
    return -1;
}

fn numpad_alias(text: &str) -> i64 {
    if text == "NumpadAdd" { return 76; }
    if text == "NumpadSubtract" { return 75; }
    return -1;
}

fn event_code_text(key: i64) -> &'static str {
    if key == 0 { return "KeyA"; }
    if key == 1 { return "KeyB"; }
    if key == 2 { return "KeyC"; }
    if key == 3 { return "KeyD"; }
    if key == 4 { return "KeyE"; }
    if key == 5 { return "KeyF"; }
    if key == 6 { return "KeyG"; }
    if key == 7 { return "KeyH"; }
    if key == 8 { return "KeyI"; }
    if key == 9 { return "KeyJ"; }
    if key == 10 { return "KeyK"; }
    if key == 11 { return "KeyL"; }
    if key == 12 { return "KeyM"; }
    if key == 13 { return "KeyN"; }
    if key == 14 { return "KeyO"; }
    if key == 15 { return "KeyP"; }
    if key == 16 { return "KeyQ"; }
    if key == 17 { return "KeyR"; }
    if key == 18 { return "KeyS"; }
    if key == 19 { return "KeyT"; }
    if key == 20 { return "KeyU"; }
    if key == 21 { return "KeyV"; }
    if key == 22 { return "KeyW"; }
    if key == 23 { return "KeyX"; }
    if key == 24 { return "KeyY"; }
    if key == 25 { return "KeyZ"; }
    if key == 26 { return "Digit0"; }
    if key == 27 { return "Digit1"; }
    if key == 28 { return "Digit2"; }
    if key == 29 { return "Digit3"; }
    if key == 30 { return "Digit4"; }
    if key == 31 { return "Digit5"; }
    if key == 32 { return "Digit6"; }
    if key == 33 { return "Digit7"; }
    if key == 34 { return "Digit8"; }
    if key == 35 { return "Digit9"; }
    if key == 61 { return "Tab"; }
    if key == 75 { return "Minus"; }
    if key == 76 { return "Equal"; }
    if key == 77 { return "Comma"; }
    if key == 78 { return "Period"; }
    if key == 79 { return "Slash"; }
    if key == 80 { return "Semicolon"; }
    if key == 81 { return "Quote"; }
    if key == 82 { return "BracketLeft"; }
    if key == 83 { return "BracketRight"; }
    if key == 84 { return "Backslash"; }
    if key == 85 { return "Backquote"; }
    return "";
}

fn key_text(key: i64) -> &'static str {
    if key == 0 { return "A"; }
    if key == 1 { return "B"; }
    if key == 2 { return "C"; }
    if key == 3 { return "D"; }
    if key == 4 { return "E"; }
    if key == 5 { return "F"; }
    if key == 6 { return "G"; }
    if key == 7 { return "H"; }
    if key == 8 { return "I"; }
    if key == 9 { return "J"; }
    if key == 10 { return "K"; }
    if key == 11 { return "L"; }
    if key == 12 { return "M"; }
    if key == 13 { return "N"; }
    if key == 14 { return "O"; }
    if key == 15 { return "P"; }
    if key == 16 { return "Q"; }
    if key == 17 { return "R"; }
    if key == 18 { return "S"; }
    if key == 19 { return "T"; }
    if key == 20 { return "U"; }
    if key == 21 { return "V"; }
    if key == 22 { return "W"; }
    if key == 23 { return "X"; }
    if key == 24 { return "Y"; }
    if key == 25 { return "Z"; }
    if key == 26 { return "0"; }
    if key == 27 { return "1"; }
    if key == 28 { return "2"; }
    if key == 29 { return "3"; }
    if key == 30 { return "4"; }
    if key == 31 { return "5"; }
    if key == 32 { return "6"; }
    if key == 33 { return "7"; }
    if key == 34 { return "8"; }
    if key == 35 { return "9"; }
    if key == 36 { return "F1"; }
    if key == 37 { return "F2"; }
    if key == 38 { return "F3"; }
    if key == 39 { return "F4"; }
    if key == 40 { return "F5"; }
    if key == 41 { return "F6"; }
    if key == 42 { return "F7"; }
    if key == 43 { return "F8"; }
    if key == 44 { return "F9"; }
    if key == 45 { return "F10"; }
    if key == 46 { return "F11"; }
    if key == 47 { return "F12"; }
    if key == 48 { return "F13"; }
    if key == 49 { return "F14"; }
    if key == 50 { return "F15"; }
    if key == 51 { return "F16"; }
    if key == 52 { return "F17"; }
    if key == 53 { return "F18"; }
    if key == 54 { return "F19"; }
    if key == 55 { return "F20"; }
    if key == 56 { return "F21"; }
    if key == 57 { return "F22"; }
    if key == 58 { return "F23"; }
    if key == 59 { return "F24"; }
    if key == 60 { return "Space"; }
    if key == 61 { return "Tab"; }
    if key == 62 { return "Enter"; }
    if key == 63 { return "Backspace"; }
    if key == 64 { return "Delete"; }
    if key == 65 { return "Insert"; }
    if key == 66 { return "Home"; }
    if key == 67 { return "End"; }
    if key == 68 { return "PageUp"; }
    if key == 69 { return "PageDown"; }
    if key == 70 { return "Up"; }
    if key == 71 { return "Down"; }
    if key == 72 { return "Left"; }
    if key == 73 { return "Right"; }
    if key == 74 { return "Escape"; }
    if key == 75 { return "-"; }
    if key == 76 { return "="; }
    if key == 77 { return ","; }
    if key == 78 { return "."; }
    if key == 79 { return "/"; }
    if key == 80 { return ";"; }
    if key == 81 { return "'"; }
    if key == 82 { return "["; }
    if key == 83 { return "]"; }
    if key == 84 { return "\\"; }
    if key == 85 { return "`"; }
    return "";
}

fn key_protected(code: i64, mac: bool) -> bool {
    if mac { return code == 690 || code == 709 || code == 711 || code == 713 || code == 1057 || code == 712 || code == 688 || code == 389 || code == 211; }
    return code == 88 || code == 107 || code == 109 || code == 111 || code == 455 || code == 110 || code == 86 || code == 389 || code == 211;
}

fn key_protected_mac(code: i64) -> bool {
    return code == 704 || code == 695 || code == 700 || code == 867 || code == 748 || code == 779 || code == 934 || code == 773;
}

fn key_protected_other(code: i64) -> bool {
    return code == 322 || code == 504 || code == 233 || code == 209;
}

fn web_uncatchable(code: i64, mac: bool) -> bool {
    if mac { return code == 701 || code == 707 || code == 710 || code == 1045 || code == 1051 || code == 1054 || code == 147 || code == 491 || code == 715 || code == 716 || code == 717 || code == 718 || code == 719 || code == 720 || code == 721 || code == 722 || code == 723; }
    return code == 99 || code == 105 || code == 108 || code == 443 || code == 449 || code == 452 || code == 147 || code == 491 || code == 113 || code == 114 || code == 115 || code == 116 || code == 117 || code == 118 || code == 119 || code == 120 || code == 121;
}

fn web_uncatchable_mac(code: i64) -> bool {
    return code == 704;
}

fn web_browser_keys(code: i64, mac: bool) -> bool {
    if mac { return code == 1033 || code == 1044 || code == 1041 || code == 1040 || code == 1034 || code == 1032 || code == 765 || code == 691 || code == 689 || code == 699 || code == 705 || code == 1049 || code == 695 || code == 697 || code == 706 || code == 702 || code == 708 || code == 692 || code == 764 || code == 763 || code == 714 || code == 40 || code == 46 || code == 47 || code == 932 || code == 933; }
    return code == 431 || code == 442 || code == 439 || code == 438 || code == 432 || code == 430 || code == 163 || code == 89 || code == 87 || code == 97 || code == 103 || code == 447 || code == 93 || code == 95 || code == 104 || code == 100 || code == 106 || code == 90 || code == 162 || code == 161 || code == 112 || code == 40 || code == 46 || code == 47 || code == 330 || code == 331;
}

fn leader_fixed(key: i64) -> bool {
    return key == 0 || key == 1 || key == 2 || key == 3 || key == 4 || key == 5 || key == 6 || key == 7 || key == 9 || key == 10 || key == 11 || key == 18 || key == 23 || key == 25 || key == 27 || key == 28 || key == 29 || key == 30 || key == 31 || key == 32 || key == 33 || key == 34 || key == 35 || key == 76 || key == 79 || key == 80;
}

fn leader_default(command: i64) -> i64 {
    if command == 0 { return 22; }
    if command == 1 { return 83; }
    if command == 2 { return 82; }
    if command == 3 { return 61; }
    if command == 4 { return 19; }
    if command == 5 { return 168; }
    if command == 6 { return 169; }
    return 0;
}

