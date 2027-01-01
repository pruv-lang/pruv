# Reading pruvc diagnostics

All outputs below are real runs of the release compiler (`pruvc-rs/target/release/pruvc`) on small programs.
Set `PRUVC=pruvc-rs/target/release/pruvc` (or `target/fast-release/pruvc` while iterating on the compiler).

## Commands

| Command | Use |
|---|---|
| `$PRUVC f.pruv -o f.rs --emit rs` | Verify and emit Rust only (fast: no link). Prints `{"ok": true}` and exits 0 on success. |
| `$PRUVC f.pruv -o f` | Verify and build an executable (default `--emit exe`). |
| `$PRUVC f.pruv -o f.rs --emit rs --no-verify` | Skip proofs (codegen check only; never use to "pass" a failing proof). |
| `$PRUVC f.pruv -o f.rs --emit rs --infer --show-inferred` | Let the compiler propose loop invariants; prints one JSON record per loop to stderr: `invariants` kept, `dropped` candidates with the obligation that killed them. Copy the kept ones you need into the source. |
| `$PRUVC f.pruv -o f.rs --emit rs --proof-cache DIR` | Reuse proved queries between runs (only proofs are stored, never failures). |
| `$PRUVC f.pruv -o f.rs --emit rs --jobs N` | Prove up to N functions in parallel (`PRUV_JOBS` env is the same; the flag wins). |
| `PRUV_PROGRESS_SECONDS=10 $PRUVC f.pruv -o f.rs --emit rs` | Slow proof: stderr names the function, line and `code` of the condition in progress (default every 60 s, 0 = off). |
| `pruvc-rs/target/release/pruv-trace-dump f.pruv > trace.json` | One JSON line with every obligation: `fn`, `line`, `code`, and `attempts[]` with `status` (`proved`/`not_proved`/...), `result` (`unsat`/`sat`/`unknown`), `reason_unknown`, `rlimit`, `seed`, `smt2` (the query text). Use it to find which obligation is slow or unknown and to read the exact SMT query. |

Packages and modules take `--lib DIR` (repeatable); see SPEC §6f and the package's own README for its build line.

## Error line format (SPEC §8)

One JSON object per line on stdout, exit code 1 if any error:

```json
{"stage": "verify", "line": 11, "col": 11, "code": "overflow",
 "message": "cannot prove no i64 overflow in `+` in sum",
 "fix": "bound the operands with requires (element ranges, len(a) <= N) and loop invariants on accumulators",
 "counterexample": {"a": {"len": 1, "first": [1]}, "s": 9223372036854775807, "i": 0}}
```

- `code` is printed without the stage prefix; the SPEC §8 table lists it as `verify/overflow`.
- `line`/`col` point at the failing expression; for `ensures`/`call_requires` the message names the contract line.
- `counterexample` gives values of parameters and loop variables at the failing point. Arrays show `len` and the
  first elements. Inside a loop body the values are those of an arbitrary iteration that satisfies only your invariants:
  a value no real run can reach (like `s = i64::MAX` above) means an invariant is missing, not that the code is wrong.
- `verify_resource_limit`, `verify_timeout`, `verify_unknown` mean the solver gave up without a counterexample. The program
  may be correct; make the proof easier (SPEC §8 after the code table, and patterns.md).

## Worked examples

### 1. Missing accumulator invariant (overflow + ensures)

```pruv
fn sum(a: [i64]) -> i64
  requires forall k in 0..len(a): 0 <= a[k] && a[k] <= 100
  ensures result >= 0
{
  let mut s: i64 = 0;
  let mut i: i64 = 0;
  while i < len(a)
    invariant 0 <= i && i <= len(a)
    decreases len(a) - i
  {
    s = s + a[i];
    i = i + 1;
  }
  return s;
}
```

```text
{"stage": "verify", "line": 11, "col": 11, "code": "overflow", "message": "cannot prove no i64 overflow in `+` in sum", "fix": "bound the operands with requires (element ranges, len(a) <= N) and loop invariants on accumulators", "counterexample": {"a": {"len": 1, "first": [1]}, "s": 9223372036854775807, "i": 0}}
{"stage": "verify", "line": 14, "col": 3, "code": "ensures", "message": "cannot prove postcondition (line 3) in sum", "fix": "fix the code, or strengthen loop invariants so the postcondition follows", "counterexample": {"a": {"len": 0, "first": []}, "s": -1, "i": 0}}
```

Reading: `s` is `i64::MAX` at `i == 0` and `-1` after zero iterations. Neither is reachable, so the loop forgot what `s`
is. Fix (verified `{"ok": true}`): bound the input and carry the accumulator.

```pruv
  requires len(a) <= 1_000_000
  ...
    invariant 0 <= s && s <= 100 * i
```

### 2. Invariant that is not inductive

```pruv
  while i < n
    invariant 0 <= i && i <= n
    invariant i % 2 == 0
    decreases n - i
  { i = i + 1; }
```

```text
{"stage": "verify", "line": 8, "col": 21, "code": "invariant_preserved", "message": "cannot prove loop invariant preserved in count_up", "fix": "the invariant must hold again after one body iteration; add facts it depends on as more invariants", "counterexample": {"n": 1, "i": 1}}
```

Reading: the invariant is simply false after one step (`i == 1`). The invariant is wrong; delete or correct it.
`invariant_entry` is the same check before the first iteration.

### 3. Caller does not establish the callee's contract

```pruv
fn half(x: i64) -> i64 requires x >= 0 ensures result * 2 <= x { return x / 2; }
fn caller(y: i64) -> i64 { return half(y); }
```

```text
{"stage": "verify", "line": 22, "col": 10, "code": "call_requires", "message": "cannot prove precondition of half (line 16) in caller", "fix": "make the callee's requires hold before the call", "counterexample": {"y": -9223372036854775808}}
```

Reading: decide which side is wrong. If `caller` can really get a negative `y`, guard the call (`if`) or give `caller` a
`requires`. If `half` works for every `y`, the callee's `requires` is too strong; weaken it.

### 4. Postcondition needs a fact the loop dropped

```pruv
fn last_neg(a: [i64]) -> i64
  requires len(a) <= 1_000_000
  ensures -1 <= result && result < len(a)
  ensures result == -1 || a[result] < 0
{
  let mut last: i64 = -1;
  let mut i: i64 = 0;
  while i < len(a)
    invariant 0 <= i && i <= len(a)
    invariant -1 <= last && last < i
    decreases len(a) - i
  {
    if a[i] < 0 { last = i; }
    i = i + 1;
  }
  return last;
}
```

```text
{"stage": "verify", "line": 16, "col": 3, "code": "ensures", "message": "cannot prove postcondition (line 4) in last_neg", "fix": "fix the code, or strengthen loop invariants so the postcondition follows", "counterexample": {"a": {"len": 1, "first": [0]}, "last": 0, "i": 1}}
```

Reading: `last == 0` but `a[0] == 0`: the code never does this, the invariants just do not say why. Add the
postcondition's own fact as an invariant: `invariant last == -1 || a[last] < 0` (verified `{"ok": true}`).

### 5. Index out of bounds (examples/bad_index.pruv)

```text
{"stage": "verify", "line": 2, "col": 11, "code": "index_oob", "message": "cannot prove index in bounds for a[...] in last", "fix": "add a requires/invariant/if that bounds the index, e.g. `invariant 0 <= i && i <= len(a)`", "counterexample": {"a": {"len": 1099511627776, "first": [0, 0, 0, 0, 0, 0, 0, 0]}}}
```

Here the code is wrong (`a[len(a)]`), so fix the code.

### 6. Finding the slow or unknown obligation

```text
$ pruvc-rs/target/release/pruv-trace-dump pres.pruv | python3 -c 'import json,sys; d=json.load(sys.stdin); [print(o["fn"],o["line"],o["code"],[(a["status"],a["result"],a["rlimit"]) for a in o["attempts"]]) for o in d["obligations"]]'
count_up 8 invariant_preserved [('not_proved', 'sat', 20000000)]
caller 22 call_requires [('not_proved', 'sat', 20000000)]
...
```

An obligation whose last attempt has `result` `unknown` (with `reason_unknown`) is the one to simplify; `smt2` holds its query.
