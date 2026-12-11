pub fn advance_revision(prior: i64, sample: i64) -> i64 {
    (prior + 1).max(sample)
}
