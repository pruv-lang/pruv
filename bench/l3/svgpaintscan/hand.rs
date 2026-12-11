// A borrowed view of the bitmap's four-byte pixels, with no need to decode the color format.
pub fn painted(bitmap: &[u8]) -> bool {
    let len = bitmap.len();
    if len < 8 {
        return false;
    }

    let r = bitmap[0];
    let g = bitmap[1];
    let b = bitmap[2];
    let a = bitmap[3];
    let last_start = len - 4;
    let mut offset = 4;
    while offset <= last_start {
        if bitmap[offset] != r
            || bitmap[offset + 1] != g
            || bitmap[offset + 2] != b
            || bitmap[offset + 3] != a
        {
            return true;
        }
        offset += 4;
    }

    a != 0 && !(r == 255 && g == 255 && b == 255 && a == 255)
}
