#![allow(dead_code, unused_imports, non_camel_case_types, non_snake_case)]
#[cfg(hand)]
#[path = "hand.rs"]
mod sol;
#[cfg(generated)]
#[path = "work/generated.rs"]
mod sol;
#[cfg(native)]
#[path = "work/native.rs"]
mod sol;
use sol::*;
use std::{
    hint::black_box,
    io::{self, BufRead},
    time::Instant,
};

fn unhex(s: &str) -> Vec<u8> {
    let h = s.strip_prefix('b').unwrap();
    (0..h.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap())
        .collect()
}

fn print_info(info: FontInfo) {
    print!(" b");
    let mut units = info.family.units.iter().peekable();
    for (offset, c) in info.family.text.char_indices() {
        if units.peek().is_some_and(|u| u.offset == offset as i64) {
            let u = units.next().unwrap();
            assert_eq!(c, '�');
            assert!((0xd800..=0xdfff).contains(&u.code));
            print!("{:04x}", u.code);
        } else {
            for u in c.encode_utf16(&mut [0; 2]) {
                print!("{u:04x}");
            }
        }
    }
    assert!(units.next().is_none());
    print!(" {} {}", info.weight, info.italic as u8);
}

fn check(bytes: &[u8]) {
    print!(
        "{}",
        match sniff_font(bytes) {
            FontKind::Unknown => "-",
            FontKind::Ttf => "ttf",
            FontKind::Otf => "otf",
            FontKind::Woff2 => "woff2",
        }
    );
    for name in [true, false] {
        if let Some(view) = table_view(bytes, name) {
            let offset = (view.as_ptr() as usize)
                .checked_sub(bytes.as_ptr() as usize)
                .unwrap();
            assert!(offset <= bytes.len() && view.len() <= bytes.len() - offset);
            print!(" {} {}", offset, view.len());
        } else {
            print!(" -1 0");
        }
    }
    print_info(sfnt_info(bytes));
    if let Some(layout) = woff2_layout(bytes) {
        print!(
            " {} {} {}",
            layout.data_at,
            layout.data_length,
            layout.tables.len()
        );
        for t in layout.tables {
            let tag = match t.tag {
                Tag::Name => "name",
                Tag::Os2 => "OS/2",
                _ => panic!(),
            };
            print!(" {} {} {}", tag, t.offset, t.length);
        }
    } else {
        print!(" -");
    }
}
fn time<T>(bytes: &[u8], f: impl Fn(&[u8]) -> T) {
    let start = Instant::now();
    for _ in 0..20000 {
        black_box(f(black_box(bytes)));
    }
    println!("{}", start.elapsed().as_nanos());
}
fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut parts = line.split_ascii_whitespace();
        let fixture = parts.next().unwrap();
        let bytes = unhex(parts.next().unwrap());
        if smoke {
            match fixture {
                "sfnt" => {
                    time(&bytes, sniff_font);
                    time(&bytes, sfnt_info);
                }
                "mac" => time(&bytes, sfnt_info),
                "woff2" => time(&bytes, woff2_layout),
                _ => panic!(),
            }
        } else {
            check(&bytes);
            if let Some(name) = parts.next() {
                print_info(table_info(&unhex(name), &unhex(parts.next().unwrap())));
            }
            assert!(parts.next().is_none());
            println!();
        }
    }
}
