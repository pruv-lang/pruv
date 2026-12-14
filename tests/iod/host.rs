mod checked;
mod generated;

use std::{env, fs, hint::black_box, time::Instant};

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let data = fs::read("document.deflate").unwrap();
    let xml = fs::read("document.xml").unwrap();
    let cap = xml.len() as i64;
    for inflate in [checked::probe, generated::probe] {
        assert_eq!(inflate(&data, cap).as_ref(), Some(&xml));
        assert_eq!(inflate(&data, cap - 1), None);
        assert_eq!(inflate(&data, 0), None);
        assert_eq!(inflate(&data[..data.len() / 2], cap), None);
        assert_eq!(inflate(&[7], cap), None); // reserved block type
        assert_eq!(inflate(&[], cap), None);
        assert_eq!(inflate(&[3, 0], 0), Some(vec![]));
        assert_eq!(inflate(&[3, 0], -1), None);
        // Final stored block containing "A", followed by an unrelated byte.
        assert_eq!(inflate(&[1, 1, 0, 254, 255, 65, 99], 1), Some(vec![65]));
    }
    let mut previous = None;
    for pair in args.chunks_exact(2) {
        let ms = pair[0].parse().unwrap();
        let want = pair[1].parse::<i64>().unwrap();
        assert_eq!(checked::offset(ms), want, "at {ms}");
        assert_eq!(generated::offset(ms), want, "at {ms}");
        if let Some((first, before)) = previous {
            assert_eq!(checked::offset_change(first, ms), want - before);
            assert_eq!(generated::offset_change(first, ms), want - before);
        }
        previous = Some((ms, want));
    }
    if args.is_empty() {
        let mut times = [Vec::new(), Vec::new()];
        let calls = [pruv_host::inflate_raw, generated::probe];
        for i in 0..44 {
            for j in [i % 2, 1 - i % 2] {
                let start = Instant::now();
                let out = black_box(calls[j])(black_box(&data), cap).unwrap();
                let elapsed = start.elapsed().as_nanos();
                assert_eq!(out, xml);
                if i >= 3 {
                    times[j].push(elapsed);
                }
            }
        }
        let [hand, pruv] = times.map(|mut t| {
            t.sort_unstable();
            t[t.len() / 2] as f64
        });
        println!(
            "{cap} bytes, median ns: hand {hand}, Pruv {pruv}, ratio {:.3}",
            pruv / hand
        );
    }
}
