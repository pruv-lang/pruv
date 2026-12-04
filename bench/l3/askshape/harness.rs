#![allow(dead_code, unused_imports, unused_macros)]
// LMAP-EA harness: `cases <file>` prints `<hand>|<pruv>` per case line; `perf <rounds> <m> <l>` times both lanes.
// @SOL@ is the compiled root.pruv, @ANS@ the compiled answers/root.pruv (rs/rust only: built with `--cfg noans` on
// rs/llvm, where the A / S lines print `-|-`), @HAND@ the hand Rust. The harness is the host: run.py has already read
// the JSON into kind codes, key masks and texts (`x` + hex of the UTF-8 bytes); the harness calls the entries in the TS
// order and stops at the first non-zero code, the same composition for both lanes (macro `lane!`).
#[path = "@SOL@"] mod sol;
#[cfg(not(noans))] #[path = "@ANS@"] mod ans;
#[path = "@HAND@"] mod hand;
use std::collections::HashMap;
use std::hint::black_box;
use std::time::Instant;

struct Words<'a>(std::str::SplitAsciiWhitespace<'a>);
impl<'a> Words<'a> {
    fn w(&mut self) -> &'a str { self.0.next().expect("short line") }
    fn i(&mut self) -> i64 { self.w().parse().unwrap() }
    fn t(&mut self) -> String {
        let h = &self.w()[1..];
        String::from_utf8((0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect()).unwrap()
    }
    fn kt(&mut self) -> (i64, String) { (self.i(), self.t()) }
    fn kv(&mut self) -> (i64, i64) { (self.i(), self.i()) }
    fn texts(&mut self) -> Vec<String> { let n = self.i(); (0..n).map(|_| self.t()).collect() }
    fn ints(&mut self) -> Vec<i64> { let n = self.i(); (0..n).map(|_| self.i()).collect() }
    fn kts(&mut self) -> Vec<(i64, String)> { let n = self.i(); (0..n).map(|_| self.kt()).collect() }
    fn opts(&mut self) -> Vec<Opt> {
        let n = self.i();
        (0..n).map(|_| Opt { kind: self.i(), keys: self.i(), c: self.kt(), t: self.kt() }).collect()
    }
    fn map(&mut self) -> HashMap<String, String> { let n = self.i(); (0..n).map(|_| (self.t(), self.t())).collect() }
}

#[derive(Clone, Default)]
struct Opt { kind: i64, keys: i64, c: (i64, String), t: (i64, String) }

// One raw schema property as the host read it.
#[derive(Clone, Default)]
struct Field {
    name: String, raw_kind: i64, title: (i64, String), desc: (i64, String), ty: (i64, String), keys: i64,
    def: (i64, String), def_list: Vec<(i64, String)>, minimum: i64, maximum: i64, min_items: (i64, i64),
    max_items: (i64, i64), min_len: (i64, i64), max_len: (i64, i64), format: (i64, String), items_kind: i64,
    items_keys: i64, items_type: (i64, String), anyof_kind: i64, anyof: Vec<Opt>, ienum_kind: i64,
    ienum: Vec<(i64, String)>, oneof_kind: i64, oneof: Vec<Opt>, enum_kind: i64, enumv: Vec<(i64, String)>,
    names_kind: i64, names: Vec<(i64, String)>,
}

fn field(w: &mut Words) -> Field {
    Field {
        name: w.t(), raw_kind: w.i(), title: w.kt(), desc: w.kt(), ty: w.kt(), keys: w.i(), def: w.kt(),
        def_list: w.kts(), minimum: w.i(), maximum: w.i(), min_items: w.kv(), max_items: w.kv(), min_len: w.kv(),
        max_len: w.kv(), format: w.kt(), items_kind: w.i(), items_keys: w.i(), items_type: w.kt(), anyof_kind: w.i(),
        anyof: w.opts(), ienum_kind: w.i(), ienum: w.kts(), oneof_kind: w.i(), oneof: w.opts(), enum_kind: w.i(),
        enumv: w.kts(), names_kind: w.i(), names: w.kts(),
    }
}

// Option lists as per-field params.
struct Opts { kinds: Vec<i64>, keys: Vec<i64>, values: Vec<String>, vkinds: Vec<i64>, tkinds: Vec<i64>, titles: Vec<String> }
fn records(o: &[Opt]) -> Opts {
    Opts { kinds: o.iter().map(|x| x.kind).collect(), keys: o.iter().map(|x| x.keys).collect(),
        values: o.iter().map(|x| x.c.1.clone()).collect(), vkinds: o.iter().map(|x| x.c.0).collect(),
        tkinds: o.iter().map(|x| x.t.0).collect(), titles: o.iter().map(|x| x.t.1.clone()).collect() }
}
fn plain_values(o: &[(i64, String)]) -> Opts {
    Opts { kinds: vec![0; o.len()], keys: vec![0; o.len()], values: o.iter().map(|x| x.1.clone()).collect(),
        vkinds: o.iter().map(|x| x.0).collect(), tkinds: vec![1; o.len()], titles: vec![String::new(); o.len()] }
}
fn split(o: &[(i64, String)]) -> (Vec<i64>, Vec<String>) { (o.iter().map(|x| x.0).collect(), o.iter().map(|x| x.1.clone()).collect()) }

const SCHEMA_TYPE: [&str; 6] = ["", "boolean", "number", "integer", "array", "string"];

// A stored ElicitationField (validElicitation form mode), re-read through fieldSchema.
struct Stored {
    name: String, ty: i64, has: i64, label: (i64, String), desc: (i64, String), def: (i64, String),
    def_list: Vec<(i64, String)>, options: Vec<((i64, String), (i64, String))>, min_items: (i64, i64),
    max_items: (i64, i64), min_len: (i64, i64), max_len: (i64, i64), format: (i64, String), minimum: i64, maximum: i64,
}
fn stored(w: &mut Words) -> Stored {
    Stored {
        name: w.t(), ty: w.i(), has: w.i(), label: w.kt(), desc: w.kt(), def: w.kt(), def_list: w.kts(),
        options: { let n = w.i(); (0..n).map(|_| (w.kt(), w.kt())).collect() }, min_items: w.kv(), max_items: w.kv(),
        min_len: w.kv(), max_len: w.kv(), format: w.kt(), minimum: w.i(), maximum: w.i(),
    }
}

macro_rules! lane {
    ($name:ident, $m:ident) => {
        mod $name {
            use super::*;
            use super::$m as m;

            pub fn field_code(f: &Field) -> i64 {
                let c = m::field_code(&f.name, f.raw_kind, f.title.0, &f.title.1, f.desc.0, &f.desc.1, f.ty.0, &f.ty.1);
                if c != 0 { return c; }
                match m::field_type(f.ty.0, &f.ty.1) {
                    1 => m::boolean_code(f.keys, f.def.0),
                    t @ (2 | 3) => m::number_code(t, f.keys, f.minimum, f.maximum, f.def.0),
                    4 => {
                        let form = m::array_form(f.items_keys, f.items_type.0, &f.items_type.1, f.anyof_kind, f.ienum_kind);
                        let c = m::array_code(f.keys, f.items_kind, form);
                        if c != 0 { return c; }
                        let o = if form == 1 { records(&f.anyof) } else { plain_values(&f.ienum) };
                        let c = m::options_code(form, &o.kinds, &o.keys, &o.values, &o.vkinds, &o.tkinds, &o.titles);
                        if c != 0 { return c; }
                        let c = m::items_count_code(f.min_items.0, f.min_items.1, f.max_items.0, f.max_items.1);
                        if c != 0 { return c; }
                        let (dk, dv) = split(&f.def_list);
                        m::multi_default_code(f.def.0, &o.values, &dk, &dv)
                    }
                    5 => {
                        let form = m::string_form(f.oneof_kind, f.enum_kind);
                        let c = m::string_keys_code(form, f.keys);
                        if c != 0 { return c; }
                        if form == 2 {
                            let (nk, nv) = split(&f.names);
                            let c = m::enum_names_code(f.names_kind, f.enumv.len() as i64, &nk, &nv);
                            if c != 0 { return c; }
                        }
                        if form == 0 {
                            return m::text_field_code(f.format.0, &f.format.1, f.min_len.0, f.min_len.1, f.max_len.0,
                                f.max_len.1, f.def.0, &f.def.1);
                        }
                        let o = if form == 1 { records(&f.oneof) } else { plain_values(&f.enumv) };
                        let c = m::options_code(form, &o.kinds, &o.keys, &o.values, &o.vkinds, &o.tkinds, &o.titles);
                        if c != 0 { return c; }
                        m::select_default_code(f.def.0, &f.def.1, &o.values)
                    }
                    _ => 99,
                }
            }

            // parseElicitationSchema: 0 = fields returned.
            pub fn parse(head: &[i64; 7], type_text: &str, ver: &str, req_kind: i64, req: &[(i64, String)], fields: &[Field]) -> i64 {
                let c = m::schema_head_code(head[0], head[1], head[2], type_text, head[3], head[4], ver, fields.len() as i64);
                if c != 0 { return c; }
                let names: Vec<String> = fields.iter().map(|f| f.name.clone()).collect();
                let (rk, rv) = split(req);
                let c = m::required_code(&names, req_kind, &rk, &rv);
                if c != 0 { return c; }
                for f in fields {
                    let c = field_code(f);
                    if c != 0 { return c; }
                }
                0
            }

            // fieldSchema of a stored field: the record keys and type come from the entries, the values from the field.
            pub fn schema_of(s: &Stored) -> Field {
                let keys = m::field_schema_keys(s.ty, s.has);
                let on = |bit: i64| keys & bit != 0;
                let opts: Vec<Opt> = s.options.iter().map(|(v, l)| Opt { kind: 8, keys: 3, c: v.clone(), t: l.clone() }).collect();
                Field {
                    name: s.name.clone(), raw_kind: 8, title: s.label.clone(),
                    desc: if on(4) { s.desc.clone() } else { (0, String::new()) },
                    ty: (1, SCHEMA_TYPE[m::field_schema_type(s.ty) as usize].to_string()), keys,
                    def: if on(8) { s.def.clone() } else { (0, String::new()) },
                    def_list: if on(8) { s.def_list.clone() } else { vec![] },
                    minimum: if on(16) { s.minimum } else { 0 }, maximum: if on(32) { s.maximum } else { 0 },
                    min_items: if on(64) { s.min_items } else { (0, 0) }, max_items: if on(128) { s.max_items } else { (0, 0) },
                    min_len: if on(4096) { s.min_len } else { (0, 0) }, max_len: if on(8192) { s.max_len } else { (0, 0) },
                    format: if on(16384) { s.format.clone() } else { (0, String::new()) },
                    items_kind: if on(256) { 8 } else { 0 }, items_keys: if on(256) { 1 } else { 0 },
                    anyof_kind: if on(256) { 7 } else { 0 }, anyof: if on(256) { opts.clone() } else { vec![] },
                    oneof_kind: if on(512) { 7 } else { 0 }, oneof: if on(512) { opts } else { vec![] },
                    ..Field::default()
                }
            }

            // validElicitation: 0 = true. `fields` are already deduplicated by name (Object.fromEntries, host).
            pub fn elicitation(e: &[i64; 6], texts: &[String; 5], url_kind: i64, id_kind: i64, req: &[String], fields: &[Stored]) -> i64 {
                let c = m::elicitation_code(e[0], e[1], &texts[0], e[2], &texts[1], e[3], &texts[2], e[4], e[5], url_kind,
                    &texts[3], id_kind, &texts[4]);
                if c != 0 || !(e[3] == 1 && texts[2] == "form") { return c; }
                let schema: Vec<Field> = fields.iter().map(schema_of).collect();
                let req: Vec<(i64, String)> = req.iter().map(|r| (1, r.clone())).collect();
                parse(&[8, 14, 1, 8, 0, 0, 0], "object", "", 7, &req, &schema)
            }
        }
    };
}
lane!(lane_hand, hand);
lane!(lane_sol, sol);

fn case(line: &str) -> String {
    let mut w = Words(line.split_ascii_whitespace());
    match w.w() {
        "Q" => {
            let (q, h, multi, starts, labels, descs) = (w.texts(), w.texts(), w.ints(), w.ints(), w.texts(), w.texts());
            format!("{}|{}", hand::valid_questions(&q, &h, &multi, &starts, &labels, &descs),
                sol::valid_questions(&q, &h, &multi, &starts, &labels, &descs))
        }
        "A" => {
            let (q, a) = (w.texts(), w.map());
            #[cfg(not(noans))] { format!("{}|{}", hand::valid_answers(&q, &a), ans::valid_answers(&q, &a)) }
            #[cfg(noans)] { let _ = (q, a); "-|-".to_string() }
        }
        "S" => {
            let (a, b) = (w.map(), w.map());
            let keys: Vec<String> = a.keys().cloned().collect();
            #[cfg(not(noans))] { format!("{}|{}", hand::same_answers(&a, &b, &keys), ans::same_answers(&a, &b, &keys)) }
            #[cfg(noans)] { let _ = (a, b, keys); "-|-".to_string() }
        }
        "N" => { let t = w.t(); format!("{}|{}", hand::field_name_ok(&t), sol::field_name_ok(&t)) }
        "P" => {
            let schema_kind = w.i(); let top = w.i(); let ty = w.kt(); let props = w.i(); let ver = w.kt();
            let req_kind = w.i(); let req = w.kts();
            let n = w.i(); let fields: Vec<Field> = (0..n).map(|_| field(&mut w)).collect();
            let head = [schema_kind, top, ty.0, props, ver.0, 0, 0];
            format!("{}|{}", lane_hand::parse(&head, &ty.1, &ver.1, req_kind, &req, &fields),
                lane_sol::parse(&head, &ty.1, &ver.1, req_kind, &req, &fields))
        }
        "E" => {
            let value = w.i(); let server = w.kt(); let msg = w.kt(); let mode = w.kt(); let fk = w.i(); let nf = w.i();
            let url = w.kt(); let id = w.kt();
            let req = w.texts();
            let n = w.i(); let fields: Vec<Stored> = (0..n).map(|_| stored(&mut w)).collect();
            let e = [value, server.0, msg.0, mode.0, fk, nf];
            let t = [server.1, msg.1, mode.1, url.1, id.1];
            format!("{}|{}", lane_hand::elicitation(&e, &t, url.0, id.0, &req, &fields),
                lane_sol::elicitation(&e, &t, url.0, id.0, &req, &fields))
        }
        x => panic!("bad case {x}"),
    }
}

fn median(mut v: Vec<f64>) -> f64 { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[v.len() / 2] }

// Smoke cells (loaded host): valid_questions over 4 questions x 4 options, same_answers over 4-entry maps,
// field_name_ok over mixed names. Prints `<cell> <hand ns> <pruv ns>` (median of rounds).
fn perf(rounds: usize, m: usize, l: usize) {
    let q: Vec<String> = (0..4).map(|i| format!("Which option fits step {i} of the plan best?")).collect();
    let h: Vec<String> = (0..4).map(|i| format!("Step {i}")).collect();
    let multi = vec![0, 1, 0, 1];
    let starts = vec![0, 4, 8, 12, 16];
    let labels: Vec<String> = (0..16).map(|i| format!("Option {i}")).collect();
    let descs: Vec<String> = (0..16).map(|i| format!("Choose option {i} to keep going — 계속")).collect();
    let names: Vec<String> = (0..64).map(|i| match i % 4 { 0 => format!("field_{i}"), 1 => format!("이름{i}"),
        2 => "constructor".to_string(), _ => format!("{}x", "n".repeat(250)) }).collect();
    let a: HashMap<String, String> = (0..4).map(|i| (q[i].clone(), format!("answer {i}"))).collect();
    let b = a.clone();
    let keys: Vec<String> = a.keys().cloned().collect();
    let mut cells: Vec<(String, Box<dyn Fn() -> f64>)> = vec![];
    for (tag, n) in [("M", m), ("L", l)] {
        let (q, h, multi, starts, labels, descs) = (q.clone(), h.clone(), multi.clone(), starts.clone(), labels.clone(), descs.clone());
        let run = move |hand_lane: bool| {
            let t = Instant::now();
            let mut ok = 0;
            for _ in 0..n {
                let r = if hand_lane { hand::valid_questions(black_box(&q), &h, &multi, &starts, &labels, &descs) }
                    else { sol::valid_questions(black_box(&q), &h, &multi, &starts, &labels, &descs) };
                ok += r as usize;
            }
            assert_eq!(ok, n);
            t.elapsed().as_nanos() as f64
        };
        cells.push((format!("valid_questions_{tag}_hand"), Box::new({ let r = run.clone(); move || r(true) })));
        cells.push((format!("valid_questions_{tag}_pruv"), Box::new(move || run(false))));
    }
    {
        let names = names.clone();
        let run = move |hand_lane: bool| {
            let t = Instant::now();
            let mut ok = 0;
            for i in 0..l {
                let s = black_box(&names[i % names.len()]);
                ok += (if hand_lane { hand::field_name_ok(s) } else { sol::field_name_ok(s) }) as usize;
            }
            assert_eq!(ok, l / 2);
            t.elapsed().as_nanos() as f64
        };
        cells.push(("field_name_ok_L_hand".into(), Box::new({ let r = run.clone(); move || r(true) })));
        cells.push(("field_name_ok_L_pruv".into(), Box::new(move || run(false))));
    }
    #[cfg(not(noans))]
    {
        let n = l / 10;
        let run = move |hand_lane: bool| {
            let t = Instant::now();
            let mut ok = 0;
            for _ in 0..n {
                ok += (if hand_lane { hand::same_answers(black_box(&a), &b, &keys) } else { ans::same_answers(black_box(&a), &b, &keys) }) as usize;
            }
            assert_eq!(ok, n);
            t.elapsed().as_nanos() as f64
        };
        cells.push(("same_answers_L_hand".into(), Box::new({ let r = run.clone(); move || r(true) })));
        cells.push(("same_answers_L_pruv".into(), Box::new(move || run(false))));
    }
    let mut times: Vec<Vec<f64>> = vec![vec![]; cells.len()];
    for _ in 0..rounds {
        for (i, (_, f)) in cells.iter().enumerate() { times[i].push(f()); }
    }
    for (i, (name, _)) in cells.iter().enumerate() { println!("{name} {:.0}", median(times[i].clone())); }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args[1].as_str() {
        "cases" => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            let out: Vec<String> = text.lines().map(case).collect();
            println!("{}", out.join("\n"));
        }
        "perf" => perf(args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        _ => panic!("usage: cases <file> | perf <rounds> <m> <l>"),
    }
}
