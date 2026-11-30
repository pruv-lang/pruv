// Host crate of the P18a-2 G6 test (R-6z1-7): the external turns of hand req.rs `turns_of` (bench/l3/req/hand/req.rs 759),
// with `tools: f64` handed to Pruv and the turn records stored by the host.
use std::cell::RefCell;

#[derive(Clone, Debug, PartialEq)]
pub struct TurnRec { pub id: i64, pub created_at: String, pub tools: f64, pub has_tools: bool, pub clipped: bool }

const TOOLS: [f64; 6] = [2.0, 0.0, f64::NAN, -0.0, 0.5, f64::INFINITY];

thread_local! { static TURNS: RefCell<Vec<TurnRec>> = const { RefCell::new(Vec::new()) }; }

pub fn ext_count() -> i64 { TOOLS.len() as i64 }
pub fn ext_tools(k: i64) -> f64 { TOOLS[k as usize] }
pub fn push_turn(t: TurnRec) { TURNS.with_borrow_mut(|v| v.push(t)) }
pub fn show() { TURNS.with_borrow(|v| for t in v { println!("{} {} {:?} {}", t.id, t.created_at, t.has_tools.then_some(t.tools), t.clipped) }) }
