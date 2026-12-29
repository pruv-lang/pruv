//! Ghost fields of trusted handles (R-6d-15): a program without them keeps its queries, and they add
//! nothing to the default generated Rust.

use pruv_proof::model::reset_model_seq;
use pruv_proof::obligation::Trace;
use pruv_proof::verify_program;

const SEEN: &str =
    "trusted deterministic rust fn seen(a: [u8]) -> bool ensures true = \"::std::ext::seen\";

fn f(a: [u8], b: [u8]) -> i64
  ensures result == 0 && (seen(a) || !seen(a)) && (seen(b) || !seen(b))
{
  return 0;
}
";

const HANDLE: &str = "trusted rust type G = \"::std::ext::G\" ghost { fed: [u8] };\n";

fn queries(src: &str) -> String {
    reset_model_seq();
    let mut prog = pruv_core::parse(src).expect("parse");
    let tt = pruv_core::check::check(&mut prog).expect("check");
    let mut trace = Trace::adapter();
    let errs = verify_program(&prog, &tt, Some(&mut trace)).expect("verify");
    assert!(errs.is_empty(), "{errs:?}");
    trace
        .obligations
        .iter()
        .flat_map(|o| o.attempts.iter().map(|a| a.smt2.clone()))
        .collect()
}

#[test]
fn content_lemma_only_in_programs_with_ghost_handles() {
    assert!(!queries(SEEN).contains("ghost!k"));
    assert!(queries(&format!("{HANDLE}{SEEN}")).contains("ghost!k"));
}

fn rust(src: &str) -> String {
    let mut prog = pruv_core::parse(src).expect("parse");
    pruv_core::check::check(&mut prog).expect("check");
    pruv_core::codegen::gen_rust(&prog, true, false, 1000).expect("codegen")
}

#[test]
fn ghost_fields_leave_default_rust_unchanged() {
    let plain = "trusted rust type H = \"::std::ext::H\";
trusted rust fn begin() -> H ensures true = \"::std::ext::begin\";
trusted rust fn update(inout h: H, c: [u8]) -> () ensures true = \"::std::ext::update\";
trusted rust fn finish(take h: H) -> bool ensures true = \"::std::ext::finish\";

pub fn f(a: [u8]) -> bool {
  let mut h: H = begin();
  update(inout h, a);
  return finish(move h);
}
";
    let ghost = plain
        .replace("::std::ext::H\";", "::std::ext::H\" ghost { fed: [u8] };")
        .replace(
            "begin() -> H ensures true",
            "begin() -> H ensures len(result.fed) == 0",
        )
        .replace(
            "c: [u8]) -> () ensures true",
            "c: [u8]) -> () ensures len(h.fed) == old(len(h.fed)) + len(c)",
        )
        .replace(
            "finish(take h: H) -> bool ensures true",
            "finish(take h: H) -> bool ensures result == (len(h.fed) == 0)",
        );
    assert_eq!(ghost.matches(".fed").count(), 4);
    assert_eq!(rust(&ghost), rust(plain));
}
