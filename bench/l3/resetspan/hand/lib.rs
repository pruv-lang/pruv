pub struct Span {
    pub start: usize,
    pub old_end: usize,
    pub new_end: usize,
}

pub fn reset_span(old: &[u16], new: &[u16]) -> Span {
    let limit = old.len().min(new.len());
    let mut start = 0;
    while start < limit && old[start] == new[start] {
        start += 1;
    }

    let mut suffix = 0;
    while suffix < limit - start
        && old[old.len() - 1 - suffix] == new[new.len() - 1 - suffix]
    {
        suffix += 1;
    }

    Span {
        start,
        old_end: old.len() - suffix,
        new_end: new.len() - suffix,
    }
}
