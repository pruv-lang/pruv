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

    struct CountingAllocator;

    unsafe impl GlobalAlloc for CountingAllocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            unsafe { System.alloc(layout) }
        }
        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            unsafe { System.alloc_zeroed(layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            unsafe { System.realloc(ptr, layout, size) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
    }

    #[global_allocator]
    static ALLOCATOR: CountingAllocator = CountingAllocator;

    pub fn reset() { CALLS.store(0, Relaxed); }
    pub fn calls() -> usize { CALLS.load(Relaxed) }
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
    fn code(&mut self) -> Option<i64> {
        let present = self.boolean();
        let value = self.int();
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
fn port_number(value: Option<i64>) -> String { value.map_or("N".into(), |n| n.to_string()) }
fn flags(a: bool, b: bool, c: bool) -> String { format!("{}{}{}", a as u8, b as u8, c as u8) }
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
impl Encoded for &str {
    fn as_text(&self) -> &str { self }
}
#[cfg(llvm)]
impl Encoded for sol::pruv_owned::PruvOwned<u8> {
    // Timed code must not pay a UTF-8 scan on this lane only; the hand lane's String is not scanned and cases compare against hand output.
    fn as_text(&self) -> &str { unsafe { std::str::from_utf8_unchecked(self.as_slice()) } }
}
#[cfg(llvm)]
use sol::pruv_elements as port;
#[cfg(not(llvm))]
use sol as port;

#[cfg(llvm)]
fn own(text: String) -> sol::pruv_owned::PruvOwned<u8> { sol::pruv_owned::PruvOwned::from_str(&text) }
#[cfg(not(llvm))]
fn own(text: String) -> String { text }
#[cfg(llvm)]
fn records<T: sol::pruv_owned::PruvElement>(rows: Vec<T>) -> sol::pruv_owned::PruvOwned<T> {
    let mut result = sol::pruv_owned::PruvOwned::with_capacity(rows.len());
    for row in rows { result.push(row); }
    result
}
#[cfg(not(llvm))]
fn records<T>(rows: Vec<T>) -> Vec<T> { rows }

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
    ($lane:ident, $types:ident, $fields:ident, $own:ident, $records:ident) => { |line: &str| -> Task {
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
                timed!($lane::parse_ssh_route(black_box(&text)), |r: $types::RouteOut| {
                    if r.found { format!("{} {} {}", hex(&r.user), hex(&r.host), r.port) } else { "N".into() }
                })
            }
            "link" => {
                let routes = p.list(Packet::text);
                let (sp, tp, key) = (p.text(), p.text(), p.text());
                Box::new(move |render| {
                    let rows = black_box($lane::parse_ssh_link(black_box(&routes)));
                    if !render { return String::new(); }
                    let routes = rows.as_slice().iter().map(|row| format!("{} {} {}",
                        row.user.encoded(), row.host.encoded(), row.port)).collect::<Vec<_>>().join(";");
                    format!("{routes}|{}|{}|{}", port_number($lane::parse_port(&sp)),
                        port_number($lane::parse_port(&tp)), maybe($lane::link_host_key(&key)))
                })
            }
            "pairs" => {
                let routes = $records(p.list(|p| $fields::LinkRoute { user: $own(p.text()), host: $own(p.text()), port: p.int() }));
                let (key, external, tailscale) = (p.text(), p.code(), p.code());
                Box::new(move |_| {
                    let pairs = $lane::build_ssh_link_pairs(&routes, &key, external, tailscale);
                    let rendered = pairs.as_slice().iter().map(|pair| {
                        let value = pair.value.as_text();
                        match pair.kind {
                            $fields::PairKind::Route => format!("s={}", uri(value)),
                            $fields::PairKind::Key => format!("k={}", uri(value)),
                            $fields::PairKind::External => format!("sp={value}"),
                            $fields::PairKind::Tailscale => format!("tp={value}"),
                        }
                    }).collect::<Vec<_>>();
                    vector(&rendered)
                })
            }
            "quote" => {
                let path = p.text();
                timed!($lane::quote_option_path(black_box(&path)), maybe)
            }
            "tunnel" => {
                let (user, host, identity, known) = (p.text(), p.text(), p.text(), p.text());
                let ports = $types::Ports { port: p.int(), batch: p.boolean(), password: p.boolean(),
                    local_port: p.int(), remote_port: p.int(), tailscale_port: p.code() };
                Box::new(move |render| {
                    let args = black_box($lane::build_tunnel_args(black_box(&user), &host, &identity, &known, ports));
                    if !render { return String::new(); }
                    let verdict = $lane::tunnel_verdict(&user, &host, &identity, &known, ports);
                    format!("{}|{}", variant!(verdict, $types, ArgsVerdict, Good, Invalid, Forbidden), vector(&args))
                })
            }
            "command" => {
                let (user, host, identity, known) = (p.text(), p.text(), p.text(), p.text());
                let (port, batch, password, cmd) = (p.int(), p.boolean(), p.boolean(), p.text());
                timed!($lane::build_command_args(black_box(&user), &host, &identity, &known, port, batch, password, &cmd),
                    |args: Vec<String>| vector(&args))
            }
            "exit" => {
                let win = p.boolean();
                timed!($lane::exit_command_for(black_box(win)), |value| Encoded::encoded(&value))
            }
            "sanitize" => {
                let text = p.text();
                timed!($lane::sanitize_device_name(black_box(&text)), |value| Encoded::encoded(&value))
            }
            "authorize" => {
                let (key, id, name, port, win) = (p.text(), p.text(), p.text(), p.int(), p.boolean());
                timed!($lane::build_authorized_key_line(black_box(&key), &id, &name, port, win), maybe)
            }
            "split" => {
                let text = p.text();
                timed!($lane::split_outside_quotes(black_box(&text)), |value: Vec<String>| vector(&value))
            }
            "keys" => {
                let text = p.text();
                Box::new(move |render| {
                    let rows = black_box($lane::parse_authorized_key_lines(black_box(&text)));
                    if !render { return String::new(); }
                    rows.as_slice().iter().map(|row| format!("{} {} {} {}", row.id.encoded(), row.name.encoded(),
                        variant!(&row.key_type, $fields, KeyType, Ed25519, Ecdsa, Rsa), row.fingerprint_input.encoded()))
                        .collect::<Vec<_>>().join(";")
                })
            }
            "removed" => {
                let (text, id) = (p.text(), p.text());
                timed!($lane::removed_text(black_box(&text), &id), |value| {
                    format!("{} {}", Encoded::encoded(&value), $lane::removed_count(&text, &id))
                })
            }
            "active" => {
                let text = p.text();
                timed!($lane::parse_systemctl_is_active(black_box(&text)),
                    |value| variant!(value, $types, OsState, On, Off, Unknown).into())
            }
            "units" => {
                let text = p.text();
                timed!($lane::parse_systemd_units(black_box(&text)),
                    |value: $types::Units| flags(value.ssh_socket, value.ssh_service, value.sshd_service))
            }
            "launch" => {
                let status = p.code();
                timed!($lane::parse_launchctl(black_box(status)),
                    |value| variant!(value, $types, OsState, On, Off, Unknown).into())
            }
            "failure" => {
                let text = p.text();
                timed!($lane::classify_ssh_failure(black_box(&text)),
                    |value| variant!(value, $types, Failure, Auth, HostKey, Refused, Timeout, Forward, Negotiate, Other).into())
            }
            "firewall" => {
                let conns = $records(p.list(|p| $fields::Conn { internet: p.boolean(), category: $own(p.text()) }));
                let (on, profile) = (p.boolean(), p.text());
                let fw = $records(p.list(|p| $fields::FwProfile { name: $own(p.text()), enabled_false: p.boolean() }));
                let (error, unread) = (p.boolean(), p.boolean());
                Box::new(move |_| {
                    let kinds = $lane::firewall_kinds(&conns);
                    let blocked = $lane::firewall_blocked(kinds, on, &profile, &fw);
                    let verdict = $lane::firewall_verdict(kinds, blocked, error, unread);
                    let names = match verdict {
                        $types::Fw::Blocked => flags(blocked.public, blocked.private, blocked.domain),
                        _ => "000".into(),
                    };
                    format!("{} {names}", variant!(verdict, $types, Fw, Good, Blocked, Unknown))
                })
            }
            _ => panic!("unknown case {kind}"),
        }
    }};
}

fn identity<T>(value: T) -> T { value }

fn task(line: &str, use_port: bool) -> Task {
    if use_port { lane!(sol, sol, port, own, records)(line) }
    else { lane!(hand, hand, hand, identity, identity)(line) }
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
        allocations::reset();
        for i in 0..calls { black_box(tasks[i % count](false)); }
        #[cfg(count_allocations)]
        let allocations = allocations::calls();
        println!("{}", start.elapsed().as_nanos());
                #[cfg(target_os = "macos")]
        println!("{}", peak_rss());
        #[cfg(count_allocations)]
        println!("{allocations}");
    }
}
