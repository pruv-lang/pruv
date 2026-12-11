pub fn luhn(digits: &[u8]) -> bool {
    let mut sum = 0_i64;
    let mut double = false;
    let mut at = digits.len();
    while at > 0 {
        at -= 1;
        let mut value = i64::from(digits[at]) - i64::from(b'0');
        if double {
            value *= 2;
            if value > 9 {
                value -= 9;
            }
        }
        sum += value;
        double = !double;
    }
    sum % 10 == 0
}
