/// Report the number of 1,024-byte units covering the accepted JPEG.
pub fn shot_kib(bytes: usize) -> usize {
    bytes.div_ceil(1024)
}
