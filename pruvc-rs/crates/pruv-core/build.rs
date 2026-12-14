// Materialize Unicode data once when building the compiler. The generated
// program and bindings need only std, even with a different host toolchain.
use std::{env, fmt::Write, fs, path::Path};
use unicode_normalization::{char::canonical_combining_class, UnicodeNormalization};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    assert_eq!(unicode_normalization::UNICODE_VERSION, (17, 0, 0));
    let mut classes = String::new();
    let mut decompositions = String::new();
    let mut pairs = Vec::new();
    let mut nfd = String::new();
    for c in char::MIN..=char::MAX {
        // Hangul syllables are handled algorithmically.
        if ('가'..='힣').contains(&c) {
            continue;
        }
        let class = canonical_combining_class(c);
        if class != 0 {
            writeln!(classes, "({}, {class}),", c as u32).unwrap();
        }
        nfd.clear();
        unicode_normalization::char::decompose_canonical(c, |d| nfd.push(d));
        if nfd.len() == c.len_utf8() && nfd.starts_with(c) {
            continue;
        }
        writeln!(
            decompositions,
            "({}, \"{}\"),",
            c as u32,
            nfd.chars()
                .flat_map(char::escape_unicode)
                .collect::<String>()
        )
        .unwrap();
        // In a composable mapping the prefix normalizes to the left
        // operand. Check the pair explicitly to omit composition exclusions.
        let right = nfd.pop().unwrap();
        let mut prefix = nfd.chars().nfc();
        if let (Some(left), None) = (prefix.next(), prefix.next()) {
            if unicode_normalization::char::compose(left, right) == Some(c) {
                pairs.push(((left as u32, right as u32), c as u32));
            }
        }
    }
    pairs.sort_unstable();
    // Unicode 17.0 has 961 non-Hangul canonical composition pairs.
    assert_eq!(pairs.len(), 961);
    let mut compositions = String::new();
    for (pair, result) in pairs {
        writeln!(compositions, "({pair:?}, {result}),").unwrap();
    }
    let tables = format!(
        "static CLASSES: &[(u32, u8)] = &[\n{classes}];\n\
         static DECOMPOSITIONS: &[(u32, &str)] = &[\n{decompositions}];\n\
         static PAIRS: &[((u32, u32), u32)] = &[\n{compositions}];\n"
    );
    fs::write(
        Path::new(&env::var_os("OUT_DIR").unwrap()).join("nfc_tables.rs"),
        tables,
    )
    .unwrap();
}
