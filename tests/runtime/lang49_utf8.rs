#[repr(C)]
struct D<T> { data: *const T, len: i64, cap: i64 }
#[repr(C)]
struct Entry { tag: i64, text: D<u8> }
extern "C" { fn pruv_abi_count(v: *const D<Entry>) -> i64; }
fn main() {
    let bad = [0xffu8];
    let check = |tag| {
        let entry = Entry { tag, text: D { data: bad.as_ptr(), len: 1, cap: 1 } };
        unsafe { pruv_abi_count(&D { data: &entry, len: 1, cap: 1 }) }
    };
    println!("{}", check(0));
    check(1);
}
