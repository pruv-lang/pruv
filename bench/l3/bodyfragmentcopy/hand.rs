pub fn copy_body_fragment(body: &mut [u8], fill: usize, chunk: &[u8], read: usize) -> usize {
    let body_left = body.len() - fill;
    let chunk_left = chunk.len() - read;
    let count = if body_left < chunk_left { body_left } else { chunk_left };
    body[fill..fill + count].copy_from_slice(&chunk[read..read + count]);
    count
}
