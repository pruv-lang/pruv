#[path = "hand/delrowkeep.rs"]
mod hand;
#[cfg(port)]
mod solution {
    include!(env!("DELROWKEEP_BINDINGS"));
}
#[cfg(port)]
use hand::Fields;
use hand::{Keep, Previous, Row, Settled, Stored, Texts, Value};
use std::io::{self, BufRead};

fn unpack(token: &str) -> String {
    assert!(token.starts_with('x'));
    String::from_utf8((1..token.len()).step_by(2)
        .map(|i| u8::from_str_radix(&token[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn value<'a>(tokens: &mut impl Iterator<Item = &'a str>) -> Value<'a> {
    let kind = tokens.next().unwrap();
    match kind {
        "o" => Value::Record((0..number(tokens)).map(|_| {
            let key = tokens.next().unwrap();
            (key, value(tokens))
        }).collect()),
        "a" => Value::List((0..number(tokens)).map(|_| value(tokens)).collect()),
        "s" => Value::Scalar(tokens.next().unwrap()),
        _ => panic!("invalid value kind"),
    }
}

fn number<'a>(tokens: &mut impl Iterator<Item = &'a str>) -> usize {
    tokens.next().unwrap().parse().unwrap()
}

fn render(value: &Value<'_>) -> String {
    match value {
        Value::Scalar(text) => text.to_string(),
        Value::List(items) => format!("[{}]", items.iter().map(render).collect::<Vec<_>>().join(",")),
        Value::Record(fields) => format!("{{{}}}", fields.iter()
            .map(|(key, value)| format!("{}:{}", quote(key), render(value)))
            .collect::<Vec<_>>().join(",")),
    }
}

fn state(port: bool, status: &str) -> Option<Settled> {
    #[cfg(port)]
    if port {
        return solution::settled_state(status).map(|state| match state {
            solution::Settled::Completed => Settled::Completed,
            solution::Settled::Failed => Settled::Failed,
        });
    }
    let _ = port;
    hand::settled_state(status)
}

fn state_name(state: Settled) -> &'static str {
    match state { Settled::Completed => "completed", Settled::Failed => "failed" }
}

fn info<'a>(port: bool, session: &'a str, id: &'a str, status: &str, text: &Texts<'a>) -> Option<hand::Info<'a>> {
    #[cfg(port)]
    if port {
        let state = state(port, status)?;
        let nonempty = |v: Option<&'a str>| v.filter(|s| solution::usable_text(s));
        let title = nonempty(text.description).or(nonempty(text.task))
            .and_then(|s| nonempty(Some(&s[..solution::prefix_len(s, 200, true)])));
        let excerpt = nonempty(text.result).or(nonempty(text.partial)).or(nonempty(text.error)).unwrap_or("");
        return Some(hand::Info { session, id, state, title,
            excerpt: &excerpt[..solution::prefix_len(excerpt, 2000, false)],
            turn: nonempty(text.turn), at: nonempty(text.at) });
    }
    let _ = port;
    hand::settled_info(session, id, status, text)
}

fn render_info(info: Option<hand::Info<'_>>) -> String {
    let Some(info) = info else { return "null".to_owned(); };
    let mut fields = vec![
        format!("\"sessionId\":{}", quote(info.session)),
        format!("\"delegationId\":{}", quote(info.id)),
        format!("\"state\":{}", quote(state_name(info.state))),
        format!("\"excerpt\":{}", quote(info.excerpt)),
    ];
    for (name, text) in [("title", info.title), ("requestId", info.turn), ("at", info.at)] {
        if let Some(text) = text { fields.push(format!("{}:{}", quote(name), quote(text))); }
    }
    format!("{{{}}}", fields.join(","))
}

fn prune(port: bool, rows: &[Stored<'_>], keep: &[Keep<'_>]) -> Vec<usize> {
    #[cfg(port)]
    if port { return hand::prune_with(rows, keep, solution::drop_row); }
    let _ = port;
    hand::prune_plan(rows, keep)
}

fn plain(port: bool, input: Option<&Value<'_>>) -> bool {
    #[cfg(port)]
    if port {
        let array = matches!(input, Some(Value::List(_)));
        return solution::plain_record_ok(array || matches!(input, Some(Value::Record(_))), array);
    }
    let _ = port;
    hand::plain_record(input)
}

fn removed<'a>(port: bool, input: &Value<'a>) -> Option<Value<'a>> {
    #[cfg(port)]
    if port {
        return hand::removed_with(input, &|fields, key| match fields {
            Fields::Root => solution::keep_root(key),
            Fields::Prior => solution::keep_prior(key),
            Fields::Apply => solution::keep_apply(key),
            Fields::Write => solution::keep_write(key),
            Fields::Attempt => solution::keep_attempt(key),
            Fields::Operation => solution::keep_operation(key),
            Fields::File => solution::keep_file(key),
        });
    }
    let _ = port;
    hand::removed_record(input)
}

fn case(port: bool, line: &str) -> String {
    let decoded: Vec<_> = line.split_whitespace().map(|token| {
        if token.starts_with('x') { unpack(token) } else { token.to_owned() }
    }).collect();
    let mut t = decoded.iter().map(String::as_str);
    let mut next = || t.next().unwrap();
    match next() {
        "rows" => {
            let present = next() == "1";
            let mut rows = Vec::new();
            while let Some(id) = t.next() {
                rows.push(Row { id, text: t.next().unwrap(), print: t.next().unwrap(), value: t.next().unwrap() });
            }
            let rows = hand::plan_rows(present.then_some(rows.as_slice()));
            format!("[{}]", rows.iter().map(|row| format!("{{\"id\":{},\"text\":{},\"print\":{},\"value\":{}}}",
                quote(row.id), quote(row.text), quote(row.print), row.value)).collect::<Vec<_>>().join(","))
        }
        "info" | "emit" => {
            let emit = decoded[0] == "emit";
            let before = next() == "1";
            let before_status = next();
            let session = next();
            let id = next();
            let status = next();
            let mut option = || {
                let present = next() == "1";
                let text = next();
                present.then_some(text)
            };
            let text = Texts { description: option(), task: option(), result: option(),
                partial: option(), error: option(), turn: option(), at: option() };
            if emit {
                let previous = before.then(|| Previous { terminal: hand::settled_state(before_status).is_some() });
                #[cfg(port)]
                let allowed = if port {
                    let before = before.then(|| solution::Previous {
                        terminal: solution::settled_state(before_status).is_some(),
                    });
                    solution::settled_of(solution::settled_state(status), before).is_some()
                } else {
                    hand::should_emit(hand::settled_state(status), previous).is_some()
                };
                #[cfg(not(port))]
                let allowed = hand::should_emit(hand::settled_state(status), previous).is_some();
                if !allowed { return "null".to_owned(); }
            }
            render_info(info(port, session, id, status, &text))
        }
        "plain" => {
            let present = next() == "1";
            let input = present.then(|| value(&mut t));
            plain(port, input.as_ref()).to_string()
        }
        "removed" => removed(port, &value(&mut t)).as_ref().map(render).unwrap_or_else(|| "null".into()),
        "prune" => {
            let rows: Vec<_> = (0..number(&mut t)).map(|_| Stored {
                session: t.next().unwrap(), id: t.next().unwrap(), head_exists: t.next() == Some("1")
            }).collect();
            let groups: Vec<_> = (0..number(&mut t)).map(|_| {
                let session = t.next().unwrap();
                let ids: Vec<_> = (0..number(&mut t)).map(|_| t.next().unwrap()).collect();
                (session, ids)
            }).collect();
            let keep: Vec<_> = groups.iter().map(|(session, ids)| Keep { session, ids }).collect();
            format!("[{}]", prune(port, &rows, &keep).iter().map(|&index| {
                let row = &rows[index];
                format!("[{},{}]", quote(row.session), quote(row.id))
            }).collect::<Vec<_>>().join(","))
        }
        op => panic!("unknown case {op}"),
    }
}

fn perf(port: bool, cell: &str) {
    use std::hint::black_box;
    let start;
    match cell {
        "prune-L" => {
            let rows: Vec<_> = (0..100_000).map(|i| Stored { session: "session",
                id: if i % 2 == 0 { "keep" } else { "drop" }, head_exists: true }).collect();
            let keep = [Keep { session: "session", ids: &["keep"] }];
            start = std::time::Instant::now();
            for _ in 0..40 { black_box(prune(port, black_box(&rows), black_box(&keep))); }
        }
        "settled-L" => {
            let result = "문😀".repeat(149_797);
            let text = Texts { result: Some(&result), ..Texts::default() };
            start = std::time::Instant::now();
            for _ in 0..10_000 { black_box(info(port, "session", "id", "completed", black_box(&text))); }
        }
        "plain-M" => {
            let record = Value::Record(vec![("state", Value::Scalar("null")); 1000]);
            start = std::time::Instant::now();
            for _ in 0..1_000_000 { black_box(plain(port, black_box(Some(&record)))); }
        }
        "state-tiny" => {
            start = std::time::Instant::now();
            for _ in 0..1_000_000 { black_box(state(port, black_box("completed"))); }
        }
        _ => panic!("unknown cell"),
    }
    println!("{}", start.elapsed().as_nanos());
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let port = args.get(1).is_some_and(|s| s == "port");
    if let Some(cell) = args.get(2) { return perf(port, cell); }
    for line in io::stdin().lock().lines() {
        println!("{}", case(port, &line.unwrap()));
    }
}
