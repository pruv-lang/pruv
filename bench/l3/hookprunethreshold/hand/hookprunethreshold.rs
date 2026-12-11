/// The post-prune survivor count is at most
/// `min(usize::MAX / 2, floor(Number.MAX_SAFE_INTEGER / 2))`.
pub fn next_prune_at(live: usize) -> usize {
    (live * 2).max(64)
}
