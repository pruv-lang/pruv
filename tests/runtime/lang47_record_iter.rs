struct Turn { name: String }

fn main() {
    for empty in [true, false] {
        let rows = if empty { vec![] } else { vec![Turn { name: String::from("turn") }] };
        let mut expected = false;
        for row in &rows {
            if row.name.len() == 4 { expected = true; }
        }
        assert_eq!(sol::probe(empty), expected);
        println!("{expected}");
    }
}
