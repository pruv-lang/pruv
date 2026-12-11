#[path = "@HAND@"]
mod hand;
#[path = "@SOL@"]
mod sol;

use std::fmt::Write;
use std::hint::black_box;
use std::time::Instant;


#[cfg(count_allocations)]
mod allocations {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    static CALLS: AtomicUsize = AtomicUsize::new(0);
    static LIVE: AtomicUsize = AtomicUsize::new(0);
    static PEAK: AtomicUsize = AtomicUsize::new(0);

    struct CountingAllocator;

    fn grow(size: usize) {
        PEAK.fetch_max(LIVE.fetch_add(size, Relaxed) + size, Relaxed);
    }

    unsafe impl GlobalAlloc for CountingAllocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            grow(layout.size());
            unsafe { System.alloc(layout) }
        }
        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            grow(layout.size());
            unsafe { System.alloc_zeroed(layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            LIVE.fetch_sub(layout.size(), Relaxed);
            grow(size);
            unsafe { System.realloc(ptr, layout, size) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            LIVE.fetch_sub(layout.size(), Relaxed);
            unsafe { System.dealloc(ptr, layout) }
        }
    }

    #[global_allocator]
    static ALLOCATOR: CountingAllocator = CountingAllocator;

    // peak is the heap high-water mark above what was live at reset (the parsed cases)
    pub fn reset() -> usize {
        CALLS.store(0, Relaxed);
        let live = LIVE.load(Relaxed);
        PEAK.store(live, Relaxed);
        live
    }
    pub fn calls() -> usize { CALLS.load(Relaxed) }
    pub fn peak(base: usize) -> usize { PEAK.load(Relaxed) - base }
}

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

    fn int(&mut self) -> i64 { self.word().parse().unwrap() }
    // a presence bit, then the value (always written)
    fn code(&mut self) -> Option<i64> {
        let present = self.boolean();
        let value = self.int();
        present.then_some(value)
    }
    fn option_text(&mut self) -> Option<String> {
        let present = self.boolean();
        let value = self.text();
        present.then_some(value)
    }
    fn list<T>(&mut self, read: impl Fn(&mut Self) -> T) -> Vec<T> {
        (0..self.number()).map(|_| read(self)).collect()
    }
}

fn hex(text: &str) -> String { encode(text.as_bytes()) }
fn vector(rows: &[String]) -> String { rows.iter().map(|s| hex(s)).collect::<Vec<_>>().join(" ") }
fn maybe(value: Option<String>) -> String {
    value.map_or("N".into(), |s| format!("+{}", hex(&s)))
}
fn port_number(value: Option<usize>) -> String { value.map_or("N".into(), |n| n.to_string()) }
fn uri(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            write!(out, "%{byte:02X}").unwrap();
        }
    }
    out
}
trait Encoded {
    fn as_text(&self) -> &str;
    fn encoded(&self) -> String { hex(self.as_text()) }
}
impl Encoded for String {
    fn as_text(&self) -> &str { self }
}
#[cfg(llvm)]
impl Encoded for sol::pruv_owned::PruvText {
    // Timed code must not pay a UTF-8 scan on this lane only; the hand lane's String is not scanned and cases compare against hand output.
    fn as_text(&self) -> &str { unsafe { std::str::from_utf8_unchecked(self.as_slice()) } }
}

// the one shape that differs: hand returns Result, the port SshArgs (LMAPPLAN210-G1)
fn hand_args(result: Result<Vec<String>, hand::ArgsError>) -> (&'static str, Vec<String>) {
    match result {
        Ok(args) => ("Good", args),
        Err(hand::ArgsError::InvalidInput) => ("Invalid", Vec::new()),
        Err(hand::ArgsError::ForbiddenRemotePort) => ("Forbidden", Vec::new()),
    }
}
fn port_args(result: sol::SshArgs) -> (&'static str, Vec<String>) {
    let verdict = match result.error {
        None => "Good",
        Some(sol::ArgsError::InvalidInput) => "Invalid",
        Some(sol::ArgsError::ForbiddenRemotePort) => "Forbidden",
    };
    (verdict, result.args)
}

macro_rules! variant {
    ($value:expr, $module:ident, $kind:ident, $($name:ident),+) => {
        match $value { $($module::$kind::$name => stringify!($name)),+ }
    };
}

type Task = Box<dyn Fn(bool) -> String>;

macro_rules! timed {
    ($invoke:expr, $format:expr) => {{
        Box::new(move |render| {
            let result = black_box($invoke);
            if render { ($format)(result) } else { String::new() }
        }) as Task
    }};
}

macro_rules! lane {
    ($lane:ident, $args:ident) => { |line: &str| -> Task {
        let mut p = Packet(line.split_whitespace());
        let kind = p.word();
        match kind {
            "user" | "device" => {
                let text = p.text();
                let check = if kind == "user" { $lane::is_valid_ssh_user } else { $lane::is_valid_device_id };
                timed!(check(black_box(&text)), |value| (value as u8).to_string())
            }
            "port" => {
                let text = p.text();
                timed!($lane::parse_port(black_box(&text)), port_number)
            }
            "format" => {
                let (user, host, port) = (p.text(), p.text(), p.int());
                timed!($lane::format_ssh_route(black_box(&user), &host, port), maybe)
            }
            "route" => {
                let text = p.text();
                timed!($lane::parse_ssh_route(black_box(&text)), |r: Option<$lane::SshRoute>| {
                    r.map_or("N".into(), |r| format!("{} {} {}", hex(&r.user), hex(&r.host), r.port))
                })
            }
            "link" => {
                let routes = p.list(Packet::text);
                let (sp, tp, key) = (p.option_text(), p.option_text(), p.option_text());
                timed!($lane::parse_ssh_link(black_box(&routes), &key, &sp, &tp), |link: $lane::SshLink| {
                    let routes = link.routes.iter().map(|row| format!("{} {} {}",
                        hex(&row.user), hex(&row.host), row.port)).collect::<Vec<_>>().join(";");
                    format!("{routes}|{}|{}|{}", port_number(link.external_port), port_number(link.tailscale_port),
                        maybe(link.host_key.map(|k| k.line)))
                })
            }
            "pairs" => {
                let routes = p.list(|p| $lane::LinkRoute { user: p.text(), host: p.text(), port: p.int() });
                let (key, external, tailscale) = (p.option_text(), p.code(), p.code());
                timed!($lane::build_ssh_link_pairs(black_box(&routes), &key, external, tailscale), |pairs: Vec<$lane::LinkPair>| {
                    let rendered = pairs.iter().map(|pair| {
                        match pair.kind {
                            $lane::PairKind::Route => format!("s={}", uri(&pair.value)),
                            $lane::PairKind::Key => format!("k={}", uri(&pair.value)),
                            $lane::PairKind::External => format!("sp={}", pair.value),
                            $lane::PairKind::Tailscale => format!("tp={}", pair.value),
                        }
                    }).collect::<Vec<_>>();
                    vector(&rendered)
                })
            }
            "quote" => {
                let path = p.text();
                timed!($lane::quote_option_path(black_box(&path)), maybe)
            }
            "tunnel" | "command" => {
                let (user, host, identity_file, known_hosts_file) = (p.text(), p.text(), p.text(), p.text());
                let input = $lane::ConnectInput { user, host, identity_file, known_hosts_file,
                    port: p.int(), batch_mode: p.boolean(), password_auth: p.boolean() };
                if kind == "tunnel" {
                    let (local, remote, tailscale) = (p.int(), p.int(), p.code());
                    timed!($lane::build_tunnel_args(black_box(&input), local, remote, tailscale), |result| {
                        let (verdict, args) = $args(result);
                        format!("{verdict}|{}", vector(&args))
                    })
                } else {
                    let command = p.text();
                    timed!($lane::build_command_args(black_box(&input), &command), |result| vector(&$args(result).1))
                }
            }
            "exit" => {
                let platform = if p.boolean() { $lane::Platform::Win32 } else { $lane::Platform::Posix };
                let win = matches!(platform, $lane::Platform::Win32);
                timed!($lane::exit_command_for(if black_box(win) { $lane::Platform::Win32 } else { $lane::Platform::Posix }),
                    |value| Encoded::encoded(&value))
            }
            "sanitize" => {
                let text = p.text();
                timed!($lane::sanitize_device_name(black_box(&text)), |value| Encoded::encoded(&value))
            }
            "authorize" => {
                let (key, id, name, port, win) = (p.text(), p.text(), p.text(), p.int(), p.boolean());
                timed!($lane::build_authorized_key_line(black_box(&key), &id, &name, port,
                    if win { $lane::Platform::Win32 } else { $lane::Platform::Posix }), maybe)
            }
            "split" => {
                let text = p.text();
                timed!($lane::split_outside_quotes(black_box(&text)), |value: Vec<String>| vector(&value))
            }
            "keys" => {
                let text = p.text();
                timed!($lane::parse_authorized_key_lines(black_box(&text)), |rows: Vec<$lane::KeyEntry>| {
                    rows.iter().map(|row| format!("{} {} {} {}", hex(&row.id), hex(&row.name),
                        variant!(&row.key_type, $lane, KeyType, Ed25519, Ecdsa, Rsa), hex(&row.fingerprint_input)))
                        .collect::<Vec<_>>().join(";")
                })
            }
            "removed" => {
                let (text, id) = (p.text(), p.text());
                timed!($lane::remove_authorized_key_lines(black_box(&text), &id), |value: $lane::Removed| {
                    format!("{} {}", hex(&value.text), value.removed)
                })
            }
            "active" => {
                let text = p.text();
                timed!($lane::parse_systemctl_is_active(black_box(&text)),
                    |value| variant!(value, $lane, OsState, On, Off, Missing, Unknown).into())
            }
            "units" => {
                let text = p.text();
                timed!($lane::parse_systemd_units(black_box(&text)), |value: Vec<$lane::SshUnit>| {
                    value.iter().map(|unit| variant!(unit, $lane, SshUnit, Socket, Service, Sshd))
                        .collect::<Vec<_>>().join(",")
                })
            }
            "launch" => {
                let status = p.code();
                timed!($lane::parse_launchctl(black_box(status)),
                    |value| variant!(value, $lane, OsState, On, Off, Missing, Unknown).into())
            }
            "failure" => {
                let text = p.text();
                timed!($lane::classify_ssh_failure(black_box(&text)),
                    |value| variant!(value, $lane, Failure, Auth, HostKey, Refused, Timeout, Forward, Negotiate, Other).into())
            }
            "firewall" => {
                let conns = p.list(|p| $lane::Conn { internet: p.boolean(), category: p.text() });
                let (present, on, profile) = (p.boolean(), p.boolean(), p.text());
                let rule = present.then(|| $lane::Rule { on, profile });
                let read = p.boolean();
                let list = p.list(|p| $lane::FwProfile { name: p.text(), enabled_false: p.boolean() });
                let profiles = read.then_some(list);
                let error = p.boolean();
                timed!($lane::judge_firewall(black_box(&conns), &rule, &profiles, error), |value: $lane::FirewallJudgement| {
                    let names = value.blocked.iter().map(|kind| variant!(kind, $lane, NetKind, Public, Private, Domain))
                        .collect::<Vec<_>>().join(",");
                    format!("{} {names}", variant!(value.firewall, $lane, Fw, Good, Blocked, Unknown))
                })
            }
            _ => panic!("unknown case {kind}"),
        }
    }};
}

fn task(line: &str, use_port: bool) -> Task {
    if use_port { lane!(sol, port_args)(line) }
    else { lane!(hand, hand_args)(line) }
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
        #[cfg(count_allocations)]
        let base = allocations::reset();
        for i in 0..calls { black_box(tasks[i % count](false)); }
        #[cfg(count_allocations)]
        let (allocations, peak) = (allocations::calls(), allocations::peak(base));
        println!("{}", start.elapsed().as_nanos());
        #[cfg(target_os = "macos")]
        println!("{}", peak_rss());
        #[cfg(count_allocations)]
        println!("{allocations}\n{peak}");
    }
}
