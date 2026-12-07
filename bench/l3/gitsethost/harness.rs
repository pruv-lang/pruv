#![allow(dead_code, unused_imports)]
#[cfg(hand_lane)]
#[path = "@HAND@"]
mod api;
#[cfg(not(hand_lane))]
#[path = "@SOL@"]
mod api;

use api::{CheckResult, Helper, Service, TerminalFacts};
use std::fmt::Write;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::{Duration, Instant};

#[cfg(pruv_llvm)]
type WebText = api::pruv_owned::PruvOwned<u8>;
#[cfg(not(pruv_llvm))]
type WebText = String;

fn hex(bytes: &[u8]) -> String {
    let mut out = String::from("s");
    for byte in bytes {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn decode(text: &str) -> String {
    let data = text.strip_prefix('s').unwrap().as_bytes();
    assert_eq!(data.len() % 2, 0);
    String::from_utf8(data.chunks_exact(2).map(|pair|
        u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap()).collect()).unwrap()
}

fn flag(text: &str) -> bool {
    match text {
        "0" => false,
        "1" => true,
        _ => panic!("invalid flag"),
    }
}

fn service(text: &str) -> Service {
    match text {
        "github" => Service::Github,
        "github-enterprise" => Service::GithubEnterprise,
        "gitlab" => Service::Gitlab,
        "bitbucket" => Service::Bitbucket,
        "azure" => Service::Azure,
        "other" => Service::Other,
        _ => panic!("invalid service"),
    }
}

enum Case {
    Service(String),
    Helper(String),
    Login(String),
    Web(String),
    SshPage(Service, String),
    Fingerprint(Service),
    HostKey(CheckResult, String, Option<String>, Option<i64>),
    Terminal(TerminalFacts),
}

enum Output {
    Service(Service),
    Helper(Helper),
    Text(Option<String>),
    Web(WebText),
    Flag(bool),
}

impl Case {
    fn read(line: &str) -> Self {
        let fields: Vec<_> = line.split('\t').collect();
        match fields.as_slice() {
            ["service_of", value] => Self::Service(decode(value)),
            ["helper_of", value] => Self::Helper(decode(value)),
            ["login_command", host] => Self::Login(decode(host)),
            ["web_url", host] => Self::Web(decode(host)),
            ["ssh_page_url", kind, host] => Self::SshPage(service(kind), decode(host)),
            ["fingerprint_url", kind] => Self::Fingerprint(service(kind)),
            ["host_key_command", check, host, user, port] => Self::HostKey(
                if flag(check) { CheckResult::HostKey } else { CheckResult::Other },
                decode(host),
                (*user != "-").then(|| decode(user)),
                (*port != "-").then(|| port.parse().unwrap()),
            ),
            ["terminal_openable", participant, folder, pane_folder, new, terminal, tree, narrow, count, max] =>
                Self::Terminal(TerminalFacts {
                    participant: flag(participant),
                    has_folder: flag(folder),
                    pane_has_folder: flag(pane_folder),
                    showing_new: flag(new),
                    has_terminal: flag(terminal),
                    has_tree: flag(tree),
                    narrow: flag(narrow),
                    pane_count: count.parse().unwrap(),
                    max_leaves: max.parse().unwrap(),
                }),
            _ => panic!("invalid packet"),
        }
    }

    fn call(&self, user: Option<String>) -> Output {
        match self {
            Self::Service(text) => Output::Service(api::service_of(text)),
            Self::Helper(text) => Output::Helper(api::helper_of(text)),
            Self::Login(host) => Output::Text(api::login_command(host)),
            Self::Web(host) => Output::Web(api::web_url(host)),
            Self::SshPage(kind, host) => Output::Text(api::ssh_page_url(*kind, host)),
            Self::Fingerprint(kind) => Output::Text(api::fingerprint_url(*kind)),
            Self::HostKey(check, host, _, port) => {
                #[cfg(not(hand_lane))]
                let user = &user;
                Output::Text(api::host_key_command(*check, host, user, *port))
            }
            Self::Terminal(f) => Output::Flag(api::terminal_openable(TerminalFacts { ..*f })),
        }
    }

    fn user(&self) -> Option<String> {
        match self {
            Self::HostKey(_, _, user, _) => user.clone(),
            _ => None,
        }
    }
}

impl Output {
    fn encode(self) -> String {
        match self {
            Self::Service(value) => match value {
                Service::Github => "github",
                Service::GithubEnterprise => "github-enterprise",
                Service::Gitlab => "gitlab",
                Service::Bitbucket => "bitbucket",
                Service::Azure => "azure",
                Service::Other => "other",
            }.into(),
            Self::Helper(value) => match value {
                Helper::Osxkeychain => "osxkeychain",
                Helper::Manager => "manager",
                Helper::Libsecret => "libsecret",
                Helper::Wincred => "wincred",
                Helper::Store => "store",
                Helper::Cache => "cache",
                Helper::Nothing => "none",
                Helper::Other => "other",
            }.into(),
            Self::Text(value) => value.map_or_else(|| "-".into(), |s| hex(s.as_bytes())),
            Self::Web(value) => {
                #[cfg(pruv_llvm)]
                let bytes = value.as_slice();
                #[cfg(not(pruv_llvm))]
                let bytes = value.as_bytes();
                hex(bytes)
            }
            Self::Flag(value) => u8::from(value).to_string(),
        }
    }
}

fn measure(case: &Case, iterations: usize) -> Duration {
    if matches!(case, Case::HostKey(..)) {
        let mut elapsed = Duration::ZERO;
        const BATCH: usize = 64;
        for start in (0..iterations).step_by(BATCH) {
            let users: Vec<_> = (start..iterations.min(start + BATCH)).map(|_| case.user()).collect();
            let clock = Instant::now();
            for user in users {
                drop(black_box(black_box(case).call(black_box(user))));
            }
            elapsed += clock.elapsed();
        }
        return elapsed;
    }
    let clock = Instant::now();
    for _ in 0..iterations {
        drop(black_box(black_box(case).call(None)));
    }
    clock.elapsed()
}

fn main() {
    let mut args = std::env::args().skip(1);
    let cases = io::stdin().lock().lines().map(|line| Case::read(&line.unwrap()));
    match args.next().as_deref() {
        Some("cases") => {
            for case in cases {
                println!("{}", case.call(case.user()).encode());
            }
        }
        Some("perf") => {
            let iterations: usize = args.next().unwrap().parse().unwrap();
            let mut calls = 0;
            let mut elapsed = Duration::ZERO;
            for case in cases {
                elapsed += measure(&case, iterations);
                calls += iterations;
            }
            assert!(calls > 0);
            println!("{:.6}", elapsed.as_secs_f64() * 1e9 / calls as f64);
        }
        _ => panic!("expected cases or perf"),
    }
}
