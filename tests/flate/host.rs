//! pkgs/flate against vectors from an independent zlib, built with foreign checks on and off.
//! Arguments: the vector file, and the file this writes its own compressed streams to.
mod checked;
mod generated;

const BIG: i64 = 1 << 40;

/// What one whole decode did.
#[derive(Debug, PartialEq)]
struct Got {
    status: &'static str,
    out: Vec<u8>,
    used: usize,
}

struct Vector<'a> {
    format: i64,
    plain: &'a [u8],
    comp: &'a [u8],
}

/// One stream for check.py: kind 0..2 is a whole stream of that format, 3 a message of the
/// running raw stream, 4 the end of that stream.
fn push(record: &mut Vec<u8>, kind: i64, plain: &[u8], comp: &[u8]) {
    record.push(kind as u8);
    record.extend_from_slice(&(plain.len() as u32).to_le_bytes());
    record.extend_from_slice(&(comp.len() as u32).to_le_bytes());
    record.extend_from_slice(plain);
    record.extend_from_slice(comp);
}

fn adler(data: &[u8]) -> (u32, u32) {
    data.iter().fold((1, 0), |(a, b), &byte| {
        let a = (a + byte as u32) % 65521;
        (a, (b + a) % 65521)
    })
}

fn vectors(mut blob: &[u8]) -> Vec<Vector<'_>> {
    let mut all = Vec::new();
    while !blob.is_empty() {
        let format = blob[0] as i64;
        let n = u32::from_le_bytes(blob[1..5].try_into().unwrap()) as usize;
        let m = u32::from_le_bytes(blob[5..9].try_into().unwrap()) as usize;
        all.push(Vector { format, plain: &blob[9..9 + n], comp: &blob[9 + n..9 + n + m] });
        blob = &blob[9 + n + m..];
    }
    all
}

macro_rules! suite {
    ($name:ident, $module:ident) => {
        mod $name {
            use super::*;
            use crate::$module as flate;

            fn name(status: flate::Status) -> &'static str {
                match status {
                    flate::Status::NeedInput => "need_input",
                    flate::Status::OutputFull => "output_full",
                    flate::Status::Done => "done",
                    flate::Status::BadData => "bad_data",
                    flate::Status::OverBudget => "over_budget",
                    flate::Status::BadChecksum => "bad_checksum",
                    flate::Status::BadLength => "bad_length",
                }
            }

            /// Feeds `comp` in the given pieces (the last piece size repeats) into `room` bytes of output.
            pub fn inflate(s: &mut flate::Inflate, comp: &[u8], pieces: &[usize], room: usize) -> Got {
                let mut out = Vec::new();
                let mut buf = vec![0u8; room];
                let (mut at, mut end, mut piece, mut idle) = (0, 0, 0, 0);
                loop {
                    if at == end && end < comp.len() {
                        end = comp.len().min(end.saturating_add(pieces[piece.min(pieces.len() - 1)]));
                        piece += 1;
                    }
                    let status = flate::inflate(s, &comp[at..end], &mut buf);
                    let (used, made) = (s.io.used as usize, s.io.made as usize);
                    assert!(used <= end - at && made <= room);
                    at += used;
                    out.extend_from_slice(&buf[..made]);
                    idle = if used == 0 && made == 0 { idle + 1 } else { 0 };
                    assert!(idle < 4, "no progress at {at} of {}: {}", comp.len(), name(status));
                    let more = match status {
                        flate::Status::NeedInput => at < comp.len(),
                        flate::Status::OutputFull => true,
                        _ => false,
                    };
                    if !more {
                        return Got { status: name(status), out, used: at };
                    }
                }
            }

            pub fn run(all: &[Vector]) -> usize {
                let mut runs = 0;
                let mut reused = flate::inflate_new(0, 0);
                for (index, v) in all.iter().enumerate() {
                    let n = v.plain.len();
                    let want = Got { status: "done", out: v.plain.to_vec(), used: v.comp.len() };
                    let context = || format!("vector {index} format {} plain {n} comp {}", v.format, v.comp.len());

                    let mut s = flate::inflate_new(v.format, BIG);
                    assert_eq!(inflate(&mut s, v.comp, &[usize::MAX], n + 1), want, "{}", context());
                    let mut shapes: Vec<(usize, usize)> = vec![(4096, 1000), (7, 65536), (usize::MAX, 300)];
                    if n <= 3000 {
                        shapes.extend([(1, 1), (1, 65536), (usize::MAX, 1), (3, 13)]);
                    }
                    for (piece, room) in shapes {
                        flate::inflate_reset(&mut reused, v.format, BIG);
                        assert_eq!(inflate(&mut reused, v.comp, &[piece], room), want, "{} {piece} {room}", context());
                        runs += 1;
                    }
                    // Two pieces, split at every byte.
                    if v.comp.len() <= 700 {
                        for cut in 1..v.comp.len() {
                            flate::inflate_reset(&mut reused, v.format, BIG);
                            assert_eq!(inflate(&mut reused, v.comp, &[cut, usize::MAX], 4096), want, "{} cut {cut}", context());
                            runs += 1;
                        }
                    }
                    // Trailing bytes stay with the caller.
                    let mut longer = v.comp.to_vec();
                    longer.extend_from_slice(b"next member bytes");
                    flate::inflate_reset(&mut reused, v.format, BIG);
                    let got = inflate(&mut reused, &longer, &[usize::MAX], 70000);
                    assert_eq!((got.status, got.used), ("done", v.comp.len()), "{}", context());

                    // The budget: exactly enough, one byte short, nothing.
                    let mut budgets = vec![n, n.saturating_sub(1), n / 2, 0];
                    budgets.dedup();
                    for budget in budgets {
                        flate::inflate_reset(&mut reused, v.format, budget as i64);
                        let got = inflate(&mut reused, v.comp, &[5000], 777);
                        assert!(got.out.len() <= budget && got.out == v.plain[..got.out.len()], "{}", context());
                        // A match that would cross the budget is refused whole.
                        let status = if budget >= n { "done" } else { "over_budget" };
                        assert_eq!(got.status, status, "{} budget {budget}", context());
                        runs += 1;
                    }
                }
                runs
            }

            /// Compresses `data` handed over in `piece` bytes at a time into `room` bytes of output.
            /// The last piece is flushed with `end`.
            pub fn deflate(s: &mut flate::Deflate, data: &[u8], piece: usize, room: usize, end: flate::Flush) -> Vec<u8> {
                let mut out = Vec::new();
                let mut buf = vec![0u8; room];
                let mut at = 0usize;
                loop {
                    let stop = data.len().min(at.saturating_add(piece));
                    let last = stop == data.len();
                    let flush = if last { end } else { flate::Flush::No };
                    let status = flate::deflate(s, &data[at..stop], &mut buf, flush);
                    let (used, made) = (s.io.used as usize, s.io.made as usize);
                    assert!(used <= stop - at && made <= room);
                    at += used;
                    out.extend_from_slice(&buf[..made]);
                    if status != flate::Status::OutputFull {
                        assert!(at == stop, "input left behind");
                        assert!((status == flate::Status::Done) == (flush == flate::Flush::Finish));
                        if last {
                            return out;
                        }
                    }
                }
            }

            /// Compressed streams must read back here and, through `record`, in zlib.
            pub fn compress(all: &[Vec<u8>], record: &mut Vec<u8>) -> usize {
                let mut runs = 0;
                let mut s = flate::deflate_new(0);
                let mut r = flate::inflate_new(0, BIG);
                for (index, data) in all.iter().enumerate() {
                    for format in 0..3i64 {
                        let mut shapes: Vec<(usize, usize)> = vec![(usize::MAX, 1 << 20), (4096, 777), (65536, 16384), (100_000, 100)];
                        if data.len() <= 3000 {
                            shapes.extend([(1, 1), (1, 65536), (usize::MAX, 1), (7, 3)]);
                        }
                        let mut first: Option<Vec<u8>> = None;
                        for (piece, room) in shapes {
                            flate::deflate_reset(&mut s, format);
                            let comp = deflate(&mut s, data, piece, room, flate::Flush::Finish);
                            flate::inflate_reset(&mut r, format, BIG);
                            let got = inflate(&mut r, &comp, &[5000], 3000);
                            assert_eq!((got.status, got.used), ("done", comp.len()), "sample {index} format {format} {piece} {room}");
                            assert!(got.out == *data, "sample {index} format {format} {piece} {room}");
                            // How the data is cut up does not change what comes out.
                            match &first {
                                None => first = Some(comp),
                                Some(one) if *one == comp => {}
                                Some(_) => push(record, format, data, &comp),
                            }
                            runs += 1;
                        }
                        push(record, format, data, &first.unwrap());
                    }
                }
                runs
            }

            /// Messages on one stream, each ended with a sync flush, as permessage-deflate does.
            pub fn messages(all: &[Vec<u8>], record: &mut Vec<u8>) -> usize {
                let mut count = 0;
                for (piece, room) in [(usize::MAX, 1 << 20), (1000, 9)] {
                    let mut s = flate::deflate_new(0);
                    let mut r = flate::inflate_new(0, BIG);
                    let mut send = |data: &[u8], count: &mut usize, record: &mut Vec<u8>| -> usize {
                        let comp = deflate(&mut s, data, piece, room, flate::Flush::Sync);
                        assert!(comp.ends_with(&[0, 0, 255, 255]), "a message ends with the sync marker");
                        // Nothing new since the flush: nothing to write.
                        assert!(deflate(&mut s, &[], usize::MAX, 64, flate::Flush::Sync).is_empty());
                        // Exactly the room this message needs.
                        let budget = r.io.total + data.len() as i64;
                        flate::inflate_set_budget(&mut r, budget);
                        let got = inflate(&mut r, &comp, &[usize::MAX], 4096);
                        assert_eq!((got.status, got.used), ("need_input", comp.len()));
                        assert!(got.out == data, "message {count}");
                        push(record, 3, data, &comp);
                        *count += 1;
                        comp.len()
                    };
                    for _ in 0..3 {
                        for data in all.iter().filter(|d| !d.is_empty() && d.len() <= 70000) {
                            let once = send(data, &mut count, record);
                            // The same message again is found in the window.
                            let twice = send(data, &mut count, record);
                            // Incompressible once, a row of matches the second time.
                            if data.len() == 70000 && once > 70000 {
                                let head = send(&data[..3000], &mut count, record);
                                let again = send(&data[..3000], &mut count, record);
                                assert!(again < head / 4, "context takeover: {head} then {again} ({twice})");
                            }
                        }
                    }
                    let end = deflate(&mut s, &[], usize::MAX, 64, flate::Flush::Finish);
                    assert_eq!(inflate(&mut r, &end, &[usize::MAX], 64).status, "done");
                    push(record, 4, &[], &end);
                }
                count
            }

            /// Mixed literals and repeats of random lengths and distances.
            pub fn random_round_trips(record: &mut Vec<u8>) -> usize {
                let mut seed = 0x9e37_79b9_7f4a_7c15u64;
                let mut random = move |n: usize| {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    (seed % n as u64) as usize
                };
                let mut s = flate::deflate_new(0);
                let mut r = flate::inflate_new(0, BIG);
                for round in 0..400 {
                    let size = if round % 20 == 0 { 100_000 + random(200_000) } else { random(3000) };
                    let spread = 1 + random(256);
                    let mut data = Vec::with_capacity(size);
                    while data.len() < size {
                        if data.is_empty() || random(3) == 0 {
                            for _ in 0..1 + random(20) {
                                data.push(random(spread) as u8);
                            }
                        } else {
                            let reach = if random(4) == 0 { 40_000 } else { 100 };
                            let back = 1 + random(data.len().min(reach));
                            for _ in 0..1 + random(600) {
                                data.push(data[data.len() - back]);
                            }
                        }
                    }
                    let format = random(3) as i64;
                    flate::deflate_reset(&mut s, format);
                    let comp = deflate(&mut s, &data, 1 + random(70_000), 1 + random(70_000), flate::Flush::Finish);
                    flate::inflate_reset(&mut r, format, data.len() as i64);
                    let got = inflate(&mut r, &comp, &[1 + random(5000)], 1 + random(5000));
                    assert_eq!((got.status, got.used), ("done", comp.len()), "round {round}");
                    assert!(got.out == data, "round {round}");
                    push(record, format, &data, &comp);
                }
                400
            }

            /// Truncated and damaged streams: an error or a wait for input, never a wrong result.
            pub fn damage(all: &[Vector]) -> usize {
                let mut runs = 0;
                let mut seed = 0x2545_f491_4f6c_dd1du64;
                let mut random = move |n: usize| {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    (seed % n as u64) as usize
                };
                let mut s = flate::inflate_new(0, 0);
                for v in all.iter().filter(|v| v.plain.len() <= 3000) {
                    for keep in 0..v.comp.len() {
                        flate::inflate_reset(&mut s, v.format, BIG);
                        let got = inflate(&mut s, &v.comp[..keep], &[usize::MAX], 4096);
                        assert_eq!((got.status, got.used), ("need_input", keep));
                        assert!(got.out == v.plain[..got.out.len()]);
                        runs += 1;
                    }
                }
                for v in all {
                    let rounds = if v.plain.len() <= 3000 { 400 } else { 20 };
                    for _ in 0..rounds {
                        let mut bad = v.comp.to_vec();
                        for _ in 0..1 + random(3) {
                            let at = random(bad.len());
                            bad[at] ^= 1 << random(8);
                        }
                        flate::inflate_reset(&mut s, v.format, 200_000);
                        let got = inflate(&mut s, &bad, &[1 + random(64), 1 + random(4000)], 1 + random(5000));
                        assert!(got.out.len() <= 200_000);
                        if got.status == "done" && v.format != 0 {
                            // Adler-32 is weak on short data: a few flipped bits can keep it, and zlib
                            // accepts such a stream too.
                            let same = got.out == v.plain || v.format == 1 && adler(&got.out) == adler(v.plain);
                            assert!(same, "damaged stream accepted with other content");
                        }
                        runs += 1;
                    }
                }
                // Noise.
                for _ in 0..20000 {
                    let noise: Vec<u8> = (0..1 + random(300)).map(|_| random(256) as u8).collect();
                    let format = random(3) as i64;
                    flate::inflate_reset(&mut s, format, 100_000);
                    let got = inflate(&mut s, &noise, &[1 + random(50)], 1 + random(2000));
                    assert!(got.out.len() <= 100_000);
                    runs += 1;
                }
                runs
            }
        }
    };
}

suite!(plain, generated);
suite!(strict, checked);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let blob = std::fs::read(&args[1]).unwrap();
    let all = vectors(&blob);
    let runs = plain::run(&all) + strict::run(&all);
    let damaged = plain::damage(&all) + strict::damage(&all);
    println!("inflate: {} vectors, {runs} decodes, {damaged} damaged or cut streams", all.len());

    let mut samples: Vec<Vec<u8>> = all.iter().map(|v| v.plain.to_vec()).collect();
    samples.dedup();
    samples.truncate(10);
    let mut record = Vec::new();
    let runs = plain::compress(&samples, &mut record) + strict::compress(&samples, &mut record);
    let messages = plain::messages(&samples, &mut record) + strict::messages(&samples, &mut record);
    let random = plain::random_round_trips(&mut record) + strict::random_round_trips(&mut record);
    std::fs::write(&args[2], &record).unwrap();
    println!("deflate: {runs} streams, {messages} messages, {random} random round trips");
}
