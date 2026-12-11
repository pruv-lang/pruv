pub fn older(installed: &[f64], minimum: &[f64]) -> bool {
    let mut index = 0;
    while index < minimum.len() {
        let actual = if index < installed.len() {
            installed[index]
        } else {
            0.0
        };
        let required = minimum[index];
        if actual != required {
            return actual < required;
        }
        index += 1;
    }
    false
}
