// Raw C call: element 0 is Pair with bool byte 2, element 1 has tag 99: the tag phase fails before the bool phase
#[repr(C)] struct D { p: *mut u8, l: i64, c: i64 }
#[repr(C)] #[derive(Clone, Copy)] struct Item { tag: i64, w1: i64, w2: i64 }
extern "C" { fn pruv_abi_f(items: *mut D, w: *mut D) -> i64; }
fn main() {
    let elems: &'static mut [Item] = Box::leak(vec![Item { tag: 1, w1: 2, w2: 0 }, Item { tag: 99, w1: 0, w2: 0 }].into_boxed_slice());
    let mut items = D { p: elems.as_mut_ptr() as *mut u8, l: 2, c: 2 };
    let mut w = D { p: std::ptr::null_mut(), l: 0, c: 0 };
    let n = unsafe { pruv_abi_f(&mut items, &mut w) };
    println!("{n}");
}
