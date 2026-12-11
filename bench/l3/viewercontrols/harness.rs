#[path = "lane.rs"]
mod lane;

use lane::{controls, Shown};
use std::io::{self, BufRead};

fn bit(value: bool) -> u8 {
    u8::from(value)
}

fn main() {
    for row in io::stdin().lock().lines() {
        let row = row.unwrap();
        let fields: Vec<_> = row.split_whitespace().collect();
        let index = fields[0].parse().unwrap();
        let total: usize = fields[1].parse().unwrap();
        let shown = match fields[4] {
            "none" => Shown::None,
            "thumb" => Shown::Thumb,
            "original" => Shown::Original,
            other => panic!("unknown shown state: {other}"),
        };
        let value = controls(index, total, fields[2] == "1", fields[3] == "1", shown, fields[5] == "1");
        let (prev, next, position, nav_writes) = match value.navigation {
            Some(nav) => (
                bit(nav.previous_disabled),
                bit(nav.next_disabled),
                format!("{}/{}", nav.ordinal, total),
                "ordinal,prev,next",
            ),
            None => (fields[7].parse().unwrap(), fields[8].parse().unwrap(), fields[9].to_owned(), "-"),
        };
        let hidden = bit(!value.multi);
        let download = if value.download_visible { "0" } else { "1" };
        let failed = if fields[6] == "1" { download } else { "-" };
        let copy_hidden = bit(!value.copy_visible);
        let copy_disabled = bit(value.copy_disabled);
        let zoom = bit(value.zoom_disabled);
        println!("{hidden} {hidden} {hidden} {prev} {next} {position} {download} {failed} {copy_hidden} {copy_disabled} {zoom} {zoom} {zoom} {zoom} {nav_writes}");
    }
}
