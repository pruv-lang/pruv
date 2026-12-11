use std::io::{self, BufRead};

mod solution;

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let [width, height, max_width, max_height]: [i64; 4] = line
            .split_whitespace()
            .map(|part| part.parse().unwrap())
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        let actual = solution::frame_size(width, height, max_width, max_height);
        println!("{} {}", actual.width, actual.height);
    }
}
