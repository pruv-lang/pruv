#[path = "@MODULE@"]
mod implementation;

use implementation::{in_safe_triangle, Owner, Point, Submenu};
use menutriangle_host::{Fixture, Read};
use std::io::{self, BufRead};

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let words: Vec<_> = line.split_ascii_whitespace().collect();
        let float = |index: usize| f64::from_bits(u64::from_str_radix(words[index], 16).unwrap());
        let owner: Option<i64> = words[0].parse().ok();
        let submenu: Option<i64> = words[1].parse().ok();
        menutriangle_host::load(Fixture {
            owner: owner.unwrap_or(0),
            submenu: submenu.unwrap_or(0),
            open: words[2] == "1",
            owner_left: float(7),
            bounds: (float(8), float(9), float(10), float(11)),
        });
        let result = in_safe_triangle(
            Point { x: float(3), y: float(4) },
            Point { x: float(5), y: float(6) },
            owner.map(|id| Owner { id }),
            submenu.map(|id| Submenu { id }),
        );
        let reads = menutriangle_host::finish().into_iter().map(|read| match read {
            Read::Open(id) => format!("open:{id}"),
            Read::Owner(id) => format!("owner:{id}"),
            Read::Submenu(id) => format!("submenu:{id}"),
        }).collect::<Vec<_>>().join(",");
        println!("{}{}", u8::from(result), if reads.is_empty() { reads } else { format!(" {reads}") });
    }
}
