//! Leptonica reports dimensions as signed 32-bit out parameters.
use std::ptr::null_mut;

unsafe extern "C" {
    fn pixReadHeaderMem(
        data: *const u8,
        len: usize,
        format: *mut i32,
        w: *mut i32,
        h: *mut i32,
        bits: *mut i32,
        samples: *mut i32,
        map: *mut i32,
    ) -> i32;
}

pub fn dimensions(bytes: &[u8], width: &mut i64, height: &mut i64) -> bool {
    let (mut w, mut h) = (0, 0);
    // SAFETY: only the two requested outputs are non-null. Both are distinct
    // writable integers. The decoder borrows the slice for this call only.
    let status = unsafe {
        pixReadHeaderMem(
            bytes.as_ptr(),
            bytes.len(),
            null_mut(),
            &mut w,
            &mut h,
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    *width = w.into();
    *height = h.into();
    status == 0
}
