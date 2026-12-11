pub fn order_revisions(revisions: &mut [i64]) {
    revisions.sort_by(|a, b| b.cmp(a));
}
