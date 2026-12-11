// Host crate of the LG1-2 runtime tests (R-6d-3 contract depth, R-6d-4 host records).
pub fn blen(s: &str) -> i64 { s.len() as i64 }

/// R-6d-4: the host record a `trusted rust struct` names: public fields with the declared names and Rust types,
/// and the traits the generated code needs (Clone, Debug, PartialEq).
#[derive(Clone, Debug, PartialEq)]
pub struct Seed { pub engine: i64, pub model: String, pub turns: Vec<i64>, pub ok: bool }

/// borrowed record: reads the fields, returns a summary
pub fn seed_weight(s: &Seed) -> i64 {
    s.engine + s.model.len() as i64 + s.turns.iter().sum::<i64>() + if s.ok { 1 } else { 0 }
}

/// consumed record (`take`): keeps it, returns the number of turns
pub fn seed_store(s: Seed) -> i64 {
    let n = s.turns.len() as i64;
    std::mem::drop(s);
    n
}

/// R-6d-4: a host record with scalar fields only (still lent as `&T`, never `Copy`)
#[derive(Clone, Debug, PartialEq)]
pub struct Pt { pub x: i64, pub ok: bool }

pub fn pt_sum(p: &Pt) -> i64 { p.x + if p.ok { 1 } else { 0 } }

pub fn maybe_pt(present: bool) -> Option<Pt> {
    present.then_some(Pt { x: -9, ok: false })
}

pub fn points(present: bool) -> Vec<Pt> {
    if present {
        vec![Pt { x: 2, ok: false }, Pt { x: 5, ok: true }]
    } else {
        Vec::new()
    }
}

pub fn measure(n: &mut i64) -> f64 { *n = 7; 1.5 }
