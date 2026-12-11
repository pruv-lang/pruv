pub fn extent(current: i64, required: i64) -> i64 {
    if current >= required { current } else { required }
}
