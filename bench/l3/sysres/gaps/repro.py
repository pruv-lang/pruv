"""Standalone Pruv inputs for the sysres shape ledger. Run with PRUVC set."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

DEFAULT = Path(__file__).resolve().parents[4] / 'pruvc-rs/target/release/pruvc'
# Each source is independent. The marker for a successful emission is a Rust
# pattern that must still be present for the discrepancy to be observable.
CASES = {
    'ENTRY': ('emit', r'if pruv_big_0 .*pruv_len_slow', '''
pub fn empty(text: str) -> bool { return len(text) == 0; }
'''),
    'ENTRY-VEC': ('emit', r'for pruv_elem in xs.iter\(\)', '''
pub struct Row { name: String }
pub fn empty(xs: Vec<Row>) -> bool requires len(xs) > 0 { return len(vec_get::<Row>(xs,0).name) == 0; }
'''),
    'SLICE': ('type', 'type_argument', '''
struct Row { name: String, used: Option<f64> }
fn count(xs: [Row]) -> i64 { return len(xs); }
'''),
    'STRINGS': ('type', 'foreign_owned_type', '''
fn count(xs: [String]) -> i64 { return len(xs); }
'''),
    'OPTION': ('type', 'foreign_owned_type', '''
fn count(xs: [Option<String>]) -> i64 { return len(xs); }
'''),
    'INDICES': ('parse', 'small_int_unsupported', '''
fn count(xs: [usize]) -> i64 { return len(xs); }
'''),
    'ORDER': ('type', 'unknown_type', '''
fn compare(a: String, b: String) -> Ordering { return str_cmp(a,b); }
'''),
    'ENUM': ('type', 'for_iterable', '''
struct Row { name: String }
fn scan(xs: Vec<Row>) -> bool {
  for (i, row) in xs.iter().enumerate() { if len(row.name) == i { return true; } }
  return false;
}
'''),
    'MUT': ('type', 'for_iterable', '''
struct Row { name: String, flag: bool }
fn clear(inout xs: Vec<Row>) -> () {
  for row in xs.iter_mut() {}
}
'''),
    'TAKE': ('parse', 'for_iterable', '''
fn scan(xs: Vec<i64>) -> bool {
  for x in xs.iter().take(200) { if x == 0 { return true; } }
  return false;
}
'''),
    'MAP': ('type', 'small_int_unsupported', '''
fn lookup(xs: HashMap<i64,usize>, key: i64) -> Option<usize> {
  return map_get::<i64,usize>(xs,key);
}
'''),
    'AT': ('type', 'type_mismatch', '''
fn set(inout xs: Vec<i64>, i: usize) -> () {
  if let Some(row) = vec_at_mut::<i64>(inout xs,i) { row = 0; }
}
'''),
    'REMOVE': ('type', 'type_mismatch', '''
fn pop(inout xs: Vec<String>, i: usize) -> String ! alloc
  requires i < usize(len(xs))
{ return vec_remove::<String>(inout xs,i); }
'''),
    'PUSH': ('verify', 'call_requires', '''
fn append(inout xs: Vec<i64>, id: i64) -> () ! alloc {
  xs = vec_push::<i64>(move xs,id);
}
'''),
    'INDEX': ('verify', 'call_requires', '''
fn read(xs: Vec<i64>, ids: Vec<usize>) -> i64
  requires len(ids) > 0
{ return vec_get::<i64>(xs,vec_get::<usize>(ids,0)); }
'''),
    'UTF8': ('verify', 'utf8_boundary', '''
fn field(s: str, lo: usize, hi: usize) -> String ! alloc
  requires lo <= hi && hi <= usize(len(s))
{ return string_from(subview(s,lo,hi)); }
'''),
    'TRUNCATE': ('type', 'type_mismatch', '''
fn cut(inout xs: Vec<i64>, n: usize) -> () {
  vec_truncate::<i64>(inout xs,n);
}
'''),
    'SAT': ('type', 'unknown_method', '''
fn sum(a: i64, b: i64) -> i64 { return a.saturating_add(b); }
'''),
    'NTH': ('type', 'unknown_method', '''
fn part(s: str) -> Option<ref str> from(s) { return s.split(' ').nth(19); }
'''),
    'VALUE': ('type', 'foreign_move', '''
struct Stat { start: f64, ticks: f64 }
fn save(pid: i64, stat: Stat) -> HashMap<i64,Stat> ! alloc {
  let m: HashMap<i64,Stat> = map_new::<i64,Stat>();
  return map_insert::<i64,Stat>(move m,pid,stat);
}
'''),
    'CHAR': ('verify', 'call_requires', '''
fn normalize(text: str) -> String ! alloc {
  let mut out: String = string_new();
  for c in text.chars()
    invariant len(out) <= index(c)
  { out = string_push_char(move out,c); }
  return move out;
}
'''),
    'TEXT': ('verify', 'call_requires', '''
fn label(text: str) -> String ! alloc {
  return string_push_str(string_from("AMD GPU "),text);
}
'''),
    'POSITION': ('type', 'type_mismatch', '''
fn end(s: str, start: usize) -> usize
  requires start <= usize(len(s))
{ return find_byte(s,59,start,usize(len(s))); }
'''),
    'EQUAL': ('type', 'eq_type', '''
fn same(a: Vec<String>, b: Vec<String>) -> bool { return a == b; }
'''),
    'DECIMAL': ('emit', r'let mut pruv_b: \[u8; 20\].*?loop \{', '''
pub fn decimal(n: i64) -> String ! alloc {
  let mut out: String = string_from("prefix");
  out = string_push_int(move out,n);
  return move out;
}
'''),
    'CONTAINS': ('type', 'unknown_method', '''
fn member(names: Vec<String>, key: str) -> bool { return names.contains(key); }
'''),
    'PID': ('type', 'unknown_method', '''
fn format_pid(n: usize) -> String ! alloc { return n.to_string(); }
'''),
    'WINDOW': ('parse', 'syntax', '''
fn software(bytes: [u8]) -> bool {
  return bytes.windows(22).any(|s| s.eq_ignore_ascii_case(str_bytes("microsoft basic render")));
}
'''),
}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('case', nargs='*')
    args = parser.parse_args()
    failures = []
    with tempfile.TemporaryDirectory() as folder:
        for name in args.case or CASES:
            stage, marker, source = CASES[name]
            path = Path(folder) / (name.lower().replace('-', '_') + '.pruv')
            path.write_text(source.strip() + '\n')
            out = path.with_suffix('.rs')
            result = subprocess.run([os.environ.get('PRUVC', DEFAULT), path, '--emit', 'rs', '-o', out],
                                    capture_output=True, text=True)
            if result.returncode:
                err = json.loads((result.stdout or result.stderr).splitlines()[0])
                ok = (err['stage'], err['code']) == (stage, marker)
                print(name, err['stage']+'/'+err['code'], err['message'])
            else:
                match = re.search(marker, out.read_text()) if stage == 'emit' else None
                ok = bool(match)
                print(name, 'emit', match.group() if match else 'no matching discrepancy')
            if not ok:
                failures.append(name)
    if failures:
        raise SystemExit('Recheck: ' + ', '.join(failures))


if __name__ == '__main__':
    main()
