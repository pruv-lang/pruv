pub(crate) const CHROME_TEXT_MAX: usize = 4000;

/// The cursor points at an untransmitted unit of a JavaScript string.
pub fn chunk_end(units: &[u16], from: usize) -> usize {
    let to = units.len().min(from + CHROME_TEXT_MAX);
    let last = units[to - 1];
    if to < units.len() && last >= 0xd800 && last <= 0xdbff {
        return to - 1;
    }
    to
}
