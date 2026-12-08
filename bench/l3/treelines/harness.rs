#[path = "@HAND@"]
mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"]
mod sol;

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::{self, BufRead};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Meter;
static MEASURE: AtomicBool = AtomicBool::new(false);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() && MEASURE.load(Relaxed) {
            ALLOCS.fetch_add(1, Relaxed);
            PEAK.fetch_max(LIVE.fetch_add(layout.size(), Relaxed) + layout.size(), Relaxed);
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if MEASURE.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
        }
        System.dealloc(ptr, layout);
    }
}
#[global_allocator]
static ALLOCATOR: Meter = Meter;

fn hex(s: &str) -> String {
    if s.is_empty() { return "-".into(); }
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

fn text(tokens: &mut std::str::SplitWhitespace<'_>) -> String {
    let s = tokens.next().unwrap();
    if s == "-" { return String::new(); }
    let bytes = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect();
    String::from_utf8(bytes).unwrap()
}

fn flag(tokens: &mut std::str::SplitWhitespace<'_>) -> bool {
    match tokens.next().unwrap() { "1" => true, "0" => false, _ => panic!("invalid flag") }
}

fn bits(flags: &[bool]) -> String {
    if flags.is_empty() { return "-".into(); }
    flags.iter().map(|&b| if b { '1' } else { '0' }).collect()
}

fn node_key<'a>(frame: &'a str, session: &'a str, doc: u64, generation: u64, id: u64) -> hand::NodeKey<'a> {
    hand::NodeKey {
        frame: (!frame.is_empty()).then_some(hand::FrameKey {
            frame_id: frame, frame_doc: doc, session, target_generation: generation,
        }),
        backend_dom_id: id,
    }
}

#[cfg(not(hand_only))]
mod port {
    use super::{hand, sol};

    #[cfg(llvm)]
    use sol::{pruv_elements::{FieldFacts, Topology}, pruv_owned::PruvOwned};
    #[cfg(not(llvm))]
    use sol::{FieldFacts, Topology};

    fn field(f: &hand::FieldFacts) -> FieldFacts {
        FieldFacts { recorded: f.recorded, protected: f.protected,
            one_time_code: f.one_time_code, inspected: f.inspected }
    }

    #[cfg(llvm)]
    pub fn fields(nodes: &[hand::FieldFacts]) -> impl Fn() -> PruvOwned<bool> {
        let mut input = PruvOwned::with_capacity(nodes.len());
        for f in nodes { input.push(field(f)); }
        move || sol::protected_nodes(&input)
    }

    #[cfg(not(llvm))]
    pub fn fields(nodes: &[hand::FieldFacts]) -> impl Fn() -> Vec<bool> {
        let input: Vec<_> = nodes.iter().map(field).collect();
        move || sol::protected_nodes(&input)
    }

    #[cfg(llvm)]
    fn topology(t: &hand::Topology) -> Topology {
        use sol::pruv_elements::PruvOption;
        Topology { parent: match t.parent { Some(p) => PruvOption::Some(p), None => PruvOption::None } }
    }
    #[cfg(not(llvm))]
    fn topology(t: &hand::Topology) -> Topology {
        Topology { parent: t.parent }
    }

    #[cfg(llvm)]
    fn owned<T, U: sol::pruv_owned::PruvElement>(items: &[T], f: impl Fn(&T) -> U) -> PruvOwned<U> {
        let mut out = PruvOwned::with_capacity(items.len());
        for item in items { out.push(f(item)); }
        out
    }
    #[cfg(not(llvm))]
    fn owned<T, U>(items: &[T], f: impl Fn(&T) -> U) -> Vec<U> {
        items.iter().map(f).collect()
    }

    pub fn ancestors(nodes: &[hand::Topology], protected: &[bool]) -> impl Fn() -> Vec<bool> {
        let (nodes, protected) = (owned(nodes, topology), owned(protected, |&b| b));
        move || sol::contains_field(&nodes, &protected)
    }

    pub fn under(nodes: &[hand::Topology], protected: &[bool], from: usize) -> bool {
        sol::under_protected(&owned(nodes, topology), &owned(protected, |&b| b), from)
    }

    pub fn field_bits(nodes: &[hand::FieldFacts]) -> String {
        super::bits(fields(nodes)().as_slice())
    }

    pub fn roles(role: &str) -> [bool; 4] {
        [sol::date(role), sol::interactive(role), sol::skipped(role), sol::text_input(role)]
    }

    pub fn line<'a>(role: &str, name: &'a str, value: &'a str, parent: &str,
        n: hand::NameFacts, f: hand::LineFacts) -> (hand::LineChoice, &'a str, &'a str)
    {
        let hidden = sol::hide_name(role, sol::NameFacts { hidden: n.hidden, contains_field: n.contains_field,
            equals_value: n.equals_value, from_value: n.from_value, from_contents: n.from_contents });
        let name = sol::clip_name(name, hidden);
        let choice = sol::line_choice(role, name, parent, sol::LineFacts { matching_frame: f.matching_frame,
            ignored: f.ignored, editor: f.editor, drag: f.drag, focus: f.focus, aux_available: f.aux_available });
        let choice = match choice {
            sol::LineChoice::Skip => hand::LineChoice::Skip,
            sol::LineChoice::Show => hand::LineChoice::Show,
            sol::LineChoice::Frame => hand::LineChoice::Frame,
            sol::LineChoice::Editor => hand::LineChoice::Editor,
            sol::LineChoice::Drag => hand::LineChoice::Drag,
            sol::LineChoice::Focus => hand::LineChoice::Focus,
        };
        (choice, name, sol::clip_name(value, n.hidden))
    }
}

fn roles(role: &str, port_mode: bool) -> [bool; 4] {
    #[cfg(not(hand_only))]
    if port_mode { return port::roles(role); }
    [hand::date(role), hand::interactive(role), hand::skipped(role), hand::text_input(role)]
}

fn line<'a>(role: &str, name: &'a str, value: &'a str, parent: &str, n: hand::NameFacts,
    f: hand::LineFacts, port_mode: bool) -> (hand::LineChoice, &'a str, &'a str)
{
    #[cfg(not(hand_only))]
    if port_mode { return port::line(role, name, value, parent, n, f); }
    let hidden = n.hidden;
    let name = hand::clip_name(name, hand::hide_name(role, n));
    (hand::line_choice(role, name, parent, f), name, hand::clip_name(value, hidden))
}

fn run_case(line_in: &str, port_mode: bool) -> String {
    use hand::{FieldFacts, LineChoice, LineFacts, NameFacts, Topology};
    let mut t = line_in.split_whitespace();
    match t.next().unwrap() {
        "R" => bits(&roles(&text(&mut t), port_mode)),
        "L" => {
            let (role, name, value, parent) = (text(&mut t), text(&mut t), text(&mut t), text(&mut t));
            let n = NameFacts { hidden: flag(&mut t), contains_field: flag(&mut t), equals_value: flag(&mut t),
                from_value: flag(&mut t), from_contents: flag(&mut t) };
            let f = LineFacts { matching_frame: flag(&mut t), ignored: flag(&mut t), editor: flag(&mut t),
                drag: flag(&mut t), focus: flag(&mut t), aux_available: flag(&mut t) };
            let (choice, name, value) = line(&role, &name, &value, &parent, n, f, port_mode);
            match choice {
                LineChoice::Skip => "Skip - -".into(),
                LineChoice::Frame => format!("Frame {} -", hex(name)),
                _ => format!("{choice:?} {} {}", hex(name), hex(value)),
            }
        }
        "P" => {
            let n: usize = t.next().unwrap().parse().unwrap();
            let fields: Vec<_> = (0..n).map(|_| FieldFacts { recorded: flag(&mut t), protected: flag(&mut t),
                one_time_code: flag(&mut t), inspected: flag(&mut t) }).collect();
            #[cfg(not(hand_only))]
            if port_mode { return port::field_bits(&fields); }
            bits(&hand::protected_nodes(&fields))
        }
        "K" => {
            assert!(!port_mode, "ref identity is off-gate");
            let mut read = || {
                let frame = text(&mut t);
                let session = text(&mut t);
                let mut count = || t.next().unwrap().parse::<u64>().unwrap();
                (frame, session, count(), count(), count())
            };
            let (a, a_session, a_doc, a_gen, a_id) = read();
            let (b, b_session, b_doc, b_gen, b_id) = read();
            bits(&[node_key(&a, &a_session, a_doc, a_gen, a_id)
                == node_key(&b, &b_session, b_doc, b_gen, b_id)])
        }
        op @ ("A" | "U" | "T") => {
            let n: usize = t.next().unwrap().parse().unwrap();
            let mut nodes = Vec::with_capacity(n);
            let mut protected = Vec::with_capacity(n);
            for i in 0..n {
                let parent = match t.next().unwrap() { "-" => None, s => Some(s.parse::<usize>().unwrap()) };
                if parent.is_some_and(|p| p >= i) { return "Invalid".into(); }
                nodes.push(Topology { parent });
                if op != "T" { protected.push(flag(&mut t)); }
            }
            #[cfg(not(hand_only))]
            if port_mode {
                return match op {
                    "A" => bits(&port::ancestors(&nodes, &protected)()),
                    "U" => bits(&[port::under(&nodes, &protected, t.next().unwrap().parse().unwrap())]),
                    _ => "Valid".into(),
                };
            }
            match op {
                "A" => bits(&hand::contains_field(&nodes, &protected)),
                "U" => bits(&[hand::under_protected(&nodes, &protected, t.next().unwrap().parse().unwrap())]),
                _ => "Valid".into(),
            }
        }
        op => panic!("unknown operation {op}"),
    }
}

fn timed(mut task: impl FnMut(), reps: usize) {
    task();
    MEASURE.store(true, Relaxed);
    let now = Instant::now();
    for _ in 0..reps { task(); }
    let ns = now.elapsed().as_nanos();
    MEASURE.store(false, Relaxed);
    assert_eq!(LIVE.load(Relaxed), 0);
    println!("{} {} {}", ns as f64 / reps as f64, ALLOCS.load(Relaxed) as f64 / reps as f64, PEAK.load(Relaxed));
}

fn perf(cell: &str, port_mode: bool) {
    match cell {
        "protected_nodes L" => {
            let input: Vec<_> = (0..100_000).map(|i| hand::FieldFacts { recorded:i%19==0,
                protected:i%29==0,one_time_code:i%59==0,inspected:i%97==0 }).collect();
            #[cfg(not(hand_only))]
            if port_mode {
                let fields = port::fields(&input);
                return timed(|| { black_box(fields()); }, 80);
            }
            timed(|| { black_box(hand::protected_nodes(black_box(&input))); }, 80);
        }
        "contains_field L" => {
            let input: Vec<_> = (0usize..100_000).map(|i| hand::Topology { parent:i.checked_sub(1) }).collect();
            let mut fields = vec![false;input.len()];
            *fields.last_mut().unwrap() = true;
            #[cfg(not(hand_only))]
            if port_mode {
                let ancestors = port::ancestors(&input, &fields);
                return timed(|| { black_box(ancestors()); }, 80);
            }
            timed(|| { black_box(hand::contains_field(black_box(&input), black_box(&fields))); }, 80);
        }
        "line_choice M" => {
            let name = "한글🧪name".repeat(24);
            timed(|| {
                for i in 0..2000 {
                    let f = hand::LineFacts { matching_frame:true, ignored:false, editor:i%3==0,
                        drag:i%5==0, focus:i%7==0, aux_available:true };
                    let n = hand::NameFacts { hidden:i%23==0, contains_field:i%17==0,
                        equals_value:false, from_value:false, from_contents:i%11==0 };
                    black_box(line(black_box(["textbox","StaticText","generic"][i%3]), black_box(&name),
                        "text", "parent", n, f, port_mode));
                }
            }, 128);
        }
        "role compare tiny" => timed(|| {
            for role in ["Date","textbox","RootWebArea","paragraph"] {
                black_box(roles(black_box(role),port_mode));
            }
        }, 500_000),
        _ => panic!("unknown cell"),
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap();
    let port_mode = args.next().as_deref() == Some("pruv");
    match mode.as_str() {
        "cases" => for input in io::stdin().lock().lines() {
            println!("{}", run_case(&input.unwrap(), port_mode));
        },
        "perf" => perf(&args.next().unwrap(), port_mode),
        _ => panic!("unknown mode"),
    }
}
