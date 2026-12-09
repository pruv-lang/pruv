use sol::pruv_elements as pe;
use sol::pruv_owned::{PruvOwned, PruvText};

// LLVM host driver: Vec element records in the native layout (`#[repr(C, i64)] Answer`, `Has(Role)` with the
// fieldless `#[repr(i64)] Role` payload); g16_rt_vec_payload_enum.rs is hand Rust.
fn main() {
    let p = |id: &str, a: pe::Answer, h: pe::Hint| pe::Peer { client_id: PruvText::from(id), participant: true, answer: a, hint: h };
    let mut peers = PruvOwned::with_capacity(4);
    peers.push(p("a", pe::Answer::Has(pe::Role::Editor), pe::Hint::Rank(2)));
    peers.push(p("b", pe::Answer::Stale, pe::Hint::Unset));
    peers.push(p("c", pe::Answer::Has(pe::Role::Viewer), pe::Hint::Rank(5)));
    peers.push(p("d", pe::Answer::Gone, pe::Hint::Unset));
    let o = sol::promote(&peers);
    let o = o.as_slice();
    let rank = |h: &pe::Hint| match h { pe::Hint::Rank(r) => *r, pe::Hint::Unset => -1 };
    let ed = |a: &pe::Answer| matches!(a, pe::Answer::Has(pe::Role::Editor));
    println!("{} {} {} {} {} {} {}", sol::editors(&peers), o.len(), o[0].client_id.as_str(), rank(&o[0].hint), o[1].client_id.as_str(), rank(&o[1].hint), ed(&o[1].answer));
    let c = sol::change(peers);
    let c = c.as_slice();
    let viewer = matches!(c[3].answer, pe::Answer::Has(pe::Role::Viewer));
    println!("{} {} {} {}", c.len(), viewer, rank(&c[3].hint), c[3].client_id.as_str());
}
