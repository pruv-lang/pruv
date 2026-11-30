// Host crate of the P18a-3 test (R-6z1-7): hand req.rs `Turn.imported_tools: Option<f64>` (bench/l3/req/hand/req.rs 198)
// as a field of a host record; Pruv decides `if tools > 0.0 { Some(tools) } else { None }` and stores the record.
use std::cell::RefCell;

#[derive(Clone, Debug, PartialEq)]
pub struct TurnRec { pub id: i64, pub tools: f64, pub imported_tools: Option<f64> }

const TOOLS: [f64; 6] = [2.0, 0.0, f64::NAN, -0.0, 0.5, f64::INFINITY];

thread_local! { static TURNS: RefCell<Vec<TurnRec>> = const { RefCell::new(Vec::new()) }; }

pub fn ext_count() -> i64 { TOOLS.len() as i64 }
pub fn ext_tools(k: i64) -> f64 { TOOLS[k as usize] }
pub fn push_turn(t: TurnRec) { TURNS.with_borrow_mut(|v| v.push(t)) }
pub fn show() { TURNS.with_borrow(|v| for t in v { println!("{} {:?}", t.id, t.imported_tools) }) }
