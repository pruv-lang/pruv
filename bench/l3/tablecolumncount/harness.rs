use std::io::{self, BufRead};

mod hand {
    include!("hand/tablecolumncount.rs");
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        let scroll_left: f64 = fields.next().unwrap().parse().unwrap();
        let client_width: i64 = fields.next().unwrap().parse().unwrap();
        let length: usize = fields.next().unwrap().parse().unwrap();
        let columns: Vec<_> = (0..length)
            .map(|_| hand::Column {
                left: fields.next().unwrap().parse().unwrap(),
                right: fields.next().unwrap().parse().unwrap(),
            })
            .collect();
        assert!(fields.next().is_none());
        println!("{}", hand::visible_columns(&columns, scroll_left, client_width));
    }
}
