// Independent Rust control for one range join or one json_each position batch.
use rusqlite::{Connection, OpenFlags};
use std::fmt::Write;

fn escaped(out: &mut String, text: &str) {
    let mut start = 0;
    for (i, &byte) in text.as_bytes().iter().enumerate() {
        if byte >= 32 && byte != 34 && byte != 92 {
            continue;
        }
        out.push_str(&text[start..i]);
        match byte {
            34 => out.push_str("\\\""),
            92 => out.push_str("\\\\"),
            8 => out.push_str("\\b"),
            9 => out.push_str("\\t"),
            10 => out.push_str("\\n"),
            12 => out.push_str("\\f"),
            13 => out.push_str("\\r"),
            x => {
                out.push_str("\\u00");
                let digits = b"0123456789abcdef";
                out.push(digits[(x / 16) as usize] as char);
                out.push(digits[(x % 16) as usize] as char);
            }
        }
        start = i + 1;
    }
    out.push_str(&text[start..]);
}

fn request(
    db: &Connection,
    sid: &str,
    positions: &str,
    needle: &str,
    search: bool,
    count: i64,
) -> Option<Vec<u8>> {
    let sql = if search {
        "SELECT position,id,record FROM turn_details WHERE session_id=? AND position IN (SELECT value FROM json_each(?)) ORDER BY position"
    } else {
        "SELECT t.position,t.id,t.record,d.record FROM turns t JOIN turn_details d ON d.session_id=t.session_id AND d.position=t.position AND d.id=t.id WHERE t.session_id=? AND t.position BETWEEN ? AND ? ORDER BY t.position"
    };
    let mut q = db.prepare_cached(sql).ok()?;
    if !q.readonly() { return None; }
    q.raw_bind_parameter(1, sid).ok()?;
    if search {
        q.raw_bind_parameter(2, positions).ok()?;
    } else {
        q.raw_bind_parameter(2, 0i64).ok()?;
        q.raw_bind_parameter(3, count - 1).ok()?;
    }
    let mut rows = q.raw_query();
    let mut out = String::from(if search {
        "{\"items\":["
    } else {
        "{\"session\":{\"turns\":["
    });
    let mut hits = 0i64;
    for i in 0..count {
        let row = rows.next().ok()??;
        if row.get::<_, i64>(0).ok()? != i {
            return None;
        }
        let id = row.get_ref(1).ok()?.as_str().ok()?;
        let body = row.get_ref(2).ok()?.as_str().ok()?;
        if id.is_empty() || body.is_empty() || id.len() > 1000000 || body.len() > 1000000 {
            return None;
        }
        if search {
            if body.contains(needle) {
                if hits < 60 {
                    if hits > 0 {
                        out.push(',');
                    }
                    out.push_str("{\"turnId\":\"");
                    escaped(&mut out, id);
                    out.push_str("\",\"where\":[\"delivery\"]}");
                }
                hits += 1;
            }
        } else {
            let extra = row.get_ref(3).ok()?.as_str().ok()?;
            if extra.is_empty() || extra.len() > 1000000 {
                return None;
            }
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"id\":\"");
            escaped(&mut out, id);
            out.push_str("\",\"body\":");
            out.push_str(body);
            out.push_str(",\"detail\":");
            out.push_str(extra);
            out.push('}');
        }
    }
    if rows.next().ok()?.is_some() {
        return None;
    }
    if search {
        write!(out, "],\"total\":{hits},\"offset\":0").ok()?;
        if hits > 60 {
            out.push_str(",\"nextOffset\":60");
        }
        out.push('}');
    } else {
        out.push_str("]}}");
    }
    Some(out.into_bytes())
}

pub fn run(path: &str, positions: &str, search: bool, count: i64) -> Vec<u8> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let out = request(&db, "sid", positions, "777", search, count).unwrap();
    db.close().unwrap();
    out
}
