use board_metrics::{measure_text, MetricsContext};

pub fn wrap_lines(ctx: &MetricsContext, text: &str, width: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for scalar in paragraph.chars() {
            let previous_len = line.len();
            line.push(scalar);
            if previous_len != 0 && measure_text(ctx, &line) > width {
                line.truncate(previous_len);
                lines.push(line);
                line = String::new();
                line.push(scalar);
            }
        }
        lines.push(line);
    }
    lines
}
