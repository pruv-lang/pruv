//! Rust bindings generator for the LLVM backend (counterparts of llvmgen.py's rust_ty, rs_ser, rs_de, gen_bindings).
//! The output must be byte-identical to Python's.

use crate::ast::*;
use crate::emit_common::{emit_record_types, rty};
use crate::gtype::GType;
use crate::llvmgen::{g_arg, g_error, is_agg, is_gopt, wide_option};
use crate::typeinfo::{is_array_name, is_user_type, uses_array_type, uses_str, TypeTable};

pub const ALLOW: &str = "#[allow(dead_code, non_snake_case, unused)]";

// P3: the host helpers are called only by runtime.c, which has already checked every argument: alloc gets
// len > 0 within the runtime's bound and a valid layout, free / realloc get a non-null block with its own layout
// (pruv_free / pruv_free_v2 / pruv_node_free_v1 / pruv_shrink_v2 skip NULL and len <= 0). So the layout is built
// unchecked; a null result still goes to handle_alloc_error.
const HOST_ALLOC: &str = r##"#[unsafe(no_mangle)]
pub unsafe extern "C" fn pruv_host_alloc(len: i64) -> *mut i64 {
    let layout = unsafe { ::std::alloc::Layout::from_size_align_unchecked((len as usize) * 8, 8) };
    let p = unsafe { ::std::alloc::alloc(layout) } as *mut i64;
    if p.is_null() { ::std::alloc::handle_alloc_error(layout); }
    p
}"##;

const HOST_ALLOC_ZEROED: &str = r##"#[unsafe(no_mangle)]
pub unsafe extern "C" fn pruv_host_alloc_zeroed(len: i64) -> *mut i64 {
    let layout = unsafe { ::std::alloc::Layout::from_size_align_unchecked((len as usize) * 8, 8) };
    let p = unsafe { ::std::alloc::alloc_zeroed(layout) } as *mut i64;
    if p.is_null() { ::std::alloc::handle_alloc_error(layout); }
    p
}"##;

const HOST_ALLOC_V2: &str = r##"#[unsafe(no_mangle)]
pub unsafe extern "C" fn pruv_host_alloc_v2(len: i64, size: i64, align: i64) -> *mut u8 {
    let layout = unsafe { ::std::alloc::Layout::from_size_align_unchecked((len as usize) * (size as usize), align as usize) };
    let p = unsafe { ::std::alloc::alloc(layout) };
    if p.is_null() { ::std::alloc::handle_alloc_error(layout); }
    p
}"##;

const HOST_ALLOC_ZEROED_V2: &str = r##"#[unsafe(no_mangle)]
pub unsafe extern "C" fn pruv_host_alloc_zeroed_v2(len: i64, size: i64, align: i64) -> *mut u8 {
    let layout = unsafe { ::std::alloc::Layout::from_size_align_unchecked((len as usize) * (size as usize), align as usize) };
    let p = unsafe { ::std::alloc::alloc_zeroed(layout) };
    if p.is_null() { ::std::alloc::handle_alloc_error(layout); }
    p
}"##;

const HOST_FREE_V2: &str = r##"#[unsafe(no_mangle)]
pub unsafe extern "C" fn pruv_host_free_v2(data: *mut u8, len: i64, size: i64, align: i64) {
    unsafe { ::std::alloc::dealloc(data, ::std::alloc::Layout::from_size_align_unchecked((len as usize) * (size as usize), align as usize)) };
}"##;

const HOST_REALLOC_V2: &str = r##"#[unsafe(no_mangle)]
pub unsafe extern "C" fn pruv_host_realloc_v2(data: *mut u8, len: i64, m: i64, size: i64, align: i64) -> *mut u8 {
    let layout = unsafe { ::std::alloc::Layout::from_size_align_unchecked((len as usize) * (size as usize), align as usize) };
    let p = unsafe { ::std::alloc::realloc(data, layout, (m as usize) * (size as usize)) };
    if p.is_null() { ::std::alloc::handle_alloc_error(layout); }
    p
}"##;

const RECORD_ELEMENTS: &str = r##"
    pub trait PruvElement { fn pruv_check(&self) {} }

    macro_rules! scalar_elements {
        ($($ty:ty),+) => { $(impl PruvElement for $ty {})+ };
    }
    scalar_elements!(i64, bool, u8, f64, u16, u32, u64, i8, i16, i32, usize, isize);
    // The `take Vec<String>` fallback writes { data, len, cap } triples through `push`. No host vector parameter
    // has this element type, so no typed entry reads these values as checked elements.
    impl PruvElement for [i64; 3] {}

    pub fn pruv_check_str(bytes: &PruvOwned<u8>) {
        if let Err(error) = ::std::str::from_utf8(bytes.as_slice()) {
            panic!("pruv: invalid representation: {} (str UTF-8, byte offset)", error.valid_up_to());
        }
    }

    // Preserve the existing checked insertion path for hosts using byte-buffer elements.
    impl PruvElement for PruvOwned<u8> {
        fn pruv_check(&self) { pruv_check_str(self); }
    }
    impl PruvElement for PruvText {}

    /// An owned ABI String. Its initialized bytes are always UTF-8.
    #[repr(transparent)]
    pub struct PruvText(PruvOwned<u8>);

    impl From<&str> for PruvText {
        fn from(s: &str) -> Self { Self(PruvOwned::from_slice(s.as_bytes())) }
    }

    impl From<String> for PruvText {
        fn from(s: String) -> Self {
            if s.capacity() == 0 || s.capacity() as u64 > 1u64 << 40 {
                return Self::from(s.as_str());
            }
            // This marker is only defined when the runtime uses the Rust allocator.
            unsafe extern "C" { fn pruv_runtime_rust_allocator_v2(); }
            let _ = ::std::hint::black_box(pruv_runtime_rust_allocator_v2 as unsafe extern "C" fn());
            let mut bytes = ::std::mem::ManuallyDrop::new(s.into_bytes());
            let raw = PruvOwnedRaw { data: bytes.as_mut_ptr(), len: bytes.len() as i64, cap: bytes.capacity() as i64 };
            Self(PruvOwned { raw, element: ::std::marker::PhantomData })
        }
    }

    impl PruvText {
        pub fn from_utf8(bytes: &[u8]) -> Result<Self, ::std::str::Utf8Error> {
            ::std::str::from_utf8(bytes).map(Self::from)
        }
        /// # Safety
        /// The caller transfers an exclusively owned, valid Pruv String result or field.
        pub unsafe fn from_pruv(raw: PruvOwnedRaw) -> Self { Self(unsafe { PruvOwned::from_pruv(raw) }) }
        pub fn as_str(&self) -> &str { unsafe { ::std::str::from_utf8_unchecked(self.0.as_slice()) } }
        pub fn as_slice(&self) -> &[u8] { self.0.as_slice() }
        pub fn len(&self) -> usize { self.0.len() }
        pub fn capacity(&self) -> usize { self.0.capacity() }
        pub fn into_string(self) -> String {
            let raw = self.into_raw();
            unsafe { String::from_utf8_unchecked(super::pruv__adopt_vec(raw.data, raw.len, raw.cap)) }
        }
        pub fn as_raw(&self) -> &PruvOwnedRaw { &self.0.raw }
        pub fn into_raw(self) -> PruvOwnedRaw { self.0.into_raw() }
    }

    impl ::std::ops::Deref for PruvText {
        type Target = str;
        fn deref(&self) -> &str { self.as_str() }
    }

    impl PruvOwned<u8> {
        pub fn from_str(s: &str) -> PruvText { PruvText::from(s) }
    }
"##;

const OWNED_V1: &str = r##"// P12f: in a module whose name starts with the reserved `pruv_` prefix, so no user type can collide with it.
pub mod pruv_owned {
    #[repr(C)]
    pub struct PruvOwnedRaw { pub data: *mut u8, pub len: i64, pub cap: i64 }

    #[allow(dead_code)]
    unsafe extern "C" {
        static pruv_owned_abi_version: i64;
        fn pruv_owned_alloc_v1(cap: i64, size: i64, align: i64) -> *mut u8;
        fn pruv_owned_free_v1(data: *mut u8, cap: i64, size: i64, align: i64);
        fn pruv_owned_check_v1(d: *const PruvOwnedRaw, size: i64, align: i64);
    }

    #[allow(dead_code)]
    #[repr(transparent)]
    pub struct PruvOwned<T: Copy> {
        raw: PruvOwnedRaw,
        element: ::std::marker::PhantomData<T>,
    }

    #[allow(dead_code)]
    impl<T: Copy> PruvOwned<T> {
        const SIZE: i64 = ::std::mem::size_of::<T>() as i64;
        const ALIGN: i64 = ::std::mem::align_of::<T>() as i64;

        pub fn with_capacity(cap: usize) -> Self {
            assert_eq!(unsafe { pruv_owned_abi_version }, 1);
            assert!(Self::SIZE > 0, "zero-sized elements are unsupported");
            let cap = i64::try_from(cap).expect("capacity exceeds i64");
            let data = unsafe { pruv_owned_alloc_v1(cap, Self::SIZE, Self::ALIGN) };
            Self { raw: PruvOwnedRaw { data, len: 0, cap }, element: ::std::marker::PhantomData }
        }

        pub fn from_slice(src: &[T]) -> Self {
            let mut result = Self::with_capacity(src.len());
            if !src.is_empty() {
                unsafe { src.as_ptr().copy_to_nonoverlapping(result.raw.data.cast(), src.len()) };
                result.raw.len = src.len() as i64;
            }
            result
        }

        pub fn push(&mut self, value: T) {
            assert!(self.len() < self.capacity(), "owned buffer is full");
            unsafe { self.raw.data.cast::<T>().add(self.len()).write(value) };
            self.raw.len += 1;
        }

        pub fn len(&self) -> usize { self.raw.len as usize }
        pub fn capacity(&self) -> usize { self.raw.cap as usize }
        pub fn as_slice(&self) -> &[T] {
            if self.len() == 0 { return &[]; }
            unsafe { ::std::slice::from_raw_parts(self.raw.data.cast(), self.len()) }
        }

        pub fn into_raw(self) -> PruvOwnedRaw {
            let this = ::std::mem::ManuallyDrop::new(self);
            PruvOwnedRaw { data: this.raw.data, len: this.raw.len, cap: this.raw.cap }
        }

        /// # Safety
        /// Transfer exclusive ownership of an ABI allocation with T's layout
        /// and a prefix of len initialized, valid T values.
        pub unsafe fn from_raw(raw: PruvOwnedRaw) -> Self {
            assert_eq!(unsafe { pruv_owned_abi_version }, 1);
            unsafe { pruv_owned_check_v1(&raw, Self::SIZE, Self::ALIGN) };
            Self { raw, element: ::std::marker::PhantomData }
        }

        /// # Safety
        /// `raw` is a descriptor the linked Pruv code hands over (a result or result field). LG-LLVM-DEBT-3: the Pruv
        /// runtime checks allocation sizes and clamps growth to cap <= 2^40 for every vector element kind
        /// and for [u8]/String blocks. A transferred input already satisfies the descriptor bounds; pushes keep len <= cap and Pruv typing keeps valid T values. Only the O(1)
        /// ownership fact stays checked inline: a cap 0 descriptor owns nothing, so its data must be null (Drop frees
        /// a non-null data).
        #[doc(hidden)]
        pub unsafe fn from_pruv(raw: PruvOwnedRaw) -> Self {
            assert!(raw.cap != 0 || raw.data.is_null(), "pruv: invalid representation: 0 (owned capacity with data)");
            Self { raw, element: ::std::marker::PhantomData }
        }
    }

    impl<T: Copy> Drop for PruvOwned<T> {
        fn drop(&mut self) {
            unsafe { pruv_owned_free_v1(self.raw.data, self.raw.cap, Self::SIZE, Self::ALIGN) };
        }
    }
}"##;

const PRUV_STRINGS: &str = r##"#[allow(dead_code)]
pub mod pruv_strings {
    use super::pruv_owned::PruvOwnedRaw;
    use ::std::alloc::{alloc, dealloc, handle_alloc_error, Layout};

    // The outer allocation contains Pruv (data, len, cap) slots.
    pub struct PruvStrings {
        raw: PruvOwnedRaw,
    }

    impl PruvStrings {
        fn slots_layout(cap: usize) -> Layout {
            Layout::from_size_align(cap.checked_mul(24).expect("string slot capacity overflow"), 8)
                .expect("invalid string slot layout")
        }

        fn bytes_layout(cap: usize) -> Layout {
            Layout::from_size_align(cap, 1).expect("invalid string byte layout")
        }

        fn allocate(layout: Layout) -> *mut u8 {
            let data = unsafe { alloc(layout) };
            if data.is_null() { handle_alloc_error(layout); }
            data
        }

        pub(super) fn with_capacity(cap: usize) -> Self {
            if cap == 0 { return Self::default(); }
            let data = Self::allocate(Self::slots_layout(cap));
            Self { raw: PruvOwnedRaw { data, len: 0, cap: cap as i64 } }
        }

        pub fn len(&self) -> usize { self.raw.len as usize }
        pub fn is_empty(&self) -> bool { self.len() == 0 }

        fn slots(&self) -> &[[i64; 3]] {
            if self.is_empty() { return &[]; }
            unsafe { ::std::slice::from_raw_parts(self.raw.data.cast(), self.len()) }
        }

        fn slot_str(&self, &[data, len, _]: &[i64; 3]) -> &str {
            if len == 0 { return ""; }
            unsafe {
                ::std::str::from_utf8_unchecked(::std::slice::from_raw_parts(data as *const u8, len as usize))
            }
        }

        pub fn get(&self, i: usize) -> Option<&str> {
            self.slots().get(i).map(|slot| self.slot_str(slot))
        }

        pub fn iter(&self) -> impl ExactSizeIterator<Item = &str> + '_ {
            self.slots().iter().map(|slot| self.slot_str(slot))
        }

        /// # Safety
        /// Transfer exclusive ownership of a Pruv descriptor and its initialized slots.
        /// Allocations must use the Rust allocator with the slot and byte layouts above.
        pub unsafe fn from_pruv(raw: PruvOwnedRaw) -> Self {
            unsafe extern "C" { fn pruv_runtime_rust_allocator_v2(); }
            let _ = ::std::hint::black_box(pruv_runtime_rust_allocator_v2 as unsafe extern "C" fn());
            assert!(raw.cap != 0 || raw.data.is_null(), "pruv: owned capacity zero with data");
            assert!(0 <= raw.len && raw.len <= raw.cap, "pruv: bad Vec<String> length");
            Self { raw }
        }

        pub fn into_raw(self) -> PruvOwnedRaw {
            ::std::mem::ManuallyDrop::new(self).view()
        }

        pub fn view(&self) -> PruvOwnedRaw {
            PruvOwnedRaw { data: self.raw.data, len: self.raw.len, cap: self.raw.cap }
        }
    }

    // Exclusive owner of its blocks (as Vec<String> is), so it moves and shares across threads like Vec<String>.
    unsafe impl Send for PruvStrings {}
    unsafe impl Sync for PruvStrings {}

    impl Default for PruvStrings {
        fn default() -> Self {
            Self { raw: PruvOwnedRaw { data: ::std::ptr::null_mut(), len: 0, cap: 0 } }
        }
    }

    impl Clone for PruvStrings {
        fn clone(&self) -> Self {
            let mut result = Self::with_capacity(self.len());
            let slots = result.raw.data.cast::<[i64; 3]>();
            for (i, value) in self.iter().enumerate() {
                let len = value.len() as i64;
                let slot = if value.is_empty() {
                    [0; 3]
                } else {
                    let data = Self::allocate(Self::bytes_layout(value.len()));
                    unsafe { value.as_ptr().copy_to_nonoverlapping(data, value.len()) };
                    [data as i64, len, len]
                };
                unsafe { slots.add(i).write(slot) };
                result.raw.len += 1;
            }
            result
        }
    }

    impl ::std::fmt::Debug for PruvStrings {
        fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
            f.debug_list().entries(self.iter()).finish()
        }
    }

    impl ::std::ops::Index<usize> for PruvStrings {
        type Output = str;

        fn index(&self, i: usize) -> &str {
            self.slot_str(&self.slots()[i])
        }
    }

    impl Drop for PruvStrings {
        fn drop(&mut self) {
            for &[data, _, cap] in self.slots() {
                if cap > 0 {
                    unsafe { dealloc(data as *mut u8, Self::bytes_layout(cap as usize)) };
                }
            }
            if self.raw.cap > 0 {
                unsafe { dealloc(self.raw.data, Self::slots_layout(self.raw.cap as usize)) };
            }
        }
    }
}"##;

// LG-27 / PERFRM4-E3: Pruv buffers leave by moving them. Under PRUV_RUST_ALLOCATOR (the link below fails without it)
// a byte buffer is a std::alloc block of layout cap / 1 and a Vec<String> outer buffer one of cap * 24 / 8, the layouts
// String and Vec<String> use, so the host adopts them instead of copying. cap 0 owns nothing (the bytes, if any, are
// copied). Pruv strings are UTF-8 by construction.
const ADOPT_VEC: &str = r##"#[allow(dead_code, non_snake_case, unused)]
unsafe fn pruv__adopt_vec<T: ::core::marker::Copy>(data: *mut T, len: i64, cap: i64) -> ::std::vec::Vec<T> {
    unsafe extern "C" { fn pruv_runtime_rust_allocator_v2(); }
    let _ = ::std::hint::black_box(pruv_runtime_rust_allocator_v2 as unsafe extern "C" fn());
    assert!(0 <= len && len <= cap || cap == 0 && len >= 0, "pruv: bad owned buffer");
    if cap == 0 {
        if len == 0 { ::std::vec::Vec::new() } else { unsafe { ::std::slice::from_raw_parts(data, len as usize) }.to_vec() }
    } else {
        unsafe { ::std::vec::Vec::from_raw_parts(data, len as usize, cap as usize) }
    }
}"##;

const ADOPT: &str = r##"#[allow(dead_code, non_snake_case, unused)]
unsafe fn pruv__adopt_string(data: *mut u8, len: i64, cap: i64) -> ::std::string::String {
    unsafe { ::std::string::String::from_utf8_unchecked(pruv__adopt_vec(data, len, cap)) }
}"##;

const ADOPT_STRINGS: &str = r##"#[allow(dead_code, non_snake_case, unused)]
unsafe fn pruv__adopt_strings(raw: pruv_owned::PruvOwnedRaw) -> ::std::vec::Vec<::std::string::String> {
    let (data, len, cap) = (raw.data, raw.len, raw.cap);
    assert!(0 <= len && len <= cap && (cap == 0) == data.is_null() && data as usize % 8 == 0, "pruv: bad Vec<String> result");
    if cap == 0 { return ::std::vec::Vec::new(); }
    let slots = data.cast::<[i64; 3]>();
    if ::std::mem::size_of::<::std::string::String>() == 24 && ::std::mem::align_of::<::std::string::String>() == 8 {
        // each 24-byte slot is rewritten in place as the String that owns the same bytes
        let out = data.cast::<::std::string::String>();
        for i in 0..len as usize {
            let [p, l, c] = unsafe { slots.add(i).read() };
            unsafe { out.add(i).write(pruv__adopt_string(p as *mut u8, l, c)) };
        }
        unsafe { ::std::vec::Vec::from_raw_parts(out, len as usize, cap as usize) }
    } else {
        let v = (0..len as usize).map(|i| { let [p, l, c] = unsafe { slots.add(i).read() }; unsafe { pruv__adopt_string(p as *mut u8, l, c) } }).collect();
        unsafe { ::std::alloc::dealloc(data, ::std::alloc::Layout::from_size_align_unchecked(cap as usize * 24, 8)) };
        v
    }
}"##;

// LG7-7 (R-6f-12a): a `Vec<Vec<T>>` result. The outer Pruv buffer (layout cap * 24 / 8) holds each row's
// { ptr, len, cap }; with a 24 / 8 `Vec<T>` every slot is rewritten in place as the Vec that adopts the same row
// buffer (`row`: pruv__adopt_strings or pruv__adopt_vec), so neither rows nor String bytes are copied. The order of
// the words inside a Rust Vec is never assumed: each Vec is built by `row` and written whole. Any other Vec layout
// collects the adopted rows into a new outer buffer and frees the Pruv one.
const ADOPT_ROWS: &str = r##"#[allow(dead_code, non_snake_case, unused)]
unsafe fn pruv__adopt_rows<T>(raw: pruv_owned::PruvOwnedRaw, mut row: impl FnMut(pruv_owned::PruvOwnedRaw) -> ::std::vec::Vec<T>) -> ::std::vec::Vec<::std::vec::Vec<T>> {
    let (data, len, cap) = (raw.data, raw.len, raw.cap);
    assert!(0 <= len && len <= cap && (cap == 0) == data.is_null() && data as usize % 8 == 0, "pruv: bad Vec<Vec<T>> result");
    if cap == 0 { return ::std::vec::Vec::new(); }
    // each slot is a row header with the #[repr(C)] PruvOwnedRaw layout { data, len, cap }
    let slots = data.cast::<pruv_owned::PruvOwnedRaw>();
    let slot = |i: usize| unsafe { slots.add(i).read() };
    if ::std::mem::size_of::<::std::vec::Vec<T>>() == 24 && ::std::mem::align_of::<::std::vec::Vec<T>>() == 8 {
        let out = data.cast::<::std::vec::Vec<T>>();
        for i in 0..len as usize {
            let r = slot(i);
            unsafe { out.add(i).write(row(r)) };
        }
        unsafe { ::std::vec::Vec::from_raw_parts(out, len as usize, cap as usize) }
    } else {
        let v = (0..len as usize).map(|i| row(slot(i))).collect();
        unsafe { ::std::alloc::dealloc(data, ::std::alloc::Layout::from_size_align_unchecked(cap as usize * 24, 8)) };
        v
    }
}"##;

const ADOPT_VEC_DROP: &str = r#"#[allow(dead_code, non_snake_case)]
unsafe fn pruv__adopt_vec_drop<R, T>(data: *mut R, len: i64, cap: i64, adopt: impl FnMut(R) -> T) -> Vec<T> {
    unsafe extern "C" { fn pruv_runtime_rust_allocator_v2(); }
    let _ = ::std::hint::black_box(pruv_runtime_rust_allocator_v2 as unsafe extern "C" fn());
    if cap == 0 { return Vec::new(); }
    unsafe { Vec::from_raw_parts(data, len as usize, cap as usize) }.into_iter().map(adopt).collect()
}"#;

/// GAPFIX7B-N6 (GAPFIX-14c F4): the adopt helpers are printed only when the finished bindings text calls them (the
/// wrappers and public methods are decided first); a helper only another dropped helper calls goes too.
fn drop_unused_adopt(mut s: String) -> String {
    loop {
        let mut changed = false;
        for (block, calls) in [
            (ADOPT_ROWS, &["pruv__adopt_rows("][..]),
            (ADOPT_STRINGS, &["pruv__adopt_strings("][..]),
            (ADOPT, &["pruv__adopt_string("][..]),
            (ADOPT_VEC_DROP, &["pruv__adopt_vec_drop("][..]),
            (ADOPT_VEC, &["pruv__adopt_vec("][..]),
        ] {
            let Some(at) = s.find(block) else { continue };
            let end = at + block.len() + usize::from(s[at + block.len()..].starts_with('\n'));
            let rest = format!("{}{}", &s[..at], &s[end..]);
            if !calls.iter().any(|c| rest.contains(c)) {
                s = rest;
                changed = true;
            }
        }
        if !changed {
            return s;
        }
    }
}

// LMAPAU-P1 / LGLLVM2-C3: a read `&[String]` crosses without a per-call rebuild. Every String's ptr / len words sit at
// fixed offsets; when they are words 1 / 2 of the 24-byte String (the { cap, ptr, len } order of current rustc, probed
// once per process against a String whose three words differ), the buffer read from 8 bytes in is a run of Pruv
// { ptr, len, _ } descriptors. The third word (the next String's cap, past the buffer for the last) is never read on
// this path: the typed entry loads only the length word and a read Vec<String> element is read word by word.
// Any other layout returns None and the caller builds the views.
const STRINGS_VIEW: &str = r##"#[allow(dead_code, non_snake_case, unused)]
#[inline]
fn pruv__string_order() -> u8 {
    use ::std::sync::atomic::{AtomicU8, Ordering};
    static PRUV_STRING_ORDER: AtomicU8 = AtomicU8::new(0); // 0 unknown, 1 { cap, ptr, len }, 2 other
    let mut k = PRUV_STRING_ORDER.load(Ordering::Relaxed);
    if k == 0 {
        let mut s = ::std::string::String::with_capacity(3);
        s.push('a');
        k = 2;
        if ::std::mem::size_of::<::std::string::String>() == 24 && ::std::mem::align_of::<::std::string::String>() == 8 && s.capacity() != s.len() {
            let w: [usize; 3] = unsafe { ::std::mem::transmute_copy(&s) };
            if w == [s.capacity(), s.as_ptr() as usize, s.len()] { k = 1; }
        }
        PRUV_STRING_ORDER.store(k, Ordering::Relaxed);
    }
    k
}
#[allow(dead_code, non_snake_case, unused)]
#[inline]
fn pruv__strings_view(xs: &[::std::string::String]) -> ::std::option::Option<pruv_owned::PruvOwnedRaw> {
    if pruv__string_order() != 1 { return ::std::option::Option::None; }
    let n = xs.len() as i64;
    let data = if xs.is_empty() { ::std::ptr::null_mut() } else { unsafe { (xs.as_ptr() as *mut u8).add(8) } };
    ::std::option::Option::Some(pruv_owned::PruvOwnedRaw { data, len: n, cap: n })
}"##;

const ROWS_VIEW: &str = r##"// LG7-8 (R-6f-12b): a read `&Vec<Vec<T>>` crosses as an outer descriptor of row headers { ptr, len, len } built per
// call (on the stack up to 32 rows, else one heap block), each over the host row's own buffer: an i64 / bool row as is,
// a String row read from 8 bytes in under the { cap, ptr, len } String order (pruv__string_order; the cells' third
// words are never read, as LMAPAU-P1), else over per-cell views in one block. No row or String byte is copied. The
// outer and every row length are checked against 2^40 here; each String's length too in mode 2 (the entry's body
// reads cells in a way that does not check them at the read, llvmgen::nested_cell_reads); mode 1 leaves that to each
// cell read, and mode 0 (no cell read at all) neither checks nor views the cells. A failed check stops the
// process at once (exit 101): nothing built here owns memory, and no unwinding crosses the entry.
#[allow(dead_code, non_snake_case, unused)]
#[cold]
#[inline(never)]
fn pruv__rows_bad(n: usize, what: &str) -> ! {
    let _ = ::std::io::Write::write_fmt(&mut ::std::io::stderr(), format_args!("pruv: invalid representation: {} ({})\n", n, what));
    ::std::process::exit(101)
}
#[allow(dead_code, non_snake_case, unused)]
#[inline]
fn pruv__rows_slots(n: usize, s: &mut ::std::mem::MaybeUninit<[[i64; 3]; 32]>, h: &mut ::std::vec::Vec<[i64; 3]>) -> *mut [i64; 3] {
    if (n as u64) > (1u64 << 40) { pruv__rows_bad(n, "array length") }
    if n <= 32 { s.as_mut_ptr().cast() } else { h.reserve_exact(n); h.as_mut_ptr() }
}
#[allow(dead_code, non_snake_case, unused)]
#[inline]
fn pruv__rows_view<T>(rows: &[::std::vec::Vec<T>], s: &mut ::std::mem::MaybeUninit<[[i64; 3]; 32]>, h: &mut ::std::vec::Vec<[i64; 3]>) -> pruv_owned::PruvOwnedRaw {
    let n = rows.len();
    let d = pruv__rows_slots(n, s, h);
    for (i, r) in rows.iter().enumerate() {
        let l = r.len();
        if (l as u64) > (1u64 << 40) { pruv__rows_bad(l, "array length") }
        unsafe { d.add(i).write([if l == 0 { 0 } else { r.as_ptr() as i64 }, l as i64, l as i64]) };
    }
    pruv_owned::PruvOwnedRaw { data: if n == 0 { ::std::ptr::null_mut() } else { d.cast() }, len: n as i64, cap: n as i64 }
}
#[allow(dead_code, non_snake_case, unused)]
#[inline]
fn pruv__rows_view_s(rows: &[::std::vec::Vec<::std::string::String>], mode: u8, s: &mut ::std::mem::MaybeUninit<[[i64; 3]; 32]>, h: &mut ::std::vec::Vec<[i64; 3]>, c: &mut ::std::vec::Vec<[i64; 3]>) -> pruv_owned::PruvOwnedRaw {
    let n = rows.len();
    let d = pruv__rows_slots(n, s, h);
    // every row length (and in mode 2 every String length) is checked before the cell views are reserved
    let mut cells = 0usize;
    for r in rows {
        let l = r.len();
        if (l as u64) > (1u64 << 40) { pruv__rows_bad(l, "array length") }
        cells += l;
        if mode == 2 { for x in r { if (x.len() as u64) > (1u64 << 40) { pruv__rows_bad(x.len(), "str length") } } }
    }
    // mode 0: the body reads no cell, so a row's data word is never followed (no probe, no views)
    let views = mode != 0 && pruv__string_order() != 1;
    if views { c.reserve_exact(cells); }
    for (i, r) in rows.iter().enumerate() {
        let l = r.len();
        let data = if l == 0 { 0 } else if mode == 0 { r.as_ptr() as i64 } else if !views { unsafe { (r.as_ptr() as *const u8).add(8) as i64 } } else {
            // reserved above for every cell, so these pushes never move the block
            let at = c.len();
            for x in r { c.push(if x.is_empty() { [0; 3] } else { [x.as_ptr() as i64, x.len() as i64, x.len() as i64] }); }
            unsafe { c.as_ptr().add(at) as i64 }
        };
        unsafe { d.add(i).write([data, l as i64, l as i64]) };
    }
    pruv_owned::PruvOwnedRaw { data: if n == 0 { ::std::ptr::null_mut() } else { d.cast() }, len: n as i64, cap: n as i64 }
}"##;

const STRINGS_TAKE: &str = r##"// LMAPLY-P1: a taken Vec<String> moves its buffers instead of copying every String. Under PRUV_RUST_ALLOCATOR (the
// pruv__adopt_vec link marker) a Pruv byte buffer is a std::alloc block of layout cap / 1 and a Vec<String> outer
// buffer one of cap * 24 / 8, the layouts String and Vec<String> use (the inverse of pruv__adopt_strings). With the
// { cap, ptr, len } order each 24-byte slot is rewritten in place as the Pruv { data, len, cap } descriptor. Pruv's
// descriptor facts hold: len <= cap (String), cap 0 owns nothing so its data is null (the dangling pointer is
// dropped), cap <= 2^40 (a larger String is copied through the checked allocator, as before), and the text is UTF-8
// (String). The outer buffer gets capacity >= 1 (the take handoff finds its buffer by address).
#[allow(dead_code, non_snake_case, unused)]
fn pruv__strings_take(mut xs: ::std::vec::Vec<::std::string::String>) -> pruv_owned::PruvOwnedRaw {
    if pruv__string_order() != 1 {
        let mut w = pruv_owned::PruvOwned::<[i64; 3]>::with_capacity(xs.len().max(1));
        for pruv_elem in xs.iter() { let r = pruv_owned::PruvOwned::<u8>::from_str(pruv_elem).into_raw(); w.push([r.data as i64, r.len, r.cap]); }
        return w.into_raw();
    }
    unsafe extern "C" { fn pruv_runtime_rust_allocator_v2(); }
    let _ = ::std::hint::black_box(pruv_runtime_rust_allocator_v2 as unsafe extern "C" fn());
    if xs.capacity() == 0 { xs.reserve(1); }
    let mut xs = ::std::mem::ManuallyDrop::new(xs);
    let (n, cap) = (xs.len(), xs.capacity());
    let slots = xs.as_mut_ptr().cast::<[usize; 3]>();
    for i in 0..n {
        let [c, p, l] = unsafe { slots.add(i).read() };
        let d: [i64; 3] = if c == 0 {
            [0, 0, 0]
        } else if c > 1usize << 40 {
            let s: ::std::string::String = unsafe { ::std::mem::transmute([c, p, l]) };
            let r = pruv_owned::PruvOwned::<u8>::from_str(&s).into_raw();
            [r.data as i64, r.len, r.cap]
        } else {
            [p as i64, l as i64, c as i64]
        };
        unsafe { slots.cast::<[i64; 3]>().add(i).write(d) };
    }
    pruv_owned::PruvOwnedRaw { data: slots.cast::<u8>(), len: n as i64, cap: cap as i64 }
}"##;

fn strings_param(pre: &mut Vec<String>, w: &str, value: &str, take: bool, mixed: bool) {
    let view = |s: &str| {
        let descriptor = format!("if {s}.is_empty() {{ [0i64; 3] }} else {{ [{s}.as_ptr() as i64, {s}.len() as i64, {s}.len() as i64] }}");
        // A mixed typed entry skips the element walk for owned descriptors.
        // A borrowed String slice has no such invariant. Check it as we fill the slots.
        if mixed {
            let check = len_bound_stop(s).replace("(array length)", "(str length)");
            format!("{{ {check} {descriptor} }}")
        } else {
            descriptor
        }
    };
    if take {
        // capacity >= 1: the take handoff finds its buffer by address, so a later reserve must not start from null
        // LMAPLY-P1: the host buffers themselves (pruv__strings_take); a copy only off the { cap, ptr, len } order
        pre.push(format!("let mut {w} = pruv__strings_take({value});"));
    } else {
        // LMAPAU-P1 / C3: the host buffer itself when String is { cap, ptr, len } (checked once per process,
        // pruv__strings_view); otherwise PERFRM4-E3 / LMAPV views (up to 32 on the stack)
        // LG-LLVM-7: the stack array is written only on the fallback path (no 768-byte fill per call)
        pre.push(format!("let mut {w}_s: [[i64; 3]; 32];"));
        pre.push(format!("let {w}_h: ::std::vec::Vec<[i64; 3]>;"));
        if mixed {
            pre.push(len_bound_stop(value));
        }
        // A mixed entry may inspect capacity too, so provide complete descriptors there.
        let direct = if mixed {
            "::std::option::Option::<pruv_owned::PruvOwnedRaw>::None".into()
        } else {
            format!("pruv__strings_view({value})")
        };
        pre.push(format!("let {w} = if let ::std::option::Option::Some(pruv_v) = {direct} {{ pruv_v }} else {{ let {w}: &[[i64; 3]] = if {0}.len() <= 32 {{ {w}_s = [[0i64; 3]; 32]; for (pruv_slot, pruv_elem) in {w}_s.iter_mut().zip({0}.iter()) {{ *pruv_slot = {1}; }} &{w}_s[..{0}.len()] }} else {{ {w}_h = {0}.iter().map(|pruv_elem| {1}).collect(); &{w}_h }}; pruv_owned::PruvOwnedRaw {{ data: if {w}.is_empty() {{ ::std::ptr::null_mut() }} else {{ {w}.as_ptr() as *mut u8 }}, len: {w}.len() as i64, cap: {w}.len() as i64 }} }};", value, view("pruv_elem")));
    }
}

const HOST_FLUSH: &str = r##"#[unsafe(no_mangle)]
pub extern "C" fn pruv_host_flush() {
    let _ = ::std::io::Write::flush(&mut ::std::io::stdout());
}"##;

const HOST_FREE: &str = r##"#[unsafe(no_mangle)]
pub unsafe extern "C" fn pruv_host_free(data: *mut i64, len: i64) {
    unsafe { ::std::alloc::dealloc(data as *mut u8, ::std::alloc::Layout::from_size_align_unchecked((len as usize) * 8, 8)) };
}"##;

/// Number of i64 words in the external (pruv_abi_*) form (llvmgen.words).
fn words(tt: &TypeTable, ty: &str) -> Result<i64, String> {
    // the same (memoized) count as the wrapper generator, so both sides agree by construction
    crate::llvmgen::words(tt, ty).map(|n| n as i64)
}

/// Python's `tt.decls[name]` KeyError (str(e) == the quoted name).
fn decl<'a>(tt: &'a TypeTable, ty: &str) -> Result<&'a TypeDecl, String> {
    tt.decl(ty).ok_or_else(|| format!("'{}'", ty))
}

/// Whether the function name is mangled (it changes if it has a `[^A-Za-z0-9_]` character).
fn needs_mangling(n: &str) -> bool {
    n.chars().any(|c| !(c.is_ascii_alphanumeric() || c == '_'))
}

/// The LLVM host ABI emits a typed entry for every bound function.
// A C record can share the Rust binding type except for Option<E>: do not
// assume a niche or inspect an inactive Rust field.
fn typed_mirror<'a>(tt: &'a TypeTable, ty: &str) -> Option<&'a StructDecl> {
    crate::llvmgen::typed_record(tt, ty)
        .filter(|s| s.fields.iter().any(|f| f.ty.starts_with("option<")))
}

fn typed_copy(s: &StructDecl, source: &str, to_abi: bool) -> String {
    let prefix = if to_abi { "Pruv__" } else { "" };
    let (a, b) = if to_abi {
        ("::std::option::Option", "Pruv__EnumOption")
    } else {
        ("Pruv__EnumOption", "::std::option::Option")
    };
    let fields = s.fields.iter().map(|f| {
        let n = &f.name;
        if f.ty.starts_with("option<") {
            format!("{n}: match {source}.{n} {{ {a}::Some(x) => {b}::Some(x), {a}::None => {b}::None }}")
        } else { format!("{n}: {source}.{n}") }
    }).collect::<Vec<_>>();
    format!("{prefix}{} {{ {} }}", s.name, fields.join(", "))
}

fn typed_abi_name(f: &Function) -> String {
    format!("{}__typed", f.name)
}

fn rust_ty(t: &str, param: bool) -> String {
    if param && t == "array<f64>" {
        return "&[f64]".into();
    }
    if is_gopt(t) {
        // G3: ::std::option::Option<R(X)> / ::std::result::Result<R(X), i64>
        return rty(t, false);
    }
    if crate::gtype::is_tuple_name(t) {
        // P6: a scalar tuple crosses the binding as a native Rust tuple
        return rty(t, false);
    }
    if t == "f64" || crate::intwidth::is_narrow(t) || is_user_type(t) {
        return t.to_string();
    }
    match t {
        "i64" => "i64".to_string(),
        "bool" => "bool".to_string(),
        "unit" => "()".to_string(),
        "option" => "::std::option::Option<i64>".to_string(),
        "result" => "::std::result::Result<i64, i64>".to_string(),
        "array_u16" => (if param {
            "&[u16]"
        } else {
            "::std::vec::Vec<u16>"
        })
        .to_string(),
        "array_u8" => (if param {
            "&[u8]"
        } else {
            "::std::vec::Vec<u8>"
        })
        .to_string(),
        "array_bool" => (if param {
            "&[bool]"
        } else {
            "::std::vec::Vec<bool>"
        })
        .to_string(), // G2 A5
        "str" => (if param {
            "&str"
        } else {
            "::std::string::String"
        })
        .to_string(), // G2 B2
        _ => (if param {
            "&[i64]"
        } else {
            "::std::vec::Vec<i64>"
        })
        .to_string(),
    }
}

/// Rust statements that write the value `expr` (Copy) into the word array `arr` at `off`.
pub(crate) fn rs_ser(
    tt: &TypeTable,
    ty: &str,
    expr: &str,
    arr: &str,
    off: i64,
    ctr: &mut i64,
) -> Result<Vec<String>, String> {
    if crate::llvmgen::tuple_descriptor(tt, ty) {
        return Ok(vec![format!("{{ let raw = {expr}.as_raw(); {arr}[{off}..{off}+3].copy_from_slice(&[raw.data as i64, raw.len, raw.cap]); }}")]);
    }
    if crate::intwidth::is_narrow(ty) {
        return Ok(vec![format!("{}[{}] = ({}) as i64;", arr, off, expr)]);
    }
    if ty == "unit" {
        // LB8: zero words
        return Ok(Vec::new());
    }
    if is_gopt(ty) {
        // G3: the word array starts zeroed, so only the active words are written
        *ctr += 1;
        let v = format!("pruv__b{}", *ctr);
        let x = g_arg(ty);
        let inner = rs_ser(tt, x, &v, arr, off + 1, ctr)?.join(" ");
        if ty.starts_with("option<") {
            return Ok(vec![format!(
                "match {} {{ Some({}) => {{ {}[{}] = 1; {} }} None => {{ {}[{}] = 0; }} }}",
                expr, v, arr, off, inner, arr, off
            )]);
        }
        let err = rs_ser(tt, g_error(ty), &v, arr, off + 1 + words(tt, x)?, ctr)?.join(" ");
        return Ok(vec![format!(
            "match {} {{ Ok({}) => {{ {}[{}] = 1; {} }} Err({}) => {{ {}[{}] = 0; {} }} }}",
            expr, v, arr, off, inner, v, arr, off, err
        )]);
    }
    match ty {
        "f64" => return Ok(vec![format!("{arr}[{off}] = ({expr}).to_bits() as i64;")]),
        "i64" => return Ok(vec![format!("{}[{}] = {};", arr, off, expr)]),
        "bool" => return Ok(vec![format!("{}[{}] = ({}) as i64;", arr, off, expr)]),
        "option" | "result" => {
            *ctr += 1;
            let v = format!("pruv__b{}", *ctr);
            if ty == "option" {
                return Ok(vec![format!(
                    "match {} {{ Some({}) => {{ {}[{}] = 1; {}[{}] = {}; }} None => {{ {}[{}] = 0; {}[{}] = 0; }} }}",
                    expr, v, arr, off, arr, off + 1, v, arr, off, arr, off + 1
                )]);
            }
            return Ok(vec![format!(
                "match {} {{ Ok({}) => {{ {}[{}] = 1; {}[{}] = {}; }} Err({}) => {{ {}[{}] = 0; {}[{}] = {}; }} }}",
                expr, v, arr, off, arr, off + 1, v, v, arr, off, arr, off + 1, v
            )]);
        }
        _ => {}
    }
    match decl(tt, ty)? {
        TypeDecl::Struct(s) => {
            let mut out = Vec::new();
            let mut o = off;
            for f in &s.fields {
                out.extend(rs_ser(
                    tt,
                    &f.ty,
                    &format!("{}.{}", expr, f.name),
                    arr,
                    o,
                    ctr,
                )?);
                o += words(tt, &f.ty)?;
            }
            Ok(out)
        }
        TypeDecl::Enum(d) => {
            let mut arms: Vec<String> = Vec::new();
            let mut o = off + 1;
            for (k, v) in d.variants.iter().enumerate() {
                let mut names: Vec<String> = Vec::new();
                let mut stmts: Vec<String> = vec![format!("{}[{}] = {};", arr, off, k)];
                for f in &v.fields {
                    *ctr += 1;
                    let nm = format!("pruv__b{}", *ctr);
                    stmts.extend(rs_ser(tt, &f.ty, &nm, arr, o, ctr)?);
                    names.push(nm);
                    o += words(tt, &f.ty)?;
                }
                let pat = if names.is_empty() {
                    format!("{}::{}", d.name, v.name)
                } else {
                    format!("{}::{}({})", d.name, v.name, names.join(", "))
                };
                arms.push(format!("{} => {{ {} }}", pat, stmts.join(" ")));
            }
            Ok(vec![format!("match {} {{ {} }}", expr, arms.join(" "))])
        }
    }
}

/// Rust expression that rebuilds a ty value from the word array `arr` at `off` (safe constructors only).
pub(crate) fn rs_de(tt: &TypeTable, ty: &str, arr: &str, off: i64) -> Result<String, String> {
    if crate::llvmgen::tuple_descriptor(tt, ty) {
        let owner = if ty == "string" {
            "PruvText"
        } else {
            "PruvOwned"
        };
        return Ok(format!("pruv_owned::{owner}::from_pruv(pruv_owned::PruvOwnedRaw {{ data: {arr}[{off}] as *mut _, len: {arr}[{off}+1], cap: {arr}[{off}+2] }})"));
    }
    if crate::intwidth::is_narrow(ty) {
        return Ok(format!("{}[{}] as {}", arr, off, ty));
    }
    if ty == "unit" {
        // LB8: zero words
        return Ok("()".to_string());
    }
    if is_gopt(ty) {
        // G3
        let x = g_arg(ty);
        let mut xe = rs_de(tt, x, arr, off + 1)?;
        if ty == "result<vec<i64>>" {
            // K14-G2: the std Vec of the rs/rust output (pruv__adopt_vec copies a cap 0 static buffer)
            let (data, len, cap) = (off + 1, off + 2, off + 3);
            xe = format!("pruv__adopt_vec({arr}[{data}] as *mut i64, {arr}[{len}], {arr}[{cap}])");
        }
        if ty.starts_with("option<") {
            return Ok(format!(
                "(if {}[{}] != 0 {{ Some({}) }} else {{ None }})",
                arr, off, xe
            ));
        }
        let err = rs_de(tt, g_error(ty), arr, off + 1 + words(tt, x)?)?;
        return Ok(format!(
            "(if {}[{}] != 0 {{ Ok({}) }} else {{ Err({}) }})",
            arr, off, xe, err
        ));
    }
    match ty {
        "f64" => return Ok(format!("f64::from_bits({arr}[{off}] as u64)")),
        "i64" => return Ok(format!("{}[{}]", arr, off)),
        "bool" => return Ok(format!("({}[{}] != 0)", arr, off)),
        "option" => {
            return Ok(format!(
                "(if {}[{}] != 0 {{ Some({}[{}]) }} else {{ None }})",
                arr,
                off,
                arr,
                off + 1
            ));
        }
        "result" => {
            return Ok(format!(
                "(if {}[{}] != 0 {{ Ok({}[{}]) }} else {{ Err({}[{}]) }})",
                arr,
                off,
                arr,
                off + 1,
                arr,
                off + 1
            ));
        }
        _ => {}
    }
    match decl(tt, ty)? {
        TypeDecl::Struct(s) => {
            let mut parts: Vec<String> = Vec::new();
            let mut o = off;
            for f in &s.fields {
                let value = if crate::llvmgen::host_owned_result_record(tt, ty) {
                    match f.ty.as_str() {
                        "char" if s.sealed => format!("char::from_u32({arr}[{o}] as u32).unwrap()"),
                        "string" => format!("pruv__adopt_string({arr}[{o}] as *mut u8, {arr}[{}], {arr}[{}])", o+1, o+2),
                        "option<string>" => format!("if {arr}[{o}] != 0 {{ Some(pruv__adopt_string({arr}[{}] as *mut u8, {arr}[{}], {arr}[{}])) }} else {{ None }}", o+1, o+2, o+3),
                        "vec<string>" => {
                            let adopt = if s.sealed { "pruv_strings::PruvStrings::from_pruv" } else { "pruv__adopt_strings" };
                            format!("{adopt}(pruv_owned::PruvOwnedRaw {{ data: {arr}[{o}] as *mut u8, len: {arr}[{}], cap: {arr}[{}] }})", o+1, o+2)
                        }
                        t if t == "array_u8" || s.sealed && matches!(t, "array_bool" | "array") || crate::gtype::key_is_scalar_vec(t) || crate::llvmgen::host_plain_record_vector(tt, t).is_some() => format!("pruv__adopt_vec({arr}[{o}] as *mut _, {arr}[{}], {arr}[{}])", o+1, o+2),
                        _ => rs_de(tt, &f.ty, arr, o)?,
                    }
                } else {
                    rs_de(tt, &f.ty, arr, o)?
                };
                parts.push(format!("{}: {}", f.name, value));
                o += words(tt, &f.ty)?;
            }
            if crate::gtype::is_tuple_name(&s.name) {
                // P6: rebuild a native tuple; the fields are "0", "1", ..
                let vals: Vec<&str> = parts
                    .iter()
                    .map(|p| p.split_once(": ").map_or(p.as_str(), |x| x.1))
                    .collect();
                return Ok(format!("({})", vals.join(", ")));
            }
            if s.sealed && s.fields.is_empty() {
                parts.push("pruv_seal: ()".into());
            }
            Ok(format!("{} {{ {} }}", s.name, parts.join(", ")))
        }
        TypeDecl::Enum(d) => {
            let mut arms: Vec<String> = Vec::new();
            let mut o = off + 1;
            for (k, v) in d.variants.iter().enumerate() {
                let mut args: Vec<String> = Vec::new();
                for f in &v.fields {
                    args.push(rs_de(tt, &f.ty, arr, o)?);
                    o += words(tt, &f.ty)?;
                }
                let tail = if args.is_empty() {
                    String::new()
                } else {
                    format!("({})", args.join(", "))
                };
                arms.push(format!("{} => {}::{}{},", k, d.name, v.name, tail));
            }
            Ok(format!(
                "(match {}[{}] {{ {} _ => ::std::unreachable!() }})",
                arr,
                off,
                arms.join(" ")
            ))
        }
    }
}

/// Check non-array inout parameters for the selected host ABI.
pub fn struct_inout_abi_error(
    prog: &Program,
    entries_only: bool,
    g4: Option<&crate::modules::G4>,
) -> Option<crate::diagnostic::PruvError> {
    struct_inout_abi_error_at(prog, entries_only, g4).map(|(_, e)| e)
}

fn struct_inout_abi_error_at(
    prog: &Program,
    entries_only: bool,
    g4: Option<&crate::modules::G4>,
) -> Option<(usize, crate::diagnostic::PruvError)> {
    let tt = crate::emit_common::make_type_table(prog);
    for (i, f) in prog.functions.iter().enumerate() {
        let meta = prog.explicit.as_ref().and_then(|e| e.fns.get(i));
        let host = meta.is_some_and(|m| m.host_entry)
            || g4
                .and_then(|g| g.fn_meta.get(i))
                .is_some_and(|m| m.host_entry);
        if host
            && prog.raw_entries.as_deref() == Some("c")
            && std::iter::once(&f.ret)
                .chain(f.params.iter().map(|p| &p.ty))
                .any(|t| {
                    crate::gtype::dependencies(&GType::from_key(t))
                        .iter()
                        .any(|n| matches!(tt.decl(n), Some(TypeDecl::Struct(s)) if s.sealed))
                })
        {
            return Some((
                i,
                crate::diagnostic::PruvError::new(
                    "codegen",
                    f.line,
                    f.col,
                    "unsupported_type",
                    "sealed records have no C ABI",
                    "",
                ),
            ));
        }
        if host && prog.raw_entries.as_deref() == Some("c") && f.params.iter().any(|p| p.by_ref) {
            // GAPFIX-14a S4a: a `ref S` entry parameter is `&S` for a Rust host; the C ABI has no borrowed record form
            let name = meta.map_or(f.name.as_str(), |m| m.disp.as_str());
            return Some((
                i,
                crate::diagnostic::PruvError::new(
                    "codegen",
                    f.line,
                    f.col,
                    "unsupported_type",
                    format!("host entry {name} takes a ref struct parameter, which has no C ABI"),
                    "use Rust raw_entries crate or unsafe",
                ),
            ));
        }
        if host
            && prog.raw_entries.as_deref() == Some("c")
            && (f.borrowed_result || crate::llvmgen::view_ret(f))
        {
            // R-6f-7 / GAPFIX-2: a view result (borrowed or static) is owned by no one, so the C handle has no way to say so
            let name = meta.map_or(f.name.as_str(), |m| m.disp.as_str());
            return Some((
                i,
                crate::diagnostic::PruvError::new(
                    "codegen",
                    f.line,
                    f.col,
                    "unsupported_type",
                    format!(
                        "host entry {name} returns a borrowed or static view, which has no C ABI"
                    ),
                    "use Rust raw_entries crate or unsafe",
                ),
            ));
        }
        if host
            && prog.raw_entries.as_deref() == Some("c")
            && f.params.iter().any(crate::llvmgen::host_inout_buffer)
        {
            // R-6g-14a (LG7-9): `&mut String` has no C ABI; only the typed entry of the Rust binding takes it
            let name = meta.map_or(f.name.as_str(), |m| m.disp.as_str());
            return Some((
                i,
                crate::diagnostic::PruvError::new(
                    "codegen",
                    f.line,
                    f.col,
                    "unsupported_type",
                    format!(
                        "host entry {name} takes an inout {} parameter, which has no C ABI",
                        if f.params
                            .iter()
                            .any(|p| p.mode_pos.is_some() && p.ty == "string")
                        {
                            "String"
                        } else {
                            "Vec<i64>"
                        }
                    ),
                    "use Rust raw_entries crate or unsafe",
                ),
            ));
        }
        if entries_only && !host {
            continue;
        }
        if f.params.iter().enumerate().any(|(j, p)| {
            p.mode_pos.is_some()
                && !GType::from_key(&p.ty).is_array()
                && !(host && crate::llvmgen::host_inout_buffer(p))
                && !(host
                    && !entries_only
                    && prog.raw_entries.as_deref() != Some("c")
                    && crate::llvmgen::float_signature(f, &tt)
                    && tt
                        .decl(&p.ty)
                        .is_some_and(|d| crate::emit_common::flat_abi_record(d, &tt.decls)))
                && !(host
                    && !entries_only
                    && prog.raw_entries.as_deref() != Some("c")
                    && j == 0
                    && (crate::llvmgen::host_state(&tt, p).is_some()
                        || crate::llvmgen::option_state(&tt, p)))
        }) {
            // before the plan, f.name already holds the source identity (crate::m::f), as Python's disp
            let name = meta.map_or(f.name.as_str(), |m| m.disp.as_str());
            let (message, fix) = if entries_only
                || host
                    && tt.raw_c
                    && f.params
                        .first()
                        .is_some_and(|p| p.mode_pos.is_some() && tt.is_struct(&p.ty))
            {
                (
                    format!("host entry {name} takes an inout struct, which has no C ABI"),
                    "use Rust raw_entries crate or unsafe",
                )
            } else {
                // The LLVM collection check validates nominal vector elements after the ABI check.
                let kind = if f.params.iter().any(|p| {
                    p.mode_pos.is_some()
                        && crate::gtype::key_is_collection(&p.ty)
                        && (host
                            || !(crate::gtype::key_is_owned_descriptor(&p.ty)
                        || crate::llvmgen::native_vec_elem(&p.ty).is_some()
                        || p.ty.starts_with("hashmap<")
                        // Internal sets mutate the same stable handle, never the caller's slot.
                        || matches!(p.ty.as_str(), "hashset<i64>" | "hashset<string>")))
                }) {
                    "collection"
                } else if host {
                    "struct"
                } else {
                    continue;
                };
                (
                    format!("{name} has an inout {kind} parameter, which needs the Rust backend"),
                    "use the Rust backend",
                )
            };
            return Some((
                i,
                crate::diagnostic::PruvError::new(
                    "codegen",
                    f.line,
                    f.col,
                    "unsupported_type",
                    message,
                    fix,
                ),
            ));
        }
    }
    None
}

/// The host ABI cannot transfer ownership of an array parameter.
pub fn take_array_abi_error(
    prog: &Program,
    g4: Option<&crate::modules::G4>,
) -> Option<crate::diagnostic::PruvError> {
    take_array_abi_error_at(prog, g4).map(|(_, e)| e)
}

/// The LLVM parameter check in declaration order, as Python gen_llvm: per function, take array first, then inout.
pub fn llvm_param_abi_error(
    prog: &Program,
    g4: Option<&crate::modules::G4>,
) -> Option<crate::diagnostic::PruvError> {
    match (
        take_array_abi_error_at(prog, g4),
        struct_inout_abi_error_at(prog, false, g4),
    ) {
        (Some((i, a)), Some((j, b))) => Some(if i <= j { a } else { b }),
        (a, b) => a.or(b).map(|(_, e)| e),
    }
}

/// Specialization erases record invariants and generic parameters. A concrete
/// layout alone cannot establish eligibility for the owned enum ABI.
pub fn enum_specialization_error(
    source: &Program,
    concrete: &Program,
    g4: Option<&crate::modules::G4>,
) -> Option<crate::diagnostic::PruvError> {
    g4?;
    if !source
        .types
        .iter()
        .any(|d| matches!(d, TypeDecl::Enum(_)) || crate::gtype::is_tuple_name(d.name()))
    {
        return None;
    }
    fn positions(f: &Function) -> impl Iterator<Item = &String> {
        std::iter::once(&f.ret).chain(f.params.iter().map(|p| &p.ty))
    }
    let before = crate::emit_common::make_type_table(source);
    let after = crate::emit_common::make_type_table(concrete);
    let meta = concrete.explicit.as_ref()?;
    for (entry, mark) in concrete
        .functions
        .iter()
        .zip(&meta.fns)
        .filter(|(_, m)| m.host_entry)
    {
        let Some(original) = source.functions.iter().find(|f| f.name == mark.disp) else {
            continue;
        };
        if positions(entry).zip(positions(original)).any(|(ty, src)| {
            crate::llvmgen::host_enum(&after, ty).is_some()
                && crate::llvmgen::host_enum(&before, src).is_none()
                || crate::llvmgen::host_tuple(&after, ty).is_some()
                    && crate::llvmgen::host_tuple(&before, src).is_none()
        }) {
            return Some(crate::diagnostic::PruvError::new(
                "codegen",
                original.line,
                original.col,
                "unsupported_type",
                format!(
                    "host entry {} has owned collections in its signature, which have no C ABI",
                    mark.disp
                ),
                "use the Rust backend",
            ));
        }
    }
    None
}

fn take_array_abi_error_at(
    prog: &Program,
    g4: Option<&crate::modules::G4>,
) -> Option<(usize, crate::diagnostic::PruvError)> {
    for (i, f) in prog.functions.iter().enumerate() {
        let meta = prog.explicit.as_ref().and_then(|e| e.fns.get(i));
        let host = meta.is_some_and(|m| m.host_entry)
            || g4
                .and_then(|g| g.fn_meta.get(i))
                .is_some_and(|m| m.host_entry);
        // LMAPAL-G3: a Rust host entry takes an owned [u8] (Vec<u8> descriptor); C entries and other arrays still refuse
        let bytes = prog.raw_entries.as_deref() != Some("c")
            && crate::llvmgen::host_take_bytes(f)
            && f.params
                .iter()
                .all(|p| !(p.take && GType::from_key(&p.ty).is_array()) || p.ty == "array_u8");
        if host
            && !bytes
            && f.params
                .iter()
                .any(|p| p.take && GType::from_key(&p.ty).is_array())
        {
            if f.params.iter().any(|p| p.take && p.ty == "array_u16") {
                return Some((
                    i,
                    crate::diagnostic::PruvError::new(
                        "codegen",
                        f.line,
                        f.col,
                        "small_int_unsupported",
                        crate::emit_common::SMALL_INT_HOST_MESSAGE,
                        "use the Rust backend",
                    ),
                ));
            }
            // before the plan, f.name already holds the source identity (crate::m::f), as Python's disp
            let name = meta.map_or(f.name.as_str(), |m| m.disp.as_str());
            return Some((
                i,
                crate::diagnostic::PruvError::new(
                    "codegen",
                    f.line,
                    f.col,
                    "unsupported_type",
                    format!("{name} has a take array parameter, which needs the Rust backend"),
                    "use the Rust backend",
                ),
            ));
        }
    }
    None
}

pub(crate) fn tuple_host_error(
    prog: &Program,
    g4: Option<&crate::modules::G4>,
) -> Option<crate::diagnostic::PruvError> {
    if !prog
        .types
        .iter()
        .any(|d| crate::gtype::is_tuple_name(d.name()))
    {
        return None;
    }
    fn invalid(
        ty: &str,
        tt: &TypeTable,
        seen: &mut std::collections::HashSet<String>,
    ) -> Option<(&'static str, String)> {
        for name in crate::gtype::dependencies(&GType::from_key(ty)) {
            if !seen.insert(name.clone()) {
                continue;
            }
            let Some(d) = tt.decl(&name) else {
                continue;
            };
            let tuple = crate::gtype::is_tuple_name(&name);
            let mut owned_error = None;
            for field in d.all_fields() {
                if tuple {
                    let component = GType::from_key(&field.ty);
                    if component.is_array() || component.is_collection() {
                        owned_error.get_or_insert_with(|| {
                            (
                                "tuple_llvm_owned",
                                format!(
                                    "tuple component {} is owned",
                                    crate::gtype::format_type(&component)
                                ),
                            )
                        });
                        continue;
                    }
                    if field.ty != "bool"
                        && !crate::intwidth::of(&field.ty).is_some_and(|w| !w.is_char())
                        && !matches!(tt.decl(&field.ty), Some(TypeDecl::Struct(_)))
                    {
                        return Some((
                            "tuple_host_unsupported",
                            format!(
                                "tuple component {} is not a host value type",
                                crate::gtype::format_type(&component)
                            ),
                        ));
                    }
                }
                if let Some(error) = invalid(&field.ty, tt, seen) {
                    return Some(error);
                }
            }
            if owned_error.is_some() {
                return owned_error;
            }
        }
        None
    }
    let tt = crate::emit_common::make_type_table(prog);
    for (i, f) in prog.functions.iter().enumerate() {
        if g4
            .and_then(|g| g.fn_meta.get(i))
            .is_some_and(|m| m.host_entry)
            || prog
                .explicit
                .as_ref()
                .and_then(|g| g.fns.get(i))
                .is_some_and(|m| m.host_entry)
        {
            let mut seen = std::collections::HashSet::new();
            if let Some((code, message)) = std::iter::once(&f.ret)
                .chain(f.params.iter().map(|p| &p.ty))
                .find_map(|ty| {
                    if prog.raw_entries.as_deref() != Some("c")
                        && crate::llvmgen::host_tuple(&tt, ty).is_some()
                    {
                        None
                    } else {
                        invalid(ty, &tt, &mut seen)
                    }
                })
            {
                return Some(crate::diagnostic::PruvError::new(
                    "codegen",
                    f.line,
                    f.col,
                    code,
                    message,
                    "use the Rust backend",
                ));
            }
        }
    }
    None
}

/// Both the LLVM backend and its bindings require a C ABI for host entries.
pub fn owned_collection_abi_error(
    prog: &Program,
    g4: Option<&crate::modules::G4>,
) -> Option<crate::diagnostic::PruvError> {
    let err = |line, col, message| {
        crate::diagnostic::PruvError::new(
            "codegen",
            line,
            col,
            "unsupported_type",
            message,
            "use the Rust backend",
        )
    };
    if let Some(e) = tuple_host_error(prog, g4).or_else(|| llvm_param_abi_error(prog, g4)) {
        return Some(e);
    }
    let tt = crate::emit_common::make_type_table(prog);
    let map_records = crate::emit_common::f64_map_records(prog);
    let vec_elems = crate::llvmgen::recursive_vec_elements(prog);
    for d in &prog.types {
        if let Some(tuple) = crate::llvmgen::host_tuple(&tt, d.name()) {
            // R-6s-3 already admits arrays and scalar vectors internally.
            if tuple
                .fields
                .iter()
                .any(|f| f.ty == "string" || crate::llvmgen::host_vec_struct(&tt, &f.ty).is_some())
            {
                let uses = |ty: &str| {
                    crate::gtype::dependencies(&GType::from_key(ty))
                        .iter()
                        .any(|n| n == d.name())
                };
                let mut admitted = false;
                let mut outside = prog
                    .types
                    .iter()
                    .flat_map(|t| t.all_fields())
                    .any(|f| uses(&f.ty));
                for (i, f) in prog.functions.iter().enumerate() {
                    let host = prog
                        .explicit
                        .as_ref()
                        .and_then(|m| m.fns.get(i))
                        .is_some_and(|m| m.host_entry)
                        || g4
                            .and_then(|m| m.fn_meta.get(i))
                            .is_some_and(|m| m.host_entry);
                    for ty in std::iter::once(&f.ret)
                        .chain(f.params.iter().map(|p| &p.ty))
                        .filter(|ty| uses(ty))
                    {
                        if host && ty == d.name() {
                            admitted = true;
                        } else {
                            outside = true;
                        }
                    }
                    crate::foreign_shim::walk_stmts(&f.body, &mut |node| {
                        if let crate::foreign_shim::Node::Let(l) = node {
                            outside |= uses(&l.ty);
                        }
                    });
                }
                if !admitted || outside {
                    return Some(crate::diagnostic::PruvError::new(
                        "codegen",
                        d.line(),
                        d.col(),
                        "tuple_llvm_owned",
                        format!(
                            "the tuple {} has owned components, which need the Rust backend (P12)",
                            crate::gtype::format_type(&GType::from_key(d.name()))
                        ),
                        "use the Rust backend, or keep owned values out of tuples",
                    ));
                }
                continue;
            }
        }
        if d.all_fields().iter().any(|f| {
            (f.ty == "string" && crate::gtype::is_tuple_name(d.name()))
                || crate::gtype::key_is_collection(&f.ty)
                    && !(matches!(d, TypeDecl::Struct(_))
                        && !crate::gtype::is_tuple_name(d.name())
                        && (crate::llvmgen::compound_map_type(&f.ty, &map_records)
                            || crate::llvmgen::native_string_map(&f.ty)))
                    && f.ty != "boxed_str"
                    && !crate::gtype::key_is_owned_descriptor(&f.ty)
                    && !crate::llvmgen::native_vec_elem(&f.ty)
                        .is_some_and(|elem| vec_elems.contains(elem))
        }) {
            if crate::gtype::is_tuple_name(d.name()) {
                // P6: an owned-component tuple is a Rust-backend type until P12 (native LLVM aggregates for scalars)
                let shown =
                    crate::gtype::format_type(&crate::gtype::GType::new(d.name(), Vec::new()));
                return Some(crate::diagnostic::PruvError::new(
                    "codegen",
                    d.line(),
                    d.col(),
                    "tuple_llvm_owned",
                    format!(
                        "the tuple {} has owned components, which need the Rust backend (P12)",
                        shown
                    ),
                    "use the Rust backend, or keep owned values out of tuples",
                ));
            }
            let name = prog
                .explicit
                .as_ref()
                .and_then(|e| e.tdisp.get(d.name()))
                .map_or(d.name(), String::as_str);
            return Some(err(
                d.line(),
                d.col(),
                format!(
                    "{} has owned collection fields, which need the Rust backend",
                    name
                ),
            ));
        }
    }
    for (i, f) in prog.functions.iter().enumerate() {
        let name = if let Some(g4) = g4 {
            g4.fn_meta
                .get(i)
                .filter(|m| m.host_entry)
                .map(|m| m.src_name.as_str())
        } else {
            prog.explicit
                .as_ref()
                .and_then(|e| e.fns.get(i))
                .filter(|m| m.host_entry)
                .map(|m| m.disp.as_str())
        };
        if let Some(name) = name {
            if f.ret == "option<array_u8>" {
                return Some(err(
                    f.line,
                    f.col,
                    format!("host entry {name} returns Option<[u8]>, which has no C ABI"),
                ));
            }
            let expanded = |ty: &str| {
                crate::llvmgen::option_record_vec_element(ty).is_some()
                    || crate::llvmgen::host_vec_enum(&tt, ty).is_some()
                    || crate::llvmgen::host_record_result(&tt, ty).is_some()
                    || crate::llvmgen::host_vec_struct(&tt, ty)
                        .is_some_and(crate::llvmgen::expanded_host_record)
                    || crate::llvmgen::enum_with_expanded_records(&tt, ty)
            };
            let roots = std::iter::once(f.ret.as_str())
                .chain(f.params.iter().map(|p| p.ty.as_str()))
                .filter(|ty| expanded(ty))
                .chain(
                    f.params
                        .iter()
                        .filter(|p| {
                            crate::llvmgen::host_record_param(&tt, p).is_some()
                                || crate::llvmgen::owning_record_option(&tt, &p.ty)
                        })
                        .map(|p| p.ty.as_str()),
                );
            for ty in abi_type_order(&tt, roots) {
                if let Some(index) = prog.types.iter().position(|d| d.name() == ty) {
                    let public = g4
                        .and_then(|g| g.ty_meta.get(index))
                        .map(|m| m.is_pub)
                        .or_else(|| prog.explicit.as_ref()?.type_pub.get(index).copied());
                    if public == Some(false) {
                        return Some(err(
                            f.line,
                            f.col,
                            format!("host entry {name} uses private record or enum {ty}"),
                        ));
                    }
                }
            }
            if f.params.iter().any(|p| {
                let ty = GType::from_key(&p.ty);
                crate::llvmgen::host_tuple(&tt,&p.ty).is_none() && crate::llvmgen::host_state(&tt, p).is_none() && crate::llvmgen::host_record_param(&tt, p).is_none() && ty.owner.is_none() && prog.types.iter().any(|d| {
                    matches!(d, TypeDecl::Struct(d)
                        if !d.sealed && d.name == ty.name && d.fields.iter().any(|f| f.ty == "array_u8"))
                })
            }) {
                return Some(err(f.line, f.col, format!("host entry {name} takes a struct with a [u8] field, which has no C ABI")));
            }
            if prog.raw_entries.as_deref() == Some("c")
                && f.params.iter().any(|p| p.take && p.ty == "string")
            {
                return Some(err(
                    f.line,
                    f.col,
                    format!("host entry {name} takes an owned String, which has no C ABI"),
                ));
            }
            if std::iter::once(&f.ret)
                .chain(f.params.iter().map(|p| &p.ty))
                .any(|ty| GType::from_key(ty).has_string_error())
            {
                return Some(err(f.line, f.col, format!("host entry {name} has a Result<_, String> in its signature, which has no C ABI")));
            }
            // L-LG11: a String in the Some / Ok slot of the result has a tagged C ABI (not as a parameter)
            // LG-27: a bare Vec<String> result is a descriptor of String descriptors (not under raw_entries "c")
            let map_kind = crate::llvmgen::host_map_params(f);
            let ret = Some(&f.ret).filter(|ty| {
                prog.raw_entries.as_deref() == Some("c")
                    || ty.as_str() != "result<vec<i64>>"
                        && crate::llvmgen::host_record_result(&tt, ty).is_none()
                        && !crate::llvmgen::host_owned_result_record(&tt, ty)
                        && !crate::llvmgen::native_option_result(&tt, ty)
                        && crate::llvmgen::host_string_sum(&tt, ty).is_none()
                        && !crate::llvmgen::host_vec_string_ret(f)
                        && crate::llvmgen::host_map_ret(f).is_none()
            });
            let mut work: Vec<_> = ret.into_iter().chain(f.params.iter().filter(|p| crate::llvmgen::host_state(&tt, p).is_none()
                && (prog.raw_entries.as_deref() == Some("c") || crate::llvmgen::host_record_param(&tt, p).is_none())
                // L-LG13: a sole Vec<String> parameter next to plain scalars has a descriptor C ABI
                && (prog.raw_entries.as_deref() == Some("c") || !crate::llvmgen::host_vec_string(f, p) && !crate::llvmgen::mixed_vec_string(&tt, f, p))
                // LGOPTSTR-L1: so does a read Option<String> one (present flag, ptr, len)
                && (prog.raw_entries.as_deref() == Some("c") || !crate::llvmgen::host_opt_string(f, p) && !crate::llvmgen::host_opt_vec_param(p)
                    && !crate::llvmgen::owning_record_option(&tt, &p.ty))
                // LG-MAP-L3 (LG16-L2): so does a read HashMap<String, V> one (a descriptor of entry views)
                && (prog.raw_entries.as_deref() == Some("c") || map_kind(p).is_none())
                // LG7-8 (R-6f-12b): a read Vec<Vec<T>> one (the binding's row views, no raw C symbol)
                && (prog.raw_entries.as_deref() == Some("c") || !crate::llvmgen::host_nested_param(f, p))).map(|p| &p.ty))
                .filter(|ty| prog.raw_entries.as_deref() == Some("c") || (crate::llvmgen::sealed_record(&tt, ty).is_none() && ty.as_str() != "vec<f64>" && crate::llvmgen::host_tuple(&tt, ty).is_none() && !crate::llvmgen::host_descriptor(&tt, ty) && crate::llvmgen::host_enum(&tt, ty).is_none()))
                .map(|ty| GType::from_key(ty)).collect();
            let mut seen = std::collections::HashSet::new();
            while let Some(ty) = work.pop() {
                if ty.is_collection() {
                    return Some(err(f.line, f.col, format!("host entry {name} has owned collections in its signature, which have no C ABI")));
                }
                work.extend(ty.args.iter().cloned());
                if ty.is_user_type() && seen.insert(ty.name.clone()) {
                    if let Some(d) = prog.types.iter().find(|d| d.name() == ty.name) {
                        work.extend(
                            d.all_fields()
                                .iter()
                                .map(|field| GType::from_key(&field.ty)),
                        );
                    }
                }
            }
        }
    }
    None
}

fn tuple_rust_ty(tt: &TypeTable, s: &StructDecl) -> String {
    let fields: Vec<_> = s
        .fields
        .iter()
        .map(|f| {
            if f.ty == "string" {
                return "pruv_owned::PruvText".into();
            }
            if !crate::llvmgen::tuple_descriptor(tt, &f.ty) {
                return rust_ty(&f.ty, false);
            }
            let elem = match f.ty.as_str() {
                "array" => "i64".into(),
                "array_u16" => "u16".into(),
                t => crate::llvmgen::host_vec_struct(tt, t)
                    .map(|s| format!("pruv_elements::{}", s.name))
                    .unwrap_or_else(|| {
                        crate::llvmgen::native_vec_elem(t)
                            .unwrap_or("u8")
                            .to_string()
                    }),
            };
            format!("pruv_owned::PruvOwned<{elem}>")
        })
        .collect();
    format!("({})", fields.join(", "))
}

fn host_records<'a>(f: &'a Function, tt: &'a TypeTable) -> impl Iterator<Item = &'a StructDecl> {
    let nested = std::iter::once(&f.ret)
        .chain(f.params.iter().map(|p| &p.ty))
        .filter_map(|ty| crate::llvmgen::host_enum(tt, ty))
        .flat_map(|e| &e.variants)
        .flat_map(|v| &v.fields)
        .filter_map(|f| {
            crate::llvmgen::host_vec_struct(tt, &f.ty)
                .or_else(|| crate::llvmgen::host_record_any(tt, &f.ty))
        });
    std::iter::once(
        crate::llvmgen::host_vec_struct(
            tt,
            crate::llvmgen::host_option_payload(&f.ret).unwrap_or(&f.ret),
        )
        .or_else(|| crate::llvmgen::entry_record_result(tt, f))
        .or_else(|| crate::llvmgen::enum_error_record(tt, &f.ret)),
    )
    .chain(f.params.iter().map(|p| {
        crate::llvmgen::host_vec_struct(tt, &p.ty)
            .or_else(|| crate::llvmgen::host_state(tt, p))
            .or_else(|| crate::llvmgen::host_record_param(tt, p))
    }))
    .flatten()
    .chain(nested)
    .chain(
        f.params
            .iter()
            .filter(|p| crate::llvmgen::owning_record_option(tt, &p.ty))
            .filter_map(|p| crate::llvmgen::host_record_any(tt, g_arg(&p.ty))),
    )
    .chain(
        std::iter::once(&f.ret)
            .filter(|t| crate::llvmgen::native_option_result(tt, t))
            .filter_map(|t| crate::llvmgen::host_record_any(tt, g_arg(t))),
    )
    .chain(
        std::iter::once(&f.ret)
            .chain(f.params.iter().map(|p| &p.ty))
            .filter_map(|t| crate::llvmgen::host_tuple(tt, t))
            .flat_map(|s| &s.fields)
            .filter_map(|f| crate::llvmgen::host_vec_struct(tt, &f.ty)),
    )
}

fn abi_type_order<'a>(tt: &'a TypeTable, roots: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    fn visit<'a>(
        tt: &'a TypeTable,
        ty: &'a str,
        seen: &mut std::collections::BTreeSet<&'a str>,
        out: &mut Vec<&'a str>,
    ) {
        if !seen.insert(ty) {
            return;
        }
        if let Some(elem) =
            crate::llvmgen::host_option_payload(ty).or_else(|| crate::llvmgen::native_vec_elem(ty))
        {
            visit(tt, elem, seen, out);
        } else if let Some(d) = tt.decl(ty) {
            for field in d.all_fields() {
                visit(tt, &field.ty, seen, out);
            }
        }
        out.push(ty);
    }
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for ty in roots {
        visit(tt, ty, &mut seen, &mut out);
    }
    out
}

fn abi_c_type(tt: &TypeTable, ty: &str) -> String {
    if let Some(payload) = crate::llvmgen::host_option_payload(ty) {
        if matches!(payload, "vec<i64>" | "vec<bool>") {
            return format!(
                "pruv_vec_option_{}",
                crate::llvmgen::native_vec_elem(payload).unwrap()
            );
        }
        return format!("pruv_option_{payload}");
    }
    if crate::llvmgen::host_record_any(tt, ty).is_some() {
        return format!("pruv_element_{ty}");
    }
    if crate::llvmgen::host_field_enum(tt, ty).is_some() {
        return ty.into();
    }
    match ty {
        "bool" | "u8" => "uint8_t",
        "i8" => "int8_t",
        "u16" => "uint16_t",
        "i16" => "int16_t",
        "u32" => "uint32_t",
        "i32" => "int32_t",
        "u64" | "usize" => "uint64_t",
        "i64" | "isize" => "int64_t",
        "f64" => "double",
        _ => "pruv_owned_v1",
    }
    .into()
}

fn abi_c_free(out: &mut String, tt: &TypeTable, ty: &str, field: &str, indent: &str) {
    if let Some(s) = crate::llvmgen::host_vec_struct_any(tt, ty) {
        out.push_str(&format!(
            "{indent}pruv_element_{}_free({field});\n{indent}{field} = (pruv_owned_v1){{0}};\n",
            s.name
        ));
    } else if crate::llvmgen::host_record_any(tt, ty).is_some() {
        out.push_str(&format!(
            "{indent}pruv_element_{ty}_free_fields(&{field});\n"
        ));
    } else if crate::llvmgen::host_option_payload(ty).is_some()
        || crate::llvmgen::host_enum(tt, ty).is_some()
    {
        let name = abi_c_type(tt, ty);
        out.push_str(&format!("{indent}{name}_free(&{field});\n"));
    } else if ty == "vec<string>" || crate::llvmgen::host_descriptor_any(tt, ty) || ty == "array_u8"
    {
        let (size, align) = crate::abi::owned_layout(ty, tt);
        if ty == "vec<string>" {
            out.push_str(&format!("{indent}for (int64_t i = 0; i < {field}.len; ++i) {{\n{indent}    pruv_owned_v1 *item = (pruv_owned_v1 *){field}.data + i;\n{indent}    pruv_owned_free_v1(item->data, item->cap, 1, 1);\n{indent}}}\n"));
        } else if let Some(e) =
            crate::llvmgen::native_vec_elem(ty).and_then(|t| crate::llvmgen::text_enum(tt, t))
        {
            let name = &e.name;
            out.push_str(&format!("{indent}for (int64_t i = 0; i < {field}.len; ++i) {{\n{indent}    {name}_free(({name} *){field}.data + i);\n{indent}}}\n"));
        }
        out.push_str(&format!("{indent}pruv_owned_free_v1({field}.data, {field}.cap, {size}, {align});\n{indent}{field} = (pruv_owned_v1){{0}};\n"));
    }
}

/// Leave the caller a valid, allocation-free value while converting a nested
/// state. Only leaves need Default. The entry layout excludes cycles and
/// invariants, and options and vectors stop recursion at None and empty.
fn empty_state(tt: &TypeTable, ty: &str) -> String {
    match tt.decl(ty) {
        Some(TypeDecl::Struct(s)) => {
            let fields = s
                .fields
                .iter()
                .map(|f| format!("{}: {}", f.name, empty_state(tt, &f.ty)))
                .collect::<Vec<_>>();
            format!("{ty} {{ {} }}", fields.join(", "))
        }
        Some(TypeDecl::Enum(e)) => {
            let v = &e.variants[0];
            let mut value = format!("{ty}::{}", v.name);
            if !v.fields.is_empty() {
                let fields = v
                    .fields
                    .iter()
                    .map(|f| empty_state(tt, &f.ty))
                    .collect::<Vec<_>>();
                value.push_str(&format!("({})", fields.join(", ")));
            }
            value
        }
        None => "::std::default::Default::default()".into(),
    }
}

/// Move an R-6p-21 ABI element into the ordinary Rust type. Both representations
/// have their own drop glue, so only the active variant and initialized fields move.
fn adopt_element(tt: &TypeTable, ty: &str, expr: &str) -> String {
    if let Some(payload) = crate::llvmgen::host_option_payload(ty) {
        let inner = adopt_element(tt, payload, "v");
        return format!("match {expr} {{ pruv_elements::PruvOption::Some(v) => Some({inner}), pruv_elements::PruvOption::None => None }}");
    }
    if let Some(s) = crate::llvmgen::host_record_any(tt, ty) {
        let fields = s
            .fields
            .iter()
            .map(|f| {
                format!(
                    "{}: {}",
                    f.name,
                    adopt_element(tt, &f.ty, &format!("{expr}.{}", f.name))
                )
            })
            .collect::<Vec<_>>();
        return format!("{ty} {{ {} }}", fields.join(", "));
    }
    if let Some(e) = crate::llvmgen::host_field_enum(tt, ty) {
        let arms = e
            .variants
            .iter()
            .map(|variant| {
                let v = &variant.name;
                if variant.fields.is_empty() {
                    return format!("pruv_elements::{ty}::{v} => {ty}::{v}");
                }
                let names = (0..variant.fields.len())
                    .map(|i| format!("v{i}"))
                    .collect::<Vec<_>>();
                let values = variant
                    .fields
                    .iter()
                    .zip(&names)
                    .map(|(f, name)| adopt_element(tt, &f.ty, name))
                    .collect::<Vec<_>>();
                format!(
                    "pruv_elements::{ty}::{v}({}) => {ty}::{v}({})",
                    names.join(", "),
                    values.join(", ")
                )
            })
            .collect::<Vec<_>>();
        return format!("match {expr} {{ {} }}", arms.join(", "));
    }
    let adopt = match ty {
        "string" => return format!("{expr}.into_string()"),
        "vec<string>" => "pruv__adopt_strings(raw)".into(),
        "array_u8" => "pruv__adopt_vec(raw.data, raw.len, raw.cap)".into(),
        t if crate::gtype::key_is_scalar_vec(t) => {
            "pruv__adopt_vec(raw.data.cast(), raw.len, raw.cap)".into()
        }
        // GAPFIX-13: a Vec<E> field of a value enum inside an adopted element (e.g. `Option<Vec<S>>` result)
        t if crate::llvmgen::host_vec_enum(tt, t).is_some()
            || crate::llvmgen::host_vec_struct_any(tt, t).is_some() =>
        {
            let elem = crate::llvmgen::native_vec_elem(t).unwrap();
            let inner = adopt_element(tt, elem, "v");
            format!("pruv__adopt_vec_drop(raw.data.cast::<pruv_elements::{elem}>(), raw.len, raw.cap, |v| {inner})")
        }
        _ => return expr.into(),
    };
    format!("{{ let raw = {expr}.into_raw(); {adopt} }}")
}

/// GAPFIX-14c5 A1-core: a pruv_conv expression used inside an entry wrapper (the helpers by their module names).
fn conv_expr_path(e: &str) -> String {
    format!("unsafe {{ use pruv_conv::*; use pruv_elements as pe; {e} }}")
}

/// GAPFIX-14c5 A1-core: a plain (Copy) type of the rs/rust output, which passes by value (codegen `ext` is the rest).
fn plain_ty(tt: &TypeTable, ty: &str, depth: usize) -> bool {
    if depth > 16 {
        return false;
    }
    if let Some(p) = crate::llvmgen::host_option_payload(ty) {
        return plain_ty(tt, p, depth + 1);
    }
    if ty == "string" || ty == "array_u8" || ty.starts_with("vec<") {
        return false;
    }
    match tt.decl(ty) {
        Some(TypeDecl::Struct(s)) => s.fields.iter().all(|f| plain_ty(tt, &f.ty, depth + 1)),
        Some(TypeDecl::Enum(e)) => e
            .variants
            .iter()
            .all(|v| v.fields.iter().all(|f| plain_ty(tt, &f.ty, depth + 1))),
        _ => true,
    }
}

/// GAPFIX-14c5 A1-core: the element type of a `Vec<R>` / `Vec<E>` whose mirror is a `pruv_elements` type.
fn mirror_vec_elem<'a>(tt: &TypeTable, ty: &'a str) -> Option<&'a str> {
    (crate::llvmgen::host_vec_struct_any(tt, ty).is_some()
        || crate::llvmgen::host_vec_enum(tt, ty).is_some())
    .then(|| crate::llvmgen::native_vec_elem(ty))
    .flatten()
}

/// GAPFIX-14c5 A1-core (DESIGN_A): a non-owning `pruv_elements` view of the hand value behind the reference `x`.
/// Every String / Vec buffer is the host's own (`{ptr, len, len}`); arrays that need the mirror element layout are
/// built once and kept in `k` until the call ends. The caller keeps the result in `ManuallyDrop` (review 1.9).
fn conv_view(
    tt: &TypeTable,
    shared: &std::collections::HashSet<&str>,
    ty: &str,
    x: &str,
) -> String {
    if let Some(p) = crate::llvmgen::host_option_payload(ty) {
        let inner = conv_view(tt, shared, p, "pruv_v");
        return format!("match {x} {{ ::std::option::Option::Some(pruv_v) => pe::PruvOption::Some({inner}), ::std::option::Option::None => pe::PruvOption::None }}");
    }
    if ty == "string" {
        return format!("view_str({x})");
    }
    // GAPFIX-27: the host String buffer itself (no per-call array) under the { cap, ptr, len } order
    if ty == "vec<string>" {
        return format!("view_strs(&mut *k, {x})");
    }
    if let Some(elem) = mirror_vec_elem(tt, ty) {
        let inner = conv_view(tt, shared, elem, "e");
        return format!("{{ pruv_ck({x}.len()); let a: ::std::vec::Vec<::std::mem::ManuallyDrop<_>> = {x}.iter().map(|e| ::std::mem::ManuallyDrop::new({inner})).collect(); keep(k, a) }}");
    }
    if ty == "array_u8" || ty.starts_with("vec<") {
        return format!("view_slice({x})");
    }
    if crate::llvmgen::host_record_any(tt, ty).is_some() {
        return if shared.contains(ty) {
            format!("unsafe {{ ::std::ptr::read({x}) }}")
        } else {
            format!("view_{ty}({x}, &mut *k)")
        };
    }
    if crate::llvmgen::host_field_enum(tt, ty).is_some() {
        return format!("view_{ty}({x}, &mut *k)");
    }
    format!("*{x}")
}

/// GAPFIX-23: whether the view text `v` (a `conv_view` / `conv_view_touch` result) builds an array kept in `k`, directly or
/// through the `view_<T>` of a record / enum it calls (`conv_module`).
fn view_keeps(
    tt: &TypeTable,
    shared: &std::collections::HashSet<&str>,
    v: &str,
    seen: &mut std::collections::HashSet<String>,
) -> bool {
    // GAPFIX-27: `view_strs` keeps an array only off the { cap, ptr, len } String order, but needs a `k` either way
    if v.contains("keep(k") || v.contains("view_strs(") {
        return true;
    }
    for (at, _) in v.match_indices("view_") {
        let name: String = v[at + 5..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if name.is_empty() || !seen.insert(name.clone()) {
            continue;
        }
        let inner: Vec<String> = match tt.decl(&name) {
            Some(TypeDecl::Struct(s)) => s
                .fields
                .iter()
                .map(|f| conv_view(tt, shared, &f.ty, "x"))
                .collect(),
            Some(TypeDecl::Enum(e)) => e
                .variants
                .iter()
                .flat_map(|var| var.fields.iter().map(|f| conv_view(tt, shared, &f.ty, "x")))
                .collect(),
            _ => continue,
        };
        if inner.iter().any(|t| view_keeps(tt, shared, t, seen)) {
            return true;
        }
    }
    false
}

/// Length checks on the original storage, without building a mirror. Bound the
/// expansion for shared record subtrees and fall back to a normal view for enums.
fn view_lengths(tt: &TypeTable, ty: &str, x: &str, budget: &mut usize) -> Option<String> {
    // Count only branches with checks. Scalar subtrees need no generated code.
    if !crate::elem_touch::reaches_buffer(tt, ty, &mut Default::default()) {
        return Some(String::new());
    }
    *budget = budget.checked_sub(1)?;
    if let Some(t) = crate::llvmgen::host_option_payload(ty) {
        let inner = view_lengths(tt, t, "pruv_part", budget)?;
        return Some(if inner.is_empty() {
            inner
        } else {
            format!("if let ::std::option::Option::Some(pruv_part) = {x} {{ {inner} }}")
        });
    }
    if ty == "string" || ty == "array_u8" || ty.starts_with("vec<") {
        let mut check = format!("pruv_ck({x}.len());");
        if ty.starts_with("vec<") {
            let elem = crate::llvmgen::native_vec_elem(ty)?;
            let inner = view_lengths(tt, elem, "pruv_elem", budget)?;
            if !inner.is_empty() {
                check.push_str(&format!(" for pruv_elem in {x}.iter() {{ {inner} }}"));
            }
        }
        return Some(check);
    }
    match tt.decl(ty) {
        Some(TypeDecl::Struct(s)) => s
            .fields
            .iter()
            .map(|f| view_lengths(tt, &f.ty, &format!("(&{x}.{})", f.name), budget))
            .collect(),
        _ => None,
    }
}

/// Only typed read records whose descriptors the LLVM adapter does not walk
/// may omit unused mirrors. All lengths are still checked, in declaration order.
fn direct_view(
    tt: &TypeTable,
    shared: &std::collections::HashSet<&str>,
    ty: &str,
    x: &str,
    touch: Option<&crate::elem_touch::Touch>,
) -> String {
    let Some(t) = touch.filter(|t| !t.is_all() && !shared.contains(ty)) else {
        return conv_view(tt, shared, ty, x);
    };
    let Some(record) = crate::llvmgen::host_record_any(tt, ty) else {
        return conv_view(tt, shared, ty, x);
    };
    if record.fields.iter().all(|f| {
        t.field(&f.name)
            .is_some_and(crate::elem_touch::Touch::is_all)
    }) {
        return conv_view(tt, shared, ty, x);
    }
    let fields = record
        .fields
        .iter()
        .map(|f| {
            let fx = format!("(&{x}.{})", f.name);
            let v = if let Some(ft) = t.field(&f.name) {
                direct_view(tt, shared, &f.ty, &fx, Some(ft))
            } else if let Some(checks) = view_lengths(tt, &f.ty, &fx, &mut 64) {
                format!("{{ {checks} {} }}", conv_blank(tt, shared, &f.ty, &fx))
            } else {
                conv_view(tt, shared, &f.ty, &fx)
            };
            format!("{}: {v}", f.name)
        })
        .collect::<Vec<_>>();
    format!("pe::{ty} {{ {} }}", fields.join(", "))
}

/// GAPFIX-21: `conv_view` limited to the parts of a read entry parameter that executed code reads (R-6f-9b touch,
/// without the EqOnly class: equality reads the bytes). An unread field gets a blank mirror value (an empty buffer, a
/// `None`, a record of blanks) instead of a view, so it costs no array build and no `Keep` allocation; an option read
/// only by its tag keeps the tag with a blank payload. The body never reads a blank part.
fn conv_view_touch(
    tt: &TypeTable,
    shared: &std::collections::HashSet<&str>,
    ty: &str,
    x: &str,
    t: &crate::elem_touch::Touch,
) -> String {
    use crate::elem_touch::SOME;
    // audit: a bufferless type is not analysed (its summary is empty), so it always keeps its real view
    if t.is_all() || !crate::elem_touch::reaches_buffer(tt, ty, &mut Default::default()) {
        return conv_view(tt, shared, ty, x);
    }
    if let Some(p) = crate::llvmgen::host_option_payload(ty) {
        let some = match t.field(SOME) {
            Some(pt) => conv_view_touch(tt, shared, p, "pruv_v", pt),
            None => conv_blank(tt, shared, p, "pruv_v"),
        };
        return format!("match {x} {{ ::std::option::Option::Some(pruv_v) => pe::PruvOption::Some({some}), ::std::option::Option::None => pe::PruvOption::None }}");
    }
    if let Some(elem) = mirror_vec_elem(tt, ty) {
        let inner = conv_view_touch(tt, shared, elem, "e", t);
        return format!("{{ pruv_ck({x}.len()); let a: ::std::vec::Vec<::std::mem::ManuallyDrop<_>> = {x}.iter().map(|e| ::std::mem::ManuallyDrop::new({inner})).collect(); keep(k, a) }}");
    }
    match tt.decl(ty) {
        Some(TypeDecl::Struct(s))
            if crate::llvmgen::host_record_any(tt, ty).is_some() && !shared.contains(ty) =>
        {
            let fields: Vec<_> = s
                .fields
                .iter()
                .map(|f| {
                    let fx = format!("(&{x}.{})", f.name);
                    let v = match t.field(&f.name) {
                        Some(ft) => conv_view_touch(tt, shared, &f.ty, &fx, ft),
                        None => conv_blank(tt, shared, &f.ty, &fx),
                    };
                    format!("{}: {v}", f.name)
                })
                .collect();
            format!("pe::{ty} {{ {} }}", fields.join(", "))
        }
        _ => conv_view(tt, shared, ty, x),
    }
}

/// GAPFIX-21: a valid mirror value for an unread part of the hand value `x`: no buffer is viewed or built (an empty
/// String / Vec, `None`, a record of blanks); scalars, plain records and enums keep their cheap view.
fn conv_blank(
    tt: &TypeTable,
    shared: &std::collections::HashSet<&str>,
    ty: &str,
    x: &str,
) -> String {
    if !crate::elem_touch::reaches_buffer(tt, ty, &mut Default::default()) {
        return conv_view(tt, shared, ty, x);
    }
    if crate::llvmgen::host_option_payload(ty).is_some() {
        return "pe::PruvOption::None".into();
    }
    if ty == "string" {
        return "view_str(\"\")".into();
    }
    if ty == "array_u8" || ty.starts_with("vec<") {
        return "blank_owned()".into();
    }
    // GAPFIX-24 audit: an unread enum keeps its tag, its payload buffers are blank (not viewed, so not checked)
    if crate::llvmgen::host_field_enum(tt, ty).is_some() && !shared.contains(ty) {
        return format!("blank_{ty}({x}, &mut *k)");
    }
    match tt.decl(ty) {
        Some(TypeDecl::Struct(s))
            if crate::llvmgen::host_record_any(tt, ty).is_some() && !shared.contains(ty) =>
        {
            let fields: Vec<_> = s
                .fields
                .iter()
                .map(|f| {
                    format!(
                        "{}: {}",
                        f.name,
                        conv_blank(tt, shared, &f.ty, &format!("(&{x}.{})", f.name))
                    )
                })
                .collect();
            format!("pe::{ty} {{ {} }}", fields.join(", "))
        }
        _ => conv_view(tt, shared, ty, x),
    }
}

/// GAPFIX-31: the shim view of host-view element `e` (record `elem`) whose nested record vectors `nested`
/// (llvmgen::host_view_nested) are the hand buffers themselves (`pruv__view_host`, host layout: the body reads them only
/// through `len` and the nested shims). Other fields keep their (touch-pruned) views.
fn hv_nested_view(
    tt: &TypeTable,
    shared: &std::collections::HashSet<&str>,
    elem: &str,
    nested: &[crate::llvmgen::HvNested],
    touch: Option<&crate::elem_touch::Touch>,
) -> String {
    let Some(TypeDecl::Struct(s)) = tt.decl(elem) else {
        return conv_view(tt, shared, elem, "e");
    };
    let fields: Vec<_> = s.fields.iter().map(|fd| {
        let fx = format!("(&e.{})", fd.name);
        let here: Vec<&crate::llvmgen::HvNested> = nested.iter().filter(|n| n.field == fd.name).collect();
        let v = if here.iter().any(|n| n.variant.is_none()) {
            format!("pruv__view_host({fx})")
        } else if !here.is_empty() && crate::llvmgen::host_option_payload(&fd.ty).is_some() {
            format!("match &e.{} {{ ::std::option::Option::Some(v0) => pe::PruvOption::Some(pruv__view_host(v0)), ::std::option::Option::None => pe::PruvOption::None }}", fd.name)
        } else if let (false, Some(en)) = (here.is_empty(), crate::llvmgen::host_field_enum(tt, &fd.ty)) {
            let name = &en.name;
            let arms: Vec<_> = en.variants.iter().map(|var| {
                if var.fields.is_empty() { return format!("{name}::{0} => pe::{name}::{0}", var.name); }
                let ns: Vec<_> = (0..var.fields.len()).map(|i| format!("v{i}")).collect();
                let vs: Vec<_> = var.fields.iter().enumerate().map(|(i, vf)| {
                    if here.iter().any(|n| n.variant.as_deref() == Some(var.name.as_str()) && n.at == i) { format!("pruv__view_host(v{i})") }
                    else { conv_view(tt, shared, &vf.ty, &ns[i]) }
                }).collect();
                format!("{name}::{}({}) => pe::{name}::{}({})", var.name, ns.join(", "), var.name, vs.join(", "))
            }).collect();
            format!("match &e.{} {{ {} }}", fd.name, arms.join(", "))
        } else {
            match touch {
                Some(t) if !t.is_all() => match t.field(&fd.name) {
                    Some(ft) => conv_view_touch(tt, shared, &fd.ty, &fx, ft),
                    None => conv_blank(tt, shared, &fd.ty, &fx),
                },
                _ => conv_view(tt, shared, &fd.ty, &fx),
            }
        };
        format!("{}: {v}", fd.name)
    }).collect();
    format!("pe::{elem} {{ {} }}", fields.join(", "))
}

/// GAPFIX-14c5 A1-core: move the hand value `x` into its `pruv_elements` mirror; every buffer moves (the
/// `pruv__strings_take` rule: Rust allocator, cap 0 -> null).
fn conv_move(
    tt: &TypeTable,
    shared: &std::collections::HashSet<&str>,
    ty: &str,
    x: &str,
) -> String {
    if let Some(p) = crate::llvmgen::host_option_payload(ty) {
        let inner = conv_move(tt, shared, p, "pruv_v");
        return format!("match {x} {{ ::std::option::Option::Some(pruv_v) => pe::PruvOption::Some({inner}), ::std::option::Option::None => pe::PruvOption::None }}");
    }
    if ty == "string" {
        return format!("text_in({x})");
    }
    if ty == "vec<string>" {
        return format!("{{ let pruv_m = {x}; pruv_ck(pruv_m.len()); vec_in(pruv_m.into_iter().map(text_in).collect::<::std::vec::Vec<PruvText>>()) }}");
    }
    if let Some(elem) = mirror_vec_elem(tt, ty) {
        let inner = conv_move(tt, shared, elem, "e");
        return format!("{{ let pruv_m = {x}; pruv_ck(pruv_m.len()); vec_in(pruv_m.into_iter().map(|e| {inner}).collect::<::std::vec::Vec<_>>()) }}");
    }
    if ty == "array_u8" || ty.starts_with("vec<") {
        return format!("vec_in({x})");
    }
    if crate::llvmgen::host_record_any(tt, ty).is_some() {
        return if shared.contains(ty) {
            x.to_string()
        } else {
            format!("move_{ty}({x})")
        };
    }
    if crate::llvmgen::host_field_enum(tt, ty).is_some() {
        return format!("move_{ty}({x})");
    }
    x.to_string()
}

const CONV_HELPERS: &str = r##"    use super::pruv_owned::{PruvOwned, PruvOwnedRaw, PruvText};
    use super::pruv_elements as pe;
    /// Arrays a view points into, kept until the entry call returns (their elements are views: never dropped).
    /// GAPFIX-21: each block is recorded as (pointer, bytes, align) and freed on drop, the first 8 inline, so keeping
    /// an array costs no allocation beyond the array itself.
    pub struct Keep { n: usize, inline: [(*mut u8, usize, usize); 8], more: ::std::vec::Vec<(*mut u8, usize, usize)> }
    impl Keep { pub fn new() -> Self { Keep { n: 0, inline: [(::std::ptr::null_mut(), 0, 1); 8], more: ::std::vec::Vec::new() } } }
    impl Drop for Keep {
        fn drop(&mut self) {
            for &(p, size, align) in self.inline[..self.n.min(8)].iter().chain(self.more.iter()) {
                unsafe { ::std::alloc::dealloc(p, ::std::alloc::Layout::from_size_align_unchecked(size, align)) };
            }
        }
    }
    /// GAPFIX-24 (GAPFIX23-B, LMAPWXWY-C1): every view builder checks the 2^40 length bound the proofs assume (the
    /// typed LLVM entries take these views unchecked). No unwinding: a panic would drop the views built so far and free
    /// the host's buffers, so the process stops at once (exit 101, as a Rust panic).
    #[inline(always)]
    pub fn pruv_ck(n: usize) { if (n as u64) > (1u64 << 40) { too_long(n) } }
    #[cold]
    #[inline(never)]
    fn too_long(n: usize) -> ! {
        // a failed stderr write must not panic (unwinding) either
        let _ = ::std::io::Write::write_fmt(&mut ::std::io::stderr(), format_args!("pruv: invalid representation: {} (len of owned buffer)\n", n));
        ::std::process::exit(101)
    }
    /// GAPFIX-24 (GAPFIX23-P1): a host-view shim checks the element's direct buffers at once (one branch: an OR of
    /// the lengths is above 2^40 whenever one length is; the exact check then names the first) and views them unchecked.
    #[inline(always)]
    pub fn pruv_ck_or<const N: usize>(ns: [usize; N]) { let mut m = 0usize; for n in ns { m |= n; } if (m as u64) > (1u64 << 40) { for n in ns { pruv_ck(n) } } }
    #[inline(always)]
    pub unsafe fn view_slice_u<T>(s: &[T]) -> PruvOwned<T> {
        let raw = PruvOwnedRaw { data: if s.is_empty() { ::std::ptr::null_mut() } else { s.as_ptr() as *mut u8 }, len: s.len() as i64, cap: s.len() as i64 };
        unsafe { PruvOwned::from_pruv(raw) }
    }
    #[inline(always)]
    pub unsafe fn view_str_u(s: &str) -> PruvText {
        let raw = PruvOwnedRaw { data: if s.is_empty() { ::std::ptr::null_mut() } else { s.as_ptr() as *mut u8 }, len: s.len() as i64, cap: s.len() as i64 };
        unsafe { PruvText::from_pruv(raw) }
    }
    pub unsafe fn keep<T: 'static>(k: &mut Keep, a: ::std::vec::Vec<::std::mem::ManuallyDrop<T>>) -> PruvOwned<T> {
        pruv_ck(a.len());
        let mut a = ::std::mem::ManuallyDrop::new(a);
        let raw = PruvOwnedRaw { data: if a.is_empty() { ::std::ptr::null_mut() } else { a.as_mut_ptr() as *mut u8 }, len: a.len() as i64, cap: a.len() as i64 };
        let bytes = a.capacity() * ::std::mem::size_of::<T>();
        if bytes != 0 {
            let block = (a.as_mut_ptr() as *mut u8, bytes, ::std::mem::align_of::<T>());
            if k.n < 8 { k.inline[k.n] = block; } else { k.more.push(block); }
            k.n += 1;
        }
        unsafe { PruvOwned::from_pruv(raw) }
    }
    pub unsafe fn view_slice<T>(s: &[T]) -> PruvOwned<T> {
        pruv_ck(s.len());
        let raw = PruvOwnedRaw { data: if s.is_empty() { ::std::ptr::null_mut() } else { s.as_ptr() as *mut u8 }, len: s.len() as i64, cap: s.len() as i64 };
        unsafe { PruvOwned::from_pruv(raw) }
    }
    pub unsafe fn view_str(s: &str) -> PruvText {
        pruv_ck(s.len());
        let raw = PruvOwnedRaw { data: if s.is_empty() { ::std::ptr::null_mut() } else { s.as_ptr() as *mut u8 }, len: s.len() as i64, cap: s.len() as i64 };
        unsafe { PruvText::from_pruv(raw) }
    }
    /// GAPFIX-27: a view of a read `Vec<String>` inside a viewed value with no per-call array. Under Rust's
    /// { cap, ptr, len } String order (probed once per process against a String whose three words differ) the host
    /// buffer read from 8 bytes in is a run of Pruv { ptr, len, _ } descriptors; the LLVM body reads a `vec<string>`
    /// element's ptr and len words only (LMAPAU-P1), never the third (the next String's cap, past the buffer for the
    /// last). Every length is checked against 2^40 (one OR, then the exact check names the first). Any other order
    /// keeps the collected views.
    pub unsafe fn view_strs(k: &mut Keep, s: &[::std::string::String]) -> PruvOwned<PruvText> {
        use ::std::sync::atomic::{AtomicU8, Ordering};
        static ORDER: AtomicU8 = AtomicU8::new(0); // 0 unknown, 1 { cap, ptr, len }, 2 other
        pruv_ck(s.len());
        let mut order = ORDER.load(Ordering::Relaxed);
        if order == 0 {
            let mut p = ::std::string::String::with_capacity(3);
            p.push('a');
            order = 2;
            if ::std::mem::size_of::<::std::string::String>() == 24 && ::std::mem::align_of::<::std::string::String>() == 8 && p.capacity() != p.len() {
                let w: [usize; 3] = unsafe { ::std::mem::transmute_copy(&p) };
                if w == [p.capacity(), p.as_ptr() as usize, p.len()] { order = 1; }
            }
            ORDER.store(order, Ordering::Relaxed);
        }
        if order != 1 {
            let a: ::std::vec::Vec<::std::mem::ManuallyDrop<PruvText>> = s.iter().map(|e| ::std::mem::ManuallyDrop::new(view_str(e))).collect();
            return keep(k, a);
        }
        let mut m = 0usize;
        for x in s { m |= x.len(); }
        if (m as u64) > (1u64 << 40) { for x in s { pruv_ck(x.len()) } }
        let data = if s.is_empty() { ::std::ptr::null_mut() } else { unsafe { (s.as_ptr() as *mut u8).add(8) } };
        unsafe { PruvOwned::from_pruv(PruvOwnedRaw { data, len: s.len() as i64, cap: s.len() as i64 }) }
    }
    /// GAPFIX-21: an empty buffer for a part the entry never reads.
    pub fn blank_owned<T>() -> PruvOwned<T> {
        unsafe { PruvOwned::from_pruv(PruvOwnedRaw { data: ::std::ptr::null_mut(), len: 0, cap: 0 }) }
    }
    pub fn text_in(s: ::std::string::String) -> PruvText { PruvText::from(s) }
    /// The Vec's own block moves (PRUV_RUST_ALLOCATOR: a Pruv buffer is a std::alloc block of cap * size / align).
    pub fn vec_in<T>(v: ::std::vec::Vec<T>) -> PruvOwned<T> {
        pruv_ck(v.len());
        let mut v = ::std::mem::ManuallyDrop::new(v);
        if v.capacity() == 0 || ::std::mem::size_of::<T>() == 0 {
            return unsafe { PruvOwned::from_pruv(PruvOwnedRaw { data: ::std::ptr::null_mut(), len: 0, cap: 0 }) };
        }
        if v.capacity() as u64 > 1u64 << 40 { v.shrink_to_fit(); }
        assert!(v.capacity() as u64 <= 1u64 << 40, "pruv: owned capacity above 2^40");
        unsafe extern "C" { fn pruv_runtime_rust_allocator_v2(); }
        let _ = ::std::hint::black_box(pruv_runtime_rust_allocator_v2 as unsafe extern "C" fn());
        unsafe { PruvOwned::from_pruv(PruvOwnedRaw { data: v.as_mut_ptr() as *mut u8, len: v.len() as i64, cap: v.capacity() as i64 }) }
    }
"##;

/// GAPFIX-14c5 A1-core: the `pruv_conv` module (hand type <-> `pruv_elements` mirror) for every mirrored record / enum.
fn conv_module(
    tt: &TypeTable,
    shared: &std::collections::HashSet<&str>,
    records: &std::collections::BTreeSet<&str>,
    enums: &[&crate::ast::EnumDecl],
) -> String {
    let mut o = String::from("#[allow(dead_code, non_snake_case, unused, unused_braces, unsafe_op_in_unsafe_fn, clippy::all)]\nmod pruv_conv {\n");
    o.push_str(CONV_HELPERS);
    for name in records {
        if shared.contains(name) {
            continue;
        }
        let Some(TypeDecl::Struct(s)) = tt.decl(name) else {
            continue;
        };
        let views: Vec<_> = s
            .fields
            .iter()
            .map(|f| {
                format!(
                    "{}: {}",
                    f.name,
                    conv_view(tt, shared, &f.ty, &format!("(&x.{})", f.name))
                )
            })
            .collect();
        // Field projections cannot shadow a conversion helper such as vec_in.
        let moves: Vec<_> = s
            .fields
            .iter()
            .map(|f| {
                format!(
                    "{}: {}",
                    f.name,
                    conv_move(tt, shared, &f.ty, &format!("x.{}", f.name))
                )
            })
            .collect();
        o.push_str(&format!("    pub unsafe fn view_{name}(x: &super::{name}, k: &mut Keep) -> pe::{name} {{ pe::{name} {{ {} }} }}\n", views.join(", ")));
        o.push_str(&format!(
            "    pub fn move_{name}(x: super::{name}) -> pe::{name} {{ pe::{name} {{ {} }} }}\n",
            moves.join(", ")
        ));
    }
    for e in enums {
        let name = &e.name;
        let (mut va, mut ma, mut ba) = (Vec::new(), Vec::new(), Vec::new());
        for v in &e.variants {
            if v.fields.is_empty() {
                ba.push(format!("super::{name}::{0} => pe::{name}::{0}", v.name));
                va.push(format!("super::{name}::{0} => pe::{name}::{0}", v.name));
                ma.push(format!("super::{name}::{0} => pe::{name}::{0}", v.name));
                continue;
            }
            let ns: Vec<_> = (0..v.fields.len()).map(|i| format!("v{i}")).collect();
            let vv: Vec<_> = v
                .fields
                .iter()
                .zip(&ns)
                .map(|(f, n)| conv_view(tt, shared, &f.ty, n))
                .collect();
            let mv: Vec<_> = v
                .fields
                .iter()
                .zip(&ns)
                .map(|(f, n)| conv_move(tt, shared, &f.ty, n))
                .collect();
            let bv: Vec<_> = v
                .fields
                .iter()
                .zip(&ns)
                .map(|(f, n)| conv_blank(tt, shared, &f.ty, n))
                .collect();
            ba.push(format!(
                "super::{name}::{}({}) => pe::{name}::{}({})",
                v.name,
                ns.join(", "),
                v.name,
                bv.join(", ")
            ));
            va.push(format!(
                "super::{name}::{}({}) => pe::{name}::{}({})",
                v.name,
                ns.join(", "),
                v.name,
                vv.join(", ")
            ));
            ma.push(format!(
                "super::{name}::{}({}) => pe::{name}::{}({})",
                v.name,
                ns.join(", "),
                v.name,
                mv.join(", ")
            ));
        }
        o.push_str(&format!("    pub unsafe fn view_{name}(x: &super::{name}, k: &mut Keep) -> pe::{name} {{ match x {{ {} }} }}\n", va.join(", ")));
        o.push_str(&format!("    pub unsafe fn blank_{name}(x: &super::{name}, k: &mut Keep) -> pe::{name} {{ match x {{ {} }} }}\n", ba.join(", ")));
        o.push_str(&format!(
            "    pub fn move_{name}(x: super::{name}) -> pe::{name} {{ match x {{ {} }} }}\n",
            ma.join(", ")
        ));
    }
    o.push('}');
    o
}

fn abi_rust_field(tt: &TypeTable, ty: &str) -> String {
    if let Some(payload) = crate::llvmgen::host_option_payload(ty) {
        return format!("PruvOption<{}>", abi_rust_field(tt, payload));
    }
    if ty == "string" {
        return "super::pruv_owned::PruvText".into();
    }
    if ty == "array_u8" || ty.starts_with("vec<") {
        let elem = crate::llvmgen::native_vec_elem(ty).unwrap_or("u8");
        return format!("super::pruv_owned::PruvOwned<{}>", abi_rust_field(tt, elem));
    }
    ty.into()
}

// The expression borrows the field. Vec fields already validated their elements at insertion.
fn element_field_check(tt: &TypeTable, ty: &str, field: &str) -> Option<String> {
    if let Some(payload) = crate::llvmgen::host_option_payload(ty) {
        element_field_check(tt, payload, "value")
            .map(|check| format!("if let PruvOption::Some(value) = {field} {{ {check} }}"))
    } else if crate::llvmgen::host_record_any(tt, ty).is_some()
        || crate::llvmgen::host_field_enum(tt, ty).is_some()
    {
        Some(format!(
            "super::pruv_owned::PruvElement::pruv_check({field});"
        ))
    } else {
        None
    }
}

pub fn owned_header(prog: &Program) -> String {
    let tt = crate::llvmgen::new_tt(prog);
    // GAPFIX-14c G: the raw record layout version, the same number as the `--abi-manifest` `raw_layout`
    let mut out = format!(
        "#pragma once\n#include <stddef.h>\n#include \"pruv_owned.h\"\n#define PRUV_LAYOUT {}\n",
        crate::abi_manifest::ABI_LAYOUT
    );
    let host_types: Vec<_> = prog
        .functions
        .iter()
        .zip(prog.explicit.iter().flat_map(|m| &m.fns))
        .filter(|(_, mark)| mark.host_entry)
        .flat_map(|(f, _)| {
            std::iter::once(f.ret.as_str()).chain(f.params.iter().map(|p| p.ty.as_str()))
        })
        .collect();
    let tuples: std::collections::BTreeMap<_, _> = host_types
        .iter()
        .filter_map(|t| crate::llvmgen::host_tuple(&tt, t))
        .map(|s| (&s.name, s))
        .collect();
    let roots = prog
        .functions
        .iter()
        .zip(prog.explicit.iter().flat_map(|m| &m.fns))
        .filter(|(_, mark)| mark.host_entry)
        .flat_map(|(f, _)| host_records(f, &tt).map(|s| s.name.as_str()))
        .chain(host_types.iter().copied().filter(|t| {
            wide_option(t)
                || crate::llvmgen::host_vec_enum(&tt, t).is_some()
                || crate::llvmgen::host_enum(&tt, t).is_some()
        }));
    let order = abi_type_order(&tt, roots);
    let mut emitted = std::collections::BTreeSet::new();
    for ty in order {
        let name = abi_c_type(&tt, ty);
        if let Some(record) = crate::llvmgen::host_record_any(&tt, ty) {
            out.push_str("typedef struct {\n");
            for f in &record.fields {
                out.push_str(&format!("    {} f_{};\n", abi_c_type(&tt, &f.ty), f.name));
            }
            let (size, align) = crate::abi::record_layout(&tt, record);
            out.push_str(&format!("}} {name};\n_Static_assert(sizeof({name}) == {size} && _Alignof({name}) == {align}, \"element layout\");\n"));
            out.push_str(&format!(
                "static inline void {name}_free_fields({name} *p) {{\n    (void)p;\n"
            ));
            for f in &record.fields {
                abi_c_free(&mut out, &tt, &f.ty, &format!("(p->f_{})", f.name), "    ");
            }
            out.push_str("}\n");
            out.push_str(&format!("static inline void {name}_free(pruv_owned_v1 v) {{\n    {name} *p = ({name} *)v.data;\n    for (int64_t i = 0; i < v.len; ++i) {name}_free_fields(p + i);\n    pruv_owned_free_v1(v.data, v.cap, {size}, {align});\n}}\n"));
        } else if let Some(payload) = crate::llvmgen::host_option_payload(ty) {
            if !emitted.insert(name.clone()) {
                continue;
            }
            let c = abi_c_type(&tt, payload);
            let size = crate::abi::field_layout(&tt, ty).0;
            let off = crate::abi::field_layout(&tt, payload).1;
            let field = if wide_option(ty) { "value" } else { "payload" };
            out.push_str(&format!("typedef struct {{ uint8_t tag; {c} {field}; }} {name};\n_Static_assert(sizeof({name}) == {size} && offsetof({name}, {field}) == {off}, \"option layout\");\n"));
            out.push_str(&format!(
                "static inline void {name}_free({name} *p) {{\n    if (p->tag == 1) {{\n"
            ));
            abi_c_free(&mut out, &tt, payload, &format!("(p->{field})"), "        ");
            out.push_str("    }\n    p->tag = 0;\n}\n");
        } else if let Some(e) = crate::llvmgen::host_field_enum(&tt, ty) {
            if e.variants.iter().all(|v| v.fields.is_empty()) {
                let width = if tt.byte_enums.contains(ty) {
                    "uint8_t"
                } else {
                    "int64_t"
                };
                out.push_str(&format!("typedef {width} {name};\n"));
            } else {
                out.push_str("typedef struct {\n    int64_t tag;\n    union {\n");
                for v in e.variants.iter().filter(|v| !v.fields.is_empty()) {
                    out.push_str("        struct {\n");
                    for f in &v.fields {
                        out.push_str(&format!(
                            "            {} f_{};\n",
                            abi_c_type(&tt, &f.ty),
                            f.name
                        ));
                    }
                    out.push_str(&format!("        }} {};\n", v.name));
                }
                out.push_str(&format!("    }} payload;\n}} {name};\n"));
                let size = crate::abi::enum_size(&tt, e);
                out.push_str(&format!(
                    "_Static_assert(sizeof({name}) == {size}, \"enum layout\");\n"
                ));
                out.push_str(&format!(
                    "static inline void {name}_free({name} *p) {{\n    switch (p->tag) {{\n"
                ));
                for (tag, v) in e.variants.iter().enumerate() {
                    out.push_str(&format!("    case {tag}:\n"));
                    for f in &v.fields {
                        abi_c_free(
                            &mut out,
                            &tt,
                            &f.ty,
                            &format!("(p->payload.{}.f_{})", v.name, f.name),
                            "        ",
                        );
                    }
                    out.push_str("        break;\n");
                }
                out.push_str("    }\n}\n");
            }
            for (tag, v) in e.variants.iter().enumerate() {
                out.push_str(&format!("#define {name}_{} INT64_C({tag})\n", v.name));
            }
        }
    }
    let record_options: std::collections::BTreeSet<_> = prog
        .functions
        .iter()
        .zip(prog.explicit.iter().flat_map(|m| &m.fns))
        .filter(|(_, mark)| mark.host_entry)
        .flat_map(|(f, _)| &f.params)
        .filter(|p| {
            crate::llvmgen::owning_record_option(&tt, &p.ty)
                && crate::llvmgen::opt_vec_elem_option(&tt, &p.ty).is_none()
        })
        .map(|p| g_arg(&p.ty))
        .collect();
    for ty in record_options {
        out.push_str(&format!("typedef struct {{ int64_t tag; pruv_element_{ty} payload; }} pruv_record_option_{ty};\n"));
    }
    for (name, s) in tuples {
        out.push_str("typedef struct {\n");
        let mut off = 0;
        for (i, f) in s.fields.iter().enumerate() {
            let c = if crate::llvmgen::tuple_descriptor(&tt, &f.ty) {
                "pruv_owned_v1"
            } else {
                "int64_t"
            };
            let width = words(&tt, &f.ty).unwrap();
            let array = if c == "int64_t" && tt.decl(&f.ty).is_some() {
                format!("[{width}]")
            } else {
                String::new()
            };
            out.push_str(&format!("    {c} f_{i}{array}; /* word {off} */\n"));
            off += width;
        }
        out.push_str(&format!(
            "}} {name};\n_Static_assert(sizeof({name}) == {}, \"tuple layout\");\n",
            off * 8
        ));
        out.push_str(&format!("static inline void {name}_free({name} *p) {{\n"));
        for (i, f) in s
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| crate::llvmgen::tuple_descriptor(&tt, &f.ty))
        {
            if let Some(record) = crate::llvmgen::host_vec_struct(&tt, &f.ty) {
                out.push_str(&format!(
                    "    pruv_element_{}_free(p->f_{i});\n",
                    record.name
                ));
            } else {
                let (size, align) = crate::abi::owned_layout(&f.ty, &tt);
                out.push_str(&format!(
                    "    pruv_owned_free_v1(p->f_{i}.data, p->f_{i}.cap, {size}, {align});\n"
                ));
            }
            out.push_str(&format!("    p->f_{i} = (pruv_owned_v1){{0}};\n"));
        }
        out.push_str("}\n");
    }
    out
}

// A borrowed result identifies one read-only slot in the temporary mirror.
// Resolve it before Keep drops. The returned reference always comes from the
// original Rust value, even for duplicate records with empty strings.
fn record_loan(
    body: &mut Vec<String>,
    tt: &TypeTable,
    ty: &str,
    target: &str,
    host: &str,
    mirror: &str,
    index: bool,
) -> bool {
    if ty == target {
        if index {
            body.push(format!("pruv__loans.insert(::std::ptr::addr_of!({mirror}).cast::<::std::ffi::c_void>(), &{host});"));
            return false;
        }
        body.push(format!("if ::std::ptr::addr_of!({mirror}).cast::<::std::ffi::c_void>() == pruv__loan {{ return Some(&{host}); }}"));
        return false;
    }
    if crate::llvmgen::native_vec_elem(ty) == Some(target) {
        if index {
            body.push(format!("for (row, slot) in {host}.iter().zip({mirror}.as_slice()) {{ pruv__loans.insert(::std::ptr::from_ref(slot).cast::<::std::ffi::c_void>(), row); }}"));
            return false;
        }
        body.push(format!("{{ let pruv__slots = {mirror}.as_slice(); if pruv__slots.as_ptr_range().contains(&pruv__loan.cast::<pruv_elements::{target}>()) {{ let pruv__index = (pruv__loan as usize - pruv__slots.as_ptr() as usize) / ::std::mem::size_of::<pruv_elements::{target}>(); return {host}.get(pruv__index); }} }}"));
        return false;
    }
    if let Some(TypeDecl::Struct(s)) = tt.decl(ty) {
        let mut nested = false;
        for field in &s.fields {
            let name = &field.name;
            nested |= record_loan(
                body,
                tt,
                &field.ty,
                target,
                &format!("{host}.{name}"),
                &format!("{mirror}.{name}"),
                index,
            );
        }
        return nested;
    }
    // A read match on an optional batch keeps the original element storage.
    // Descend through the two matching wrappers only when they can contain R.
    let (inner, header) = if let Some(t) = crate::llvmgen::host_option_payload(ty) {
        (t, format!("if let (Some(pruv__row), pruv_elements::PruvOption::Some(pruv__slot)) = (&{host}, &{mirror}) {{"))
    } else if let Some(t) = mirror_vec_elem(tt, ty) {
        (
            t,
            format!("for (pruv__row, pruv__slot) in {host}.iter().zip({mirror}.as_slice()) {{"),
        )
    } else {
        return false;
    };
    let start = body.len();
    let nested = record_loan(
        body,
        tt,
        inner,
        target,
        "(*pruv__row)",
        "(*pruv__slot)",
        index,
    );
    if body.len() > start {
        body.insert(start, header);
        body.push("}".into());
        return nested || crate::llvmgen::host_option_payload(ty).is_none();
    }
    false
}

pub fn gen_bindings(prog: &Program) -> Result<String, String> {
    // Standalone bindings retain their original host signature allowlist.
    let tt = crate::llvmgen::new_tt(prog);
    if prog.explicit.as_ref().is_some_and(|meta| {
        prog.functions
            .iter()
            .zip(&meta.fns)
            .any(|(f, mark)| mark.host_entry && crate::emit_common::has_int_sig(f, &tt, true))
    }) {
        return Err(crate::emit_common::SMALL_INT_HOST_ERROR.into());
    }
    gen_bindings_with(prog, None, true)
}

/// G4 A3 (Python `entry_type_closure`): names of the nominal types reachable from the host entry signatures (parameters and
/// results), following Option/Result arguments and struct fields / enum payloads, with a visited set (cycles).
fn entry_type_closure(prog: &Program, tt: &TypeTable) -> std::collections::HashSet<String> {
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut work: Vec<GType> = Vec::new();
    if let Some(x) = &prog.explicit {
        for (f, mk) in prog.functions.iter().zip(x.fns.iter()) {
            if crate::llvmgen::is_host_abi_fn(f, tt, true, mk.host_entry)
                || mk.host_entry && crate::llvmgen::float_signature(f, tt)
            {
                for p in &f.params {
                    work.push(GType::from_key(&p.ty));
                }
                work.push(GType::from_key(&f.ret));
            }
        }
    }
    while let Some(t) = work.pop() {
        work.extend(t.args.iter().cloned());
        if t.is_user_type() && !seen.contains(&t.name) {
            seen.insert(t.name.clone());
            if let Some(d) = tt.decl(&t.name) {
                for fd in d.all_fields() {
                    work.push(GType::from_key(&fd.ty));
                }
            }
        }
    }
    seen
}

/// shim: the `mod pruv_g6_shim` text of a G6 program (foreign_shim::build_shim); None for every other program.
pub fn gen_bindings_with(
    prog: &Program,
    shim: Option<&str>,
    verified: bool,
) -> Result<String, String> {
    gen_host_bindings(prog, shim, verified, false)
}

pub(crate) fn gen_host_bindings(
    prog: &Program,
    shim: Option<&str>,
    verified: bool,
    napi_tables: bool,
) -> Result<String, String> {
    if let Some(e) = owned_collection_abi_error(prog, None) {
        return Err(format!("{}: {}", e.code, e.message));
    }
    let tt = crate::llvmgen::new_tt(prog); // G9 A3: Python new_tt (extended / boxed metadata)
                                           // P10H: prefix of the pruv_abi_* symbols (same as Mod::sym_pre)
    let sp = crate::llvmgen::sym_prefix(prog.pkg_name.as_deref());
    let mut o: Vec<String> = Vec::new();
    o.push("// generated by pruvc llvmgen -- Rust bindings for the LLVM back end (include with #[path] mod sol;)".to_string());
    let explicit = prog.explicit.is_some();
    let raw: Option<String> = if explicit {
        prog.raw_entries.clone()
    } else {
        None
    }; // P09
    let mut raw_items: Vec<(String, String, String, Vec<String>)> = Vec::new();
    let record_roots: std::collections::BTreeSet<_> = prog
        .functions
        .iter()
        .enumerate()
        .filter(|(i, _)| prog.explicit.as_ref().is_some_and(|m| m.fns[*i].host_entry))
        .flat_map(|(_, f)| {
            host_records(f, &tt).map(|s| s.name.as_str()).chain(
                std::iter::once(f.ret.as_str())
                    .chain(f.params.iter().map(|p| p.ty.as_str()))
                    .filter_map(|t| {
                        if wide_option(t)
                            || crate::llvmgen::host_vec_enum(&tt, t).is_some()
                            || crate::llvmgen::host_enum(&tt, t).is_some()
                        {
                            Some(t)
                        }
                        // GAPFIX-17 audit: an `Option<E>` entry parameter roots its payload enum's field types too
                        else {
                            crate::llvmgen::host_option_payload(t)
                                .filter(|e| {
                                    crate::llvmgen::host_enum(&tt, e).is_some()
                                        && crate::llvmgen::owning_record_option(&tt, t)
                                })
                                // GAPFIX-30: an `Option<Vec<R|E>>` entry param roots its Option and element types
                                .or_else(|| crate::llvmgen::opt_vec_elem_option(&tt, t).map(|_| t))
                                // GAPFIX-30 audit: a `Result<Vec<R|E>, F>` entry result roots its Ok vector
                                .or_else(|| {
                                    crate::llvmgen::result_vec_ok_elem(&tt, t)
                                        .map(|_| crate::llvmgen::g_arg(t))
                                })
                        }
                    }),
            )
        })
        .collect();
    let record_order = abi_type_order(&tt, record_roots.iter().copied());
    let records: std::collections::BTreeSet<_> = record_order
        .iter()
        .copied()
        .filter(|name| crate::llvmgen::host_record_any(&tt, name).is_some())
        .collect();
    let shared_records: std::collections::HashSet<&str> = records
        .iter()
        .copied()
        .filter(|name| {
            tt.decl(name).is_some_and(|d| {
                d.all_fields()
                    .iter()
                    .all(|f| f.ty == "bool" || crate::intwidth::of(&f.ty).is_some())
            })
        })
        .collect();
    // GAPFIX-21: the parts of each read record / record-vector entry parameter that executed code reads (R-6f-9b,
    // verified output only, no EqOnly class); the views below skip the rest
    let touch = if verified {
        let entries: std::collections::HashSet<String> = prog
            .functions
            .iter()
            .enumerate()
            .filter(|(i, _)| prog.explicit.as_ref().is_some_and(|m| m.fns[*i].host_entry))
            .map(|(_, f)| f.name.clone())
            .collect();
        let rec = |ty: &str| {
            prog.g9
                .as_ref()
                .is_some_and(|g9| g9.type_sccs.iter().any(|scc| scc.iter().any(|n| n == ty)))
        };
        crate::elem_touch::binding_touch(prog, &entries, &tt, &rec)
    } else {
        std::collections::HashMap::new()
    };
    // GAPFIX-23: read record-vector entry parameters passed as host views (llvmgen::host_view_params)
    let host_views = crate::llvmgen::host_view_params(prog, &tt, verified);
    // GAPFIX-31: their nested record vectors that cross as host buffers (llvmgen::host_view_nested)
    let host_nested = crate::llvmgen::host_view_nested(prog, &tt, &host_views);
    let mut hv_shims: Vec<String> = Vec::new();
    if !prog.types.is_empty() {
        let vector_elements = prog
            .types
            .iter()
            .flat_map(TypeDecl::all_fields)
            .filter_map(|f| crate::llvmgen::host_plain_record_vector(&tt, &f.ty))
            .map(|s| s.name.as_str());
        let direct_records = prog
            .functions
            .iter()
            .enumerate()
            .filter(|(i, f)| {
                f.foreign.is_none()
                    && prog.explicit.as_ref().is_none_or(|e| e.fns[*i].host_entry)
                    && crate::llvmgen::direct_typed_words(&tt, f).is_some()
            })
            .map(|(_, f)| f.ret.as_str());
        let native = prog
            .functions
            .iter()
            .enumerate()
            .filter(|(i, f)| {
                f.foreign.is_none() && prog.explicit.as_ref().is_none_or(|e| e.fns[*i].host_entry)
            })
            .flat_map(|(_, f)| {
                f.params
                    .iter()
                    .filter(|p| {
                        p.mode_pos.is_none()
                            && crate::llvmgen::host_record_param(&tt, p).is_none()
                            && crate::llvmgen::typed_record(&tt, &p.ty).is_some()
                    })
                    .map(|p| p.ty.as_str())
                    .chain(crate::llvmgen::typed_large_result(&tt, f).then_some(f.ret.as_str()))
            })
            .collect::<std::collections::BTreeSet<_>>();
        let mut option_emitted = false;
        for s in native.iter().filter_map(|t| typed_mirror(&tt, t)) {
            if !option_emitted {
                o.push("#[repr(C, u8)] enum Pruv__EnumOption<T> { None, Some(T) }".into());
                option_emitted = true;
            }
            o.push(format!("#[repr(C)] struct Pruv__{} {{", s.name));
            for field in &s.fields {
                let ty = crate::llvmgen::host_option_payload(&field.ty)
                    .map_or_else(|| field.ty.clone(), |t| format!("Pruv__EnumOption<{t}>"));
                o.push(format!("    {}: {ty},", field.name));
            }
            o.push("}".into());
        }
        let float_records = prog
            .functions
            .iter()
            .enumerate()
            .filter(|(i, f)| {
                f.foreign.is_none()
                    && prog
                        .explicit
                        .as_ref()
                        .map_or(true, |e| e.fns[*i].host_entry)
                    && crate::llvmgen::float_signature(f, &tt)
            })
            .flat_map(|(_, f)| {
                std::iter::once(f.ret.as_str()).chain(f.params.iter().map(|p| p.ty.as_str()))
            })
            .filter_map(|ty| {
                tt.decl(ty)
                    .filter(|d| crate::emit_common::flat_abi_record(d, &tt.decls))
            })
            .fold(Vec::new(), |mut out, d| {
                crate::emit_common::flat_record_closure(d, &tt.decls, &mut out);
                out
            })
            .into_iter()
            .chain(shared_records.iter().copied())
            .chain(vector_elements)
            .chain(direct_records)
            .chain(
                native
                    .into_iter()
                    .filter(|t| typed_mirror(&tt, t).is_none()),
            )
            .collect();
        let publ = if explicit {
            // G4 A3 (docs/G4_SPEC.md 7): only the nominal types the host entry signatures depend on, transitively
            // (declaration order of the type table is kept)
            let need = entry_type_closure(prog, &tt);
            if need.is_empty() {
                String::new()
            } else {
                let mut t2 = tt.clone();
                let keep: Vec<usize> = t2
                    .order
                    .iter()
                    .copied()
                    .filter(|&i| need.contains(t2.decls[i].name()))
                    .collect();
                t2.order = keep;
                emit_record_types(prog, &t2, &float_records, true)
            }
        } else {
            emit_record_types(prog, &tt, &float_records, true)
        };
        if publ.contains("#[derive") {
            o.push(publ.replace("#[derive", &format!("{}\n#[derive", ALLOW)));
        } else if !publ.is_empty() {
            o.push(publ);
        }
    }
    o.push(ALLOW.to_string());
    o.push("#[repr(C)]\npub struct Pruv__Array { pub data: *mut i64, pub len: i64 }".to_string());
    if prog.functions.iter().any(|f| f.ret == "array_u16") {
        o.push(ALLOW.to_string());
        o.push(
            "#[repr(C)]\npub struct Pruv__ArrayU16 { pub data: *mut u16, pub len: i64 }"
                .to_string(),
        );
    }
    if uses_array_type(prog, "array_u8") {
        o.push(ALLOW.to_string());
        o.push(
            "#[repr(C)]\npub struct Pruv__ArrayU8 { pub data: *mut u8, pub len: i64 }".to_string(),
        );
    }
    if uses_array_type(prog, "array_bool") {
        // G2 A5
        o.push(ALLOW.to_string());
        o.push(
            "#[repr(C)]\npub struct Pruv__ArrayBool { pub data: *mut u8, pub len: i64 }"
                .to_string(),
        );
    }
    if uses_str(prog, !verified) {
        // G2 B2
        o.push(ALLOW.to_string());
        o.push("#[repr(C)]\npub struct Pruv__Str { pub data: *mut u8, pub len: i64 }".to_string());
    }
    o.push(ALLOW.to_string());
    o.push("#[repr(C)]\npub struct Pruv__Tagged { pub tag: i64, pub value: i64 }".to_string());
    if prog
        .functions
        .iter()
        .any(|f| crate::borrowed::option_view_result(&f.ret))
    {
        o.push(ALLOW.to_string());
        o.push(
            "#[repr(C)]\nstruct Pruv__OptionalView { tag: i64, data: *const u8, len: i64 }".into(),
        );
    }
    let descriptor_type = |ty: &str| {
        if ty == "string" {
            return "pruv_owned::PruvText".into();
        }
        let elem = match crate::llvmgen::host_vec_struct(&tt, ty) {
            Some(s) => format!("pruv_elements::{}", s.name),
            None if crate::llvmgen::host_vec_enum(&tt, ty).is_some() => format!(
                "pruv_elements::{}",
                crate::llvmgen::native_vec_elem(ty).unwrap()
            ),
            None => crate::llvmgen::native_vec_elem(ty).unwrap().to_string(),
        };
        format!("pruv_owned::PruvOwned<{elem}>")
    };
    let enums: std::collections::BTreeMap<_, _> = prog
        .functions
        .iter()
        .zip(prog.explicit.iter().flat_map(|m| &m.fns))
        .filter(|(_, mark)| mark.host_entry)
        .flat_map(|(f, _)| std::iter::once(&f.ret).chain(f.params.iter().map(|p| &p.ty)))
        // GAPFIX-17 (GAPFIX16-S1): the payload enum of an `Option<E>` entry parameter
        .filter_map(|ty| {
            crate::llvmgen::host_enum(&tt, ty).or_else(|| {
                crate::llvmgen::host_option_payload(ty)
                    .filter(|_| crate::llvmgen::owning_record_option(&tt, ty))
                    .and_then(|t| crate::llvmgen::host_enum(&tt, t))
            })
        })
        .chain(
            record_order
                .iter()
                .filter_map(|ty| crate::llvmgen::host_field_enum(&tt, ty)),
        )
        .map(|e| (&e.name, e))
        .collect();
    if !records.is_empty() || !enums.is_empty() || record_roots.iter().any(|t| wide_option(t)) {
        o.push("pub mod pruv_elements {".into());
        if record_order
            .iter()
            .any(|ty| crate::llvmgen::host_option_payload(ty).is_some())
            || prog
                .functions
                .iter()
                .zip(prog.explicit.iter().flat_map(|m| &m.fns))
                .any(|(f, mark)| {
                    mark.host_entry
                        && (crate::llvmgen::native_option_result(&tt, &f.ret)
                            || f.params
                                .iter()
                                .any(|p| crate::llvmgen::option_state(&tt, p)))
                })
        {
            o.push("#[repr(C, u8)]\npub enum PruvOption<T> { None, Some(T) }".into());
        }
        if prog
            .functions
            .iter()
            .zip(prog.explicit.iter().flat_map(|m| &m.fns))
            .any(|(f, mark)| {
                mark.host_entry
                    && f.params
                        .iter()
                        .any(|p| crate::llvmgen::owning_record_option(&tt, &p.ty))
            })
        {
            o.push("#[repr(C, i64)]\npub enum PruvRecordOption<T> { None, Some(T) }".into());
        }
        for name in &records {
            let Some(TypeDecl::Struct(s)) = tt.decl(name) else {
                unreachable!()
            };
            if shared_records.contains(name) {
                o.push(format!("pub use super::{name};"));
            } else {
                o.push(format!("#[repr(C)]\npub struct {name} {{"));
                for f in &s.fields {
                    let ty = abi_rust_field(&tt, &f.ty);
                    o.push(format!("    pub {}: {ty},", f.name));
                }
                o.push("}".into());
            }
            o.push(format!("impl super::pruv_owned::PruvElement for {name} {{"));
            o.push("    fn pruv_check(&self) {".into());
            for field in &s.fields {
                if let Some(check) =
                    element_field_check(&tt, &field.ty, &format!("&self.{}", field.name))
                {
                    o.push(format!("        {check}"));
                }
            }
            o.push("    }\n}".into());
            o.push(format!("impl {name} {{ pub const SIZE: usize = ::std::mem::size_of::<Self>(); pub const ALIGN: usize = ::std::mem::align_of::<Self>(); }}"));
            if crate::llvmgen::expanded_host_record(s) {
                let (size, align) = crate::abi::record_layout(&tt, s);
                o.push(format!(
                    "const _: () = assert!({name}::SIZE == {size} && {name}::ALIGN == {align});"
                ));
            }
        }
        for (name, e) in &enums {
            let repr = if tt.byte_enums.contains(*name) {
                "u8"
            } else if e.variants.iter().all(|v| v.fields.is_empty()) {
                "i64"
            } else {
                "C, i64"
            };
            // LLVMSLOW-C5: a fieldless mirror enum derives what the hand enum derives
            if repr != "C, i64" {
                o.push("#[derive(Clone, Copy, Debug, PartialEq, Eq)]".into());
            }
            o.push(format!("#[repr({repr})]\npub enum {name} {{"));
            for v in &e.variants {
                let types: Vec<_> = v
                    .fields
                    .iter()
                    .map(|f| abi_rust_field(&tt, &f.ty))
                    .collect();
                if types.is_empty() {
                    o.push(format!("    {},", v.name));
                } else {
                    o.push(format!("    {}({}),", v.name, types.join(", ")));
                }
            }
            o.push("}".into());
            let (size, align) = crate::abi::field_layout(&tt, name);
            o.push(format!("impl super::pruv_owned::PruvElement for {name} {{"));
            o.push("    fn pruv_check(&self) { match self {".into());
            for v in &e.variants {
                let mut args = Vec::new();
                let mut checks = Vec::new();
                for (i, field) in v.fields.iter().enumerate() {
                    let arg = format!("f{i}");
                    if let Some(check) = element_field_check(&tt, &field.ty, &arg) {
                        args.push(arg);
                        checks.push(check);
                    } else {
                        args.push("_".into());
                    }
                }
                let payload = if args.is_empty() {
                    String::new()
                } else {
                    format!("({})", args.join(", "))
                };
                o.push(format!(
                    "        Self::{}{payload} => {{ {} }}",
                    v.name,
                    checks.join(" ")
                ));
            }
            o.push("    } }\n}".into());
            o.push(format!("const _: () = assert!(core::mem::size_of::<{name}>() == {size} && core::mem::align_of::<{name}>() == {align});"));
        }
        o.push("}".into());
        if !records.is_empty() || !enums.is_empty() {
            let enum_list: Vec<_> = enums.values().copied().collect();
            o.push(conv_module(&tt, &shared_records, &records, &enum_list));
        }
    }
    // LLVMSLOW-C2 (LGLLVM2-C1): runtime.c calls the host helpers by their plain names, so a crate that mounts two
    // packages' bindings (and links one runtime object) keeps one copy: `--cfg pruv_shared_host="<pkg>"` drops this
    // package's copy (`""` for a binding without a package name). The lint allow sits on the module because an
    // item-level allow does not cover the item's own `cfg` under `--check-cfg` (Cargo).
    let host_cfg = format!(
        "#[cfg(not(pruv_shared_host = {:?}))]\n",
        prog.pkg_name.as_deref().unwrap_or("")
    );
    let helpers: Vec<String> = [
        HOST_ALLOC,
        HOST_ALLOC_ZEROED,
        HOST_FLUSH,
        HOST_FREE,
        HOST_ALLOC_V2,
        HOST_ALLOC_ZEROED_V2,
        HOST_FREE_V2,
        HOST_REALLOC_V2,
    ]
    .iter()
    .map(|h| format!("{host_cfg}{h}"))
    .collect();
    o.push(format!(
        "#[allow(dead_code, non_snake_case, unused, unexpected_cfgs)]\nmod pruv_host {{\n{}\n}}",
        helpers.join("\n\n")
    ));
    {
        o.push(ALLOW.to_string());
        let mut helper = OWNED_V1.to_string();
        // GAPFIX-5c: the trait exists in every mode, so generic host helpers can name the `push` bound
        let mixed_strings = prog
            .functions
            .iter()
            .zip(prog.explicit.iter().flat_map(|m| &m.fns))
            .any(|(f, mark)| {
                mark.host_entry
                    && f.params
                        .iter()
                        .any(|p| crate::llvmgen::mixed_vec_string(&tt, f, p))
            });
        if mixed_strings || !records.is_empty() || !enums.is_empty() {
            helper = helper
                .replace("pub fn push(&mut self, value: T) {", "pub fn push(&mut self, value: T) where T: PruvElement {\n            value.pruv_check();")
                .replace("initialized, valid T values.", "initialized, valid T values, including UTF-8 in all String positions.")
                .replace("pub struct PruvOwned<T: Copy>", "pub struct PruvOwned<T>")
                .replace("impl<T: Copy>", "impl<T>")
                .replace("from_slice(src: &[T]) -> Self", "from_slice(src: &[T]) -> Self where T: Copy")
                .replace("unsafe { pruv_owned_free_v1(self.raw.data", "if self.raw.len > 0 { unsafe { ::std::ptr::drop_in_place(::std::ptr::slice_from_raw_parts_mut(self.raw.data.cast::<T>(), self.len())) } }\n            unsafe { pruv_owned_free_v1(self.raw.data");
        }
        if mixed_strings
            || prog.functions.iter().any(|f| {
                f.params.iter().any(|p| {
                    crate::llvmgen::host_tuple(&tt, &p.ty).is_some()
                        || !p.take
                            && (crate::gtype::key_is_owned_descriptor(&p.ty)
                                || prog.explicit.is_some()
                                    && crate::llvmgen::host_vec_enum(&tt, &p.ty).is_some()
                                || crate::llvmgen::native_vec_elem(&p.ty)
                                    .is_some_and(|e| records.contains(e)))
                })
            })
        {
            helper = helper.replace("        pub fn into_raw", "        pub fn as_raw(&self) -> &PruvOwnedRaw { &self.raw }\n\n        pub fn into_raw");
        }
        helper = helper.replace(
            "pub mod pruv_owned {",
            &format!("pub mod pruv_owned {{{RECORD_ELEMENTS}"),
        );
        o.push(helper);
    }
    let sealed_strings = |ty: &str| {
        crate::llvmgen::sealed_record(&tt, ty)
            .is_some_and(|s| s.fields.iter().any(|field| field.ty == "vec<string>"))
    };
    if prog.types.iter().any(|d| sealed_strings(d.name())) {
        o.push(PRUV_STRINGS.to_string());
    }
    // Helper inclusion historically scans private functions as well as entries. Preserve
    // the per-parameter LG-13 predicate here so those modules keep identical bindings.
    if prog.functions.iter().any(|f| {
        std::iter::once(&f.ret)
            .chain(f.params.iter().map(|p| &p.ty))
            .filter_map(|t| crate::llvmgen::host_tuple(&tt, t))
            .any(|s| s.fields.iter().any(|f| f.ty == "string"))
            || f.ret == "string"
            || f.params
                .iter()
                .any(|p| p.ty == "string" || p.take && crate::llvmgen::lg13_param(f, p))
    }) {
        o.push("impl pruv_owned::PruvOwned<u8> {
    // PERFRM4-E3: the owned bytes become the String's buffer (same Rust layout cap / 1); only the UTF-8 check remains
    pub fn into_string(self) -> ::std::result::Result<::std::string::String, ::std::string::FromUtf8Error> {
        let raw = self.into_raw();
        ::std::string::String::from_utf8(unsafe { pruv__adopt_vec(raw.data, raw.len, raw.cap) })
    }
}".into());
    }
    let legacy_text_record = |ty: &str| {
        crate::llvmgen::host_record_result(&tt, ty).is_some_and(|record| {
            crate::llvmgen::host_owned_result_record(&tt, ty)
                && record.fields.iter().all(|f| {
                    matches!(f.ty.as_str(), "string" | "option<string>" | "bool")
                        || crate::intwidth::of(&f.ty).is_some()
                })
                && !prog.functions.iter().flat_map(|f| &f.params).any(|p| {
                    p.ty == ty
                        || crate::llvmgen::host_vec_struct(&tt, &p.ty).is_some_and(|s| s.name == ty)
                })
        })
    };
    if !records.is_empty()
        || !enums.is_empty()
        || prog.functions.iter().any(|f| {
            crate::borrowed::text_list_result(f)
                || crate::llvmgen::option_record_vec_element(&f.ret).is_some()
        })
    {
        o.push(ADOPT_VEC_DROP.into()); // GAPFIX-14c5: Vec<R> results (drop_unused_adopt removes it when unused)
    }
    // GAPFIX-14c6: every adopt helper is printed and drop_unused_adopt keeps the called ones (a hand-typed result
    // record with a Vec<String> field calls pruv__adopt_strings, which a per-kind list here once missed)
    o.push(ADOPT_VEC.to_string());
    o.push(ADOPT.to_string());
    o.push(ADOPT_STRINGS.to_string());
    if prog
        .functions
        .iter()
        .any(|f| crate::llvmgen::host_nested_vec_ret(f).is_some())
    {
        o.push(ADOPT_ROWS.to_string());
    }
    let nested_param = prog.functions.iter().any(|f| {
        f.params
            .iter()
            .any(|p| crate::llvmgen::host_nested_param(f, p))
    });
    if nested_param {
        o.push(ROWS_VIEW.to_string());
    }
    if nested_param
        || prog
            .functions
            .iter()
            .any(|f| f.params.iter().any(|p| crate::llvmgen::lg13_param(f, p)))
    {
        o.push(STRINGS_VIEW.to_string());
    }
    if prog.functions.iter().any(|f| {
        f.params
            .iter()
            .any(|p| p.take && crate::llvmgen::lg13_param(f, p))
    }) {
        o.push(STRINGS_TAKE.to_string());
    }
    // G3: specializations of generic functions are private (no ABI symbol, not callable from the bindings)
    // G6 A3: trusted declarations and collection-bearing functions have no binding
    // G9 A3: a function with an extended type in its signature has no binding either
    // G4 A3: in explicit mode only the host entries have a binding
    let hosts: Vec<bool> = match &prog.explicit {
        Some(x) => x.fns.iter().map(|mk| mk.host_entry).collect(),
        None => Vec::new(),
    };
    if prog.functions.iter().zip(&hosts).any(|(f, &host)| {
        host && f.foreign.is_none() && crate::emit_common::has_llvm_unsupported_int_sig(f, &tt)
    }) {
        return Err(crate::emit_common::SMALL_INT_HOST_ERROR.into());
    }
    let pubs: Vec<&Function> = prog
        .functions
        .iter()
        .enumerate()
        .filter(|(i, f)| {
            crate::llvmgen::is_host_abi_fn(
                f,
                &tt,
                explicit,
                hosts.get(*i).copied().unwrap_or(false),
            )
        })
        .map(|(_, f)| f)
        .collect();
    // LMAPAL-G3: a taken [u8] block is freed by the runtime, so it needs the Rust allocator marker too
    let rust_blocks = |f: &Function| {
        (!crate::llvmgen::view_ret(f) && (is_array_name(&f.ret) || f.ret == "str"))
            || f.params
                .iter()
                .any(|p| p.take && (p.ty == "array_u8" || crate::gtype::key_is_scalar_vec(&p.ty)))
    };
    let returns_array = pubs.iter().any(|f| rust_blocks(f)); // G2 B2: str returns are counted too
    let mut decls: Vec<String> = Vec::new();
    for f in &pubs {
        let direct = crate::llvmgen::direct_typed_words(&tt, f).is_some();
        let split_options = direct || crate::llvmgen::split_option_inputs(f);
        let map_kind = crate::llvmgen::host_map_params(f);
        if needs_mangling(&f.name) {
            return Err(format!(
                "llvmgen: function name {} needs mangling; the bindings use the raw name",
                f.name
            ));
        }
        let mut ps: Vec<&str> = Vec::new();
        for p in &f.params {
            if p.take && crate::llvmgen::host_tuple(&tt, &p.ty).is_some() {
                ps.push("*mut i64");
            } else if crate::llvmgen::host_inout_buffer(p) {
                ps.push("*mut pruv_owned::PruvOwnedRaw"); // LG7-9 (R-6g-14a): the host String's slot, rebuilt after the call
            } else if p.take && p.ty == "array_u8" {
                ps.push("*mut pruv_owned::PruvOwnedRaw"); // LMAPAL-G3
            } else if crate::llvmgen::host_opt_vec_param(p) {
                ps.extend(["i64", "*const pruv_owned::PruvOwnedRaw"]);
            } else if crate::llvmgen::host_opt_u16(f, p) {
                ps.extend(["i64", "*const u16", "i64"]); // L-LG10: present flag, pointer, length
            } else if map_kind(p).is_some() {
                ps.push("*const pruv_owned::PruvOwnedRaw"); // LG-MAP-L3: descriptor of entry views
            } else if crate::llvmgen::host_opt_string(f, p) {
                ps.extend(["i64", "*const u8", "i64"]); // LGOPTSTR-L1: present flag, pointer, length
            } else if crate::llvmgen::host_nested_param(f, p) {
                ps.push("*const pruv_owned::PruvOwnedRaw"); // LG7-8: the row views
            } else if crate::llvmgen::host_vec_string(f, p)
                || crate::llvmgen::mixed_vec_string(&tt, f, p)
            {
                ps.push(if p.take {
                    "*mut pruv_owned::PruvOwnedRaw"
                } else {
                    "*const pruv_owned::PruvOwnedRaw"
                });
            } else if split_options && wide_option(&p.ty) {
                ps.extend([
                    "i64",
                    if p.ty == "option<f64>" {
                        "f64"
                    } else {
                        "usize"
                    },
                ]);
            } else if crate::llvmgen::option_state(&tt, p) {
                ps.push("*mut ::std::ffi::c_void");
            } else if wide_option(&p.ty)
                || crate::llvmgen::owning_record_option(&tt, &p.ty)
                || crate::llvmgen::host_enum(&tt, &p.ty).is_some()
                || crate::llvmgen::host_record_param(&tt, p).is_some()
            {
                ps.push(if p.take {
                    "*mut ::std::ffi::c_void"
                } else {
                    "*const ::std::ffi::c_void"
                });
            } else if crate::llvmgen::host_descriptor(&tt, &p.ty) {
                ps.push(if p.take {
                    "*mut pruv_owned::PruvOwnedRaw"
                } else {
                    "*const pruv_owned::PruvOwnedRaw"
                });
            } else if crate::llvmgen::host_state(&tt, p).is_some() {
                ps.push("*mut ::std::ffi::c_void");
            } else if p.mode_pos.is_some() && (p.ty == "array_u8" || p.ty == "array_bool") {
                // inout [u8] / [bool]: *mut u8
                ps.extend(["*mut u8", "i64"]);
            } else if p.mode_pos.is_some() && p.ty == "array" {
                // inout [i64]: *mut i64
                ps.extend(["*mut i64", "i64"]);
            } else if p.ty == "array_u8" || p.ty == "array_bool" || p.ty == "str" {
                // G2 A5: bool is also *const u8 (G2 B2: so is str)
                ps.extend(["*const u8", "i64"]);
            } else if p.ty == "f64" || crate::intwidth::is_narrow(&p.ty) {
                ps.push(&p.ty);
            } else if p.ty == "array<f64>" {
                ps.extend(["*const f64", "i64"]);
            } else if p.ty == "array_u16" {
                ps.extend(["*const u16", "i64"]);
            } else if p.ty == "array" {
                ps.extend(["*const i64", "i64"]);
            } else if p.ty == "option" || p.ty == "result" {
                ps.extend(["i64", "i64"]);
            } else if tt.byte_enums.contains(&p.ty) {
                ps.push(&p.ty);
            } else if crate::llvmgen::typed_record(&tt, &p.ty).is_some() {
                ps.push("*const ::std::ffi::c_void");
            } else if is_agg(&p.ty) {
                ps.push("*const i64");
            } else {
                ps.push("i64");
            }
        }
        let by_value = tt.byte_enums.contains(&f.ret) || crate::llvmgen::typed_large_result(&tt, f);
        if direct || by_value || crate::borrowed::record_result(f).is_some() {
            // The C declaration returns the value. Rustc supplies sret where required.
        } else if crate::llvmgen::enum_error_record(&tt, &f.ret).is_some()
            || wide_option(&f.ret)
            || crate::llvmgen::host_enum(&tt, &f.ret).is_some()
            || crate::llvmgen::entry_record_result(&tt, f).is_some()
            || crate::llvmgen::native_option_result(&tt, &f.ret)
        {
            ps.push("*mut ::std::ffi::c_void");
        } else if crate::llvmgen::host_descriptor(&tt, &f.ret)
            || crate::llvmgen::host_vec_string_ret(f)
            || crate::llvmgen::host_map_ret(f).is_some()
        {
            ps.push("*mut pruv_owned::PruvOwnedRaw");
        } else if crate::llvmgen::host_string_sum(&tt, &f.ret).is_some() {
            ps.push("*mut i64");
        } else if f.ret == "array_u16" {
            ps.push("*mut Pruv__ArrayU16");
        } else if f.ret == "array_u8" {
            ps.push("*mut Pruv__ArrayU8");
        } else if f.ret == "array_bool" {
            ps.push("*mut Pruv__ArrayBool"); // G2 A5
        } else if f.ret == "str" {
            ps.push("*mut Pruv__Str"); // G2 B2
        } else if f.ret == "array" {
            ps.push("*mut Pruv__Array");
        } else if crate::borrowed::option_view_result(&f.ret) {
            ps.push("*mut Pruv__OptionalView");
        } else if is_agg(&f.ret) || f.ret == "option" || f.ret == "result" {
            // LG4b: a tagged pair (Option/Result of a scalar) comes back through an out pointer, so the declared type
            // matches the gen.ll define on every target (rustc lowers a 16-byte pair return to `[2 x i64]` on
            // aarch64, which blocked the LTO inline)
            ps.push("*mut i64");
        }
        let narrow_ret;
        let ret = if crate::borrowed::record_result(f).is_some() {
            " -> *const ::std::ffi::c_void"
        } else if direct && crate::llvmgen::view_ret(f) {
            if f.ret == "str" {
                " -> Pruv__Str"
            } else {
                " -> Pruv__ArrayU8"
            }
        } else if direct && f.ret == "option<usize>" {
            " -> Pruv__Tagged"
        } else if by_value && typed_mirror(&tt, &f.ret).is_some() {
            narrow_ret = format!(" -> Pruv__{}", f.ret);
            &narrow_ret
        } else if by_value
            || direct
            || f.ret == "bool"
            || f.ret == "f64"
            || crate::intwidth::is_narrow(&f.ret)
        {
            narrow_ret = format!(" -> {}", f.ret);
            &narrow_ret
        } else if f.ret == "i64" {
            " -> i64"
        } else {
            ""
        };
        let plist: Vec<String> = ps
            .iter()
            .enumerate()
            .map(|(i, t)| format!("p{}: {}", i, t))
            .collect();
        if f.params
            .iter()
            .any(|p| host_views.contains(&(f.name.clone(), p.name.clone())))
        {
            // GAPFIX-23: the `__hostview` entry takes the view keep last (GAPFIX-24: after the shim table)
            decls.push(format!("    fn {}pruv_abi_{}__hostview({}, p{}: *const ::std::ffi::c_void, p{}: *mut ::std::ffi::c_void){};", sp, f.name, plist.join(", "), plist.len(), plist.len() + 1, ret));
            continue;
        }
        decls.push(format!(
            "    fn {}pruv_abi_{}({}){};",
            sp,
            typed_abi_name(f),
            plist.join(", "),
            ret
        ));
    }
    if pubs.iter().any(|f| f.ret == "array_bool") {
        // G2 A5: after all pruv_abi_* lines, before the marker line
        decls.push("    fn pruv_check_bool(p0: *const u8, p1: i64);".to_string());
    }
    if pubs
        .iter()
        .any(|f| f.ret == "str" && !crate::llvmgen::view_ret(f))
    {
        // G2 B2: after the check_bool line, before the marker line
        decls.push("    fn pruv_check_utf8(p0: *const u8, p1: i64);".to_string());
    }
    if returns_array {
        decls.push("    fn pruv_runtime_rust_allocator_v2();".to_string());
    }
    o.push(ALLOW.to_string());
    o.push(format!("unsafe extern \"C\" {{\n{}\n}}", decls.join("\n")));
    for f in &pubs {
        let direct = crate::llvmgen::direct_typed_words(&tt, f).is_some();
        let split_options = direct || crate::llvmgen::split_option_inputs(f);
        let map_kind = crate::llvmgen::host_map_params(f);
        let ps: Vec<String> = f
            .params
            .iter()
            .map(|p| {
                if crate::llvmgen::host_inout_buffer(p) {
                    format!(
                        "{}: &mut {}",
                        p.name,
                        if p.ty == "string" {
                            "::std::string::String"
                        } else {
                            "::std::vec::Vec<i64>"
                        }
                    )
                } else if crate::llvmgen::sealed_record(&tt, &p.ty).is_some() {
                    format!("{}: {}{}", p.name, if p.take { "" } else { "&" }, p.ty)
                } else if let Some(s) = crate::llvmgen::host_tuple(&tt, &p.ty) {
                    format!(
                        "{}: {}{}",
                        p.name,
                        if p.take { "" } else { "&" },
                        tuple_rust_ty(&tt, s)
                    )
                } else if p.take && p.ty == "array_u8" {
                    format!("{}: ::std::vec::Vec<u8>", p.name) // LMAPAL-G3
                } else if crate::llvmgen::host_opt_vec_param(p) {
                    format!("{}: &{}", p.name, rty(&p.ty, false))
                } else if crate::llvmgen::host_opt_u16(f, p) {
                    format!("{}: ::std::option::Option<&[u16]>", p.name) // L-LG10
                } else if let Some(kind) = map_kind(p) {
                    // LG-MAP-L3: the rs/rust surface of a read map parameter (R-6f-17)
                    format!(
                        "{}: &::std::collections::HashMap<::std::string::String, {}>",
                        p.name,
                        if kind == "string" {
                            "::std::string::String"
                        } else {
                            kind
                        }
                    )
                } else if crate::borrowed::is_option_str_view(&p.ty) {
                    format!("{}: ::std::option::Option<&str>", p.name)
                } else if crate::llvmgen::host_opt_string(f, p) {
                    // LGOPTSTR-L1: the rs/rust surface of R-6f-15
                    format!("{}: &::std::option::Option<::std::string::String>", p.name)
                } else if crate::llvmgen::host_nested_param(f, p) {
                    // LG7-8 (R-6f-12b): the rs/rust surface (hand Rust `&Vec<Vec<T>>`)
                    format!("{}: &{}", p.name, rty(&p.ty, false))
                } else if crate::llvmgen::host_vec_string(f, p)
                    || p.nominal_slice && p.ty == "vec<string>"
                {
                    // L-LG13
                    format!(
                        "{}: {}",
                        p.name,
                        if p.take {
                            "::std::vec::Vec<::std::string::String>"
                        } else if crate::borrowed::lends_string_vec(f, &p.name) {
                            "&'a [::std::string::String]"
                        } else {
                            "&[::std::string::String]"
                        }
                    )
                } else if crate::llvmgen::mixed_vec_string(&tt, f, p) {
                    format!(
                        "{}: {}pruv_owned::PruvOwned<pruv_owned::PruvText>",
                        p.name,
                        if p.take { "" } else { "&" }
                    )
                } else if crate::llvmgen::option_state(&tt, p) {
                    format!("{}: &mut {}", p.name, rty(&p.ty, false))
                } else if p.by_ref && crate::llvmgen::owning_record_option(&tt, &p.ty) {
                    format!("{}: ::std::option::Option<&{}>", p.name, g_arg(&p.ty))
                } else if crate::llvmgen::owning_record_option(&tt, &p.ty) {
                    // GAPFIX-14c5 A1-core: the hand types of the rs/rust output (the pruv_conv views cross)
                    format!(
                        "{}: {}{}",
                        p.name,
                        if plain_ty(&tt, &p.ty, 0) { "" } else { "&" },
                        rty(&p.ty, false)
                    )
                } else if wide_option(&p.ty) {
                    format!("{}: {}", p.name, rty(&p.ty, false))
                } else if crate::llvmgen::host_enum(&tt, &p.ty).is_some()
                    || crate::llvmgen::host_record_param(&tt, p).is_some()
                {
                    // GAPFIX-14c6: a plain (Copy) record or enum passes by value unless declared `ref`, as in the rs/rust output
                    format!(
                        "{}: {}{}",
                        p.name,
                        if (crate::borrowed::record_result(f).is_some()
                            || crate::borrowed::record_list_result(f).is_some())
                            && f.borrow_from.iter().flatten().any(|n| n == &p.name)
                        {
                            "&'a "
                        } else if p.take || plain_ty(&tt, &p.ty, 0) && !p.by_ref {
                            ""
                        } else {
                            "&"
                        },
                        p.ty
                    )
                } else if p.nominal_slice && p.ty == "vec<usize>" {
                    format!("{}: &[usize]", p.name)
                } else if p.nominal_slice {
                    format!("{}: &[{}]", p.name, mirror_vec_elem(&tt, &p.ty).unwrap())
                } else if crate::llvmgen::host_descriptor(&tt, &p.ty)
                    && mirror_vec_elem(&tt, &p.ty).is_some()
                {
                    format!(
                        "{}: {}{}",
                        p.name,
                        if p.take {
                            ""
                        } else if crate::borrowed::record_list_result(f).is_some()
                            && f.borrow_from.iter().flatten().any(|n| n == &p.name)
                        {
                            "&'a "
                        } else {
                            "&"
                        },
                        rty(&p.ty, false)
                    )
                } else if crate::gtype::key_is_scalar_vec(&p.ty) {
                    // K14-G2: a top-level Vec<scalar> is the std Vec of the rs/rust output
                    format!(
                        "{}: {}{}",
                        p.name,
                        if p.take { "" } else { "&" },
                        rty(&p.ty, false)
                    )
                } else if crate::llvmgen::host_descriptor(&tt, &p.ty) {
                    format!(
                        "{}: {}{}",
                        p.name,
                        if p.take { "" } else { "&" },
                        descriptor_type(&p.ty)
                    )
                } else if crate::llvmgen::host_state(&tt, p).is_some() {
                    format!("{}: &mut {}", p.name, p.ty)
                } else if p.mode_pos.is_some() {
                    // inout: a mutable slice (checked to be [i64] / [u8] / [bool])
                    let el = match p.ty.as_str() {
                        "array_u8" => "u8",
                        "array_bool" => "bool",
                        _ => "i64",
                    };
                    format!("{}: &mut [{}]", p.name, el)
                } else if f.borrowed_result
                    && f.borrow_from
                        .as_ref()
                        .is_some_and(|from| from.contains(&p.name))
                    && rust_ty(&p.ty, true).starts_with('&')
                {
                    // GAPFIX-2 (R-6f-7): a `from` parameter of a borrowed view result keeps the result's lifetime
                    format!("{}: &'a {}", p.name, &rust_ty(&p.ty, true)[1..])
                } else if p.by_ref && !rust_ty(&p.ty, true).starts_with('&') {
                    // GAPFIX-14a S4a: a read `ref S` entry parameter of a scalar record is `&S` (the body reads fields)
                    format!("{}: &{}", p.name, rust_ty(&p.ty, true))
                } else {
                    format!("{}: {}", p.name, rust_ty(&p.ty, true))
                }
            })
            .collect();
        let ps = ps.join(", ");
        let table = crate::llvmgen::option_record_vec_element(&f.ret).filter(|_| napi_tables);
        let ret = if let Some(elem) = table {
            format!(" -> Option<Vec<pruv_elements::{elem}>>")
        } else if let Some(record) = crate::borrowed::record_result(f) {
            format!(" -> ::std::option::Option<&'a {record}>")
        } else if let Some(record) = crate::borrowed::record_list_result(f) {
            format!(" -> ::std::vec::Vec<&'a {record}>")
        } else if f.ret == "result<vec<i64>>" {
            " -> ::std::result::Result<::std::vec::Vec<i64>, i64>".to_string()
        } else if crate::llvmgen::native_option_result(&tt, &f.ret) {
            format!(" -> {}", rty(&f.ret, false))
        } else if let Some(e) = crate::llvmgen::host_nested_vec_ret(f) {
            format!(
                " -> ::std::vec::Vec<::std::vec::Vec<{}>>",
                if e == "string" {
                    "::std::string::String"
                } else {
                    e
                }
            )
        } else if crate::borrowed::text_list_result(f) {
            " -> ::std::vec::Vec<&'a str>".into()
        } else if crate::llvmgen::host_vec_string_ret(f) {
            " -> ::std::vec::Vec<::std::string::String>".to_string()
        } else if let Some(kind) = crate::llvmgen::host_map_ret(f) {
            format!(
                " -> ::std::collections::HashMap<::std::string::String, {}>",
                if kind == "string" {
                    "::std::string::String"
                } else {
                    kind
                }
            )
        } else if let Some(s) = crate::llvmgen::host_tuple(&tt, &f.ret) {
            format!(" -> {}", tuple_rust_ty(&tt, s))
        } else if wide_option(&f.ret) {
            format!(" -> {}", rty(&f.ret, false))
        } else if crate::llvmgen::host_enum(&tt, &f.ret).is_some()
            || crate::llvmgen::entry_record_result(&tt, f).is_some()
        {
            format!(" -> {}", f.ret)
        } else if crate::llvmgen::host_descriptor(&tt, &f.ret)
            && mirror_vec_elem(&tt, &f.ret).is_some()
            || crate::gtype::key_is_scalar_vec(&f.ret)
        {
            format!(" -> {}", rty(&f.ret, false))
        } else if crate::llvmgen::host_descriptor(&tt, &f.ret) {
            format!(" -> {}", descriptor_type(&f.ret))
        } else if f.ret == "unit" {
            String::new()
        } else if crate::llvmgen::view_ret(f) {
            // GAPFIX-2: a view result borrows the `from` arguments (`&'a`), or is read-only static data (`&'static`)
            let base = match f.ret.as_str() {
                "str" => "str",
                "array_u16" => "[u16]",
                _ => "[u8]",
            }; // GAPFIX-14a S4d
            format!(
                " -> &'{} {base}",
                if f.borrowed_result { "a" } else { "static" }
            )
        } else if crate::borrowed::option_view_result(&f.ret) {
            let base = if crate::borrowed::is_option_str_view(&f.ret) {
                "str"
            } else {
                "[u8]"
            };
            format!(" -> ::std::option::Option<&'a {base}>")
        } else {
            format!(" -> {}", rust_ty(&f.ret, false))
        };
        let mut pre: Vec<String> = Vec::new();
        let mut len_checks = 0; // K14-G2 length checks lead `pre`, in parameter order
        let mut args: Vec<String> = Vec::new();
        let mut post: Vec<String> = Vec::new();
        let mut uses_keep = false;
        let mut hv_keep = false;
        let mut hv_slots: Vec<String> = Vec::new();
        let mut hv_nested_slots: Vec<String> = Vec::new();
        // Mixed Vec<String> entries walk all descriptors, including direct records.
        let mixed = f
            .params
            .iter()
            .any(|p| crate::llvmgen::mixed_vec_string(&tt, f, p));
        for p in &f.params {
            if p.mode_pos.is_some() && p.ty == "vec<i64>" {
                // Keep the host slot valid even if conversion of another output unwinds.
                // Only a zero capacity means no allocation, including for an empty Vec.
                let name = &p.name;
                let w = format!("pruv__w_{name}");
                pre.insert(len_checks, len_bound_stop(name));
                len_checks += 1;
                pre.push(format!("let {w} = ::std::mem::take({name});"));
                pre.push(format!("let mut {w} = ::std::mem::ManuallyDrop::new(if {w}.capacity() > 1 << 40 {{ {w}.into_boxed_slice().into_vec() }} else {{ {w} }});"));
                pre.push(format!("let mut {w} = pruv_owned::PruvOwnedRaw {{ data: if {w}.capacity() == 0 {{ ::std::ptr::null_mut() }} else {{ {w}.as_mut_ptr().cast() }}, len: {w}.len() as i64, cap: {w}.capacity() as i64 }};"));
                args.push(format!("&mut {w}"));
                post.push(format!(
                    "*{name} = pruv__adopt_vec({w}.data.cast(), {w}.len, {w}.cap);"
                ));
            } else if crate::llvmgen::host_inout_buffer(p) {
                // LG7-9 (R-6g-14a): the `__typed` entry takes the String unchecked, so its 2^40 length bound is checked
                // here first. Nothing writes `*out` before the call: the entry's checks of the other inputs and the
                // `requires` run first, and a stop exits the process (R-6p-11) with `*out` untouched. A non-empty String
                // with capacity <= 2^40 lends its own block (real capacity); the body grows it in place
                // (PRUV_RUST_ALLOCATOR: the same allocator) and the UPDATED slot is written over `*out` without dropping
                // the old value (its block is the slot's). An empty String goes over as null / 0 / 0 and a capacity
                // above 2^40 as an exact-capacity copy; both leave `*out` owning its block, so plain assignment drops it
                let w = format!("pruv__w_{}", p.name);
                pre.insert(
                    len_checks,
                    len_bound_stop(&p.name).replace("(array length)", "(str length)"),
                );
                len_checks += 1;
                let f = format!("pruv__f_{}", p.name);
                pre.push(format!(
                    "let {f} = {0}.is_empty() || {0}.capacity() > 1 << 40;",
                    p.name
                ));
                pre.push(format!("let mut pruv__c_{0} = ::std::mem::ManuallyDrop::new(if {f} && !{0}.is_empty() {{ {0}.as_bytes().to_vec() }} else {{ ::std::vec::Vec::new() }});", p.name));
                pre.push(format!("let mut {w} = if {0}.is_empty() {{ pruv_owned::PruvOwnedRaw {{ data: ::std::ptr::null_mut(), len: 0, cap: 0 }} }} else {{ let pruv__v: &mut ::std::vec::Vec<u8> = if {f} {{ &mut pruv__c_{0} }} else {{ {0}.as_mut_vec() }}; pruv_owned::PruvOwnedRaw {{ data: pruv__v.as_mut_ptr(), len: pruv__v.len() as i64, cap: pruv__v.capacity() as i64 }} }};", p.name));
                args.push(format!("&mut {w}"));
                post.push(format!("if {f} {{ *{0} = pruv__adopt_string({w}.data, {w}.len, {w}.cap); }} else {{ ::std::ptr::write({0}, pruv__adopt_string({w}.data, {w}.len, {w}.cap)); }}", p.name));
            } else if p.take && p.ty == "array_u8" {
                // LMAPAL-G3: the Vec's own block moves to the entry (no copy). Capacity >= 1: the take handoff finds its
                // buffer by address, so a later growth must not start from null
                let w = format!("pruv__w_{}", p.name);
                pre.push(format!(
                    "let mut {w} = ::std::mem::ManuallyDrop::new({});",
                    p.name
                ));
                pre.push(format!(
                    "if {w}.capacity() == 0 {{ {w}.reserve_exact(1); }}"
                ));
                pre.push(format!("let mut {w} = pruv_owned::PruvOwnedRaw {{ data: {w}.as_mut_ptr(), len: {w}.len() as i64, cap: {w}.capacity() as i64 }};"));
                args.push(format!("&mut {w}"));
            } else if crate::llvmgen::host_opt_vec_param(p) {
                let name = &p.name;
                // GAPFIX-24 (GAPFIX23-B): the typed entry takes this view unchecked, so the vector (and each text)
                // checks the 2^40 length bound here, ahead of every conversion
                let each = if g_arg(&p.ty) == "vec<string>" {
                    format!(" for pruv_s in pruv_v {{ {} }}", len_bound_stop("pruv_s"))
                } else {
                    String::new()
                };
                pre.insert(len_checks, format!("if let ::std::option::Option::Some(pruv_v) = {name}.as_ref() {{ {}{each} }}", len_bound_stop("pruv_v")));
                len_checks += 1;
                let view = if g_arg(&p.ty) == "vec<string>" {
                    pre.push(format!("let pruv__items_{name}: Option<Vec<_>> = {name}.as_ref().map(|v| v.iter().map(|s| pruv_owned::PruvOwnedRaw {{ data: if s.is_empty() {{ ::std::ptr::null_mut() }} else {{ s.as_ptr() as *mut u8 }}, len: s.len() as i64, cap: s.len() as i64 }}).collect());"));
                    format!("pruv__items_{name}.as_deref()")
                } else {
                    format!("{name}.as_ref().map(Vec::as_slice)")
                };
                pre.push(format!("let pruv__view_{name} = {view}.map(|v| pruv_owned::PruvOwnedRaw {{ data: if v.is_empty() {{ ::std::ptr::null_mut() }} else {{ v.as_ptr() as *mut u8 }}, len: v.len() as i64, cap: v.len() as i64 }});"));
                args.push(format!("{name}.is_some() as i64"));
                args.push(format!(
                    "pruv__view_{name}.as_ref().map_or(::std::ptr::null(), |v| v as *const _)"
                ));
            } else if let Some(kind) = map_kind(p) {
                // LG-MAP-L3 (LG16-L2): one view per entry over the host map's own bytes (no copy of the text): [key ptr,
                // key len, value] or, for a String value, [key ptr, key len, value ptr, value len]
                let w = format!("pruv__m_{}", p.name);
                let (n, item) = if kind == "string" {
                    (4, "[pruv_k.as_ptr() as i64, pruv_k.len() as i64, pruv_v.as_ptr() as i64, pruv_v.len() as i64]")
                } else {
                    (
                        3,
                        "[pruv_k.as_ptr() as i64, pruv_k.len() as i64, *pruv_v as i64]",
                    )
                };
                pre.push(format!("let {w}_h: ::std::vec::Vec<[i64; {n}]> = {}.iter().map(|(pruv_k, pruv_v)| {item}).collect();", p.name));
                pre.push(format!("let {w} = pruv_owned::PruvOwnedRaw {{ data: if {w}_h.is_empty() {{ ::std::ptr::null_mut() }} else {{ {w}_h.as_ptr() as *mut u8 }}, len: {w}_h.len() as i64, cap: {w}_h.len() as i64 }};"));
                args.push(format!("&{w}"));
            } else if crate::llvmgen::host_opt_string(f, p) {
                // LGOPTSTR-L1: (1, ptr, len) of the borrowed `&str` for Some, (0, null, 0) for None (no copy)
                let w = format!("pruv__o_{}", p.name);
                pre.push(format!("let {w}: (i64, *const u8, i64) = match {}.as_deref() {{ ::std::option::Option::Some(s) => (1, s.as_ptr(), s.len() as i64), ::std::option::Option::None => (0, ::std::ptr::null(), 0) }};", p.name));
                args.extend([format!("{w}.0"), format!("{w}.1"), format!("{w}.2")]);
            } else if crate::llvmgen::host_opt_u16(f, p) {
                // L-LG10: (1, ptr, len) for Some, (0, null, 0) for None
                let w = format!("pruv__o_{}", p.name);
                pre.push(format!("let {w}: (i64, *const u16, i64) = match {} {{ ::std::option::Option::Some(s) => (1, s.as_ptr(), s.len() as i64), ::std::option::Option::None => (0, ::std::ptr::null(), 0) }};", p.name));
                args.extend([format!("{w}.0"), format!("{w}.1"), format!("{w}.2")]);
            } else if let Some(cell) = crate::llvmgen::host_nested_vec_param(p)
                .filter(|_| crate::llvmgen::host_nested_param(f, p))
            {
                // LG7-8 (R-6f-12b): row views over the host buffers (ROWS_VIEW); the String cells are checked here
                // unless every cell read of the body checks its own (verified output, llvmgen::nested_cell_reads)
                let w = format!("pruv__w_{}", p.name);
                pre.push(format!(
                    "let mut {w}_s = ::std::mem::MaybeUninit::<[[i64; 3]; 32]>::uninit();"
                ));
                pre.push(format!(
                    "let mut {w}_h: ::std::vec::Vec<[i64; 3]> = ::std::vec::Vec::new();"
                ));
                if cell == "string" {
                    let mode = match crate::llvmgen::nested_cell_reads(f, &p.name) {
                        Some(rows) if verified && rows.is_empty() => 0,
                        Some(_) if verified => 1,
                        _ => 2,
                    };
                    pre.push(format!(
                        "let mut {w}_c: ::std::vec::Vec<[i64; 3]> = ::std::vec::Vec::new();"
                    ));
                    pre.push(format!("let {w} = pruv__rows_view_s({}, {mode}, &mut {w}_s, &mut {w}_h, &mut {w}_c);", p.name));
                } else {
                    pre.push(format!(
                        "let {w} = pruv__rows_view({}, &mut {w}_s, &mut {w}_h);",
                        p.name
                    ));
                }
                args.push(format!("&{w}"));
            } else if crate::llvmgen::host_vec_string(f, p)
                || p.nominal_slice && p.ty == "vec<string>"
            {
                // L-LG13: a read borrows the host bytes through views (no copy of the text); a `take` moves Pruv
                // copies of each String into a Pruv-owned outer buffer that the entry then owns
                let w = format!("pruv__w_{}", p.name);
                strings_param(
                    &mut pre,
                    &w,
                    &p.name,
                    p.take,
                    crate::llvmgen::mixed_vec_string(&tt, f, p),
                );
                args.push(if p.take {
                    format!("&mut {w}")
                } else {
                    format!("&{w}")
                });
            } else if crate::llvmgen::option_state(&tt, p) {
                // Leave None behind until the updated native value has been adopted.
                let name = &p.name;
                let moved = conv_move(&tt, &shared_records, &p.ty, &format!("{name}.take()"));
                pre.push(format!(
                    "let mut pruv__s_{name} = {};",
                    conv_expr_path(&moved)
                ));
                args.push(format!("(&mut pruv__s_{name} as *mut pruv_elements::PruvOption<pruv_elements::{}>).cast()", g_arg(&p.ty)));
                post.push(format!(
                    "*{name} = {};",
                    adopt_element(&tt, &p.ty, &format!("pruv__s_{name}"))
                ));
            } else if crate::llvmgen::owning_record_option(&tt, &p.ty)
                && !host_views.contains(&(f.name.clone(), p.name.clone()))
            {
                // GAPFIX-14c5 A1-core: a non-owning mirror view of the host value (never dropped)
                let t = g_arg(&p.ty);
                let summary = touch
                    .get(&(f.name.clone(), p.name.clone()))
                    .filter(|_| !mixed);
                // A tag-only match has an empty summary, also empty for the payload.
                let v = direct_view(
                    &tt,
                    &shared_records,
                    t,
                    "pruv_v",
                    summary.map(|t| t.field(crate::elem_touch::SOME).unwrap_or(t)),
                );
                // GAPFIX-19 (audit): bind the argument before the `k` keep alias, which would shadow a parameter `k`
                pre.push(format!("let pruv__o_{0} = ::std::mem::ManuallyDrop::new({{ let pruv__a = &{0}; let k = &mut pruv__k; match &(*pruv__a) {{ ::std::option::Option::Some(pruv_v) => pruv_elements::PruvRecordOption::Some({1}), ::std::option::Option::None => pruv_elements::PruvRecordOption::None }} }});", p.name, conv_expr_path(&v)));
                // GAPFIX-30: an `Option<Vec<R|E>>` payload is the kept element-view vector (type inferred)
                let payload = if crate::llvmgen::opt_vec_elem_option(&tt, &p.ty).is_some() {
                    "_".to_string()
                } else {
                    format!("pruv_elements::{t}")
                };
                args.push(format!(
                    "(&*pruv__o_{} as *const pruv_elements::PruvRecordOption<{payload}>).cast()",
                    p.name
                ));
                uses_keep = true;
            } else if split_options && wide_option(&p.ty) {
                args.push(format!("{}.is_some() as i64", p.name));
                args.push(format!("{}.unwrap_or_default()", p.name));
            } else if wide_option(&p.ty) {
                pre.push(format!("let pruv__o_{0}: pruv_elements::PruvOption<{1}> = match {0} {{ ::std::option::Option::Some(v) => pruv_elements::PruvOption::Some(v), ::std::option::Option::None => pruv_elements::PruvOption::None }};", p.name, g_arg(&p.ty)));
                args.push(format!(
                    "(&pruv__o_{} as *const pruv_elements::PruvOption<{}>).cast()",
                    p.name,
                    g_arg(&p.ty)
                ));
            } else if crate::llvmgen::host_enum(&tt, &p.ty).is_some()
                || crate::llvmgen::host_record_param(&tt, p).is_some()
            {
                if p.take {
                    let m = conv_move(&tt, &shared_records, &p.ty, &p.name);
                    pre.push(format!(
                        "let mut pruv__take_{0} = ::std::mem::ManuallyDrop::new({1});",
                        p.name,
                        conv_expr_path(&m)
                    ));
                    args.push(format!(
                        "(&mut *pruv__take_{} as *mut pruv_elements::{}).cast()",
                        p.name, p.ty
                    ));
                } else {
                    let x = if plain_ty(&tt, &p.ty, 0) && !p.by_ref {
                        "(&(*pruv__a))".to_string()
                    } else {
                        "(*pruv__a)".to_string()
                    };
                    let summary = touch
                        .get(&(f.name.clone(), p.name.clone()))
                        .filter(|_| !mixed);
                    let v = direct_view(&tt, &shared_records, &p.ty, &x, summary);
                    pre.push(format!("let pruv__v_{0} = ::std::mem::ManuallyDrop::new({{ let pruv__a = &{0}; let k = &mut pruv__k; {1} }});", p.name, conv_expr_path(&v)));
                    args.push(format!(
                        "(&*pruv__v_{} as *const pruv_elements::{}).cast()",
                        p.name, p.ty
                    ));
                    uses_keep = true;
                }
            } else if let Some(elem) = mirror_vec_elem(&tt, &p.ty)
                .or_else(|| crate::llvmgen::hv_option_root(&tt, &p.ty))
                .filter(|_| host_views.contains(&(f.name.clone(), p.name.clone())))
            {
                let opt_root = crate::llvmgen::hv_option_root(&tt, &p.ty).is_some();
                // GAPFIX-23 (design H): the hand buffer itself as `{data, len, len}` (no mirror array); each `vec_get` of
                // the body fills a mirror view of one element (its touched parts) through this shim, inlined by LTO
                let w = format!("pruv__h_{}", p.name);
                if opt_root {
                    // GAPFIX-34 (LMAPGF31-G1): `Some` of the hand buffer (`pruv__view_host` checks its length); the body
                    // reads it only through its `Some` binder's `len` / `vec_get` (llvmgen::hv_option_binder)
                    // (never dropped: the buffer stays the host's)
                    pre.push(format!("let {w}: ::std::mem::ManuallyDrop<pruv_elements::PruvRecordOption<pruv_owned::PruvOwned<pruv_elements::{elem}>>> = ::std::mem::ManuallyDrop::new(match {0} {{ ::std::option::Option::Some(v) => pruv_elements::PruvRecordOption::Some(pruv__view_host(v)), ::std::option::Option::None => pruv_elements::PruvRecordOption::None }});", p.name));
                    args.push(format!("(&*{w} as *const pruv_elements::PruvRecordOption<pruv_owned::PruvOwned<pruv_elements::{elem}>>).cast()"));
                } else {
                    pre.insert(len_checks, len_bound_stop(&p.name));
                    len_checks += 1;
                    pre.push(format!("let {w} = pruv_owned::PruvOwnedRaw {{ data: if {0}.is_empty() {{ ::std::ptr::null_mut() }} else {{ {0}.as_ptr() as *mut u8 }}, len: {0}.len() as i64, cap: {0}.len() as i64 }};", p.name));
                    args.push(format!("&{w}"));
                }
                // GAPFIX-28 (GAPFIX27-R3): a record element is viewed field by field in the shim itself (not through
                // `view_<R>`), so hv_hoist_checks can check the direct buffers named before the first nested `|e|`
                // closure first and view them unchecked; later direct fields keep checked views and nested builders
                // check their inner buffers (`too_long` exits the process, so no view is dropped on an unwind path).
                // LTO inlines the whole shim into the reading loop (the mirror slot's unread fields become dead stores)
                let nested = host_nested.get(&(f.name.clone(), p.name.clone()));
                let v = match touch.get(&(f.name.clone(), p.name.clone())) {
                    // GAPFIX-31: a nested record vector crosses as the hand buffer (hv_nested_view); the body views
                    // its elements one by one through the nested shims below
                    _ if nested.is_some() => hv_nested_view(
                        &tt,
                        &shared_records,
                        elem,
                        nested.unwrap(),
                        touch.get(&(f.name.clone(), p.name.clone())),
                    ),
                    Some(t) => conv_view_touch(&tt, &shared_records, elem, "e", t),
                    None => match tt.decl(elem) {
                        Some(TypeDecl::Struct(s))
                            if crate::llvmgen::host_record_any(&tt, elem).is_some()
                                && !shared_records.contains(elem) =>
                        {
                            let fields: Vec<_> = s
                                .fields
                                .iter()
                                .map(|x| {
                                    format!(
                                        "{}: {}",
                                        x.name,
                                        conv_view(
                                            &tt,
                                            &shared_records,
                                            &x.ty,
                                            &format!("(&e.{})", x.name)
                                        )
                                    )
                                })
                                .collect();
                            format!("pe::{elem} {{ {} }}", fields.join(", "))
                        }
                        _ => conv_view(&tt, &shared_records, elem, "e"),
                    },
                };
                // the call's keep only when a view builds an array (a nested record vector); otherwise the shim's
                // `k` is a local the views never touch (the wrapper passes null and makes no keep)
                let keeps = view_keeps(&tt, &shared_records, &v, &mut Default::default());
                hv_keep |= keeps;
                let k = if keeps {
                    "let k = &mut *(k as *mut pruv_conv::Keep);"
                } else {
                    "let mut pruv__k = ::std::mem::ManuallyDrop::new(pruv_conv::Keep::new()); let k = &mut *pruv__k;"
                };
                // GAPFIX-24 (GAPFIX23-A): the shim is a private fn in the entry's shim table (the module's weak
                // forwarder calls it when the strong symbol below is not linked) and the strong `#[unsafe(no_mangle)]`
                // symbol the body calls directly (`#[inline(always)]` is kept: rustc says it is ignored on exported fns, but the
                // attribute still reaches LLVM and lets cross-language LTO inline the shim; without it rs/llvm
                // attention_differs_M is 16.9x); the element's buffers reach the body unchecked
                // by the LLVM entry, so the pruv_conv buffer builders check the 2^40 length bound the proofs assume
                let sym = crate::llvmgen::host_view_shim(&sp, &f.name, &p.name);
                let shim = format!("{sym}__t");
                let (v, lens) = hv_hoist_checks(&v);
                // GAPFIX-26: `m` is the reading site's constant check mask (llvmgen::hv_site_masks): bit j set = the site
                // needs the 2^40 bound of field j. A direct field whose bit is clear (the site does not read it, or reads it
                // only as a `string_eq` operand, R-6f-9a) is viewed unchecked; LTO folds the constant mask.
                let lens: Vec<String> = lens
                    .iter()
                    .map(|(f, n)| {
                        match tt
                            .field_index(elem, f.trim_start_matches("r#"), None)
                            .filter(|j| *j < 63)
                        {
                            Some(j) => format!("if m >> {j} & 1 != 0 {{ {n} }} else {{ 0 }}"),
                            None => n.clone(),
                        }
                    })
                    .collect();
                let ck = if lens.is_empty() {
                    String::new()
                } else {
                    format!("pruv_conv::pruv_ck_or([{}]);\n    ", lens.join(", "))
                };
                hv_shims.push(format!("#[allow(dead_code, non_snake_case, unused, unused_braces, clippy::all)]\n#[inline(always)]\nunsafe extern \"C\" fn {shim}(base: *const ::std::ffi::c_void, i: i64, out: *mut ::std::ffi::c_void, k: *mut ::std::ffi::c_void, m: u64) {{ unsafe {{\n    let e: &{elem} = &*(base as *const {elem}).add(i as usize);\n    {ck}{k}\n    (out as *mut pruv_elements::{elem}).write({});\n}} }}\n#[allow(dead_code, non_snake_case, unused_attributes, clippy::all)]\n#[unsafe(no_mangle)]\n#[inline(always)]\npub unsafe extern \"C\" fn {sym}(base: *const ::std::ffi::c_void, i: i64, out: *mut ::std::ffi::c_void, k: *mut ::std::ffi::c_void, _t: *const ::std::ffi::c_void, m: u64) {{\n    unsafe {{ {shim}(base, i, out, k, m) }}\n}}",
                    conv_expr_path(&v)));
                hv_slots.push(shim);
                if (nested.is_some() || opt_root)
                    && !hv_shims.iter().any(|x| x.contains("fn pruv__view_host"))
                {
                    // GAPFIX-31: a nested record vector of a host-view element as the hand buffer itself (`{data, len,
                    // len}` in the host element layout); the LLVM body reads only its length and views element i
                    // through a nested shim
                    hv_shims.push("#[allow(dead_code, non_snake_case, clippy::all)]\n#[inline(always)]\nunsafe fn pruv__view_host<T, U>(s: &[U]) -> pruv_owned::PruvOwned<T> {\n    pruv_conv::pruv_ck(s.len());\n    let raw = pruv_owned::PruvOwnedRaw { data: if s.is_empty() { ::std::ptr::null_mut() } else { s.as_ptr() as *mut u8 }, len: s.len() as i64, cap: s.len() as i64 };\n    unsafe { pruv_owned::PruvOwned::from_pruv(raw) }\n}".to_string());
                }
                for (j, n) in nested.into_iter().flatten().enumerate() {
                    let sym = crate::llvmgen::host_view_nested_shim(&sp, &f.name, &p.name, j);
                    let shim = format!("{sym}__t");
                    let e2 = n.elem.as_str();
                    let v = match tt.decl(e2) {
                        Some(TypeDecl::Struct(s))
                            if crate::llvmgen::host_record_any(&tt, e2).is_some()
                                && !shared_records.contains(e2) =>
                        {
                            let fields: Vec<_> = s
                                .fields
                                .iter()
                                .map(|x| {
                                    format!(
                                        "{}: {}",
                                        x.name,
                                        conv_view(
                                            &tt,
                                            &shared_records,
                                            &x.ty,
                                            &format!("(&e.{})", x.name)
                                        )
                                    )
                                })
                                .collect();
                            format!("pe::{e2} {{ {} }}", fields.join(", "))
                        }
                        _ => conv_view(&tt, &shared_records, e2, "e"),
                    };
                    let keeps = view_keeps(&tt, &shared_records, &v, &mut Default::default());
                    hv_keep |= keeps;
                    let k = if keeps {
                        "let k = &mut *(k as *mut pruv_conv::Keep);"
                    } else {
                        "let mut pruv__k = ::std::mem::ManuallyDrop::new(pruv_conv::Keep::new()); let k = &mut *pruv__k;"
                    };
                    hv_shims.push(format!("#[allow(dead_code, non_snake_case, unused, unused_braces, clippy::all)]\n#[inline(always)]\nunsafe extern \"C\" fn {shim}(base: *const ::std::ffi::c_void, i: i64, out: *mut ::std::ffi::c_void, k: *mut ::std::ffi::c_void, m: u64) {{ unsafe {{\n    let e: &{e2} = &*(base as *const {e2}).add(i as usize);\n    {k}\n    (out as *mut pruv_elements::{e2}).write({});\n}} }}\n#[allow(dead_code, non_snake_case, unused_attributes, clippy::all)]\n#[unsafe(no_mangle)]\n#[inline(always)]\npub unsafe extern \"C\" fn {sym}(base: *const ::std::ffi::c_void, i: i64, out: *mut ::std::ffi::c_void, k: *mut ::std::ffi::c_void, _t: *const ::std::ffi::c_void, m: u64) {{\n    unsafe {{ {shim}(base, i, out, k, m) }}\n}}",
                        conv_expr_path(&v)));
                    hv_nested_slots.push(shim);
                }
            } else if let Some(elem) =
                mirror_vec_elem(&tt, &p.ty).filter(|_| crate::llvmgen::host_descriptor(&tt, &p.ty))
            {
                // GAPFIX-14c5 A1-core: read `&Vec<R>` -> an array of element views; take `Vec<R>` -> elements move
                if p.take {
                    let m = conv_move(&tt, &shared_records, &p.ty, &p.name);
                    pre.push(format!("let mut pruv__d_{0} = {{ let mut v = {1}.into_raw(); if v.cap == 0 {{ v = pruv_owned::PruvOwned::<pruv_elements::{2}>::with_capacity(1).into_raw(); }} v }};", p.name, conv_expr_path(&m), elem));
                    args.push(format!("&mut pruv__d_{}", p.name));
                } else {
                    let v = match touch.get(&(f.name.clone(), p.name.clone())) {
                        Some(t) => conv_view_touch(&tt, &shared_records, &p.ty, "(*pruv__a)", t),
                        None => conv_view(&tt, &shared_records, &p.ty, "(*pruv__a)"),
                    };
                    pre.push(format!("let pruv__d_{0} = ::std::mem::ManuallyDrop::new({{ let pruv__a = &{0}; let k = &mut pruv__k; {1} }});", p.name, conv_expr_path(&v)));
                    args.push(format!("pruv__d_{}.as_raw()", p.name));
                    uses_keep = true;
                }
            } else if crate::gtype::key_is_scalar_vec(&p.ty) {
                // K14-G2: read -> a view {ptr or null, len, len} of the host buffer; take -> the Vec's own block moves
                // (Rust allocator marker; capacity >= 1, so each taken block has its own address for a handoff record
                // that a signature with other owned takes registers)
                // The `__typed` entry skips the descriptor check, so the length bound (SPEC section 7 item 6) is
                // checked here with rs/rust's message, ahead of every conversion (a later stop leaves no taken block
                // behind); a taken block above 2^40 capacity is shrunk to its length.
                let w = format!("pruv__w_{}", p.name);
                pre.insert(len_checks, len_bound_stop(&p.name));
                len_checks += 1;
                if p.take {
                    pre.push(format!(
                        "let mut {w} = ::std::mem::ManuallyDrop::new({});",
                        p.name
                    ));
                    pre.push(format!(
                        "if {w}.capacity() > 1 << 40 {{ {w}.shrink_to_fit(); }}"
                    ));
                    pre.push(format!(
                        "if {w}.capacity() == 0 {{ {w}.reserve_exact(1); }}"
                    ));
                    pre.push(format!("let mut {w} = pruv_owned::PruvOwnedRaw {{ data: {w}.as_mut_ptr() as *mut u8, len: {w}.len() as i64, cap: {w}.capacity() as i64 }};"));
                    args.push(format!("&mut {w}"));
                } else {
                    pre.push(format!("let {w} = pruv_owned::PruvOwnedRaw {{ data: if {0}.is_empty() {{ ::std::ptr::null_mut() }} else {{ {0}.as_ptr() as *mut u8 }}, len: {0}.len() as i64, cap: {0}.len() as i64 }};", p.name));
                    args.push(format!("&{w}"));
                }
            } else if crate::llvmgen::host_descriptor(&tt, &p.ty)
                || crate::llvmgen::mixed_vec_string(&tt, f, p)
            {
                args.push(if p.take {
                    format!("&mut {}.into_raw()", p.name)
                } else {
                    format!("{}.as_raw()", p.name)
                });
            } else if let Some(s) = crate::llvmgen::host_state(&tt, p) {
                // GAPFIX-14c5 A1-core (review 1.1): every owned field moves in with its real cap; the body may grow or
                // replace it; on return the final descriptors are adopted back into the host value once
                let m = if crate::llvmgen::nested_state(s) {
                    format!(
                        "pruv_conv::move_{}(::std::mem::replace({}, {}))",
                        s.name,
                        p.name,
                        empty_state(&tt, &s.name)
                    )
                } else if shared_records.contains(s.name.as_str()) {
                    format!("::std::ptr::read({})", p.name)
                } else {
                    format!("pruv_conv::move_{}(::std::ptr::read({}))", s.name, p.name)
                };
                pre.push(format!(
                    "let mut pruv__s_{} = ::std::mem::ManuallyDrop::new({m});",
                    p.name
                ));
                args.push(format!(
                    "(&mut *pruv__s_{} as *mut pruv_elements::{}).cast()",
                    p.name, p.ty
                ));
                post.push(format!("::std::ptr::write({0}, {{ let pruv__r = ::std::mem::ManuallyDrop::into_inner(pruv__s_{0}); {1} }});", p.name, adopt_element(&tt, &p.ty, "pruv__r")));
            } else if p.mode_pos.is_some()
                && (p.ty == "array" || p.ty == "array_u8" || p.ty == "array_bool")
            {
                // inout slice: mutable pointer + length, no copy
                if p.ty == "array_bool" {
                    args.push(format!("{}.as_mut_ptr() as *mut u8", p.name));
                } else {
                    args.push(format!("{}.as_mut_ptr()", p.name));
                }
                args.push(format!("{}.len() as i64", p.name));
            } else if p.ty == "f64" || crate::intwidth::of(&p.ty).is_some() {
                args.push(p.name.clone());
            } else if p.ty == "bool" {
                args.push(format!("{} as i64", p.name));
            } else if p.ty == "array_bool" {
                // G2 A5
                args.push(format!("{}.as_ptr() as *const u8", p.name));
                args.push(format!("{}.len() as i64", p.name));
            } else if p.ty == "str" {
                // G2 B2
                args.push(format!("{}.as_ptr()", p.name));
                args.push(format!("{}.len() as i64", p.name));
            } else if is_array_name(&p.ty) {
                args.push(format!("{}.as_ptr()", p.name));
                args.push(format!("{}.len() as i64", p.name));
            } else if tt.byte_enums.contains(&p.ty) {
                args.push(format!("{}{}", if p.by_ref { "*" } else { "" }, p.name));
            } else if let Some(s) = crate::llvmgen::typed_record(&tt, &p.ty) {
                let value = if let Some(mirror) = typed_mirror(&tt, &s.name) {
                    format!("&{}", typed_copy(mirror, &p.name, true))
                } else if p.by_ref {
                    p.name.clone()
                } else {
                    format!("&{}", p.name)
                };
                args.push(format!("::std::ptr::from_ref({value}).cast()"));
            } else if is_agg(&p.ty) {
                let w = format!("pruv__w_{}", p.name);
                pre.push(format!("let mut {} = [0i64; {}];", w, words(&tt, &p.ty)?));
                let mut ctr = 0i64;
                if let Some(s) = crate::llvmgen::sealed_record(&tt, &p.ty) {
                    if p.take && sealed_strings(&p.ty) {
                        pre.push(format!("let mut {0} = {0};", p.name));
                    }
                    let mut off = 0;
                    for field in &s.fields {
                        let value = format!("{}.{}", p.name, field.name);
                        let cap = if p.take { "v.capacity() as i64" } else { "0" };
                        // a taken buffer with no capacity goes over as null: Pruv grows an empty buffer from null,
                        // and Rust's dangling pointer for capacity 0 is not an allocation
                        let ptr = if p.take {
                            "if v.capacity() == 0 { 0 } else { v.as_ptr() as i64 }"
                        } else {
                            "v.as_ptr() as i64"
                        };
                        let descriptor = |at| {
                            format!(
                            "{w}[{at}..{at}+3].copy_from_slice(&[{ptr}, v.len() as i64, {cap}]);"
                        )
                        };
                        match field.ty.as_str() {
                            "vec<string>" => {
                                let raw = format!("{w}_field_{off}");
                                if p.take {
                                    let source = format!("{raw}_src");
                                    pre.push(format!(
                                        "let {source} = ::std::mem::take(&mut {value});"
                                    ));
                                    pre.push(format!("let mut {raw} = {source}.into_raw();"));
                                    // The take handoff finds its buffer by address, even for an empty vector.
                                    pre.push(format!("if {raw}.cap == 0 {{ {raw} = pruv_strings::PruvStrings::with_capacity(1).into_raw(); }}"));
                                } else {
                                    pre.push(format!("let {raw} = {value}.view();"));
                                }
                                pre.push(format!("{w}[{off}..{off}+3].copy_from_slice(&[{raw}.data as i64, {raw}.len, {raw}.cap]);"));
                            }
                            "option<string>" => {
                                let body = descriptor(off + 1);
                                pre.push(format!(
                                    "if let Some(v) = &{value} {{ {w}[{off}] = 1; {body} }}"
                                ));
                            }
                            "string" | "vec<bool>" | "vec<i64>" | "array" | "array_u8"
                            | "array_bool" => {
                                pre.push(format!("{{ let v = &{value}; {} }}", descriptor(off)))
                            }
                            _ => pre.extend(rs_ser(&tt, &field.ty, &value, &w, off, &mut ctr)?),
                        }
                        off += words(&tt, &field.ty)?;
                    }
                    if p.take {
                        pre.push(format!("::std::mem::forget({});", p.name));
                    }
                } else {
                    pre.extend(rs_ser(&tt, &p.ty, &p.name, &w, 0, &mut ctr)?);
                }
                if crate::llvmgen::host_tuple(&tt, &p.ty).is_some() && p.take {
                    pre.push(format!("::std::mem::forget({});", p.name));
                    args.push(format!("{w}.as_mut_ptr()"));
                } else {
                    args.push(format!("{w}.as_ptr()"));
                }
            } else {
                if p.ty == "option" {
                    pre.push(format!(
                        "let (pruv__t_{}, pruv__v_{}): (i64, i64) = match {} {{ Some(v) => (1, v), None => (0, 0) }};",
                        p.name, p.name, p.name
                    ));
                } else {
                    pre.push(format!(
                        "let (pruv__t_{}, pruv__v_{}): (i64, i64) = match {} {{ Ok(v) => (1, v), Err(v) => (0, v) }};",
                        p.name, p.name, p.name
                    ));
                }
                args.push(format!("pruv__t_{}", p.name));
                args.push(format!("pruv__v_{}", p.name));
            }
        }
        let mut body: Vec<String> = Vec::new();
        if f.effects.iter().any(|e| e == "io") {
            body.push("::std::io::Write::flush(&mut ::std::io::stdout());".to_string());
        }
        if rust_blocks(f) {
            body.push(
                "let _ = ::std::hint::black_box(pruv_runtime_rust_allocator_v2 as unsafe extern \"C\" fn());".to_string(),
            );
        }
        if uses_keep || hv_keep {
            body.push("let mut pruv__k = pruv_conv::Keep::new();".into());
        }
        body.extend(pre);
        let call = format!("{}pruv_abi_{}({})", sp, typed_abi_name(f), args.join(", "));
        let mut args_out = args.clone();
        args_out.push("&mut pruv__out".to_string());
        let callo = format!(
            "{}pruv_abi_{}({})",
            sp,
            typed_abi_name(f),
            args_out.join(", ")
        );
        if let Some(target) = crate::borrowed::record_result(f) {
            let p = f
                .params
                .iter()
                .find(|p| f.borrow_from.iter().flatten().any(|n| n == &p.name))
                .ok_or("missing borrowed record source")?;
            body.push(format!("let pruv__loan = {call};"));
            body.push("if pruv__loan.is_null() { return None; }".into());
            record_loan(
                &mut body,
                &tt,
                &p.ty,
                target,
                &format!("(*{})", p.name),
                &format!("(*pruv__v_{})", p.name),
                false,
            );
            body.push("unreachable!(\"invalid borrowed record slot\")".into());
        } else if direct && f.ret == "option<usize>" {
            body.push(format!("let pruv__r = {call};"));
            body.push("(pruv__r.tag != 0).then_some(pruv__r.value as usize)".into());
        } else if crate::llvmgen::typed_large_result(&tt, f) {
            if let Some(s) = typed_mirror(&tt, &f.ret) {
                body.push(format!("let pruv__r = {call};"));
                body.push(typed_copy(s, "pruv__r", false));
            } else {
                body.push(call);
            }
        } else if direct && !crate::llvmgen::view_ret(f) || tt.byte_enums.contains(&f.ret) {
            body.push(call);
        } else if let Some(record) = crate::llvmgen::enum_error_record(&tt, &f.ret) {
            let payload = &record.name;
            let adopted = adopt_element(&tt, payload, "pruv_value");
            let error = sum_error_value(&tt, g_error(&f.ret), "(*pruv_slot).error.assume_init()");
            body.push(format!("#[repr(C)] struct pruv_Output {{ tag: i64, value: ::std::mem::MaybeUninit<pruv_elements::{payload}>, error: ::std::mem::MaybeUninit<i64> }}"));
            body.push("let mut pruv_output = ::std::mem::MaybeUninit::<pruv_Output>::uninit(); let pruv_slot = pruv_output.as_mut_ptr();".into());
            args_out.pop();
            args_out.push("pruv_slot.cast()".into());
            body.push(format!(
                "{}pruv_abi_{}({});",
                sp,
                typed_abi_name(f),
                args_out.join(", ")
            ));
            body.push(format!("if (*pruv_slot).tag != 0 {{ let pruv_value = (*pruv_slot).value.assume_init_read(); Ok({adopted}) }} else {{ Err({error}) }}"));
        } else if wide_option(&f.ret)
            || crate::llvmgen::host_enum(&tt, &f.ret).is_some()
            || crate::llvmgen::entry_record_result(&tt, f).is_some()
            || crate::llvmgen::native_option_result(&tt, &f.ret)
        {
            let ty = if crate::llvmgen::native_option_result(&tt, &f.ret) {
                format!("PruvOption<pruv_elements::{}>", g_arg(&f.ret))
            } else {
                abi_rust_field(&tt, &f.ret)
            };
            body.push(format!(
                "let mut pruv__out = ::std::mem::MaybeUninit::<pruv_elements::{ty}>::uninit();"
            ));
            args_out.pop();
            args_out.push("pruv__out.as_mut_ptr().cast()".into());
            body.push(format!(
                "{}pruv_abi_{}({});",
                sp,
                typed_abi_name(f),
                args_out.join(", ")
            ));
            if legacy_text_record(&f.ret) {
                let record = crate::llvmgen::entry_record_result(&tt, f).unwrap();
                body.push("let record = pruv__out.assume_init();".into());
                let mut fields = Vec::new();
                for field in &record.fields {
                    let name = &field.name;
                    let value = match field.ty.as_str() {
                        "string" => format!("record.{name}.into_string()"),
                        "option<string>" => format!("match record.{name} {{ pruv_elements::PruvOption::None => None, pruv_elements::PruvOption::Some(s) => Some(s.into_string()) }}"),
                        _ => format!("record.{name}"),
                    };
                    fields.push(format!("{name}: {value}"));
                }
                body.push(format!("{} {{ {} }}", f.ret, fields.join(", ")));
            } else if crate::llvmgen::native_option_result(&tt, &f.ret) || wide_option(&f.ret) {
                // GAPFIX-18: the native tag byte + payload, moved into a host `Option<T>` (GAPFIX-14c5: payload adopted)
                body.push(format!(
                    "let pruv__r = pruv__out.assume_init(); {}",
                    adopt_element(&tt, &f.ret, "pruv__r")
                ));
            } else {
                // GAPFIX-14c5 A1-core (review 1.4): the mirror value Pruv wrote, adopted by an explicit build
                body.push(format!(
                    "let pruv__r = pruv__out.assume_init(); {}",
                    adopt_element(&tt, &f.ret, "pruv__r")
                ));
            }
        } else if let Some(elem) =
            mirror_vec_elem(&tt, &f.ret).filter(|_| crate::llvmgen::host_descriptor(&tt, &f.ret))
        {
            // GAPFIX-14c5 A1-core: the element buffer moves to the host, each element adopted (pruv__adopt_vec_drop)
            body.push("let mut pruv__out = pruv_owned::PruvOwnedRaw { data: ::std::ptr::null_mut(), len: 0, cap: 0 };".into());
            body.push(format!("{callo};"));
            if let Some(target) = crate::borrowed::record_list_result(f) {
                let p = f
                    .params
                    .iter()
                    .find(|p| f.borrow_from.iter().flatten().any(|n| n == &p.name))
                    .ok_or("missing borrowed vector source")?;
                let mirror = if p.ty.starts_with("vec<") {
                    format!("(*pruv__d_{})", p.name)
                } else {
                    format!("(*pruv__v_{})", p.name)
                };
                let host = format!("(*{})", p.name);
                let mut lookup = Vec::new();
                let nested = record_loan(&mut lookup, &tt, &p.ty, target, &host, &mirror, false);
                // Direct buffers resolve in constant time. If the path crosses an
                // outer vector, index its slots once instead of rescanning it per loan.
                if nested {
                    body.push("let mut pruv__loans = ::std::collections::HashMap::new(); if pruv__out.len > 0 {".into());
                    record_loan(&mut body, &tt, &p.ty, target, &host, &mirror, true);
                    body.push("} let pruv__resolve = |v| pruv__loans.get(&v).copied();".into());
                } else {
                    body.push(format!("let pruv__resolve = |pruv__loan: *const ::std::ffi::c_void| -> Option<&'a {target}> {{"));
                    body.extend(lookup);
                    body.push("None };".into());
                }
                body.push("pruv__adopt_vec_drop(pruv__out.data.cast::<*const ::std::ffi::c_void>(), pruv__out.len, pruv__out.cap, |v| pruv__resolve(v).expect(\"invalid borrowed record slot\"))".into());
            } else if tt.byte_enums.contains(elem) {
                body.push(
                    "pruv__adopt_vec(pruv__out.data.cast(), pruv__out.len, pruv__out.cap)".into(),
                );
            } else {
                let inner = adopt_element(&tt, elem, "v");
                body.push(format!("pruv__adopt_vec_drop(pruv__out.data.cast::<pruv_elements::{elem}>(), pruv__out.len, pruv__out.cap, |v| {inner})"));
            }
        } else if crate::gtype::key_is_scalar_vec(&f.ret) {
            // K14-G2: the Pruv buffer becomes the std Vec's block (pruv__adopt_vec, Rust allocator layout cap * size)
            body.push("let mut pruv__out = pruv_owned::PruvOwnedRaw { data: ::std::ptr::null_mut(), len: 0, cap: 0 };".into());
            body.push(format!("{callo};"));
            body.push(
                "pruv__adopt_vec(pruv__out.data.cast(), pruv__out.len, pruv__out.cap)".into(),
            );
        } else if crate::llvmgen::host_descriptor(&tt, &f.ret) {
            body.push("let mut pruv__out = pruv_owned::PruvOwnedRaw { data: ::std::ptr::null_mut(), len: 0, cap: 0 };".into());
            body.push(format!("{callo};"));
            let owner = if f.ret == "string" {
                "PruvText"
            } else {
                "PruvOwned"
            };
            body.push(format!("pruv_owned::{owner}::from_pruv(pruv__out)"));
        } else if let Some(kind) = crate::llvmgen::host_map_ret(f) {
            // LG-MAP-L3 (LG16-L2): packed entries; each key / String value adopts its Pruv buffer, then the entry buffer
            // (n entries of 4 or 6 words, Pruv-allocated) is freed
            let (w, v) = if kind == "string" {
                (6, "pruv__adopt_string(x[3] as *mut u8, x[4], x[5])")
            } else if kind == "bool" {
                (4, "x[3] != 0")
            } else {
                (4, "x[3]")
            };
            body.push("let mut pruv__out = pruv_owned::PruvOwnedRaw { data: ::std::ptr::null_mut(), len: 0, cap: 0 };".into());
            body.push(format!("{callo};"));
            body.push(format!("assert!(0 <= pruv__out.len && pruv__out.len == pruv__out.cap && (pruv__out.cap == 0) == pruv__out.data.is_null() && pruv__out.data as usize % 8 == 0, \"pruv: bad HashMap result\");"));
            body.push("let mut pruv__m = ::std::collections::HashMap::with_capacity(pruv__out.len as usize);".into());
            body.push(format!("if pruv__out.cap != 0 {{ let pruv__e = pruv__out.data.cast::<[i64; {w}]>(); for pruv__i in 0..pruv__out.len as usize {{ let x = unsafe {{ pruv__e.add(pruv__i).read() }}; pruv__m.insert(unsafe {{ pruv__adopt_string(x[0] as *mut u8, x[1], x[2]) }}, unsafe {{ {v} }}); }} unsafe {{ ::std::alloc::dealloc(pruv__out.data, ::std::alloc::Layout::from_size_align_unchecked(pruv__out.cap as usize * {}, 8)) }}; }}", w * 8));
            body.push("pruv__m".into());
        } else if crate::llvmgen::host_vec_string_ret(f) {
            // LG-27: the outer descriptor and every String descriptor in it move to the host
            body.push("let mut pruv__out = pruv_owned::PruvOwnedRaw { data: ::std::ptr::null_mut(), len: 0, cap: 0 };".into());
            body.push(format!("{callo};"));
            // LG7-7 (R-6f-12a): a Vec<Vec<T>> result adopts the outer buffer and every row (and each row's Strings)
            body.push(match crate::llvmgen::host_nested_vec_ret(f) {
                Some("string") => "pruv__adopt_rows(pruv__out, |r| pruv__adopt_strings(r))".into(),
                Some(e) => format!("pruv__adopt_rows(pruv__out, |r| pruv__adopt_vec(r.data.cast::<{e}>(), r.len, r.cap))"),
                // The third word of each view is zero. Only the outer allocation is transferred.
                None if crate::borrowed::text_list_result(f) => "pruv__adopt_vec_drop(pruv__out.data.cast::<pruv_owned::PruvOwnedRaw>(), pruv__out.len, pruv__out.cap, |v| { let b = if v.data.is_null() { &[][..] } else { ::std::slice::from_raw_parts(v.data, v.len as usize) }; ::std::str::from_utf8_unchecked(b) })".into(),
                None => "pruv__adopt_strings(pruv__out)".into(),
            });
        } else if let Some(size) = crate::llvmgen::host_string_sum(&tt, &f.ret) {
            // L-LG11: the tagged descriptor words; the String adopts the Pruv buffer (PERFRM4-E3)
            body.push(format!("let mut pruv__out = [0i64; {}];", size / 8));
            let mut a2 = args.clone();
            a2.push("pruv__out.as_mut_ptr()".to_string());
            body.push(format!(
                "{}pruv_abi_{}({});",
                sp,
                typed_abi_name(f),
                a2.join(", ")
            ));
            let at = if crate::llvmgen::host_string_sum_nested(&f.ret) {
                2
            } else {
                1
            };
            let payload = crate::llvmgen::host_option_payload(&f.ret)
                .filter(|_| crate::llvmgen::host_opt_vec_ret(&f.ret));
            if let Some(elem) = table {
                // The typed host owns the ABI rows until JS consumes them. Their
                // drop glue covers cancellation and a partially converted array.
                body.push(format!(r#"let pruv__s = |o: &[i64; 4]| {{
        unsafe extern "C" {{ fn pruv_runtime_rust_allocator_v2(); }}
        let _ = ::std::hint::black_box(pruv_runtime_rust_allocator_v2 as unsafe extern "C" fn());
        if o[3] == 0 {{ Vec::new() }} else {{ Vec::from_raw_parts(o[1] as *mut pruv_elements::{elem}, o[2] as usize, o[3] as usize) }}
    }};"#));
            } else if let Some(elem) = crate::llvmgen::option_record_vec_element(&f.ret)
                .or_else(|| crate::llvmgen::result_vec_ok_elem(&tt, &f.ret))
            {
                // GAPFIX-30: also the Ok vector of a `Result<Vec<R|E>, F>` (40 bytes: tag, descriptor, error word)
                let value = adopt_element(&tt, elem, "e");
                body.push(format!("let pruv__s = |o: &[i64; {}]| pruv__adopt_vec_drop(o[1] as *mut pruv_elements::{elem}, o[2], o[3], |e| {value});", size / 8));
            } else if payload == Some("vec<string>") {
                // R-6f-23 (GAPFIX-11): the Vec<String> and its element Strings move to the host (LG-27 adopt)
                body.push("let pruv__s = |o: &[i64; 4]| pruv__adopt_strings(pruv_owned::PruvOwnedRaw { data: o[1] as *mut u8, len: o[2], cap: o[3] });".into());
            } else if payload.is_some() {
                // R-6f-23 (GAPFIX-11): a scalar / wide Vec adopts the Pruv buffer (element type from the result type)
                body.push(
                    "let pruv__s = |o: &[i64; 4]| pruv__adopt_vec(o[1] as *mut _, o[2], o[3]);"
                        .into(),
                );
            } else {
                body.push(format!("let pruv__s = |o: &[i64; {}]| pruv__adopt_string(o[{at}] as *mut u8, o[{}], o[{}]);", size / 8, at + 1, at + 2));
            }
            body.push(match size {
                32 => "if pruv__out[0] != 0 { Some(pruv__s(&pruv__out)) } else { None }".to_string(),
                40 => format!("if pruv__out[0] != 0 {{ Ok(pruv__s(&pruv__out)) }} else {{ Err({}) }}", sum_error_value(&tt, crate::llvmgen::g_error(&f.ret), "pruv__out[4]")),
                _ =>"if pruv__out[0] == 0 { Err(pruv__out[5]) } else if pruv__out[1] != 0 { Ok(Some(pruv__s(&pruv__out))) } else { Ok(None) }".to_string(),
            });
        } else if f.ret == "unit" {
            body.push(format!("{};", call));
        } else if f.ret == "f64" || crate::intwidth::of(&f.ret).is_some() || f.ret == "bool" {
            body.push(call);
        } else if f.ret == "array_bool" {
            // G2 A5: after the check, take it as a Rust bool
            body.push(
                "let mut pruv__out = Pruv__ArrayBool { data: ::std::ptr::null_mut(), len: 0 };"
                    .to_string(),
            );
            body.push(format!("{};", callo));
            body.push("pruv_check_bool(pruv__out.data, pruv__out.len);".to_string());
            body.push(
                "if pruv__out.len > 0 { ::std::vec::Vec::from_raw_parts(pruv__out.data as *mut bool, pruv__out.len as usize, \
                 pruv__out.len as usize) } else { ::std::vec::Vec::new() }"
                    .to_string(),
            );
        } else if crate::borrowed::option_view_result(&f.ret) {
            body.push("let mut pruv__out = Pruv__OptionalView { tag: 0, data: ::std::ptr::null(), len: 0 };".into());
            body.push(format!("{callo};"));
            let value = if crate::borrowed::is_option_str_view(&f.ret) {
                "::std::str::from_utf8_unchecked(pruv__bytes)"
            } else {
                "pruv__bytes"
            };
            body.push(format!("if pruv__out.tag == 0 {{ None }} else {{ let pruv__bytes = if pruv__out.data.is_null() {{ &[][..] }} else {{ ::std::slice::from_raw_parts(pruv__out.data, pruv__out.len as usize) }}; Some({value}) }}"));
        } else if crate::llvmgen::view_ret(f)
            && matches!(f.ret.as_str(), "str" | "array_u8" | "array_u16")
        {
            // GAPFIX-2: a view result is `{ ptr, len }` into the `from` arguments or static data; the host owns nothing
            // (GAPFIX-14a S4d: a `ref [u16]` result counts `len` in u16 elements)
            let (out_ty, empty, elem) = match f.ret.as_str() {
                "str" => ("Pruv__Str", "\"\"", "u8"),
                "array_u16" => ("Pruv__ArrayU16", "&[]", "u16"),
                _ => ("Pruv__ArrayU8", "&[]", "u8"),
            };
            if direct {
                body.push(format!("let pruv__out = {call};"));
            } else {
                body.push(format!(
                    "let mut pruv__out = {out_ty} {{ data: ::std::ptr::null_mut(), len: 0 }};"
                ));
                body.push(format!("{callo};"));
            }
            let view = format!("::std::slice::from_raw_parts(pruv__out.data as *const {elem}, pruv__out.len as usize)");
            // Preserve empty byte offsets. Static [] can point at a byte-aligned global, unsuitable for u16.
            let present = if elem == "u16" {
                "pruv__out.len > 0"
            } else {
                "!pruv__out.data.is_null()"
            };
            body.push(format!(
                "if {present} {{ {} }} else {{ {empty} }}",
                if f.ret == "str" {
                    format!("::std::str::from_utf8_unchecked({view})")
                } else {
                    view.to_string()
                }
            ));
        } else if f.ret == "str" {
            // G2 B2: after the check, take it as a Rust String
            body.push(
                "let mut pruv__out = Pruv__Str { data: ::std::ptr::null_mut(), len: 0 };"
                    .to_string(),
            );
            body.push(format!("{};", callo));
            body.push("pruv_check_utf8(pruv__out.data, pruv__out.len);".to_string());
            body.push(
                "if pruv__out.len > 0 { ::std::string::String::from_utf8_unchecked(::std::vec::Vec::from_raw_parts(pruv__out.data, \
                 pruv__out.len as usize, pruv__out.len as usize)) } else { ::std::string::String::new() }"
                    .to_string(),
            );
        } else if is_array_name(&f.ret) {
            let out_ty = if f.ret == "array_u8" {
                "Pruv__ArrayU8"
            } else if f.ret == "array_u16" {
                "Pruv__ArrayU16"
            } else {
                "Pruv__Array"
            };
            body.push(format!(
                "let mut pruv__out = {} {{ data: ::std::ptr::null_mut(), len: 0 }};",
                out_ty
            ));
            body.push(format!("{};", callo));
            body.push(
                "if pruv__out.len > 0 { ::std::vec::Vec::from_raw_parts(pruv__out.data, pruv__out.len as usize, \
                 pruv__out.len as usize) } else { ::std::vec::Vec::new() }"
                    .to_string(),
            );
        } else if f.ret == "option" || f.ret == "result" {
            // LG4b: tag at word 0, value at word 1 (the `__typed` out-pointer form)
            body.push("let mut pruv__out = [0i64; 2];".to_string());
            let mut a2 = args.clone();
            a2.push("pruv__out.as_mut_ptr()".to_string());
            body.push(format!(
                "{}pruv_abi_{}({});",
                sp,
                typed_abi_name(f),
                a2.join(", ")
            ));
            body.push(
                if f.ret == "option" {
                    "if pruv__out[0] != 0 { Some(pruv__out[1]) } else { None }"
                } else {
                    "if pruv__out[0] != 0 { Ok(pruv__out[1]) } else { Err(pruv__out[1]) }"
                }
                .to_string(),
            );
        } else if is_agg(&f.ret) {
            body.push(format!(
                "let mut pruv__out = [0i64; {}];",
                words(&tt, &f.ret)?
            ));
            let mut a2 = args.clone();
            a2.push("pruv__out.as_mut_ptr()".to_string());
            body.push(format!(
                "{}pruv_abi_{}({});",
                sp,
                typed_abi_name(f),
                a2.join(", ")
            ));
            body.push(rs_de(&tt, &f.ret, "pruv__out", 0)?);
        } else {
            body.push(format!("let pruv__out = {};", call));
            if f.ret == "option" {
                body.push(
                    "if pruv__out.tag != 0 { Some(pruv__out.value) } else { None }".to_string(),
                );
            } else {
                body.push(
                    "if pruv__out.tag != 0 { Ok(pruv__out.value) } else { Err(pruv__out.value) }"
                        .to_string(),
                );
            }
        }
        // GAPFIX-31: the nested shims follow the parameters' own (llvmgen weak forwarders use the same order)
        hv_slots.extend(hv_nested_slots);
        if !hv_slots.is_empty() {
            hv_shims.push(format!("#[allow(non_upper_case_globals)]\nstatic {}: [unsafe extern \"C\" fn(*const ::std::ffi::c_void, i64, *mut ::std::ffi::c_void, *mut ::std::ffi::c_void, u64); {}] = [{}];",
                hv_table_name(&f.name), hv_slots.len(), hv_slots.join(", ")));
        }
        if f.params
            .iter()
            .any(|p| host_views.contains(&(f.name.clone(), p.name.clone())))
        {
            // GAPFIX-23: the `__hostview` entry, with the view keep as its last argument
            let typed = format!("{}pruv_abi_{}(", sp, typed_abi_name(f));
            for b in body.iter_mut() {
                if let Some(at) = b.find(&typed) {
                    let mut depth = 0i32;
                    let open = at + typed.len() - 1;
                    let close = b[open..]
                        .char_indices()
                        .find(|&(_, c)| {
                            depth += match c {
                                '(' => 1,
                                ')' => -1,
                                _ => 0,
                            };
                            depth == 0
                        })
                        .map(|(j, _)| open + j);
                    if let Some(close) = close {
                        let k = if hv_keep {
                            "&mut pruv__k as *mut pruv_conv::Keep as *mut ::std::ffi::c_void"
                        } else {
                            "::std::ptr::null_mut()"
                        };
                        // GAPFIX-24: the entry's constant shim table (slot order = host-view parameter order,
                        // llvmgen::host_view_shim): the module's weak forwarders call through it when the strong
                        // shim symbols are not linked
                        let t = format!(
                            "{}.as_ptr() as *const ::std::ffi::c_void",
                            hv_table_name(&f.name)
                        );
                        *b = format!(
                            "{}{}pruv_abi_{}__hostview({}, {t}, {k}{}",
                            &b[..at],
                            sp,
                            f.name,
                            &b[open + 1..close],
                            &b[close..]
                        );
                    }
                }
            }
        }
        if !post.is_empty() {
            // GAPFIX-14c5 A1-core: inout write-back after the call (a stop exits the process, R-6p-11)
            let last = body.pop().unwrap_or_default();
            if last.trim_end().ends_with(';') {
                body.push(last);
                body.extend(post);
            } else {
                body.push(format!("let pruv__ret = {{ {last} }};"));
                body.extend(post);
                body.push("pruv__ret".into());
            }
        }
        o.push(ALLOW.to_string());
        let body_txt: Vec<String> = body.iter().map(|b| format!("        {}", b)).collect();
        o.push(format!(
            "#[inline]\n{}fn {}{}({}){} {{\n    unsafe {{\n{}\n    }}\n}}",
            if raw.is_some() { "pub(crate) " } else { "pub " },
            f.name,
            if f.borrowed_result { "<'a>" } else { "" },
            ps,
            ret,
            body_txt.join("\n")
        ));
        if raw.is_some() {
            raw_items.push((
                f.name.clone(),
                ps.clone(),
                ret.clone(),
                f.params.iter().map(|p| p.name.clone()).collect(),
            ));
        }
    }
    o.extend(hv_shims);
    if let Some(mode) = &raw {
        // P09: manifest raw_entries; the wrappers above are pub(crate)
        // P10: "c" emits the "crate" module, then the pruv_c adapter (before the G6 shim)
        for (f, host) in prog.functions.iter().zip(&hosts) {
            if *host && f.foreign.is_none() && crate::llvmgen::float_signature(f, &tt) {
                let ps = f
                    .params
                    .iter()
                    .map(|p| format!("{}: {}", p.name, crate::llvmgen::float_param_type(p)))
                    .collect::<Vec<_>>()
                    .join(", ");
                let ret = if f.ret == "unit" {
                    String::new()
                } else {
                    format!(" -> {}", crate::llvmgen::float_return_type(f))
                };
                raw_items.push((
                    f.name.clone(),
                    ps,
                    ret,
                    f.params.iter().map(|p| p.name.clone()).collect(),
                ));
            }
        }
        let is_c = mode == "c";
        o.push(crate::codegen::raw_module(
            if is_c { "crate" } else { mode },
            &raw_items,
        ));
        if is_c {
            let entries: Vec<CEntry> = prog
                .functions
                .iter()
                .zip(&hosts)
                .filter(|(f, host)| {
                    **host
                        && f.foreign.is_none()
                        && (crate::llvmgen::is_host_abi_fn(f, &tt, explicit, true)
                            || crate::llvmgen::float_signature(f, &tt))
                })
                .filter_map(|(f, _)| c_entry(f))
                .collect();
            o.push(c_module(&entries, prog.pkg_name.as_deref())); // P10H: pkg None is an internal error
        }
    }
    if let Some(sh) = shim {
        // G6 A3: the bridge shim module, exactly once, last (Python shim.rstrip("\n"))
        o.push(sh.trim_end_matches('\n').to_string());
    }
    let mut s = o.join("\n");
    s.push('\n');
    let s = drop_unused_adopt(s);
    // P9b (R-6x-4): the wrappers of impl functions print as `impl Owner { .. }` items, as in the Rust back end
    let bindings = crate::impl_shape::impl_shape(s, prog);
    if prog
        .types
        .iter()
        .any(|d| matches!(d, TypeDecl::Struct(s) if s.sealed))
    {
        Ok(format!(
            "mod pruv_sealed_bindings {{\n{bindings}}}\npub use self::pruv_sealed_bindings::*;\n"
        ))
    } else {
        Ok(bindings)
    }
}

/// P10: kind of a non-state parameter of a C entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CKind {
    F64,
    I64,
    Bool,
    RoI64,
    RoU8,
    RoBool,
    Str,
    MutI64,
    MutU8,
    MutBool,
}

/// P10: return kind of a C entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CRet {
    F64,
    I64,
    Bool,
    Unit,
}

/// P10: what `c_module` needs of one eligible host entry.
#[derive(Clone, Debug)]
pub struct CEntry {
    pub name: String,
    pub state_mut: bool,
    pub params: Vec<(String, CKind)>,
    pub ret: CRet,
    pub rebuild: bool,
}

/// P10: the C entry of a host function; None when it is not eligible (no pruv_h_ function).
pub fn c_entry(f: &Function) -> Option<CEntry> {
    let first = f.params.first()?;
    if first.ty != "array" {
        return None;
    }
    let mut params: Vec<(String, CKind)> = Vec::new();
    for p in &f.params[1..] {
        let inout = p.mode_pos.is_some();
        let k = match (p.ty.as_str(), inout) {
            ("i64", false) => CKind::I64,
            ("f64", false) => CKind::F64,
            ("bool", false) => CKind::Bool,
            ("array", false) => CKind::RoI64,
            ("array_u8", false) => CKind::RoU8,
            ("array_bool", false) => CKind::RoBool,
            ("str", false) => CKind::Str,
            ("array", true) => CKind::MutI64,
            ("array_u8", true) => CKind::MutU8,
            ("array_bool", true) => CKind::MutBool,
            _ => return None,
        };
        params.push((p.name.clone(), k));
    }
    let ret = match f.ret.as_str() {
        "i64" => CRet::I64,
        "f64" => CRet::F64,
        "bool" => CRet::Bool,
        "unit" => CRet::Unit,
        _ => return None,
    };
    let rebuild = f.params.len() == 2
        && first.mode_pos.is_none()
        && ret == CRet::I64
        && params.len() == 1
        && params[0].1 == CKind::MutI64;
    Some(CEntry {
        name: f.name.clone(),
        state_mut: first.mode_pos.is_some(),
        params,
        ret,
        rebuild,
    })
}

const C_HEAD: &str = r##"// P10: manifest raw_entries = "c": pruv_c is the C adapter. One opaque handle owns the resident state in a
// pruv_raw::PruvStore; every extern "C" function catches a Rust panic (no unwind crosses into C) and returns a status.
// A poisoned handle refuses every call but is still freed. Only the LLVM bindings carry this module.
// P10H: every global symbol carries the program prefix <pkg>__ so two Pruv programs link into one C binary.
#[allow(dead_code, unexpected_cfgs)]
pub mod pruv_c {
    //! Caller contract of every `pub unsafe extern "C" fn` below (the adapter cannot check what it cannot see):
    //! - the handle comes from @P@pruv_handle_new and has not been freed;
    //! - no concurrent or reentrant use of one handle;
    //! - each (pointer, length) pair with length > 0 points to `length` initialized elements inside one live
    //!   allocation, readable (writable for an inout parameter) and not accessed by anyone else for the duration
    //!   of the call;
    //! - ret points to a writable i64.
    //!
    //! The adapter checks null, sign, alignment, size (every array, new state and rebuilt state has at most 2^40
    //! elements, the Pruv array bound), address overflow and overlap among the call's buffers and the handle, but it
    //! cannot check allocation size or provenance.
    /// Statuses of every @P@pruv_h_* / @P@pruv_hr_* / @P@pruv_hb_* call: 0 ok, 1 poisoned (refused before any argument
    /// is read, nothing ran), 2 bad arguments (refused, nothing ran), 3 a Rust panic unwound to the adapter (if it
    /// happened inside the store it poisoned the handle). A batch (`hb`) answers 1 and 2 for the whole call before any
    /// item runs, except a bad item, which is answered 2 after the items before it ran. Checked failures inside
    /// LLVM-compiled code (range, arithmetic, requires) and G6 host-callback failures end the process (exit 101);
    /// they never return a status.
    pub const PRUV_OK: i32 = 0;
    pub const PRUV_POISONED: i32 = 1;
    pub const PRUV_BAD_ARGS: i32 = 2;
    pub const PRUV_PANICKED: i32 = 3;
    /// Opaque to C (one pointer). Owns the resident state; the C side never sees the state buffer.
    pub struct PruvHandle {
        store: super::pruv_raw::PruvStore<::std::vec::Vec<i64>>,
    }
    // The Pruv array length bound (SPEC section 7 item 6, assumed by the verifier for every array parameter):
    // 0 <= n <= min(2^40, isize::MAX / size_of::<T>()). Checked once where a C buffer or a new or rebuilt state
    // enters proved code; never inside the entries.
    #[inline(always)]
    fn len_ok<T>(n: i64) -> bool {
        n >= 0 && n as u64 <= ((isize::MAX as u64) / (::std::mem::size_of::<T>() as u64)).min(1u64 << 40)
    }
    // A C (pointer, length) pair as a slice: None for a length outside len_ok, or for a null or misaligned
    // pointer with a nonzero length, or whose end address overflows. Length 0 never reads the pointer.
    #[inline(always)]
    unsafe fn ro<'a, T>(p: *const T, n: i64) -> Option<&'a [T]> {
        if n == 0 {
            return Some(&[]);
        }
        if !len_ok::<T>(n)
            || (p as usize).checked_add(n as usize * ::std::mem::size_of::<T>()).is_none() || p.is_null()
            || (p as usize) % ::std::mem::align_of::<T>() != 0 {
            return None;
        }
        Some(unsafe { ::std::slice::from_raw_parts(p, n as usize) })
    }
    #[inline(always)]
    unsafe fn mt<'a, T>(p: *mut T, n: i64) -> Option<&'a mut [T]> {
        if n == 0 {
            return Some(&mut []);
        }
        if !len_ok::<T>(n)
            || (p as usize).checked_add(n as usize * ::std::mem::size_of::<T>()).is_none() || p.is_null()
            || (p as usize) % ::std::mem::align_of::<T>() != 0 {
            return None;
        }
        Some(unsafe { ::std::slice::from_raw_parts_mut(p, n as usize) })
    }
    // Byte range of a (pointer, length) pair; empty for a length <= 0.
    #[inline(always)]
    fn span<T>(p: *const T, n: i64) -> (usize, usize) {
        let s = p as usize;
        (s, s.saturating_add((n.max(0) as usize).saturating_mul(::std::mem::size_of::<T>())))
    }
    // A C table of n elements, read by index with raw reads: true for n == 0, else n is positive and not oversized
    // and the pointer is non-null, aligned and its end address does not overflow.
    #[inline(always)]
    fn tab<T>(p: *const T, n: i64) -> bool {
        n == 0 || (n > 0 && n as u64 <= (isize::MAX as u64) / (::std::mem::size_of::<T>() as u64)
            && (p as usize).checked_add(n as usize * ::std::mem::size_of::<T>()).is_some() && !p.is_null()
            && (p as usize) % ::std::mem::align_of::<T>() == 0)
    }
    // Empty ranges never overlap.
    #[inline(always)]
    fn apart(a: (usize, usize), b: (usize, usize)) -> bool {
        !(a.0 < a.1 && b.0 < b.1 && a.0 < b.1 && b.0 < a.1)
    }
    #[inline(always)]
    fn bools(s: &[u8]) -> Option<&[bool]> {
        if s.iter().all(|b| *b <= 1) { Some(unsafe { &*(s as *const [u8] as *const [bool]) }) } else { None }
    }
    #[inline(always)]
    fn bools_mut(s: &mut [u8]) -> Option<&mut [bool]> {
        if s.iter().all(|b| *b <= 1) { Some(unsafe { &mut *(s as *mut [u8] as *mut [bool]) }) } else { None }
    }
    // Runs one C call; a caught panic becomes PRUV_PANICKED (its payload is leaked, never dropped across C).
    #[inline(always)]
    fn guard(f: impl FnOnce() -> i32) -> i32 {
        match ::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(f)) {
            Ok(s) => s,
            Err(e) => {
                ::std::mem::forget(e);
                PRUV_PANICKED
            }
        }
    }
    /// A new handle whose state is `len` zero words (call the program's init entry next); null for a length
    /// outside 0..=2^40. Free it with @P@pruv_handle_free.
    #[unsafe(no_mangle)]
    pub extern "C" fn @P@pruv_handle_new(len: i64) -> *mut PruvHandle {
        if !len_ok::<i64>(len) {
            return ::std::ptr::null_mut();
        }
        match ::std::panic::catch_unwind(|| {
            ::std::boxed::Box::into_raw(::std::boxed::Box::new(PruvHandle {
                store: super::pruv_raw::PruvStore::new(::std::vec![0i64; len as usize]),
            }))
        }) {
            Ok(p) => p,
            Err(e) => {
                ::std::mem::forget(e);
                ::std::ptr::null_mut()
            }
        }
    }
    /// Frees a handle and its state, poisoned or not; null is ignored. The handle must come from @P@pruv_handle_new and
    /// is never used again: without a registry a double free or a later call cannot be detected.
    /// # Safety
    /// The pruv_c caller contract (module docs) holds.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn @P@pruv_handle_free(h: *mut PruvHandle) {
        if h.is_null() {
            return;
        }
        let _ = guard(|| {
            drop(unsafe { ::std::boxed::Box::from_raw(h) });
            PRUV_OK
        });
    }
    /// 1 if a panic poisoned the handle, 0 if not, PRUV_BAD_ARGS for null.
    /// # Safety
    /// The pruv_c caller contract (module docs) holds.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn @P@pruv_handle_poisoned(h: *const PruvHandle) -> i32 {
        match unsafe { h.as_ref() } {
            Some(h) => h.store.is_poisoned() as i32,
            None => PRUV_BAD_ARGS,
        }
    }
    /// Probe builds only (rustc --cfg pruv_c_probe): panics inside the store with a payload whose Drop itself
    /// panics, as a failing call would; guard must never drop the payload.
    /// # Safety
    /// The pruv_c caller contract (module docs) holds.
    #[cfg(pruv_c_probe)]
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn @P@pruv_handle_probe_panic(h: *mut PruvHandle) -> i32 {
        struct Bomb;
        impl Drop for Bomb {
            fn drop(&mut self) {
                panic!("pruv_c probe payload dropped")
            }
        }
        guard(|| {
            let hd = match unsafe { h.as_mut() } {
                Some(h) => h,
                None => return PRUV_BAD_ARGS,
            };
            match hd.store.with(|_| -> () { ::std::panic::panic_any(Bomb) }) {
                Ok(()) => PRUV_OK,
                Err(_) => PRUV_POISONED,
            }
        })
    }
    /// Probe builds only: the length predicate len_ok for `elem` = 1 (u8 elements) or 8 (i64 elements); 1 if accepted.
    #[cfg(pruv_c_probe)]
    #[unsafe(no_mangle)]
    pub extern "C" fn @P@pruv_handle_probe_len(n: i64, elem: i64) -> i32 {
        (if elem == 1 { len_ok::<u8>(n) } else { len_ok::<i64>(n) }) as i32
    }"##;

const C_RET_CHECK: [&str; 3] = [
    "            if ret.is_null() || (ret as usize) % ::std::mem::align_of::<@RET@>() != 0 || (ret as usize).checked_add(::std::mem::size_of::<@RET@>()).is_none() {",
    "                return PRUV_BAD_ARGS;",
    "            }",
];

fn c_kind_doc(k: &CKind) -> &'static str {
    match k {
        CKind::I64 => "i64",
        CKind::F64 => "C double",
        CKind::Bool => "bool, 0/1 as i64",
        CKind::RoI64 => "[i64] pointer, length",
        CKind::RoU8 => "[u8] pointer, length",
        CKind::RoBool => "[bool] pointer, length; bytes 0/1",
        CKind::Str => "str pointer, length; UTF-8",
        CKind::MutI64 => "inout [i64] pointer, length",
        CKind::MutU8 => "inout [u8] pointer, length",
        CKind::MutBool => "inout [bool] pointer, length; bytes 0/1",
    }
}

fn c_entry_text(e: &CEntry) -> String {
    let has_ret = e.ret != CRet::Unit;
    let mut l: Vec<String> = Vec::new();
    let mut doc = format!("    /// C entry for `{}`", e.name);
    if !e.params.is_empty() {
        let items: Vec<String> = e
            .params
            .iter()
            .enumerate()
            .map(|(i, (un, k))| format!("a{} = `{}` ({})", i, un, c_kind_doc(k)))
            .collect();
        doc.push_str(": ");
        doc.push_str(&items.join(", "));
    }
    doc.push_str("; the handle's state is its first argument.");
    if has_ret {
        doc.push_str(" On PRUV_OK the result is in *ret.");
    }
    l.push(doc);
    l.push("    /// # Safety".to_string());
    l.push("    /// The pruv_c caller contract (module docs) holds.".to_string());
    l.push("    #[unsafe(no_mangle)]".to_string());
    // no user parameter name is a Rust identifier below: the i-th parameter after the state is a{i}
    let params: Vec<(String, CKind)> = e
        .params
        .iter()
        .enumerate()
        .map(|(i, (_, k))| (format!("a{}", i), *k))
        .collect();
    let mut sig: Vec<String> = vec!["h: *mut PruvHandle".to_string()];
    for (n, k) in &params {
        match k {
            CKind::I64 | CKind::Bool => sig.push(format!("{}: i64", n)),
            CKind::F64 => sig.push(format!("{n}: f64")),
            CKind::RoI64 => sig.push(format!("{n}: *const i64, {n}_len: i64", n = n)),
            CKind::RoU8 | CKind::RoBool | CKind::Str => {
                sig.push(format!("{n}: *const u8, {n}_len: i64", n = n))
            }
            CKind::MutI64 => sig.push(format!("{n}: *mut i64, {n}_len: i64", n = n)),
            CKind::MutU8 | CKind::MutBool => sig.push(format!("{n}: *mut u8, {n}_len: i64", n = n)),
        }
    }
    let ret_ty = if e.ret == CRet::F64 { "f64" } else { "i64" };
    if has_ret {
        sig.push(format!("ret: *mut {ret_ty}"));
    }
    l.push(format!(
        "    pub unsafe extern \"C\" fn @P@pruv_h_{}({}) -> i32 {{",
        e.name,
        sig.join(", ")
    ));
    l.push("        guard(|| unsafe {".to_string());
    for s in [
        "            let hd = match h.as_mut() {",
        "                Some(h) => h,",
        "                None => return PRUV_BAD_ARGS,",
        "            };",
        "            if hd.store.is_poisoned() {",
        "                return PRUV_POISONED;",
        "            }",
    ] {
        l.push(s.to_string());
    }
    if has_ret {
        l.extend(C_RET_CHECK.iter().map(|s| s.replace("@RET@", ret_ty)));
    }
    for (n, k) in &params {
        if *k == CKind::Bool {
            l.push(format!("            if {n} != 0 && {n} != 1 {{", n = n));
            l.push("                return PRUV_BAD_ARGS;".to_string());
            l.push("            }".to_string());
        }
    }
    // overlap check: (local, span text, mutable); each byte range is computed once (P10.3: recomputing it per
    // pair cost ~1 ns a call).
    let mut b: Vec<(String, String, bool)> = Vec::new();
    for (n, k) in &params {
        match k {
            CKind::RoI64 | CKind::RoU8 | CKind::RoBool | CKind::Str => b.push((
                format!("sp_{}", n),
                format!("span({n}, {n}_len)", n = n),
                false,
            )),
            CKind::MutI64 | CKind::MutU8 | CKind::MutBool => b.push((
                format!("sp_{}", n),
                format!("span({n}, {n}_len)", n = n),
                true,
            )),
            _ => {}
        }
    }
    if has_ret {
        b.push(("sp_ret".to_string(), "span(ret, 1)".to_string(), true));
    }
    b.push((
        "sp_h".to_string(),
        "span(h as *const PruvHandle, 1)".to_string(),
        true,
    ));
    let mut pairs: Vec<String> = Vec::new();
    for i in 0..b.len() {
        for j in (i + 1)..b.len() {
            if b[i].2 || b[j].2 {
                pairs.push(format!("apart({}, {})", b[i].0, b[j].0));
            }
        }
    }
    if !pairs.is_empty() {
        let names: Vec<&str> = b.iter().map(|v| v.0.as_str()).collect();
        let spans: Vec<&str> = b.iter().map(|v| v.1.as_str()).collect();
        l.push(format!(
            "            let ({}) = ({});",
            names.join(", "),
            spans.join(", ")
        ));
        l.push(format!("            if !({}) {{", pairs.join(" && ")));
        l.push("                return PRUV_BAD_ARGS;".to_string());
        l.push("            }".to_string());
    }
    if let Some(lf) = c_len_first(&params) {
        l.push(format!("            if !({}) {{", lf));
        l.push("                return PRUV_BAD_ARGS;".to_string());
        l.push("            }".to_string());
    }
    let mut args: Vec<String> = vec![if e.state_mut {
        "&mut st[..]".to_string()
    } else {
        "&st[..]".to_string()
    }];
    for (n, k) in &params {
        let expr = match k {
            CKind::I64 | CKind::F64 => {
                args.push(n.clone());
                continue;
            }
            CKind::Bool => {
                args.push(format!("{} != 0", n));
                continue;
            }
            CKind::RoI64 | CKind::RoU8 => format!("ro({n}, {n}_len)", n = n),
            CKind::Str => format!(
                "ro({n}, {n}_len).and_then(|b| ::std::str::from_utf8(b).ok())",
                n = n
            ),
            CKind::RoBool => format!("ro({n}, {n}_len).and_then(bools)", n = n),
            CKind::MutI64 | CKind::MutU8 => format!("mt({n}, {n}_len)", n = n),
            CKind::MutBool => format!("mt({n}, {n}_len).and_then(bools_mut)", n = n),
        };
        l.push(format!("            let {} = match {} {{", n, expr));
        l.push("                Some(v) => v,".to_string());
        l.push("                None => return PRUV_BAD_ARGS,".to_string());
        l.push("            };".to_string());
        args.push(n.clone());
    }
    l.push(format!(
        "            match hd.store.with(|st| super::{}({})) {{",
        e.name,
        args.join(", ")
    ));
    match e.ret {
        CRet::Unit => l.push("                Ok(()) => PRUV_OK,".to_string()),
        r => {
            l.push("                Ok(v) => {".to_string());
            l.push(
                if r == CRet::Bool {
                    "                    *ret = v as i64;"
                } else {
                    "                    *ret = v;"
                }
                .to_string(),
            );
            l.push("                    PRUV_OK".to_string());
            l.push("                }".to_string());
        }
    }
    l.push("                Err(_) => PRUV_POISONED,".to_string());
    l.push("            }".to_string());
    l.push("        })".to_string());
    l.push("    }".to_string());
    l.join("\n")
}

fn c_rebuild_text(name: &str) -> String {
    let mut l: Vec<String> = Vec::new();
    l.push(format!(
        "    /// C rebuild for `{}`: runs it from the handle's state into a fresh zeroed buffer of new_len words and, when",
        name
    ));
    l.push("    /// it returns 0, makes that buffer the handle's state (the old one is freed); otherwise the state is unchanged.".to_string());
    l.push("    /// # Safety".to_string());
    l.push("    /// The pruv_c caller contract (module docs) holds.".to_string());
    l.push("    #[unsafe(no_mangle)]".to_string());
    l.push(format!("    pub unsafe extern \"C\" fn @P@pruv_hr_{}(h: *mut PruvHandle, new_len: i64, ret: *mut i64) -> i32 {{", name));
    l.push("        guard(|| unsafe {".to_string());
    for s in [
        "            let hd = match h.as_mut() {",
        "                Some(h) => h,",
        "                None => return PRUV_BAD_ARGS,",
        "            };",
        "            if hd.store.is_poisoned() {",
        "                return PRUV_POISONED;",
        "            }",
    ] {
        l.push(s.to_string());
    }
    l.extend(C_RET_CHECK.iter().map(|s| s.replace("@RET@", "i64")));
    for s in [
        "            if !len_ok::<i64>(new_len) {",
        "                return PRUV_BAD_ARGS;",
        "            }",
        "            if !apart(span(ret, 1), span(h as *const PruvHandle, 1)) {",
        "                return PRUV_BAD_ARGS;",
        "            }",
        "            match hd.store.with(|st| {",
        "                let mut next = ::std::vec![0i64; new_len as usize];",
    ] {
        l.push(s.to_string());
    }
    l.push(format!(
        "                let r = super::{}(&st[..], &mut next[..]);",
        name
    ));
    for s in [
        "                if r == 0 {",
        "                    *st = next;",
        "                }",
        "                r",
        "            }) {",
        "                Ok(v) => {",
        "                    *ret = v;",
        "                    PRUV_OK",
        "                }",
        "                Err(_) => PRUV_POISONED,",
        "            }",
        "        })",
        "    }",
    ] {
        l.push(s.to_string());
    }
    l.join("\n")
}

/// C pointer type of an array-like kind (never called for I64/Bool).
fn c_ptr(k: &CKind) -> &'static str {
    match k {
        CKind::RoI64 => "*const i64",
        CKind::RoU8 | CKind::RoBool | CKind::Str => "*const u8",
        CKind::MutI64 => "*mut i64",
        CKind::MutU8 | CKind::MutBool => "*mut u8",
        CKind::I64 | CKind::F64 | CKind::Bool => unreachable!("c_ptr: scalar kind"),
    }
}

fn c_is_array(k: &CKind) -> bool {
    !matches!(k, CKind::I64 | CKind::F64 | CKind::Bool)
}

fn c_is_mut(k: &CKind) -> bool {
    matches!(k, CKind::MutI64 | CKind::MutU8 | CKind::MutBool)
}

/// T0: when a UTF-8 / bool scan (str, [bool]) comes before another array parameter, the condition that every
/// slice length is in len_ok, checked before any conversion so no buffer is read when a later length is oversized
/// (SPEC section 7, C adapter); None when no scan precedes another array (the conversions already check in order).
fn c_len_first(params: &[(String, CKind)]) -> Option<String> {
    let arrs: Vec<&(String, CKind)> = params.iter().filter(|(_, k)| c_is_array(k)).collect();
    let first_scan = arrs
        .iter()
        .position(|(_, k)| matches!(k, CKind::Str | CKind::RoBool | CKind::MutBool))?;
    if first_scan == arrs.len() - 1 {
        return None;
    }
    let parts: Vec<String> = arrs
        .iter()
        .map(|(x, k)| {
            let t = if matches!(k, CKind::RoI64 | CKind::MutI64) {
                "i64"
            } else {
                "u8"
            };
            format!("len_ok::<{}>({}_len)", t, x)
        })
        .collect();
    Some(parts.join(" && "))
}

/// Conversion of an array-like parameter `n` (pointer `n`, length `n_len`) to its Rust slice option.
fn c_conv(k: &CKind, n: &str) -> String {
    match k {
        CKind::RoI64 | CKind::RoU8 => format!("ro({n}, {n}_len)", n = n),
        CKind::Str => format!(
            "ro({n}, {n}_len).and_then(|b| ::std::str::from_utf8(b).ok())",
            n = n
        ),
        CKind::RoBool => format!("ro({n}, {n}_len).and_then(bools)", n = n),
        CKind::MutI64 | CKind::MutU8 => format!("mt({n}, {n}_len)", n = n),
        CKind::MutBool => format!("mt({n}, {n}_len).and_then(bools_mut)", n = n),
        CKind::I64 | CKind::F64 | CKind::Bool => unreachable!("c_conv: scalar kind"),
    }
}

/// P10H: the batched entry `@P@pruv_hb_NAME` (mutable state, i64 result): n items in one store access.
fn c_batch_text(e: &CEntry) -> String {
    let i12 = " ".repeat(12);
    let i16 = " ".repeat(16);
    let i20 = " ".repeat(20);
    let params: Vec<(String, CKind)> = e
        .params
        .iter()
        .enumerate()
        .map(|(i, (_, k))| (format!("a{}", i), *k))
        .collect();
    let mut sigb: Vec<String> = vec!["h: *mut PruvHandle".to_string(), "n: i64".to_string()];
    let mut reads: Vec<String> = Vec::new();
    let mut rnames: Vec<String> = Vec::new();
    let mut tabs: Vec<String> = vec![
        "tab(done as *const i64, 1)".to_string(),
        "tab(ret as *const i64, n)".to_string(),
    ];
    for (x, k) in &params {
        if !c_is_array(k) {
            let ty = if *k == CKind::F64 { "f64" } else { "i64" };
            sigb.push(format!("{x}: *const {ty}"));
            reads.push(format!("{}.add(i).read()", x));
            rnames.push(x.clone());
            tabs.push(format!("tab({}, n)", x));
        } else {
            sigb.push(format!("{}: *const {}", x, c_ptr(k)));
            sigb.push(format!("{}_len: *const i64", x));
            reads.push(format!("{}.add(i).read()", x));
            reads.push(format!("{}_len.add(i).read()", x));
            rnames.push(x.clone());
            rnames.push(format!("{}_len", x));
            tabs.push(format!("tab({}, n)", x));
            tabs.push(format!("tab({}_len, n)", x));
        }
    }
    sigb.push("ret: *mut i64".to_string());
    sigb.push("done: *mut i64".to_string());
    let mut l: Vec<String> = Vec::new();
    // fixed line breaks (independent of the entry name)
    l.push(format!("    /// C batch for `{}`: runs items 0..n in order inside one store access (one crossing, one panic", e.name));
    l.push("    /// guard) and stops after the first item whose result is nonzero. Item i takes aK[i] (and aK_len[i]) for".to_string());
    l.push("    /// each parameter and its result goes to ret[i]. On PRUV_OK or PRUV_BAD_ARGS *done is the number of items".to_string());
    l.push("    /// that ran (0 when the whole call is refused up front); a bad item i is refused before it runs (items".to_string());
    l.push("    /// before it ran). An up-front refusal writes *done = 0 only if done is non-null, aligned, and clear of the".to_string());
    l.push("    /// handle object and of the ret table (ret .. ret + 8 * max(n, 0) bytes); otherwise done is not written. A".to_string());
    l.push("    /// NULL handle (PRUV_BAD_ARGS), a poisoned handle (PRUV_POISONED) and a panic (PRUV_PANICKED) never write".to_string());
    l.push(
        "    /// *done. Tables are read with raw reads, so an item buffer may overlap a table."
            .to_string(),
    );
    l.push("    /// # Safety".to_string());
    l.push("    /// The pruv_c caller contract (module docs) holds for every item; each table has n readable elements.".to_string());
    l.push("    #[unsafe(no_mangle)]".to_string());
    l.push(format!(
        "    pub unsafe extern \"C\" fn @P@pruv_hb_{}({}) -> i32 {{",
        e.name,
        sigb.join(", ")
    ));
    l.push("        guard(|| unsafe {".to_string());
    l.push(format!("{}let hd = match h.as_mut() {{", i12));
    l.push(format!("{}Some(h) => h,", i16));
    l.push(format!("{}None => return PRUV_BAD_ARGS,", i16));
    l.push(format!("{}}};", i12));
    l.push(format!("{}if hd.store.is_poisoned() {{", i12));
    l.push(format!("{}return PRUV_POISONED;", i16));
    l.push(format!("{}}}", i12));
    l.push(format!("{}let (sp_rett, sp_done, sp_h) = (span(ret, n), span(done, 1), span(h as *const PruvHandle, 1));", i12));
    l.push(format!(
        "{}if !({} && apart(sp_rett, sp_done) && apart(sp_rett, sp_h) && apart(sp_done, sp_h)) {{",
        i12,
        tabs.join(" && ")
    ));
    l.push(format!("{}// up-front refusal: *done = 0 (no item ran) when done itself is a valid slot clear of the handle and the ret table", i16));
    l.push(format!(
        "{}if tab(done as *const i64, 1) && apart(sp_done, sp_rett) && apart(sp_done, sp_h) {{",
        i16
    ));
    l.push(format!("{}done.write(0);", i20));
    l.push(format!("{}}}", i16));
    l.push(format!("{}return PRUV_BAD_ARGS;", i16));
    l.push(format!("{}}}", i12));
    l.push(format!("{}match hd.store.with(|st| {{", i12));
    l.push(format!("{}let mut i: usize = 0;", i16));
    l.push(format!("{}while i < n as usize {{", i16));
    if !rnames.is_empty() {
        // a one-element tuple needs its trailing comma
        let tc = if rnames.len() == 1 { "," } else { "" };
        l.push(format!(
            "{}let ({}{}) = ({}{});",
            i20,
            rnames.join(", "),
            tc,
            reads.join(", "),
            tc
        ));
    }
    for (x, k) in &params {
        if *k == CKind::Bool {
            l.push(format!("{}if {x} != 0 && {x} != 1 {{", i20, x = x));
            l.push(format!("{}    return (i, PRUV_BAD_ARGS);", i20));
            l.push(format!("{}}}", i20));
        }
    }
    // own item buffers: (local, span text, mutable); the ret table, done and the handle are checked apart once before
    // the loop, so only pairs with an item buffer are checked per item
    let mut bb: Vec<(String, Option<String>, bool)> = Vec::new();
    for (x, k) in &params {
        if c_is_array(k) {
            bb.push((
                format!("sp_{}", x),
                Some(format!("span({x}, {x}_len)", x = x)),
                c_is_mut(k),
            ));
        }
    }
    let own_n = bb.len();
    bb.push(("sp_rett".to_string(), None, true));
    bb.push(("sp_done".to_string(), None, true));
    bb.push(("sp_h".to_string(), None, true));
    let mut pairsb: Vec<String> = Vec::new();
    for i in 0..own_n {
        for j in (i + 1)..bb.len() {
            if bb[i].2 || bb[j].2 {
                pairsb.push(format!("apart({}, {})", bb[i].0, bb[j].0));
            }
        }
    }
    if own_n > 0 {
        let tc = if own_n == 1 { "," } else { "" };
        let names: Vec<&str> = bb[..own_n].iter().map(|v| v.0.as_str()).collect();
        let spans: Vec<&str> = bb[..own_n]
            .iter()
            .map(|v| v.1.as_deref().unwrap_or(""))
            .collect();
        l.push(format!(
            "{}let ({}{}) = ({}{});",
            i20,
            names.join(", "),
            tc,
            spans.join(", "),
            tc
        ));
        l.push(format!("{}if !({}) {{", i20, pairsb.join(" && ")));
        l.push(format!("{}    return (i, PRUV_BAD_ARGS);", i20));
        l.push(format!("{}}}", i20));
    }
    if let Some(lf) = c_len_first(&params) {
        l.push(format!("{}if !({}) {{", i20, lf));
        l.push(format!("{}    return (i, PRUV_BAD_ARGS);", i20));
        l.push(format!("{}}}", i20));
    }
    let mut argsb: Vec<String> = vec!["&mut st[..]".to_string()];
    for (x, k) in &params {
        if c_is_array(k) {
            l.push(format!("{}let {} = match {} {{", i20, x, c_conv(k, x)));
            l.push(format!("{}    Some(v) => v,", i20));
            l.push(format!("{}    None => return (i, PRUV_BAD_ARGS),", i20));
            l.push(format!("{}}};", i20));
            argsb.push(x.clone());
        } else if *k == CKind::Bool {
            argsb.push(format!("{} != 0", x));
        } else {
            argsb.push(x.clone());
        }
    }
    l.push(format!(
        "{}let v = super::{}({});",
        i20,
        e.name,
        argsb.join(", ")
    ));
    l.push(format!("{}ret.add(i).write(v);", i20));
    l.push(format!("{}i += 1;", i20));
    l.push(format!("{}if v != 0 {{", i20));
    l.push(format!("{}    break;", i20));
    l.push(format!("{}}}", i20));
    l.push(format!("{}}}", i16));
    l.push(format!("{}(i, PRUV_OK)", i16));
    l.push(format!("{}}}) {{", i12));
    l.push(format!("{}Ok((k, s)) => {{", i16));
    l.push(format!("{}done.write(k as i64);", i20));
    l.push(format!("{}s", i20));
    l.push(format!("{}}}", i16));
    l.push(format!("{}Err(_) => PRUV_POISONED,", i16));
    l.push(format!("{}}}", i12));
    l.push("        })".to_string());
    l.push("    }".to_string());
    l.join("\n")
}

/// P10: the `pruv_c` module text (manifest raw_entries = "c"), without a trailing newline. P10H: every global symbol
/// is prefixed `<pkg>__` (the `@P@` placeholder of the text below); `pkg` is the program package name.
pub fn c_module(entries: &[CEntry], pkg: Option<&str>) -> String {
    let pkg = match pkg {
        Some(p) => p,
        None => panic!("internal: c_module: raw_entries \"c\" without a program package name"),
    };
    let mut parts: Vec<String> = vec![C_HEAD.to_string()];
    for e in entries {
        parts.push(c_entry_text(e));
        if e.state_mut && e.ret == CRet::I64 {
            parts.push(c_batch_text(e));
        }
        if e.rebuild {
            parts.push(c_rebuild_text(&e.name));
        }
    }
    parts.push("}".to_string());
    parts.join("\n").replace("@P@", &format!("{}__", pkg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_string_slice_checks_both_descriptor_paths() {
        let mut pre = Vec::new();
        strings_param(&mut pre, "w", "xs", false, true);
        let body = pre.join("\n");
        assert!(body.contains(&len_bound_stop("xs")));
        assert_eq!(
            body.matches(&len_bound_stop("pruv_elem").replace("(array length)", "(str length)"))
                .count(),
            2
        );
    }

    #[test]
    fn unused_adopt_helpers_drop() {
        // GAPFIX7B-N6: no caller -> no helper; a String caller keeps ADOPT and the ADOPT_VEC it calls, not ADOPT_STRINGS;
        // a Vec<String> caller keeps all three
        let none =
            format!("a\n{ADOPT_VEC_DROP}\n{ADOPT_VEC}\n{ADOPT}\n{ADOPT_STRINGS}\nfn f() {{}}\n");
        assert_eq!(drop_unused_adopt(none), "a\nfn f() {}\n");
        let text = format!(
            "{ADOPT_VEC}\n{ADOPT}\n{ADOPT_STRINGS}\nfn f() {{ pruv__adopt_string(p, 1, 1) }}\n"
        );
        assert_eq!(
            drop_unused_adopt(text),
            format!("{ADOPT_VEC}\n{ADOPT}\nfn f() {{ pruv__adopt_string(p, 1, 1) }}\n")
        );
        let strings =
            format!("{ADOPT_VEC}\n{ADOPT}\n{ADOPT_STRINGS}\nfn f() {{ pruv__adopt_strings(r) }}\n");
        assert_eq!(drop_unused_adopt(strings.clone()), strings);
        let vec_only = format!(
            "{ADOPT_VEC}\n{ADOPT}\n{ADOPT_STRINGS}\nfn f() {{ pruv__adopt_vec(p, 1, 1) }}\n"
        );
        assert_eq!(
            drop_unused_adopt(vec_only),
            format!("{ADOPT_VEC}\nfn f() {{ pruv__adopt_vec(p, 1, 1) }}\n")
        );
    }

    fn func(name: &str, params: Vec<(&str, &str)>, ret: &str) -> Function {
        Function {
            products: Vec::new(),
            borrow_from: None,
            borrowed_result: false,
            line: 1,
            col: 1,
            name: name.into(),
            params: params
                .into_iter()
                .map(|(n, t)| Param {
                    nominal_slice: false,
                    proof_read: false,
                    borrowed_keys: false,
                    view_source: None,
                    by_ref: false,
                    name: n.into(),
                    ty: t.into(),
                    refine: None,
                    take: false,
                    mode_pos: None,
                })
                .collect(),
            ret: ret.into(),
            effects: vec![],
            requires: vec![],
            ensures: vec![],
            body: vec![],
            ret_refine: None,
            tparams: vec![],
            foreign: None,
            cost: None,
            decreases: None,
            small_bound: None,
            x_auto: None,
            opaque: false,
            pred: false,
            lemma: false,
            ens_sym: false,
            attribute: None,
        }
    }

    fn inout(mut f: Function, idx: usize) -> Function {
        f.params[idx].mode_pos = Some((1, 1));
        f
    }

    #[test]
    fn owned_elements_check_only_string_positions() {
        let mut prog = crate::parser::parse_source("
            pub enum Kind { Empty, Text(s: String) }
            pub struct Inner { data: [u8], title: String }
            pub struct Row { note: Option<String>, inner: Option<Inner>, names: Vec<String>, kind: Kind }
            pub fn count(rows: Vec<Row>) -> i64 { return len(rows); }
        ").unwrap();
        crate::check::check(&mut prog).unwrap();
        prog.explicit = Some(Explicit {
            fns: vec![FnMark {
                is_pub: true,
                host_entry: true,
                disp: "count".into(),
            }],
            type_pub: vec![true; prog.types.len()],
            ..Explicit::default()
        });
        let bindings = gen_bindings(&prog).unwrap();
        for name in ["Kind", "Inner", "Row"] {
            assert!(bindings.contains(&format!("impl super::pruv_owned::PruvElement for {name}")));
        }
        for field in [
            "pub title: super::pruv_owned::PruvText",
            "pub data: super::pruv_owned::PruvOwned<u8>",
            "pub note: PruvOption<super::pruv_owned::PruvText>",
            "Text(super::pruv_owned::PruvText)",
            "pub names: super::pruv_owned::PruvOwned<super::pruv_owned::PruvText>",
        ] {
            assert!(bindings.contains(field), "{field}");
        }
        assert!(!bindings.contains("::pruv_check_str("));
        assert!(!bindings.contains("(&self.data)"));
        assert!(!bindings.contains("(&self.names)"));
    }

    #[test]
    fn owned_elements_cover_strings_take_descriptor_triples() {
        // Records turn on the `T: PruvElement` bound of `push`; the `take Vec<String>` fallback pushes [i64; 3].
        let mut prog = crate::parser::parse_source(
            "
            pub struct Row { text: String }
            pub fn count(rows: Vec<Row>) -> i64 { return len(rows); }
            pub fn consume(take words: Vec<String>) -> i64 ! alloc { return len(words); }
        ",
        )
        .unwrap();
        crate::check::check(&mut prog).unwrap();
        prog.explicit = Some(Explicit {
            fns: vec![
                FnMark {
                    is_pub: true,
                    host_entry: true,
                    disp: "count".into(),
                },
                FnMark {
                    is_pub: true,
                    host_entry: true,
                    disp: "consume".into(),
                },
            ],
            type_pub: vec![true; prog.types.len()],
            ..Explicit::default()
        });
        let bindings = gen_bindings(&prog).unwrap();
        assert!(bindings.contains("PruvOwned::<[i64; 3]>::with_capacity"));
        assert!(bindings.contains("where T: PruvElement"));
        assert!(bindings.contains("impl PruvElement for [i64; 3] {}"));
    }

    #[test]
    fn c_entry_eligibility() {
        let op = inout(
            inout(
                func(
                    "m4_op",
                    vec![("st", "array"), ("op", "array"), ("out", "array")],
                    "i64",
                ),
                0,
            ),
            2,
        );
        let e = c_entry(&op).unwrap();
        assert!(e.state_mut && !e.rebuild);
        assert_eq!(
            e.params,
            vec![
                ("op".to_string(), CKind::RoI64),
                ("out".to_string(), CKind::MutI64)
            ]
        );
        let grow = inout(
            func("m4_grow", vec![("prev", "array"), ("next", "array")], "i64"),
            1,
        );
        assert!(c_entry(&grow).unwrap().rebuild);
        assert!(c_entry(&func("f", vec![("x", "i64")], "i64")).is_none());
        assert!(c_entry(&func("f", vec![("st", "array")], "option")).is_none());
        assert!(c_entry(&func("f", vec![("st", "array"), ("o", "option")], "i64")).is_none());
    }

    #[test]
    fn c_module_entry_text() {
        let op = inout(
            inout(
                func(
                    "m4_op",
                    vec![("st", "array"), ("op", "array"), ("out", "array")],
                    "i64",
                ),
                0,
            ),
            2,
        );
        let t = c_module(&[c_entry(&op).unwrap()], Some("app"));
        assert!(t.starts_with("// P10: manifest raw_entries = \"c\": pruv_c is the C adapter."));
        assert!(t.ends_with("    }\n}"));
        assert!(t.contains("    /// C entry for `m4_op`: a0 = `op` ([i64] pointer, length), a1 = `out` (inout [i64] pointer, length); the handle's state is its first argument. On PRUV_OK the result is in *ret.\n    /// # Safety\n    /// The pruv_c caller contract (module docs) holds.\n    #[unsafe(no_mangle)]\n    pub unsafe extern \"C\" fn app__pruv_h_m4_op(h: *mut PruvHandle, a0: *const i64, a0_len: i64, a1: *mut i64, a1_len: i64, ret: *mut i64) -> i32 {\n        guard(|| unsafe {\n            let hd = match h.as_mut() {\n                Some(h) => h,\n                None => return PRUV_BAD_ARGS,\n            };\n            if hd.store.is_poisoned() {\n                return PRUV_POISONED;\n            }\n            if ret.is_null()"));
        assert!(t.contains("            let (sp_a0, sp_a1, sp_ret, sp_h) = (span(a0, a0_len), span(a1, a1_len), span(ret, 1), span(h as *const PruvHandle, 1));\n            if !(apart(sp_a0, sp_a1) && apart(sp_a0, sp_ret) && apart(sp_a0, sp_h) && apart(sp_a1, sp_ret) && apart(sp_a1, sp_h) && apart(sp_ret, sp_h)) {\n"));
        assert!(t.contains("            match hd.store.with(|st| super::m4_op(&mut st[..], a0, a1)) {\n                Ok(v) => {\n                    *ret = v;\n                    PRUV_OK\n                }\n                Err(_) => PRUV_POISONED,\n            }\n        })\n    }\n"));
        // the batch entry follows the single entry (state mut, i64 result)
        assert!(
            t.find("fn app__pruv_h_m4_op(").unwrap() < t.find("fn app__pruv_hb_m4_op(").unwrap()
        );
        assert!(!t.contains("fn app__pruv_hr_"));
        assert!(
            !t.contains("op_len")
                && !t.contains("out_len")
                && !t.contains("fn app__pruv_h_m4_op(h: *mut PruvHandle, op")
        );
        // P10H: no placeholder survives and no unprefixed global symbol is left
        assert!(!t.contains("@P@") && !t.contains(" fn pruv_h") && !t.contains(" fn pruv_handle"));
        assert!(
            t.contains("pub extern \"C\" fn app__pruv_handle_new(len: i64) -> *mut PruvHandle {")
        );
        assert!(t.contains("// P10H: every global symbol carries the program prefix <pkg>__ so two Pruv programs link into one C binary.\n"));
    }

    #[test]
    fn c_module_batch_entry_text() {
        // m4_op: mutable state, i64 result -> a batch entry after pruv_h_ (params ro_i64, mt_i64)
        let op = inout(
            func(
                "m4_op",
                vec![("st", "array"), ("op", "array"), ("out", "array")],
                "i64",
            ),
            0,
        );
        let op = inout(op, 2);
        let t = c_module(&[c_entry(&op).unwrap()], Some("m4c"));
        assert!(t.contains("    pub unsafe extern \"C\" fn m4c__pruv_hb_m4_op(h: *mut PruvHandle, n: i64, a0: *const *const i64, a0_len: *const i64, a1: *const *mut i64, a1_len: *const i64, ret: *mut i64, done: *mut i64) -> i32 {\n"));
        assert!(t.contains("let (sp_a0, sp_a1) = (span(a0, a0_len), span(a1, a1_len));"));
        assert!(t.contains("if !(apart(sp_a0, sp_a1) && apart(sp_a0, sp_rett) && apart(sp_a0, sp_done) && apart(sp_a0, sp_h) && apart(sp_a1, sp_rett) && apart(sp_a1, sp_done) && apart(sp_a1, sp_h)) {"));
        // up-front refusal: *done = 0 when done is a valid slot clear of the handle and the ret table; the checks come
        // after the poison check and the tables are tested together with the overlaps
        assert!(t.contains("            let (sp_rett, sp_done, sp_h) = (span(ret, n), span(done, 1), span(h as *const PruvHandle, 1));\n            if !(tab(done as *const i64, 1) && tab(ret as *const i64, n) && tab(a0, n) && tab(a0_len, n) && tab(a1, n) && tab(a1_len, n) && apart(sp_rett, sp_done) && apart(sp_rett, sp_h) && apart(sp_done, sp_h)) {\n"));
        assert!(t.contains("                if tab(done as *const i64, 1) && apart(sp_done, sp_rett) && apart(sp_done, sp_h) {\n                    done.write(0);\n                }\n                return PRUV_BAD_ARGS;\n"));
        assert!(t.find("return PRUV_POISONED;").unwrap() < t.find("done.write(0);").unwrap());
        // order: pruv_h_ before pruv_hb_
        assert!(
            t.find("fn m4c__pruv_h_m4_op(").unwrap() < t.find("fn m4c__pruv_hb_m4_op(").unwrap()
        );
        // no params: no item-read line, no per-item apart block
        let z = inout(func("zero", vec![("st", "array")], "i64"), 0);
        let t = c_module(&[c_entry(&z).unwrap()], Some("m4c"));
        assert!(t.contains("fn m4c__pruv_hb_zero(h: *mut PruvHandle, n: i64, ret: *mut i64, done: *mut i64) -> i32 {"));
        assert!(!t.contains(".add(i).read()"));
        assert!(!t.contains("return (i, PRUV_BAD_ARGS)"));
        assert!(t.contains("let v = super::zero(&mut st[..]);"));
        // read-only state or non-i64 result: no batch entry
        let r = func("ro_op", vec![("st", "array")], "i64");
        let b = inout(func("b_op", vec![("st", "array")], "bool"), 0);
        let t = c_module(&[c_entry(&r).unwrap(), c_entry(&b).unwrap()], Some("m4c"));
        assert!(!t.contains("pruv_hb_ro_op") && !t.contains("pruv_hb_b_op"));
    }

    #[test]
    #[should_panic(
        expected = "internal: c_module: raw_entries \"c\" without a program package name"
    )]
    fn c_module_needs_pkg() {
        let _ = c_module(&[], None);
    }

    #[test]
    fn c_module_bool_unit_and_rebuild() {
        let f = func(
            "put",
            vec![("st", "array"), ("b", "bool"), ("s", "str")],
            "unit",
        );
        let t = c_module(&[c_entry(&f).unwrap()], Some("app"));
        assert!(t.contains("    /// C entry for `put`: a0 = `b` (bool, 0/1 as i64), a1 = `s` (str pointer, length; UTF-8); the handle's state is its first argument.\n"));
        assert!(t.contains(
            "fn app__pruv_h_put(h: *mut PruvHandle, a0: i64, a1: *const u8, a1_len: i64) -> i32 {"
        ));
        assert!(t.contains("            if hd.store.is_poisoned() {\n                return PRUV_POISONED;\n            }\n            if a0 != 0 && a0 != 1 {\n                return PRUV_BAD_ARGS;\n            }\n"));
        assert!(t.contains("            let (sp_a1, sp_h) = (span(a1, a1_len), span(h as *const PruvHandle, 1));\n            if !(apart(sp_a1, sp_h)) {\n"));
        assert!(t.contains("            let a1 = match ro(a1, a1_len).and_then(|b| ::std::str::from_utf8(b).ok()) {"));
        assert!(
            t.contains("super::put(&st[..], a0 != 0, a1)) {\n                Ok(()) => PRUV_OK,\n")
        );
        assert!(!t.contains("apart(sp_a1, sp_a"));
        let g = inout(
            func("m4_grow", vec![("prev", "array"), ("next", "array")], "i64"),
            1,
        );
        let t = c_module(&[c_entry(&g).unwrap()], Some("app"));
        assert!(t.contains(
            "app__pruv_hr_m4_grow(h: *mut PruvHandle, new_len: i64, ret: *mut i64) -> i32 {"
        ));
        assert!(t.contains("let r = super::m4_grow(&st[..], &mut next[..]);"));
        assert!(t.contains("            if hd.store.is_poisoned() {\n                return PRUV_POISONED;\n            }\n            if ret.is_null()"));
        assert!(t.contains("            }\n            if !apart(span(ret, 1), span(h as *const PruvHandle, 1)) {\n                return PRUV_BAD_ARGS;\n            }\n            match hd.store.with(|st| {\n"));
    }

    #[test]
    fn raw_entries_c_order() {
        let mut prog = Program {
            traits: Default::default(),
            functions: vec![func("f", vec![("x", "i64")], "i64")],
            types: vec![],
            refined: false,
            g9: None,
            explicit: None,
            uses_inout: None,
            contract_vec_slice: None,
            raw_entries: Some("c".into()),
            pkg_name: Some("app".into()),
            consts: Vec::new(),
            aliases: Vec::new(),
            methods: Vec::new(),
            impls: Vec::new(),
            closures: Default::default(),
        };
        // not explicit: raw_entries is ignored, so no pruv_c
        assert!(!gen_bindings(&prog).unwrap().contains("pub mod pruv_c"));
        prog.raw_entries = None;
        assert!(!gen_bindings(&prog).unwrap().contains("pub mod pruv_c"));
    }

    #[test]
    fn scalar_vec_std_types_and_check_order() {
        // K14-G2: top-level Vec<scalar> params are std Vec; every length check runs before the first taken block moves
        let mut f = func(
            "f",
            vec![("a", "vec<i64>"), ("b", "vec<bool>"), ("c", "vec<u32>")],
            "i64",
        );
        f.params[0].take = true;
        f.params[1].take = true;
        let prog = Program {
            traits: Default::default(),
            functions: vec![f],
            types: vec![],
            refined: false,
            g9: None,
            explicit: None,
            uses_inout: None,
            contract_vec_slice: None,
            raw_entries: None,
            pkg_name: None,
            consts: Vec::new(),
            aliases: Vec::new(),
            methods: Vec::new(),
            impls: Vec::new(),
            closures: Default::default(),
        };
        let s = gen_bindings(&prog).unwrap();
        assert!(s.contains("pub fn f(a: ::std::vec::Vec<i64>, b: ::std::vec::Vec<bool>, c: &::std::vec::Vec<u32>) -> i64 {"), "{s}");
        let check = |n: &str| {
            s.find(&format!("if ({n}.len() as u64) > (1u64 << 40)"))
                .unwrap()
        };
        let first_move = s.find("::std::mem::ManuallyDrop::new(a)").unwrap();
        assert!(
            check("a") < check("b") && check("b") < check("c") && check("c") < first_move,
            "{s}"
        );
        assert!(s.contains("pruv_runtime_rust_allocator_v2"), "{s}");
    }

    #[test]
    fn raw_c_refuses_nested_state() {
        let mut prog = crate::parser::parse_source(
            "
            pub struct Item { label: Option<String> }
            pub struct State { items: Vec<Item> }
            pub fn update(inout s: State) -> i64 { return len(s.items); }
        ",
        )
        .unwrap();
        crate::check::check(&mut prog).unwrap();
        prog.explicit = Some(Explicit {
            fns: vec![FnMark {
                is_pub: true,
                host_entry: true,
                disp: "update".into(),
            }],
            type_pub: vec![true; prog.types.len()],
            ..Explicit::default()
        });
        assert!(struct_inout_abi_error(&prog, false, None).is_none());
        prog.raw_entries = Some("c".into());
        assert_eq!(
            struct_inout_abi_error(&prog, false, None).unwrap().code,
            "unsupported_type"
        );
    }

    #[test]
    fn raw_c_refuses_optional_views() {
        let mut prog = crate::parser::parse_source(
            "
            pub fn clip(s: str) -> Option<ref str> from(s) { return Some(s); }
        ",
        )
        .unwrap();
        crate::check::check(&mut prog).unwrap();
        prog.explicit = Some(Explicit {
            fns: vec![FnMark {
                is_pub: true,
                host_entry: true,
                disp: "clip".into(),
            }],
            ..Explicit::default()
        });
        prog.raw_entries = Some("c".into());
        assert_eq!(
            struct_inout_abi_error(&prog, false, None).unwrap().code,
            "unsupported_type"
        );
    }

    #[test]
    fn inout_string_checks_first_and_writes_back_after_call() {
        // LG7-9 (R-6g-14a): `out: &mut String`; the 2^40 bound is checked first, nothing writes `*out` before the call
        // (empty = null / 0 / 0, an over-2^40 capacity copied), the updated slot is written back after
        let mut prog = crate::parser::parse_source("
            pub fn w(s: str, inout out: String) -> () ! alloc requires len(out) < 100 { out = string_push_str(move out, s); }
        ").unwrap();
        crate::check::check(&mut prog).unwrap();
        prog.explicit = Some(Explicit {
            fns: vec![FnMark {
                is_pub: true,
                host_entry: true,
                disp: "w".into(),
            }],
            ..Explicit::default()
        });
        let s = gen_bindings(&prog).unwrap();
        assert!(
            s.contains("pub fn w(s: &str, out: &mut ::std::string::String) {"),
            "{s}"
        );
        assert!(
            s.contains(
                "fn pruv_abi_w__typed(p0: *const u8, p1: i64, p2: *mut pruv_owned::PruvOwnedRaw);"
            ),
            "{s}"
        );
        let at = |t: &str| s.find(t).unwrap_or_else(|| panic!("{t} missing: {s}"));
        let check = at("if (out.len() as u64) > (1u64 << 40) { let _ = ::std::io::Write::write_fmt(&mut ::std::io::stderr(), format_args!(\"pruv: invalid representation: {} (str length)\\n\", out.len())); ::std::process::exit(101) }");
        let take = at("let pruv__f_out = out.is_empty() || out.capacity() > 1 << 40;");
        let call = at("pruv_abi_w__typed(s.as_ptr(), s.len() as i64, &mut pruv__w_out);");
        let adopt = at("if pruv__f_out { *out = pruv__adopt_string(pruv__w_out.data, pruv__w_out.len, pruv__w_out.cap); } else { ::std::ptr::write(out, pruv__adopt_string(pruv__w_out.data, pruv__w_out.len, pruv__w_out.cap)); }");
        assert!(
            !s.contains("::std::mem::take(out)") && !s.contains("shrink_to_fit"),
            "{s}"
        );
        assert!(check < take && take < call && call < adopt, "{s}");
        assert!(s.contains("let mut pruv__w_out = if out.is_empty() { pruv_owned::PruvOwnedRaw { data: ::std::ptr::null_mut(), len: 0, cap: 0 } }"), "{s}");
        assert!(
            s.contains("if pruv__f_out && !out.is_empty() { out.as_bytes().to_vec() }"),
            "{s}"
        );
        assert!(s.contains("pruv_runtime_rust_allocator_v2"), "{s}");
    }

    #[test]
    fn direct_views_check_unused_vectors_without_collecting_them() {
        let mut prog = crate::parser::parse_source(
            "
            pub struct Row { name: String }
            pub struct Input { n: i64, rows: Vec<Row> }
            pub fn read(x: Input) -> i64 { return x.n; }
            fn helper(x: Input) -> i64 requires x.n == x.n { return x.n; }
            pub fn optional(x: Option<Input>) -> i64 {
                if let Some(data) = x { return helper(data); }
                return 0;
            }
            pub fn both(x: Input) -> i64 requires len(x.rows) < 50 { return x.n; }
        ",
        )
        .unwrap();
        crate::check::check(&mut prog).unwrap();
        prog.explicit = Some(Explicit {
            fns: prog
                .functions
                .iter()
                .map(|f| FnMark {
                    is_pub: true,
                    host_entry: true,
                    disp: f.name.clone(),
                })
                .collect(),
            type_pub: vec![true; prog.types.len()],
            ..Explicit::default()
        });
        let verified = gen_bindings_with(&prog, None, true).unwrap();
        let unchecked = gen_bindings_with(&prog, None, false).unwrap();
        for name in ["read", "optional"] {
            let head = format!("pub fn {name}(");
            let body = verified
                .split_once(&head)
                .unwrap()
                .1
                .split_once("\n}")
                .unwrap()
                .0;
            assert!(
                body.contains("blank_owned()") && body.contains("pruv_ck((&pruv_elem.name).len())"),
                "{body}"
            );
            assert!(
                !body.contains("collect()") && !body.contains("view_Input("),
                "{body}"
            );
            let full = unchecked
                .split_once(&head)
                .unwrap()
                .1
                .split_once("\n}")
                .unwrap()
                .0;
            assert!(full.contains("view_Input("), "{full}");
        }
        let both = verified
            .split_once("pub fn both(")
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        assert!(!both.contains("blank_owned()"), "{both}");
    }

    #[test]
    fn scalar_only_typed_call_order() {
        // LG-LLVM-DEBT-5: a scalar-only entry also calls `__typed`, arguments in declaration order
        let prog = Program {
            traits: Default::default(),
            functions: vec![func(
                "g",
                vec![("a", "i64"), ("b", "bool"), ("c", "i64")],
                "i64",
            )],
            types: vec![],
            refined: false,
            g9: None,
            explicit: None,
            uses_inout: None,
            contract_vec_slice: None,
            raw_entries: None,
            pkg_name: None,
            consts: Vec::new(),
            aliases: Vec::new(),
            methods: Vec::new(),
            impls: Vec::new(),
            closures: Default::default(),
        };
        let s = gen_bindings(&prog).unwrap();
        assert!(
            s.contains("pub fn g(a: i64, b: bool, c: i64) -> i64 {"),
            "{s}"
        );
        assert!(s.contains("pruv_abi_g__typed(a, b as i64, c)"), "{s}");
        assert!(!s.contains("pruv_abi_g("), "{s}");
    }

    #[test]
    fn tagged_pair_typed_out_pointer() {
        // LG4b: an Option/Result of a scalar comes back through a trailing `*mut i64` (tag, value), no return type
        for (ret, decode) in [
            (
                "option",
                "if pruv__out[0] != 0 { Some(pruv__out[1]) } else { None }",
            ),
            (
                "result",
                "if pruv__out[0] != 0 { Ok(pruv__out[1]) } else { Err(pruv__out[1]) }",
            ),
        ] {
            let prog = Program {
                traits: Default::default(),
                functions: vec![func("f", vec![("a", "i64"), ("b", "i64")], ret)],
                types: vec![],
                refined: false,
                g9: None,
                explicit: None,
                uses_inout: None,
                contract_vec_slice: None,
                raw_entries: None,
                pkg_name: None,
                consts: Vec::new(),
                aliases: Vec::new(),
                methods: Vec::new(),
                impls: Vec::new(),
                closures: Default::default(),
            };
            let s = gen_bindings(&prog).unwrap();
            assert!(
                s.contains("    fn pruv_abi_f__typed(p0: i64, p1: i64, p2: *mut i64);\n"),
                "{s}"
            );
            assert!(s.contains("        let mut pruv__out = [0i64; 2];\n        pruv_abi_f__typed(a, b, pruv__out.as_mut_ptr());\n"), "{s}");
            assert!(s.contains(&format!("        {decode}\n")), "{s}");
            assert!(!s.contains("-> Pruv__Tagged;"), "{s}");
        }
    }

    #[test]
    fn host_helpers_once_per_crate() {
        // LLVMSLOW-C2: every pruv_host_* helper sits in one module, each behind the package's pruv_shared_host cfg
        for (pkg, key) in [(Some("app"), "\"app\""), (None, "\"\"")] {
            let prog = Program {
                traits: Default::default(),
                functions: vec![func("f", vec![("x", "i64")], "i64")],
                types: vec![],
                refined: false,
                g9: None,
                explicit: None,
                uses_inout: None,
                contract_vec_slice: None,
                raw_entries: None,
                pkg_name: pkg.map(Into::into),
                consts: Vec::new(),
                aliases: Vec::new(),
                methods: Vec::new(),
                impls: Vec::new(),
                closures: Default::default(),
            };
            let s = gen_bindings(&prog).unwrap();
            assert!(s.contains("#[allow(dead_code, non_snake_case, unused, unexpected_cfgs)]\nmod pruv_host {\n"), "{s}");
            assert_eq!(s.matches("#[unsafe(no_mangle)]\npub ").count(), 8, "{s}");
            assert_eq!(
                s.matches(&format!(
                    "#[cfg(not(pruv_shared_host = {key}))]\n#[unsafe(no_mangle)]\npub "
                ))
                .count(),
                8,
                "{s}"
            );
        }
    }

    #[test]
    fn simple_function() {
        let prog = Program {
            traits: Default::default(),
            functions: vec![func("f", vec![("x", "i64"), ("a", "array")], "bool")],
            types: vec![],
            refined: false,
            g9: None,
            explicit: None,
            uses_inout: None,
            contract_vec_slice: None,
            raw_entries: None,
            pkg_name: None,
            consts: Vec::new(),
            aliases: Vec::new(),
            methods: Vec::new(),
            impls: Vec::new(),
            closures: Default::default(),
        };
        let s = gen_bindings(&prog).unwrap();
        assert!(s.contains("    fn pruv_abi_f__typed(p0: i64, p1: *const i64, p2: i64) -> bool;"));
        assert!(s.contains("pub fn f(x: i64, a: &[i64]) -> bool {"));
        assert!(s.contains("        pruv_abi_f__typed(x, a.as_ptr(), a.len() as i64)\n"));
        assert!(s.ends_with("    }\n}\n"));
    }

    #[test]
    fn abi_symbols_carry_the_package_prefix() {
        // P10H: with a package name every pruv_abi_* reference is `<pkg>__pruv_abi_*`; without one the names stay
        let prog = Program {
            traits: Default::default(),
            functions: vec![func("f", vec![("x", "i64"), ("a", "array")], "bool")],
            types: vec![],
            refined: false,
            g9: None,
            explicit: None,
            uses_inout: None,
            contract_vec_slice: None,
            raw_entries: None,
            pkg_name: Some("app".into()),
            consts: Vec::new(),
            aliases: Vec::new(),
            methods: Vec::new(),
            impls: Vec::new(),
            closures: Default::default(),
        };
        let s = gen_bindings(&prog).unwrap();
        assert!(
            s.contains("    fn app__pruv_abi_f__typed(p0: i64, p1: *const i64, p2: i64) -> bool;")
        );
        assert!(s.contains("        app__pruv_abi_f__typed(x, a.as_ptr(), a.len() as i64)\n"));
        assert!(!s.contains(" pruv_abi_f__typed(") && !s.contains("\tpruv_abi_f__typed("));
    }

    #[test]
    fn mangling_error() {
        let prog = Program {
            traits: Default::default(),
            functions: vec![func("f\u{e9}", vec![], "unit")],
            types: vec![],
            refined: false,
            g9: None,
            explicit: None,
            uses_inout: None,
            contract_vec_slice: None,
            raw_entries: None,
            pkg_name: None,
            consts: Vec::new(),
            aliases: Vec::new(),
            methods: Vec::new(),
            impls: Vec::new(),
            closures: Default::default(),
        };
        assert_eq!(
            gen_bindings(&prog).unwrap_err(),
            "llvmgen: function name f\u{e9} needs mangling; the bindings use the raw name"
        );
    }

    #[test]
    fn struct_param_ser() {
        let st = TypeDecl::Struct(StructDecl {
            sealed: false,
            line: 1,
            col: 1,
            name: "P".into(),
            fields: vec![
                FieldDecl {
                    borrowed: false,
                    line: 1,
                    col: 1,
                    name: "x".into(),
                    ty: "i64".into(),
                },
                FieldDecl {
                    borrowed: false,
                    line: 1,
                    col: 1,
                    name: "b".into(),
                    ty: "bool".into(),
                },
            ],
            tparams: vec![],
            invariants: vec![],
            invariant_lines: vec![],
            host: None,
        });
        let tt = TypeTable::new(&[st]);
        let mut c = 0;
        assert_eq!(
            rs_ser(&tt, "P", "p", "w", 0, &mut c).unwrap(),
            vec![
                "w[0] = p.x;".to_string(),
                "w[1] = (p.b) as i64;".to_string()
            ]
        );
        assert_eq!(
            rs_de(&tt, "P", "o", 0).unwrap(),
            "P { x: o[0], b: (o[1] != 0) }"
        );
    }
}

/// GAPFIX-14c D: the host value of the error word of a 40-byte `Result<String, E>` result (read on `Err` only): the
/// i64 itself, the unit struct, or the fieldless enum variant at that declaration index.
fn sum_error_value(tt: &TypeTable, e: &str, word: &str) -> String {
    match (crate::llvmgen::sum_error_word(tt, e), tt.decl(e)) {
        (Some(crate::llvmgen::ErrWord::Unit), Some(TypeDecl::Struct(s))) => {
            format!("{} {{}}", s.name)
        }
        (Some(crate::llvmgen::ErrWord::Tag), Some(TypeDecl::Enum(en))) => {
            let arms: Vec<String> = en
                .variants
                .iter()
                .enumerate()
                .map(|(i, v)| format!("{i} => {}::{}", en.name, v.name))
                .collect();
            format!(
                "match {word} {{ {}, _ => ::std::unreachable!() }}",
                arms.join(", ")
            )
        }
        _ => word.to_string(),
    }
}

/// GAPFIX-24 (GAPFIX23-B): an rs/llvm entry's array length bound (SPEC section 7 item 6) stops without unwinding,
/// as the pruv_conv builders do: a host `catch_unwind` must not resume past a length the proofs exclude.
fn len_bound_stop(e: &str) -> String {
    format!("if ({0}.len() as u64) > (1u64 << 40) {{ let _ = ::std::io::Write::write_fmt(&mut ::std::io::stderr(), format_args!(\"pruv: invalid representation: {{}} (array length)\\n\", {0}.len())); ::std::process::exit(101) }}", e)
}

/// GAPFIX-24 (GAPFIX23-P1): the host-view shim's direct element buffers (`view_str((&e.f))` / `view_slice((&e.f))`,
/// GAPFIX-28: also the payload of an option field, `match (&e.f) { ...Some(pruv_v) => pe::PruvOption::Some(view_str(pruv_v)), ...`)
/// become unchecked views; returns the rewritten view and (field name, length expression) of each, whose lengths the
/// shim checks first with one `pruv_ck_or` (nested buffers keep their own checks). Only text before the first `|e|`
/// closure is rewritten: inside it `e` is a nested element, not the shim's.
fn hv_hoist_checks(v: &str) -> (String, Vec<(String, String)>) {
    const SOME: &str = ") { ::std::option::Option::Some(pruv_v) => pe::PruvOption::Some(";
    let cut = v.find("|e|").unwrap_or(v.len());
    let (mut out, mut lens, mut rest) = (String::new(), Vec::new(), &v[..cut]);
    loop {
        let hit = ["view_str((&e.", "view_slice((&e.", "match (&e."]
            .iter()
            .filter_map(|p| rest.find(p).map(|at| (at, *p)))
            .min();
        let Some((at, pat)) = hit else { break };
        let field_at = at + pat.len();
        let n = rest[field_at..]
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '#'))
            .unwrap_or(rest.len() - field_at);
        let field = &rest[field_at..field_at + n];
        if pat == "match (&e." {
            let after = &rest[field_at + n..];
            let name = ["view_str", "view_slice"].into_iter().find(|b| {
                after
                    .strip_prefix(SOME)
                    .is_some_and(|t| t.starts_with(&format!("{b}(pruv_v))")))
            });
            match name {
                Some(name) if n > 0 => {
                    out.push_str(&format!(
                        "{}{pat}{field}{SOME}{name}_u(pruv_v))",
                        &rest[..at]
                    ));
                    lens.push((field.to_string(), format!("match &e.{field} {{ ::std::option::Option::Some(pruv_v) => pruv_v.len(), ::std::option::Option::None => 0 }}")));
                    rest = &after[SOME.len() + name.len() + "(pruv_v))".len()..];
                }
                _ => {
                    out.push_str(&rest[..field_at]);
                    rest = &rest[field_at..];
                }
            }
            continue;
        }
        if n == 0 || !rest[field_at + n..].starts_with("))") {
            out.push_str(&rest[..field_at]);
            rest = &rest[field_at..];
            continue;
        }
        let name = pat.split('(').next().unwrap_or(pat);
        out.push_str(&format!("{}{name}_u((&e.{field}))", &rest[..at]));
        lens.push((field.to_string(), format!("e.{field}.len()")));
        rest = &rest[field_at + n + 2..];
    }
    out.push_str(rest);
    out.push_str(&v[cut..]);
    (out, lens)
}

/// GAPFIX-24: the name of entry `f`'s constant host-view shim table in the Rust binding.
fn hv_table_name(f: &str) -> String {
    format!("pruv__hvt_{f}")
}
