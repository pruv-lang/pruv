use pruv_core::lexer::{KEYWORDS, RUST_KEYWORDS};
use pruv_core::parse;

/// Every reserved word in every place a user writes a new name is `parse/reserved_name`.
#[test]
fn reserved_words_as_names() {
    let places = [
        "struct S { $: i64 }",
        "struct $ { a: i64 }",
        "fn f() -> i64 { let $: i64 = 1; return 1; }",
        "fn f() -> i64 { let mut $: i64 = 1; return 1; }",
        "fn f($: i64) -> i64 { return 1; }",
        "fn $() -> i64 { return 1; }",
        "enum $ { A }",
        "fn f(take $: [i64]) -> i64 { return 1; }",
        "fn f(inout $: [i64]) -> () { }",
        "fn f() -> () { for $ in 0..1 { } }",
        "fn f() -> i64 ensures sum($ in 0..1: 1) == 1 { return 1; }",
        "fn f() -> i64 ensures forall $ in 0..1: true { return 1; }",
        "fn f() -> () { g(|$: i64| { }); }",
        "mod $;",
        "trait $ { }",
        "trait T { fn $(self) -> i64; }",
        "struct S { a: i64 }\nfn f(s: S) -> i64 { return s.$; }",
        "const $: i64 = 1;",
        "fn f<const $: i64>() -> i64 { return 1; }",
    ];
    let mut wrong = Vec::new();
    for word in KEYWORDS.iter().chain(RUST_KEYWORDS) {
        for place in places {
            // `self` / `Self` lex as names inside a trait block, which accepts them as item names
            if matches!(*word, "self" | "Self") && place.starts_with("trait T") {
                continue;
            }
            let src = place.replace('$', word);
            match parse(&src) {
                Err(e) if e.code == "reserved_name" && e.message.contains(word) => {}
                Err(e) => wrong.push(format!("{src}: {} {}", e.code, e.message)),
                Ok(_) => wrong.push(format!("{src}: accepted")),
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
