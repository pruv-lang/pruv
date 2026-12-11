pub fn reset_minute(now: i64) -> i64 {
    let shifted = now + 7_200_000;
    let minute = shifted / 60_000;
    let rounded = if shifted % 60_000 > 0 {
        minute + 1
    } else {
        minute
    };
    rounded * 60_000
}
