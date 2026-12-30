pub struct Sum(i64);

pub fn begin() -> Sum {
    Sum(0)
}

pub fn update(state: &mut Sum, chunk: &[u8]) {
    state.0 += chunk.iter().map(|b| i64::from(*b)).sum::<i64>();
}

pub fn finish(state: Sum) -> i64 {
    state.0
}

pub fn sum_is(data: &[u8], total: i64) -> bool {
    data.iter().map(|b| i64::from(*b)).sum::<i64>() == total
}
