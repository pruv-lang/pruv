use pruv_fs::new_cancel;
use pruv_ocr::*;
use std::time::{Duration, Instant};

fn report(init: f64, elapsed: f64) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::{
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
            Threading::GetCurrentProcess,
        };
        // SAFETY: a current-process pseudo-handle and a writable counter record.
        let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
        let size = std::mem::size_of_val(&counters) as u32;
        counters.cb = size;
        assert_ne!(
            unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) },
            0
        );
        println!("{init} {elapsed} {}", counters.PeakWorkingSetSize / 1024);
    }
    #[cfg(not(windows))]
    println!("{init} {elapsed}");
}

fn main() {
    let data = std::env::var("PRUV_OCR_DATA").unwrap();
    let mut args = std::env::args().skip(1);
    let b = std::fs::read(args.next().unwrap()).unwrap();
    let count: usize = args.next().unwrap().parse().unwrap();
    let mut err = 0;
    let start = Instant::now();
    let mut e = open(&data, "kor+eng", &mut err);
    assert_eq!(err, 0);
    set_psm(&mut e, 6);
    let init = start.elapsed().as_secs_f64() * 1000.;
    let flag = new_cancel(-1);
    let start = Instant::now();
    if count == 0 {
        let latency = std::thread::scope(|s| {
            let sent = s.spawn(|| {
                std::thread::sleep(Duration::from_millis(30));
                let sent = Instant::now();
                flag.cancel();
                sent
            });
            assert_eq!(set_encoded(&mut e, &b, 1), 0);
            let ready = Instant::now();
            assert!(recognize(&mut e, &flag, 0, &mut false) < 0);
            let returned = Instant::now();
            let sent = sent.join().unwrap();
            eprintln!(
                "image ready {:?}, cancel sent {:?}, recognition returned {:?}, sender joined {:?}",
                ready - start,
                sent - start,
                returned - start,
                start.elapsed()
            );
            (returned - sent).as_secs_f64() * 1000.
        });
        report(init, latency);
        return;
    }
    let mut body = String::new();
    for _ in 0..count {
        assert_eq!(set_encoded(&mut e, &b, 1), 0);
        assert_eq!(recognize(&mut e, &flag, 0, &mut false), 0);
        let next = text(&mut e, &mut err);
        if !body.is_empty() {
            assert_eq!(body, next);
        }
        body = next;
        std::hint::black_box(mean_conf(&mut e));
        assert_eq!(err, 0);
        clear(&mut e);
    }
    let ms = start.elapsed().as_secs_f64() * 1000. / count as f64;
    report(init, ms);
    print!("{body}");
}
