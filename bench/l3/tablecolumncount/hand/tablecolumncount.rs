pub struct Column {
    pub left: i64,
    pub right: i64,
}

pub fn visible_columns(columns: &[Column], scroll_left: f64, client_width: i64) -> usize {
    let mut seen = 0;
    for column in columns {
        if (column.right as f64) <= scroll_left + client_width as f64 + 2.0
            && (column.left as f64) >= scroll_left - 2.0
        {
            seen += 1;
        }
    }
    seen
}
