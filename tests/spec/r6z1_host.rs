use sol::*;
fn main() {
  let t = ExternalTurn { id: 1, tools: 2.5, clipped: false };
  let mut u = t;
  bump(&mut u, 0.5);
  let v = vec![1.0f64, f64::NAN, 2.0];
  println!("{:?} {:?} {} {} {} {} {}", tools_of(t), tools_of(ExternalTurn { id: 2, tools: f64::NAN, clipped: true }), u.tools,
           total(&vec![1.5, 2.5]), r(9.0), stamp(Stamp::Num(-0.0)), total(&v).is_nan());
  let k = keep(v);
  println!("{} {} {}", k.len(), rows(&vec![t]), scale(-0.0, 3.0).is_sign_negative());
}
