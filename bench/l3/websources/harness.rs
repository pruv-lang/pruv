#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::fmt::Write;
use std::hint::black_box;
use std::time::Instant;

#[cfg(llvm)]
use sol::pruv_elements as port;
#[cfg(not(llvm))]
use sol as port;

#[cfg(llvm)]
fn owned(value: String) -> sol::pruv_owned::PruvOwned<u8> {
    sol::pruv_owned::PruvOwned::from_str(&value)
}
#[cfg(not(llvm))]
fn owned(value: String) -> String { value }

#[cfg(llvm)]
fn optional(value: Option<String>) -> port::PruvOption<sol::pruv_owned::PruvOwned<u8>> {
    match value {
        Some(value) => port::PruvOption::Some(owned(value)),
        None => port::PruvOption::None,
    }
}
#[cfg(not(llvm))]
fn optional(value: Option<String>) -> Option<String> { value }

#[cfg(llvm)]
fn records<T: sol::pruv_owned::PruvElement>(rows: Vec<T>) -> sol::pruv_owned::PruvOwned<T> {
    let mut result = sol::pruv_owned::PruvOwned::with_capacity(rows.len());
    for row in rows { result.push(row); }
    result
}
#[cfg(not(llvm))]
fn records<T>(rows: Vec<T>) -> Vec<T> { rows }

fn decode(word: &str) -> String {
    if word == "-" { return String::new(); }
    String::from_utf8((0..word.len()).step_by(2)
        .map(|i| u8::from_str_radix(&word[i..i + 2], 16).unwrap()).collect()).unwrap()
}

fn encode(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".to_owned(); }
    let mut out = String::new();
    for byte in bytes { write!(out, "{byte:02x}").unwrap(); }
    out
}

struct Packet<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Packet<'a> {
    fn word(&mut self) -> &'a str { self.0.next().unwrap() }
    fn number(&mut self) -> usize { self.word().parse().unwrap() }
    fn boolean(&mut self) -> bool { self.number() != 0 }
    fn text(&mut self) -> String { decode(self.word()) }
    fn optional(&mut self) -> Option<String> { self.word().strip_prefix('+').map(decode) }
    fn site(&mut self) -> Option<String> {
        if self.boolean() { Some(self.text()) } else { None }
    }
    fn list<T>(&mut self, read: impl Fn(&mut Self) -> T) -> Vec<T> {
        (0..self.number()).map(|_| read(self)).collect()
    }
}

macro_rules! open {
    ($module:ident, $code:expr) => {
        match $code {
            0 => $module::Open::Listed,
            1 => $module::Open::Opened,
            2 => $module::Open::Failed,
            3 => $module::Open::Unknown,
            _ => panic!("bad open code"),
        }
    }
}

macro_rules! variant {
    ($value:expr, $module:ident, $kind:ident, $($name:ident),+) => {
        match $value { $($module::$kind::$name => stringify!($name)),+ }
    }
}
fn hand_site(value: hand::SiteCheck) -> String {
    match value {
        hand::SiteCheck::Good(site) => format!("Good {}", encode(site.as_bytes())),
        hand::SiteCheck::NotText => "NotText".into(),
        hand::SiteCheck::Empty => "Empty".into(),
        hand::SiteCheck::TooLong => "TooLong".into(),
        hand::SiteCheck::NotHost => "NotHost".into(),
        hand::SiteCheck::BadName => "BadName".into(),
        hand::SiteCheck::Ip => "Ip".into(),
    }
}

fn port_site(value: port::SiteCheck) -> String {
    match value {
        port::SiteCheck::Good(site) => {
            #[cfg(llvm)]
            let bytes = site.as_slice();
            #[cfg(not(llvm))]
            let bytes = site.as_bytes();
            format!("Good {}", encode(bytes))
        }
        port::SiteCheck::NotText => "NotText".into(),
        port::SiteCheck::Empty => "Empty".into(),
        port::SiteCheck::TooLong => "TooLong".into(),
        port::SiteCheck::NotHost => "NotHost".into(),
        port::SiteCheck::BadName => "BadName".into(),
        port::SiteCheck::Ip => "Ip".into(),
    }
}

fn render_sites(error: &str, bad: usize, sites: impl Iterator<Item = String>, input: &[Option<String>], check: impl Fn(&str) -> String) -> String {
    match error {
        "Bad" => format!("Bad {bad} {}", input[bad].as_deref().map(check).unwrap_or_else(|| "NotText".into())),
        "Good" => format!("Good {}", sites.collect::<Vec<_>>().join(" ")),
        _ => error.into(),
    }
}

type Task = Box<dyn FnMut(bool) -> String>;
fn task(line: &str, use_port: bool) -> Task {
    let mut packet = Packet(line.split_whitespace());
    match packet.word() {
        "site" => {
            let value = packet.site();
            Box::new(move |render| {
                let Some(value) = &value else { return "NotText".into(); };
                if use_port {
                    let result = black_box(sol::check_site(black_box(value)));
                    if render { return port_site(result); }
                } else {
                    let result = black_box(hand::check_site(black_box(value)));
                    if render { return hand_site(result); }
                }
                String::new()
            })
        }
        "sites" => {
            let first = packet.word();
            if first == "absent" || first == "notlist" {
                let absent = first == "absent";
                return Box::new(move |_| if absent { "Absent".into() } else { "NotList".into() });
            }
            let input: Vec<_> = (0..first.parse().unwrap()).map(|_| packet.site()).collect();
            // The invalid empty string lets either typed entry locate the first non-text element.
            let items: Vec<_> = input.iter().map(|item| item.clone().unwrap_or_default()).collect();
            Box::new(move |render| {
                if use_port {
                    let result = black_box(sol::parse_sites(black_box(&items)));
                    if render {
                        let error = variant!(result.error, port, SiteErr, Good, Absent, NotList, Bad, TooMany);
                        #[cfg(llvm)]
                        let sites = result.sites.as_slice().iter().map(|s| encode(s.as_slice()));
                        #[cfg(not(llvm))]
                        let sites = result.sites.iter().map(|s| encode(s.as_bytes()));
                        return render_sites(error, result.bad as usize, sites, &input, |s| port_site(sol::check_site(s)));
                    }
                } else {
                    let result = black_box(hand::parse_sites(black_box(&items)));
                    if render {
                        let error = variant!(result.error, hand, SiteErr, Good, Absent, NotList, Bad, TooMany);
                        return render_sites(error, result.bad.unwrap_or_default(), result.sites.iter().map(|s| encode(s.as_bytes())),
                            &input, |s| hand_site(hand::check_site(s)));
                    }
                }
                String::new()
            })
        }
        "local" => {
            let host = packet.text();
            Box::new(move |render| {
                let host = black_box(host.as_str());
                let value = black_box(if use_port { sol::is_local_host(host) } else { hand::is_local_host(host) });
                if render { (value as u8).to_string() } else { String::new() }
            })
        }
        "tail" => {
            let search = packet.text();
            let hash = packet.text();
            Box::new(move |render| {
                let search = black_box(search.as_str());
                let hash = black_box(hash.as_str());
                if use_port {
                    let result = black_box(sol::web_key_tail(search, hash));
                    if render {
                        #[cfg(llvm)]
                        return encode(result.as_slice());
                        #[cfg(not(llvm))]
                        return encode(result.as_bytes());
                    }
                } else {
                    let result = black_box(hand::web_key_tail(search, hash));
                    if render { return encode(result.as_bytes()); }
                }
                String::new()
            })
        }
        "cite" if use_port => {
            let urls = records(packet.list(|p| port::CiteIn { key: owned(p.text()), host: owned(p.text()) }));
            let current = records(packet.list(|p| port::Src {
                n: p.number() as i64, key: owned(p.text()), alias_a: optional(p.optional()),
                alias_b: optional(p.optional()), host: owned(p.text()), open: open!(port, p.number()),
            }));
            let prior = records(packet.list(|p| port::PriorSrc {
                turn: p.number() as i64, n: p.number() as i64, key: owned(p.text()), alias_a: optional(p.optional()),
                alias_b: optional(p.optional()), host: owned(p.text()), open: open!(port, p.number()),
            }));
            let trimmed = packet.boolean();
            let sites = packet.list(Packet::text);
            Box::new(move |render| {
                let result = black_box(sol::judge_citations(black_box(&urls), black_box(&current), black_box(&prior), trimmed, black_box(&sites)));
                if !render { return String::new(); }
                result.as_slice().iter().map(|row| {
                    let state = variant!(&row.state, port, CiteState, Opened, OpenFailed, OpenUnknown, Listed, SameHost, Trimmed, Unknown);
                    let turn = if row.has_ref && row.prior { row.turn } else { 0 };
                    let n = if row.has_ref { row.n } else { 0 };
                    format!("{state} {turn} {n} {}", row.out_of_scope as u8)
                }).collect::<Vec<_>>().join(";")
            })
        }
        "cite" => {
            let urls = packet.list(|p| hand::CiteIn { key: p.text(), host: p.text() });
            let current = packet.list(|p| hand::Src {
                n: p.number(), key: p.text(), alias_a: p.optional(),
                alias_b: p.optional(), host: p.text(), open: open!(hand, p.number()),
            });
            let prior = packet.list(|p| hand::PriorSrc {
                turn: p.number(), n: p.number(), key: p.text(), alias_a: p.optional(),
                alias_b: p.optional(), host: p.text(), open: open!(hand, p.number()),
            });
            let trimmed = packet.boolean();
            let sites = packet.list(Packet::text);
            Box::new(move |render| {
                let result = black_box(hand::judge_citations(black_box(&urls), black_box(&current), black_box(&prior), trimmed, black_box(&sites)));
                if !render { return String::new(); }
                result.iter().map(|row| {
                    let (turn, n) = row.reference.unwrap_or((None,0));
                    format!("{:?} {} {n} {}", row.state, turn.unwrap_or_default(), row.out_of_scope as u8)
                }).collect::<Vec<_>>().join(";")
            })
        }
        "next" if use_port => {
            let rows = records(packet.list(|p| port::FitSrc {
                open: open!(port, p.number()), cited: p.boolean(), url_len: p.number() as i64, has_snippet: p.boolean(),
            }));
            let citations = packet.number() as i64;
            let searches = packet.number() as i64;
            let bytes = packet.number() as i64;
            let snippets = packet.boolean();
            Box::new(move |_| {
                let result = sol::fit_next(&rows, citations, searches, bytes, snippets);
                match result.action {
                    port::FitAction::DropSnippet => format!("DropSnippet {}", result.at),
                    port::FitAction::DropSource => format!("DropSource {}", result.at),
                    other => variant!(other, port, FitAction, Keep, DropSnippet, DropSource, DropCite, DropSearch).into(),
                }
            })
        }
        "next" => {
            let rows = packet.list(|p| hand::FitSrc {
                open: open!(hand, p.number()), cited: p.boolean(), url_len: p.number(), has_snippet: p.boolean(),
            });
            let citations = packet.number();
            let searches = packet.number();
            let bytes = packet.number();
            let snippets = packet.boolean();
            Box::new(move |_| match hand::fit_next(&rows, citations, searches, bytes, snippets) {
                hand::FitAction::DropSnippet(at) => format!("DropSnippet {at}"),
                hand::FitAction::DropSource(at) => format!("DropSource {at}"),
                hand::FitAction::DropSearch => "DropSearch".into(),
                hand::FitAction::DropCite => "DropCite".into(),
                hand::FitAction::Keep => "Keep".into(),
            })
        }
        kind @ ("pick" | "counts") => {
            let counts = kind == "counts";
            if use_port {
                let rows = records(packet.list(|p| port::FitSrc {
                    open: open!(port, p.number()), cited: p.boolean(), url_len: p.number() as i64, has_snippet: false,
                }));
                let first = packet.number() as i64;
                let cited = if counts { packet.number() as i64 } else { 0 };
                Box::new(move |render| {
                    if counts {
                        let result = black_box(sol::fit_counts(first, black_box(&rows), cited));
                        if render { return format!("{} {} {}", result.searches, result.sources, result.cited); }
                    } else {
                        let result = black_box(sol::fit_pick(black_box(&rows), first));
                        if render { return if result.found { result.at } else { -1 }.to_string(); }
                    }
                    String::new()
                })
            } else {
                let rows = packet.list(|p| hand::FitSrc {
                    open: open!(hand, p.number()), cited: p.boolean(), url_len: p.number(), has_snippet: false,
                });
                let first = packet.number();
                let cited = if counts { packet.number() } else { 0 };
                Box::new(move |render| {
                    if counts {
                        let result = black_box(hand::fit_counts(first, black_box(&rows), cited));
                        if render { return format!("{} {} {}", result.searches, result.sources, result.cited); }
                    } else {
                        let result = black_box(hand::fit_pick(black_box(&rows), first));
                        if render { return result.map_or(-1, |i| i as i64).to_string(); }
                    }
                    String::new()
                })
            }
        }
        kind => panic!("bad case {kind}"),
    }
}


#[cfg(target_os = "macos")]
fn peak_rss() -> i64 {
    // Darwin's rusage stores two 16-byte timevals before ru_maxrss.
    #[repr(C)]
    struct Rusage {
        times: [i64; 4],
        max_rss: i64,
        counters: [i64; 13],
    }
    unsafe extern "C" {
        fn getrusage(who: std::ffi::c_int, usage: *mut Rusage) -> std::ffi::c_int;
    }
    let mut usage = Rusage { times: [0; 4], max_rss: 0, counters: [0; 13] };
    assert_eq!(unsafe { getrusage(0, &mut usage) }, 0);
    usage.max_rss
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let use_port = args[2] == "port";
    let cases = std::fs::read_to_string(&args[3]).unwrap();
    let mut tasks: Vec<_> = cases.lines().map(|line| task(line, use_port)).collect();
    if args[1] == "cases" {
        for case in &mut tasks { println!("{}", case(true)); }
    } else {
        let calls = args[4].parse::<usize>().unwrap();
        let start = Instant::now();
        let count = tasks.len();
        for i in 0..calls { black_box(tasks[i % count](false)); }
        println!("{}", start.elapsed().as_nanos());
        #[cfg(target_os = "macos")]
        println!("{}", peak_rss());
    }
}
