#[path = "hand/chatfolder.rs"]
mod hand;
#[cfg(not(hand_only))]
mod sol {
    include!("@SOL@");
}

use std::fs;
#[cfg(not(hand_only))]
use std::{hint::black_box, time::Instant};

#[cfg(all(not(hand_only), not(llvm)))]
type PortInts = Vec<i64>;
#[cfg(llvm)]
type PortInts = sol::pruv_owned::PruvOwned<i64>;

trait IntColumn {
    fn from_vec(values: Vec<i64>) -> Self;
}

impl IntColumn for Vec<i64> {
    fn from_vec(values: Vec<i64>) -> Self { values }
}

#[cfg(llvm)]
impl IntColumn for PortInts {
    fn from_vec(values: Vec<i64>) -> Self { Self::from_slice(&values) }
}

struct Wire<'a>(std::str::SplitWhitespace<'a>);

impl Wire<'_> {
    fn int(&mut self) -> i64 {
        self.0.next().unwrap().parse().unwrap()
    }

    fn text(&mut self) -> String {
        let hex = self.0.next().unwrap();
        if hex == "-" {
            return String::new();
        }
        let bytes = (0..hex.len()).step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect();
        String::from_utf8(bytes).unwrap()
    }

    fn strings(&mut self) -> Vec<String> {
        (0..self.int()).map(|_| self.text()).collect()
    }

    fn ints<T: IntColumn>(&mut self) -> T {
        T::from_vec((0..self.int()).map(|_| self.int()).collect())
    }
}

macro_rules! dispatch {
    ($lane:ident, $wire:ident, $ints:ty) => {
        match $wire.0.next().unwrap() {
            "order" => format!("{:?}", $lane::candidate_order(&$wire.strings(), &$wire.strings()).as_slice()),
            "pick" => $lane::folder_pick(&$wire.strings(), &$wire.text()).to_string(),
            "flags" => format!("{:?}", $lane::candidate_flags(
                &$wire.ints::<$ints>(), &$wire.ints::<$ints>(), &$wire.ints::<$ints>()).as_slice()),
            "pipeline" => {
                let order = $lane::candidate_order(&$wire.strings(), &$wire.strings());
                let paths = $wire.strings();
                let projects = $wire.strings();
                let flags = $wire.ints::<$ints>();
                let folders: Vec<_> = projects.iter().map(|p| $lane::folder_pick(&paths, p)).collect();
                let encoded_folders = <$ints as IntColumn>::from_vec(folders.clone());
                let kept = $lane::candidate_flags(&order, &encoded_folders, &flags);
                let rows: Vec<_> = kept.as_slice().iter().map(|&i| [i, folders[i as usize]]).collect();
                format!("{rows:?}")
            }
            op => panic!("unknown case: {op}"),
        }
    };
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        perf(args[2].parse().unwrap());
        return;
    }
    for line in fs::read_to_string(&args[2]).unwrap().lines() {
        let mut wire = Wire(line.split_whitespace());
        let got = if args[1] == "hand" {
            dispatch!(hand, wire, Vec<i64>)
        } else {
            #[cfg(not(hand_only))]
            { dispatch!(sol, wire, PortInts) }
            #[cfg(hand_only)]
            panic!("Pruv backend unavailable");
        };
        assert!(wire.0.next().is_some());
        assert!(wire.0.next().is_none());
        println!("{got}");
    }
}

#[cfg(not(hand_only))]
fn smoke(cell: &str, rounds: usize, calls: usize, hand: impl Fn(usize), pruv: impl Fn(usize)) {
    hand(0);
    pruv(0);
    let mut samples = [Vec::new(), Vec::new()];
    let lanes: [&dyn Fn(usize); 2] = [&hand, &pruv];
    for round in 0..rounds {
        for offset in 0..2 {
            let lane = (round + offset) % 2;
            let start = Instant::now();
            for i in 0..calls {
                lanes[lane](i);
            }
            samples[lane].push(start.elapsed().as_nanos());
        }
    }
    for sample in &mut samples {
        sample.sort_unstable();
    }
    let [hand, pruv] = samples.map(|sample| sample[rounds / 2]);
    println!(
        "smoke, loaded {cell}: hand {hand} ns, Pruv {pruv} ns, {:.3}x",
        pruv as f64 / hand as f64
    );
}

#[cfg(not(hand_only))]
fn perf(rounds: usize) {
    let tables: Vec<_> = (0..100_000).map(|table| {
        let created: Vec<_> = (0..12).map(|i| {
            let sec = (table + 7 * i) % 11;
            format!("2026-12-06T00:00:{sec:02}.000Z")
        }).collect();
        let ids: Vec<_> = (0..12).map(|i| format!("{i:02x}{table:05x}")).collect();
        (created, ids)
    }).collect();
    let paths: Vec<_> = (0..4096).map(|i| format!("/history/{i:04}/folder")).collect();
    let path = paths.last().unwrap();
    let order = vec![2, 0, 1];
    let folders = vec![0, -1, 2];
    let flags = vec![1, 1, 0];
    let port_order = PortInts::from_vec(order.clone());
    let port_folders = PortInts::from_vec(folders.clone());
    let port_flags = PortInts::from_vec(flags.clone());
    macro_rules! cell {
        ($label:literal, $calls:literal, |$lane:ident, $i:ident| $body:expr) => {{
            smoke($label, rounds, $calls,
                |$i| { use crate::hand as $lane; black_box($body); },
                |$i| { use crate::sol as $lane; black_box($body); });
        }};
    }
    cell!("candidate_order M", 100_000, |lane, i| {
        let (created, ids) = black_box(&tables[i]);
        lane::candidate_order(created, ids)
    });
    cell!("folder_pick L", 1000, |lane, _i| lane::folder_pick(black_box(&paths), black_box(path)));
    smoke("candidate_flags tiny", rounds, 100_000,
        |_| { black_box(hand::candidate_flags(black_box(&order), black_box(&folders), black_box(&flags))); },
        |_| { black_box(sol::candidate_flags(black_box(&port_order), black_box(&port_folders), black_box(&port_flags))); });
}
