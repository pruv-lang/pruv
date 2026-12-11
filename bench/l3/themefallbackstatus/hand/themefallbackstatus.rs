pub fn discard_theme_fallback(status: u64) -> bool {
    status != 200 && status != 206 && status != 416
}
