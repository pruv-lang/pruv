pub fn measure(x: f64, present: bool) -> Option<f64> {
    present.then_some(x)
}
pub fn checked(x: f64, valid: bool) -> Result<f64, i64> {
    if valid { Ok(x) } else { Err(-17) }
}
