#[path = "@HAND@"]
mod hand;
#[path = "@SOLUTION@"]
mod solution;

use std::hint::black_box;
use std::io::{self, BufRead, Write};
use std::time::Instant;

#[derive(Clone, Copy)]
struct Input([f64; 4]);

fn parse(line: &str) -> Input {
    let mut words = line.split_whitespace();
    let fields = std::array::from_fn(|_| {
        f64::from_bits(u64::from_str_radix(words.next().unwrap(), 16).unwrap())
    });
    assert!(words.next().is_none());
    assert!(fields.iter().all(|x| (0.0..=1.0).contains(x)));
    Input(fields)
}

macro_rules! invoke {
    ($lane:ident, $function:expr, $input:expr) => {{
        let Input([sx, sy, ex, ey]) = $input;
        $function($lane::Point { x: sx, y: sy }, $lane::Point { x: ex, y: ey })
    }};
}

fn case_output(input: Input, mut output: impl Write) -> io::Result<()> {
    let hand = invoke!(hand, hand::drag_rect, input);
    let solution = invoke!(solution, solution::drag_rect, input);
    writeln!(
        output,
        "{:016x} {:016x} {:016x} {:016x}\t{:016x} {:016x} {:016x} {:016x}",
        hand.x.to_bits(), hand.y.to_bits(), hand.width.to_bits(), hand.height.to_bits(),
        solution.x.to_bits(), solution.y.to_bits(), solution.width.to_bits(), solution.height.to_bits(),
    )
}

fn entry_control(start: hand::Point, end: hand::Point) -> hand::Rect {
    hand::Rect { x: start.x, y: start.y, width: end.x, height: end.y }
}

macro_rules! sample {
    ($lane:ident, $function:expr, $inputs:expr, $passes:expr) => {{
        let function = black_box($function as fn($lane::Point, $lane::Point) -> $lane::Rect);
        for _ in 0..$passes {
            for &input in $inputs {
                let rect = invoke!($lane, function, black_box(input));
                black_box((rect.x, rect.y, rect.width, rect.height));
            }
        }
    }};
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() == 1 {
        let mut output = io::BufWriter::new(io::stdout().lock());
        for line in io::stdin().lock().lines() {
            case_output(parse(&line?), &mut output)?;
        }
        return output.flush();
    }
    let input_file = io::BufReader::new(std::fs::File::open(&args[2])?);
    let inputs = input_file.lines().map(|line| line.map(|line| parse(&line)))
        .collect::<Result<Vec<_>, _>>()?;
    let passes: usize = args[3].parse().unwrap();
    let before = memory::snapshot();
    let started = Instant::now();
    match args[1].as_str() {
        "hand" => sample!(hand, hand::drag_rect, &inputs, passes),
        "port" => sample!(solution, solution::drag_rect, &inputs, passes),
        "entry-control" => sample!(hand, entry_control, &inputs, passes),
        lane => panic!("unknown lane {lane}"),
    }
    let elapsed = started.elapsed().as_nanos();
    let (allocs, heap) = memory::delta(before);
    println!("{elapsed} {allocs} {heap}");
    Ok(())
}

mod memory {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    struct Counting;
    static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
    static LIVE: AtomicUsize = AtomicUsize::new(0);
    static PEAK: AtomicUsize = AtomicUsize::new(0);

    fn record(bytes: usize) {
        ALLOCATIONS.fetch_add(1, Relaxed);
        let live = LIVE.fetch_add(bytes, Relaxed) + bytes;
        PEAK.fetch_max(live, Relaxed);
    }

    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let ptr = System.alloc(layout);
            if !ptr.is_null() {
                record(layout.size());
            }
            ptr
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            LIVE.fetch_sub(layout.size(), Relaxed);
            System.dealloc(ptr, layout);
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            let new_ptr = System.realloc(ptr, layout, size);
            if !new_ptr.is_null() {
                LIVE.fetch_sub(layout.size(), Relaxed);
                record(size);
            }
            new_ptr
        }
    }

    #[global_allocator]
    static ALLOCATOR: Counting = Counting;

    pub fn snapshot() -> (usize, usize) {
        let live = LIVE.load(Relaxed);
        PEAK.store(live, Relaxed);
        (ALLOCATIONS.load(Relaxed), live)
    }

    pub fn delta((allocations, live): (usize, usize)) -> (usize, usize) {
        (ALLOCATIONS.load(Relaxed) - allocations, PEAK.load(Relaxed) - live)
    }
}
