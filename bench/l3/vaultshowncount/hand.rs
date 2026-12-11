pub fn displayed(shown: usize, matched: usize) -> usize {
    if shown < matched {
        shown
    } else {
        matched
    }
}
