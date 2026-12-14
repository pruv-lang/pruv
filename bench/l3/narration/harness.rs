#![allow(dead_code, unused_imports, non_camel_case_types, non_snake_case)]
#[cfg(hand)]
#[path = "hand/narration.rs"]
mod sol;
#[cfg(generated)]
#[path = "work/generated.rs"]
mod sol;
#[cfg(native)]
#[path = "work/native.rs"]
mod sol;
use sol::*;
use std::{
    fmt::Write as _,
    hint::black_box,
    io::{self, BufRead},
    time::Instant,
};
struct Reader<'a>(std::str::SplitWhitespace<'a>);
impl<'a> Reader<'a> {
    fn token(&mut self) -> &'a str {
        self.0.next().unwrap()
    }
    fn n(&mut self) -> usize {
        self.token().parse().unwrap()
    }
    fn b(&mut self) -> bool {
        match self.token() {
            "0" => false,
            "1" => true,
            _ => panic!(),
        }
    }
    fn opt(&mut self) -> Option<String> {
        let s = self.token();
        if s == "-" {
            return None;
        }
        let hex = s.strip_prefix('s').unwrap();
        Some(
            String::from_utf8(
                (0..hex.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                    .collect(),
            )
            .unwrap(),
        )
    }
    fn s(&mut self) -> String {
        self.opt().unwrap()
    }
    fn list<T>(&mut self, mut f: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..self.n()).map(|_| f(self)).collect()
    }
}
trait Codec: Sized {
    fn read(r: &mut Reader) -> Self;
    fn write(&self, out: &mut String);
}
impl Codec for String {
    fn read(r: &mut Reader) -> Self {
        r.s()
    }
    fn write(&self, out: &mut String) {
        out.push_str(" s");
        for b in self.bytes() {
            write!(out, "{b:02x}").unwrap()
        }
    }
}
impl Codec for bool {
    fn read(r: &mut Reader) -> Self {
        r.b()
    }
    fn write(&self, out: &mut String) {
        out.push_str(if *self { " 1" } else { " 0" })
    }
}
impl Codec for usize {
    fn read(r: &mut Reader) -> Self {
        r.n()
    }
    fn write(&self, out: &mut String) {
        write!(out, " {}", self).unwrap()
    }
}
impl<T: Codec> Codec for Vec<T> {
    fn read(r: &mut Reader) -> Self {
        r.list(T::read)
    }
    fn write(&self, out: &mut String) {
        self.len().write(out);
        for v in self {
            v.write(out)
        }
    }
}
impl<T: Codec> Codec for Option<T> {
    fn read(r: &mut Reader) -> Self {
        r.b().then(|| T::read(r))
    }
    fn write(&self, out: &mut String) {
        self.is_some().write(out);
        if let Some(v) = self {
            v.write(out)
        }
    }
}
macro_rules! record {($t:ident,$($key:ident),*)=>{
 impl Codec for $t{
 fn read(r:&mut Reader)->Self{Self{$($key:Codec::read(r)),*}}
 fn write(&self,out:&mut String){$(self.$key.write(out);)*}
 }
}}
record!(
    Activity,
    id,
    kind,
    title,
    detail,
    progress_only,
    truncated,
    asks_user,
    note_id
);
record!(Approval, item_id, kind);
record!(Turn, reply, status, narration, activity, approvals);
record!(Note, id, text, truncated);
record!(TurnDisplay, body, notes, live, last, reply_progress);
record!(Split, body, progress, ends_with_progress);

fn encode(text: &str, out: &mut String) {
    out.push_str(" s");
    for byte in text.bytes() {
        write!(out, "{byte:02x}").unwrap();
    }
}

fn sample<T>(mut f: impl FnMut() -> T) {
    let start = Instant::now();
    for _ in 0..5000 {
        black_box(f());
    }
    println!("{}", start.elapsed().as_nanos())
}

fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    for line in io::stdin().lock().lines() {
        let input = line.unwrap();
        let r = &mut Reader(input.split_whitespace());
        let growing = r.b();
        let t = Turn::read(r);
        assert!(r.0.next().is_none());
        let v = turn_display(&t, growing);
        if smoke {
            sample(|| visible_reply(black_box(&t.reply), black_box(growing)));
            sample(|| split_reply_body(black_box(&t.reply)));
            sample(|| display_text(black_box(&v)));
            return;
        }
        let out = &mut String::new();
        split_progress(&t.reply, growing).write(out);
        encode(strip_markers(&t.reply).as_str(), out);
        encode(visible_reply(&t.reply, growing).as_str(), out);
        encode(split_reply_body(&t.reply).as_str(), out);
        narration_on(&t).write(out);
        t.activity.len().write(out);
        for i in 0..t.activity.len() {
            folds_as_progress(&t, i).write(out);
        }
        v.write(out);
        encode(display_text(&v).as_str(), out);
        println!("{}", &out[1..]);
    }
}
