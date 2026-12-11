#![allow(dead_code)]

#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;
#[path = "@HAND@"]
mod hand;

fn decode(word: &str) -> String {
    assert!(word.starts_with('x'));
    let bytes = (1..word.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&word[index..index + 2], 16).unwrap())
        .collect();
    String::from_utf8(bytes).unwrap()
}

fn encode(text: &str) -> String {
    use std::fmt::Write;
    let mut hex = String::from("x");
    for byte in text.bytes() {
        write!(hex, "{byte:02x}").unwrap();
    }
    hex
}

fn optional(text: Option<&str>) -> String {
    text.map_or_else(|| "-".into(), encode)
}

struct Input<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Input<'a> {
    fn word(&mut self) -> &'a str {
        self.0.next().expect("fixture token")
    }
    fn text(&mut self) -> String {
        decode(self.word())
    }
    fn optional(&mut self) -> Option<String> {
        let word = self.word();
        (word != "-").then(|| decode(word))
    }
    fn number<T: std::str::FromStr>(&mut self) -> T {
        self.word().parse().ok().expect("fixture number")
    }
    fn list<T>(&mut self, mut read: impl FnMut(&mut Self) -> T) -> Vec<T> {
        let count = self.number();
        (0..count).map(|_| read(self)).collect()
    }
}

fn error(key: &str, fallback: &str) -> String {
    format!("error {} {} - -", encode(key), encode(fallback))
}

macro_rules! lane {
    ($name:ident, $api:ident, $full:tt) => {
        mod $name {
            use super::*;
            use crate::$api::*;

            fn read_file(input: &mut Input) -> Attachment {
                Attachment {
                    id: input.text(),
                    upload_id: input.optional(),
                    scene: Scene { ms: input.number() },
                }
            }

            fn read_session(input: &mut Input) -> Session {
                Session {
                    pending: input.list(read_file),
                    queue: input.list(|row| Batch { attachments: row.list(read_file) }),
                    turns: input.list(|row| Batch { attachments: row.list(read_file) }),
                }
            }

            fn raw(input: &mut Input) -> RawId {
                match input.optional() {
                    Some(value) => RawId::Text(value),
                    None => RawId::Other,
                }
            }

            fn file(a: &Attachment) -> String {
                format!("{} {} {}", encode(&a.id), optional(a.upload_id.as_deref()), a.scene.ms)
            }

            fn pack<T>(items: &[T], encode: impl Fn(&T) -> String) -> String {
                let mut out = items.len().to_string();
                for item in items {
                    out.push(' ');
                    out.push_str(&encode(item));
                }
                out
            }

            fn session(s: &Session) -> String {
                let batches = |rows: &[Batch]| pack(rows, |row| pack(&row.attachments, file));
                format!("{} {} {}", pack(&s.pending, file), batches(&s.queue), batches(&s.turns))
            }

            pub fn run(line: &str) -> (String, String) {
                let mut input = Input(line.split_whitespace());
                let outcome = match input.word() {
                    "P" => {
                        let current = read_session(&mut input);
                        let ids = input.list(Input::text);
                        let request = input.optional();
                        let shared = input.list(|row| Linked {
                            key: row.text(),
                            attachments: row.list(read_file),
                        });
                        let result = match selected_attachments(&current, &ids, &request, &shared) {
                            Ok(mut files) => {
                                let before = pack(&files, file);
                                if let Some(first) = files.first_mut() {
                                    first.scene.ms = -43;
                                }
                                format!("ok {before} {}", pack(&files, file))
                            }
                            Err(PickError::Missing) => error(
                                "wireRequests.service.stagedAttachMissing",
                                "이 대화의 대기 첨부를 찾을 수 없어. 전송하지 않았어.",
                            ),
                        };
                        let links = pack(&shared, |entry| {
                            format!("{} {}", encode(&entry.key), pack(&entry.attachments, file))
                        });
                        (format!("{result} | {} {links}", session(&current)), "-".to_owned())
                    }
                    "U" => {
                        let current = read_session(&mut input);
                        let upload = input.text();
                        let index = upload_index(&current.pending, &upload)
                            .map_or_else(|| "-".to_owned(), |i| i.to_string());
                        (upload!($full, current, upload), format!("index {index}"))
                    }
                    "F" => {
                        let entries = read_entries!($full, input);
                        let sid = raw(&mut input);
                        let key = raw(&mut input);
                        let normalized = match &key {
                            RawId::Text(value) if identifier(&key) => encode(normalize_upload(value).as_str()),
                            _ => "-".to_owned(),
                        };
                        let check = format!("uuid {} {} {normalized}", u8::from(identifier(&sid)), u8::from(identifier(&key)));
                        (find!($full, entries, sid, key), check)
                    }
                    _ => panic!("unknown fixture operation"),
                };
                assert!(input.0.next().is_none(), "trailing fixture tokens");
                outcome
            }
        }
    };
}

macro_rules! read_entries {
    (true, $input:ident) => {
        $input.list(|entry| SessionEntry { id: entry.text(), session: read_session(entry) })
    };
    (false, $input:ident) => {
        $input.list(|entry| (entry.text(), read_session(entry)))
    };
}

macro_rules! upload {
    (true, $current:ident, $key:ident) => {{
        let found = match uploaded_attachment(&$current, &$key) {
            Some(item) => format!("file {}", file(item)),
            None => "none".into(),
        };
        format!("{found} | {}", session(&$current))
    }};
    (false, $current:ident, $key:ident) => {
        "-".to_owned()
    };
}

macro_rules! find {
    (true, $entries:ident, $sid:ident, $key:ident) => {{
        let found = match find_upload(&$entries, &$sid, &$key) {
            Lookup::Invalid => error("wireRequests.service.uploadIdInvalid", "올린 파일 번호가 올바르지 않아."),
            Lookup::MissingSession => "null".to_owned(),
            Lookup::Present { attachment_id } => format!("found {}", optional(attachment_id.as_deref())),
        };
        let state = pack(&$entries, |entry| format!("{} {}", encode(&entry.id), session(&entry.session)));
        format!("{found} | {state}")
    }};
    (false, $entries:ident, $sid:ident, $key:ident) => {
        "-".to_owned()
    };
}

lane!(reference, hand, true);
#[cfg(not(hand_only))]
lane!(compiled, sol, false);

fn main() {
    let data = std::fs::read_to_string(std::env::args_os().nth(1).unwrap()).unwrap();
    for line in data.lines() {
        #[cfg(hand_only)]
        let (answer, auxiliary) = reference::run(line);
        #[cfg(not(hand_only))]
        let (answer, auxiliary) = compiled::run(line);
        println!("{answer}\t{auxiliary}");
    }
}
