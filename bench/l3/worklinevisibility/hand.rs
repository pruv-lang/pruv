#[inline]
pub fn progress_hidden(progress: &str, status: &str) -> bool {
    progress.is_empty() || progress == status
}

#[inline]
pub fn progress_clipped(scroll_width: i32, client_width: i32) -> bool {
    scroll_width > client_width
}
