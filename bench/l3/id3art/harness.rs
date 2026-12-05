#![allow(unused_assignments)]
#[path = "@HAND@"] mod hand;
#[cfg(not(hand_only))]
#[path = "@SOL@"] mod sol;

use std::fmt::Write;

fn bytes(word: &str) -> Vec<u8> {
    if word == "-" { return Vec::new(); }
    let (size, hex) = if let Some(padded) = word.strip_prefix('@') {
        let (size, hex) = padded.split_once(':').unwrap();
        (size.parse().unwrap(), hex)
    } else {
        (word.len() / 2, word)
    };
    let mut out = vec![0; size];
    for (index, byte) in out.iter_mut().take(hex.len() / 2).enumerate() {
        *byte = u8::from_str_radix(&hex[2 * index..2 * index + 2], 16).unwrap();
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() { return "-".into(); }
    let mut out = String::with_capacity(bytes.len() * 2);
    for value in bytes { write!(out, "{value:02x}").unwrap(); }
    out
}

fn nums(rows: &[i64]) -> String {
    if rows.is_empty() { return "-".into(); }
    rows.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

fn number(word: &str) -> i64 { word.parse().unwrap() }

macro_rules! case_runner {
    ($name:ident, $kernel:ident) => {
        fn $name(line: &str) -> String {
            let fields: Vec<_> = line.split_ascii_whitespace().collect();
            let picture = |status, kind, start, len| nums(&[status, kind, start, len]);
            match fields[0] {
                "sync" => $kernel::syncsafe(&bytes(fields[1]), number(fields[2]) as _).to_string(),
                "resync" => hex($kernel::resync(&bytes(fields[1])).as_slice()),
                "picture" => {
                    let p = $kernel::picture_frame(&bytes(fields[2]), number(fields[1]) as _);
                    picture(p.status, p.kind, p.start, p.len)
                }
                "id3" => {
                    let tag = bytes(fields[1]);
                    let (rows, arena) = $kernel::id3_pictures(&tag);
                    let best = $kernel::best_picture(&rows.as_slice()[1..], &tag, arena.as_slice());
                    format!("{}/{}/{}", nums(rows.as_slice()), hex(arena.as_slice()), best)
                }
                "box" => {
                    let r = $kernel::next_box(&bytes(fields[1]), number(fields[2]) as _,
                        number(fields[3]) as _, number(fields[4]) as _);
                    nums(&[r.start, r.end])
                }
                "covr" => {
                    let data = bytes(fields[1]);
                    let rows = $kernel::covr_pictures(&data);
                    format!("{}/{}", nums(rows.as_slice()), $kernel::best_picture(rows.as_slice(), &data, &[]))
                }
                "flac" => {
                    let p = $kernel::flac_picture(&bytes(fields[1]));
                    picture(p.status, p.kind, p.start, p.len)
                }
                "best" => {
                    let rows: Vec<i64> = if fields[1] == "-" { Vec::new() }
                        else { fields[1].split(',').map(number).collect() };
                    $kernel::best_picture(&rows, &bytes(fields[2]), &bytes(fields[3])).to_string()
                }
                "dispatch" => {
                    let head = bytes(fields[1]);
                    let probe = bytes(fields[2]);
                    let length = $kernel::tag_length(&head);
                    let after = $kernel::tag_after(&head, length);
                    nums(&[$kernel::is_id3(&head) as i64, length as i64,
                        $kernel::tag_allowed(length) as i64, after as i64, $kernel::is_flac(&probe) as i64,
                        $kernel::is_mp4(&head, after) as i64, $kernel::is_mp4(&head, 0) as i64])
                }
                op => panic!("unknown case {op}"),
            }
        }
    };
}
case_runner!(hand_case, hand);
#[cfg(not(hand_only))]
case_runner!(pruv_case, sol);

#[cfg(not(hand_only))]
mod smoke {
    use super::*;
    use std::hint::black_box;
    use std::time::Instant;
    const CELLS: [&str; 4] = ["resync L", "id3_pictures M", "box walk M", "best_picture M"];

    struct Inputs {
        bytes: Vec<u8>,
        tag: Vec<u8>,
        boxes: Vec<u8>,
        rows: Vec<i64>,
        image: [u8; 8],
    }
    impl Inputs {
        fn new() -> Self {
            let bytes = [255, 0, 62, 17, 255, 224, 0, 81].repeat(1 << 19);
            let mut tag = b"ID3\x04\0\0\0\0\x40\0".to_vec();
            for _ in 0..128 {
                tag.extend(b"APIC\0\0\0\x36\0\x02\0image/jpeg\0\x03\0\xff\0\xd8\xff");
                tag.extend([10; 36]);
            }
            let mut boxes = b"\0\0\0\x08free".repeat(2048);
            boxes.extend(b"\0\0\0\x08covr");
            let mut rows = [3, 0, 1, 7].repeat(1023);
            rows.extend([3, 0, 0, 8]);
            Self { bytes, tag, boxes, rows, image: [255, 216, 255, 0, 0, 0, 0, 0] }
        }
    }

    fn checksum<T: Copy + Into<i64>>(values: &[T]) -> u64 {
        values.iter().fold(0u64, |sum, &value| mix(sum, value.into() as u64))
    }

    fn mix(sum: u64, value: u64) -> u64 {
        sum.wrapping_mul(1099511628211) ^ value
    }

    macro_rules! time_cell {
        ($name:ident, $kernel:ident) => {
            fn $name(cell: usize, inputs: &Inputs) -> (f64, u64) {
                let start = Instant::now();
                let (elapsed, sum) = match cell {
                    0 => {
                        let out = black_box($kernel::resync(black_box(&inputs.bytes)));
                        (start.elapsed(), checksum(out.as_slice()))
                    }
                    1 => {
                        let mut elapsed = std::time::Duration::ZERO;
                        let mut sum = 0u64;
                        for _ in 0..128 {
                            let start = Instant::now();
                            let (rows, arena) = black_box($kernel::id3_pictures(black_box(&inputs.tag)));
                            elapsed += start.elapsed();
                            sum = mix(mix(sum, checksum(rows.as_slice())), checksum(arena.as_slice()));
                        }
                        (elapsed, sum)
                    }
                    2 => {
                        let mut sum = 0u64;
                        for _ in 0..256 {
                            let range = $kernel::next_box(black_box(&inputs.boxes), 0,
                                inputs.boxes.len() as _, 1668249202);
                            sum = mix(mix(sum, range.start as u64), range.end as u64);
                        }
                        (start.elapsed(), sum)
                    }
                    3 => {
                        let mut sum = 0u64;
                        for _ in 0..512 {
                            let value = $kernel::best_picture(black_box(&inputs.rows), black_box(&inputs.image), &[]);
                            sum = mix(sum, black_box(value as u64));
                        }
                        (start.elapsed(), sum)
                    }
                    _ => unreachable!(),
                };
                (elapsed.as_secs_f64() * 1000.0, sum)
            }
        };
    }
    time_cell!(hand_time, hand);
    time_cell!(pruv_time, sol);

    pub fn run(rounds: usize) {
        let inputs = Inputs::new();
        for (cell, label) in CELLS.iter().enumerate() {
            let mut ratios = Vec::new();
            let mut sum = 0;
            for round in 0..rounds {
                let ((hand, a), (pruv, b)) = if round % 2 == 0 {
                    (hand_time(cell, &inputs), pruv_time(cell, &inputs))
                } else {
                    let pruv = pruv_time(cell, &inputs);
                    (hand_time(cell, &inputs), pruv)
                };
                assert_eq!(a, b, "{label} checksum");
                sum = a;
                ratios.push(pruv / hand);
            }
            ratios.sort_by(f64::total_cmp);
            let median = (ratios[(rounds - 1) / 2] + ratios[rounds / 2]) / 2.0;
            println!("{label}: Pruv/hand {median:.3}x checksum {sum:016x}");
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    #[cfg(not(hand_only))]
    if args[1] == "perf" {
        smoke::run(args[2].parse().unwrap());
        return;
    }
    assert_eq!(args[1], "cases");
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let hand = hand_case(line);
        #[cfg(hand_only)]
        println!("{hand}");
        #[cfg(not(hand_only))]
        println!("{}\t{}", hand, pruv_case(line));
    }
}
