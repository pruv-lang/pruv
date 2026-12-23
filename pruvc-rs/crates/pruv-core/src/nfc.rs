// Unicode 17.0 NFC. This module is emitted once per program using nfc().
fn compose(left: char, right: char) -> Option<char> {
    let pair = (left as u32, right as u32);
    let value = match pair {
        (_, 0..=0x2ff) => return None,
        (l @ 0x1100..=0x1112, v @ 0x1161..=0x1175) => {
            0xac00 + ((l - 0x1100) * 21 + v - 0x1161) * 28
        }
        (lv @ 0xac00..=0xd7a3, t @ 0x11a8..=0x11c2) if (lv - 0xac00) % 28 == 0 => lv + t - 0x11a7,
        _ => PAIRS[PAIRS.binary_search_by_key(&pair, |p| p.0).ok()?].1,
    };
    char::from_u32(value)
}

pub(super) fn normalize(text: &str) -> String {
    if text.is_ascii() {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut starter = None;
    let mut marks = Vec::<(u8, char)>::new();
    // Buffer only a run of non-starters. Stable ordering preserves ties.
    let mut accept = |next: Option<char>| {
        if let Some(c) = next {
            if c as u32 >= 0x300 {
                if let Ok(i) = CLASSES.binary_search_by_key(&(c as u32), |p| p.0) {
                    marks.push((CLASSES[i].1, c));
                    return;
                }
            }
        }
        marks.sort_by_key(|m| m.0);
        let mut blocked = 0;
        marks.retain(|&(class, c)| {
            if class != blocked {
                if let Some(joined) = starter.and_then(|s| compose(s, c)) {
                    starter = Some(joined);
                    return false;
                }
            }
            blocked = class;
            true
        });
        // Adjacent starters may also compose, including Hangul L+V and LV+T.
        if marks.is_empty() {
            if let Some(joined) = starter.zip(next).and_then(|(a, b)| compose(a, b)) {
                starter = Some(joined);
                return;
            }
        }
        out.extend(starter);
        out.extend(marks.drain(..).map(|m| m.1));
        starter = next;
    };
    for c in text.chars() {
        // A precomposed Hangul syllable is already a starter. A following
        // trailing consonant can still combine with an LV syllable.
        if c as u32 >= 0xc0 && !('가'..='힣').contains(&c) {
            if let Ok(i) = DECOMPOSITIONS.binary_search_by_key(&(c as u32), |p| p.0) {
                for part in DECOMPOSITIONS[i].1.chars() {
                    accept(Some(part));
                }
                continue;
            }
        }
        accept(Some(c));
    }
    accept(None);
    out
}
