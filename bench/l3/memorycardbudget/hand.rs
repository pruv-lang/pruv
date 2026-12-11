pub fn projected_size(used: usize, line_units: usize, prior_lines: usize) -> usize {
    let separator = if prior_lines == 0 { 0 } else { 1 };
    used + line_units + separator
}
