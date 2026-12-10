// LMAP-A / LMAP-AAC hand Rust: the pure decision logic of four Lair pieces (Lair commit dc75b4738), written first, as a
// Rust programmer writes the job. root.pruv ports this file with the same structure (README.md, structure table).
#![allow(dead_code)]

// ---------------------------------------------------------------- host/guest-page-number.ts
// The JSON layer hands over the value as `Some(n)` when it is a number that is an exact integer in i64 range and
// `None` otherwise (string, null, 1.5, NaN, 1e300 ...); every such value is outside 1..=MAX, so nothing is lost.
// The input can be negative (i64); an accepted page number cannot (u64).
pub const GUEST_PAGE_NUMBER_MAX: i64 = 2_147_483_647;

pub fn guest_page_number_of(value: Option<i64>) -> Option<u64> {
    match value {
        Some(n) if n >= 1 && n <= GUEST_PAGE_NUMBER_MAX => Some(n as u64),
        _ => None,
    }
}

// ---------------------------------------------------------------- speech/index.ts:94 (whisper audioCtx)
// 15 s window (audioCtx 750) only on a build with the fast window and for at most 14 s of 16 kHz 16-bit PCM;
// otherwise 0, which is the value Lair passes to whisper for the model's 30 s window (not a "none" marker). TS compares
// `byteLength / 2` (a real division) with the sample count, which is `bytes <= 2 * samples` for every integer byte
// length (an odd 448001 is 224000.5 > 224000).
pub const FAST_WINDOW_SAMPLES: usize = 14 * 16_000;
pub const FAST_AUDIO_CTX: u64 = 750;

pub fn audio_ctx(fast_window: bool, pcm_bytes: usize) -> u64 {
    if fast_window && pcm_bytes <= 2 * FAST_WINDOW_SAMPLES {
        FAST_AUDIO_CTX
    } else {
        0
    }
}

// ---------------------------------------------------------------- dialog/message-box.ts (answer rule)
// What happened on the page: a key (the DOM key string is decoded at the event boundary: "Escape", "Tab", "Enter",
// " ", anything else) or a click on a button.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Input {
    Escape,
    Tab,
    Enter,
    Space,
    Other,
    Click,
}

// What the page does with it: `Sent(i)` answer i went to the bridge (default prevented); `Focus(i)` focus button i
// (default prevented); `Held` no answer because one already went out; `Pass` the browser handles it. The answer ids
// are the caller's numbers and may be negative or past the buttons (i64).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyAction {
    Sent(i64),
    Focus(usize),
    Held,
    Pass,
}

// `at` is the focused button (a key) or the clicked button (a click); None when focus is outside the buttons.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Event {
    pub input: Input,
    pub shift: bool,
    pub composing: bool,
    pub at: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Dialog {
    count: usize,
    default_id: i64,
    cancel_id: i64,
    answered: bool,
}

impl Dialog {
    // onStart: no buttons, no page (the start message is ignored).
    pub fn start(count: usize, default_id: i64, cancel_id: i64) -> Option<Dialog> {
        if count == 0 {
            return None;
        }
        Some(Dialog { count, default_id, cancel_id, answered: false })
    }

    // `nodes[defaultId]?.focus()`.
    pub fn initial_focus(self) -> Option<usize> {
        if self.default_id >= 0 && (self.default_id as usize) < self.count {
            Some(self.default_id as usize)
        } else {
            None
        }
    }

    // The answer goes out once; later clicks and keys send nothing.
    pub fn answer(&mut self, index: i64) -> Option<i64> {
        if self.answered {
            return None;
        }
        self.answered = true;
        Some(index)
    }

    pub fn key(&mut self, input: Input, shift: bool, composing: bool, at: Option<usize>) -> KeyAction {
        match input {
            Input::Escape => {
                let id = self.cancel_id;
                match self.answer(id) {
                    Some(i) => KeyAction::Sent(i),
                    None => KeyAction::Held,
                }
            }
            Input::Tab => {
                let last = self.count - 1;
                match at {
                    Some(a) => {
                        if shift {
                            if a == 0 { KeyAction::Focus(last) } else { KeyAction::Focus(a - 1) }
                        } else if a >= last {
                            KeyAction::Focus(0)
                        } else {
                            KeyAction::Focus(a + 1)
                        }
                    }
                    None => {
                        if shift { KeyAction::Focus(last) } else { KeyAction::Focus(0) }
                    }
                }
            }
            Input::Enter | Input::Space if !composing && at.is_none() => {
                let id = self.default_id;
                match self.answer(id) {
                    Some(i) => KeyAction::Sent(i),
                    None => KeyAction::Held,
                }
            }
            Input::Click => match at {
                Some(button) => match self.answer(button as i64) {
                    Some(i) => KeyAction::Sent(i),
                    None => KeyAction::Held,
                },
                None => KeyAction::Pass,
            },
            _ => KeyAction::Pass,
        }
    }
}

// The button focused when the page opens.
pub fn first_focus(count: usize, default_id: i64) -> Option<usize> {
    let opened = Dialog::start(count, default_id, 0);
    let Some(d) = opened else { return None };
    d.initial_focus()
}

// One action per event. With no buttons there is no page, so the browser keeps every event; an event that names a
// button the page does not have cannot happen on the page and is passed through.
pub fn dialog_session(count: usize, default_id: i64, cancel_id: i64, events: &[Event]) -> Vec<KeyAction> {
    let mut acts: Vec<KeyAction> = Vec::with_capacity(events.len());
    let opened = Dialog::start(count, default_id, cancel_id);
    let Some(d0) = opened else {
        let mut k = 0;
        while k < events.len() {
            acts.push(KeyAction::Pass);
            k += 1;
        }
        return acts;
    };
    let mut d = d0;
    let mut j = 0;
    while j < events.len() {
        let e = events[j];
        let act = match e.at {
            Some(a) if a >= count => KeyAction::Pass,
            _ => d.key(e.input, e.shift, e.composing, e.at),
        };
        acts.push(act);
        j += 1;
    }
    acts
}

// ---------------------------------------------------------------- documents/kinds.ts
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DocKind {
    Pdf,
    Docx,
    Xlsx,
    Csv,
    Text,
    Image,
    Unknown,
    Unsupported,
}

// The extension after the last dot of the last path component (`/` or `\`), not lowered; "" when the component has
// no dot or starts with its only dot. A dot is ASCII, so the slice starts on a char boundary.
fn extension_of(name: &str) -> &str {
    let bytes = name.as_bytes();
    let mut start = bytes.len();
    while start > 0 && bytes[start - 1] != b'/' && bytes[start - 1] != b'\\' {
        start -= 1;
    }
    let mut dot = bytes.len();
    while dot > start && bytes[dot - 1] != b'.' {
        dot -= 1;
    }
    // dot - 1 is the dot; `dot > 0` in TS is "not the first byte of the component".
    if dot > start + 1 { &name[dot..] } else { &name[bytes.len()..] }
}

// ASCII case-insensitive equality against a lower-case table entry (std `eq_ignore_ascii_case`, written out).
fn ext_is(ext: &str, entry: &str) -> bool {
    let (a, b) = (ext.as_bytes(), entry.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut k = 0;
    while k < a.len() {
        let mut c = a[k];
        if c >= b'A' && c <= b'Z' {
            c += 32;
        }
        if c != b[k] {
            return false;
        }
        k += 1;
    }
    true
}

fn listed<const N: usize>(table: [&str; N], ext: &str) -> bool {
    let mut i = 0;
    while i < table.len() {
        if ext_is(ext, table[i]) {
            return true;
        }
        i += 1;
    }
    false
}

pub fn kind_of(name: &str) -> DocKind {
    let image: [&str; 8] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"];
    let text: [&str; 46] = [
        "txt", "md", "markdown", "log", "json", "jsonl", "yaml", "yml", "xml", "html", "htm", "css", "ini", "toml", "cfg",
        "conf", "env", "rst", "tex", "srt", "vtt", "js", "mjs", "cjs", "ts", "tsx", "jsx", "py", "rb", "go", "rs",
        "java", "kt", "swift", "c", "h", "cc", "cpp", "hpp", "cs", "php", "sh", "bat", "ps1", "sql", "svg",
    ];
    let unsupported: [&str; 15] =
        ["pptx", "ppt", "hwp", "hwpx", "doc", "xls", "odt", "ods", "odp", "rtf", "pages", "numbers", "key", "zip", "epub"];
    let ext = extension_of(name);
    if ext_is(ext, "pdf") {
        return DocKind::Pdf;
    }
    if ext_is(ext, "docx") {
        return DocKind::Docx;
    }
    if ext_is(ext, "xlsx") {
        return DocKind::Xlsx;
    }
    if ext_is(ext, "csv") || ext_is(ext, "tsv") {
        return DocKind::Csv;
    }
    if listed(image, ext) {
        return DocKind::Image;
    }
    if listed(text, ext) {
        return DocKind::Text;
    }
    if listed(unsupported, ext) {
        return DocKind::Unsupported;
    }
    DocKind::Unknown
}
