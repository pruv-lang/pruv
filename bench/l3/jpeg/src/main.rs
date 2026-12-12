// One job per process. File I/O is outside the timer.
use pruv_jpeg::{hand_jpeg, shrink_jpeg, Outcome};
use std::{env, fs, time::Instant};

fn main() {
    let args: Vec<_> = env::args_os().collect();
    let job = match args[1].to_str() {
        Some("pruv") => shrink_jpeg,
        Some("hand") => hand_jpeg,
        _ => panic!("expected pruv|hand INPUT OUTPUT"),
    };
    let data = fs::read(&args[2]).unwrap();
    let start = Instant::now();
    let result = job(&data);
    let ms = start.elapsed().as_secs_f64() * 1000.;
    let mut usage = std::mem::MaybeUninit::uninit();
    // SAFETY: getrusage initializes the struct on success.
    let rss = unsafe {
        assert_eq!(libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()), 0);
        usage.assume_init().ru_maxrss as f64
            / if cfg!(target_os = "macos") {
                1048576.
            } else {
                1024.
            }
    };
    let status = match result {
        Outcome::Encoded(bytes) => {
            fs::write(&args[3], bytes).unwrap();
            "encoded"
        }
        Outcome::Unchanged => "unchanged",
        Outcome::NotJpeg => "not_jpeg",
        Outcome::Decode => "decode",
        Outcome::Encode => "encode",
        Outcome::Limit => "limit",
    };
    println!(r#"{{"ms":{ms},"rss":{rss},"status":"{status}"}}"#);
}
