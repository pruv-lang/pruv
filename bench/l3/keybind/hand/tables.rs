fn named_key(data: &[u8], start: usize, end: usize) -> Option<usize> {
    if fold_eq(data, start, end, "space") { return Some(60); }
    if fold_eq(data, start, end, "tab") { return Some(61); }
    if fold_eq(data, start, end, "enter") { return Some(62); }
    if fold_eq(data, start, end, "backspace") { return Some(63); }
    if fold_eq(data, start, end, "delete") { return Some(64); }
    if fold_eq(data, start, end, "insert") { return Some(65); }
    if fold_eq(data, start, end, "home") { return Some(66); }
    if fold_eq(data, start, end, "end") { return Some(67); }
    if fold_eq(data, start, end, "pageup") { return Some(68); }
    if fold_eq(data, start, end, "pagedown") { return Some(69); }
    if fold_eq(data, start, end, "up") { return Some(70); }
    if fold_eq(data, start, end, "down") { return Some(71); }
    if fold_eq(data, start, end, "left") { return Some(72); }
    if fold_eq(data, start, end, "right") { return Some(73); }
    if fold_eq(data, start, end, "escape") { return Some(74); }
    if fold_eq(data, start, end, "esc") { return Some(74); }
    if fold_eq(data, start, end, "return") { return Some(62); }
    if fold_eq(data, start, end, "del") { return Some(64); }
    if fold_eq(data, start, end, "ins") { return Some(65); }
    if fold_eq(data, start, end, "pgup") { return Some(68); }
    if fold_eq(data, start, end, "pgdn") { return Some(69); }
    if fold_eq(data, start, end, "arrowup") { return Some(70); }
    if fold_eq(data, start, end, "arrowdown") { return Some(71); }
    if fold_eq(data, start, end, "arrowleft") { return Some(72); }
    if fold_eq(data, start, end, "arrowright") { return Some(73); }
    return None;
}

fn modifier_name(data: &[u8], start: usize, end: usize) -> Option<Modifier> {
    if fold_eq(data, start, end, "cmdorctrl") { return Some(Modifier::CmdOrCtrl); }
    if fold_eq(data, start, end, "ctrl") { return Some(Modifier::Ctrl); }
    if fold_eq(data, start, end, "alt") { return Some(Modifier::Alt); }
    if fold_eq(data, start, end, "shift") { return Some(Modifier::Shift); }
    if fold_eq(data, start, end, "commandorcontrol") { return Some(Modifier::CmdOrCtrl); }
    if fold_eq(data, start, end, "commandorctrl") { return Some(Modifier::CmdOrCtrl); }
    if fold_eq(data, start, end, "cmdorcontrol") { return Some(Modifier::CmdOrCtrl); }
    if fold_eq(data, start, end, "control") { return Some(Modifier::Ctrl); }
    if fold_eq(data, start, end, "option") { return Some(Modifier::Alt); }
    return None;
}

fn event_named(text: &str) -> Option<usize> {
    if text == "Space" { return Some(60); }
    if text == "Tab" { return Some(61); }
    if text == "Enter" { return Some(62); }
    if text == "Backspace" { return Some(63); }
    if text == "Delete" { return Some(64); }
    if text == "Insert" { return Some(65); }
    if text == "Home" { return Some(66); }
    if text == "End" { return Some(67); }
    if text == "PageUp" { return Some(68); }
    if text == "PageDown" { return Some(69); }
    if text == "Escape" { return Some(74); }
    if text == "ArrowUp" { return Some(70); }
    if text == "ArrowDown" { return Some(71); }
    if text == "ArrowLeft" { return Some(72); }
    if text == "ArrowRight" { return Some(73); }
    if text == " " { return Some(60); }
    if text == "NumpadEnter" { return Some(62); }
    return None;
}

fn event_symbol(text: &str) -> Option<usize> {
    if text == "Minus" { return Some(75); }
    if text == "Equal" { return Some(76); }
    if text == "Comma" { return Some(77); }
    if text == "Period" { return Some(78); }
    if text == "Slash" { return Some(79); }
    if text == "Semicolon" { return Some(80); }
    if text == "Quote" { return Some(81); }
    if text == "BracketLeft" { return Some(82); }
    if text == "BracketRight" { return Some(83); }
    if text == "Backslash" { return Some(84); }
    if text == "Backquote" { return Some(85); }
    return None;
}

fn modifier_only(text: &str) -> bool {
    if text == "Control" { return true; }
    if text == "Shift" { return true; }
    if text == "Alt" { return true; }
    if text == "Meta" { return true; }
    if text == "AltGraph" { return true; }
    if text == "OS" { return true; }
    if text == "CapsLock" { return true; }
    if text == "NumLock" { return true; }
    if text == "ScrollLock" { return true; }
    if text == "Fn" { return true; }
    if text == "FnLock" { return true; }
    if text == "Hyper" { return true; }
    if text == "Super" { return true; }
    return false;
}

fn numpad_alias(text: &str) -> Option<usize> {
    if text == "NumpadAdd" { return Some(76); }
    if text == "NumpadSubtract" { return Some(75); }
    return None;
}

fn push_event_code(mut out: String, key: usize) -> String {
    match key {
        0 => out.push_str("KeyA"),
        1 => out.push_str("KeyB"),
        2 => out.push_str("KeyC"),
        3 => out.push_str("KeyD"),
        4 => out.push_str("KeyE"),
        5 => out.push_str("KeyF"),
        6 => out.push_str("KeyG"),
        7 => out.push_str("KeyH"),
        8 => out.push_str("KeyI"),
        9 => out.push_str("KeyJ"),
        10 => out.push_str("KeyK"),
        11 => out.push_str("KeyL"),
        12 => out.push_str("KeyM"),
        13 => out.push_str("KeyN"),
        14 => out.push_str("KeyO"),
        15 => out.push_str("KeyP"),
        16 => out.push_str("KeyQ"),
        17 => out.push_str("KeyR"),
        18 => out.push_str("KeyS"),
        19 => out.push_str("KeyT"),
        20 => out.push_str("KeyU"),
        21 => out.push_str("KeyV"),
        22 => out.push_str("KeyW"),
        23 => out.push_str("KeyX"),
        24 => out.push_str("KeyY"),
        25 => out.push_str("KeyZ"),
        26 => out.push_str("Digit0"),
        27 => out.push_str("Digit1"),
        28 => out.push_str("Digit2"),
        29 => out.push_str("Digit3"),
        30 => out.push_str("Digit4"),
        31 => out.push_str("Digit5"),
        32 => out.push_str("Digit6"),
        33 => out.push_str("Digit7"),
        34 => out.push_str("Digit8"),
        35 => out.push_str("Digit9"),
        61 => out.push_str("Tab"),
        75 => out.push_str("Minus"),
        76 => out.push_str("Equal"),
        77 => out.push_str("Comma"),
        78 => out.push_str("Period"),
        79 => out.push_str("Slash"),
        80 => out.push_str("Semicolon"),
        81 => out.push_str("Quote"),
        82 => out.push_str("BracketLeft"),
        83 => out.push_str("BracketRight"),
        84 => out.push_str("Backslash"),
        85 => out.push_str("Backquote"),
        _ => {}
    }
    return out;
}

fn push_key_text(mut out: String, key: usize) -> String {
    match key {
        0 => out.push_str("A"),
        1 => out.push_str("B"),
        2 => out.push_str("C"),
        3 => out.push_str("D"),
        4 => out.push_str("E"),
        5 => out.push_str("F"),
        6 => out.push_str("G"),
        7 => out.push_str("H"),
        8 => out.push_str("I"),
        9 => out.push_str("J"),
        10 => out.push_str("K"),
        11 => out.push_str("L"),
        12 => out.push_str("M"),
        13 => out.push_str("N"),
        14 => out.push_str("O"),
        15 => out.push_str("P"),
        16 => out.push_str("Q"),
        17 => out.push_str("R"),
        18 => out.push_str("S"),
        19 => out.push_str("T"),
        20 => out.push_str("U"),
        21 => out.push_str("V"),
        22 => out.push_str("W"),
        23 => out.push_str("X"),
        24 => out.push_str("Y"),
        25 => out.push_str("Z"),
        26 => out.push_str("0"),
        27 => out.push_str("1"),
        28 => out.push_str("2"),
        29 => out.push_str("3"),
        30 => out.push_str("4"),
        31 => out.push_str("5"),
        32 => out.push_str("6"),
        33 => out.push_str("7"),
        34 => out.push_str("8"),
        35 => out.push_str("9"),
        36 => out.push_str("F1"),
        37 => out.push_str("F2"),
        38 => out.push_str("F3"),
        39 => out.push_str("F4"),
        40 => out.push_str("F5"),
        41 => out.push_str("F6"),
        42 => out.push_str("F7"),
        43 => out.push_str("F8"),
        44 => out.push_str("F9"),
        45 => out.push_str("F10"),
        46 => out.push_str("F11"),
        47 => out.push_str("F12"),
        48 => out.push_str("F13"),
        49 => out.push_str("F14"),
        50 => out.push_str("F15"),
        51 => out.push_str("F16"),
        52 => out.push_str("F17"),
        53 => out.push_str("F18"),
        54 => out.push_str("F19"),
        55 => out.push_str("F20"),
        56 => out.push_str("F21"),
        57 => out.push_str("F22"),
        58 => out.push_str("F23"),
        59 => out.push_str("F24"),
        60 => out.push_str("Space"),
        61 => out.push_str("Tab"),
        62 => out.push_str("Enter"),
        63 => out.push_str("Backspace"),
        64 => out.push_str("Delete"),
        65 => out.push_str("Insert"),
        66 => out.push_str("Home"),
        67 => out.push_str("End"),
        68 => out.push_str("PageUp"),
        69 => out.push_str("PageDown"),
        70 => out.push_str("Up"),
        71 => out.push_str("Down"),
        72 => out.push_str("Left"),
        73 => out.push_str("Right"),
        74 => out.push_str("Escape"),
        75 => out.push_str("-"),
        76 => out.push_str("="),
        77 => out.push_str(","),
        78 => out.push_str("."),
        79 => out.push_str("/"),
        80 => out.push_str(";"),
        81 => out.push_str("'"),
        82 => out.push_str("["),
        83 => out.push_str("]"),
        84 => out.push_str("\\"),
        85 => out.push_str("`"),
        _ => {}
    }
    return out;
}

fn key_protected(code: usize, mac: bool) -> bool {
    if mac { return code == 690 || code == 709 || code == 711 || code == 713 || code == 1057 || code == 712 || code == 688 || code == 389 || code == 211; }
    return code == 88 || code == 107 || code == 109 || code == 111 || code == 455 || code == 110 || code == 86 || code == 389 || code == 211;
}

fn key_protected_mac(code: usize) -> bool {
    return code == 704 || code == 695 || code == 700 || code == 867 || code == 748 || code == 779 || code == 934 || code == 773;
}

fn key_protected_other(code: usize) -> bool {
    return code == 322 || code == 504 || code == 233 || code == 209;
}

fn web_uncatchable(code: usize, mac: bool) -> bool {
    if mac { return code == 701 || code == 707 || code == 710 || code == 1045 || code == 1051 || code == 1054 || code == 147 || code == 491 || code == 715 || code == 716 || code == 717 || code == 718 || code == 719 || code == 720 || code == 721 || code == 722 || code == 723; }
    return code == 99 || code == 105 || code == 108 || code == 443 || code == 449 || code == 452 || code == 147 || code == 491 || code == 113 || code == 114 || code == 115 || code == 116 || code == 117 || code == 118 || code == 119 || code == 120 || code == 121;
}

fn web_uncatchable_mac(code: usize) -> bool {
    return code == 704;
}

fn web_browser_keys(code: usize, mac: bool) -> bool {
    if mac { return code == 1033 || code == 1044 || code == 1041 || code == 1040 || code == 1034 || code == 1032 || code == 765 || code == 691 || code == 689 || code == 699 || code == 705 || code == 1049 || code == 695 || code == 697 || code == 706 || code == 702 || code == 708 || code == 692 || code == 764 || code == 763 || code == 714 || code == 40 || code == 46 || code == 47 || code == 932 || code == 933; }
    return code == 431 || code == 442 || code == 439 || code == 438 || code == 432 || code == 430 || code == 163 || code == 89 || code == 87 || code == 97 || code == 103 || code == 447 || code == 93 || code == 95 || code == 104 || code == 100 || code == 106 || code == 90 || code == 162 || code == 161 || code == 112 || code == 40 || code == 46 || code == 47 || code == 330 || code == 331;
}

fn leader_fixed(key: usize) -> bool {
    return key == 0 || key == 1 || key == 2 || key == 3 || key == 4 || key == 5 || key == 6 || key == 7 || key == 9 || key == 10 || key == 11 || key == 18 || key == 23 || key == 25 || key == 27 || key == 28 || key == 29 || key == 30 || key == 31 || key == 32 || key == 33 || key == 34 || key == 35 || key == 76 || key == 79 || key == 80;
}

fn leader_default(command: usize) -> LeaderToken {
    if command == 0 { return LeaderToken { shift: false, code: 22 }; }
    if command == 1 { return LeaderToken { shift: false, code: 83 }; }
    if command == 2 { return LeaderToken { shift: false, code: 82 }; }
    if command == 3 { return LeaderToken { shift: false, code: 61 }; }
    if command == 4 { return LeaderToken { shift: false, code: 19 }; }
    if command == 5 { return LeaderToken { shift: true, code: 82 }; }
    if command == 6 { return LeaderToken { shift: true, code: 83 }; }
    return LeaderToken { shift: false, code: 0 };
}

