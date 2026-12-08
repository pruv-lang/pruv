#![allow(dead_code)]
#[cfg(hand_lane)]
#[path = "@HAND@"]
mod api;
#[cfg(not(hand_lane))]
#[path = "@SOL@"]
mod api;

#[cfg(pruv_llvm)]
use api::{FocusState, pruv_elements::*, pruv_owned::PruvOwned as Native};
#[cfg(not(pruv_llvm))]
use api::*;
#[cfg(not(pruv_llvm))]
type Native<T> = Vec<T>;
#[cfg(pruv_llvm)]
type Text = api::pruv_owned::PruvText;
#[cfg(not(pruv_llvm))]
type Text = String;
#[cfg(not(pruv_llvm))]
type PruvOption<T> = Option<T>;

#[cfg(pruv_llvm)]
use api::pruv_owned::PruvElement as SolElement;
#[cfg(not(pruv_llvm))]
trait SolElement {}
#[cfg(not(pruv_llvm))]
impl<T> SolElement for T {}
use std::{fmt::Write, hint::black_box, io::{self, BufRead}, time::Instant};

#[cfg(pruv_llvm)]
fn text(s: String) -> Text { Native::from_str(&s) }
#[cfg(not(pruv_llvm))]
fn text(s: String) -> Text { s }
#[cfg(pruv_llvm)]
fn bytes(s: &Text) -> &[u8] { s.as_slice() }
#[cfg(not(pruv_llvm))]
fn bytes(s: &Text) -> &[u8] { s.as_bytes() }

fn hex(data: &[u8]) -> String {
    let mut out = String::from("s");
    for byte in data { write!(out, "{byte:02x}").unwrap(); }
    out
}
fn optional_text(value: &PruvOption<Text>) -> String {
    match value {
        PruvOption::None => "-".into(),
        PruvOption::Some(value) => hex(bytes(value)),
    }
}
fn flag(value: bool) -> String { u8::from(value).to_string() }

struct Tokens<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Tokens<'a> {
    fn next(&mut self) -> &'a str { self.0.next().unwrap() }
    fn number(&mut self) -> u32 { self.next().parse().unwrap() }
    fn flag(&mut self) -> bool {
        match self.next() { "0" => false, "1" => true, _ => panic!("invalid flag") }
    }
    fn decode(token: &str) -> String {
        let data = token.strip_prefix('s').unwrap().as_bytes();
        assert_eq!(data.len() % 2, 0);
        String::from_utf8(data.chunks_exact(2).map(|pair|
            u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()).collect()).unwrap()
    }
    fn string(&mut self) -> String { Self::decode(self.next()) }
    fn opt(&mut self) -> Option<String> {
        let token = self.next();
        (token != "-").then(|| Self::decode(token))
    }
    fn opt_text(&mut self) -> PruvOption<Text> {
        match self.opt() {
            Some(s) => PruvOption::Some(text(s)),
            None => PruvOption::None,
        }
    }
    fn list<T>(&mut self, mut item: impl FnMut(&mut Self) -> T) -> Vec<T> {
        let count = self.number();
        (0..count).map(|_| item(self)).collect()
    }
    fn native<T: SolElement>(&mut self, mut item: impl FnMut(&mut Self) -> T) -> Native<T> {
        let count = self.number();
        let mut result = Native::with_capacity((count as usize).max(1));
        for _ in 0..count { result.push(item(self)); }
        result
    }
    fn login(&mut self) -> LoginPhase {
        match self.number() {
            0 => LoginPhase::Nothing, 1 => LoginPhase::Running, 2 => LoginPhase::Failed,
            _ => panic!("invalid login phase"),
        }
    }
    fn api_login(&mut self) -> api::LoginPhase {
        match self.login() {
            LoginPhase::Nothing => api::LoginPhase::Nothing,
            LoginPhase::Running => api::LoginPhase::Running,
            LoginPhase::Failed => api::LoginPhase::Failed,
        }
    }
    fn api_reason(&mut self) -> api::Reason {
        match self.reason() {
            Reason::Nothing => api::Reason::Nothing,
            Reason::NoDefault => api::Reason::NoDefault,
            Reason::Removed => api::Reason::Removed,
            Reason::Login => api::Reason::Login,
        }
    }
    fn reason(&mut self) -> Reason {
        match self.number() {
            0 => Reason::Nothing, 1 => Reason::NoDefault, 2 => Reason::Removed, 3 => Reason::Login,
            _ => panic!("invalid block reason"),
        }
    }
    fn engine(&mut self) -> EngineFacts {
        EngineFacts {
            id: text(self.string()), present: self.flag(), install: self.flag(), wide: self.flag(),
            available: self.flag(), ready_state: self.flag(), login_removed: self.flag(), on: self.flag(),
            state: text(self.string()), chosen: self.opt_text(), accounts: self.native(|p| AccountFacts {
                id: text(p.string()), ready_state: p.flag(), available: p.flag(), login: p.login(), auth_busy: p.flag(),
            }),
        }
    }
    fn view(&mut self) -> ViewFacts {
        ViewFacts {
            auto: self.flag(), link_engine: text(self.string()), link: self.opt_text(), opt_link: self.flag(),
            target_available: self.flag(), none: self.flag(), removed: self.flag(), block: self.reason(),
            finished: self.flag(), later: self.flag(), step: self.number(), saved: self.flag(),
            default_engine: text(self.string()), default_account: self.opt_text(),
        }
    }
}

enum Case {
    Ready(bool, bool, bool, bool),
    Explicit(bool, bool, u32, bool),
    Folder(String, bool, bool, bool),
    Draft(String, bool, String),
    Done(String, bool, bool, bool, bool, String, String),
    Logged(bool, bool, api::LoginPhase, bool),
    Candidate(EngineFacts),
    On(Native<EngineFacts>),
    Ordered(Native<EngineFacts>, Vec<String>),
    Installed(Native<EngineFacts>, Vec<String>),
    IsDefault(bool, bool, String, String, Option<String>, Option<String>),
    Model(String, String, String),
    View(ViewFacts, Native<EngineFacts>, Vec<String>),
    Focus(api::LoginPhase, bool),
    Connect(api::Reason, bool, bool),
    Name(String, Vec<String>),
    Created(Native<IdName>, Vec<String>, String),
}
enum Output {
    Flag(bool), Candidate(Candidate), Strings(Vec<String>), Model(Text),
    View(ViewResult), Focus(FocusState), Connect(api::Reason, bool), Created(Option<String>),
}
impl Case {
    fn parse(line: &str) -> Self {
        let mut p = Tokens(line.split_whitespace());
        let case = match p.next() {
            "engine_ready" => Self::Ready(p.flag(), p.flag(), p.flag(), p.flag()),
            "board_explicit" => Self::Explicit(p.flag(), p.flag(), p.number(), p.flag()),
            "folder_ready" => Self::Folder(p.string(), p.flag(), p.flag(), p.flag()),
            "path_draft" => Self::Draft(p.string(), p.flag(), p.string()),
            "folder_done" => Self::Done(p.string(), p.flag(), p.flag(), p.flag(), p.flag(), p.string(), p.string()),
            "account_logged_in" => Self::Logged(p.flag(), p.flag(), p.api_login(), p.flag()),
            "candidate_of" => Self::Candidate(p.engine()),
            "order_on" => Self::On(p.native(Tokens::engine)),
            "ordered_engines" => Self::Ordered(p.native(Tokens::engine), p.list(Tokens::string)),
            "installed_non_app" => Self::Installed(p.native(Tokens::engine), p.list(Tokens::string)),
            "is_default_candidate" => Self::IsDefault(p.flag(), p.flag(), p.string(), p.string(), p.opt(), p.opt()),
            "default_model_of" => Self::Model(p.string(), p.string(), p.string()),
            "account_view" => Self::View(p.view(), p.native(Tokens::engine), p.list(Tokens::string)),
            "focus_state" => Self::Focus(p.api_login(), p.flag()),
            "connect" => Self::Connect(p.api_reason(), p.flag(), p.flag()),
            "default_account_name" => Self::Name(p.string(), p.list(Tokens::string)),
            "created_id" => Self::Created(p.native(|p| IdName { id: text(p.string()), name: text(p.string()) }),
                p.list(Tokens::string), p.string()),
            op => panic!("invalid operation {op}"),
        };
        assert!(p.0.next().is_none());
        case
    }
    fn call(&self) -> Output {
        match self {
            Self::Ready(a, n, r, b) => Output::Flag(api::engine_ready(*a, *n, *r, *b)),
            Self::Explicit(f, l, s, d) => Output::Flag(api::board_explicit(*f, *l, *s, *d)),
            Self::Folder(w, t, r, p) => Output::Flag(api::folder_ready(w, *t, *r, *p)),
            Self::Draft(p, t, r) => Output::Flag(api::path_draft(p, *t, r)),
            Self::Done(w, t, r, p, e, d, root) => Output::Flag(api::folder_done(w, *t, *r, *p, *e, d, root)),
            Self::Logged(r, a, l, b) => Output::Flag(api::account_logged_in(*r, *a, *l, *b)),
            Self::Candidate(e) => Output::Candidate(api::candidate_of(e)),
            Self::On(e) => Output::Strings(api::order_on(e)),
            Self::Ordered(e, v) => Output::Strings(api::ordered_engines(e, v)),
            Self::Installed(e, v) => Output::Strings(api::installed_non_app(e, v)),
            Self::IsDefault(x, r, d, e, c, a) => Output::Flag(api::is_default_candidate(*x, *r, d, e, c, a)),
            Self::Model(s, d, f) => Output::Model(api::default_model_of(s, d, f)),
            Self::View(f, e, v) => Output::View(api::account_view(f, e, v)),
            Self::Focus(l, r) => Output::Focus(api::focus_state(*l, *r)),
            Self::Connect(b, r, e) => Output::Connect(api::connect_reason(*b), api::keep_link(*r, *e)),
            Self::Name(l, n) => Output::Model(api::default_account_name(l, n)),
            Self::Created(a, b, n) => Output::Created(api::created_id(a, b, n)),
        }
    }
}
impl Output {
    fn encode(self) -> String {
        match self {
            Self::Flag(b) => flag(b),
            Self::Candidate(c) => match c {
                Candidate::Nothing => "nothing".into(),
                Candidate::Cli => "cli".into(),
                Candidate::App(id) => format!("app {}", hex(bytes(&id))),
            },
            Self::Strings(items) => items.iter().map(|s| hex(s.as_bytes())).collect::<Vec<_>>().join(" "),
            Self::Model(s) => hex(bytes(&s)),
            Self::View(v) => match v.kind {
                ViewKind::Folded => "folded".into(),
                ViewKind::Connect => "connect".into(),
                ViewKind::Focus => format!("focus {}", optional_text(&v.account)),
                ViewKind::Detected => format!("detected {} {}", hex(bytes(&v.engine)), optional_text(&v.account)),
            },
            Self::Focus(s) => match s {
                FocusState::Failed => "failed", FocusState::Login => "login",
                FocusState::Account => "account", FocusState::Cancel => "cancel",
            }.into(),
            Self::Connect(r, keep) => {
                let id = match r { api::Reason::Nothing => 0, api::Reason::NoDefault => 1, api::Reason::Removed => 2, api::Reason::Login => 3 };
                format!("{id} {}", flag(keep))
            }
            Self::Created(s) => s.map_or_else(|| "-".into(), |id| hex(id.as_bytes())),
        }
    }
}
fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap();
    let input = io::stdin().lock().lines().map(|line| Case::parse(&line.unwrap()));
    match mode.as_str() {
        "cases" => {
            for case in input { println!("{}", case.call().encode()); }
        }
        "perf" => {
            let iterations: u32 = args.next().unwrap().parse().unwrap();
            let cases: Vec<_> = input.collect();
            assert!(!cases.is_empty());
            let started = Instant::now();
            for _ in 0..iterations {
                for case in &cases { black_box(black_box(case).call()); }
            }
            let elapsed = started.elapsed();
            println!("{}", elapsed.as_nanos() as f64 / (f64::from(iterations) * cases.len() as f64));
        }
        _ => panic!("invalid mode"),
    }
}
