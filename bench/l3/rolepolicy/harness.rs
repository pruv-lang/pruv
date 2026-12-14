// Test-only length-prefixed records. No decisions or text processing live here.
#[cfg(hand)]
include!("hand.rs");
#[cfg(generated)]
include!("work/gen.rs");
#[cfg(native)]
include!("work/llvm.rs");

use std::hint::black_box;
use std::io::{Read, Write};
use std::time::Instant;

trait Codec: Sized {
    fn read(src: &mut &[u8]) -> Self;
    fn write(&self, out: &mut Vec<u8>);
}
impl Codec for String {
    fn read(src: &mut &[u8]) -> Self {
        let size = i64::read(src) as usize;
        let (head, rest) = src.split_at(size);
        *src = rest;
        String::from_utf8(head.to_vec()).unwrap()
    }
    fn write(&self, out: &mut Vec<u8>) {
        (self.len() as i64).write(out);
        out.extend_from_slice(self.as_bytes());
    }
}
macro_rules! scalar {
    ($t:ty) => {
        impl Codec for $t {
            fn read(src: &mut &[u8]) -> Self {
                let mut buf = [0; std::mem::size_of::<$t>()];
                src.read_exact(&mut buf).unwrap();
                Self::from_le_bytes(buf)
            }
            fn write(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_le_bytes());
            }
        }
    };
}
scalar!(i64);
scalar!(f64);
impl Codec for bool {
    fn read(src: &mut &[u8]) -> Self {
        i64::read(src) != 0
    }
    fn write(&self, out: &mut Vec<u8>) {
        (*self as i64).write(out);
    }
}
impl<T: Codec> Codec for Vec<T> {
    fn read(src: &mut &[u8]) -> Self {
        (0..i64::read(src)).map(|_| T::read(src)).collect()
    }
    fn write(&self, out: &mut Vec<u8>) {
        (self.len() as i64).write(out);
        for value in self {
            value.write(out);
        }
    }
}
macro_rules! record {
    ($t:ident, $($key:ident),+) => {
        impl Codec for $t {
            fn read(src:&mut &[u8]) -> Self { Self { $($key:Codec::read(src)),+ } }
            fn write(&self,out:&mut Vec<u8>) { $(self.$key.write(out);)+ }
        }
    }
}
fn measure<T: Codec>(mut call: impl FnMut() -> T, repeat: i64, out: &mut Vec<u8>) -> u128 {
    let value = call();
    value.write(out);
    if repeat == 0 {
        return 0;
    }
    let start = Instant::now();
    for _ in 0..repeat {
        black_box(call());
    }
    start.elapsed().as_nanos()
}
include!("work/codec.rs");

fn main() {
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).unwrap();
    let mut src = input.as_slice();
    let repeat: i64 = std::env::args().nth(1).unwrap().parse().unwrap();
    let mut out = Vec::new();
    let mut elapsed = 0;
    while !src.is_empty() {
        let id = String::read(&mut src);
        let mut data = Vec::new();
        elapsed += dispatch(&id, &mut src, repeat, &mut data);
        (data.len() as i64).write(&mut out);
        out.extend(data);
    }
    std::io::stdout().write_all(&out).unwrap();
    eprintln!("{elapsed}");
}

#[cfg(native)]
impl Codec for pruv_owned::PruvText {
    fn read(src: &mut &[u8]) -> Self {
        Self::from(String::read(src))
    }
    fn write(&self, out: &mut Vec<u8>) {
        let text = self.as_str();
        (text.len() as i64).write(out);
        out.extend_from_slice(text.as_bytes());
    }
}
