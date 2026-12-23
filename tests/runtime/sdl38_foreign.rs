pub fn measure(x: f64, present: bool) -> Option<f64> {
    present.then_some(x)
}
pub fn checked(x: f64, valid: bool) -> Result<f64, i64> {
    if valid { Ok(x) } else { Err(-17) }
}
pub fn from_bits(bits: i64, present: bool) -> Option<f64> {
    present.then(|| f64::from_bits(bits as u64))
}
pub fn try_bits(bits: i64, code: i64) -> Result<f64, i64> {
    if code == 0 { Ok(f64::from_bits(bits as u64)) } else { Err(code) }
}
