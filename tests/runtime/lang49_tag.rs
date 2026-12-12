#[repr(C)]
struct Slice { ptr: *const i64, len: i64, cap: i64 }
extern "C" { fn pruv_abi_state_count(xs: *const Slice) -> i64; }
fn main() {
    let tags = [0_i64, 2];
    let xs = Slice { ptr: tags.as_ptr(), len: 2, cap: 2 };
    unsafe { pruv_abi_state_count(&xs); }
}
