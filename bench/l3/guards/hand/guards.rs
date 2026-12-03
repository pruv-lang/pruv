// LMAP-A hand Rust: the pure decision logic of four Lair pieces (Lair commit 657ef63e), written first, as a Rust
// programmer writes the job. guards.pruv ports this file with the same structure (README.md, structure table).
#![allow(dead_code)]

// ---------------------------------------------------------------- host/guest-page-number.ts
// The JSON layer hands over the value as `Some(n)` when it is a number that is an exact integer in i64 range and
// `None` otherwise (string, null, 1.5, NaN, 1e300 ...); every such value is outside 1..=MAX, so nothing is lost.
pub const GUEST_PAGE_NUMBER_MAX: i64 = 2_147_483_647;

pub fn guest_page_number_of(value: Option<i64>) -> Option<i64> {
    match value {
        Some(n) if n >= 1 && n <= GUEST_PAGE_NUMBER_MAX => Some(n),
        _ => None,
    }
}

// ---------------------------------------------------------------- speech/index.ts:72 (whisper audioCtx)
// 15 s window (audioCtx 750) only on a build with the fast window and for at most 14 s of 16 kHz 16-bit PCM;
// otherwise 0 (the model's 30 s window). TS compares `byteLength / 2` (a real division) with the sample count,
// which is `bytes <= 2 * samples` for every integer byte length (an odd 448001 is 224000.5 > 224000).
pub const FAST_WINDOW_SAMPLES: i64 = 14 * 16_000;
pub const FAST_AUDIO_CTX: i64 = 750;

pub fn audio_ctx(fast_window: bool, pcm_bytes: i64) -> i64 {
    if fast_window && pcm_bytes <= 2 * FAST_WINDOW_SAMPLES {
        FAST_AUDIO_CTX
    } else {
        0
    }
}

// ---------------------------------------------------------------- dialog/message-box.ts (answer rule)
// The DOM key string is decoded at the event boundary (not decision logic): "Escape", "Tab", "Enter", " ".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Escape,
    Tab,
    Enter,
    Space,
    Other,
}

// What the page does with a key: `Sent(i)` answer i went to the bridge (default prevented); `Focus(i)` focus button
// i (default prevented); `Held` default prevented, no answer (already answered); `Pass` the browser handles it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyAction {
    Sent(i64),
    Focus(i64),
    Held,
    Pass,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Dialog {
    count: i64,
    default_id: i64,
    cancel_id: i64,
    answered: bool,
}

impl Dialog {
    // onStart: no buttons, no page (the start message is ignored).
    pub fn start(count: i64, default_id: i64, cancel_id: i64) -> Option<Dialog> {
        if count <= 0 {
            return None;
        }
        Some(Dialog { count, default_id, cancel_id, answered: false })
    }

    // `nodes[defaultId]?.focus()`.
    pub fn initial_focus(self) -> Option<i64> {
        if self.default_id >= 0 && self.default_id < self.count {
            Some(self.default_id)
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

    // `at` is the focused button index or -1 (focus outside the buttons).
    pub fn key(&mut self, key: Key, shift: bool, composing: bool, at: i64) -> KeyAction {
        match key {
            Key::Escape => {
                let id = self.cancel_id;
                match self.answer(id) {
                    Some(i) => KeyAction::Sent(i),
                    None => KeyAction::Held,
                }
            }
            Key::Tab => {
                let last = self.count - 1;
                if shift {
                    if at <= 0 { KeyAction::Focus(last) } else { KeyAction::Focus(at - 1) }
                } else if at < 0 || at == last {
                    KeyAction::Focus(0)
                } else {
                    KeyAction::Focus(at + 1)
                }
            }
            Key::Enter | Key::Space if !composing && at < 0 => {
                let id = self.default_id;
                match self.answer(id) {
                    Some(i) => KeyAction::Sent(i),
                    None => KeyAction::Held,
                }
            }
            _ => KeyAction::Pass,
        }
    }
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

// ---------------------------------------------------------------- test driver (harness only)
// Same driver as root.pruv `dialog_session_test` (impl functions are not Pruv host entries, R-6x-4).
pub fn dialog_session_test(
    count: i64, default_id: i64, cancel_id: i64, code: &[i64], shift: &[i64], comp: &[i64], at: &[i64], out: &mut [i64],
) -> i64 {
    let opened = Dialog::start(count, default_id, cancel_id);
    let Some(d0) = opened else { return -2 };
    let mut d = d0;
    let first = match d.initial_focus() {
        Some(i) => i,
        None => -1,
    };
    let mut j = 0;
    while j < code.len() {
        let c = code[j];
        let a = at[j];
        if c < 0 || c > 5 || a < -1 || a >= count || count > 1_000_000 {
            return -3;
        }
        let act = if c == 5 {
            match d.answer(a) {
                Some(i) => KeyAction::Sent(i),
                None => KeyAction::Held,
            }
        } else {
            let k = if c == 0 { Key::Escape } else if c == 1 { Key::Tab } else if c == 2 { Key::Enter } else if c == 3 { Key::Space } else { Key::Other };
            d.key(k, shift[j] != 0, comp[j] != 0, a)
        };
        let (tag, val) = match act {
            KeyAction::Sent(i) => (0, i),
            KeyAction::Focus(i) => (1, i),
            KeyAction::Held => (2, 0),
            KeyAction::Pass => (3, 0),
        };
        out[2 * j] = tag;
        out[2 * j + 1] = val;
        j += 1;
    }
    first
}
