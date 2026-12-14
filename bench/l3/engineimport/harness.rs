// Serialization and filesystem fixture adapter only.
#[cfg(hand)]
include!("hand.rs");
#[cfg(generated)]
include!("work/gen.rs");
#[cfg(native)]
include!("work/llvm.rs");
use std::{fmt::Write as _, fs, path::Path};
// Lair IMPORT_LIMITS and LAST_PLAN_LIMITS at the pin.
const LAIR: Limits = Limits {
    window: 8388608,
    line: 1048576,
    turns: 200,
    reply: 32768,
    total: 2097152,
    head: 65536,
    items: 30,
    text: 200,
};
fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c)
            }
            '\0'..='\x1f' => write!(out, "\\u{:04x}", c as u32).unwrap(),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
fn opt(out: &mut String, key: &str, v: &str) {
    if !v.is_empty() {
        write!(out, ",\"{key}\":{}", quote(v)).unwrap()
    }
}
fn case(dir: &Path) -> String {
    let engine = dir
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .split('-')
        .next()
        .unwrap();
    use std::io::{Read, Seek, SeekFrom};
    let mut file = fs::File::open(dir.join("input")).unwrap();
    let size = i64::try_from(file.metadata().unwrap().len()).unwrap();
    let span = ranges(engine, size, LAIR);
    let mut input = vec![0; (span.prefix + span.suffix) as usize];
    let (head, tail) = input.split_at_mut(span.prefix as usize);
    file.read_exact(head).unwrap();
    if !tail.is_empty() {
        file.seek(SeekFrom::End(-span.suffix)).unwrap();
        file.read_exact(tail).unwrap();
    }
    let meta = fs::read(dir.join("meta")).unwrap();
    if engine == "bound" {
        return format!(
            "[{}]",
            bindings(&input, "temp-")
                .iter()
                .map(|b| format!("[{},{}]", quote(&b.key), quote(&b.session)))
                .collect::<Vec<_>>()
                .join(",")
        );
    }
    if engine == "policy" {
        let p = policies(&input, "/home");
        return format!(
            r#"{{"claude":{},"qwen":{},"global":{},"runtime":{},"data":{},"folder":{},"files":[{}],"skipped":{},"error":{},"removed":{}}}"#,
            quote(&p.claude),
            quote(&p.qwen),
            quote(&p.global),
            quote(&p.runtime),
            quote(&p.data),
            quote(&p.folder),
            p.files
                .iter()
                .map(|s| quote(s))
                .collect::<Vec<_>>()
                .join(","),
            p.skipped,
            quote(&p.error),
            p.removed
        );
    }
    let path = match engine {
        "claude" => "/home/projects/-work/abc.jsonl",
        "qwen" => "/home/projects/-work/chats/abc.jsonl",
        "grok" => "/home/sessions/%2Fwork/abc",
        _ => "",
    };
    let active = fs::read(dir.join("active")).unwrap();
    let (list, read, list_error) = if engine == "directory" {
        (
            directory(&input, "/work", 1700000000000, LAIR),
            None,
            String::new(),
        )
    } else {
        let res = inspect(
            engine,
            &input,
            &meta,
            &active,
            73,
            "/work",
            "abc",
            path,
            1699999999000,
            1700000000000,
            size,
            LAIR,
        );
        (res.list, Some(res.read), res.list_error)
    };
    let mut s = String::from("{\"list\":[");
    for (i, x) in list.iter().enumerate() {
        if i != 0 {
            s.push(',')
        }
        write!(
            s,
            "{{\"thread\":{},\"title\":{}",
            quote(&x.thread),
            quote(&x.title)
        )
        .unwrap();
        opt(&mut s, "updatedAt", &x.updated);
        opt(&mut s, "path", &x.path);
        opt(&mut s, "entrypoint", &x.entry);
        opt(&mut s, "origin", &x.origin);
        if x.size >= 0 {
            write!(s, ",\"size\":{}", x.size).unwrap()
        }
        if x.messages >= 0 {
            write!(s, ",\"messages\":{}", x.messages).unwrap()
        }
        if x.open {
            s.push_str(",\"maybeOpen\":true")
        }
        s.push('}');
    }
    let Some(r) = read else {
        s.push_str("]}");
        return s;
    };
    s.push(']');
    opt(&mut s, "listError", &list_error);
    s.push_str(",\"read\":{");

    if !r.error.is_empty() {
        write!(s, "\"error\":{}", quote(&r.error)).unwrap()
    } else {
        write!(s, "\"omittedBefore\":{},\"turns\":[", r.omitted).unwrap();
        for (i, t) in r.turns.iter().enumerate() {
            if i != 0 {
                s.push(',')
            }
            write!(
                s,
                "{{\"prompt\":{},\"reply\":{},\"tools\":{}",
                quote(std::str::from_utf8(&t.prompt).unwrap()),
                quote(std::str::from_utf8(&t.reply).unwrap()),
                t.tools
            )
            .unwrap();
            if let Some(v) = &t.created {
                opt(&mut s, "createdAt", v)
            }
            if let Some(v) = &t.completed {
                opt(&mut s, "completedAt", v)
            }
            if t.clipped {
                s.push_str(",\"clipped\":true")
            }
            s.push('}');
        }
        s.push(']');
        opt(&mut s, "title", &r.title);
        opt(&mut s, "model", &r.model);
        if !r.plan.items.is_empty() {
            s.push_str(",\"lastPlan\":{\"items\":[");
            for (i, item) in r.plan.items.iter().enumerate() {
                if i != 0 {
                    s.push(',')
                }
                write!(s, "{{\"text\":{}", quote(&item.text)).unwrap();
                opt(&mut s, "status", &item.status);
                s.push('}');
            }
            s.push(']');
            opt(&mut s, "at", &r.plan.at);
            if r.plan.more > 0 {
                write!(s, ",\"more\":{}", r.plan.more).unwrap()
            }
            s.push('}');
        }
    }
    s.push_str("}}");
    s
}
fn main() {
    for arg in std::env::args().skip(1) {
        let dir = Path::new(&arg);
        let result = case(dir);
        let tag = if cfg!(hand) {
            "hand"
        } else if cfg!(generated) {
            "rust"
        } else {
            "llvm"
        };
        fs::write(dir.join(tag), result).unwrap();
    }
}
