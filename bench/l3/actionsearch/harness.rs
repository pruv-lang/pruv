#![allow(dead_code, unused_imports, non_camel_case_types, non_snake_case)]
#[cfg(hand)]
mod sol {
    include!("hand.rs");
    pub struct Query {
        pub text: String,
        pub channel: String,
        pub offset: usize,
        pub limit: usize,
        pub budget: usize,
    }
    pub struct Answer {
        pub ids: Vec<usize>,
        pub page_text: Option<String>,
    }
    pub fn batch(entries: &[Entry], queries: &[Query]) -> Vec<Answer> {
        let idx = make_index(entries);
        let mut out = Vec::with_capacity(queries.len());
        for q in queries {
            let ids = rank_actions(&idx, &q.text);
            let page_text = native_action_search(
                &idx, entries, &q.text, &q.channel, q.offset, q.limit, q.budget,
            );
            out.push(Answer { ids, page_text });
        }
        out
    }
    pub fn probe_defaults(entries: &[Entry]) -> Vec<usize> {
        let order = name_order(entries);
        let mut picks = Vec::with_capacity(entries.len());
        for id in order {
            let channel = channel_rank(&entries[id].channel);
            if channel < 15 {
                picks.push(Pick {
                    id,
                    channel,
                    desc: entries[id].desc,
                    round: 0,
                });
            }
        }
        default_actions(picks)
    }
    pub fn probe_fields(e: &Entry, id: usize) -> Row {
        search_fields(e, id)
    }
    pub fn probe_weight(e: &Entry, w: &str) -> i64 {
        let mut s = Score {
            whole: 0,
            parts: 0,
            hits: 0,
            total: 0,
        };
        weigh_row(&search_fields(e, 0), w, false, &mut s);
        s.whole
    }
    pub fn probe_tokens(q: &str) -> Vec<String> {
        let lower = q.to_lowercase();
        let mut words = vec![];
        tokens(&lower, &mut words);
        words.into_iter().map(String::from).collect()
    }
}
#[cfg(generated)]
#[path = "work/generated.rs"]
mod sol;
#[cfg(native)]
#[path = "work/native.rs"]
mod sol;
use sol::*;
use std::{
    fmt::Write as _,
    hint::black_box,
    io::{self, BufRead},
    time::Instant,
};
struct Reader<'a>(std::str::SplitAsciiWhitespace<'a>);
impl<'a> Reader<'a> {
    fn token(&mut self) -> &'a str {
        self.0.next().unwrap()
    }
    fn number(&mut self) -> usize {
        self.token().parse().unwrap()
    }
    fn text(&mut self) -> String {
        let h = self.token().strip_prefix('s').unwrap();
        assert_eq!(h.len() % 2, 0);
        String::from_utf8(
            (0..h.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap())
                .collect(),
        )
        .unwrap()
    }
    fn entry(&mut self) -> Entry {
        Entry {
            name: self.text(),
            channel: self.text(),
            desc: self.number() == 1,
            ko: self.text(),
            en: self.text(),
            english: self.text(),
            doc: self.text(),
            keys: (0..self.number()).map(|_| self.text()).collect(),
            item: self.text(),
        }
    }
}
fn text(out: &mut String, s: &str) {
    out.push_str(" s");
    for b in s.bytes() {
        write!(out, "{b:02x}").unwrap();
    }
}
fn texts(out: &mut String, xs: &[String]) {
    write!(out, " {}", xs.len()).unwrap();
    for x in xs {
        text(out, x);
    }
}
fn ids(out: &mut String, xs: &[usize]) {
    write!(out, " {}", xs.len()).unwrap();
    for x in xs {
        write!(out, " {x}").unwrap();
    }
}
fn rendered(out: &mut String, s: Option<String>) {
    if let Some(s) = s {
        text(out, &s);
    } else {
        out.push_str(" -");
    }
}
fn main() {
    let mode = std::env::args().nth(1).unwrap();
    let mut lines = io::stdin().lock().lines().map(Result::unwrap);
    let mut entries = vec![];
    let mut elapsed = 0;
    let mut label = String::new();
    while let Some(line) = lines.next() {
        let mut r = Reader(line.split_ascii_whitespace());
        let tag = r.token();
        let mut out = tag.to_owned();
        match tag {
            "C" => {
                label = r.token().to_owned();
                entries = (0..r.number())
                    .map(|_| Reader(lines.next().unwrap().split_ascii_whitespace()).entry())
                    .collect();
                let n = r.number();
                #[cfg(not(native))]
                if mode == "full" {
                    {
                        let index = make_index(&entries);
                        assert_eq!(index.rows.len(), entries.len());
                        assert!(index.defaults.iter().all(|&id| id < entries.len()));
                        for posting in index.grams.values() {
                            assert!(posting.ids.iter().all(|&id| id < index.rows.len()));
                            assert!(posting.ids.windows(2).all(|w| w[0] < w[1]));
                        }
                    }
                    let qs: Vec<_> = (0..n)
                        .map(|_| {
                            let line = lines.next().unwrap();
                            let mut q = Reader(line.split_ascii_whitespace());
                            Query {
                                text: q.text(),
                                channel: q.text(),
                                offset: q.number(),
                                limit: q.number(),
                                budget: q.number(),
                            }
                        })
                        .collect();
                    for answer in batch(&entries, &qs) {
                        let mut s = String::from("R");
                        ids(&mut s, &answer.ids);
                        rendered(&mut s, answer.page_text);
                        println!("{s}");
                    }
                }
                if mode == "smoke" {
                    assert_eq!(label, "real");
                    let start = Instant::now();
                    for _ in 0..10 {
                        for (i, entry) in entries.iter().enumerate() {
                            black_box(probe_fields(black_box(entry), i));
                        }
                    }
                    elapsed = start.elapsed().as_nanos();
                }
                continue;
            }
            "P" => {
                let ch = r.text();
                let off = r.number();
                let limit = r.number();
                let bytes = r.number();
                let ranked: Vec<usize> = (0..r.number()).map(|_| r.number()).collect();
                rendered(&mut out, page(&entries, &ranked, &ch, off, limit, bytes));
            }
            "D" => ids(&mut out, &probe_defaults(&entries)),
            "F" => {
                let i = r.number();
                let row = probe_fields(&entries[i], i);
                text(&mut out, &row.lower);
                text(&mut out, &row.text);
                texts(&mut out, &row.keys);
            }
            "W" => write!(out, " {}", probe_weight(&entries[r.number()], &r.text())).unwrap(),
            "T" => texts(&mut out, &probe_tokens(&r.text())),
            _ => panic!(),
        }
        assert!(r.0.next().is_none());
        println!("{out}");
    }
    if mode == "smoke" {
        assert!(elapsed > 0);
        println!("{elapsed}");
    }
}
