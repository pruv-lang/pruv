pub fn rgba_from_bgra(bitmap: &[u8], width: usize, height: usize) -> Vec<u8> {
    let byte_len = width * height * 4;
    let mut rgba = Vec::with_capacity(byte_len);
    for pixel in bitmap[..byte_len].chunks_exact(4) {
        rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
    }
    rgba
}
