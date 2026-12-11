#[inline]
pub fn retry_exhausted(tries: usize) -> bool {
    tries >= 2
}

#[inline]
pub fn retry_eligible(shown: bool, closed: bool, emulated: bool) -> bool {
    shown && !closed && !emulated
}
