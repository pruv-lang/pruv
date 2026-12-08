use sol::pruv_elements as pe;
use sol::pruv_owned::{PruvOwned, PruvText};

// LLVM host driver: the --rust-bindings wrapper takes a record entry parameter in its element layout
// (`&pruv_elements::S`, as for a by-value `c: S` entry); the Rust backend driver g14a_2c_entry_ref_record.rs is hand Rust.
fn main() {
    let f = pe::SlotFacts { open: true, kind: pe::Kind::Key, notes: 5 };
    let g = pe::SlotFacts { open: false, kind: pe::Kind::Plain, notes: 7 };
    println!("{} {} {}", sol::plan(&f, 10), sol::plan(&g, 10), f.notes + g.notes);
    let mut tags = PruvOwned::with_capacity(2);
    tags.push(PruvText::from("x"));
    tags.push(PruvText::from("y"));
    let r = pe::Rec { name: PruvText::from("abc"), tags, n: 4 };
    println!("{} {}", sol::score(&r), r.name.as_str());
}
