use std::io::{self, BufRead};

#[cfg(not(generated))]
mod implementation {
    include!("hand/tablecolumncount.rs");
}

#[cfg(generated)]
mod implementation {
    include!(env!("PIECE_BINDINGS"));
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace();
        let scroll_left: f64 = fields.next().unwrap().parse().unwrap();
        let client_width: i64 = fields.next().unwrap().parse().unwrap();
        let length: usize = fields.next().unwrap().parse().unwrap();
        let columns: Vec<_> = (0..length)
            .map(|_| implementation::Column {
                left: fields.next().unwrap().parse().unwrap(),
                right: fields.next().unwrap().parse().unwrap(),
            })
            .collect();
        assert!(fields.next().is_none());
        println!("{}", implementation::visible_columns(&columns, scroll_left, client_width));
    }
}
