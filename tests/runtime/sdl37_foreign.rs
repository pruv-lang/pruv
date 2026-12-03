// SD-LANG-37 R-6z1-7e: trusted host functions with f64 arguments and Option / Result results
pub fn measure(x: f64) -> Option<i64> { if x.is_nan() { None } else if x.is_sign_negative() { Some(-1) } else { Some(1) } }
pub fn finite(x: f64, strict: bool) -> Option<bool> { if x.is_nan() { None } else { Some(x.is_finite() || !strict) } }
pub fn checked(x: f64) -> Result<i64, i64> { if x.is_nan() { Err(7) } else { Ok(x.to_bits() as i64 & 0xff) } }
pub fn positive(x: f64) -> Result<bool, i64> { if x.is_nan() { Err(7) } else { Ok(x > 0.0) } }
