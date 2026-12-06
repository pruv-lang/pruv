pub struct Voice {
    pub uri: String,
    pub name: String,
    pub lang: String,
    pub default: bool,
}

fn novelty(name: &str) -> bool {
    matches!(name, "Albert" | "Bad News" | "Bahh" | "Bells" | "Boing" | "Bubbles"
        | "Cellos" | "Fred" | "Good News" | "Jester" | "Junior" | "Kathy" | "Organ"
        | "Ralph" | "Superstar" | "Trinoids" | "Whisper" | "Wobble" | "Zarvox")
}

fn hangul(cp: u32) -> bool {
    (0x3131..=0x318e).contains(&cp) || (0xac00..=0xd7a3).contains(&cp)
}

pub fn pick_voice(voices: &[Voice], setting: &str, sentence: &str) -> Option<usize> {
    let mut prefix = None;
    for ch in sentence.chars() {
        if hangul(ch as u32) {
            prefix = Some(*b"ko");
            break;
        }
        if ch.is_ascii_alphabetic() { prefix = Some(*b"en"); }
    }
    let (mut first, mut default, mut ordinary) = (None, None, None);
    let (mut lang_first, mut lang_default, mut lang_ordinary) = (None, None, None);
    for (index, voice) in voices.iter().enumerate() {
        if setting != "auto" && voice.uri == setting {
            return Some(index);
        }
        let ordinary_name = !novelty(&voice.name);
        first.get_or_insert(index);
        if voice.default { default.get_or_insert(index); }
        if ordinary_name { ordinary.get_or_insert(index); }
        if prefix.is_some_and(|tag| voice.lang.as_bytes().get(..2)
            .is_some_and(|bytes| bytes.eq_ignore_ascii_case(&tag))) {
            lang_first.get_or_insert(index);
            if voice.default { lang_default.get_or_insert(index); }
            if ordinary_name { lang_ordinary.get_or_insert(index); }
        }
    }
    lang_default.or(lang_ordinary).or(lang_first).or(default).or(ordinary).or(first)
}

fn trim_ascii(text: &str) -> &str {
    text.trim_matches(|ch| matches!(ch, ' ' | '\t'..='\r'))
}

pub fn split_long(sentence: &str, max: usize) -> Vec<String> {
    assert!(max > 0);
    let mut parts = Vec::new();
    let mut rest = sentence;
    let mut units = rest.encode_utf16().count();
    while units > max {
        let mut head_end = 0;
        let mut head_units = 0;
        let mut comma = None;
        let mut space = None;
        for (start, ch) in rest.char_indices() {
            let next_units = head_units + ch.len_utf16();
            if next_units > max && start != 0 { break; }
            head_end = start + ch.len_utf8();
            head_units = next_units;
            if start > 0 {
                match ch {
                    ',' | '，' | '、' | ';' => comma = Some((head_end, head_units)),
                    ' ' => space = Some((head_end, head_units)),
                    _ => {}
                }
            }
            if head_units >= max { break; }
        }
        let (cut, cut_units) = comma.or(space).unwrap_or((head_end, head_units));
        parts.push(trim_ascii(&rest[..cut]).to_owned());
        let tail = &rest[cut..];
        rest = trim_ascii(tail);
        units -= cut_units + tail.len() - rest.len();
    }
    if !rest.is_empty() { parts.push(rest.to_owned()); }
    parts
}

fn speakable(cp: u32) -> bool {
    (48..=57).contains(&cp) || (65..=90).contains(&cp) || (97..=122).contains(&cp)
        || ((0xc0..=0xff).contains(&cp) && cp != 0xd7 && cp != 0xf7)
        || hangul(cp) || (0x4e00..=0x9fff).contains(&cp)
        || (0xff10..=0xff19).contains(&cp) || (0xff21..=0xff3a).contains(&cp)
        || (0xff41..=0xff5a).contains(&cp)
}

pub fn keep_piece(text: &str) -> bool {
    if let [byte] = text.as_bytes() {
        return byte.is_ascii_alphanumeric();
    }
    // Trim removes no letters or numbers.
    text.chars().any(|ch| speakable(ch as u32))
}
