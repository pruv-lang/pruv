// The host validates offset and lines before requesting a history page.
pub fn history_window(offset: usize, lines: usize) -> usize {
    offset + lines + 1
}
