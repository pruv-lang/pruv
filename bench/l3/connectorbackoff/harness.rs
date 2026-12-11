use std::io::{self, BufRead, Write};

#[path = "@MODULE@"]
mod port;

fn main() {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let (delay, elapsed) = line.split_once('|').unwrap();
        let delay: i64 = delay.parse().unwrap();
        let elapsed: Option<i64> = if elapsed.is_empty() { None } else { Some(elapsed.parse().unwrap()) };
        let wait = match elapsed {
            Some(uptime) => port::delay_after_close(delay, uptime),
            None => delay,
        };
        let next = port::advance_delay(wait);
        writeln!(out, "{wait}|{next}").unwrap();
    }
}
