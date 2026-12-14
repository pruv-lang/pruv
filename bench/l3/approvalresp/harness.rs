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
impl Codec for i64 {
    fn read(r: &mut Reader) -> Self {
        r.token().parse().unwrap()
    }
    fn write(&self, out: &mut String) {
        write!(out, " {}", self).unwrap()
    }
}
impl Codec for Value {
    fn read(r: &mut Reader) -> Self {
        match r.token() {
            "N" => Value::Null,
            "T" => Value::Text(r.s()),
            "B" => Value::Flag(r.b()),
            "D" => Value::Number(r.token().parse().unwrap()),
            "A" => Value::Array(r.n(), r.n()),
            "O" => Value::Object(r.n(), r.n()),
            _ => panic!(),
        }
    }
    fn write(&self, _: &mut String) {
        unreachable!("input only")
    }
}
include!("work/codec.rs");

fn main() {
    let smoke = std::env::args().nth(1).as_deref() == Some("smoke");
    let mut cases = vec![];
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut r = Reader(line.split_whitespace());
        let s = Session::read(&mut r);
        let req = Request::read(&mut r);
        let doc = Vec::<Node>::read(&mut r);
        let deps = Deps::read(&mut r);
        let copy_index = Option::<usize>::read(&mut r);
        assert!(r.0.next().is_none());
        if smoke {
            cases.push((s, req, doc, deps));
        } else {
            let mut out = String::new();
            respond(&s, &req, &doc, &deps).write(&mut out);
            copy_index
                .map(|i| copy_approval_turn(&s.turns[i]))
                .write(&mut out);
            println!("{}", out.trim_start());
        }
    }
    if smoke {
        let start = Instant::now();
        for _ in 0..500 {
            for (s, r, doc, d) in black_box(&cases) {
                black_box(respond(s, r, doc, d));
            }
        }
        println!("{}", start.elapsed().as_nanos());
    }
}
