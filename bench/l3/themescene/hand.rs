// JSON scanner and quoting adapted from ../lairlink. Only ASCII fields survive validation.
use std::{collections::HashSet, fmt::Write};
fn part(s: &str, lo: usize, hi: usize) -> &str {
    s.get(lo..hi).unwrap_or("")
}
fn alpha(b: u8) -> bool {
    return (b >= 65 && b <= 90) || (b >= 97 && b <= 122);
}
fn digit(b: u8) -> bool {
    return b >= 48 && b <= 57;
}
fn hex_digit(c: u8) -> i64 {
    if digit(c) {
        return c as i64 - 48;
    }
    if c >= 65 && c <= 70 {
        return c as i64 - 55;
    }
    if c >= 97 && c <= 102 {
        return c as i64 - 87;
    }
    return -1;
}
fn hex4(s: &str, start: usize) -> i64 {
    if start > s.len() || start + 4 > s.len() {
        return -1;
    }
    let mut n: i64 = 0;
    for i in start..start + 4 {
        let d: i64 = hex_digit(s.as_bytes()[i]);
        if d < 0 {
            return -1;
        }
        n = n * 16 + d;
    }
    return n;
}
struct Quoted {
    text: String,
    end: usize,
}
fn quoted(s: &str, start: usize) -> Option<Quoted> {
    let mut out: String = String::new();
    let mut run: usize = start + 1;
    let mut i: usize = run;
    while i < s.len() {
        let b: u8 = s.as_bytes()[i];
        if b < 32 {
            return None;
        }
        if b != 34 && b != 92 {
            i += 1;
            continue;
        }
        out.push_str(part(s, run, i));
        i += 1;
        if b == 34 {
            return Some(Quoted { text: out, end: i });
        }
        if i >= s.len() {
            return None;
        }
        let e: u8 = s.as_bytes()[i];
        i += 1;
        if e == 34 || e == 47 || e == 92 {
            out.push(e as char);
        } else if e == 98 {
            out.push('\u{8}');
        } else if e == 102 {
            out.push('\u{c}');
        } else if e == 110 {
            out.push('\n');
        } else if e == 114 {
            out.push('\r');
        } else if e == 116 {
            out.push('\t');
        } else if e == 117 {
            let mut c: i64 = hex4(s, i);
            if c < 0 {
                return None;
            }
            i += 4;
            if c >= 55296
                && c < 56320
                && i + 6 <= s.len()
                && s.as_bytes()[i] == 92
                && s.as_bytes()[i + 1] == 117
            {
                let low: i64 = hex4(s, i + 2);
                if low >= 56320 && low < 57344 {
                    c = 65536 + (c - 55296) * 1024 + (low - 56320);
                    i += 6;
                }
            }
            if c >= 55296 && c < 57344 {
                c = 65533;
            }
            out.push(char::from_u32(c as u32).unwrap());
        } else {
            return None;
        }
        run = i;
    }
    return None;
}
fn atom_end(s: &str, start: usize) -> usize {
    let rest: &str = part(s, start, s.len());
    if rest.starts_with("true") || rest.starts_with("null") {
        return start + 4;
    }
    if rest.starts_with("false") {
        return start + 5;
    }
    let mut i: usize = start;
    if s.as_bytes()[i] == 45 {
        i += 1;
    }
    if i >= s.len() || !digit(s.as_bytes()[i]) {
        return start;
    }
    if s.as_bytes()[i] == 48 {
        i += 1;
    } else {
        while i < s.len() && digit(s.as_bytes()[i]) {
            i += 1;
        }
    }
    if i < s.len() && s.as_bytes()[i] == 46 {
        i += 1;
        if i >= s.len() || !digit(s.as_bytes()[i]) {
            return start;
        }
        while i < s.len() && digit(s.as_bytes()[i]) {
            i += 1;
        }
    }
    if i < s.len() && (s.as_bytes()[i] == 69 || s.as_bytes()[i] == 101) {
        i += 1;
        if i < s.len() && (s.as_bytes()[i] == 43 || s.as_bytes()[i] == 45) {
            i += 1;
        }
        if i >= s.len() || !digit(s.as_bytes()[i]) {
            return start;
        }
        while i < s.len() && digit(s.as_bytes()[i]) {
            i += 1;
        }
    }
    return i;
}
// Preorder tokens. No recursion on user-controlled nesting.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Object,
    Array,
    Key,
    Text,
    Atom,
}
struct Token {
    kind: Kind,
    depth: usize,
    text: String,
}
#[derive(Clone, Copy, PartialEq)]
enum Expect {
    Value,
    FirstItem,
    FirstKey,
    Key,
    Colon,
    After,
}
fn parse_json(s: &str) -> Option<Vec<Token>> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut objects: Vec<bool> = Vec::new();
    let mut state: Expect = Expect::Value;
    let mut i: usize = 0;
    while i < s.len() {
        let b: u8 = s.as_bytes()[i];
        if b == 32 || b == 9 || b == 10 || b == 13 {
            i += 1;
            continue;
        }
        let depth: usize = objects.len();
        if b == 125 || b == 93 {
            if depth == 0 || objects[depth - 1] != (b == 125) {
                return None;
            }
            if state != Expect::After && state != Expect::FirstKey && state != Expect::FirstItem {
                return None;
            }
            let popped: Option<bool> = objects.pop();
            state = Expect::After;
            i += 1;
            continue;
        }
        if state == Expect::After {
            if depth == 0 || b != 44 {
                return None;
            }
            if objects[depth - 1] {
                state = Expect::Key;
            } else {
                state = Expect::Value;
            }
            i += 1;
            continue;
        }
        if state == Expect::Colon {
            if b != 58 {
                return None;
            }
            state = Expect::Value;
            i += 1;
            continue;
        }
        let key: bool = state == Expect::FirstKey || state == Expect::Key;
        if b == 34 {
            if let Some(mut q) = quoted(s, i) {
                i = q.end;
                let kind: Kind = if key { Kind::Key } else { Kind::Text };
                tokens.push(Token {
                    kind: kind,
                    depth: depth,
                    text: std::mem::take(&mut q.text),
                });
                if key {
                    state = Expect::Colon;
                } else {
                    state = Expect::After;
                }
            } else {
                return None;
            }
        } else if key {
            return None;
        } else if b == 123 || b == 91 {
            let object: bool = b == 123;
            let tag: Kind = if object { Kind::Object } else { Kind::Array };
            tokens.push(Token {
                kind: tag,
                depth: depth,
                text: String::new(),
            });
            objects.push(object);
            if object {
                state = Expect::FirstKey;
            } else {
                state = Expect::FirstItem;
            }
            i += 1;
        } else {
            let end: usize = atom_end(s, i);
            if end <= i {
                return None;
            }
            tokens.push(Token {
                kind: Kind::Atom,
                depth: depth,
                text: part(s, i, end).to_owned(),
            });
            i = end;
            state = Expect::After;
        }
    }
    if !objects.is_empty() || state != Expect::After {
        return None;
    }
    return Some(tokens);
}

fn quote(out: &mut String, s: &str) {
    let hex: &str = "0123456789abcdef";
    out.push('"');
    for ch in s.chars() {
        let c: i64 = ch as i64;
        if c == 34 || c == 92 {
            out.push('\\');
            out.push(ch);
        } else if c == 8 {
            out.push_str("\\b");
        } else if c == 9 {
            out.push_str("\\t");
        } else if c == 10 {
            out.push_str("\\n");
        } else if c == 12 {
            out.push_str("\\f");
        } else if c == 13 {
            out.push_str("\\r");
        } else if c < 32 {
            out.push_str("\\u00");
            out.push(hex.as_bytes()[c as usize / 16] as char);
            out.push(hex.as_bytes()[c as usize % 16] as char);
        } else {
            out.push(ch);
        }
    }
    out.push('"');
}

pub enum ThemeSceneLayer {
    Back,
    Front,
}
pub struct ThemeSceneFile {
    pub path: String,
    pub file: String,
    pub bytes: usize,
}
pub struct ThemeScene {
    pub entry: String,
    pub layer: ThemeSceneLayer,
    pub files: Vec<ThemeSceneFile>,
}
pub struct SceneBundleFile {
    pub path: String,
    pub bytes: Vec<u8>,
}
struct ScenePathClaims {
    seen: HashSet<String>,
}

fn scene_path_claims() -> ScenePathClaims {
    ScenePathClaims {
        seen: HashSet::new(),
    }
}
impl ScenePathClaims {
    fn claim(&mut self, path: &str) -> bool {
        self.seen.insert(path.to_lowercase())
    }
}
pub fn claim_paths(paths: &[String]) -> Vec<bool> {
    let mut claims = scene_path_claims();
    let mut result = Vec::with_capacity(paths.len());
    for path in paths {
        result.push(claims.claim(path));
    }
    result
}
pub fn scene_extension(path: &str) -> String {
    let start = path.rfind('.').map_or(0, |i| i + 1);
    part(path, start, path.len()).to_lowercase()
}
pub fn is_scene_entry(path: &str) -> bool {
    let b = path.as_bytes();
    let mut n = b.len();
    if n > 0 && (b[n - 1] == 76 || b[n - 1] == 108) {
        n -= 1;
    }
    n >= 4
        && b[n - 4] == 46
        && (b[n - 3] == 72 || b[n - 3] == 104)
        && (b[n - 2] == 84 || b[n - 2] == 116)
        && (b[n - 1] == 77 || b[n - 1] == 109)
}
fn allowed(ext: &str) -> bool {
    matches!(
        ext,
        "html"
            | "htm"
            | "js"
            | "mjs"
            | "css"
            | "json"
            | "txt"
            | "glsl"
            | "frag"
            | "vert"
            | "svg"
            | "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "avif"
            | "mp4"
            | "webm"
            | "mp3"
            | "ogg"
            | "wav"
            | "woff2"
            | "ttf"
            | "otf"
            | "wasm"
    )
}
pub fn is_scene_path(path: &str) -> bool {
    if path.is_empty() || path.len() > 120 {
        return false;
    }
    let mut depth = 1usize;
    let mut first = true;
    for b in path.bytes() {
        if b == 47 {
            if first || depth == 4 {
                return false;
            }
            depth += 1;
            first = true;
        } else {
            if !(alpha(b) || digit(b) || b == 95 || b == 45 || (!first && b == 46)) {
                return false;
            }
            first = false;
        }
    }
    !first && allowed(&scene_extension(path))
}
fn stored_name(file: &str, ext: &str) -> bool {
    if !(18..=22).contains(&file.len())
        || file.as_bytes()[16] != 46
        || part(file, 17, file.len()) != ext
    {
        return false;
    }
    for b in file.bytes().take(16) {
        if !digit(b) && !(97..=102).contains(&b) {
            return false;
        }
    }
    true
}

// Preorder ranges are half open. For duplicate keys JSON.parse retains the last value.
fn member(tokens: &[Token], object: usize, end: usize, key: &str) -> usize {
    let mut found = end;
    let depth = tokens[object].depth + 1;
    for i in object + 1..end {
        let t = &tokens[i];
        if t.depth == depth && t.kind == Kind::Key && t.text == key {
            found = i + 1;
        }
    }
    found
}
fn after(tokens: &[Token], pos: usize) -> usize {
    let mut i = pos + 1;
    while i < tokens.len() && tokens[i].depth > tokens[pos].depth {
        i += 1;
    }
    i
}
fn text_index(tokens: &[Token], object: usize, end: usize, key: &str) -> Option<usize> {
    let i = member(tokens, object, end, key);
    if i < end && tokens[i].kind == Kind::Text {
        Some(i)
    } else {
        None
    }
}
fn byte_count(tokens: &[Token], object: usize, end: usize) -> Option<usize> {
    let i = member(tokens, object, end, "bytes");
    if i >= end || tokens[i].kind != Kind::Atom {
        return None;
    }
    let x = tokens[i].text.parse::<f64>().ok()?;
    if x >= 0.0 && x <= 33554432.0 && x.fract() == 0.0 {
        Some(x as usize)
    } else {
        None
    }
}
fn read_record(tokens: &[Token]) -> Option<ThemeScene> {
    let n = tokens.len();
    if n == 0 || tokens[0].kind != Kind::Object {
        return None;
    }
    let k = member(tokens, 0, n, "files");
    if k >= n || tokens[k].kind != Kind::Array {
        return None;
    }
    let layer = match tokens[text_index(tokens, 0, n, "layer")?].text.as_str() {
        "back" => ThemeSceneLayer::Back,
        "front" => ThemeSceneLayer::Front,
        _ => return None,
    };
    let entry = &tokens[text_index(tokens, 0, n, "entry")?].text;
    if !is_scene_entry(entry) {
        return None;
    }
    let mut claims = scene_path_claims();
    let mut files = Vec::new();
    let mut total = 0usize;
    let mut found = false;
    let mut i = k + 1;
    while i < n && tokens[i].depth > 1 {
        if files.len() >= 32 || tokens[i].kind != Kind::Object {
            return None;
        }
        let end = after(tokens, i);
        let path = &tokens[text_index(tokens, i, end, "path")?].text;
        let file = &tokens[text_index(tokens, i, end, "file")?].text;
        if !is_scene_path(path) || !claims.claim(path) || !stored_name(file, &scene_extension(path))
        {
            return None;
        }
        let bytes = byte_count(tokens, i, end)?;
        total += bytes;
        if total > 33554432 {
            return None;
        }
        found |= path == entry;
        files.push(ThemeSceneFile {
            path: path.clone(),
            file: file.clone(),
            bytes,
        });
        i = end;
    }
    if !found {
        return None;
    }
    Some(ThemeScene {
        entry: entry.clone(),
        layer,
        files,
    })
}
pub fn read_theme_scene(raw: &str) -> Option<ThemeScene> {
    read_record(&parse_json(raw)?)
}

pub fn encode_scene_bundle(files: &[SceneBundleFile]) -> Vec<u8> {
    let mut head = String::new();
    head.push('[');
    let mut size = 4usize;
    for file in files {
        if head.len() > 1 {
            head.push(',');
        }
        head.push_str("{\"path\":");
        quote(&mut head, &file.path);
        head.push_str(",\"bytes\":");
        write!(head, "{}", file.bytes.len()).unwrap();
        head.push('}');
        size += file.bytes.len();
    }
    head.push(']');
    let mut out = Vec::with_capacity(size + head.len());
    out.extend_from_slice(&(head.len() as u32).to_be_bytes());
    out.extend_from_slice(head.as_bytes());
    for file in files {
        out.extend_from_slice(&file.bytes);
    }
    out
}
fn unpack(tokens: &[Token], data: &[u8], start: usize) -> Option<Vec<SceneBundleFile>> {
    if tokens.is_empty() || tokens[0].kind != Kind::Array {
        return None;
    }
    let mut files = Vec::new();
    let mut claims = scene_path_claims();
    let mut i = 1;
    let mut at = start;
    while i < tokens.len() {
        if files.len() >= 32 || tokens[i].kind != Kind::Object {
            return None;
        }
        let end = after(tokens, i);
        let path = &tokens[text_index(tokens, i, end, "path")?].text;
        if !is_scene_path(path)
            || !claims.claim(path)
            || (files.is_empty() && !is_scene_entry(path))
        {
            return None;
        }
        let size = byte_count(tokens, i, end)?;
        if at + size > data.len() {
            return None;
        }
        files.push(SceneBundleFile {
            path: path.clone(),
            bytes: data[at..at + size].to_vec(),
        });
        at += size;
        i = end;
    }
    if at != data.len() || files.is_empty() {
        return None;
    }
    Some(files)
}
pub fn decode_scene_bundle(data: &[u8]) -> Option<Vec<SceneBundleFile>> {
    if data.len() < 4 {
        return None;
    }
    let length = u32::from_be_bytes(data[..4].try_into().unwrap()) as usize;
    let start = 4 + length;
    if length > 16384 || start > data.len() || data.len() - start > 33554432 {
        return None;
    }
    let raw = std::str::from_utf8(&data[4..start]).ok()?;
    let head = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    unpack(&parse_json(head)?, data, start)
}
