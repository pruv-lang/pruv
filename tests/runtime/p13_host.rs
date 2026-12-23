// Host crate of the callback tests (R-6y-8): a trusted rust fn that takes a callback.
#[derive(Clone, Debug, PartialEq)]
pub struct St { pub n: i64 }

/// calls the callback once per step with the record and the step index; returns the sum of its results
pub fn visit(s: &mut St, k: i64, f: &mut dyn FnMut(&mut St, i64) -> i64) -> i64 {
    let mut t = 0i64;
    for i in 0..k {
        t += f(s, i);
    }
    t
}
