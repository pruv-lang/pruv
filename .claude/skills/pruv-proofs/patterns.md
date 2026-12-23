# Recurring proof failures

Every example below was compiled with
the release `pruvc ... --emit rs`: the first version prints the quoted error, the fix prints `{"ok": true}`.
Codes are printed without the stage prefix (`call_requires` is `verify/call_requires` in SPEC §8).

## 1. Growing collection: push precondition or length postcondition fails

Symptom: `call_requires` "cannot prove precondition of vec_push (catalog)" (also `string_push_*`, `set_insert`);
counterexample `out.len` = 1099511627776 (2^40). Cause: the loop says nothing about how big the output is.
Fix: tie the output size to the loop index (`len(out) <= i`) and bound the input; this also removes run-time clamps.
Do not add a `len(out) + n <= 2^40` guard before every push.

```pruv
  while i < len(a)
    invariant 0 <= i && i <= len(a)
    invariant len(out) <= i          // the fix
    decreases len(a) - i
  {
    if a[i] > 0 { out = vec_push::<i64>(move out, a[i]); }
    i = i + 1;
  }
```

## 2. The loop forgets facts about elements it writes (frame)

Symptom: `ensures` (or `assert`) after a loop that writes `v[i]`; counterexample elements outside the declared
range (`"first": [10, 10, 10, 10]` with `0..=9` required). Cause: writing elements havocs the whole array; facts
from `requires` do not carry through the loop unless an invariant says so. Same for an untouched sibling struct
field (examples/g1_counter.pruv). Fix: restate the element fact as an invariant.

```pruv
  while i < 2
    invariant 0 <= i && i <= 2 && len(v) == 4
    invariant forall k in 0..len(v): 0 <= v[k] && v[k] <= 9   // the fix
    decreases 2 - i
  { v[i] = 7; i = i + 1; }
```

## 3. The postcondition's fact is not an invariant

Symptom: `ensures` with a counterexample the code never produces (diagnostics.md example 4). Fix: carry the
postcondition for the processed prefix as an invariant (`last == -1 || a[last] < 0`).

## 4. Solver gives up: pin the fact (verify_resource_limit / verify_unknown)

Symptom: no counterexample; `verify_unknown` "(canceled)", `verify_resource_limit`, often on a back-edge invariant
after lemma calls, or after adding an unrelated declaration ("the catalog entry shifted the z3 search").
Fix: `assert` the fact right after the step that establishes it and again at the back edge (or before `return`),
so the invariant check is a lookup. Asserts are erased; generated code does not change. Keep each invariant one simple
fact; avoid a quantifier left of `==>` inside another quantifier (SPEC §8). Real case
(pkgs/engineimport/lib/parse/parse.pruv):

```pruv
    reveal contained in { crate::json::count_subtree(tape, id, value_start, len(tape) / 6); }
    assert parents_ok(tape, len(old(tape)) / 6, len(tape) / 6);   // pin after the lemma
    children = children + 1;
    ...
    assert parents_ok(tape, len(old(tape)) / 6, len(tape) / 6);   // pin at the back edge
  }
```

Minimal compiling shape of the same pin:

```pruv
    if a[i] >= 100 { return false; }
    assert forall k in 0..i + 1: a[k] < 100;
    i = i + 1;
```

Related: a long builder (a dozen or more `String` pushes and branches in one fn) hits `verify_unknown`; split into
small helpers (`push_field`, `push_optional`). Separate contracts that each prove alone (sort order plus membership)
can give `verify_unknown` together; prove them in separate functions.

## 5. Nonlinear arithmetic: name the product and guard it

Symptom: `verify_unknown` "solver gave up proving no i64 overflow" when `*`, `/`, shifts mix in one expression; may
prove on one machine and not on another. Fix: put the product in its own `let`, guard its range, then use the name
(resource use 1,537,038 -> 84,052 units). The operands still need bounds, or it is a plain `overflow`.

```pruv
  requires 0 <= y && y <= 1_048_576 && 0 <= row && row <= 1_073_741_824
  requires 0 <= x && x <= ARRAY_MAX
{
  let base: i64 = y * row;
  if base < 0 || base > ARRAY_MAX { return None; }
  let p: i64 = base + x / 8;
```

## 6. Unknown is not a verdict

`verify_unknown`/`verify_timeout` say nothing about whether the contract is right; a deliberately false bound can
come back unknown instead of `ensures`. Do not delete a contract because it is unknown, and do not treat it as proved.
A run under heavy machine load can end unknown where an idle run rejects in 1 s: rerun alone on an idle machine;
if it stays, split the proof (pattern 4). Use `pruv-trace-dump` to see which obligation and `reason_unknown`.

## 7. Partial operation inside a contract (contract_domain)

Symptom: `contract_domain` "cannot prove partial operations (index, /, %, some_val/ok_val/err_val, max/min) in
requires ... are defined". Cause: a contract reads `a[0]`, `some_val(o)`, `x / d` without a guard. Fix: guard in
the same or an earlier clause.

```pruv
fn starts_pos(a: [i64]) -> bool
  requires len(a) > 0 && a[0] > 0     // was: requires a[0] > 0
{ return a[0] > 0; }
```

## 8. Index from another collection (index_oob / vec_get call_requires)

Symptom: `index_oob` on `a[idx[k]]` with counterexample `idx.first = [-1]`. Cause: nothing relates the stored
positions to the other table. Fix: state the relation (in `requires`, a struct invariant, or a loop invariant).

```pruv
fn pick(a: [i64], idx: [i64]) -> i64
  requires len(idx) > 0
  requires forall k in 0..len(idx): 0 <= idx[k] && idx[k] < len(a)   // the fix
{ return a[idx[0]]; }
```

## 9. decreases with a -1 sentinel

Symptom: `decreases_decrease` with counterexample `cur: -1`. Cause: the measure grows when the cursor jumps to the
sentinel (`len - cur`). Fix: pick a measure that reaches 0 at the sentinel.

```pruv
  while cur != -1
    invariant -1 <= cur && cur < len(parent)
    invariant 0 <= d && d + cur <= start
    decreases cur + 1                  // was: decreases len(parent) - cur
  { cur = parent[cur]; d = d + 1; }
```

## 10. Narrowing cast (cast_range)

Symptom: `cast_range` "cannot prove value within u8 range 0..=255", counterexample `x: -1`. Widening casts are
free; narrowing needs a proved range (requires, branch or invariant).

```pruv
fn low_byte(x: i64) -> u8
  requires x >= 0                      // the fix: -1 % 256 is -1
{ return u8(x % 256); }
```

## 11. Calls in contracts (type stage)

Symptom: `foreign_contract` "vec_get cannot be called in a contract". Contracts observe collections with `len(x)`,
`x[i]`, `map_lookup`, `map_updated` (the error's own `fix`). Fix: `ensures result == v[0]`, or read the value into a
local before the loop and use the local.

## 12. Quantifier reuses a loop variable's name

Symptom: `shadow` "i is already defined" on `invariant forall i in 0..i: a[i] == 0`. Fix: `forall k in 0..i: a[k] == 0`.

## 13. What contracts do not prove today

Order and tie stability of comparator sorts, uniqueness, completeness of a result set are
not proved by contracts today. Keep the contract to bounds, empty input and scalar decisions (`ensures len(result) <= len(a)`),
check the rest with oracle cases, and write the missing property next to the function in a comment.

## Closed gaps

Before working around a rejection, check SPEC.md: text `match` arms, `Option<ref str>`/`Vec<ref str>` parameters, `s.starts_with(..)` in contracts,
`text.chars().count()`, text `replace`, `requires forall k: len(items[k].value) <= N`, field moves before `return`
and long builders proving linearly were all gaps once and are closed now. Old workarounds for them must not come back.
