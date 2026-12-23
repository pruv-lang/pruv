mod generated;
mod hand;
use std::{io::Write, time::Instant};

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let count = args[2].parse::<i64>().unwrap();
    let positions = format!("{:?}", (0..count).collect::<Vec<_>>()).replace(' ', "");
    let search = args[3] == "search";
    let start = (args.get(5).map(String::as_str) == Some("--bench")).then(Instant::now);
    let out = match args[4].as_str() {
        "hand" => hand::run(&args[1], &positions, search, count),
        "pruv" => generated::request(&args[1], "sid", &positions, "777", search, count),
        _ => unreachable!(),
    };
    if let Some(start) = start {
        eprintln!("{}", start.elapsed().as_nanos());
    }
    std::io::stdout().write_all(&out).unwrap();
}
