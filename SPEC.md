# Pruv language spec v0.1

Pruv is a tiny language designed to be written by AI. Humans read only the contracts
(`requires` / `ensures`). The compiler proves every function correct against its contracts
with an SMT solver (z3), proves every array access in bounds and every arithmetic
operation free of i64 overflow, then emits Rust with all those runtime checks removed.
If anything cannot be proven, compilation fails with a JSON error containing a counterexample.

Reference implementation: the Rust compiler `pruvc-rs/` is the reference and the product compiler. The Python
compiler `pruvc/` is FROZEN since bundle PF (2026-11-25): it stays in the tree but gets no new features, so newer
language features may be implemented only in `pruvc-rs/`.

Design rules: one way to do each thing; everything a function does is visible in its
signature; no null, no exceptions, no implicit conversions, no globals, no overloading.

## 1. Lexical
- Comments: `// ...` to end of line.
- Identifiers: `[a-zA-Z_][a-zA-Z0-9_]*`.
- R-1-2 Integer literals: a decimal digit followed by digits and `_` separators (`1_000_000`; repeated separators such as `1__0` are accepted and mean `10`). A literal ending in `_` is rejected (`parse/bad_int`). Tests: [accept](tests/spec/r1_2_underscore.pruv), [reject](tests/spec/r1_2_trailing_underscore.pruv).
- Keywords: `fn let mut if else while return match true false cost spent invariant decreases requires ensures assert forall exists in Some None Ok Err struct enum is_variant variant_field async`, and `const` at the start of a
  top-level item (section 6t); `Ok`, `Err`, `Some` and `None` may also name a user enum variant (R-6a-1).
- Character and byte literals: `'a'`, `'\n'`, `'\u{1F600}'` and `b'a'` (section 6t).
- R-1-1 `result` is not a keyword: it is an ordinary name (a local may be called `result`), and inside `ensures` it names the return value. Used as the return value where there is none yet (for example in `requires`), it is rejected (`type/result_scope`). Tests: [accept](tests/spec/r1_1_result_name.pruv), [reject](tests/spec/r1_1_result_scope.pruv).
- Names starting with `pruv_` or containing `__`, the name `_`, and Rust keywords (`type`, `loop`, `self`, `for`, ...) are reserved; the parser rejects them (`reserved_name`).

## 2. Types
| Pruv | meaning | Rust |
|---|---|---|
| `i64` | 64-bit signed int | `i64` |
| `u8`, `u16` | unsigned 8/16-bit int, scalar values only (section 6p) | `u8`, `u16` |
| `bool` | boolean | `bool` |
| `char` | Unicode scalar value (section 6t) | `char` |
| `()` | unit | `()` |
| `[String]`, `[R]`, `[E]`, `[usize]` | read-only borrowed slices (R-6p-21, LANG-49) | `&[String]`, `&[R]`, `&[E]`, `&[usize]` |
| `inout [R]` | internal mutable slice of records with i64 fields (R-6p-21) | `&mut [R]` |
| `[i64]` | array of i64 | param: `&[i64]`, local/return: `Vec<i64>` |
| `[u8]`, `[bool]` | array of bytes 0..=255 / of bools (section 6b) | `&[u8]`/`Vec<u8>`, `&[bool]`/`Vec<bool>` |
| `inout a: [i64]` (also `[u8]`, `[bool]`, `[T]`) | parameter mode, not a type (section 6g) | `&mut [i64]` (`&mut [u8]`, `&mut [bool]`) |
| `str` | read-only UTF-8 text, indexed by byte (section 6b) | param: `&str`, local/return: `String` |
| `Option<i64>` | `Some(v)` or `None` | `Option<i64>` |
| `Result<i64>` | `Ok(v)` or `Err(code)`, code is i64 | `Result<i64, i64>` |
| `Result<T, E>` | `Ok(v)` or `Err(e)`, e is an `E` (section 6c, LG10 E1) | `Result<T, E>` |
| `Point`, `Event` | user struct / enum (section 6a) | `pub struct` / `pub enum` (Copy) |

Parameters cannot be reassigned. Array parameters are read-only views, except an `inout` array parameter (section 6g),
which is an exclusive mutable view: its elements can be assigned, but the parameter itself never can. Otherwise only
`let mut` locals can be reassigned or have elements assigned.

## 3. Functions
```
fn name(p1: T1, p2: T2) -> R ! effect1, effect2
  requires <bool expr>
  ensures <bool expr>      // may use `result`
{
  ...
}
```
- Effects: `io` (may call `print`), `alloc` (may call `alloc`/`copy` or a function with `alloc`).
  A function must list every effect it uses, directly or through calls. No `!` part means pure.
- Any number of `requires` and `ensures` lines, combined with `&&`.
- Every path must end with `return e;` (for `()` functions `return;` may be omitted at the end).
- Program entry, if present, is `fn main() -> () ! io ...`.
- A parameter may be written `inout name: [T]` for an array the function updates in place; the call must repeat
  the mark (`f(inout a)`). See section 6g.
- Calls are checked modularly: the caller must prove the callee's `requires`, and then may assume its `ensures`.
- Recursion (direct or mutual) is allowed when every function in the cycle has a `decreases` clause (section 6e).

## 4. Statements
```
let x: T = e;            // type annotation required
let mut x: T = e;
x = e;                   // only mut locals
a[i] = e;                // only mut local arrays and inout array parameters
if c { ... } else { ... }        // else optional; `else if` allowed
while c
  invariant <bool expr>          // zero or more
  decreases <i64 expr>           // exactly one, required
{ ... }
return e;  /  return;
assert <bool expr>;              // proven at compile time, erased
print(e);                        // e: i64 or bool; needs `io`
match e {                        // e: Option<i64>, Result<i64> or a user enum (6a); all arms required
  Some(v) => { ... }
  None => { ... }
}
match r { Ok(v) => { ... } Err(c) => { ... } }
if let Some(v) = e { ... } else { ... }   // else optional (R-6u-2)
let v: i64 = if c { a } else { b };    // value if: else required, one expression per arm (R-6w-1)
let v: i64 = match o { Some(x) => { x }, None => 0 };   // value match: all arms, one expression per arm (R-6w-5)
let Some(v) = e else { return ..; };     // else block must not reach its end (R-6u-3)
while let Some(v) = e invariant .. decreases .. { ... }   // e re-evaluated per iteration (R-6u-5)
match a { [] => { .. } [x, rest @ ..] => { .. } }       // slice patterns on arrays and views (R-6u-4)
if let Some(0) | None = o { .. }          // match patterns and `|` in if let / let else / while let (R-6u-9, R-6u-10)
match o { Some(x) if x > 0 => { .. } Some(i @ Some(_)) => { .. } _ => { .. } }   // guards (R-6u-11), `@` (R-6u-12)
f(args);                 // call as statement only if f returns ()
f(inout a, args);        // mutating call: subject to the expression rules of section 6g
```
Read-only map iteration is specified by R-6e-13. A value of type `Result<i64>` or `Option<i64>` must be used (let-bound, returned, matched);
it can never be silently dropped.

## 5. Expressions
- Literals `123`, `true`, `false`; variables; `f(a, b)`; `a[i]`; `len(a)` (i64).
- Arithmetic `+ - * / %` on i64. `/` and `%` require a nonzero divisor and exclude the overflow pair (minimum, -1).
- Bitwise `& | ^ << >>` and unary `~` on i64.
- Comparison `== != < <= > >=` (i64, and `== !=` on bool). In contracts `== !=` also work on Option/Result.
  Arrays can never be compared with `==`; compare `len` and elements with `forall`.
- Logic `&& || !` (short-circuit). Unary `-`.
- Constructors `Some(e)`, `None`, `Ok(e)`, `Err(e)`.
- `alloc(n, v)`: new array of length n (0 <= n <= 2^40 must be proven) filled with v. Needs `alloc`.
  To grow an array, bound the input: `requires len(a) <= 1_000_000` before `alloc(len(a) + 1, 0)`.
- `copy(a)`: new array equal to a. Needs `alloc`.
- `truncate(a, m)`: new array holding the first m elements of `a` (`0 <= m <= len(a)` must be proven, `verify`
  error `index_oob`). Needs `alloc`. Arrays only (`str` is a type error). When `a` is a local at its last use the
  generated code (Rust and LLVM) shortens it in place instead of copying; this is not observable.
  Self-assignment also shortens the destination in place under R-6g4-3.
- `resize(a, n, v)`: new array of length n whose first `len(a)` elements are those of `a` and whose remaining
  `n - len(a)` elements are v. `len(a) <= n <= 2^40` must be proven (`verify` error `index_oob`); for `[u8]` also
  `0 <= v <= 255` (`elem_range`, even when `n == len(a)`). The verifier knows `len(result) == n`,
  `result[k] == a[k]` for `k < len(a)` and `result[k] == v` for `len(a) <= k < n`. Needs `alloc`, code only
  (`effect_in_contract` in a contract). `a` is `[i64]`, `[u8]` or `[bool]` and the result has the type of `a`; v has
  its element type. Generic `[T]` and `str` are type errors. Arguments are evaluated a, n, v. The generated code makes
  one allocation of n, copies the prefix once and fills only the tail, so every element is written once. In the Rust
  backend the statement `x = resize(x, n, v)` on a `let mut` local or a resizable `inout` array grows `x` in place
  unless cost accounting is on. The Rust backend reserves exactly before `Vec::resize` (R-6g4-4) and the LLVM
  backend grows the block with one realloc (`pruv_regrow_v2`). Both fill only the tail (D-LG32-2). An element read
  directly off the call (`resize(a, n, v)[k]`, also through `copy`/`truncate`) keeps the array's storage at i64.
- `band(a, b)`, `bor(a, b)`, `bxor(a, b)`: `(i64, i64) -> i64`, bitwise and/or/xor on the 64-bit two's-complement
  representation. Negative operands are allowed (`band(-1, 255) == 255`); the complement of `x` is `bxor(x, -1)`
  (`== -x - 1`). No overflow obligation on the result. Pure, allowed in code and contracts; the names are reserved
  (no user function of that name). Arguments are evaluated left to right, once. Wrong argument types are
  `type_mismatch`, a wrong argument count is `arity`. The verifier knows `y >= 0 ==> 0 <= band(x, y) <= y`, so
  `a[band(x, 255)]` is in bounds when `len(a) >= 256`.
- `wrapping_shl(a, k)`, `ushr(a, k)`: `(i64, i64) -> i64`; `wrapping_shl` is the low 64 bits of `a << k` (two's
  complement), `ushr` is the logical right shift of the 64-bit pattern (zero fill; `ushr(-1, 1) == 9223372036854775807`).
  In code the verifier must prove `0 <= k < 64` (`verify` error `shift_range`). Pure, allowed in code and contracts,
  names reserved. Known facts (code): `ushr(x, 0) == x`, `wrapping_shl(x, 0) == x`; `x >= 0 ==> 0 <= ushr(x, k) <= x`;
  `k > 0 ==> ushr(x, k) >= 0`; for a literal `c` in 1..63, `ushr(x, c) <= 2^(64-c) - 1`, so `t[ushr(x, 60)]` is in
  bounds for `len(t) >= 16`. Concrete constant expressions are decided exactly.
- `a & b`, `a | b`, `a ^ b` have the same signed 64-bit meaning as `band`, `bor`, `bxor`. `~a` is the
  complement, equal to `-a - 1` in mathematical integers. These operators have no overflow obligation.
  In code, a mask literal `m = 2^k - 1` for `1 <= k <= 62` on either side of `&` gives the verifier
  `a >= 0 ==> (a & m) == a % 2^k`. In contracts both arguments of `& | ^` must be inside i64.
- `a << k` is the exact signed product by `2^k`; `a >> k` is the arithmetic right shift (sign fill),
  equal to division by `2^k` rounded down, e.g. `-7 >> 1 == -4`. In code both shifts require
  `0 <= k < 64` (`shift_range`), then `<<` requires its result inside i64 (`overflow`). In contracts
  both shifts require `a` inside i64 and `0 <= k < 64`; `<<` also requires its result inside i64
  (`contract_domain`). Contract `~a` is the total mathematical operation `-a - 1`.
  All these bitwise operators take operands of type i64 (`type_mismatch` otherwise) and evaluate them left to right.
- `wrapping_add(a, b)`, `wrapping_mul(a, b)`: `(i64, i64) -> i64`, the low 64 bits of the exact sum / product as a
  two's-complement i64 (`wrapping_add(9223372036854775807, 1) == -9223372036854775808`). No overflow obligation on the
  result (ordinary `+ - *` inside the arguments keep theirs). Pure, allowed in code and contracts, names reserved. Known
  fact (code): the result is in i64; concrete constant expressions are decided exactly.
- `load_be(a, i, n)`: `a: [u8]`, `i: i64`, `n` an integer literal in 1..=8; an `i64`, the bytes `a[i..i+n]` read
  big-endian. For `n < 8` the value is in `0..2^(8n)`; for `n = 8` the 64 bits are read as two's complement. Allowed in
  code and contracts. A non-literal `n`, or a literal outside 1..=8, is `type_mismatch`. In code the verifier must prove
  `0 <= i && i + n <= len(a)` (`verify` error `index_oob`).
- `store_be(inout a, i, w, n);`: a whole expression statement (`a` a mutable `[u8]`). It
  writes the low `8n` bits of `w: i64` big-endian into `a[i..i+n]` and leaves the other elements unchanged. `n` and the
  obligation are as for `load_be`. Not allowed in contracts. `a` may also be a `[u8]` field path `inout x.f` (`x.f.g`)
  of a mutable local or `inout` struct parameter, with the destination rules of `copy_range` (LG22): only that field
  changes, the other fields of `x` keep their values, and `i` or `w` mentioning an overlapping path of `x` is
  `type/inout_alias`. No struct invariant is checked at the store (invariants are checked at handoffs).
- `load_le(a, i, n)` and `store_le(inout a, i, w, n);` follow the same rules as `load_be` and `store_be`,
  respectively, using little-endian byte order (byte `a[i+k]` has weight `256^k`). A fixed byte-array variable is also a valid little-endian operand.
  `load_le::<U>(a, i, n)` reads an unsigned integer U of the specified width (u8, u16, u32 or u64).
  The byte count must equal its size. The untyped form retains its i64 result. Both names are reserved.
- Bit tests over loaded words (L-gaps 18, 4.4zc-WL). In code, the verifier keeps the 64-bit pattern of each
  `load_be`/`load_le` result as its bytes (the array values at the load; later writes do not change it), and of each
  bit builtin (`band`, `bor`, `bxor`, `wrapping_shl`, `ushr`, `wrapping_add`, `wrapping_mul`) and `&`/`|`/`^`/`<<`/`>>`
  result; a `<<`/`>>` by a literal count `0..63` is the product or quotient by `2^k` and keeps no pattern (use
  `wrapping_shl`/`ushr` on a word). A bit operation on such a value works on that pattern, so a
  mask test over a word decides facts about the bytes: `band(bor(load_le(a, i, 8), load_le(a, i + 8, 8)),
  -9187201950435737472) == 0 ==> forall j in 0..16: a[i + j] < 128` (std's ASCII block test) and
  `bxor(load_le(a, i, 8), load_le(a, j, 8)) == 0 ==> a[i..i+8] == a[j..j+8]` are proved. Contracts are unchanged.
  Tests: `tests/runtime/lgaps18_word_mask.pruv`; must_reject `lgaps18_word_mask_past` (a byte outside the word),
  `lgaps18_word_mask_partial` (a mask without one high bit), `lgaps18_word_mask_stale` (a write after the load).
- `eq_range(a, i, b, j, n)`: `a` and `b` of one type, `[i64]`, `[u8]` or `[u16]` (R-6p-4), or each a byte operand, `[u8]`,
  `str` or a string literal, mixed freely (R-6b-4) (else `type_mismatch`); `i, j, n: i64`; a
  `bool`, true iff `a[i+k] == b[j+k]` for every `k` in `0..n` (true for `n == 0`). In a contract it is
  R-6-2f (until GAPFIX-14b `effect_in_contract`); the name is reserved. The verifier must prove, in this order, `0 <= i`, `0 <= j`, `0 <= n`, `i + n <= len(a)`,
  `j + n <= len(b)` (`verify` error `index_oob`). It then knows the result exactly: `r == forall k in 0..n: a[i+k] ==
  b[j+k]`, over the array values at the call (later writes do not change `r`). Both backends evaluate the five
  arguments once each, in source order. The Rust backend compares the two slices in one call; the LLVM backend
  compares bytes with `memcmp` (a literal `n > 0`, or a dynamic `n >= 4`; `n` times the element size) or an inline
  early-exit loop (a dynamic `n < 4`); a literal `n == 0` is `true` without a compare. An operand layout other than
  `[u8]` bytes, `[u16]` 16-bit elements or 64-bit elements is `codegen` error `unsupported_type` (today a `[u8]`
  operand is stored as bytes, a `[u16]` operand as 16-bit units, and the storage plan keeps an `[i64]` operand,
  refined or not, as 64-bit elements, so it is not reached).
- `copy_range(inout dst, i, src, j, n);` (R-5-1): a whole expression statement (like
  `store_be`; as an expression it is `type/inout_context`). `dst` is a mutable local array or an `inout` array
  parameter (a missing `inout` marker or a non-mutable place is `type/inout_argument`); `dst` and `src` have one type,
  `[i64]`, `[u8]` or `[u16]` (else `type_mismatch`); `i, j, n: i64`. Code only (`effect_in_contract` in a contract), name
  reserved. It copies `src[j..j+n]` into `dst[i..i+n]` and leaves every other element and `len(dst)` unchanged; `n == 0`
  copies nothing. The verifier must prove, in this order, `0 <= i`, `0 <= j`, `0 <= n`, `i + n <= len(dst)`,
  `j + n <= len(src)` (`verify` error `index_oob`; only the first one that fails is reported). It then knows
  `len(dst') == len(dst)`, `forall k in 0..n: dst'[i+k] == src[j+k]` (`src` as it is at the call) and
  `forall p: (p < i || p >= i + n) ==> dst'[p] == dst[p]`. These facts are one array-theory update of `dst`
  (`dst' = fun p. if i <= p < i + n then src[j + p - i] else dst[p]`), not a quantified assumption, so they are exact
  (no vacuous or missing fact) and cost the callers no quantifier instantiation; a `[u8]` result stays in `0..=255`
  and a `[u16]` result in `0..=65535`.
  Aliasing (LG5): `src` may be exactly `dst`, the same variable or an identical field path
  (`copy_range(inout a, 2, a, 0, 4)`). The copy then has memmove semantics: the source range is read before the
  destination range is written, so overlapping ranges copy the old contents (the Rust backend emits `copy_within`,
  the LLVM backend `llvm.memmove`). The five bounds obligations are unchanged, and `src` is still the array as it is
  at the call. The index arguments `i`, `j` and `n` naming `dst` (including `len(dst)`), and any other `src`
  expression mentioning `dst`, stay `type/inout_alias` (`copy_range(inout a, 0, a, len(a) - 2, 2)`); bind
  `let l: i64 = len(a);` first. Both backends evaluate the arguments once each,
  in source order dst, i, src, j, n. For a `src` that is not `dst`, the Rust backend emits one `copy_from_slice` of
  the two slices (unchecked slices when verified, a checked failure `pruv_oob` with `--no-verify`); the LLVM backend
  emits one `llvm.memcpy` of `n` times the element size (`llvm.memmove` when `src` is `dst`), and an operand layout
  other than `[u8]` bytes, `[u16]` 16-bit elements or 64-bit elements is `codegen` error `unsupported_type`, as for
  `eq_range`. Tests:
  `tests/spec/r5_1_copy_range_*.pruv`
  (accept: `_u8`, `_i64`, `_zero`, `_eq`, `_caller`; reject: `_i`, `_j`, `_n`, `_dst_end`, `_src_end`, `_order`,
  `_type`, `_nonarray`, `_noinout`, `_contract`, `_expr`, `_alias`, `_idx_alias`, `_fact_outside`, `_fact_nocopy`),
  `tests/runtime/l3_rt_copy_range*.pruv`, `tests/runtime/lg5_rt_copy_range_overlap.pruv`,
  `tests/must_reject/lg5_copy_range_overlap_oob.pruv`, `tests/must_reject/lg5_copy_range_self_idx_alias.pruv`.
- `copy_within(inout a, dst, src, n);` (R-5-2): an overlap-safe move inside one array (memmove). Same statement,
  place, type, contract and name rules as `copy_range` (`a` is `[i64]`, `[u8]` or `[u16]`, `dst, src, n: i64`). It sets
  `a[dst..dst+n]` to the old `a[src..src+n]`, even when the two ranges overlap, and leaves every other element and
  `len(a)` unchanged. The verifier must prove, in this order, `0 <= dst`, `0 <= src`, `0 <= n`, `dst + n <= len(a)`,
  `src + n <= len(a)` (`verify` error `index_oob`, first failure only), and then knows the array-theory update
  `a' = fun p. if dst <= p < dst + n then a[src + p - dst] else a[p]` over the array as it is at the call. An index
  argument naming `a` (also `len(a)`) is `type/inout_alias`; bind `let l: i64 = len(a);` first. The Rust backend
  emits one `::core::ptr::copy` on the array's pointer when verified and `slice::copy_within` after the
  destination-then-source range checks (`pruv_oob`) with `--no-verify`; the LLVM backend emits one
  `llvm.memmove` of `n` times the element size (other layouts `codegen/unsupported_type`). Tests:
  [accept](tests/spec/r5_2_copy_within_accept.pruv), [reject end](tests/spec/r5_2_copy_within_src_end.pruv),
  [reject alias](tests/spec/r5_2_copy_within_idx_alias.pruv), `tests/runtime/l3_rt_copy_within*.pruv`.
- Evaluation order: code evaluates left to right in source order, the same in every compile mode; call arguments left to right, and in `a[i] = v` the index is evaluated before the value.
- Precedence (high to low): unary `- ! ~`; `* / %`; `+ -`; `<< >>`; `&`; `^`; `|`; comparisons;
  `&&`; `||`; `==>`. Binary operators group from the left. In expressions `>>` uses two adjacent `>`
  tokens, so whitespace cannot separate them. Nested type arguments can still close with adjacent `>` tokens.

## 6. Contract-only expressions
Allowed only in `requires`, `ensures`, `invariant`, `assert` (and, for `old`, ghost initializers, R-6-5b):
- `result` (in ensures): the return value.
- `old(a)` (in ensures, invariant, assert, ghost initializers): the entry contents of an `inout` parameter `a` (array or struct, also `old(x.f)`, `old(a[i])`, `old(len(a))`) of the enclosing function (section 6g).
- `forall i in lo..hi: e` / `exists i in lo..hi: e` (i ranges over lo <= i < hi).
- `a ==> b` (implication).
- `is_some(o)`, `some_val(o)`, `is_ok(r)`, `ok_val(r)`, `err_val(r)`.
- In contracts arithmetic is mathematical (unbounded); overflow is only checked in code. Contract `/` `%` are
  Euclidean (`-7 / 2 == -4`, `-7 % 2 == 1`, the remainder is never negative) and need only a divisor `!= 0`.
- Contract domain: every partial operation in a contract must be defined where it is evaluated, and the verifier
  proves it (`verify` error `contract_domain`): `a[i]` needs `0 <= i < len(a)`, `x / y` and `x % y` need `y != 0`,
  `some_val(o)` needs `is_some(o)`, `ok_val(r)` needs `is_ok(r)`, `err_val(r)` needs `!is_ok(r)`, `max`/`min` need
  `lo < hi`, and each argument of `band`/`bor`/`bxor` must be inside i64 (contract integers are unbounded and are
  never truncated: `band(9223372036854775807 + 1, 255)` is outside the domain); `wrapping_shl`/`ushr` need both
  arguments inside i64 and `k` in `0..64` (guard with `k >= 0 && k < 64 && ushr(x, k) >= 0`). `wrapping_add`/`wrapping_mul` need both arguments inside i64; `load_be(a, i, n)` and `load_le(a, i, n)` need `0 <= i && i + n <= len(a)`. The builtins have the same 64-bit
  two's-complement meaning in contracts as in code. Evaluation is left to right with short-circuit `&&` `||` `==>`; `forall`/`exists` go up from `lo` and stop
  at the first false/true k, so only the k they reach need a defined body; aggregates need it for every k in range.
  This holds in `requires` (each clause from the earlier ones only: write `requires 0 <= i && i < len(a)` before
  `requires a[i] > 0`), `ensures`, `invariant` (earlier clauses of the same kind may guard later ones), `assert` and
  `decreases`.
- User functions in contracts (L3 P06): a contract (`requires`, `ensures`, `invariant`, `assert`, `decreases`) may
  call a user function whose body is a fixed-size formula, such as an O(1) header check `valid(st)`. The checker
  replaces the call by the function's body, so the contract means exactly what the body computes:
  - The function is not generic, has no `inout` parameter, no `decreases` or `cost`, takes only `i64` (or another
    scalar integer width, R-6p-5f), `bool`, `[i64]`, `[u8]`, `[bool]`, `str` (R-6-2c), a user enum or `Vec<String>`
    (R-6-2g) and returns `bool` or a scalar integer of any width (excluding `char`). For results
    other than `bool` and `i64`, each integer argument must fit its declared width, just as for
    R-6-2h. This applies even if the expansion does not read that argument. A read-only `str`
    parameter accepts a `String` view in a contract, including a field or a guarded payload
    (`some_val`, `variant_field`). The payload and index domain checks still apply.
    A non-opaque boolean predicate may also take `Option<i64>`
    or `Option<E>` for a non-generic fieldless enum. A plain exhaustive `Some(n)` / `None` match on
    an `Option<i64>` parameter with returning arms, or a directly returned value match of this form, expands to a
    choice on `is_some`. Only the present branch reads `some_val`, irrespective of arm order. A predicate
    can compare an enum option with a constant `Some(E::Variant)`. The usual argument and payload
    domain obligations remain in force. See [both forms](tests/runtime/lang50_option.pruv) and
    [out-of-range payload](tests/must_reject/lang50_option.pruv).
    A `requires` is allowed and becomes a domain obligation at each use (R-6-2e).
  - Its body has only immutable `i64`/`bool` lets (no refinement), `if`, a `match` on a user enum (R-6-2g) or option as above and
    `return`; every branch ends in `return`
    (an integer function may branch too, R-6-2b). Expressions are literals, names, operators, `a[i]`, and calls of
    `len`, the bit builtins, `load_be`, `load_le`, `utf8_valid`, `string_eq` and `str_cmp` (R-6-2c), string literals,
    `div_euclid` / `rem_euclid` (R-6-2e), integer casts (R-6p-5f), value `if` (R-6w-10) and other functions that follow
    these rules (no recursion: a cycle is `type/call_in_contract`).
  - Lets are substituted into their uses and early returns become `&&`/`||`, so the result is one contract
    expression placed at the call (its diagnostics point at the call). It is at most 4096 nodes.
  - Contract domain and arithmetic apply to the result as to any contract (the guards of the body's own `if`s guard
    its later reads); the function's code is verified separately with no assumptions, so its contract meaning and
    its run-time value agree. In particular, a text index with a `usize` subscript in the code
    keeps its `u8` width inside masks and shifts when expanded. The same index written directly
    in a contract yields an `i64` byte value. See [shift width](tests/must_reject/g45_shift.pruv).
  - Code calls know the body too (L3 P07): at a call of such a function in code, the verifier assumes
    `result == <expansion of the body at the call's arguments>`, as if the function had that `ensures`. So
    `if in_range(a, i) { a[i] }` needs no `ensures` on `in_range`, and a header predicate `valid(st)` checked in code
    bounds the reads after it. The fact uses the same expansion as contracts. An `i64` function whose body calls a
    bit builtin (`band`, `bor`, `bxor`, `wrapping_shl`, `ushr`, `wrapping_add`, `wrapping_mul`) gets no such fact,
    because it would bring bit-vector terms into every later query of the caller; give it an explicit `ensures`
    instead. `bool` functions get it unless they have a `requires` (R-6-2e). A function that cannot be expanded keeps only its written `ensures`.
  - R-6-1 The body fact crosses modules: a `pub fn` in another module gives the same fact at a
    call in the caller's module (since R-6-2e also when it has a `requires`, which the call proves first). A callee
    that breaks any other rule above gives none, so a fact
    that only the body proves fails at the call (`verify/assert` for an `assert`). An `opaque fn` (section 6o) gives
    none either. Tests: [accept](tests/spec/r6_1_body_facts/root.pruv),
    [reject](tests/spec/r6_1_body_facts_requires/root.pruv).
  - R-6-2 **Named predicates** (`pred fn`, L3 R03L): `pred fn p(x: T, ...) -> bool { return <expr>; }` names one
    contract expression. Its body is exactly one `return` of a `bool` expression checked as a contract, so it may use
    `forall`, `exists`, aggregates and field reads; a parameter may also be a non-generic struct, read through its
    fields. A non-opaque pred can also take a vector of supported scalar, non-generic record or
    enum elements. Thus a predicate can express exact filter membership with `exists` and order
    with `forall` over indices. Its meaning is still the substituted expression. See
    [integer, text and collection contracts](tests/runtime/g45_contracts.pruv) and
    [a dropped item](tests/must_reject/g45_filter.pruv).
    It has no effects, `requires`, `ensures`, `decreases`, `cost` or type parameters, and every rule above
    applies to its body (otherwise `type/pred_signature`). A pred is only a contract: each use in `requires`,
    `ensures`, `invariant`, `assert` or `decreases` is replaced by its body at the arguments, so the verifier proves
    an `ensures p(result)` from the code and checks a `requires p(d)` at every call, exactly as if the body were
    written there; nothing about a pred is assumed. `pub pred fn` exports it, and another module uses it by path
    (`crate::m::p(x)`) like a function. A call in code is `type/pred_in_code`. A pred has no code, so the
    back ends never see it. A function body with a quantifier or a struct parameter that is called in code gives no
    body fact (L3 P07) either. An argument that uses a name the body binds with `forall`/`exists` is
    `type/call_in_contract`. Tests: [accept](tests/spec/r6_2_pred.pruv),
    [unproved requires](tests/spec/r6_2_pred_unproved.pruv),
    [false ensures](tests/spec/r6_2_pred_false_ensures.pruv), [call in code](tests/spec/r6_2_pred_in_code.pruv),
    [effects and statements](tests/spec/r6_2_pred_effect.pruv),
    [effect call](tests/spec/r6_2_pred_effect_call.pruv), [nested binder](tests/spec/r6_2_pred_nested_binder.pruv),
    [pub pred](tests/spec/r6_2_pred_pub.pruv).
  - R-6-2a **Option observers in a pred** (SD-LANG-16, gap 56): a pred body (and any body expanded in a contract) may
    call the contract-only `is_some(o)` and `some_val(o)` (section 6, with the same `is_some` need of `some_val`); the expansion means exactly what the same
    expression written in the contract means, and `is_ok`/`ok_val`/`err_val` stay `type/pred_signature`. Tests:
    [accept](tests/spec/r6_2a_pred_option.pruv), [unproved requires](tests/spec/r6_2a_pred_option_false.pruv).
    `some_val(o)` in a pred body whose `is_some(o)` is not proved where the pred is expanded (by a guard in the body
    or a fact at the use; `--no-verify` skips this proof) is `verify/contract_domain`
    ([reject](tests/spec/r6_2a_pred_some_unguarded.pruv)); a Result observer in a pred is `type/pred_signature`
    ([reject](tests/spec/r6_2a_pred_result.pruv)) (SD-LANG-17).
  - R-6-2b **Branching i64 functions** (LMAPEI-C1): an `i64` function's `if`/`return` body expands like a `bool` one,
    except that the two arms of an `if` join as the contract-only choice `@value_if(c, then, else)` (a z3 `ite`)
    instead of `&&`/`||`; so `max_bytes(engine)` with one `return` per engine is callable in a contract and means
    exactly its table. A recursive function (directly or through another) is `type/call_in_contract`, and a wrong
    `ensures` over the expansion is `verify/ensures` with a counterexample. Tests:
    [accept](tests/spec/r6_2b_branch_i64.pruv), [wrong ensures](tests/spec/r6_2b_branch_i64_wrong.pruv),
    [recursion](tests/spec/r6_2b_branch_i64_rec.pruv).
  - R-6-2c **Text parameters** (LMAPEI-C2, LMAPBZ-C1): a `str` parameter of an expanded function (or a pred) is
    the same sequence of bytes as a `[u8]` one: `len(s)`, `s[i]` (a byte, with the same domain rule) and quantified
    prefix / suffix compares; `string_eq(a, b)` in a contract means `len(a) == len(b) && forall k: a[k] == b[k]` (no
    fresh symbol, so it may sit under a quantifier or a negation). A contract call to `str_cmp(a, b)` is also its
    meaning directly, using the R-6e-11 term under quantifiers and negation. Both back ends evaluate it in runtime
    requires. The solver uses the same length-plus-byte-array model as executable code. Tests:
    [accept](tests/spec/r6_2c_str_pred.pruv), [wrong ensures](tests/spec/r6_2c_str_pred_wrong.pruv),
    [binder capture](tests/spec/r6_2c_str_eq_binder_wrong.pruv), [text ordering](tests/spec/r6e_11_str_cmp.pruv),
    [quantified ordering](tests/spec/r6e_11_str_cmp_forall.pruv),
    [quantified ordering violation](tests/spec/r6e_11_str_cmp_forall_fail.pruv),
    [quantified equality](tests/spec/r6_2c_runtime_string_eq.pruv),
    [quantified equality violation](tests/spec/r6_2c_runtime_string_eq_fail.pruv).
  - R-6-2d **Text element lengths** (LMAPEI-C3, LMAPDK-C1): a contract may read `len(v[i])` of a `Vec<String>`
    element (with `0 <= i < len(v)` proved as for any index), so a bound such as
    `forall q in 0..len(v): len(v[q]) <= N` in a `requires` bounds the code's `len(vec_get::<String>(v, i))`. A
    run-time check (`--no-verify`, host entry) reads the element in place as a `&str` on both back ends,
    including when a quantified `requires` uses it as an argument to `string_eq`. LLVM also evaluates
    `@value_if` in run-time requires (LG-LLVM-DEBT-3). Tests:
    [llvm run-time requires](tests/spec/r6_2bcd_runtime_requires.pruv),
    [quantified string_eq](tests/spec/r6_2c_runtime_string_eq.pruv),
    [accept](tests/spec/r6_2d_vec_text_len.pruv), [wrong ensures](tests/spec/r6_2d_vec_text_len_wrong.pruv).
  - R-6-2e **Literals, callee requires and Euclidean operations in expanded bodies** (GAPFIX-14b S1a/S1c, 2026-12-09;
    LGCF-F3, LMAPIY-G2). A string literal in an expanded body (or a pred) is the same constant byte term a literal
    written in the contract gets, so `pred fn is_a(s: str) -> bool { return string_eq(s, "a"); }` expands. A function
    with `requires R` expands as `if R { body } else { <undefined> }`: at each application `R` at the arguments,
    under the application's guard, is a `verify/contract_domain` obligation (like `is_some` before `some_val`), and it
    stays one even when the body folds to a constant; a run-time check evaluates `R` once (also for a `bool` callee).
    An argument keeps its own contract domain even when the expanded body reads it only in an unselected branch: it is evaluated
    first (an integer or `bool` argument). Field reads from total values and constructors with total operands
    are always defined. A matching `is_variant(place, E::V)` or `is_some(place)` in the application's
    guard establishes the domain of `variant_field(place, E::V, field)` or `some_val(place)` respectively.
    This applies on the right of a short-circuit operator and in the selected branch of a value `if`.
    Other potentially undefined non-scalar arguments without a guaranteed read are
    `type/call_in_contract`. With `--no-verify` a host-entry run-time check that reaches the
    application outside `R` stops with `pruv: requires undefined` (exit 101) on both back ends. A code call proves `R`
    first, so it gets the body fact too (R-6-1), except a `bool` callee whose body calls a bit builtin: it keeps only
    its written `ensures` as before (GAPFIX-14b-FIX: `lex::ascii_block`'s bit-vector fact made `validate_utf8`'s loop
    invariant query time out; [no fact](tests/spec/g14bfix_bit_requires_no_fact.pruv),
    [ensures](tests/spec/g14bfix_bit_requires_ensures.pruv)); when the template gives none (a struct parameter), a read observer
    keeps its earlier exact-read fact. `div_euclid(a, b)` / `rem_euclid(a, b)` in a contract or an expanded body are the
    exact Euclidean operations on contract integers (the z3 integer `div` / `mod`, equal to Rust's for every sign of
    `b`); their one domain fact is `b != 0` (`verify/contract_domain`), and run-time requires evaluate them in i128
    with the same zero-divisor stop (`rem_euclid(a, -1)` is `0` for every `a`; only a quotient outside i128 stops,
    as for `/`). Tests: [string literal](tests/spec/g14b_1a_pred_str_literal.pruv),
    [callee requires](tests/spec/g14b_1c_callee_requires.pruv),
    [callee requires unproved](tests/spec/g14b_1c_callee_requires_unproved.pruv),
    [requires kept](tests/spec/g14b_1c_requires_kept_forall.pruv), [rem_euclid](tests/spec/g14b_1c_rem_euclid.pruv),
    [zero divisor](tests/spec/g14b_1c_euclid_zero_divisor.pruv), [in a contract](tests/spec/r6p_5c_in_contract.pruv),
    [pred body](tests/spec/r6p_5c_pred_body.pruv), [runtime Euclidean](tests/runtime/g14b_rt_euclid_requires.pruv),
    [runtime callee requires](tests/runtime/g14b_rt_callee_requires.pruv),
    [unread argument](tests/must_reject/g14b_a2_unused_arg_domain.pruv), [unread index](tests/must_reject/g14b_a2_unused_index.pruv),
    [requires once](tests/runtime/g14b_rt_guard_budget.pruv), [rem by -1](tests/runtime/g14b_rt_rem_euclid_min.pruv).
    The code-call fact is the body without the `if R` choice (the call proved `R`), so a quantifier in `R` does not
    withhold it (GAPFIX-14b audit A-04; [quantified requires](tests/spec/g14b_a04_quant_requires_fact.pruv),
    [body only](tests/spec/g14b_a04_quant_requires_wrong.pruv), [call proves R](tests/spec/g14b2_a04_quant_requires_call.pruv)).
    Only the callee's own `requires` choice is dropped: an opaque body, or a body without `requires`, keeps the choice
    an inner call's `requires` puts there ([opaque inner guard](tests/spec/g14b2_a04_opaque_inner_guard.pruv)).
  - R-6-2g **Enum and `Vec<String>` parameters in expanded bodies** (GAPFIX-14b S1d/S1e, 2026-12-09; LMAPSN-G1 a,
    LMAPLM-G1, LMAPSD-G2). A function (or pred) expanded in a contract may take a non-generic user enum parameter and
    a `Vec<String>` parameter. Its body may end in a `match` on a user enum (plain variant arms, each naming every
    field with a binder, no `_` binder, guard, nested or literal pattern; every arm ends in `return`); the match folds into
    `if is_variant(e, E::V) { arm } else { .. }` choices in arm order (the last arm is the final else; a `bool`
    function folds into `&&`/`||`), and a binder is `variant_field(e, E::V, f)` read under its own arm's tag. A
    `Vec<String>` parameter reads as in a `requires` (`len(v)`, `v[i]`, `len(v[i])`, `string_eq(v[i], s)`). The code
    fact of R-6-1 follows the same expansion. A constructor argument counts once per copy toward the expansion
    size limit ([size](tests/must_reject/g14b2_1d_enum_ctor_size.pruv)). Run-time requires evaluate the folded tests on both back ends. Tests:
    [enum param](tests/spec/g14b_1d_enum_param.pruv), [payloads](tests/spec/g14b_1d_enum_payload.pruv),
    [wrong field](tests/spec/g14b_1d_enum_wrong.pruv), [Vec<String> pred](tests/spec/g14b_1e_pred_vec_string.pruv),
    [contents](tests/spec/g14b_1e_vec_string_distinct.pruv), [contents wrong](tests/spec/g14b_1e_vec_string_wrong.pruv),
    [runtime](tests/runtime/g14b_rt_enum_helper_requires.pruv).
  - R-6-2f **`eq_range` in contracts** (GAPFIX-14b S3, 2026-12-09; LG-2, LMAPJU-E1, LMAPBX-A1). In a contract and in
    an expanded body `eq_range(a, i, b, j, n)` means `forall k in 0..n: a[i+k] == b[j+k]` with a fresh binder (no
    fresh symbol, so it may sit under a negation or a quantifier without capturing the user's binder). Its domain,
    left to right, is the code obligation list as `verify/contract_domain`: `0 <= i`, `0 <= j`, `0 <= n`,
    `i + n <= len(a)`, `j + n <= len(b)` (a zero length still needs its start inside). Operand rules are those of code
    (R-6b-4). Code calls keep their exact fact, so `ensures result == eq_range(..)` proves by equality. Run-time
    requires compare the two ranges (Rust slice `==`, LLVM `memcmp`, an empty range is equal) and stop with
    `pruv: requires undefined: eq_range outside its operands` under `--no-verify` (the bounds are checked as
    `i <= len(a) - n`, so starts and lengths beyond i128 sums stop too); a string literal operand is its UTF-8
    bytes. Tests:
    [accept](tests/spec/g14b_3_eq_range_contract.pruv), [zero length](tests/spec/g14b_3_eq_range_zero_ok.pruv),
    [unreached](tests/spec/g14b_3_eq_range_guarded_ok.pruv), [start out](tests/spec/g14b_3_eq_range_oob.pruv),
    [binder](tests/spec/g14b_3_eq_range_binder.pruv), [runtime](tests/runtime/g14b_rt_eq_range_requires.pruv),
    [runtime undefined](tests/runtime/g14b_rt_eq_range_undefined.pruv), [huge bounds](tests/runtime/g14b_rt_eq_range_bounds.pruv),
    [literal bytes](tests/runtime/g14b_rt_eq_range_literal.pruv).
  - R-6-2h **Ensures symbols for loop and recursive functions** (GAPFIX-14b S5, 2026-12-09; LGCF-E1, LMAPJQ-E1,
    LMAPSD-G2). A function that cannot be expanded (a loop, a recursive call, a statement outside R-6-2) may still be
    called in a contract when it has no type parameters, no effects, no `cost` clause, no `inout`/`take` parameter,
    takes only integer, `bool`, fieldless non-generic enum, `str`, `[i64]`, `[u8]`, `[u16]`, `[bool]` or `Vec<String>` parameters and returns
    `bool` or an integer of at most 64 bits. The call `F(args)` is then an uninterpreted symbol: the verifier knows only "each integer argument is in
    its type's range and F's `requires` holds, so the symbol is in the result type's range and F's `ensures` holds
    with `result` the symbol" (a fact over a quantifier binder stays under that quantifier). Each application proves
    the argument ranges and F's `requires` as `verify/contract_domain`. A code call of F also equals the symbol, so
    `ensures result == F(x)` proves at a call. F's body is never expanded: a fact the `ensures` does not give fails
    (`verify/ensures`). It is `type/call_in_contract` when F's own proof (its code calls, its contracts' expansions and
    applications) reaches the function whose contract applies F (a cycle, including F applied in its own contract or
    assert) or reaches a trusted function. These paths include closure targets and implicit struct invariant clauses.
    Run-time requires call F's verified body behind the same argument-range and `requires` guard (undefined otherwise) on both back ends. Equal arrays with different contents past their length
    give different applications. Tests: [accept](tests/spec/g14b_5_loop_fn_contract.pruv),
    [unreached](tests/spec/g14b_5_loop_fn_requires_guarded_ok.pruv),
    [requires](tests/spec/g14b_5_loop_fn_requires_unproved.pruv), [ensures only](tests/spec/g14b_5_loop_fn_weak.pruv),
    [argument range](tests/must_reject/g14b_5_loop_fn_arg_range.pruv),
    [assert cycle](tests/must_reject/g14b_5_loop_fn_assert_cycle.pruv),
    [conditional arguments](tests/spec/gf35_total_args.pruv), [predicate owner](tests/spec/gf35_pred_owner.pruv),
    [float slice](tests/must_reject/gf35_float_symbol.pruv), [own contract](tests/must_reject/g14b_5_loop_fn_self.pruv), [effect](tests/must_reject/g14b_5_loop_fn_effect.pruv),
    [inout](tests/must_reject/g14b_5_loop_fn_inout.pruv), [runtime](tests/runtime/g14b_rt_contract_calls.pruv).
  - R-6-3 **Quantifier triggers** (L3 R03D, G3): `forall i in lo..hi trigger t1, ..., tn: e` (and `exists`) names the
    terms that let the verifier use the quantified fact: the verifier instantiates it only for an `i` where all of
    `t1..tn` appear as terms (one multi-pattern). Each `t` is an array read `a[x]` that mentions `i`. Triggers never
    change the meaning of the formula, only which instances the verifier tries, so they cannot make a false contract
    true. Without an explicit trigger, a search `exists k in lo..n+1: xs[k] == e` over an array updated
    at `n` may be split into the search over the old prefix and the case `lo <= n && xs[n] == e[n/k]`.
    Only the left read uses the old prefix. All reads inside `e` still refer to their original arrays.
    A trigger is a term, not a value: it has no domain obligation. A trigger on `count`/`sum`/`max`/`min`, a
    trigger that is not an array read, or one that does not mention `i` (also after calls in it are expanded) is
    `type/bad_trigger`. Tests:
    [accept](tests/spec/r6_3_trigger.pruv), [no binder](tests/spec/r6_3_trigger_no_binder.pruv),
    [not an array read](tests/spec/r6_3_trigger_not_index.pruv), [on count](tests/spec/r6_3_trigger_count.pruv),
    [false ensures still rejected](tests/spec/r6_3_trigger_still_checked.pruv),
    [binder lost after expansion](tests/spec/r6_3_trigger_expanded.pruv),
    [outer binder only in an inner trigger](tests/spec/r6_3_trigger_nested.pruv).
  - R-6-3a **Skip-link reads** (SD-LANG-35). Given a path fact `forall t in lo..hi` with no explicit trigger
    and a conjunct `t < a[k*t+c]`, a code read `a[k*v+c]` with the same literal stride and offset can use
    `v < a[k*v+c]` when `lo <= v && v < hi`. The verifier matches the array value and index before simplifying
    a compound expression such as `v = j+1`. Tests: [accept](tests/spec/r6_3a_skip_link.pruv),
    [different slot](tests/spec/r6_3a_other_slot.pruv).
  - Anything else (outside R-6-2h) is `type` error `call_in_contract` "function F cannot be expanded in a contract: REASON". A call in
    a `cost` clause stays unsupported. A `pub` function's `requires`/`ensures`/`decreases` may expand only `pub`
    functions (`type/public_interface`, section 6f), because the body becomes part of the public contract.
- In code, `min(a, b)` and `max(a, b)` evaluate two integers of the same type once, in source order, and return
  the smaller and larger value respectively in that type. The first nonliteral operand sets the width, or both literals
  default to i64. A declared function named `min` or `max` takes precedence over the corresponding builtin. In contracts the aggregate
  syntax below is unchanged. [Integer minima](tests/spec/lang53.pruv), [wrong type](tests/must_reject/lang53_min.pruv).
- Aggregates (k ranges over lo <= k < hi, like `forall`):
  - `sum(k in lo..hi: e)` — sum of i64 `e`; 0 if the range is empty.
  - `count(k in lo..hi: c)` — number of k where bool `c` holds; 0 if empty.
  - `max(k in lo..hi: e)`, `min(k in lo..hi: e)` — largest / smallest `e`; undefined if empty (`contract_domain`),
    so guard with `len(a) >= 1` or `lo < hi`.
  - There is one form only: write `sum(k in 0..len(a): a[k])`, not `sum(a)`. Ranges are half-open so loop
    invariants can name the part done so far: `invariant s == sum(k in 0..i: a[k])`.
  - The verifier knows one step of each aggregate (e.g. `sum(lo..hi) == sum(lo..hi-1) + e[hi-1]`, and from the
    front `sum(lo..hi) == e[lo] + sum(lo+1..hi)`) at every place the aggregate appears. Loops that grow `i` by one
    and keep `acc == agg(k in 0..i: ...)` therefore verify without extra lemmas. Facts that need induction
    (e.g. `sum` splitting at an arbitrary point, `max` of `e + c`) are not known automatically, except the `count`
    split below.
  - R-6-4 **Count range split** (L3 LG19): the verifier knows `count(k in lo..hi: c) == count(k in lo..m: c) +
    count(k in m..hi: c)` whenever `lo <= m <= hi`, for counts with the same body `c`. It uses the fact for two
    counts that share an end point (`lo..m` and `m..hi`, or `lo..hi` and one of its parts), so a sum of two
    adjacent counts and the remainder of a count after its prefix both verify; it never invents a split point.
    Without `lo <= m <= hi` the fact is not used. Both verifiers try a query first without aggregate lemmas, then
    with them, and add the split only in a third attempt (LG20). In the Rust verifier a query whose goal reads an
    aggregate (other than a definedness goal) runs the lemma attempts first and the attempt without lemmas last
    (L-gaps 23; the invariant search keeps the first order). A goal applying a revealed opaque predicate whose body
    reads an aggregate counts as reading one (L-gaps 24, R-6o-5); each attempt is the same query, so only an attempt's resource limit can tell the orders apart. Tests: [split](tests/spec/r6_4_count_split.pruv),
    [split point not in the range](tests/spec/r6_4_count_split_unbounded.pruv).
  - **Counting String set membership.** Inserting `slots[i].uuid` into a set cannot decrease
    `count(j in lo..hi: set_contains::<String>(seen, slots[j].uuid))`. If the key was absent and
    `lo <= i < hi`, the count increases by at least one. Several slots can contain the same key.
    The verifier checks that substituting the insertion index into the counted key gives the entire inserted key.
  - Example: `ensures result == count(k in 0..len(a): a[k] < x)` with
    `invariant c == count(k in 0..i: a[k] < x)`.
- R-6-5 **Ghost locals** (SD-LANG-26): inside a function, `ghost let name: T = expr;` binds an immutable
  proof-only local with the same SSA value and scope as an ordinary `let`. The verifier checks the initializer
  and subsequent proof expressions. Both backends erase the binding and its initializer, including under
  `--no-verify`. Lemma calls that read an erased ghost argument are erased as well. The identifier `ghost`
  keeps its ordinary meaning except when immediately followed by the keyword `let`. Tests:
  [accept](tests/spec/r6_5_ghost_accept.pruv), [false assertion](tests/spec/r6_5_ghost_false.pruv),
  [runtime erasure](tests/runtime/r6_5_ghost.pruv).
  - R-6-5a **Type**: `T` must be an integer type or `bool`. Other types are `ghost/type`.
    Tests: [accept](tests/spec/r6_5_ghost_type_accept.pruv), [reject](tests/spec/r6_5_ghost_type_reject.pruv).
  - R-6-5b **Effects**: an initializer may use effect-free calls, field reads, indexing, arithmetic,
    `len(..)` and `old(..)`. Indexing still requires the ordinary range proof, and `old(..)` reads the
    function's entry state. A call with effects, allocation, an `inout` or `take` argument (including
    `inout p` as the whole initializer), a `move`, a call of a `trusted rust fn` or of a closure parameter
    (their bodies are not checked, and `--foreign-checks` would test their `ensures` at run time), a
    closure literal that writes a capture, a lemma call or early return with `?` is `ghost/effect`. Calls in an initializer add nothing to a `cost`
    bound and are not `par` branch callees, since they never run. Under `--no-verify` the initializer is
    erased unchecked, so a fault it would have (an index out of range, a division by zero) does not trap.
    Tests:
    [accept](tests/spec/r6_5_ghost_effect_accept.pruv), [reject](tests/spec/r6_5_ghost_effect_reject.pruv),
    [cost](tests/spec/r6_5_ghost_cost_accept.pruv), [par](tests/spec/r6_5_ghost_par_accept.pruv),
    [index proof](tests/spec/r6_5_ghost_index_reject.pruv).
  - R-6-5c **Use**: a ghost local is available in assert conditions, loop invariants and decreases clauses,
    lemma call statement arguments and other ghost initializers. A read in runtime code is `ghost/runtime_use`.
    Tests: [accept](tests/spec/r6_5_ghost_use_accept.pruv), [reject](tests/spec/r6_5_ghost_use_reject.pruv).
  - R-6-5d **Immutability**: `ghost let mut` and assignments to ghost locals are `ghost/mut`.
    Tests: [accept](tests/spec/r6_5_ghost_mut_accept.pruv), [reject](tests/spec/r6_5_ghost_mut_reject.pruv).
  - R-6-5e **Nested scopes** (SD-LANG-27): the rules above hold for a ghost let in a loop body, a match arm and
    a closure body, and the binding is erased there too (both backends for loops and arms; closures are Rust
    only, R-6y-7). Tests: [accept](tests/spec/r6_5e_ghost_scopes_accept.pruv),
    [reject](tests/spec/r6_5e_ghost_scopes_reject.pruv), runtime
    [loop and match](tests/runtime/r6_5_ghost_scopes.pruv) and [closure](tests/runtime/r6_5_ghost_closure.pruv),
    `tests/must_reject/sdl27_ghost_*` (runtime use in a loop and a closure, a non-integer type in a loop, assignment and an effect in an arm).

## 6a. Structs and enums
```
struct Point { x: i64, y: i64 }
enum Event { Empty, Hit(point: Point, accepted: bool), Failed(code: i64) }

let p: Point = Point { x: 3, y: 4 };      // every field, in declaration order
let e: Event = Event::Hit(p, true);       // arguments in field order; `Event::Empty` has no parentheses
let mut q: Point = p;                      // values are copied, never shared
q.x = 8;                                   // field assignment: `let mut` locals only, nested `f.origin.x = e` ok
match e {                                  // statement; every variant exactly once
  Event::Empty => { ... }
  Event::Hit(pt, ok) => { ... }            // one name per field, in order; names are immutable, arm-local
  Event::Failed(code) => { ... }
}
```
- Declared at top level, in any order. Type and variant names start upper-case, field names lower-case.
- Fields: `i64`, `bool`, `Option<i64>`, `Result<i64>`, or another struct/enum. No `()` fields, no `[Point]`, no
  `Option<Point>`. Non-generic structs/enums may also have `[i64]`/`[u8]`/`[bool]`/`str` fields and be recursive (section 6e). Empty structs are allowed; an enum needs at least one variant.
- Read struct fields with `v.field`. Enum payloads are read only with `match`, `if let` or `let else` in code (6u).
- `==` / `!=` on structs and enums: contracts only, same type. Enums compare the variant and its fields.
- Contract-only: `is_variant(e, Event::Hit)` (bool) and `variant_field(e, Event::Hit, point)` (that field).
  `variant_field` is defined only when `e` is that variant; the verifier proves this wherever the contract is
  evaluated, following short-circuit order (`verify` error `variant_domain`; other partial operations give `contract_domain`, section 6). Guard it:
  `requires !is_variant(e, Event::Hit) || variant_field(e, Event::Hit, point).x > 0`.
- R-6a-1 A user enum may declare the built-in constructor names `Ok`, `Err`, `Some` and `None` as unit or payload
  variants (`enum RunResult { Ok, Err(code: i64) }`), as Rust allows. Constructors, statement and value patterns, nested
  patterns (`Some(E::Ok(x))`) and contract variant references (`is_variant`, `variant_field`) name the owner: `E::Ok`,
  `E::Ok(x)`, `Self::Ok`, `E::<T>::Some(x)`, `crate::m::E::Ok(x)`, `crate::m::E::<T>::None`. Unqualified `Ok(x)`, `Err(x)`,
  `Some(x)` and `None` keep their `Result`/`Option` meaning, so such an arm against a user enum stays `type/match_arms`, and
  `E::Err` where E declares no `Err` is `type/unknown_variant`. The four names are accepted only as a variant name: not as
  a type, function, binding or module name, and in a `crate::` path only as the last segment after a module and an enum
  (`parse/path_syntax` otherwise). Tags (declaration order), the Rust output (`E::Ok`), the llvm layout and the host
  bindings are those of any other variant name. Tests: [runtime](tests/runtime/r6a_builtin_variant_names.pruv),
  [accept](tests/spec/r6a_qualified_variant_path/root.pruv), [reject](tests/spec/r6a_variant_unqualified_arm.pruv), [reject](tests/must_reject/r6a_builtin_variant_unqualified.pruv),
  [reject](tests/must_reject/r6a_builtin_variant_unknown.pruv).
- A loop that assigns any field of `p` forgets all of `p`; keep the other fields with invariants (`invariant p.y == 7`).
- Contract arithmetic inside struct literals is mathematical, like all contract arithmetic.
- Struct invariants (LG16): `struct S { a: i64, b: i64, invariant <bool expr>, invariant <bool expr> }`. The clauses come after the
  fields, name fields bare, may call contract-callable user functions, and may not use `old()` or `result`
  (`type/invariant_decl`; also for a non-bool clause, a generic struct with an invariant, and a parameter named `result`
  of type `S`). They are proof-only: generated code is unchanged and safe mode does not check them. In every function
  the verifier assumes the invariant for each parameter of type exactly `S` at entry and proves it at each handoff:
  every call argument of type `S` (callee precondition), every returned `S` and every `inout` `S` parameter at exit.
  After a call the caller assumes it for the result and for `inout` arguments. Between field writes the value may
  break it. A struct-typed field of `S` carries its own invariant (LG22): the effective invariant of `S` is its own
  clauses, then the effective invariants of its fields of a plain non-generic struct type at `p.f`, in field order
  (a struct already on the path is skipped), and a struct whose effective invariant is non-empty counts as having an
  invariant for every rule here. Nested clauses report the dotted path ("... for parameter p.log of F"). LG23 adds
  guarded positions: the fields of a generic struct instance (type arguments substituted, label `b.v`), the payload
  of an `Option` (under `is_some`, value `some_val`, label `o.some`), the Ok payload of a `Result<T, E>` with `E`
  other than `i64` (`Result<T, i64>` is normalized to the legacy `Result<T>` and is not walked) (under
  `is_ok`, value `ok_val`, label `r.ok`) and the fields of a variant of a non-generic enum (under `is_variant`, value
  `variant_field`, label `s.V.f`); a clause under guards g1..gn is `!g1 || ... || !gn || C`. A type already on the
  path is skipped. LG24 adds the Err payload of the same `Result<T, E>` (under `!is_ok`, value `err_val`, label
  `r.err`) and the fields of a variant of a generic enum instance (type arguments substituted, label `w.V.f`). At a
  call of a generic user function the rules apply to the instantiated signature: an argument whose instantiated
  parameter type has an effective invariant is checked ("... for parameter x of F", also through payloads such as
  `x.some`, partial operations of the clause proved first); a parameter named `result` adds no clause there. A
  result whose instantiated type has one is assumed after the call only when each type parameter of the callee
  occurs in its parameter types only directly, under `Option` or under a two-argument `Result<T, E>` (E not `i64`),
  none of those parameters is named `result`, and each type parameter of the result type occurs in a parameter;
  otherwise the uninstantiated result is assumed (G-LG24-2). The assumption rests on a generic body making a `T`
  value only from its checked `T` arguments; the body itself sees an abstract `T` and assumes nothing about it.
  LG27: a parameter or result of type exactly `Vec<T>` (top level, not nested in a field, payload or `HashMap`),
  where `T` has an effective invariant, gets each clause of `T` as `forall $inv_e in 0..len(p): C[p[$inv_e]]`
  (label `p[]`, `p[].f`): assumed at entry, proved at call arguments, for the result and for an inout `Vec` at exit,
  assumed after the call. A read-only `Vec` parameter cannot be written, so a loop keeps the entry fact; an inout
  `Vec` the body changes (`vec_at_mut`, `vec_clear`, ...) is proved at exit, and a loop that changes it needs a user
  loop invariant stating the element clause (G-LG27-1). LG31: a `while` loop whose body only pushes onto an in-scope
  `Vec<T>` `w` (some statement `w = vec_push::<T>(move w, x)` with `x` not mentioning `w`, and every other occurrence
  of `w` a plain read: not an assignment root, `move` operand, `inout` argument, `vec_pop` argument or rebinding)
  gets each element clause of `w` as a loop frame clause, an extra loop invariant proved at entry and preservation and
  assumed after havoc. A frame clause whose obligation fails is dropped without an error and the function is
  verified again without it; a run with frame clauses is kept only if every clause is proved and nothing is
  reported, else its trace is rewound and the function is judged by the old path without frames, so a frame
  never turns an accepted program into a rejected one and a rejected function reports the old errors. Elements of arrays (which cannot hold
  structs), of `Vec` values inside fields or payloads, and `HashMap` values are not assumed (G-LG27-2).
  Host callers never pass or receive such a `Vec` (LG28, G-LG27-6), so the entry fact rests on proved Pruv callers.
  In explicit mode a host entry (root `pub` non-generic function, section 6f) with a `Vec<S>` parameter
  (read-only, `inout` or `take`) or result is `type/entry_signature` ("host entry F cannot have the type Vec<S> in
  parameter P" / "in the result") when S has an effective invariant (R-6p-8). Child `pub` and private functions may take or return it. In legacy single-file mode there is no
  host-entry signature check and the invariant-parameter rule below does not look inside `Vec`, so any function
  except `main` may take or return it; the Rust backend emits every such function as a private item (no host
  caller), and the LLVM backend runs a `Vec` of a plain struct or enum as a native vector (R-6e-22, including
  an element with a native `String` field). `main` with a collection parameter or result is `type/entry_main` in explicit mode and
  `type/foreign_export` in legacy mode.
  A failure is `verify/struct_invariant` ("invariant of S (line L) for parameter P of F", "... for result",
  "... for inout P at exit"); a partial operation in a clause proved at a handoff (index, `/`, `some_val`, ...) is
  checked under the same code and message. R-6f-20 permits a read or take parameter of a sealed struct.
  A host entry may not take a parameter of an unsealed struct with an effective invariant
  (`type/entry_signature`). In legacy single-file mode every function is public, so every ordinary function (not a
  `pred`, not a foreign declaration) counts as a host entry for this rule: one with a parameter of such a struct (by
  value, `inout` or `take`) is `type/entry_signature` with the same message (LG17); returning it stays allowed. To
  keep such functions, write the program in explicit mode, where unmarked functions are private.

## 6b. Byte arrays, bool arrays and strings (G2)
Full contract: `docs/G2_SPEC.md`. By default reading `[u8]` gives an `i64` and reading `[bool]` gives a `bool`.
In code, reading `str` gives a `u8` with an unsigned index and an `i64` with an `i64` index (R-6p-5e).

**Arrays `[u8]` and `[bool]`.** Same positions and rules as `[i64]` (parameters read-only, `let mut` locals mutable,
return a parameter with `copy`). Refinements: `[u8 | L..=U; <=N]` with `0 <= L <= U <= 255`; `[bool; <=N]` (length only).
- Storing into `[u8]` (`b[i] = v`, and the fill value of `alloc(n, v)`, even when `n == 0`) must prove
  `0 <= v <= 255` (`verify` error `elem_range`; the check order of a store is index, then value range, then refinement).
  `b[i] + 1` is fine as an i64; storing a 256 is not.
- `alloc(n, v)` gets the narrow type **only** when it is directly the right side of a typed `let`
  (`let mut b: [u8] = alloc(n, 0);`), of a reassignment of such a variable, or directly after `return` in a function
  returning `[u8]`/`[bool]`. Anywhere else (a call argument, inside `copy(...)` or `len(...)`) it is `[i64]`; bind it to a
  typed local first. `copy(a)` keeps the type of `a`.
- `[bool]` stores and the fill value of `alloc` for `[bool]` must be `bool` (no 0/1 integers).
- Array types must match exactly. Byte arrays and text do not convert implicitly. See R-6b-1 and R-6b-1a for explicit decoding.
- Elements of `[u8]` parameters, call results and loop-changed arrays are known to be in `0..=255`. Count true elements
  with `count(k in 0..len(b): b[k])`; `sum` needs an i64 body (`sum(k in ..: b[k])` on `[bool]` is a type error).

- `sha256(b: [u8]) -> [u8] ! alloc` is a reserved code-only builtin. It borrows the input and returns a
  fresh 32-byte SHA-256 digest in standard byte order. The verifier knows its length and byte range and
  assumes no digest contents. Rust hosts including Node-API link `sha2 = "0.10"` (Rust 2021).
  A non-escaping immutable local can keep the digest in a fixed 32-byte array under the usual
  stack limits. An owned result remains a byte vector. The allocation effect and cost stay unchanged.
  LLVM reports `codegen/unsupported_type`. [Proof](tests/napi/entries.pruv), [vectors](tests/napi/check.cjs).

**Strings `str`.** A `str` is always valid UTF-8 and its bytes never change (`let mut s: str` may only be reassigned).
- Literals `"..."` hold any Unicode text; escapes are only `\" \\ \n \r \t \0` (a real newline or other control
  character inside is an error). An owned literal needs `alloc`; a contract literal or a literal borrowed by text equality or a pattern is free.
- `len(s)` is the number of **bytes**. The read `s[i]` requires a proven in-range index and gives byte `i` in
  `0..=255`. In code its type is `u8` for an unsigned index and `i64` for an `i64` index (R-6p-5e).
- `copy(s)` (needs `alloc`) returns an independent copy. A `str` follows the array ownership rules: a `let` or
  assignment from another `str` variable, and returning a parameter, need `copy(s)`. Like an owned array, an owned
  `str` local can be handed over with `move t` (`text = move t`, `let x = move t`, `return move t`, a struct field
  `S { f: move t }`); `t` is dead after the move (a later use, also in an `assert` or loop clause, is
  `type/foreign_move`; a move in a loop body that does not restore `t` is `type/foreign_loop_move`), and moving a
  borrowed `str` parameter is `type/array_alias` (LG17). A `take` parameter of type `str` is not allowed.
- `is_char_boundary(s, i)` (code and contracts) is exactly: `i == 0 || i == len(s) || (0 < i && i < len(s) && (s[i] < 128
  || s[i] >= 192))`; it is false outside `0..=len(s)` and never needs a domain proof for `i`.
- `substr(s, lo, hi)` (needs `alloc`, code only) copies bytes `lo..hi`. The verifier proves `0 <= lo <= hi <= len(s)`
  (`string_slice_range`) and then `is_char_boundary(s, lo) && is_char_boundary(s, hi)` (`utf8_boundary`; also when
  `lo == hi`). It knows `len(result) == hi - lo` and `result[k] == s[lo + k]`.
- `utf8_valid(b: [u8]) -> bool` (code and contracts) is true iff the bytes in `b[0..len(b)]` are valid UTF-8.
  The verifier encodes it exactly (R-6b-3, LG26; before LG26 it was an uninterpreted predicate with only the LG9 ASCII
  fact): `utf8_valid(b)` is `W(b, 0, len(b))`, where `W(b, lo, n)` says that every byte `c = b[lo + i]`, `0 <= i < n`,
  is ASCII (`c < 128`), or a lead byte whose continuation bytes follow inside the window (`194..=223` + 1;
  `224` + `160..=191` + 1; `225..=236`, `238`, `239` + 2; `237` + `128..=159` + 1; `240` + `144..=191` + 2;
  `241..=243` + 3; `244` + `128..=143` + 2; a continuation byte is `128..=191`), or a continuation byte (`128..=191`)
  that completes a lead byte one, two or three bytes before it inside the window. This is Rust `str::from_utf8`
  validity (no overlong forms, no surrogates, nothing above U+10FFFF). ASCII bytes are valid, so a scanner that proves
  every byte of a span is below 128 can still pass it to `str_from_utf8` without a runtime check. Other argument types
  give `type_mismatch`. Tests: [ASCII proof](tests/runtime/lg9_rt_utf8_ascii.pruv),
  [bound 129](tests/must_reject/lg9_utf8_ascii_partial.pruv).
- `utf8_valid_span(b: [u8], lo: i64, hi: i64) -> bool` (R-6b-3, contracts only; in code or a `cost` clause `type/contract_only`) is
  `0 <= lo && lo <= hi && hi <= len(b) && W(b, lo, hi - lo)`: the bytes `b[lo..hi]` are valid UTF-8 (false outside
  the range, no domain proof). It is the loop invariant and contract form for a `[u8]` buffer filled by copying the
  bytes of `str` values: appending all bytes of a `str` to a valid prefix `0..k` gives a valid prefix `0..k + len(s)`,
  and a valid span ends at a char boundary, so `subview(buf, lo, hi)` of a proven span (or of a valid prefix cut at
  char boundaries) is passed to a `str` parameter (R-6g-10) with no run-time check. A `str` or other array argument is
  `type_mismatch`. Write the copy invariant over buffer indices, `forall t in k..k + j: buf[t] == s[t - k]`, so the
  solver can match each buffer byte of the goal to a byte of `s`. A `requires` checked at run time (such as under
  `--no-verify`) evaluates it with `str::from_utf8` on `b[lo..hi]` after the range test.
  Tests: [copy loop](tests/runtime/lg26_utf8_span.pruv),
  [partial character](tests/must_reject/lg26_partial_char_copy.pruv),
  [cut inside a character](tests/must_reject/lg26_prefix_boundary.pruv).
  A byte after an ASCII byte inside a valid window is a char boundary (LG30, G-DB47-2): if `W(b, lo, n)`,
  `0 <= i` and `i + 1 < n` and `b[lo + i] < 128`, then `b[lo + i + 1]` is not a continuation byte (`128..=191`). This is
  derived, not assumed: instantiate `W` at `i + 1`; its last disjunct (a continuation byte) needs `b[lo + i]` to be a
  lead byte or a continuation byte, both `>= 128`, so `b[lo + i + 1]` is ASCII or a lead byte. Both compilers state
  nothing new (no axiom, no trusted-base change); the solver finds it from the exact `W` when the program states that
  the previous byte is ASCII. So a run `b[q..e)` inside a valid span (or `utf8_valid(b)`) with `b[q - 1] < 128` and
  `b[e] < 128` (or `e` the end of the window) is itself a valid span and can be copied with `copy_range` without a
  run-time test of its first byte. After a lead byte, or with the ASCII byte outside the valid window, the fact does
  not hold. Tests: [after an ASCII byte](tests/runtime/lg30_utf8_after_ascii.pruv),
  [after a lead byte](tests/must_reject/lg30_after_lead.pruv),
  [outside the span](tests/must_reject/lg30_outside_span.pruv).
  The Rust verifier states `utf8_valid_span(b, lo, hi)` over absolute indices (L-gaps 17, 4.4ze-UW): the window
  quantifies `t` in `lo..hi` and reads `b[t]` (the lead and continuation conditions use `t + k < hi` and `t >= lo + k`),
  which is the same set of facts as `W(b, lo, hi - lo)`. So the sub-window rule above also holds for a symbolic `lo`:
  from `utf8_valid_span(b, lo, hi)`, `lo < q <= e <= hi`, `b[q - 1] < 128` and `e == hi || b[e] < 128` the solver
  derives `utf8_valid_span(b, q, e)`, and from `b[e] < 128` alone the prefix `utf8_valid_span(b, lo, e)`. Before, the
  window read `b[lo + i]` and the solver could not match those terms to the bytes of a sub-window unless `lo` was `0`
  or `q == lo`. `utf8_valid(b)` and the `str` assumption are unchanged (`lo` is `0`). The frozen Python verifier keeps
  the old encoding (it does not derive these sub-windows). Tests:
  [symbolic start](tests/runtime/lgaps17_utf8_subspan.pruv),
  [after a lead byte](tests/must_reject/lgaps17_subspan_after_lead.pruv),
  [cut at the end](tests/must_reject/lgaps17_subspan_cut_end.pruv).
- Valid `str` values (R-6b-3). A `str` is valid UTF-8 at run time, and in a function that uses UTF-8 facts the verifier
  assumes `W(s, 0, len(s))` for its `str` values: `str` parameters at entry, reads of `str` variables, `str` results
  of user calls, `str` field reads (under the path condition, and for an enum variant field only when that variant is
  active; inside a quantifier, for all its indices), `str` views passed to `str` parameters, and the results of
  `substr`, `copy`, `str_from_utf8`, `string_to_str` (LG27), `string_into_str` (R-6e-23) and string literals. Each value is assumed once (LG27): a
  later read of the same `str` value adds no new clause; after a loop havoc the new value is assumed again. A function uses UTF-8 facts when its body or its own
  contracts (`requires`, `ensures`, header `decreases` and `cost`, quantifier triggers included; not the contracts
  synthesized from struct invariants) call `utf8_valid`, `utf8_valid_span` or `str_from_utf8`, pass a `subview` of a
  `[u8]` to a `str` parameter, or call a user function whose `requires` or `ensures` mention `utf8_valid` or `utf8_valid_span`. Other
  functions also get the instance of `W` at each indexed byte of a `str` or `String`, guarded by
  the index bounds. The indexed value is a byte in `0..=255`, so `u8(s[i])` needs only the domain
  of the read, including the tag for an option or enum payload. A raw `[u8]` gains no UTF-8 fact.
  In addition, `is_char_boundary(s, i)` on a `str` value assumes `W` of that value in every function (R-6b-5a), and so does `floor_char_boundary(s, i)` (R-6b-5b).
- `str_from_utf8(b: [u8]) -> str` (R-6b-1, needs `alloc`, code only) copies the bytes into a fresh string. The verifier
  proves `utf8_valid(b)` (`utf8_invalid`), then knows `len(result) == len(b)` and `result[k] == b[k]` for
  `0 <= k < len(b)`. `utf8_valid`, `utf8_valid_span` and `str_from_utf8` are reserved.
- R-6b-1a **Checked UTF-8 views and replacement decoding.** The reserved code expression
  `str_from_utf8_view(b: [u8]) -> Option<ref str>` validates the bytes once, including in verified builds.
  It returns `Some` exactly when `utf8_valid(b)` holds. The payload has the same bytes, length and starting
  address as the input, even for an empty input. Invalid input yields `None`. No allocation or copy is needed.
  The argument is a view source (including a byte subview). The option and any live payload borrow that
  source under R-6g9-8. Use `utf8_valid` in contracts. The existing `str_from_utf8` remains the single
  proof-required conversion to independent storage. Replacing it with a borrow would prevent callers
  from releasing or overwriting the bytes while keeping the text.
  For an owned `String` with replacement semantics, `string_from_utf8_lossy(b: [u8]) -> String ! alloc`
  uses Rust's `String::from_utf8_lossy` replacement boundaries (U+FFFD). The output is empty exactly for
  empty input and must fit the string representation limit. LLVM counts output bytes before allocation, then
  copies valid runs and writes replacement characters directly into the final runtime buffer. This works in
  [standalone objects and executables](tests/standalone/s18_lang55_lossy.pruv) without Rust bindings.
  Tests cover [valid and invalid bytes, subviews and empty aliases](tests/spec/lang54.pruv),
  [wrong source](tests/spec/lang54_escape.pruv), [temporary](tests/spec/lang54_temp.pruv), [live option](tests/spec/lang54_live.pruv),
  [live binder](tests/spec/lang54_binder.pruv), [element type](tests/spec/lang54_wrong.pruv),
  [unproved success](tests/spec/lang54_proof.pruv) and [missing alloc](tests/spec/lang54_lossy.pruv).
- R-6b-4 **Byte ranges of `str` (4.3f-S).** `eq_range(a, i, b, j, n)` takes `str` operands with the meaning it has on
  `[u8]`: each of `a` and `b` is a `[u8]`, a `str` or a string literal (any mix), and the call compares the UTF-8 bytes
  `a[i..i+n]` and `b[j..j+n]`. A string literal operand is borrowed as its static bytes (no `alloc`, as for
  `find_byte`). Indices are byte offsets and need not be char boundaries (the bytes are compared, nothing is sliced as
  text). The bounds obligations and the exact result fact are those of `eq_range` over the byte lengths, so a proof
  can use `a[i + k] == b[j + k]` after a true result. A `[u16]` or `[i64]` operand against a byte operand is
  `type/type_mismatch`. Hand Rust `a.as_bytes()[i..i + 4] == b"lair"` is `eq_range(a, i, "lair", 0, 4)`,
  `s.starts_with(p)` is `len(p) <= len(s) && eq_range(s, 0, p, 0, len(p))`, and `a == b` on whole strings is
  written directly (R-6e-11). Rust compares `as_bytes()` slices; LLVM is unchanged
  (a `str` is stored as bytes). Tests: [accept](tests/spec/r6b_4_eq_range_str.pruv),
  [element type](tests/spec/r6b_4_eq_range_str_type.pruv), [literal against `[i64]`](tests/spec/r6b_4_eq_range_str_lit.pruv),
  [bounds](tests/spec/r6b_4_eq_range_str_oob.pruv), runtime on both backends
  `tests/runtime/r6b_4_rt_eq_range_str.pruv`.
- R-6b-5 **A position after an ASCII byte is a char boundary (4.4d-CB).** In valid UTF-8 a continuation byte
  (`128..=191`) follows only a byte `>= 128`, so for a `str` `s` and `0 < i < len(s)`, `s[i - 1] < 128` implies
  `is_char_boundary(s, i)`. The verifier adds this disjunct to its boundary formula (used by `is_char_boundary`,
  `subview` of a `str` and `substr`); on valid UTF-8 it changes no value, so the formula above stays the run-time
  meaning. A function that finds a range by ASCII delimiters can `ensures is_char_boundary(s, lo) &&
  is_char_boundary(s, hi)` and its callers cut `subview(s, lo, hi)` / `substr(s, lo, hi)` with no run-time
  boundary test (hand Rust `&text[range]` after `find('>')`). The fact needs a `str`: a `subview` of a `[u8]` passed
  as a `str` still needs `utf8_valid` of the bytes or of the base (`verify/utf8_invalid`), and a position after a byte
  `>= 128` is not a boundary by this rule (`verify/utf8_boundary`). Tests: [range by ASCII tags](tests/spec/r6b_5_ascii_boundary.pruv),
  rejects [after a lead byte](tests/spec/r6b_5_after_lead.pruv), [bytes are not a `str`](tests/spec/r6b_5_bytes_not_str.pruv).
- R-6b-5a **`is_char_boundary` on a `str` knows the text is valid UTF-8 (SD-LANG-19, gap U8c, grok H11).** A call
  `is_char_boundary(s, i)` whose first argument is a `str` value also assumes the exact UTF-8 validity `W` of that
  value (4.4d, `utf8_valid`) on the call's path, in every function (not only the utf8-aware ones of R-6b-3), because
  every `str` is valid UTF-8 at run time. So the facts the hand gets for free follow: the lead-byte mask
  `i == len(s) || (s[i] & 192) != 128` is the boundary (hand `is_boundary` of grok H11), and no four positions in a row
  are non-boundaries, so a backward scan for the longest boundary prefix within `room` ends at `>= room - 3` (hand
  `floor_char_boundary`, SD22-U8c; the loop keeps `forall j in k + 1..room + 1: !is_char_boundary(s, j)`). The call
  adds no obligation and changes no value. A wrong bound is still rejected: an ASCII test `s[i] < 128` is not the
  boundary (a lead byte is one too), and `room - 2` does not follow (a 4-byte character). Tests:
  [lead-byte mask](tests/spec/r6b_5a_mask.pruv), [clip within 3](tests/spec/r6b_5a_clip.pruv), rejects
  [ASCII is not the boundary](tests/spec/r6b_5a_ascii_not_boundary.pruv), [clip within 2](tests/spec/r6b_5a_clip_2.pruv).
  A `String` argument (a local, parameter, field path or temporary) assumes `W` the same way (SD-LANG-28): hand Rust
  `s.is_char_boundary(i)` on a `&String` derefs to `&str`, and every `String` is valid UTF-8 (it is built only from
  `str` text and checked bytes). Tests: [one of four positions](tests/spec/r6b_5a_string_four.pruv), rejected
  [one of three positions](tests/spec/r6b_5a_string_three.pruv), accept on a field path
  [p.name](tests/spec/r6b_5a_string_field.pruv). A `[u8]` argument is rejected before verification
  (`type/type_mismatch`, [test](tests/must_reject/g2b_boundary_type.pruv)).
- R-6b-5b **`floor_char_boundary(s, i)` is the library floor (SD-LANG-20, hand `str::floor_char_boundary`).** A code-only
  builtin (like `find_byte`; in a contract it is `effect_in_contract`) on a `str` or `String` `s` and an `i64` `i`, with
  the value of hand Rust `s.floor_char_boundary(i as usize) as i64`: `len(s)` when `i >= len(s)`, otherwise the
  greatest character boundary `<= i`. Obligation `0 <= i` (`index_oob`; a negative index has no `usize`, and
  `--no-verify` checks it and stops with `index out of bounds`). With `m = min(i, len(s))` the result `r` is assumed
  to satisfy `0 <= r <= m`, `is_char_boundary(s, r)` and `forall j in r + 1..m + 1: !is_char_boundary(s, j)`; on a
  `str` or `String` argument the call also assumes `W` (R-6b-5a) and `r + 3 >= m`, which `W` implies. So the U8c clip needs no
  user loop or loop invariant, and a cut `substr(s, 0, r)` is legal. Rust emits the std call (no helper); LLVM steps
  back from `i` over continuation bytes (`(b & 192) == 128`) inline. A `String` argument gets the same value and,
  since SD-LANG-28, `W` and `r + 3 >= m` too (before, it got no `W`). Tests: [clip, past the end, cut](tests/spec/r6b_5b_floor.pruv),
  rejects [clip within 2](tests/spec/r6b_5b_floor_2.pruv), [negative index](tests/spec/r6b_5b_floor_3.pruv),
  [in a contract](tests/spec/r6b_5b_floor_4.pruv), [floor is not i](tests/spec/r6b_5b_floor_5.pruv); runtime both
  backends against hand Rust [str and String](tests/runtime/sdl20_floor_cb.pruv),
  [negative index](tests/runtime/sdl20_floor_cb_neg.pruv), [temporary String argument](tests/runtime/sdl20_floor_cb_tmp.pruv);
  [`r + 3 >= m` on a String](tests/spec/r6b_5b_floor_6.pruv) (SD-LANG-28; a reject before), rejected
  [clip within 2 on a String](tests/spec/r6b_5b_floor_7.pruv). A string literal argument counts as an
  allocation (`alloc` effect), as for `is_char_boundary`.
- R-6b-6 **Owned and borrowed bytes of a `str` (4.4o-SB, L-gaps 9).**
  - `str_into_bytes(move t) -> [u8]` hands the buffer of an owned `str` binding to the result without copying
    or requiring `! alloc`. A missing `move` or a later use of `t` is `type/foreign_move`. Moving a borrowed
    `str` parameter or local is `type/array_alias`.
  - `str_bytes(s) -> ref [u8] from(s)` views the bytes of a `str` place, `subview`, `ref str` value or string
    literal. It makes a shared borrow with the source's provenance under R-6g-11. Pass it to a read-only `[u8]`
    parameter, or bind it with `let b: ref [u8] = str_bytes(s);`. A returned view borrowing a
    root outside the `from` list is `type/borrow_escape`.
  - In both conversions the result has the input's length and the same byte at every valid index.
    Rust emits `t.into_bytes()` and `s.as_bytes()`, respectively. LLVM transfers the pointer, length and
    capacity and clears the moved-from slot for the owned conversion. The borrowed conversion
    uses the same pointer and length without taking ownership of the buffer.
  - Both names are reserved (`type/reserved`). Tests include [runtime and proof](tests/runtime/lgaps9_str_bytes.pruv),
    [use after move](tests/must_reject/lgaps9_into_bytes_use_after.pruv),
    [wrong owned length](tests/must_reject/lgaps9_into_bytes_len.pruv),
    [wrong borrowed length](tests/must_reject/lgaps9_str_bytes_len.pruv),
    [move of a parameter](tests/must_reject/lgaps9_into_bytes_borrowed.pruv) and
    [escaping view](tests/must_reject/lgaps9_str_bytes_escape.pruv).
- R-6b-7 **Search and replace on borrowed text.** `s.replace(pat, to) -> String ! alloc` accepts three read-only
  `str` values and returns owned UTF-8 text. It replaces non-overlapping matches from left to right.
  An empty pattern inserts `to` at every Unicode scalar boundary, including the start and end.
  Callers prove the result fits the collection limit of 2^40 bytes. Replacing a pattern with a
  shorter or equal-length string meets this obligation for every input. The pattern may also
  be a Unicode scalar (`char`), whose width is its UTF-8 encoded length.
  In code, `s.find(pat)` borrows UTF-8 text operands and returns the first matching byte offset
  as `Option<usize>`, or `None` on a miss. The empty pattern matches at zero even in empty text.
  The offset is relative to the receiver, including when searching a substring. A successful
  offset is a scalar boundary and the entire pattern fits. [Search](tests/spec/lang53.pruv),
  [invalid pattern](tests/must_reject/lang53_find.pruv).
  On borrowed text, `s.rfind(c)` returns the last matching byte offset as `Option<usize>`.
  A successful offset starts a scalar. `s.matches(c).count()` returns a `usize` no larger
  than the text byte length divided by the scalar width. Both searches borrow the input.
  `is_char_boundary` accepts an i64 or usize byte offset. `string_with_capacity` accepts
  either integer type with the same collection-size obligation.
  [Runtime and proof](tests/spec/lang39_replace.pruv), [wrong pattern](tests/must_reject/lang39_replace_type.pruv),
  [missing effect](tests/spec/lang39_replace_effect.pruv).
  `s.contains(pat) -> bool` accepts a `str` or a `char` pattern and searches without allocating.
  Every string contains the empty string. [Runtime](tests/spec/lang39_contains.pruv),
  [wrong pattern type](tests/must_reject/lang39_contains_type.pruv).
  `s.trim_matches(c)` with a `char` removes consecutive occurrences from both ends and returns a
  UTF-8 view borrowed from `s`. `s.trim()` trims Unicode whitespace at both ends. Both views have
  at most `len(s)` bytes. A scalar consumer such as `len`, `is_char_boundary`, `floor_char_boundary`,
  `find_byte`, a comparison or a text count can read a trimmed view or a `str` subview directly
  in code. The view remains borrowed. [Immediate consumers](tests/spec/lang53.pruv).
  [Borrowed view and runtime](tests/spec/lang39_trim.pruv), [escaping view](tests/must_reject/lang39_trim_escape.pruv).
- Not available: `==`/`!=` on whole strings (use `string_eq`, R-6e-11), `print` of a string, `str` in
  `Option`/`Result`/struct fields, char/code-point indexing. In contracts, count characters with boundaries. For example,
  `count(t in 0..len(s): is_char_boundary(s, t))` counts the characters of `s`.
- The verifier models a `str` as bytes `0..=255`. Outside functions that use whole-string UTF-8 facts
  (above), the indexed bytes obey the UTF-8 rules, but unobserved bytes in a counterexample may still be invalid.

**Run time.** Proof mode removes the element-range, substring and UTF-8 conversion checks. `--no-verify` (safe mode) checks them and panics with exit 101:
`pruv: element out of range: v (u8 0..=255)`, `pruv: string slice out of bounds: lo..hi (len n)`,
`pruv: UTF-8 boundary error: lo..hi (len n)` (range is checked before boundaries), or
`pruv: invalid UTF-8 (len n)`. Raw `--rust-bindings` entries check
`str` UTF-8 and `[bool]` 0/1 bytes before the body (`pruv: invalid representation`) in both modes, also with
`--trust-callers`. Before those checks every raw array or `str` parameter must have a length in `0..=2^40` (bytes for
`str`): a negative length or one above 2^40 stops the program with exit 101 and `pruv: invalid representation: n (array
length)` (`(str length)` for `str`), on both the `pruv_abi_*` and the `__typed` symbols, in every mode (section 7,
"Length bound at host boundaries"). When an `inout` array is present the overlap check runs before this one and
also rejects a negative length of any array it compares (for example `dst_len = 0`, `src_len = -1`), so the overlap
`requires` message can come first; whichever check fails first decides the message, and either way the body never
runs. A null pointer with a positive length is the caller's duty.

## 6c. Generics (G3)
Full contract: `docs/G3_SPEC.md`. Examples: `examples/g3_*.pruv`.
```
struct Pair<A, B> { first: A, second: B }
enum Choice<A, B> { Left(value: A), Right(value: B) }

fn swap<A, B>(p: Pair<A, B>) -> Pair<B, A>
  ensures result.first == p.second
{ return Pair::<B, A> { first: p.second, second: p.first }; }

fn first<T: Element>(a: [T]) -> T
  requires len(a) > 0
  ensures result == a[0]
{ return a[0]; }

let q: Pair<bool, i64> = swap::<i64, bool>(p);
let c: Choice<bool, i64> = Choice::<bool, i64>::Left(true);
let o: Option<bool> = Some::<bool>(true);   // also None::<bool>, Ok::<bool>(x), Err::<bool>(code)
```
- **Type parameters** go on `fn`, `struct` and `enum`: `fn f<T, U: Element>(...)`. The only bound is `Element`; it is
  required wherever `[T]` is written. `Element` means `i64` or `bool`.
- **Type arguments** may be `i64`, `bool`, `Option<V>`, `Result<V>`, and structs/enums of values (also generic
  applications such as `Pair<i64, bool>`). Not allowed: arrays, `str`, `()`, `u8`. A `T: Element` argument must be `i64` or `bool`.
- **Explicit type arguments** are written at every generic call and constructor: `f::<T>(x)`, `Pair::<A, B> { .. }`,
  `Choice::<A, B>::Left(x)`, `Some::<T>(x)`, `None::<T>`, `Ok::<T>(x)`, `Err::<T>(code)`. There is no inference of
  type arguments. Unqualified `Some`, `None`, `Ok`, `Err` keep their old meaning (`Option<i64>`, `Result<i64>`),
  except where a typed `Option<X>` / `Result<X, E>` is expected (R-6e-30b; R-6e-29b and R-6p-5d are its first cases):
  there they take the expected type arguments.
- **On an abstract `T` you can** copy it, pass it, store it (locals, fields, payloads, `[T]` elements) and compare it
  with `==`/`!=` **in contracts only**. You cannot do arithmetic, ordering, run-time equality, field access, `match` or `print`
  on a `T`. (`match` on an `Option<T>` or `Choice<A, B>` is fine; the payload variable is a `T`.)
- `Result<T>` keeps an `i64` error code: `Err::<T>(code)`.
- **Typed errors (LG10 E1).** `Result<T, E>` carries an error value of type `E`. `Result<T>` means exactly
  `Result<T, i64>`: the two spellings are the same type with the same code, proof and ABI. `E` may be `i64`,
  `bool`, a value struct or enum (also a generic application that is a value), or an owned `String` (LG11 E2, below).
  Any other `E` (`str`, arrays, collections, a record holding a buffer, `Option`, `Result`, `u8`, `()`, a type
  parameter) is
  `type/result_error_type`. Constructors name `E`: `Ok::<T, E>(v)`, `Err::<T, E>(e)` with `e: E`; `Ok::<T>`,
  `Err::<T>` and unqualified `Ok`/`Err` keep `E = i64` (no inference of `E`). In `match`, `Err(e)` binds `e: E`, and
  the contract selector `err_val(r)` has type `E`. `Result<T, A>` and `Result<T, B>` are different types
  (`type/type_mismatch`). The proof models the error payload with its own sort and well-formedness, and the
  recursive size counts it. Both backends support every value `E` (LG12). In LLVM output a `Result<T, E>` is
  `{ i1, T, E }` and its ABI words are the tag, the words of `T`, then the words of `E` (words of the inactive side
  are 0); for `E = i64` this is the old `Result<T>` layout, and `Result<i64, i64>` keeps its old two ABI words (the
  tag and the active payload).
  ```
  struct ParseErr { pos: i64, code: i64 }
  fn parse_digit(c: i64) -> Result<i64, ParseErr>
    ensures !is_ok(result) ==> err_val(result).code == c
  {
    if c >= 48 && c <= 57 { return Ok::<i64, ParseErr>(c - 48); }
    return Err::<i64, ParseErr>(ParseErr { pos: 0, code: c });
  }
  ```
- **The `?` operator (LG11).** `e?` takes a `Result<T, E>` and yields its Ok value, or returns its error from the
  enclosing function. It may stand anywhere inside the value of a `let`, of an assignment to a local, of a `return`,
  inside an expression statement or inside an `if` condition (LG13), for example `return Ok(f(x)? + 1);`,
  `g(f(x)?);`, `if f(x)? { .. }` or `let y: i64 = a + (f(x)? + f(y)?);`. It is `type/try_position` in any other
  statement (a `while` condition, a field or index assignment, an assignment through a reference, a contract),
  inside a quantifier (also inside one in the right operand of `&&` or `||`), in the right operand of `==>` (a
  contract-only operator, so it is not lowered), in a `return` of a `pred fn` (checked before
  `type/pred_signature`, LG14), and when its operand passes an `inout` argument while the statement reads a local
  outside the operand. When an assignment `x = ..` passes `x` itself `inout` in a statement that has a `?`, it is
  `type/inout_context` (LG14). **Short-circuit operands (LG15).** A `?` only in the right operand `R` of `L && R` or
  `L || R` runs only when `R` runs: the operator is first lowered to `let mut t: bool = D; if C { t = R; }` with a
  fresh local `t` replacing the operator in the statement, where `D, C` is `false, L` for `&&` and `true, !L` for
  `||`; the `?` in `R` is then lowered inside the `if` by the rules here. So
  `if x > 3 && f(x)? { .. }` means exactly the hand-written `let mut t: bool = false; if x > 3 { t = f(x)?; } if t {
  .. }`, with the same proof and the same code on both backends. This is `type/try_position` when the statement, as left
  after its earlier operands are bound and its earlier `?` are lowered, passes any `inout` argument, when the operator
  contains a quantifier or a `subview`, when it moves a name the statement mentions outside it or mentions a name the
  statement moves outside it, or when it mentions a binding whose declared type is not a value type and that the
  statement, counted before any earlier operand is bound to a temporary, mentions again (the operator now runs before
  the rest of the statement, and a borrow and an implicit move of that binding would be split between the `if`
  condition and the `?`); a `?` in the left operand is lowered as usual. **Earlier operands (LG14).** When something other than a local, a literal other than a
  string, a field access, `!` or a comparison or logical operator is evaluated before the `?` in the same statement (a
  call, constructor, move, index, arithmetic, unary `-` or string literal), each such earlier operand on the way from
  the statement to the `?` is first bound to a fresh immutable local, left to right: `return Ok(g(x) + f(x)?);` means
  `let t: i64 = g(x); return Ok(t + f(x)?);`, so it still runs (and its preconditions and index bounds are still
  checked) before the `?`. A short-circuit operand is bound whole, so `(false && b()) == x?` keeps its skipping. This
  is `type/try_position` when a temporary would change the meaning: when the earlier operand contains a quantifier or
  a `subview`; when it moves a name that the statement mentions again (also kept unlowered, as that is a use after
  move); when it or a `?` operand mentions a binding of a type that is not a value type which a call holding it
  mentions again outside it, other than as a direct argument of a borrowed parameter of a user function (nested
  calls share one borrow track, so a borrow taken out of the call would hide its `type/foreign_borrow` with a move,
  explicit or implicit through `Err(x)` or a constructor argument; a borrow in an earlier operand of a different call
  keeps its order before the later move and is bound, LG18); when its type is `()`; when the statement passes an
  `inout` argument and the earlier operand or any `?` operand of the statement mentions that argument's root local
  (or an inout argument is not a local or a field of one), the earlier operand passes `inout` itself, or it or any `?`
  operand calls `print` or a function with an effect other than `alloc` (the inout call's alias and effect checks
  would no longer see it, LG18; a statement with `inout` whose earlier operands and `?` operands do not touch the
  inout roots and have no effect is bound as usual); or when its type is not a value type, except (LG18) a `Vec`,
  `HashMap` or `String` that is a call result (not `subview`) or a plain `move x`, passed directly as an argument of a
  user (non-foreign) function to a `take` parameter of exactly that type: the call then gets `move t`, so the
  temporary owns exactly the value the argument held and is consumed by the same call. A temporary, of a value type
  or such an owned call result, is bound only when every argument of its call (for a non-call operand, every direct
  sub-expression) is plain: a `move`, an integer or bool literal, a place rooted at a local (`x`, `x.f`, `x[i]`), a
  unary, binary or index operator over plain operands, or (LG20) any other expression of a value type whose own
  sub-expressions are plain, such as `len(s)` or `twice(len(s))`; otherwise it is `type/try_position`. A
  non-plain argument, such as `mk(2)` in `lend(mk(2), 0) + need(x)?` or the string literal in `mk(len("a"))`, would
  be built inside the temporary's `let` and dropped there, before the `?` operand runs instead of at the end of the
  statement (LG19, LG20). The rules on a `?` operand (the borrow split, the inout root and the effect rule) hold
  also when nothing is evaluated before the `?`, so `eat(read(s)?, move s)` and `Ok(use3(get(y)?, inout y))` are
  `type/try_position` (LG21). Any other operand of a
  non-value type (a borrow of a live local, a field, an index, a reference, a type holding one, an owned value passed
  to a borrowed parameter, whose temporary would be dropped at the end of the block instead of the statement, one
  passed to a parameter of another type such as `Vec<T>` to `[T]`, an argument of a builtin or a constructor) stays
  `type/try_position`. The operand must be
  a `Result` (`type/try_operand`), the function must return a `Result<U, E'>` (`type/try_return`), and the errors
  must be the same type, `E == E'` (`type/try_error_type`; there is no error conversion). Operands are evaluated left
  to right and the `?` sites of a statement are taken in that order: the statement and the rest of its block mean
  exactly `match e { Ok(v) => { <the statement with e? replaced by v>; <rest> } Err(err) => { return Err::<U, E>(err);
  } }` with fresh names, applied again to the next `?` of the statement inside the Ok arm (a bare `e?;` drops the
  value). So the proof checks the postconditions on the early-return path as for the hand-written `match`, and both
  backends compile the same `match`. The LLVM backend supports `?` for every `E` it lays out (LG12).
  ```
  fn quarter(x: i64) -> Result<i64>
    requires x >= 0
  {
    let h: i64 = half(x)?;
    let q: i64 = half(h)?;
    return Ok(q);
  }
  ```
- **Owned `String` errors (LG11 E2).** `E` may be an owned `String`. A `Result<T, String>` is owned like a `String`:
  `Err::<T, String>(s)` moves `s`, the `Err(e)` arm of a `match` moves the error into `e` (the matched local is used
  up), `?` moves it into the early return, and use after a move is `type/foreign_move`. In contracts `err_val(r)` is a
  `String` (`len(err_val(result))`). The LLVM backend (LG12) lays out `Result<T, String>` as `{ i1, T, { ptr, i64, i64 } }`
  with the native `String` buffer empty on Ok and after a move, and drops a live buffer on every path; it supports every value
  `T` (`i64`, `bool`, a value struct or enum, an `Option` of a value; LG13) for a local, parameter, result or
  temporary. In a runtime-checked `requires` and in a `cost` clause that is kept (`--no-verify`) it reads `is_ok`,
  `ok_val` (for `T` = `i64`, `bool`, LG15, or a struct, enum, `Option` or `Result` whose layout is not extended, read
  into its contract form, LG18) and `err_val` (a `String`, for example `len(err_val(r))`) of a parameter from the
  real storage, with the same result as the Rust backend (LG15; a recursive `T` or one holding an array cannot be a
  `Result` payload, `type/type_argument`); `ok_val` of a legacy-normalized payload (`Option<i64>`, `Result<i64>`) is
  read too (LG23); an operand that is not a parameter is `codegen/unsupported_type`, whose message names the clause
  (`runtime requires` or `kept cost clause`). On both backends a `Result<T, String>` inside a record, enum or
  another generic type is `type/foreign_owned_type` (as the error type of another `Result` it is
  `type/result_error_type`), and one in a host entry signature (no C ABI) is `type/entry_signature`. Records that
  hold a buffer (E3) and `T = String` on the Ok side stay rejected.
  ```
  fn need_pos(x: i64) -> Result<i64, String> ! alloc
    ensures !is_ok(result) ==> len(err_val(result)) == 12
  {
    if x > 0 { return Ok::<i64, String>(x); }
    return Err::<i64, String>(string_from("not positive"));
  }
  ```
- `alloc`, `copy`, indexing and stores work on `[T]` (`T: Element`) as on `[i64]`; the verifier knows that
  `copy(a)` has `len(a)` elements equal to `a`'s. Explicitly typed constructors may appear anywhere an expression may
  (`o = Some::<T>(v);`).
- **Contracts** may use abstract equality, guarded payload access (`is_some(o) ==> result == some_val(o)`) and
  `count` over abstract equality. `sum`/`max`/`min` need an `i64` body.
- Generic recursion only with a stable type-parameter vector: inside a recursive cycle every function has the same
  type parameters (same order and bounds) and every call in the cycle forwards them unchanged (section 6e).
  Recursive or buffer-field types cannot be type arguments.
- **Proof:** a generic definition is proved once, for an abstract `T`. A counterexample prints abstract values as `opaque#N`.
- **Code generation** specializes per concrete instance (`first::<i64>`, `first::<bool>` are separate functions).
  Generic functions are **not exported** (no `--rust-bindings` entry, no raw ABI symbol): expose instances through
  non-generic wrappers (`fn head_int(a: [i64]) -> i64 { return first::<i64>(a); }`, `examples/g3_wrapper_instances.pruv`).
- **Specialization limits:** at most 4096 function instances, 4096 type applications, type nesting depth 128 and 65536
  type nodes; beyond that `codegen/specialization_limit` (no partial output).
- **New error codes:** `generic_syntax` (malformed `<..>`/`::<..>`), `type_parameter` (unknown, duplicate or misused
  parameter), `type_arity` (wrong number of type arguments), `type_argument` (inadmissible type argument),
  `generic_operation` (operation not allowed on an abstract `T`), `generic_bound` (`[T]` without `T: Element`, or a
  non-`Element` argument for an `Element` parameter), `generic_main` (`main` may not be generic), and
  `specialization_limit` (above).

## 6d. Calling Rust and standard collections (G6)
Full contract: `docs/G6_SPEC.md` (§10–§13 are the implemented decisions). Examples: `examples/g6_*.pruv`.
```
trusted rust fn rust_min(a: i64, b: i64) -> i64
  ensures result <= a && result <= b
  ensures result == a || result == b
  = "::std::cmp::min";

fn push_two(take v: Vec<i64>, x: i64) -> Vec<i64> ! alloc
  requires len(v) < 1000
  ensures len(result) == len(v) + 2 && result[len(v)] == x
{
  let mut w: Vec<i64> = vec_push::<i64>(move v, x);
  w = vec_push::<i64>(move w, x);
  return move w;
}
```
- **Trust.** A `trusted rust fn` has no body; it names a Rust function by absolute path (`::std::...` or a crate given
  with `--rust-extern NAME=PATH`). The prover checks that callers satisfy its `requires` and then **assumes** its
  `ensures`; the Rust code itself is not proved. A wrong contract can make wrong code "verify", so the Rust backend lists the contracts in
  `<out>.foreign.json` (the LLVM backend does not write this file yet). Parameters and results admit
  integers, bools, R-6p-18 value tuples, and Option/Result of i64 or bool; results also admit `Option<f64>` and
  `Result<f64>` (R-6z1-7f), while an `Option<f64>` parameter and an `Option<Option<f64>>` result are
  `type/foreign_signature`. Parameters also admit read-only
  `[i64]`, `[u8]`, `[u16]`, `[bool]` and `str`. Results also admit unit and the R-6d-1 owned types.
  Each declaration has at least one `ensures` clause (`ensures true` is allowed).
- R-6d-1 **Owned results.** A trusted function may return `String`, `Vec<i64>` or `Vec<String>` with
  `! alloc`. The result moves into Pruv. LLVM descriptor results retain the Rust allocation and capacity under R-6p-18. Its `ensures` may use `len(result)`; `result[i]`
  is allowed for `String` and `Vec<i64>`. A result longer than 2^40 is a run-time representation failure
  (section 7, length bound). A trusted `Vec<String>` result requires the Rust backend and the same
  length limit applies to each returned String. On the Rust backend, a trusted function can also return
  `Option<H>` or `Vec<H>` for a declared host record `H` (R-6d-4). `Vec<H>` requires `! alloc` and has the
  same length bound. The Rust backend also accepts a trusted `Option<[u8]>` result with `! alloc`.
  The `Some` payload has the same length bound, checked even with foreign checks off.
  The Rust function transfers the native result to its caller.
  Other result types outside the trusted signature, such as `[i64]`, are `type/foreign_signature`.
  A drop guard reports a panic while the foreign call unwinds. The LLVM adapter catches the unwind and exits 101. Tests:
  [accept](tests/spec/r6d_1_owned_results.pruv), [reject](tests/spec/r6d_1_array_result.pruv),
  [accept Vec<String>](tests/spec/r6d_1_vec_string_result.pruv),
  [reject element indexing](tests/spec/r6d_1_vec_string_index.pruv),
  [reject use after move](tests/spec/r6d_1_vec_string_moved.pruv).
- R-6d-2 **Proved vector reads.** In a verified build with `--foreign-checks requires` or `off`, the Rust backend
  emits `vec_get::<T>(v, i)` as `(unsafe { *(<v>).get_unchecked((<i>) as usize) })` after proving its bounds
  precondition, provided the program declares no user `trusted rust fn` (whose unchecked `ensures` a bound proof
  could rest on). A field operand reads the field directly, without a clone. With `--no-verify`,
  `--foreign-checks all` or a user `trusted rust fn`, Rust uses the checked catalog helper. The inlined read is
  still listed in `.foreign.json` and `--trust-report` as a `vec_get` use. This rule does not change LLVM lowering.
  PERF-14 S1: under the same conditions, and also without `--trust-callers` (host values then reach the body unchecked)
  and without manifest `raw_entries`, the Rust source catalog helpers drop the precondition checks that are pure
  range obligations proved at every call site: the `len + k <= 2^40` / `len < 2^40` growth bounds of `vec_push`,
  `map_insert`, `string_from`, `string_push_str`, `string_push_char`, `string_prepend_char`, `string_push_int(_pad)`, `string_push_uint`,
  `string_push_f64` and `str_into_string`, and the Unicode scalar check of `string_push_char` / `string_prepend_char`
  (whose conversion is already unchecked). Kept: representation checks (`repr(..)`, capacity, truncate boundary),
  index guards, the non-negative pad operand, file / process / network resource preconditions, the checked char
  conversion of `off`, every check of user `foreign` / `trusted` functions, and the helpers the LLVM backend's Rust
  shims copy (they keep every check). The condition also trusts `trusted rust struct` impls (R-6d-4), so it does not
  mean every line of the program is proved. Tests: [proved](tests/spec/p14_s1_push_char_proved.pruv),
  kept under [--no-verify](tests/spec/p14_s1_push_char_no_verify.pruv), [all](tests/spec/p14_s1_push_char_all.pruv),
  [--trust-callers](tests/spec/p14_s1_push_char_trust_callers.pruv), [a trusted fn](tests/spec/p14_s1_push_char_trusted.pruv), [raw_entries](tests/spec/p14_s1_push_char_raw.pruv).
  PERF-16b: under the same PERF-14 S1 conditions, the LLVM native `string_push_char` and `string_prepend_char`
  paths may omit the proved `len(s) + 4 <= 2^40` check for a typed `char`. The argument already represents a
  Unicode scalar. Dynamic integer and byte arguments retain their checks. Buffer capacity, allocation and
  representation checks, as well as catalog shim checks, are unchanged.
  Under the same conditions `vec_push::<T>(vec_new::<T>(), x)` is emitted as `::std::vec![x]` (one element at
  exact capacity, no length check, since an empty vector meets `len(v) < 2^40`); both uses stay listed.
  VEC-PUSH-1: under the same conditions `w = vec_push::<T>(move w, x)` on a local `w` is emitted as `w.push(x);`
  (`push_back` on a `VecDeque`), like R-6e-4's field place: the vector is not moved through the by-value helper and
  back, and the `len(w) < 2^40` check is dropped because the verifier proved that requires at the call. The use stays
  listed. Likewise `s = string_push_str(move s, t)` on the same place is `s.push_str(t);` (PERFRM4-E2's proof of
  `len(s) + len(t) <= 2^40`) instead of `{ let mut pruv_s = s; pruv_s.push_str(t); pruv_s }`. Otherwise Rust keeps the
  helper, which checks as the foreign-checks mode says. Test: [local in-place push](tests/spec/vecpush1_local_in_place.pruv).
  View-list `vec_push`, `vec_get`, `vec_pop`, `vec_join` and `vec_reserve` (R-6g9-10/11) follow R-6g9-11 instead
  (checked exactly when unverified; `vec_reserve` since L-gaps 13, LG12-RS).
- R-6d-3 **String places as `str` arguments (LG1 G2).** A `String` local, parameter or field path (`s`,
  `item.title`, `st.a.b`) may be passed directly to a `str` parameter of a user `trusted rust fn`. The argument is
  lent for the call with no copy (Rust `s.as_str()`, LLVM the String's pointer and length); the prover sees the
  same text value. Any other `String` expression (a call result such as `string_from(..)`, a moved binding)
  keeps the existing rule: `type/type_mismatch` or the ownership error. Catalog `str` parameters are unchanged.
  Tests: [accept](tests/spec/r6d_3_string_place_str.pruv), [reject non-place](tests/spec/r6d_3_string_call_str.pruv),
  [runtime both backends](tests/runtime/lg1_g2_string_str.pruv). Also tested: a moved
  [binding](tests/must_reject/lg1_2_b4_moved_binding.pruv), [struct](tests/must_reject/lg1_2_b4_moved_field.pruv)
  or [field](tests/must_reject/lg1_2_b4_moved_field_part.pruv) is rejected; the contract sees the lent text
  ([runtime](tests/runtime/lg1_2_g2_contract.pruv), [wrong claim](tests/must_reject/lg1_2_g2_contract_wrong.pruv),
  [unproved requires](tests/must_reject/lg1_2_g2_requires_field.pruv)); String fields of an `inout` struct are
  lent on both backends (an `inout` String parameter is R-6g-14) ([runtime](tests/runtime/lg1_2_b5_inout_str.pruv)).
- R-6d-3b **String places as Pruv `str` arguments (SD-LANG 1, 2026-11-30).** The R-6d-3 lending also applies to a
  `str` parameter of a Pruv function: a `String` local, parameter or field path, or a field path of a borrowed
  `Vec<S>` element (`vec_get::<S>(v, i).f`, R-6e-3), is lent for the call with no copy (Rust `s.as_str()` /
  `(&v[i].f).as_str()`, the hand `&turn.prompt` deref; LLVM the String's data and length). The callee's `str`
  parameter is the same text value for the prover, so its `requires` is checked and its `ensures` instantiated on
  that value; the element index of a `vec_get` argument keeps its range obligation. A call that also has an `inout`
  argument follows R-6d-3c; any
  other `String` expression (a call result, a moved binding) is rejected as in R-6d-3.
  Tests: [accept](tests/spec/r6d_3b_string_place_pruv_str.pruv), [reject non-place](tests/spec/r6d_3b_string_call_pruv_str.pruv),
  [runtime both backends](tests/runtime/sdlang_1_string_str.pruv); also rejected: a wrong claim about the lent text
  ([ensures](tests/must_reject/sdlang_1_contract_wrong.pruv)), an unproved callee requires
  ([requires](tests/must_reject/sdlang_1_requires.pruv)), a [moved binding](tests/must_reject/sdlang_1_moved.pruv),
  an [inout argument in the same call](tests/must_reject/sdlang_1_inout_same_call.pruv) and an unproved
  [element index](tests/must_reject/sdlang_1_vec_elem_bounds.pruv).
- R-6d-3c **String places lent next to `inout` arguments (SD-LANG-5, 2026-12-01).** A call with `inout` arguments
  also lends a `String` place (a local, parameter or field path, or `vec_get::<S>(v, i).f`) to a `str` parameter,
  like Rust `begin(&mut col, &turn.prompt)`. The lent place must not overlap any `inout` place of the same call
  (`type/inout_alias`, the R-6d-1 rule: one is a prefix of the other, or both name the same Vec), so the lent text is
  never a place the call changes; disjoint fields of one struct (`begin(inout p.col, p.prompt)`) are allowed. The
  prover sees the text value at the call (R-6d-3b). Code: Rust `begin(&mut col, t.prompt.as_str())`; LLVM passes
  the String's data and length. Tests: [accept](tests/spec/r6d_3c_string_inout_call.pruv),
  [reject an overlapping place](tests/spec/r6d_3b_string_other_inout.pruv),
  [runtime both backends](tests/runtime/sdl5_rt_string_inout.pruv); also rejected: the
  [same struct](tests/must_reject/sdlang_1_inout_same_call.pruv), an element of the
  [inout Vec](tests/must_reject/sdl5_string_inout_vec_alias.pruv) and a
  [wrong ensures](tests/must_reject/sdl5_string_inout_wrong.pruv).
- R-6d-3d **String places are `str` views (GAPFIX-14a S1, 2026-12-08).** A *String place* is a `String` local or
  parameter, a field path of a local, parameter or `ref S` local, or a field path of `vec_get::<S>(v, i)` with `v` a
  place. Besides a user `str` parameter (R-6d-3..3c), a String place is read in place, with no copy, as the source
  of `string_from` (hand `String::from(&r.name)` / `r.name.clone()`) and of `string_push_str` (hand
  `out.push_str(&r.name)`), as the source of a `str` `subview` (hand `&d.name[lo..hi]`), as the value of
  `let x: ref str = P` (hand `let x: &str = &v[i].name;`), as the pushed value of `vec_push::<ref str>(inout l, P)`
  (hand `parts.push(&turn.text)`), as the separator of `vec_join::<ref str>` (hand `parts.join(&sep[..])`) and as
  the inserted key of a borrowed-key table (R-6g9-22, hand `seen.insert(evs[i].key.as_str())`). A stored view (`let`, list push, key insert) borrows the place's real root,
  shared, while the view is live (R-6g-11, R-6g9-4): through a `ref S` local that is the place the local borrows,
  not the local, and for a `vec_get` element field it is the root of `v`. Moving, assigning, regrowing or passing
  the root `inout` while the view is live is `type/borrow_conflict`; reading a moved place is `type/foreign_move`
  (`q.a = string_push_str(move q.a, q.a)`); a `String` call result is not a place (`type/type_mismatch`). The
  immediate-call overlap rule of R-6d-3c is unchanged (the root is not frozen for a call argument). The verifier
  reads the String's text value. Code: Rust `&r.name` / `.as_str()` (unchecked element access under R-6d-2); LLVM the
  `{ data, len }` of the String's `{ data, len, cap }`, never freed. Tests:
  [append accept](tests/spec/g14a_s1_push_field.pruv), [subview accept](tests/spec/g14a_s1_subview_field.pruv),
  [element field, Vec grown](tests/spec/g14a_s1_elem_field_push_live.pruv),
  [through a `ref S` local, root grown](tests/spec/g14a_s1_ref_root_write_live.pruv),
  [owner moved](tests/spec/g14a_s1_moved_owner_live.pruv), [owner passed inout](tests/spec/g14a_s1_inout_owner_live.pruv),
  [call result](tests/spec/g14a_s1_call_result.pruv), [runtime, every position, both backends](tests/runtime/g14a_1_string_place_lend.pruv),
  [field keys through a `ref S` local](tests/runtime/g14a_0_field_keys.pruv); also rejected: a
  [field write while live](tests/must_reject/g14a_mr1_field_view_write_live.pruv), an
  [element field view while the Vec grows](tests/must_reject/g14a_mr2_elem_field_view_push_live.pruv) and a
  [moved field read by its own append](tests/must_reject/g14a_mr3_push_self_field.pruv). Other view positions (such as an
  `Option<ref str>` payload) still ask for a `str` (`type/type_mismatch`, [Option payload](tests/spec/g14a_s1_option_payload.pruv)); a `take` String parameter is
  read as `&a` ([runtime](tests/runtime/g14a_1c_audit_views.pruv)), also when pushed to a `Vec<ref str>` (hand `l.push(&t)`,
  [runtime](tests/runtime/g14a_2d_audit2.pruv)).
- R-6d-4 **Host records (LG1-2 G3).** A top-level item `trusted rust struct Name { f: T, .. } = "::crate::Path";`
  may be prefixed with `pub` to expose the host type in a public signature (including a read-only `ref Name` parameter). It
  declares a record whose Rust type is owned by a `--rust-extern` crate (or `::std`, as for fn paths). Field types are limited to `bool`,
  `i8`..`i64`, `u8`..`u64`, `f64` (P18a-2), `Option<f64>` (P18a-3, R-6z1-7), `String` and `Vec<i64>`; type parameters and invariants are rejected
  (`type/foreign_signature`); the path follows the `trusted rust fn` path rules (`type/foreign_path`). Inside Pruv
  the record is an ordinary struct value for construction, field reads and proofs. The Rust backend emits
  `use ::crate::Path as Name;` and no struct item, so the host type must have the same `pub` fields and derive
  `Clone`, `Debug` and `PartialEq` (these impls are trusted, like the fn body). A user `trusted rust fn` may take a
  parameter of a host record type: without `take` the record is lent as `&Name` (no copy); with `take` it is moved
  (`move s` at the call) and its `ensures` may not read the parameter (`type/foreign_signature`). A host record is
  never `Copy` or `Eq` in Rust, also with scalar fields only, and a struct holding one derives only `Clone, Debug`. Requires and
  ensures may read the record's fields. The LLVM backend rejects a program with a host record
  (`codegen/unsupported_type`, "a trusted rust struct (R-6d-4) needs the Rust backend"). Tests:
  [accept](tests/spec/r6d_4_accept.pruv), [scalar fields, runtime, Rust](tests/runtime/lg1_2_g3_scalar.pruv), [LLVM reject](tests/spec/r6d_4_llvm.pruv),
  [field type](tests/spec/r6d_4_field.pruv), [pointer-width field](tests/spec/r6d_4_usize.pruv), [generic](tests/spec/r6d_4_generic.pruv),
  [take with ensures](tests/spec/r6d_4_take_ensures.pruv), [crate not supplied](tests/spec/r6d_4_no_crate.pruv),
  [runtime, Rust](tests/runtime/lg1_2_g3_host.pruv).
- **Collections.** `Vec<T>`, `HashMap<K, V>` (`K` is `i64`, `bool` or `String` under R-6e-5),
  `HashSet<K>` (`K` is `i64` or `String`, R-6e-27; LLVM fields support `String` keys) and `String` hold values. Collections cannot be stored in `Option`, `Result` or arrays, except an owned `String` as the
  error of a `Result<T, String>` (LG11 E2). R-6e-1, R-6e-3 and R-6e-6
  describe collection fields and the permitted nesting. Operations (`vec_*` and `map_*` take explicit type arguments, `string_*` and `len` take none): `vec_new`, `vec_push`,
  `vec_get`, `map_new`, `map_insert`, `map_get` (returns `Option<V>`), `string_new`, `string_push_str`, `string_push_char`, `string_byte`,
  `string_to_str` (copies into a `str`), `string_into_str` (consumes the `String`; no copy, R-6e-23), `string_from` (copies a `str` into a new `String`), `str_into_string` (consumes an owned `str`; no copy, R-6e-23b), `vec_clear`, `string_eq`, and `len`.
  Allocating operations need `! alloc`. Byte reads `s[i]` on `String` work in code and contracts (R-6p-5e).
  In contracts only: `v[i]` on `Vec`,
  `map_lookup::<K, V>(m, k)` and `map_updated::<K, V>(after, before, k, v)` (the whole new map: k set, size, others kept).
  A map whose values grow in a loop (counters, histograms) needs either a saturating update (`if c < LIMIT { c + 1 }`)
  (preferred) or an invariant bounding every value (quantifying over all keys is expensive and may time out); an
  invariant about only the queried key cannot bound the others, so `count + 1` is then not provably free of overflow.
- **Ownership.** A collection has one owner. An unmarked collection parameter is borrowed for the call (read only, cannot
  be moved, returned or aliased). `take` parameters and locals own their collection. Pass ownership with `move x`
  (into a `take` argument, a `let`, an assignment, a `return` or a field initializer under section 6e); after
  that `x` is dead until reassigned. A binding
  moved on only some paths cannot be used after the join; a loop must leave every outer owner alive at the end of each
  iteration. Collections are freed automatically. `ensures` may mention a consumed parameter: it means the value at entry.
- **Run-time boundary checks** (`--foreign-checks`): `requires` (default) checks foreign and catalog preconditions at
  run time, subject to R-6d-2; `all` also checks their postconditions (snapshots; slower, repeated appends become quadratic; on the LLVM backend
  the bytes copied by `string_to_str` are not re-compared; a native `Vec<S>` push of the LLVM backend checks the
  `len(v) < 2^40` precondition and charges the contract budget as the shim does, but does not re-check the shim's
  postconditions, because the push is compiled code and not a foreign implementation); `off` skips
  both (only with verification). Failures exit 101 with `pruv: foreign requires violated:`, `pruv: foreign ensures
  violated:`, `pruv: foreign contract undefined:` or `pruv: foreign panic:`.
- **Build.** The Rust backend supports all of the above. The LLVM backend supports collections of `i64`/`bool` and trusted
  functions over integers/`bool`/value tuples/arrays/`[u16]`/`str` returning integers, `bool`, value tuples, `()`,
  `String` or `Vec<i64>` (R-6d-1, R-6p-18), built by compiling the generated bindings
  (which then contain the Rust shim) with rustc together with the object; the Rust compiler's `--emit exe|obj` rejects such
  programs with `codegen/foreign_target`, and a `--no-verify` LLVM build cannot check a `requires` that uses `v[i]`, `s[i]`,
  `map_lookup` or `map_updated` (`codegen/unsupported_type`). Collection-bearing functions are internal except
  for the Rust entry results of section 6f, the Rust owned read / `take` / result positions of R-6p-8, and the LLVM root host entries of R-6p-12 (scalar `Vec`),
  R-6p-13 (`String`), R-6p-14 (`Vec<S>` of records), R-6p-15 (first inout state with owned fields), R-6p-16 (owned enum payloads), and R-6p-17 (owned tuple components).
- **New error codes:** `foreign_syntax`, `foreign_path`, `foreign_signature`, `foreign_owned_type`, `foreign_move`,
  `foreign_borrow`, `foreign_loop_move`, `foreign_contract`, `foreign_export`, `foreign_target`.

### Opaque foreign resources (Rust backend)

```
trusted rust type Connection = "::pruv_sqlite::Connection";
trusted rust type Statement = "::pruv_sqlite::Statement";
trusted rust type Rows = "::pruv_sqlite::Rows";
trusted rust type Row = "::pruv_sqlite::Row";
trusted rust fn open_read(path: str) -> Option<Connection> ! fs ensures true = "::pruv_sqlite::open_read";
trusted rust fn prepare(db: Connection, sql: str) -> Option<Statement> from(db) ! fs ensures true = "::pruv_sqlite::prepare";
trusted rust fn query(inout q: Statement) -> Rows from(q) ! fs ensures true = "::pruv_sqlite::query";
trusted rust fn step(inout rows: Rows) -> Option<Row> from(rows) ! fs ensures true = "::pruv_sqlite::step";
trusted rust fn at_end(inout rows: Rows) -> bool ! fs ensures true = "::pruv_sqlite::at_end";
trusted rust fn release_row(take row: Row) -> () ensures true = "::pruv_sqlite::release_row";
trusted rust fn text(row: Row, col: i64) -> Option<ref str> from(row)
  requires 0 <= col ensures true = "::pruv_sqlite::text";
trusted rust fn finish(take rows: Rows) -> () ! fs ensures true = "::pruv_sqlite::finish";
trusted rust fn finalize(take q: Statement) -> () ! fs ensures true = "::pruv_sqlite::finalize";
trusted rust fn close(take db: Connection) -> bool ! fs ensures true = "::pruv_sqlite::close";
```

A `trusted rust type` names a crate type without exposing fields or constructors. A direct binding owns
one resource. Borrow by default, mutate with `inout`, transfer with `take` and `move`. Every owner must
be consumed on all paths. No copies, comparisons or storage in aggregates. The direct fallible
constructor below is the only permitted generic use of a handle.
The observer's scalar result is fresh subject to its trusted postconditions. Bind it before using
it in a proof. No equality or purity fact about two successive observations is assumed.

A trusted result `H from(p)` owns a scoped resource borrowing one handle parameter. Bind it directly
to a local and consume it before releasing its parent. A mutable loan excludes other uses of the
parent. A fallible constructor returns `Option<H> from(p)`. Unpack it directly with
`let Some(q) = prepare(db, sql) else { return None; };`. The success arm owns a mutable handle
with the same loan and consumption rules as a direct binding. The failure arm has no such loan
or duty. A fallible standalone constructor works the same way without a parent loan. Its result
may also be forwarded directly by an entry consisting solely of a return of the constructor call.
No other storage or transfer of a handle option is allowed. A trusted `ref str from(p)`
or `Option<ref str> from(p)` borrows the handle until the view's last use. Crate adapters
must respect the indicated Rust lifetimes. SQLite file operations, including cursor advancement and
close, declare `fs` (§6h). Reading the current row in memory has no file effect. The adapter opens
read-only. The proof does not assume database contents. A required step yields `Some(row)` or
`None` on an error or premature end. Release the row before advancing. The final `at_end` advances
once and accepts only a clean end. The integer and text observers return `None` on a type or
conversion error. Check `kind` to distinguish null, integer, real, text and blob (0 through 4)
from an invalid column or malformed UTF-8 (-1).
A scoped type has a single Rust lifetime parameter. It cannot also be a standalone result.
Scoped locals cannot be reassigned, returned, aliased or moved into another local. Their terminal
consumer takes ownership and returns a non-handle value. Use a new binding to replace a handle.
See the [SQLite example](tests/iod/request.pruv) and [acceptance and rejection tests](tests/iod/check.py).

For Node-API, forwarding a standalone constructor returns a promise of a handle by default. A
`None` result rejects the promise without creating a class instance. An entry may also return a
standalone handle directly or accept one as its first parameter (borrow or take). The Rust type
must be `Send + 'static`. See R-7-9 for synchronous `fs` exports. All asynchronous consuming and
borrowing entries of one handle type share a submission queue per Node thread. A take removes the value
before calling the checked entry. Later tasks on that JS object reject, including a second close.
The class owns the Rust value until a take or garbage collection. A scoped handle cannot cross
the Node boundary.

### Raw DEFLATE and local time (Rust backend)

[pruv_host](bridge/host/src/lib.rs) provides raw DEFLATE and local time operations. Register the crate with
`--rust-extern pruv_host=PATH` and link it into the Rust host.

```pruv
trusted rust fn inflate_raw(data: [u8], cap: i64) -> Option<[u8]> ! alloc
  ensures is_some(result) ==> len(some_val(result)) <= cap
  = "::pruv_host::inflate_raw";
trusted rust fn local_offset_minutes(epoch_ms: i64) -> i64 ! fs, alloc
  ensures -1440 <= result && result <= 1440
  = "::pruv_host::local_offset_minutes";
trusted rust type LocalZone = "::pruv_host::LocalZone";
trusted rust fn local_zone() -> LocalZone ! fs, alloc ensures true = "::pruv_host::local_zone";
trusted rust fn release_zone(take zone: LocalZone) -> () ensures true = "::pruv_host::release_zone";
trusted rust fn offset_minutes(zone: LocalZone, epoch_ms: i64) -> i64
  ensures -1440 <= result && result <= 1440
  = "::pruv_host::offset_minutes";
```

- `inflate_raw` borrows compressed bytes and moves an `Option<Vec<u8>>` into Pruv. A negative or
  unrepresentable byte cap, malformed stream or output exceeding the cap gives `None`. A valid empty
  stream fits a zero cap. Choose a memory budget independently of the claimed ZIP size. Decoding stops
  at the end of the first raw stream. ZIP metadata, trailing bytes and CRC validation belong to the caller.
- `local_offset_minutes` returns UTC minus local time at the given Unix millisecond, in whole minutes
  truncated toward zero, like JavaScript's `Date.getTimezoneOffset()` (New York winter +300, Seoul −540).
  It uses the IANA name in `TZ` (also accepting `:`, `posix/` and `right/` prefixes)
  or the system zone identified on first use with `TZ` unset. Zone lookup
  can read system files (§6h) and allocate, hence `fs, alloc`. Only the system zone identity is cached.
  Each instant uses its own transition rules. An unknown zone or failed lookup falls back to UTC.
  Results depend on the timezone database version, which can differ from Node's.
- For a batch, call `local_zone()` once and pass the borrowed handle to
  `offset_minutes(zone, epoch_ms)` for each timestamp. The handle captures the zone identity
  (including the UTC fallback) and uses the rules for each instant, even across daylight saving
  transitions. Consume the handle with `release_zone(move zone)` on every exit. Later changes to
  `TZ` apply to new handles and to `local_offset_minutes`.
  See the [declarations](tests/iod/host.pruv) and [runtime comparison](tests/iod/host.py).

## 6e. Recursion, recursive types and buffer fields (G9)
Full contract: `docs/G9_SPEC.md` (§10–§14 are the implemented decisions). Examples: `examples/g9_*.pruv`.
```
enum Tree { Empty, Node(value: i64, left: Tree, right: Tree) }
struct Packet { bytes: [u8], label: str }

fn tree_count(t: Tree) -> i64
  requires size(t) <= 1000
  ensures result >= 0 && result <= size(t)
  decreases size(t)
{
  match t {
    Tree::Empty => { return 0; }
    Tree::Node(v, l, r) => { return 1 + tree_count(l) + tree_count(r); }
  }
}
```
- **Recursion and `decreases`.** Functions may call themselves or each other, in any order. Every function in a
  recursive cycle needs exactly one `decreases e` after its `requires`/`ensures`. `e` is a mathematical integer built
  from parameters, constants and contract operations. The verifier proves `e >= 0` at entry and, at every call inside
  the cycle, that the callee's `e` on the actual arguments is `>= 0` and smaller than the caller's entry value
  (`verify` errors `recursive_nonneg`, `recursive_decrease`). Only then is the callee's `ensures` assumed, so it works
  as an induction hypothesis. One scalar measure; for mutual phases use e.g. `2 * n + 1` versus `2 * n`.
- **Recursive types.** Non-generic structs/enums may refer to each other directly through fields, e.g. a list as
  `struct Node { value: i64, next: Link }` with `enum Link { End, More(node: Node) }`. Every type must have a finite
  value (`struct Bad { next: Bad }` is rejected). The compiler adds the boxing; you never write `Box`. Recursion must
  be a direct field or an R-6e-20 vector edge. It cannot be hidden in `Option`, `Result`, arrays or arbitrary generic arguments.
  An internal tree boxes each direct recursive child. A vector edge already has finite size through the
  vector descriptor. Neither representation defines a recursive host ABI: an entry with either form
  is rejected with `type/entry_signature`. A cycle without a finite value is `type/recursive_type` even internally.
- **`size(x)`** (contracts only, non-generic struct/enum values): the number of struct/enum constructors in the value,
  counting only active payloads; scalars, arrays and strings count 0 (use `len` for those). Every direct child is
  smaller than its parent, so `decreases size(t)` works for tree walks. Bound it (`requires size(t) <= 1000`) when
  you add up per-node values.
- **Buffer fields.** `[i64]`, `[u8]`, `[bool]` and `str` may be fields of non-generic structs and payloads. Initialize
  or replace them with a fresh buffer (`alloc`, a literal string) or `copy(view)`; return a field buffer with `copy`.
  `p.a[i] = v` writes one element of an array field in place, including through a nested path `p.s.a[i] = v`.
  The root `p` must be a `let mut` local or an `inout` struct parameter and the field type `[i64]`, `[u8]` or
  `[bool]` (`str` fields are `type/immutable_string`). The obligations and codes are those of `x[i] = v`
  (`verify/index_oob`, `verify/elem_range` for `[u8]`); the length and the other fields are unchanged. With a
  proved index both backends write without a runtime check; `--no-verify` keeps the bounds and byte guards.
- R-6e-1 **Owned collection fields.** Non-generic structs and enum payloads may have scalar vector fields
  (including `Vec<i64>`, `Vec<bool>` and `Vec<u32>`) and `String` fields. A non-recursive enum
  may also hold a vector of R-6e-3 owned aggregates in a variant. Other collection fields are `type/foreign_owned_type` except as provided in
  R-6e-3, R-6e-5 and R-6e-6. An enum with the field types allowed by R-6p-16 may also hold
  `Vec<S>` outside host entries, including in private enums with private record elements ([runtime example](tests/spec/r6p_16_local_vec.pruv)). Generic structs and enums cannot have collection fields.
  These aggregates are extended types and follow the buffer-field rules for copying and type positions.
  An owned collection field initializer or replacement (`p.f = e` for a `let mut` local `p`) requires a call
  result or `move x` of an owned collection local or `take` parameter. The move consumes `x`. A plain binding,
  borrowed parameter or field read in the owning position gives the same diagnostic as using that expression
  to initialize a collection local.
  A read `r.f` on a struct parameter, local or match binding is a borrowed view. It may be passed to an
  unmarked collection parameter, including the catalog operations `len`, `vec_get`, `string_byte` and
  `string_to_str`. It is never moved implicitly. Contracts support `len(r.f)` and `r.f[i]` using the same
  buffer model as for collection locals. The verifier models field construction, replacement and reads with
  that model, including `vec_get` preconditions and postconditions and loop invariants on `len(r.f)`.
  Rust uses `::std::vec::Vec<i64>`, `::std::vec::Vec<bool>` and `::std::string::String` for these fields.
  The aggregate derives `Clone` without `Copy`, and struct parameters remain borrowed (`&Rec` for `Rec`).
  Initializers that move a binding or use a call result store it directly without cloning.
  LLVM keeps a `Vec<i64>` or `Vec<bool>` field as a native vector (R-6e-21) and a `String` field as a native
  byte buffer (R-6p-13), dropped with the aggregate.
- R-6e-2 **Moving a field into its replacement.** This rule permits `move p.f` as a direct `take` argument
  of a call whose result is assigned back to the same field, as in
  `p.f = vec_push::<i64>(move p.f, 5);`. The receiver `p` must be a `let mut` local, a struct `inout` parameter (R-6g-2) or
  the `Some` binder of R-6e-4, and `f` an owned collection field. Apart from the assignment target and the move, `p` may not occur anywhere in the
  statement. R-6e-16 also permits moving a field out and restoring it in the next statement.
  The callee takes the old field value and the assignment stores its result.
  Rust passes it with `::std::mem::take(&mut p.f)` without cloning. An active
  match borrow of `p` still makes the assignment `type/recursive_borrow`.
- R-6e-3 **Collections of owned aggregates.** For internal vectors and map values an owned aggregate is a
  non-generic, non-recursive struct or enum whose fields are scalars, plain value types, R-6e-1 owned fields or
  `[u8]`, `[u16]` or `[i64]` buffer fields. Enum payloads must own their storage. R-6e-20 separately covers
  recursive vector edges. The enum extension applies to vector elements and map values. R-6e-13 and R-6e-13a also admit these enum values. Entry signatures and
  deque elements keep their existing type restrictions. A buffer
  field keeps the §6e buffer rules (a fresh buffer or `copy(view)` to build it, reads by index and `len`, no
  element store) and is `Vec<u8>`, `Vec<u16>` or `Vec<i64>` in Rust, so session bytes stay bytes and are not
  widened to `Vec<i64>`. The owner may be a child or package module (4.4w-VD, L-gaps 13: a JSON document of
  `source: [u8]` and `tape: [i64]` is a `Vec` element; on LLVM the element drop of R-6e-22 frees both buffers).
  `[bool]` and `str` fields still do not make an owned aggregate (`type/foreign_owned_type`): L-gaps 13 widened
  the field set only by the integer buffers a parsed document needs. In particular a read `Vec<S>` entry
  does not implicitly convert an element's `str` field to an owned `String` or extend a view lifetime.
  R-6p-21 (GAPFIX-3) admits an owned aggregate that holds a `Vec` of another owned aggregate (`Vec<Shelf>` where `Shelf`
  has `Vec<Record>` and `Record` has `Vec<i64>`) as a vector element and entry parameter on both backends; it no longer is `type/foreign_owned_type`
  ([accept](tests/spec/r6e_3_nested_payload.pruv), [`[bool]` field reject](tests/spec/r6e_3_reject_bool_buffer_field.pruv)).
  For an owned enum `E`, `match vec_get::<E>(v, i)` borrows the element and its payloads until the arm ends.
  Rust matches a reference to the vector slot. A statement match on the `Some(slot)` binder of `vec_at_mut` or
  `map_get_mut` can replace the whole element with `*slot = E::Many(move items);` in an arm binding only
  integer or boolean copies, or after the inner match. Each scalar vector field, in any position of a variant,
  is lent as a separate `inout` vector for that arm. Integer and boolean siblings remain copies. Element stores and `items = vec_push::<u32>(move items, x);` update the
  vector in place. The slot stays inaccessible while its vector is lent (`type/recursive_borrow`).
  The verifier restores each lent field in declaration order, preserving other fields, before writing
  the slot back, including on return. A [shared lookup](tests/spec/bm25g_shared.pruv) never lends mutable fields.
  Tests: [postings](tests/spec/bm25c.pruv), [map](tests/spec/bm25c_map.pruv), [write-back](tests/spec/bm25c_proof.pruv),
  [stale length](tests/spec/bm25c_stale.pruv), [generic](tests/spec/bm25c_generic.pruv),
  [recursive](tests/spec/bm25c_recursive.pruv), [view](tests/spec/bm25c_view.pruv),
  [alias](tests/spec/bm25c_alias.pruv), [slot in use](tests/spec/bm25c_reborrow.pruv).
  A `vec_get::<S>(v, i).f` read of a collection or buffer field borrows it (Rust `&v[i].f`), and
  `vec_get::<S>(v, i)` or a field path of it is also a read-only call argument (borrowed in place, Rust `&v[i]` or
  `&(*v.get_unchecked(i)).f`; the R-6e-20 argument rule). In an unverified build, a range check that fails in a
  later argument of the same call also drops an owned value already moved into an earlier `take` argument.
  An owned-aggregate element in a `Vec<S>` stays in place until the vector is dropped, replaced or cleared
  (`vec_clear`, R-6e-10). A `VecDeque<S>` also permits moving out its first element with `vec_pop_front` (R-6e-25).
  `vec_pop` is a view-list operation only. Per-element facts (L-gaps 15, 4.4y-PW): in a contract, `docs[k]` of a `Vec<S>` is the element, so a
  quantified predicate such as `forall k in 0..len(docs): p(docs[k])` is kept by `vec_push` (the new last element
  is the pushed value) and instantiated at a `vec_get::<S>(docs, k)` call argument, so a callee that requires
  `p(d)` accepts the borrowed element; without the quantified fact the call is `verify/call_requires`. Tests:
  [per-element predicate](tests/spec/lgaps15_vec_elem_pred.pruv),
  [fact missing](tests/spec/lgaps15_vec_elem_pred_lost.pruv). Tests:
  [Vec of a buffer struct](tests/runtime/lgaps13_vec_tape.pruv),
  [module element as argument](tests/runtime/g4_lgaps13_vec_doc/root.pruv),
  [nested field as argument, Rust](tests/runtime/lgaps13_vec_nested_field.pruv),
  [moved argument dropped on a later failure](tests/runtime/lgaps13_take_then_fail.pruv),
  [let copy rejected](tests/must_reject/lgaps13_vec_tape_copy_let.pruv),
  [owned argument rejected](tests/must_reject/lgaps13_vec_tape_copy_push.pruv),
  [`[bool]` field rejected](tests/must_reject/lgaps13_vec_bool_field.pruv), [map value](tests/spec/lgaps13_map_i64_buffer.pruv).
  `Vec<S>` and `HashMap<i64, S>` with an owned
  aggregate `S` are allowed wherever a collection type is allowed, including catalog type arguments. A state
  struct is a non-generic struct that may also have fields of these two types. Nesting stops there: an owned
  aggregate may hold such fields only as specified above and a state struct is not a payload (`type/foreign_owned_type`).
  A zero-sized struct (no fields, or only zero-sized struct fields) is not a `Vec` element or `HashMap`
  value either (`type/foreign_owned_type`), because the verifier bounds collection lengths by memory.
  `vec_push::<S>` and `map_insert::<i64, S>` move the element in without cloning. The element must be a
  constructor, a call result or `move y`; anything else is `type/foreign_move`. When `S` has owned fields,
  `vec_get::<S>(v, i)` is allowed only as the receiver of a field access (`vec_get::<S>(v, i).f`, Rust
  `v[i as usize].f`, or `get_unchecked` under R-6d-2), as a read-only call argument or as an enum match scrutinee (above), and `map_get::<i64, S>(m, k)` only as a direct `match`
  scrutinee whose `Some(r)` binds a borrowed view (Rust `match m.get(&k)`). Other uses of those reads are
  `type/foreign_owned_type`. A plain `S` keeps the copying reads.
- R-6e-4 **In-place map element update.** `map_get_mut::<K, V>(inout P, k)` is allowed only as the direct
  scrutinee of a `match` statement; elsewhere it is `type/foreign_contract`. `P` must be a `let mut` local,
  an `inout` parameter or a field path of either, of type `HashMap<K, V>` (`type/inout_argument`). `k` is
  evaluated once and may not mention the root of `P` (`type/inout_alias`). In the `Some(r)` arm `r` is an
  inout view of the element. The arm may read and assign its fields, use R-6e-2 on `r.f` and pass `inout r`.
  It may not return, move or store `r`. For a record element of a map or vector, `r = e` and `*r = e`
  replace the whole record and emit `*r = e;` in Rust; the right-hand side must be a constructor,
  call result or move of an owned binding (`type/foreign_move`) and may not mention `r` or the root
  of `P` (`type/recursive_borrow`). The root of `P` may not be mentioned in the arm
  (`type/recursive_borrow`), except through a field path disjoint from `P` (R-6e-8). A `break` or `continue` out of the arm is `type/loop_jump_map`; a `return` in it writes `r` back first (R-6e-24).
  The `None` arm is unrestricted. Rust emits `match P.get_mut(&k)` with one lookup. The verifier gives `r`
  the stored element when `k` is present and writes the final `r` back at arm exit. The `None` arm leaves `P`
  unchanged. When the R-6d-2 condition holds (verified build, foreign checks not `all`, no trusted Rust
  function), R-6e-2's `P.f = vec_push::<T>(move P.f, x)` emits `P.f.push(x);` without `mem::take`.
- R-6e-5 **Text-keyed maps.** `HashMap<String, V>` supports `i64`, `bool` and owned aggregate values
  wherever the corresponding `HashMap<i64, V>` is allowed. R-6p-23 adds `usize` values for String keys. Internal text-keyed maps also allow `u32` values
  and `Box<str>` keys (R-6e-29a). `map_get`, `map_get_mut`, `map_remove`, `map_take`
  and contract-only `map_lookup` borrow a key of type `str` or a read of a `String` binding or field.
  Rust passes the `&str` directly or uses `.as_str()` for a `String` read. A borrowed literal allocates
  no buffer. R-6g9-22 also permits tables with borrowed keys. Read-only iteration is specified by R-6e-13. `map_insert` takes an
  owned `String` from a call or `move`; a `str` value there is an argument type mismatch and a borrowed
  `String` read is `type/foreign_move`.
  A Rust state entry under R-6f-2 with the new collection fields may also borrow `String` parameters
  under the same length conditions as `str`.
  `String` and `Option<String>` values (LG16-F2, 2026-12-05) are allowed with `i64` or `String` keys (Rust
  `HashMap<K, String>` / `HashMap<K, Option<String>>`). `map_insert` takes an owned value; `map_get` on a `String` value
  is a borrowed `str` view (Rust `m.get(k).map(String::as_str)`, no copy) and on an `Option<String>` value a borrowed
  binder matched like a `ref_local` one; `map_remove` / `map_take` work as for other owned values. The verifier holds
  the value text like a struct `String` field, so contracts can state `map_contains(m, k)` and the value length
  ([accept](tests/spec/r6e_5_text_value.pruv), [wrong ensures](tests/spec/r6e_5_text_value_wrong.pruv),
  [value type](tests/spec/r6e_5_text_value_mismatch.pruv)). LLVM (LG-MAP-L3, 2026-12-05) keeps them in the native
  String-keyed table: `map_insert` moves the owned value buffer in (an overwrite frees the old one), `map_get` reads a
  borrowed `str` view of the stored bytes (UTF-8, no copy) and the map drop frees each value once
  ([runtime](tests/runtime/lgmapl3_text_value.pruv)); that view is only lowered as the scrutinee of a `match` on a
  named map (a variable or field), and any other `map_get` on a text-value map
  and an `i64`-keyed map with `String` values stay `codegen/unsupported_type`
  ([LLVM](tests/spec/r6e_5_text_value_llvm.pruv)).
  `[u8]` keys are `type/foreign_owned_type` or an argument type mismatch. The verifier uses an integer map index `strkey(n, a)`, where `n`
  is the byte length, `a` is the byte array and `strkey` is one uninterpreted function without axioms.
  LLVM (L-2): `HashMap<String, i64>` and `HashMap<String, bool>` are the native open-addressed hash table of R-6e-5a
  with byte units (hash over `len` bytes, equality a length compare then `memcmp`); `map_new`, `map_insert` (takes the moved
  key buffer; a key already present frees the new buffer), `map_get` (borrows a `str` or a `String` read), `len` and the
  map drop run natively with the Rust backend's output, and every allocation is freed
  ([runtime](tests/runtime/p17b_rt_text_i64.pruv), [accept](tests/spec/r6e_5_llvm.pruv)). `map_insert` checks
  `k in m || len(m) < 2^40` (not under `--foreign-checks off`) and, under `--foreign-checks all`, charges the contract budget `len(m) + len(result)` as the
  Rust shim does, without re-checking the shim's postconditions ([budget](tests/runtime/p17b_rt_text_budget.pruv)).
  Native tables also support removal and mutable access (R-6e-7), [iteration](tests/spec/r6e_13_llvm.pruv)
  and [taking an owned text value](tests/spec/bm25f_take.pruv) (R-6e-14).
  `map_contains(m, k) -> bool` (LG-16, 2026-12-05) is a read membership test on `HashMap<i64, V>` and
  `HashMap<String, V>`: it borrows the key like `map_get`, Rust prints `m.contains_key(k)`, and the verifier models it
  as "`map_get(m, k)` is `Some`", so the two always agree; it may also appear in contracts. LLVM (LG-MAP-L,
  2026-12-05) lowers it on the native String-keyed table as a lookup and on an i64-keyed map through the host
  `HashMap::contains_key` adapter, in bodies and in contracts (checked at run time under `--no-verify`), also for a
  record value map `HashMap<i64, R>` the LLVM backend boxes ([record](tests/runtime/lgmapl3_record_contains.pruv)).
  Entry `HashMap<String, V>` parameters and results run on LLVM for `V` = `i64`, `bool`, `String` (R-6f-17). Keys are `String` or `i64` only; another key type is `type/type_mismatch`.
  Tests: [accept](tests/spec/r6e_5_map_contains.pruv), [field keys](tests/spec/r6e_5_map_contains_field.pruv),
  [proof](tests/spec/r6e_5_map_contains_wrong.pruv), [key type](tests/spec/r6e_5_map_contains_key.pruv),
  [bool key](tests/spec/r6e_5_map_contains_bool_key.pruv), [LLVM](tests/spec/r6e_5_map_contains_llvm.pruv),
  [LLVM requires](tests/spec/r6e_5_map_contains_llvm_req.pruv),
  [runtime, both backends](tests/runtime/lgmapl_map_contains.pruv).
- R-6e-5a **`[u16]`-keyed maps (SD-LANG-31).** `HashMap<[u16], V>` with `V` `i64` or `bool` is allowed as a local,
  parameter or return type. `[u16]` is accepted only as the first type argument of `HashMap` and of the
  `map_*` functions; anywhere else it stays `parse/small_int_unsupported` or `type/small_int_unsupported`
  (a `[u16]` map key in other type positions, generic type arguments, and the per-key contract functions
  `map_lookup` and `map_updated`, so contracts have no per-key form; `len(m)` still observes the map size).
  `[u16]` itself and `Option<[u16]>` stay governed by their existing rows; a `[u16]`-keyed map inside `Option`,
  `Vec` or `HashSet` is rejected. A generic user function over maps cannot take it (its key parameter `K` is
  `type/foreign_owned_type`). A struct field follows R-6e-6. An `inout`
  parameter is `type/inout_type`, and a value `if` whose arm is a map binding without `move` is
  `type/value_branch_owned` (arms `move a` / `move b` are accepted as for other maps; Rust `if c { a } else { b }`).
  Rust is `HashMap<Vec<u16>, V>`. `map_get`, `map_get_mut` and `map_remove` borrow any `[u16]` expression as the
  key, never copied: an owned local binding is passed as `&k` (a `&Vec<u16>` that coerces to `&[u16]`), a borrowed
  parameter as `k` (already `&[u16]`), and an owned call result as `&call(..)`, a temporary. `map_insert` takes
  an owned key by `move` of an owned binding (a local or a `take` parameter); any other key is
  `type/foreign_move`, and moving a borrowed array (a `ref` or `inout` `[u16]` parameter) is `type/array_alias`.
  `map_take` and iteration are `type/foreign_owned_type`. A phantom type alias that drops its argument
  (`type Drop<T> = i64; Drop<HashMap<[u16], String>>`) is `type/type_parameter` at the alias (R-6v-1, SD-LANG-32), so
  every map type reaches the map rules. The verifier uses an integer map index
  `u16key(n, lambda i. ite(0 <= i < n, a[i], 0))`, where `n` is the length, `a` the unit array and `u16key`
  one uninterpreted function without axioms: keys with equal length and units are the same term, other keys
  are unconstrained. LLVM (SD-LANG-32; open addressing since LG-MAP-L2, 2026-12-05): the map is a native hash table,
  one array of inline `{ tag, key, value }` entries with linear probing and no per-entry node, so the moved key's
  buffer is its only allocation per key and the table allocations follow Rust `HashMap::new()` plus inserts (the
  table has twice hashbrown's slots at the same grow steps; a map adds one header allocation); the hash and equality read the key's
  `len` units (equality is a length compare then `memcmp` of `2 * len` bytes), `map_insert` takes the moved key buffer
  (a key already present frees the new buffer and keeps the stored one, as Rust `HashMap::insert`), lookups borrow the
  key, and `map_remove` and the map drop free the stored keys; output and allocation balance match the Rust backend
  ([i64 runtime](tests/runtime/sdl31_rt_u16_key_map.pruv), [bool runtime](tests/runtime/sdl32_rt_u16key_bool.pruv)). Tests:
  [accept](tests/spec/r6e_5a_u16_key_map.pruv), [lookup proof](tests/spec/r6e_5a_u16_key_found.pruv), [key written unit by unit](tests/spec/r6e_5a_u16_key_tail.pruv),
  rejected also: [map_updated](tests/must_reject/sdl31_u16key_updated.pruv), [generic user fn](tests/must_reject/sdl31_u16key_user_fn.pruv),
  [set of maps](tests/must_reject/sdl31_u16key_set_of_map.pruv), [inout map](tests/must_reject/sdl31_u16key_inout_map.pruv),
  [value if of maps](tests/must_reject/sdl31_u16key_value_if_map.pruv),
  [runtime](tests/runtime/sdl31_rt_u16_key_map.pruv), rejected: [different key](tests/spec/r6e_5a_u16_key_diff_reject.pruv),
  [value type](tests/spec/r6e_5a_u16_key_value_reject.pruv), [no move](tests/spec/r6e_5a_u16_key_move_reject.pruv),
  and `tests/must_reject/sdl31_u16key_*`. Rows: RUST_PARITY 19.58, 19.62.
- R-6e-5b **Explicit map hasher.** `HashMap<K, V, Fx>` selects the deterministic, target-dependent
  rustc-hash 2.1.4 FxHasher algorithm. Use the same third argument on map catalog calls,
  e.g. `map_new::<String, i64, Fx>()`. The key and value restrictions of the operation still apply,
  including for borrowed keys. Omitting the third argument selects the randomized standard Rust
  hasher. The two map types are distinct and never implicitly convert (`type/type_mismatch`).
  Fx provides no hash-flood resistance. Prefer the default for untrusted keys. Hash selection
  changes neither the logical map nor the unspecified iteration order. Rust emits the hasher
  inline with `BuildHasherDefault`. LLVM rejects Fx maps with `codegen/unsupported_type`.
- R-6e-6 **One level of nested collections in aggregate records.** An owned aggregate may also have
  `Vec<String>` and owned scalar map fields, even in a standalone record. Both hashers support
  `i64`, `bool`, `String` and `[u16]` keys with `i64` or `bool` values and `String` keys with `usize`
  values, plus `i64` or `bool` keys with `f64` values. Ordinary field reads, map updates, whole-record moves and drop apply. Host entry
  restrictions still apply. An aggregate used as a collection element or value may also have a
  `HashMap<String, R>` field, where `R` is an owned aggregate with only scalar, plain-value or
  `String` fields.
  Such an aggregate can be an element of
  `Vec<S>` or a value of `HashMap<i64, S>` or `HashMap<String, S>` in the positions of R-6e-3.
  A non-generic *holder record* may have direct fields of such a nested-collection record type
  besides scalar, plain-value, R-6e-1 owned and `[u8]`, `[u16]` or `[i64]` fields (and, GAPFIX-19, beside any field form
  of an R-6p-21 native entry record). A holder record is itself an owned
  aggregate with nested collections: it may be an element or value in the positions above, a
  `HashMap<String, H>` value of a root state field, a local, a `take` parameter or a result. It is
  constructed without a copy from a call result or `move x` per field (R-6e-12); a plain binding as a
  constructor field deep-copies it (Rust `Clone::clone`). It may move whole fields in and out
  under R-6e-16, reads `e.b.f` as a borrowed view, assigns and pushes to `e.b.f` in place, including in a
  `map_get_mut` arm, and passes `inout e.b` to a user function (R-6g-3). Rust emits a plain nested struct
  with no `Box` or flattening. A copy of a holder value without `move` deep-copies it, as for every
  aggregate. A `HashMap` whose values are holder records needs `i64` or `String` keys. An element read
  `vec_get::<H>(v, i).b.f` reads the field in place without moving the element. One call cannot both
  borrow a binding and move it inside another argument, including inside a nested constructor or call
  (`type/foreign_borrow`).
  Deeper collection nesting, a holder record as a direct field, and using a nested-collection or holder
  record as an `Option` or `Result` payload are `type/foreign_owned_type`, with the direct
  scrutinee exception for `map_take` under R-6e-14. In a mutable `Some` arm,
  R-6e-2 permits replacing nested fields with `vec_push` or `map_insert`, and R-6e-7 permits
  `map_remove` on a nested map. R-6e-14 permits taking its value with `map_take`.
  Under R-6d-2 the replacements emit `.push(x)` and `.insert(k, v)`.
  `len` reads either collection, and `map_get` and `map_get_mut` access nested map values.
  For a nested `HashMap<String, R>` field `r.sub`, the insertion form is
  `r.sub = map_insert::<String, R>(move r.sub, key, value)`, and the removal form is
  `map_remove::<String, R>(inout r.sub, k)`. In a mutable outer arm,
  `map_get::<String, R>(r.sub, k)` as a match scrutinee binds a read-only view in the
  `Some` arm. `map_get_mut::<String, R>(inout r.sub, k)` binds a mutable view under
  R-6e-8 and emits `match r.sub.get_mut(k)` in Rust. The views end with their arms.
  A mutable scalar binder is read with `*v` or `v` and assigned with `*v = x` or `v = x`.
  The verifier stores each nested collection in its own datatype field and preserves
  sibling fields and other collection elements on write-back. A root `pub` function may borrow a
  record with the new collection fields through the Rust ABI. Outside the R-6p-8 boundary, its collection
  lengths (at most 2^40, section 7 item 6) are not checked per call: the record must come from this
  program's entries (section 7 caller obligations). Tests:
  [accept String keys](tests/spec/r6e_6_scalar_map_field.pruv),
  [accept i64 keys](tests/spec/r6e_6_i64_map_field.pruv),
  [accept nested record values](tests/spec/r6e_6_record_map_field.pruv),
  [reject String values](tests/spec/r6e_6_string_map_field.pruv),
  [reject deeper nesting](tests/spec/r6e_6_deep_map_field.pruv),
  [accept holder records](tests/spec/r6e_6_holder_record.pruv),
  [reject holder in holder](tests/spec/r6e_6_record_field.pruv),
  [reject holder payload](tests/spec/r6e_6_holder_option.pruv),
  [reject use after move](tests/spec/r6e_6_holder_use_after_move.pruv),
  [accept element field read](tests/spec/r6e_6_holder_vec_get_field.pruv),
  [reject non-text map key](tests/spec/r6e_6_holder_map_key.pruv),
  [reject borrow and move in one call](tests/spec/r6e_6_holder_borrow_and_move.pruv),
  [reject a move inside a nested call](tests/spec/r6e_6_holder_borrow_through_call.pruv).
- R-6e-7 **Remove and positional update.** `map_remove::<K, V>(inout P, k) -> bool` removes the
  entry and returns whether it was present. It accepts `i64` or `String` keys, uses the place and
  alias rules of R-6e-4 and the statement rules of R-6g-1, and requires no `alloc` effect. Rust emits
  `.remove(&k).is_some()` for `i64` and uses the borrowed key of R-6e-5 for `String`. The verifier clears
  the presence bit and subtracts one from the length only when the key was present.
  `vec_at_mut::<S>(inout P, i)` on `Vec<S>` for an owned aggregate uses the direct match and
  arm rules of R-6e-4. Non-entry functions may take `inout` vector parameters under R-6e-10.
  They may also take `inout m: HashMap<K, V>` for supported owned maps except the UTF-16 key
  tables of R-6e-5a. Rust passes `&mut HashMap<K, V>`. LLVM passes the caller's handle slot.
  The single store-back `m = map_insert::<K, V>(move m, k, v)` permits insertion and replacement
  without moving the map out of the caller. Neither key nor value may read the same map.
  A whole `old(m)` denotes the immutable entry map in postconditions. After a call, the caller
  gets a fresh well-formed map including fresh length, membership and values, constrained by
  the callee's postconditions. A length guarantee alone does not preserve any key.
  [Forwarding and replacement](tests/runtime/lgmapl_map_contains.pruv),
  [stale membership](tests/must_reject/gapfixe2_map_havoc.pruv).
  Rust emits `match P.get_mut(<usize as ::std::convert::TryFrom<i64>>::try_from(i).unwrap_or(usize::MAX))`, so no target truncates `i` (the qualified `TryFrom` path compiles in every Rust edition). The verifier selects `Some` when
  `0 <= i < len(P)` and writes the final binder back to that index with unchanged length.
  LLVM uses its native text table for internal `HashMap<String, V>` and `HashMap<String, V, Fx>` values,
  including owned struct fields and records stored in vectors. Both hashers use the same native hash.
  This extends the LLVM cases in R-6e-5, R-6e-5b and R-6e-14 to scalar, text and owned aggregate values,
  including enums with owned vectors. Insert transfers ownership. A named table lends aggregate values
  to a direct `map_get` or `map_get_mut` match. Where the checker admits `map_take`, the arm owns
  the removed value. Replacement, `map_remove` and drop release the remaining owners. The existing
  host boundary limits still apply. Other map key types require Rust for removal.
  `vec_at_mut` and `Vec<S>` run on LLVM for the element types of R-6e-22.
  See the [index](tests/spec/bm25c.pruv) and [table ownership](tests/spec/bm25e.pruv) tests.
- R-6e-8 **Disjoint field borrows.** Inside the `Some` arm of `map_get_mut` or `vec_at_mut` on the field
  path `P = x.f1...fn`, the arm may use any other field path `x.g1...gm` of the same root that is
  disjoint from `P`: neither path is a prefix of the other. It may read and assign it, pass it as an
  `inout` place, and start a nested `map_get_mut` or `vec_at_mut` arm on it, nested to any depth over
  pairwise disjoint paths. A use of `x` as a whole, of `P` itself, of a prefix of `P` or of a path
  through `P` stays `type/recursive_borrow`. R-6g-3 allows `f(inout x.f, inout x.g)` for disjoint
  fields. Rust emits nested
  `match x.f.get_mut(..)` arms over sibling fields with no clone (Rust's disjoint field borrows).
  The verifier writes the final `r` back into the arm-exit value of `x` along `P` only, so writes to
  disjoint paths in the arm are kept and `P` is unchanged by them.
  A `match` on an extended field path `Q` of a mutable local, an `inout` parameter or an element binding holds `Q`
  the same way while its arms run: assigning, moving or passing `inout` a path that overlaps `Q` (or
  the whole root) is `type/recursive_borrow`, and disjoint sibling paths stay usable.
- R-6e-9 **Borrowing a String vector element.** `vec_get::<String>(v, i)` borrows a `str` from a
  `Vec<String>` local, parameter or field. It is allowed only as a direct argument to a user
  function's `str` parameter, as the first argument of `string_from` or the second argument of `string_push_str`, as the text key of `map_get`, `map_get_mut`, `map_remove`, `map_take`,
  `map_contains`, `set_contains` or `set_remove` (looked up by `&str`, no copy), as the inserted key of a
  borrowed-key table (R-6g9-22), as an operand of `string_eq`,
  `len` or `str_bytes`, as a `ref str` view value (the pushed value of `vec_push::<ref str>(inout parts, ...)`, the
  separator of `vec_join::<ref str>(parts, ...)`, R-6g9-10), as the value of a borrowed local `let e: ref str = vec_get::<String>(P, i)`, or as the returned value (directly or as
  the source of a returned `subview`) of a function whose `from` list names `P` (R-6g9-23). Every other use, including an owned
  `String` or `str` local (`let e: str = vec_get::<String>(P, i)`) and an owned argument, is
  `type/foreign_owned_type`.
  The borrowed local has the element's value (the same length and bytes the verifier reads for `vec_get`); the range
  obligation is proved at the binding even if `e` is never read. It borrows the root of `P` while live (R-6g9-4,
  R-6g-11): moving, assigning, clearing or passing `P` `inout` (to a builtin or a user function) is
  `type/borrow_conflict`, and for a field source `q.items` so is writing any path of `q`, including a sibling field.
  Mutating `P` after the last use of `e` (also within one loop iteration) is allowed. A temporary vector is
  `type/foreign_borrow`.
  The verifier proves `0 <= i < len(v)`. Rust borrows the element with checked indexing, or uses
  `get_unchecked` under R-6d-2, followed by `.as_str()` (`let e: &str = ...`). Tests:
  [accept](tests/spec/r6d_1_vec_string_result.pruv), [reject](tests/spec/r6e_9_element_let.pruv),
  [view accept](tests/spec/r6e_9_element_view.pruv), [after last use](tests/spec/r6e_9_element_view_after.pruv),
  [move](tests/spec/r6e_9_element_view_conflict.pruv), [clear](tests/spec/r6e_9_element_view_clear.pruv),
  [inout call](tests/spec/r6e_9_element_view_user_inout.pruv), [assign](tests/spec/r6e_9_element_view_reassign.pruv),
  [field](tests/spec/r6e_9_element_view_field_clear.pruv), [sibling](tests/spec/r6e_9_element_view_field_sibling.pruv),
  [range low](tests/spec/r6e_9_element_view_range_low.pruv), [range high](tests/spec/r6e_9_element_view_range_high.pruv),
  [temporary](tests/spec/r6e_9_element_view_temp.pruv), [owned](tests/spec/r6e_9_element_view_owned.pruv),
  [view value](tests/spec/r6e_9_element_view_wrong.pruv).
- R-6e-10 **Clearing a vector.** `vec_clear::<T>(inout P) -> ()` is a whole statement. The vector place
  may be an owned mutable local, an inout parameter or a mutable field, including a nested vector
  field in an arm. It follows the place and alias rules of R-6e-4 and the statement rules of R-6g-1.
  Rust emits `P.clear();`, which keeps capacity and needs no `alloc`. The verifier sets the length
  to zero and preserves sibling fields and other elements of outer collections. LLVM supports clearing
  `Vec<i64>`, `Vec<bool>`, `Vec<String>` (R-6e-31f) and `VecDeque<S>` (R-6e-25). Tests:
  [accept](tests/spec/r6e_10_vec_clear.pruv), [reject](tests/spec/r6e_10_clear_borrowed.pruv).
- R-6e-10b **Truncating and reversing a vector (SD-LANG-34, gap SD28-G2).** On a receiver of type `Vec<T>` (not
  `VecDeque`, not a `Vec<ref str>` view list) the methods `v.truncate(n)` and `v.reverse()` are the builtins
  `vec_truncate::<T>(inout v, n: i64) -> ()` and `vec_reverse::<T>(inout v) -> ()`, which may also be called
  directly; a user function of the same name shadows the builtin. Each is a whole statement and the place follows
  R-6e-10 (a read-only place is `type/inout_argument`; the method on a `VecDeque` is `type/unknown_method`).
  The verifier proves `n >= 0` (`verify/call_requires`), sets the length to `n` when `n < len(old P)` (else
  keeps it) and keeps the prefix elements; `vec_reverse` keeps the length and makes `P[i] == old(P)[len - 1 - i]`.
  Sibling fields are preserved. Rust emits hand `P.truncate((n) as usize);` / `P.reverse();` (with a run-time
  `n >= 0` check failing as a foreign `requires` violation unless the catalog runs unchecked, R-6e-18). LLVM
  supports `Vec<T>` of every element type the LLVM back end can build a `Vec` of (scalar, `String`, and since
  SD-LANG-37 records with owned fields, e.g. codex `held.turns: Vec<Turn>`; a `Vec` it cannot build, such as
  `Vec<Option<i64>>`, is `codegen/unsupported_type` already at construction): truncate drops each removed element once (a record drops its
  owned fields) and keeps the buffer, reverse swaps whole slots in place with no allocation, as hand Rust.
  Tests: [accept](tests/spec/r6e_10b_vec_truncate.pruv), [accept LLVM](tests/spec/r6e_10b_vec_truncate_llvm.pruv),
  [accept LLVM records](tests/spec/r6e_10b_vec_struct_llvm.pruv),
  [runtime](tests/runtime/sdl34_rt_vec_truncate.pruv), [runtime `Vec<bool>`](tests/runtime/sdl35_rt_reverse_bool.pruv),
  [runtime records](tests/runtime/sdl37_rt_vec_struct_truncate.pruv); must_reject
  [record element claim](tests/must_reject/sdl37_vec_struct_reverse_elem.pruv),
  [record length claim](tests/must_reject/sdl37_vec_struct_truncate_len.pruv),
  [negative count](tests/must_reject/sdl34_vec_truncate_neg.pruv),
  [length claim](tests/must_reject/sdl34_vec_truncate_len.pruv),
  [element claim](tests/must_reject/sdl34_vec_reverse_elem.pruv),
  [read-only place](tests/must_reject/sdl34_vec_truncate_readonly.pruv),
  [deque receiver](tests/must_reject/sdl34_vec_truncate_deque.pruv); spec reject
  [negative count](tests/spec/r6e_10b_truncate_neg.pruv).
- R-6e-10c **Native `Vec` stop text (SD-LANG-35).** When a run-time check of a native `Vec` builtin fails in
  unverified code (`vec_truncate` with `n < 0`, `vec_drain` outside `0 <= a <= b <= len(v)`, and `vec_pop`,
  `vec_reserve`, `vec_join` the same way), both back ends stop with exit 101 and the same stderr line
  `pruv: foreign requires violated: <name>: <rule>` (the Rust back end `pruv_g6_req` text; LLVM used
  `pruv: requires violated:` before). Verified code keeps no such check unless the build keeps foreign checks
  (`--foreign-checks all`, or a `trusted rust fn` in the program), where the same stop applies. Tests: runtime both back ends,
  `--no-verify` with and without `--foreign-checks all`: [negative truncate](tests/runtime/sdl35_rt_neg_truncate.pruv),
  [negative drain start](tests/runtime/sdl35_rt_neg_drain.pruv); must_reject [negative count](tests/must_reject/sdl34_vec_truncate_neg.pruv); spec [LLVM stop text](tests/spec/r6e_10c_stop_text.pruv), [verified negative count](tests/spec/r6e_10c_stop_neg.pruv).
- R-6e-10d **Stop flushes host output (SD-LANG-36).** Before a native `Vec` stop (R-6e-10c) or another LLVM string
  stop writes its message, the LLVM back end calls the runtime's `pruv_stop_flush_v1`, which flushes the Rust host's
  `stdout` (`pruv_host_flush` in the Rust allocator runtime) and every C stream (`fflush(NULL)`; the bounds panics flush
  the host `stdout` and C `stdout`) before the message goes to stderr. The Rust back end stops with `panic!`: the message
  goes to stderr first and std flushes its buffered `stdout` at exit, so the stdout text is complete on both back ends
  but the relative order of the two streams is not part of the rule. So text the host printed without a newline before the call is on stdout
  when the program exits with 101 (LLVM lost it before). Tests: runtime both back ends, `--no-verify` with and without
  `--foreign-checks all`: [buffered stdout before a stop](tests/runtime/sdl36_rt_stop_flush.pruv); must_reject
  [drain end past the length](tests/must_reject/sdl36_stop_flush_drain_end.pruv) (`verify/call_requires`); spec
  [LLVM flush call](tests/spec/r6e_10d_stop_flush.pruv), [verified drain end](tests/spec/r6e_10d_stop_drain_end.pruv).
- R-6e-11 **Text equality and ordering.** In code and contracts, `a == b` and `a != b` borrow two texts
  (`str` or `String`, in either order). They test exact UTF-8 byte equality and its negation, with no
  normalization, allocation or ownership transfer. A literal is a static borrow. Equality means
  `len(a) == len(b) && eq_range(a, 0, b, 0, len(a))`. Both operators use the same proof and lowering
  as `string_eq`. Use that explicit operation for raw bytes, which do not implicitly become text.
  [Runtime and contracts](tests/runtime/lang48_text.pruv), [mixed byte operands](tests/must_reject/g2b_eq.pruv).
  `string_eq(a, b) -> bool` is a pure operation in executable code.
  Each operand may be a borrowed `String`, a `str`, a `[u8]` or an R-6e-9 element.
  The verifier compares lengths and every byte in the valid range. Rust compares borrowed byte slices.
  A field or element operand borrows its root place for the call; moving that root in the same call is
  `type/foreign_borrow`.
  `str_cmp(a: str, b: str) -> i64` accepts the same borrowed operands and returns `-1`, `0` or `1` in
  lexicographic order of unsigned UTF-8 bytes. Both back ends compare in place without allocation.
  For texts modeled as lengths `na`, `nb` and byte arrays `A`, `B`, let `eq` be `na == nb` with
  `A[k] == B[k]` for all `k` in `[0, na)`. Let `lt` hold if there exists a `k` in `[0, na)` with
  `k < nb`, `A[k] < B[k]` and `A[j] == B[j]` for all `j` in `[0, k)`, or if `na < nb` and
  `A[j] == B[j]` for all `j` in `[0, na)`. The term is `ite(eq, 0, ite(lt, -1, 1))`. In code the
  verifier binds a fresh result to this term. Contracts use the term directly (R-6-2c).
  Rust prints `a.cmp(b) as i64` on borrowed operands, with direct comparisons for a call compared against literal zero.
  LLVM compares the shared prefix inline: whole 8-byte words first (at the first unequal word the byte-swapped
  little-endian words compare unsigned, which is the order of their first differing byte), then the remaining bytes in
  a byte loop that stops at the first differing byte (unsigned), and compares lengths when the prefix matches.
  Tests: [ordering](tests/spec/r6e_11_str_cmp.pruv), [word compare](tests/spec/r6e_11_str_cmp_words.pruv), [equality](tests/spec/r6e_11_string_eq.pruv), [reject](tests/spec/r6e_11_eq_non_text.pruv),
  [reject](tests/spec/r6e_11_eq_moved_elem.pruv), [quantified ordering](tests/spec/r6e_11_str_cmp_forall.pruv),
  [quantified ordering violation](tests/spec/r6e_11_str_cmp_forall_fail.pruv).
- R-6e-12 **Moving an array.** `move x` transfers an owned array local or a `take` array
  parameter into a struct field, enum payload, local initializer, assignment, return, or
  `take` argument. The same holds for an owned local or `take` parameter of a non-generic struct
  type (an R-6e-1 aggregate or an R-6e-6 record) moved into a struct field or enum payload, as in
  `return St { s: move s };`; Rust stores it directly without cloning. On LLVM (LG9, G-LG8-5) a `take`
  parameter of an R-6e-6 record (`{ptr, i64, i64}` buffer fields) is a pointer to storage the callee owns: the
  caller passes a fresh spilled copy of the moved value, zeroes the moved source slot, and the callee drops the
  record at exit unless it moved it out (a borrowed record parameter stays a read-only view of the caller's slot).
  Tests: [take record](tests/runtime/lg9_rt_take_record.pruv), [record move](tests/runtime/lg9_rt_record_move.pruv). A struct with a `[bool]` or `str`
  field (for example `S { xs: [bool] }`) is not an owned aggregate, so `move` of it is
  `type/foreign_move` (an `[i64]` field is an owned-aggregate buffer since L-gaps 13,
  [accept](tests/spec/lgaps13_move_i64_record.pruv)); a struct of scalar and value fields only is a value aggregate and may be moved.
  Tests: [accept](tests/spec/r6e_12_take_aggregate.pruv),
  [reject](tests/spec/r6e_12_take_aggregate_after_move.pruv),
  [reject plain record](tests/spec/r6e_12_move_plain_record.pruv). Indexed elements cannot be moved; array fields move only under R-6e-16. Moving a plain or
  `inout` array parameter is `type/array_alias`; declare it `take` or make a copy.
  A `take x: [T]` parameter requires an explicit `move` argument.
  The source is dead until reassigned. A read after a definite or possible move is
  `type/foreign_move`, and a loop must restore a moved binding on every continuing path
  (`type/foreign_loop_move`). Returning an owned local array as `return x` remains legal.
  Rust uses `Vec<T>` for a `take` array parameter and emits the moved value directly without copying.
  The verifier charges zero units for the move itself. LLVM moves local arrays by emptying
  the source slot. Both backends support internal `take` array parameters. On a host entry LLVM takes
  `take [u8]` from a Rust caller (LG-LLVM-5, LMAPAL-G3) when the entry has no `inout` and no tuple parameter: the
  binding hands its `Vec<u8>` over as an owned `{ ptr, len, cap }` descriptor (checked, registered as a take handoff,
  read and aliasing parameters are checked against its capacity), and the body owns it as an internal `take`.
  Other host `take` arrays, a `take [u8]` next to `inout`, and C entries stay `codegen/unsupported_type`.
  Tests: [field and payload](tests/spec/r6e_12_field_move.pruv),
  [take parameter](tests/spec/r6e_12_take_param.pruv), [LLVM](tests/spec/r6e_12_llvm_move.pruv),
  [LLVM host take [u8]](tests/spec/r6e_12_llvm_take_bytes.pruv), [reject next to inout](tests/spec/r6e_12_llvm_take_bytes_inout.pruv),
  [use after move](tests/spec/r6e_12_use_after_move.pruv), [borrowed parameter](tests/spec/r6e_12_borrowed_param.pruv),
  [inout parameter](tests/spec/r6e_12_inout_param.pruv), [bare field initializer](tests/spec/r6e_12_bare_var.pruv),
  [move in dead code](tests/spec/r6e_12_dead_move.pruv), [take parameter in a contract](tests/spec/r6e_12_take_contract_index.pruv),
  [move in a loop condition](tests/spec/r6e_12_loop_cond_move.pruv).
- R-6e-12a **Moving an array out of a match binder (G-DB16-1).** `move b` of an array-typed (GAPFIX-33,
  LMAPPLAN200-G1: or `Vec<T>`-typed, EI-1: or `String`-typed, hand Rust `E::Some(k) => k`) binder `b` of a
  user-enum arm is allowed when the scrutinee is a plain name (not a field path or call) of a non-generic enum
  that is an owned local (not a `take`, plain or `inout` parameter, and not another arm's binder), no arm of that
  `match` names the scrutinee, and no enclosing `match` arm on the same local is still open (LG36, G-LG35-1: the
  outer arm's binders view the payload the move would hand over). The same rule admits `move x` of a `str` binder
  `x` (LG36, G-DB59-1: both compilers), which hands the payload over without a copy. A `match` where some arm moves a binder consumes its scrutinee on entry to every arm:
  the scrutinee is moved inside each arm and after the `match`, and inside an arm its array, `Vec<T>`, `String` and `str` binders are owned
  bindings (a use after their own move is `type/foreign_move`). A later read of the scrutinee is `type/foreign_move` ("use after move" / "binding may have been moved"), and in a loop the scrutinee must be
  live again (`type/foreign_loop_move`). Every other `move` of a binder stays `type/array_alias`. Rust matches the
  scrutinee by value, also under cost metering, so `b` is an owned `Vec<T>` moved as is. LLVM takes the binder's
  `{ptr, len, cap}` and stores the empty array into that field of the scrutinee's slot, so its drop frees nothing twice.
  Tests: [runtime](tests/runtime/lg8_rt_match_move.pruv),
  [use after](tests/must_reject/lg8_match_move_use_after.pruv),
  [borrowed scrutinee](tests/must_reject/lg8_match_move_borrowed.pruv),
  [str binder and other owner](tests/runtime/lg36_rt_binder_own.pruv),
  [enclosing arm on the same owner](tests/must_reject/lg36_move_under_outer_arm.pruv),
  [str binder under an enclosing arm](tests/must_reject/lg36_str_move_under_outer_arm.pruv),
  [str binder moved on one branch](tests/must_reject/lg36_str_move_branch_read.pruv),
  [str binder moved in a loop](tests/must_reject/lg36_str_move_in_loop.pruv),
  GAPFIX-33 `Vec<T>` binder: [runtime](tests/runtime/gapfix33_rt_return_move.pruv),
  [borrowed scrutinee](tests/must_reject/gapfix33_vec_binder_borrowed.pruv), [use after](tests/must_reject/gapfix33_vec_binder_use_after.pruv),
  [under an open outer arm](tests/must_reject/gapfix33_vec_binder_outer_arm.pruv) (a `Vec<T>` binder outside this rule is `array_alias`).
- R-6e-12b **Moving a struct binder whole (L-gaps 16, LG15-MB).** Under the scrutinee rule of R-6e-12a, `move d`
  of a struct-typed binder `d` (for example `Parse::Parsed(doc)` pushed with `vec_push(move docs, move doc)`) hands
  the whole payload over; the binder is then moved (a second use, a use after a field move `move d.f`, or a move in a
  loop of the arm is `type/foreign_move` / `type/foreign_loop_move`). A struct binder of any other `match` (a borrowed
  scrutinee, an arm or enclosing arm naming the scrutinee, a nested `match` on any enclosing arm's scrutinee), an
  enum-typed binder and a binder whose field is boxed are not moved whole: `type/array_alias`. Rust moves the binder out of the by-value scrutinee. LLVM takes the payload value and stores
  zero into that field of the scrutinee's slot (every owned part empty), so the scrutinee's drop frees nothing
  twice; a struct with no owned part is copied. A struct with a `str` field is not an owned aggregate (its fields are
  read in place, as for any `str` record): `move d` of its binder is `type/foreign_move` ("move of a non-collection
  value"), even when another field is an array; copy the fields you need. The one exception is a struct that is the element type `S` of a `Vec<S>` inside its own
  recursion group (R-6e-20): it moves whole ([str field](tests/must_reject/lgaps18_binder_record_str.pruv)). Tests: [runtime](tests/runtime/lgaps16_rt_binder_record.pruv),
  [scalar struct](tests/runtime/lgaps16_rt_binder_scalar.pruv),
  [nested match on a plain enum](tests/must_reject/lgaps16_binder_record_nested_scalar.pruv),
  [moved in a loop](tests/must_reject/lgaps16_binder_record_loop.pruv),
  [moved twice](tests/must_reject/lgaps16_binder_record_twice.pruv),
  [field then whole](tests/must_reject/lgaps16_binder_record_field_then_whole.pruv),
  [borrowed scrutinee](tests/must_reject/lgaps16_binder_record_borrowed.pruv),
  [enclosing arm on the same owner](tests/must_reject/lgaps16_binder_record_outer_arm.pruv),
  [scrutinee read after](tests/must_reject/lgaps16_binder_record_after_match.pruv),
  [enum binder](tests/must_reject/lgaps16_binder_record_enum.pruv).
  LG9 (G-DB15-2): under the same conditions, `return x` of a `str` binder `x` of that arm is allowed without
  `copy(x)` and means exactly `return copy(x)`: it needs `alloc`, and the verifier and both backends treat it as that
  copy (the checker rewrites the value into the `copy(x)` call, so both backends and the cost bound count the
  copy). Otherwise returning a binder stays `type/array_alias`.
  Tests: [runtime](tests/runtime/lg9_rt_match_str_return.pruv),
  [parameter scrutinee](tests/must_reject/lg9_match_str_return_param.pruv),
  [named scrutinee](tests/must_reject/lg9_match_str_return_named.pruv).
- R-6e-12c **`take` of a plain struct holding collections (SD-LANG 5, 2026-11-30).** A parameter `take c: S` is
  accepted when `S` is a non-generic, non-recursive, non-host struct that holds a collection, array or `String`
  somewhere in its fields (an extended struct that is not an R-6e-1 owned aggregate, for example
  `struct Collector { drafts: VecDeque<D>, begun: usize }`) and every field is one of: an owned field of R-6e-1
  (`String`, or a `Vec` / `VecDeque` / `HashMap` of plain value elements such as `HashMap<i64, bool>`), an
  `[i64]` / `[u8]` / `[u16]` array, a plain value with no extended part, a `Vec` / `VecDeque` of `i64`, `bool` or an
  owned aggregate, a String-keyed map of owned records, an owned aggregate, or again such a struct.
  A struct with any other field (for example
  `HashSet<i64>`, `[bool]`, `str`, or a `Vec<E>` of a recursive enum `E`) is not a `take` parameter:
  `type/foreign_move` "take is only for ...". The ownership rules of R-6e-12 apply unchanged: the
  argument is a constructor, a call result or `move x` of an owned local or `take` parameter (anything else,
  including `move` of a borrowed parameter, is `type/foreign_move`), the source is dead afterwards (a later read is
  `type/foreign_move` "use after move"), and the callee owns the value. Rust passes the struct by value
  (`finish__pruv_body(c)`, no clone). LLVM uses the LG9 path: the caller passes a fresh spilled copy and zeroes the
  moved slot, the callee drops the struct at exit unless it moved it on. The proof story is unchanged: a `take`
  parameter is an ordinary immutable value parameter for the verifier, contracts read it as usual, and the move
  costs zero units. Recursive structs and instances of a generic struct that can be declared (for example
  `G<i64>` with plain fields) stay rejected at the `take` (`type/foreign_move` "take is only for ..."); a generic
  struct with an array, fixed array or collection field is already refused at its declaration (`type/field_type`,
  `type/fixed_array_position`, `type/foreign_owned_type`). A field of a `take` struct parameter moves as a field of
  an owned local: `let s: String = move c.name;` is accepted and marks the field moved, while `return move c.f`
  stays `type/foreign_move` ("a field moved out must be reassigned by the next statement").
  Tests: [accept](tests/spec/r6e_12c_take_collection_struct.pruv),
  [reject recursive](tests/spec/r6e_12c_take_recursive_struct.pruv),
  [reject HashSet field](tests/spec/r6e_12c_take_hashset_struct.pruv),
  [reject generic](tests/spec/r6e_12c_take_generic_struct.pruv),
  [reject Vec of a recursive enum](tests/spec/r6e_12c_take_recursive_enum_vec.pruv),
  [runtime](tests/runtime/sdlang_5_take_struct.pruv), must_reject `sdlang_5_use_after_take`,
  `sdlang_5_move_borrowed`, `sdlang_5_no_move`.
- R-6e-13 **Read-only text-keyed map iteration.** The statement
  `for (k, v) in P invariant <bool>* { body }` iterates over a binding or field path `P` of type
  `HashMap<K, V>` with a `String` or `Box<str>` key. Values may be `i64`, `u32`, `bool` or an owned
  aggregate struct or enum (R-6e-3, R-6e-6). Matching an [enum value](tests/spec/bm25d_enum.pruv)
  borrows its payloads. Moving a borrowed binder is [type/foreign_move](tests/spec/bm25d_enum_move.pruv). Here `for` is contextual at the start of a statement and must be followed by `(`.
  A non-place expression is `type/foreign_contract` and an unsupported place type is
  `type/foreign_owned_type`; an array, view or `Vec` place is `type/for_enumerate` (R-6q-3). The loop may have zero or more invariants and has no `decreases` clause.
  Invariants are checked in the enclosing scope. In the body, fresh names `k` and `v` bind a borrowed
  text view and the current value, respectively. Scalar values are copied and aggregate values
  are borrowed as in a `map_get` arm. The key can be read as an R-6e-5 key or passed to `string_eq`,
  `len` and `str` parameters. The binders cannot be moved, stored, returned or passed `inout`.
  Assigning a binder is `type/immutable`.
  The body holds `P` read-only. Assigning, moving or mutably borrowing an overlapping path,
  including the whole root, is `type/recursive_borrow`. Disjoint sibling paths remain usable
  under R-6e-8. A `return` inside the body or a map loop inside a function with a `cost` clause is
  `type/foreign_contract`.
  Iteration order is unspecified. The verifier assumes no order, no distinctness and no iteration
  count. Programs must not depend on them. It proves invariants on entry, forgets the locals and
  places assigned by the body as for `while` while preserving `P`, and assumes the invariants.
  It checks the body and invariant preservation with an arbitrary well-formed key whose
  `strkey(n, a)` is present in `P` and with `v` equal to that entry's value. After the loop it
  again forgets the same assignments, preserves `P`, and assumes the invariants. Each iteration
  adds one unit as for `while`.
  Rust emits `for (k, &v) in P.iter()` for scalar values and `for (k, v) in P.iter()` for aggregates.
  Rust borrows the key as `&String` or `&Box<str>` and lends its `&str` view for text reads.
  LLVM scans occupied slots in the native text table and borrows the entries in place.
- R-6e-13a **Consuming text-keyed map iteration.** `for (k, v) in move P { body }` takes an
  owned map binding or field before the first iteration, even when empty. The types of R-6e-13
  and also `usize`, `String` and `Option<String>` values are supported. Borrowed maps cannot be
  consumed and subsequent use of a moved place is `type/foreign_move`. A field move leaves
  disjoint fields live. Each iteration binds a fresh owned key and value, both movable, including an entire enum value.
  The loop restrictions and invariant rules of R-6e-13 apply, except that the verifier selects
  an arbitrary entry of the original map without preserving the consumed place. No order,
  distinctness or trip count is assumed. Rust emits `for (k, v) in P`, dropping remaining
  entries and the allocation when the iterator is dropped. LLVM transfers each occupied slot to
  the loop bindings and skips transferred slots on table cleanup.
- R-6e-14 **Taking a map entry.** `map_take::<K, V>(inout P, k) -> Option<V>` removes the
  entry at `k` and supplies its former value in `Some(v)`, or supplies `None` if the key was absent.
  `K` is `i64`, `String` or `Box<str>`, and `V` is `i64`, `bool`, `u32` (text keys only), `String`, `Option<String>` or an owned aggregate, including
  R-6e-6 records with nested collections. Unsupported types are `type/foreign_owned_type`.
  The mutable place `P` follows R-6e-4 and R-6e-7, including a nested map field of a mutable
  collection binder. The key is evaluated once and borrows text under R-6e-5 and R-6e-9.
  Mentioning the root of `P` in the key is `type/inout_alias`. Taking from a place that
  overlaps an active collection borrow or map iteration is `type/recursive_borrow`.
  The call is allowed only as the direct scrutinee of a `match` statement (`type/foreign_contract`
  elsewhere), so its result cannot be discarded. The call needs no `alloc` effect.
  `Some(v)` binds an owned mutable local. It can be assigned or passed `inout`; an owned text or aggregate
  binder can be moved, and a scalar binder is copied (an explicit `move` of it is `type/foreign_move`).
  A read view of a different map field does not overlap `P`; a read view of `P` itself does.
  Both arms can use the map again and can return, break or continue where the surrounding
  context allows. The verifier binds the old value, clears the key's presence, and decreases the
  map length by one exactly when the key was present. Changes to the binder stay local to the arm.
  Rust emits a single `match P.remove(key)` with `Some(mut v)`, borrowing the key as for
  `map_remove`. LLVM moves the payload before removing the entry from a native text table.
  Tests cover [record](tests/spec/r6e_14_take_record.pruv), [scalars](tests/spec/r6e_14_take_scalar.pruv),
  [mutable binder](tests/spec/r6e_14_take_mut_binder.pruv), [nested map](tests/spec/r6e_14_take_nested.pruv),
  [mutable view](tests/spec/r6e_14_take_in_get_mut.pruv), [read view](tests/spec/r6e_14_take_in_get_arm.pruv),
  [iteration](tests/spec/r6e_14_take_in_iter.pruv), [let binding](tests/spec/r6e_14_take_let.pruv),
  [key type](tests/spec/r6e_14_take_key.pruv), [LLVM](tests/spec/r6e_14_take_llvm.pruv),
  [other field](tests/spec/r6e_14_take_other_field.pruv), [scalar read view](tests/spec/r6e_14_take_in_scalar_get.pruv)
  and [binder name reuse](tests/spec/r6e_14_take_proc_binder.pruv).
- R-6e-25 **Double-ended queues of owned aggregates (4.4h-VD).** `VecDeque<S>` holds the same owned aggregate
  structs as `Vec<S>` in fields, locals, parameters and results. `vec_new::<S>()` constructs the empty collection
  of the expected type. `vec_push::<S>` appends at the back, and `vec_get`, `vec_at_mut`, `vec_clear` and `len`
  use the same rules as on `Vec<S>`. Contracts observe the logical sequence with `v[k]`.
  `vec_pop_front::<S>(inout P) -> Option<S>` moves the first element out of a mutable deque place
  under R-6e-4 and R-6e-7. An overlapping active borrow is `type/recursive_borrow`. The call needs
  no `alloc` effect and is permitted only as the direct scrutinee of a `match` statement
  whose arms have no guard (`type/foreign_contract` elsewhere, including `if let` and a guarded
  `match`; `?` needs a `Result` operand and is `type/try_operand`). `Some(d)` binds an owned mutable local, which may be changed in
  place, passed `inout` or moved back into the deque. When the pre-call length is zero, the result is
  `None` and the deque is unchanged. Otherwise the result is `Some(old(P)[0])`, the length decreases
  by one, and `P[i] == old(P)[i + 1]` at each index in the new range.
  Rust emits `std::collections::VecDeque<S>` with `push_back` and `pop_front`. LLVM adds a head index
  to the native vector header. It visits elements in ring order, moves them into contiguous order
  when the buffer grows, and pops by advancing the head in constant time. Clearing drops the live
  elements and resets the head. Dropping frees the live elements and the backing buffer.
  Tests cover [window and wraparound growth](tests/runtime/r6e_25_deque_window.pruv),
  [length, popped value and shifted elements](tests/spec/r6e_25_deque_pop.pruv),
  [overlapping borrow](tests/spec/r6e_25_deque_borrow.pruv),
  [standalone result](tests/must_reject/r6e_25_deque_let.pruv), [plain vector](tests/must_reject/r6e_25_deque_vec.pruv),
  [incorrect postcondition](tests/must_reject/r6e_25_deque_ensures.pruv) and
  [out-of-range read](tests/must_reject/r6e_25_deque_index.pruv).
- R-6e-26 **Inserting into a map in place (LG1 MI).** A statement `P = map_insert::<K, V>(move P, k, v)` whose
  first argument moves the same place `P` it assigns (a local, an `inout` parameter, or a field path with no
  boxed recursion field anywhere on it) keeps the by-value semantics and the proof of R-6e-5: the length obligation `k in P || len(P) < 2^40`
  is proved at the call, and `P` afterwards maps `k` to `v`. The Rust backend emits the insertion on the place
  itself, `let _ = P.insert(k, v);`, with no helper call and no move of the map. When the build checks
  catalog preconditions at run time (R-6d-2 does not hold and checks are not `all`), the same length check
  runs inline before the insertion. `--foreign-checks all` keeps the checked helper, which also checks the
  postcondition against a snapshot. Any other `map_insert` (a different target, an expression position)
  still calls the helper. LLVM is unchanged. Tests cover [locals and fields](tests/spec/r6e_26_insert_in_place.pruv),
  [an overwritten value at run time](tests/runtime/lg1_g5_set.pruv),
  [inline length check](tests/spec/r6e_26_insert_checked.pruv), [checks all](tests/spec/r6e_26_insert_checks_all.pruv)
  [unproven length](tests/spec/r6e_26_insert_unbounded.pruv)
  and [a boxed field on the path](tests/spec/r6e_26_insert_boxed_prefix.pruv), which keeps the helper.
- R-6e-27 **Hash sets (LG1 G5).** `HashSet<K>` with `K` `i64` or `String` (any other key is
  `type/foreign_owned_type`; borrowed keys follow R-6g9-22) is a set of keys. `set_new::<K>() -> HashSet<K>` needs `! alloc`.
  `set_insert::<K>(inout P, k) -> bool` needs `! alloc`, returns true when `k` was not in the set, and proves
  `k in P || len(P) < 2^40` at the call. `set_remove::<K>(inout P, k) -> bool` returns true when `k` was in the set.
  `set_contains::<K>(s, k) -> bool` is pure and may appear in contracts; `len(s)` counts the keys. `P` is a
  place under the rules of `map_remove` (R-6e-7): a `let mut` local, an `inout` parameter or a field path of
  either; a missing `inout` is `type/inout_argument`. The verifier models a set as a map from `K` to an
  unused value, with the same length and membership facts as R-6e-7. Rust uses `std::collections::HashSet`
  with `P.insert(k)`, `P.remove(k)` and `s.contains(k)`, no copy of the set. String keys are borrowed as
  `&str` by `set_remove` and `set_contains`; `set_insert` stores an owned key, the moved `String` of a
  `move` or call argument, else a copy of the borrowed key (`.to_owned()`); when catalog preconditions are checked at run time the length check runs inline before the insert.
  Sets cannot be iterated, nested, used as map values or appear in a trusted signature. The LLVM backend
  (LG-SET-1) admits set locals with `set_new`, `set_insert`, `set_contains` and `len`: a `HashSet<String>` is the
  native string-keyed table of `HashMap<String, V>` (the key moved in, a borrowed `str` lookup) and a `HashSet<i64>`
  is the host `std::collections::HashSet` behind foreign adapters, plus `set_remove` on an i64 set. Since LG-MAP-L
  (2026-12-05) it also admits a set as a read parameter and as a fn result of a non-entry function, in the same
  layout (no copy). An internal `inout HashSet<i64>` or `inout HashSet<String>` parameter
  mutates that same handle. The caller retains ownership and the callee cannot replace the set.
  [Internal set mutations](tests/spec/lang53_bytes.pruv). An internal record can own a `HashSet<String>`
  alongside a vector. Its entries own the key bytes and the value slot is unused, including during a clone.
  The native table stays internal when the program also calls trusted Rust functions.
  [Both backends](tests/runtime/shadow_ei.pruv), [unbounded insert](tests/must_reject/shadow_ei_set.pruv).
  A set field with other keys and `set_remove` on a String set are `codegen/unsupported_type` ("... owned
  collection fields, which need the Rust backend", "set_remove needs the Rust backend"); a set in a `pub` entry
  signature is refused before codegen. Tests cover [LLVM locals](tests/spec/r6e_27_llvm.pruv),
  [LLVM parameter and result](tests/spec/r6e_27_llvm_param.pruv), [LLVM field](tests/spec/r6e_27_llvm_field.pruv),
  [runtime parameter and result, both backends](tests/runtime/lgmapl_set_param.pruv),
  [LLVM String remove](tests/spec/r6e_27_llvm_remove.pruv),
  [runtime, both backends](tests/runtime/lgset1_set.pruv), [i64 locals](tests/spec/r6e_27_i64.pruv), [String fields](tests/spec/r6e_27_field.pruv),
  [a false assert](tests/spec/r6e_27_assert.pruv), [missing alloc](tests/spec/r6e_27_alloc.pruv),
  [missing inout](tests/spec/r6e_27_inout.pruv), [bool key](tests/spec/r6e_27_key.pruv),
  [an inout parameter](tests/spec/r6e_27_inout_param.pruv), [unproven length](tests/spec/r6e_27_unbounded.pruv),
  [run-time results](tests/runtime/lg1_g5_set.pruv) and
  [LLVM](tests/spec/r6e_27_llvm.pruv); rejected uses: [iteration](tests/must_reject/lg1_2_b8_set_for.pruv),
  [a Vec element](tests/must_reject/lg1_2_b8_set_nested.pruv), [a map value](tests/must_reject/lg1_2_b8_set_map_value.pruv),
  [a trusted parameter](tests/must_reject/lg1_2_b8_set_trusted_param.pruv) and
  [a trusted result](tests/must_reject/lg1_2_b8_set_trusted_result.pruv).
  **Insertion-ordered walk (LMAPCF-G2).** Sets and maps stay unordered; a walk in insertion order goes through the
  library module `bench/l3/lib/ordset.pruv` (`mod ordset;`, `--lib bench/l3/lib`). `OrdSet` is a `HashSet<String>`
  plus a `Vec<String>` `order`; `OrdMap` is a `HashMap<String, String>` plus `order`. The order follows JS `Set` /
  `Map`: `os_add` / `om_set` append only a new key (a re-add or a value update keeps the first place, `om_set`
  replaces the value), and `os_remove` / `om_remove` drop the key from both, so a remove then re-add moves the key
  to the end. A walk is a plain `while` over `order` with `vec_get`; the struct invariant
  `forall i in 0..len(order): set_contains(set, order[i])` (`map_contains` for `OrdMap`) proves that every walked
  key is a member. Contracts may read a `Vec<String>` element as text (`order[i]`), and `string_from` keeps the
  key identity of its source text, so a key copied into the set is the key pushed on `order`. The LLVM backend
  refuses the module because `os_remove` calls `set_remove` on a String set
  (`codegen/unsupported_type`). Tests cover [the walk at run time](tests/spec/r6e_27_ordered_walk.pruv),
  [a wrong count](tests/spec/r6e_27_ordered_walk_wrong.pruv) and [LLVM](tests/spec/r6e_27_ordered_walk_llvm.pruv).
- R-6e-28 **Integer text (P17).** Three catalog functions parse and format `i64` text without macros.
  `str_parse_i64(t: str) -> Option<i64>` is pure (no effect, also for a literal argument) and gives the same result as Rust
  `t.parse::<i64>().ok()`: an optional single `+` or `-`, then one or more ASCII digits `0`-`9` (leading zeros allowed),
  nothing else; an empty text, a sign alone, any other byte (including non-ASCII UTF-8) or a value outside
  `i64::MIN..=i64::MAX` gives `None`. The verifier knows the exact result for texts of at most 19 digits after the
  sign (Horner value of the digit bytes, range checked); a longer digit run gives `None` or some `Some(v)` with `v`
  in `i64` range, chosen per call (two parses of one long text are not related). A narrower width is parsed with a range-checked cast of the `Some` value (`u8(v)` proves
  `0 <= v <= 255`, `verify/cast_range` otherwise). `t` may be `subview(t, lo, hi)` under R-6g6-3. `string_push_int(take s: String, x: i64) -> String` and
  `string_push_int_pad(take s: String, x: i64, w: i64) -> String` need `! alloc` and form the formatting builder
  together with `string_push_str` and `string_push_char` (each call appends to the moved `String`, left to right).
  `string_push_int` appends the decimal text of `x` (`-` for a negative value, no `+`), `string_push_int_pad`
  appends `x` padded with leading zeros to at least `w` digits. `w` must be an integer literal from 1 to 19
  (`type/int_text_width` otherwise; a missing width stays `type/arity` and a bool or text literal `type/type_mismatch`; any other
  expression, a variable of any type included, is `type/int_text_width`); the call proves `x >= 0` for the padded form and `len(s) + 20 <= 2^40` for
  both (`verify/call_requires`). The verifier establishes that the prefix `s` is kept, the result length is
  `len(s)` plus the digit count (plus one for a sign, at least `w` for the padded form) and every appended byte is
  a digit or the leading `-`; digit values are not modelled. In verified code the statement
  `s = string_push_int[_pad](move s, x[, w])` appends in place without the run-time checks (the proof carries them):
  Rust writes the digits of `x` into a 20-byte stack buffer and pushes them with `push_str` after a `push('-')` for a
  negative `x` (LMAPFN-P1). Elsewhere (unverified code, `--foreign-checks all`, a program with a trusted function) Rust uses `write!(s, "{}", x)` and
  `write!(s, "{:0pruv_w$}", x, pruv_w = w as usize)` on the moved `String` (no intermediate `String`; with
  `--foreign-checks all` the helper also keeps a copy of the input and rebuilds the suffix with `format!` to check the
  postcondition) and
  `t.parse::<i64>().ok()`. A wrong argument type is `type/type_mismatch`. The LLVM backend (LG-25, 2026-12-04) writes
  the text with an internal helper `@pruv_i64_text(x, w, out) -> len` into a 20-byte stack buffer (`w` is the literal
  width, 0 for the plain form) and appends it once, as Rust `write!` does (the same growth, no other allocation; the
  same `0 <= x` and `len(s) + 20 <= 2^40` checks); `str_parse_i64` is R-6e-28b.
  GAPFIX-18 (LMAPWD-G2): `string_push_uint(take s: String, x: usize) -> String` (`! alloc`) appends the unsigned
  decimal text of `x` (no sign; up to 20 digits) with the same `len(s) + 20 <= 2^40` obligation, the same kept prefix
  and digit-byte facts, and a digit count of 20 from `10^19`; `string_push_int` keeps its `i64` parameter. Rust writes
  the usize as `write!` does (the in-place statement form uses the same stack buffer); LLVM writes a value below
  `2^63` with `@pruv_i64_text` and a larger one as the text of `x / 10` followed by the digit `x % 10`
  ([runtime](tests/runtime/g18_rt_string_push_uint.pruv)). Tests cover
  [parse results](tests/spec/r6e_28_parse.pruv), [the builder at run time on both backends](tests/spec/r6e_28_text.pruv),
  [a narrow parse](tests/spec/r6e_28_narrow.pruv), [a str view](tests/spec/r6e_28_view.pruv),
  [result lengths](tests/spec/r6e_28_length.pruv), [a literal with no effect](tests/spec/r6e_28_parse_literal.pruv); rejected uses: [a variable width](tests/spec/r6e_28_width_var.pruv),
  [width 20](tests/spec/r6e_28_width_range.pruv), [width 0](tests/spec/r6e_28_width_zero.pruv),
  [a negative padded value](tests/spec/r6e_28_pad_negative.pruv), [unproven room](tests/spec/r6e_28_room.pruv),
  [a str argument](tests/spec/r6e_28_wrong_arg.pruv), [a bool argument](tests/spec/r6e_28_bool_arg.pruv),
  [a wrong parse value](tests/spec/r6e_28_parse_wrong.pruv), [a sign alone](tests/spec/r6e_28_parse_plus_only.pruv),
  [i64::MAX + 1](tests/spec/r6e_28_parse_max.pruv), [a narrow value out of range](tests/spec/r6e_28_narrow_reject.pruv),
  [past 19 digits](tests/spec/r6e_28_parse_long.pruv), ["256" to u8](tests/spec/r6e_28_narrow_256.pruv),
  [padded room](tests/spec/r6e_28_room_pad.pruv), [a missing width](tests/spec/r6e_28_width_arity.pruv),
  [a bool width](tests/spec/r6e_28_width_bool.pruv), [missing alloc](tests/spec/r6e_28_effect.pruv),
  [missing alloc, padded](tests/spec/r6e_28_effect_pad.pruv) and LLVM ([decimal](tests/spec/r6e_28_llvm.pruv),
  [padded](tests/spec/r6e_28_llvm_pad.pruv)).
- R-6e-28b **`str_parse_i64` on LLVM (SD-LANG-5, 2026-12-01).** The LLVM backend lowers `str_parse_i64(t)` to an
  internal helper `@pruv_parse_i64(data, len) -> {i1, i64}` over the bytes of the `str` (a parameter, a String
  place or a `subview`), with no copy and no allocation. It follows Rust `str::parse::<i64>`: an optional leading
  `+` or `-`, then one or more ASCII digits and nothing else; the empty text, a sign alone, any other byte and a
  value outside i64 give `None` (the magnitude is accumulated in i128 and stops above 2^63, so `-9223372036854775808`
  parses). The proof story is R-6e-28 unchanged. Tests: [accept](tests/spec/r6e_28b_llvm_parse.pruv),
  [runtime both backends with edge texts](tests/runtime/sdl5_rt_parse_i64.pruv), rejected:
  [a parsed value claimed non-negative](tests/spec/r6e_28b_llvm_parse_wrong.pruv).
- R-6e-29 **Owned `String` in the Some / Ok position (SD-LANG-1, 2026-12-01).** `Option<String>`,
  `Result<String, E>` and `Result<Option<String>, E>` are types of a local, parameter and result; `Option<String>`
  is also a non-generic struct field type (`created: Option<String>`; a `Result<String, E>` field is
  `type/foreign_owned_type`). A struct with such a field, or with a field of such a struct, is not `Copy`: Rust
  derives `Clone`, copies it with `clone` and lends it as `&T`, like a struct with a `String` field. They are built with explicit type arguments (`Some::<String>(s)`,
  `None::<String>`, `Ok::<Option<String>, E>(o)`) and owned like the LG11 E2 `Result<T, String>`: the constructor
  moves its argument, a `match` consumes the scrutinee and moves the payload into the `Some(s)` / `Ok(o)` binder,
  an `Option<String>` read parameter is matched as a borrowed view (R-6e-31h, `take o: Option<String>` is consumed; a
  `match` of a read `Result<String, E>` / `Result<Option<String>, E>` parameter stays `type/foreign_move`), and a use after
  a move is `type/foreign_move`. A tuple component of a private function parameter (`(i64, Option<String>)`) is accepted
  as a value (R-6e-31a). A non-generic enum may own an `Option<String>` payload (R-6f-3).
  An owned `Vec<Option<String>>` uses plain Rust optional slots. `vec_new`, `vec_with_capacity`, `len` and
  `vec_push` work as for owned text. Push moves the option. A direct match on `vec_get::<Option<String>>(v, i)`
  borrows the slot with `.as_deref()` and binds the Some payload as `str`. The checker rejects
  [copying a slot](tests/spec/bm25d_copy.pruv) with `type/foreign_owned_type` and
  [overlapping mutation](tests/spec/bm25d_alias.pruv) with `type/recursive_borrow`. Use
  `replace(inout v[i], value)` to take the old option, or assign through a `vec_at_mut` slot to drop it.
  A Rust host entry read parameter borrows the vector as `&Vec<Option<String>>`. Its length counts every slot,
  including `None`. Host ownership transfer and contract indexing are `type/foreign_owned_type`, as are
  `Option<Option<String>>` and generic declaration arguments of this owned option type.
  LLVM stores [these internal vectors](tests/spec/bm25d_vec_llvm.pruv) with inline tagged slots.
  See [host input](tests/runtime/lang51_read.pruv).
  `Option<str>` is `type/type_argument`. Rust prints `Option<String>` / `Result<Option<String>, E>` and passes a
  read parameter as `&Option<String>`. The proof story is the LG11 one: the verifier models the value as an
  Option / Result of a `String` value, and the ownership pass (not the verifier) rules out a use after a move. LLVM
  (SD-LANG-10): the option is its tag followed by the inline `String` owner; clone, drop, the constructor move, contracts
  over `some_val` and the owned `match` / `if let` run, so the R-6e-29 runtime samples run on both backends. The
  error next to an owned Ok payload may be an integer, a bool, or a plain value enum / struct (LG-LLVM-5, textout G3):
  it is stored by value after the owner and has no drop. A `String` error there stays `codegen/unsupported_type` on LLVM.
  Tests: [enum payload](tests/spec/r6e_29_enum_payload.pruv), [Result field](tests/spec/r6e_29_result_field.pruv), [not Copy](tests/spec/r6e_29_record_not_copy.pruv), [runtime](tests/runtime/r6e_29_string_value.pruv), [accept](tests/spec/r6e_29_owned_value.pruv),
  [rejects](tests/spec/r6e_29_reuse_after_match.pruv), [ctor move](tests/spec/r6e_29_ctor_moves.pruv),
  [read param](tests/spec/r6e_29_read_param_match.pruv), [Vec element](tests/spec/r6e_29_vec_elem.pruv),
  [nested Option](tests/spec/r6e_29_nested_option.pruv), [LLVM value error](tests/spec/r6e_29_llvm_value_error.pruv),
  [LLVM String error](tests/spec/r6e_29_llvm_owned_error.pruv).
- R-6e-29a **Boxed UTF-8 text.** In the absence of a user declaration named `Box`, `Box<str>` is immutable
  owned text. The builtins follow the source-to-destination naming of `str_into_string`.
  `string_into_boxed_str(move s)` takes a String and requires `! alloc` because removing spare capacity
  may reallocate. `boxed_str_into_string(move b)` takes the box without allocation. Both preserve the length
  and every byte. An owned call result may also be passed directly. [Reuse after move](tests/spec/bm25d_box_move.pruv)
  is `type/foreign_move`. A [String mutation](tests/spec/bm25d_box_mut.pruv) is `type/type_mismatch`.
  Internal functions can use the box as a binding, field, parameter, result, vector element, optional text
  slot (R-6e-29) or map key (R-6e-5, including Fx). Reads borrow its `str` view, including comparisons,
  `len`, byte indexing, `string_byte` and lookup by `ref str`. Insertion takes the owned key. Rust emits
  [Box<str> and Vec<Option<Box<str>>>](tests/spec/bm25d_box.pruv) directly. LLVM stores a
  [boxed string](tests/spec/bm25d_box_llvm.pruv) as a pointer and byte length. Conversion shrinks
  excess capacity. The native table uses the length as the capacity of an inserted boxed key.
- R-6e-29b **Untyped constructors of an owned `String` value (SD-LANG-2, 2026-12-01).** Where the expected type
  (a `let` annotation, a `return`, an argument, a field, an assignment target or an enclosing constructor's payload)
  is `Option<String>`, `Result<String, E>` or `Result<Option<String>, E>`, an untyped `Some(x)` / `None` / `Ok(x)` /
  `Err(e)` takes the expected type arguments, as Rust infers them: `return Ok(Some(string_new()));` is
  `Ok::<Option<String>, E>(Some::<String>(string_new()))`. Everything else is R-6e-29 (the constructor moves its
  argument, so a later use is `type/foreign_move`). Without such an expected type an untyped constructor keeps the
  legacy `i64` meaning (`match Some(s) { .. }` with `s: String` is `type/type_mismatch`). `Option<str>` stays
  `type/type_argument`: the Rust form `fn f(x: i64) -> Option<&str>` needs a lifetime tied to a borrowed input
  (rustc E0106), so it is not the same form. LLVM: as R-6e-29 (llvm_pending).
  Tests: [accept](tests/spec/r6e_29b_untyped_ctor.pruv), [moves](tests/spec/r6e_29b_untyped_moves.pruv),
  [no expected type](tests/spec/r6e_29b_no_expected.pruv), [runtime](tests/runtime/r6e_29b_untyped_ctor.pruv).
- R-6e-29c **`some_val` / `ok_val` of an owned `String` payload in a contract (SD-LANG-2, 2026-12-01).** In a
  `requires` / `ensures` of a function with an `Option<String>` or `Result<String, E>` parameter, `some_val(o)` /
  `ok_val(r)` is the `String` payload as a string value (`len(some_val(o))` and the other string reads). The
  runtime check (`--no-verify` calls of internal functions; a root `pub fn` cannot take `Result<String, E>`,
  `type/entry_signature`, but may take a read `Option<String>` on Rust, R-6f-15) borrows the payload (`o.as_ref().map(|s| s.as_str())`) and never moves
  the parameter; `some_val` of `None` / `ok_val` of `Err` is the usual undefined-requires failure. Before this row
  the Rust backend reported `internal/internal_error` "unsupported array expression in contract". Using the payload
  as an integer is `type/type_mismatch`. The proof story is unchanged (the verifier already models the payload).
  LLVM: as R-6e-29 (llvm_pending).
  Tests: [accept](tests/spec/r6e_29c_some_val_contract.pruv), [integer use](tests/spec/r6e_29c_some_val_int.pruv),
  [runtime](tests/runtime/r6e_29c_some_val_contract.pruv).
- R-6e-30 **Enum equality in code (SD-LANG-3, 2026-12-01).** `==` / `!=` in code compare two values of a
  non-generic, non-recursive, non-borrowing user enum whose payload fields are `i64`, `u64`, `bool` or such enums (`i64`
  and, since SD-LANG-39F / GAPFIX-11, `u64` and `usize` (R-6e-33a) are the only integers an enum payload field can declare; `u8` / `u32` / ... fields are
  `type/small_int_unsupported` at the declaration)
  (unit-variant enums such as `enum Reject { InvalidPacket, InputTooLarge }` first), like hand Rust
  `#[derive(PartialEq)]`: equal tags, then the active variant's fields. Other types keep `type/eq_type`: recursive or
  generic enums, enums with struct, `f64`, array, `str` or `Vec` payloads (a `HashMap` payload is already
  `type/foreign_owned_type` at the declaration) and structs; `Option` / `Result` values are R-6e-30c. Proof story: the verifier already models enum values as
  datatypes, so the code `==` is the contract datatype equality (an `ensures` over it is proved or refuted as usual).
  Rust prints `a == b` on the derived `PartialEq`; LLVM compares the tags and, under the same tag, the variant's
  fields (also in the union layout) (done, both backends at runtime).
  Tests: [accept](tests/spec/r6e_30_enum_eq.pruv), [wrong ensures](tests/spec/r6e_30_wrong_ensures.pruv),
  [recursive](tests/spec/r6e_30_recursive.pruv), [generic](tests/spec/r6e_30_generic.pruv),
  [struct payload](tests/spec/r6e_30_struct_payload.pruv), [runtime](tests/runtime/r6e_30_enum_eq.pruv).
- R-6e-30c **`Option` / `Result` equality in code (SD-LANG-5, 2026-12-01).** `==` / `!=` in code also compare two
  `Option<T>` or `Result<T, E>` values whose payloads are integers, `bool`, `()`, R-6e-30 enums or such `Option` /
  `Result` again (`env_check(n) == Ok(())`, `o == p` for `Option<i64>`), like Rust's derived `PartialEq`: equal tags,
  then the active payload (a `None` payload is not compared). An untyped constructor on the right takes the left
  type (R-6e-30b). Other payloads keep `type/eq_type` (a struct, `f64`, an array or `str`; a `String` or collection
  payload is "collections cannot be compared"); `Result<i64, i64>` and `Result<T, i64>` still take the legacy
  integer-result path and are `type/eq_type` (SD-LANG-6). Proof story: the code `==` is the contract datatype equality, as in
  R-6e-30. Code: Rust `(r == Ok::<(), Reject>(()))`; LLVM compares the tag and, under `Some` / the same tag, the
  payload (the built-in `Option<i64>` pair and the generic layout). Tests: [accept](tests/spec/r6e_30c_option_eq.pruv),
  [Result<(), E>](tests/spec/r6e_30c_result_eq.pruv), [Option of an enum](tests/spec/r6e_30c_option_enum_eq.pruv),
  [String payload](tests/spec/r6e_30c_option_string.pruv), [runtime both backends](tests/runtime/sdl5_rt_option_eq.pruv),
  [nested Option and Result<i64, E> at run time](tests/runtime/sdl5_rt_option_eq_nested.pruv),
  rejected: [a struct payload](tests/must_reject/sdl5_option_eq_struct.pruv), a
  [wrong ensures](tests/must_reject/sdl5_option_eq_wrong.pruv).
- R-6e-30b **Untyped constructors take the expected type arguments (SD-LANG-3, 2026-12-01).** Where a typed
  `Option<X>` or `Result<X, E>` is expected (a `let` annotation, a `return`, an argument of a program function, a field, an
  assignment target or an enclosing constructor's payload), an untyped `Some(x)` / `None` / `Ok(x)` / `Ok(())` / `Err(e)` takes
  the expected type arguments, as Rust infers them: `return Err(Reject::InvalidPacket);` in a
  `fn f(..) -> Result<(), Reject>` is `Err::<(), Reject>(Reject::InvalidPacket)`, and the payload is checked against
  `X` / `E` (`Err(3)` there is `type/type_mismatch`). R-6e-29b (`String`) and R-6p-5d (`Option<u16>`) are the earlier
  cases of this row. The legacy `Option<i64>` / `Result<i64>` forms are unchanged. Proof story and LLVM: the same as
  the typed constructor. Not covered: an argument of a library builtin in a contract (`map_updated::<i64, Option<bool>>(m,
  m0, 1, None)` checks `None` before the expected type is known and stays `type/type_mismatch`; write `None::<bool>`;
  SD-LANG-4).
  Tests: [accept](tests/spec/r6e_30b_untyped_ctor.pruv), [wrong payload](tests/spec/r6e_30b_wrong_payload.pruv),
  [runtime](tests/runtime/r6e_30_enum_eq.pruv).
- R-6e-31 **Owned array or `Vec` in the Some position (SD-LANG-6, 2026-12-01).** `Option<[i64]>`, `Option<[u8]>`,
  `Option<Vec<i64>>` and `Option<Vec<bool>>` are types of a local, parameter, result and non-generic struct field, owned
  exactly like the R-6e-29 `Option<String>`: the constructor (typed `Some::<[i64]>(a)` / `None::<Vec<i64>>`, or untyped
  under an expected type as in R-6e-29b) moves its argument (an array argument follows the G2 buffer source rule of a
  struct field: `move`, `alloc()`, `copy()` or a call; `Some(s.a)` straight from a field is `type/array_alias`), a `match` consumes the scrutinee and moves the payload into
  the `Some(t)` binder (an array binder is read-only: `t[0] = 5` is `type/immutable`; R-6e-31b below moves it on), a read parameter is matched as a borrowed view (R-6e-31h, `Option<Vec<T>>` since SD-LANG-14; the binder cannot be returned or moved; `take o: Option<[i64]>` is consumed), a use after a move is
  `type/foreign_move`, and a struct holding such a field is not `Copy` (Rust derives `Clone`, copies with `clone`, lends
  `&T`; copying such a struct out of a borrowing struct needs `! alloc`, see R-6e-31c). A tuple component (`(i64, Option<[i64]>)`) is accepted as a value but its payload cannot be taken out
  (`type/foreign_borrow`). A contract over such an option is R-6e-31a. Every other position stays rejected: `Option<Option<[i64]>>`, `Result<[i64], E>`, `Result<Option<[i64]>, E>`
  and a generic declaration argument are `type/type_argument` (`W<Option<Vec<i64>>>` is `type/foreign_owned_type`); a field of a generic declaration is `type/field_type`; an enum payload and a collection element are
  `type/foreign_owned_type`. `Option<[u16]>` is R-6e-31d, and an
  `Option` of a plain collection struct (`Option<Plan>`) is R-6e-31g; of a struct with a view field it stays `type/type_argument`.
  `[f64]`, `Vec<f64>` and `Vec<String>` payloads are R-6e-31f.
  Rust prints `Option<Vec<i64>>` for both payloads (a Pruv `[i64]` is a Rust `Vec<i64>`). Proof story: the verifier
  models the payload as the same buffer value (length and element array) as an array or `Vec` local, so `len(t)` and
  `t[i]` of the `Some(t)` binder carry the facts of the value that was moved in; the ownership pass rules out a use after
  a move. LLVM (SD-LANG-10): `[i64]` / `Vec<i64>` / `[u16]` payloads use the R-6e-29 inline-owner layout and run
  (R-6e-31a contracts, R-6e-31d, R-6e-31e field match included, [if let](tests/runtime/sdl10_llvm_owned_if_let.pruv));
  the R-6e-31f payloads `[f64]` and `Vec<f64>` run (SD-LANG-33); `Vec<String>` runs (SD-LANG-32).
  Tests: [accept](tests/spec/r6e_31_owned_buffer.pruv), [not Copy](tests/spec/r6e_31_record_not_copy.pruv),
  [runtime](tests/runtime/r6e_31_owned_buffer.pruv), rejected: [use after move](tests/spec/r6e_31_reuse_after_move.pruv),
  [read parameter](tests/spec/r6e_31_read_param_match.pruv), [enum payload](tests/spec/r6e_31_enum_payload.pruv),
  [nested Option](tests/spec/r6e_31_nested_option.pruv), [Ok position](tests/spec/r6e_31_result_ok.pruv),
  [Vec element](tests/spec/r6e_31_vec_elem.pruv), [wrong ensures](tests/must_reject/sdl6_option_buffer_wrong.pruv),
  [index past the payload length](tests/must_reject/sdl6_option_buffer_oob.pruv),
  [field source](tests/spec/r6e_31_field_source.pruv), [generic field](tests/spec/r6e_31_generic_field.pruv).
- R-6e-31a **Contracts over an owned array / `Vec` payload (SD-LANG-7, 2026-12-01).** `is_some(o)`, `len(some_val(o))`
  and `some_val(o)[i]` of an R-6e-31 option are contract terms. A Rust-checked contract (`--no-verify`, or a clause the
  verifier leaves to the runtime) reads the payload through a shared borrow: the option mirrors to `Option<&[T]>`
  (`o.as_deref()`) for an array payload and `Option<&Vec<T>>` (`o.as_ref()`) for a `Vec` payload, and `some_val` of
  `None` stops with "some_val of None", so the contract never moves or copies the buffer. A root host entry cannot take
  or return such an option as a parameter or result type (except a read `Option<[u16]>` parameter, R-6f-11, a read `Option<String>` parameter, R-6f-15, a direct `Option<[u8]>` result (R-6f-3a), and the direct vector options in R-6f-23 and R-6e-31m) (`type/entry_signature`;
  since SD-LANG-8 the walk descends into type arguments, tuple components and struct fields, so a parameter
  `(i64, Option<[i64]>)` or a struct holding an R-6e-29 / R-6e-31 option field outside R-6p-21 is `type/entry_signature` too; an
  explicit first `inout` state struct is exempt as before). A constructor in a contract
  (`Some::<[T]>(a)`, `None::<[T]>`) builds the same borrowed mirror. Proof story: the same buffer
  value as R-6e-31 (length and elements of the moved-in payload); a caller must prove the precondition
  (`verify/call_requires`). LLVM: `codegen/unsupported_type` (llvm_pending, like R-6e-31).
  Tests: [accept](tests/spec/r6e_31a_contract_ok.pruv), [runtime](tests/runtime/r6e_31a_contract.pruv),
  [constructors](tests/runtime/r6e_31a_ctor.pruv), [None stop](tests/runtime/r6e_31a_none.pruv),
  [nested non-entry parameter](tests/spec/r6e_31a_entry_inner_ok.pruv), [first inout state](tests/spec/r6e_31a_entry_state_ok.pruv),
  rejected: [root entry](tests/spec/r6e_31_entry_option.pruv), [root result](tests/spec/r6e_31a_root_result.pruv),
  [tuple parameter](tests/spec/r6e_31a_entry_nested.pruv), [struct parameter](tests/must_reject/sdl8_entry_struct_option.pruv),
  [nested struct with Option<String>](tests/must_reject/sdl8_entry_nested_string.pruv), [result struct](tests/must_reject/sdl8_entry_result_struct.pruv),
  [unproved payload length](tests/must_reject/sdl7_option_buffer_requires.pruv).
- R-6e-31b **Moving the Some binder of an owned buffer (SD-LANG-7).** The `match` of R-6e-31 consumes the option, so the
  `Some(t)` binder owns the payload for both payload kinds: an array binder moves on with `move t` like a `Vec` binder
  (Rust `Some(t) => keep(t)`, no copy); it stays read-only (`t[0] = 5` is `type/immutable`), and a use after the move is
  `type/foreign_move`. Proof story: the moved value carries the payload's buffer facts. LLVM: as R-6e-31.
  The option must be a parameter, a local or (R-6e-31e) a field of a record held by value to be consumed: `match s.o` on
  an option field of a borrowed struct is an R-6e-31h view (SD-LANG-14 for `Vec<T>` payloads), whose binder cannot be
  moved on: `move t` of a `Vec` binder is `type/foreign_move`, returning it as is `type/foreign_borrow`, moving an array
  binder `type/array_alias`.
  Tests: [accept](tests/spec/r6e_31b_binder_move.pruv), [runtime](tests/runtime/r6e_31a_contract.pruv), rejected: [use after move](tests/spec/r6e_31_binder_reuse.pruv),
  [move in one branch](tests/spec/r6e_31b_branch_move.pruv), [binder write](tests/spec/r6e_31b_binder_write.pruv),
  [field match](tests/spec/r6e_31b_field_match.pruv).
- R-6e-31c **Copy effect of an owned payload field (SD-LANG-7).** A copy of a borrowing struct (one with `ref` fields)
  that also holds an R-6e-29 `Option<String>` or R-6e-31 `Option<[T]>` / `Option<Vec<T>>` field clones the payload
  buffer, so it needs `! alloc` like an owned `String` / array field (`effect/missing_effect` without it); before
  SD-LANG-7 only `Result<T, String>` fields counted.
  Tests: [accept](tests/spec/r6e_31_copy_alloc_ok.pruv), rejected: [array payload](tests/spec/r6e_31_copy_alloc.pruv),
  [String payload](tests/spec/r6e_29_copy_alloc.pruv), [Vec payload](tests/spec/r6e_31c_vec_copy.pruv).
- R-6e-31d **`Option<[u16]>` (SD-LANG-7).** `[u16]` is accepted as the payload of `Option` (only there: `Result<[u16], E>`,
  `Vec<[u16]>` and generics stay `parse/small_int_unsupported`, and a trusted rust fn parameter is
  `type/small_int_unsupported`), with every R-6e-31 / R-6e-31a / R-6e-31b rule, including the positions R-6e-31 rejects
  (`Option<Option<[u16]>>` is `type/type_argument`, `Vec<Option<[u16]>>` is `type/foreign_owned_type`); a turbofish
  constructor `Some::<[u16]>` / `None::<[u16]>` is accepted too. Rust prints `Option<Vec<u16>>`.
  Proof story: the payload is the R-6e-31 buffer value whose elements carry the `[u16]` range `0..=65535`.
  LLVM: as R-6e-31 (llvm_pending). Tests: [accept](tests/spec/r6e_31d_u16.pruv),
  [runtime](tests/runtime/r6e_31d_u16.pruv), rejected: [Ok position](tests/spec/r6e_31d_u16_result.pruv),
  [index past the payload length](tests/must_reject/sdl7_option_u16_oob.pruv), [Vec element](tests/spec/r6e_31d_vec_elem.pruv),
  [user generic](tests/spec/r6e_31d_generic.pruv), [nested option](tests/spec/r6e_31d_nested.pruv),
  [collection element](tests/spec/r6e_31d_collection.pruv), [trusted parameter](tests/spec/r6p_6_host_reject_foreign_u16.pruv).
- R-6e-31e **Moving an owned option field out of an owned record (SD-LANG-8, 2026-12-01).** `match t.plan { .. }`
  and `let p: Option<String> = move t.plan;` on an R-6e-29 / R-6e-31 option field of a record held by value (a local or a
  `take` parameter) move the field out as a partial move (R-6g8-5): the record's other fields stay readable, a second
  use of the field, a use of the whole record (pass, return, copy) and a move inside a loop of a field of a record
  owned outside the loop that reaches the next iteration without being restored are `type/foreign_move` /
  `type/foreign_loop_move`. On an `inout` parameter a `match` of the field is `type/foreign_borrow` ("borrowed
  alias"), on a read parameter it is the R-6e-31h borrowed view, and `move t.plan` follows the G-R09-4 field move rule of a `String` field: the field must be reassigned by
  the next statement (`type/foreign_move` otherwise, and a read parameter cannot be reassigned), so an `inout` move and
  restore is accepted (Rust `::std::mem::take(&mut t.plan)`). An option field can be restored directly with `None`. A tuple component (`match t.1`) is not a field move: of
  an owned tuple it stays `type/foreign_borrow` (R-6e-31), of a read tuple parameter it is an R-6e-31h view. Rust `match t.plan { Some(s) => .. }` (a Rust partial move, no clone).
  Proof story: the field's value is the same option value the verifier already tracks for the record field; the
  ownership pass marks the path `t.plan` dead, as for a moved `String` field. LLVM: as R-6e-29; `String` payload
  fields run on LLVM ([runtime](tests/runtime/r6e_31e_field_match.pruv)), other payloads are llvm_pending.
  Tests: [accept](tests/spec/r6e_31e_field_match.pruv), [buffer field](tests/spec/r6e_31e_buffer_field.pruv),
  [inout move and restore](tests/spec/r6e_31e_inout_restore.pruv), [runtime](tests/runtime/r6e_31e_field_match.pruv), rejected:
  [field reuse](tests/spec/r6e_31e_field_reuse.pruv), [field reuse after match](tests/must_reject/sdl8_field_match_reuse.pruv),
  [tuple component](tests/spec/r6e_31e_tuple_component.pruv), [read parameter move](tests/spec/r6e_31e_read_move.pruv), [whole record after the move](tests/must_reject/sdl8_field_match_whole.pruv),
  [inout parameter](tests/must_reject/sdl8_field_match_inout.pruv),
  [move in a loop](tests/must_reject/sdl8_field_match_loop.pruv).
- R-6e-31f **`Option<[f64]>`, `Option<Vec<f64>>`, `Option<Vec<String>>` (SD-LANG-8, 2026-12-01).** These payloads are R-6e-31
  owned buffers with every R-6e-31 / 31a / 31b / 31c rule and the same rejected positions (`Option<Option<[f64]>>`,
  `Result<[f64], E>` and a user generic argument are `type/type_argument`, a field of a generic declaration is
  `type/field_type`, an enum payload, a collection element and an option nested in a struct field type are
  `type/foreign_owned_type`). Elements of a `Vec<String>` payload follow the existing `Vec<String>` rules: `v[i]` in code
  is `type/contract_only`, `some_val(o)[i]` in a contract is `type/foreign_owned_type`, and the borrowed read
  `vec_get::<String>(v, i)` (under its length precondition) is accepted; `len` is a term. Rust `Option<Vec<f64>>` / `Option<Vec<String>>`, contract
  mirrors `o.as_deref()` / `o.as_ref()`. Proof story: the payload is the R-6e-31 buffer value; `[f64]` / `Vec<f64>`
  elements are the existing f64 element values (P18a), so `t[i]` of the binder needs a proved index bound
  (`verify/index_oob`) and `some_val(o)[i]` in a contract needs `len(some_val(o)) > i` first (`verify/contract_domain`).
  LLVM: the f64 payloads run (SD-LANG-33, [runtime](tests/runtime/r6e_31f_more_elems.pruv)). `Vec<String>` (SD-LANG-32): an owned
  `Vec<String>` is a native vector header whose slots are `(ptr, len, cap)` String buffers; its drop frees each live
  element then the buffer, `vec_clear` frees each element and keeps the buffer (length 0, as Rust `clear`), `vec_reserve`
  grows the buffer once, `vec_drain` frees only the removed elements, a clone deep-copies each element's
  bytes, and `vec_get::<String>` is a `str` view of the slot. An `Option<Vec<String>>` drop calls the vector drop; allocation balance matches the Rust backend
  ([Vec<String> runtime](tests/runtime/sdl32_rt_vec_string.pruv), [Option<Vec<String>> runtime](tests/runtime/sdl32_rt_opt_vec_string.pruv),
  [field, full drain, reserve](tests/runtime/sdl32_rt_vec_string_more.pruv)).
  A trusted Rust function returning `Vec<String>` has no LLVM ABI and stays `codegen/unsupported_type`
  ([trusted result](tests/spec/r6g9_10_llvm.pruv)).
  Tests: [accept](tests/spec/r6e_31f_more_elems.pruv), [Vec<String> borrowed read](tests/spec/r6e_31f_vecstr_get.pruv), [runtime](tests/runtime/r6e_31f_more_elems.pruv), rejected: [index past the payload length](tests/spec/r6e_31f_f64_oob.pruv),
  [contract index without a length](tests/must_reject/sdl8_option_contract_domain.pruv),
  [index past the payload length, must_reject](tests/must_reject/sdl8_option_f64_oob.pruv),
  [Ok position](tests/must_reject/sdl8_option_f64_result.pruv), [generic argument](tests/must_reject/sdl8_option_f64_generic_arg.pruv),
  [generic field](tests/must_reject/sdl8_option_f64_generic_field.pruv), [nested option parameter](tests/must_reject/sdl8_option_f64_nested_opt.pruv),
  [use after move](tests/must_reject/sdl8_option_vecstr_reuse.pruv), [nested option](tests/must_reject/sdl8_option_vecf64_nested.pruv),
  [Vec element](tests/must_reject/sdl8_option_f64_elem.pruv), [enum payload](tests/must_reject/sdl8_option_vecstr_enum.pruv).
- R-6e-31f-1 **Mixed borrowed and owned `Vec<String>` in one function (SD-LANG-33, 2026-12-03).** One body may hold a
  `Vec<String>` local, borrowed `vec_get::<String>` views of its slots, an owned `String` copied from such a view through a
  user function with a `str` parameter, and the same vector inside a record field that is cloned, cleared, pushed and
  drained in place. A slot view can also supply the source text to `string_from` or `string_push_str` directly.
  An owned destination rejects a slot view with `type/foreign_owned_type`, and a field moved out of an owned record cannot be read again before
  it is reassigned (`type/foreign_move`; since SD-LANG-34 R-6g8-5b the move itself needs no restore, as in Rust). Nothing new is assumed: the view, clone and drop rules are R-6e-31f; allocation
  balance is compared on the LLVM backend (the Rust run checks the output only). Tests: [runtime](tests/runtime/sdl33_rt_vec_string_mixed.pruv), rejected:
  [slot view in an owned position](tests/must_reject/sdl33_vecstr_elem_owned_arg.pruv),
  [moved field read again](tests/must_reject/sdl33_vecstr_field_move_kept.pruv); spec rows (SD-LANG-39F, tracked by
  tests/spec_trace.py since its rule pattern takes the `-1` sub-row): [accept](tests/spec/r6e_31f1_mixed_vec_string.pruv),
  [reject](tests/spec/r6e_31f1_elem_owned_arg.pruv).
- R-6e-31g **`Option<P>` of a plain collection struct (SD-LANG-10, 2026-12-01).** `P` is a non-generic, non-recursive
  struct whose fields are all owned (`String`, owned arrays, `Vec` of `i64` / `bool` / owned aggregates, nested plain
  collection structs, or an `Option` of another such struct or of a non-recursive plain owned enum). An internal
  enum may have both a `String` variant and a value variant carrying `Result<i64>`. Copying the enclosing record
  clones the active owned payload, and dropping the record releases it. Host entry layout eligibility is checked
  separately. A direct `Option<String>` variant payload follows R-6e-29.
  A runtime precondition can test `is_some` on a read parameter and inspect the guarded payload in place.
  For example, `requires is_some(icons) ==> len(some_val(icons).file) < 100` does not copy the record or
  access its fields on the absent branch. The same guard permits a variant test on an optional owned enum.
  [Nested optional enum and copy after source drop](tests/spec/lang37_optional_turn.pruv).
  A field that is a view (`str`, `[T]` borrowed) or generic keeps
  `P` out. `Option<P>` is then an owned payload type in a parameter, a return, a local and a struct field, `Some(p)` moves
  `p` (since SD-LANG-14 without `! alloc`, R-6e-31j), `match o { Some(p) => .., None => .. }` binds the owned record, and a record field of type `Option<P>` follows
  R-6e-31e. A `match` on an owned local (or a field path of one) moves the payload into the binder, so a later use of
  the option, a second `match` or a `match` in a loop body is `type/foreign_move` / `type/foreign_loop_move`; a `match`
  on a read parameter borrows. Copying the option (`let b = o` after which `o` is read again) or passing it to a read
  parameter clones / borrows it exactly like `P` (Rust `o.clone()` / `&Option<P>`); the clone needs `! alloc`
  (`effect/missing_effect`). A use after `Some(p)`, a `move` or a field move is `type/foreign_move`. A `take o: Option<P>`
  parameter consumes the option (SD-LANG-13, R-6e-31i below). Rejected positions stay those of R-6e-31:
  Except for the root entry result in R-6f-16, `Result<P, E>` and a user generic argument are `type/type_argument`, a collection element (`Vec<Option<P>>`) and an
  enum payload are `type/foreign_owned_type`, and `Option<V>` of a struct with a view field is `type/type_argument`. Rust `Option<P>`. Proof story: the payload is the record value with its
  R-6e-31 buffers; the binder's fields carry their existing length/element facts, so reads need the usual index and range
  obligations. LLVM: runs (the payload is the existing owned-record layout behind the option tag), also for a `take`
  parameter of type `Option<P>` (R-6e-31i, SD-LANG-18).
  Tests: [accept](tests/spec/r6e_31g_option_struct.pruv), [runtime](tests/runtime/r6e_31g_option_struct.pruv),
  rejected: [use after move](tests/spec/r6e_31g_moved.pruv), [use after move, must_reject](tests/must_reject/sdl10_opt_struct_moved.pruv),
  [Ok position](tests/must_reject/sdl10_opt_struct_result.pruv), [Vec element](tests/must_reject/sdl10_opt_struct_vec.pruv),
  [view field](tests/must_reject/g9_ext_in_option.pruv), [Some(p) reuse](tests/must_reject/sdl10_opt_struct_some_reuse.pruv),
  [match twice](tests/must_reject/sdl10_opt_struct_match_twice.pruv), [match in a loop](tests/must_reject/sdl10_opt_struct_match_loop.pruv),
  [field match then whole](tests/must_reject/sdl10_opt_struct_field_then_whole.pruv),
  [enum payload](tests/must_reject/sdl10_opt_struct_enum_payload.pruv), [clone without alloc](tests/must_reject/sdl10_opt_struct_copy_alloc.pruv).
  SD-LANG-11 (2026-12-01): a field path of an owned local moves only that field, as the emitted Rust partial move does:
  `Some(w.p)` and a value-form `match h.o { .. }` mark the path moved, so a later use of the field or of the whole record
  is `type/foreign_move` (in a loop body `type/foreign_loop_move`); `Some(p)` of a read parameter (or a field of one) is
  `type/foreign_move`, also in a function without `! alloc`: the ownership reason is reported before a missing effect
  (SD-LANG-13, A10; [reason order](tests/spec/r6e_31g_some_read_no_alloc.pruv), [must_reject](tests/must_reject/sdl13_some_read_no_alloc.pruv)). The `Some(p)` binder of a consumed owned option owns the record, so `match p.inner { .. }` inside
  the arm moves `p.inner` and a later whole use of `p` is `type/foreign_move` (also for a `String` field). An owned option
  in a tuple component (`match t.1`) cannot be moved out (`type/foreign_borrow`, R-6e-31). GAPFIX-18 (LMAPVZ-G1 =
  LMAPWE-G1): a statement match on an `Option<R>` / `Option<E>` (R, E own storage) that is a read parameter, a `ref` local or a
  field path of one is a borrowed read: the Some binder views the payload in place (Rust `a.f.as_ref()`, LLVM the
  payload slot), nothing moves and the record stays usable; a binder of such a match is a borrowed root in turn, so its
  `Option<String>` field is viewed as well (R-6e-31h). Returning or binding the binder as an owned value copies it
  (`! alloc`), as for a read parameter; a value-form match (`return match h.o { .. }`) of a read parameter's field and
  a field of an `inout` record stay `type/foreign_borrow` ([must_reject](tests/must_reject/sdl11_opt_readparam_field_match.pruv))
  ([runtime](tests/runtime/g18_rt_borrowed_option_field.pruv)). GAPFIX-20 (LMAPWM-G1b): the same field path of a
  `vec_get::<S>(v, i)` element (`let Some(w) = vec_get::<S>(v, i).f else`, `match vec_get::<S>(v, i).a.f`, `if let`)
  is a borrowed read by the same rule: a place reached through a borrowed element binds by reference, never by move
  (Rust `v[i].f.as_ref()`, LLVM the payload slot of the element), and the vector is unchanged: while the match
  is active, a write, an `inout` pass or a place binding (`let a = inout v`) of the vector is `type/recursive_borrow`
  ([must_reject](tests/must_reject/g20_vec_elem_borrow_inout_alias.pruv))
  ([runtime](tests/runtime/g20_rt_vec_elem_option_field.pruv)). The enum payload ban holds at
  any depth (`Option<W>` with `struct W { p: P }` is `type/foreign_owned_type`). This ban is a design limit, not a
  Rust rule (SD-LANG-13 decision): the ownership pass tracks partial moves only through struct fields and locals, not
  through enum payload fields. A payload of a record type that holds an `Option<P>` field (Pruv `enum E { A(h: H) }`,
  Rust `enum E { A(H) }`) is accepted: a `match` directly on the binder's option field (`match h.o`) is
  `type/foreign_borrow`, while the whole binder of a consumed owned enum can be moved (`let a: H = move h`, then
  `match a.o`), and a field move `move h.o` is `type/foreign_move` ([accept](tests/spec/r6e_31g_enum_record_payload.pruv),
  [move out](tests/spec/r6e_31g_enum_record_move.pruv)); and copying a record that holds an owned
  `Option<P>` field needs `! alloc` (`effect/missing_effect`).
  Tests: [runtime](tests/runtime/sdl11_opt_partial_moves.pruv), rejected: [Some(field) then whole](tests/must_reject/sdl11_opt_some_field.pruv),
  [Some(read parameter)](tests/must_reject/sdl11_opt_some_param.pruv), [value match twice](tests/must_reject/sdl11_opt_value_match_twice.pruv),
  [value match in a loop](tests/must_reject/sdl11_opt_value_match_loop.pruv), [value match field then whole](tests/must_reject/sdl11_opt_value_field_then_whole.pruv),
  [tuple component](tests/must_reject/sdl11_opt_tuple_field_twice.pruv), [wrapped enum payload](tests/must_reject/sdl11_opt_enum_payload_wrapped.pruv),
  [clone of a holder without alloc](tests/must_reject/sdl11_opt_clone_ref_alloc.pruv), [arm binder field then whole](tests/must_reject/sdl11_opt_arm_field_then_whole.pruv),
  [arm binder String field then whole](tests/must_reject/sdl11_opt_arm_strfield_then_whole.pruv).
  End audit: an `Option<P>` field of a record this function does not own (a read or `inout` parameter, the binder of a
  borrowed option, enum value or call result) is matched only through a borrow, so a statement or value match, or
  `Some(w.p)`, on it is `type/foreign_borrow` / `type/foreign_move` (rustc E0507); a record in a tuple component cannot
  be moved into `Some` (`type/foreign_borrow`); the enum payload ban has no depth cut. Rejected:
  [read parameter field](tests/must_reject/sdl11_opt_readparam_field_match.pruv), [inout field](tests/must_reject/sdl11_opt_inout_field_match.pruv),
  [Some of a borrowed binder field](tests/must_reject/sdl11_opt_borrowed_binder_some.pruv), [tuple Some](tests/must_reject/sdl11_opt_tuple_some.pruv),
  [17-deep wrapper](tests/must_reject/sdl11_opt_enum_payload_deep.pruv).
  LG7-3 (LMAPXI-G1, 2026-12-10): a call of a user function returning an owned `Option<P>` used directly as a statement
  `match` / `if let` / `let .. else` scrutinee is evaluated once and consumed like an owned local (a value-form match
  keeps borrowing its binder): the `Some` binder owns the
  record and may be moved once (`out = vec_push::<P>(move out, move row)`), `None` reads no payload, and a binder that
  is not moved is dropped once at the end of its path (also on an early return inside the arm). Rust prints the hand
  shape `match find(n) { Some(row) => { out.push(row); } .. }` / `if let Some(row) = find(n)` with no clone (the
  verified build; `--no-verify` calls the checked push helper with the same moved `row`); LLVM keeps the call result in
  a temporary owner for the whole match, moves the payload slot into the vector, zeroes it and drops the temporary
  once. An `Option<P>` field of such a binder (`Some(b) => match b.inner { Some(row) => .. move row .. }`, also when
  `b` is the binder of an owned local's match) is moved out of the binder's payload storage, which LLVM zeroes in place
  (before, the inner binder was a bare value and LLVM emitted invalid IR). A read or borrowing accessor result
  (`vec_get`, `map_get`, ..), a read option and a vector element give no consuming binder (unchanged; `map_take` /
  `vec_pop_front` keep their own owning binder); moving the binder twice and pushing it without `move` stay `type/foreign_move`.
  Proof story: nothing new; the binder is the payload value of the call result. Tests:
  [runtime](tests/runtime/lmapxi_rt_call_some_push.pruv), rejected: [move twice](tests/must_reject/lmapxi_call_some_twice.pruv),
  [push without move](tests/must_reject/lmapxi_call_some_push_bare.pruv).
  `Option<P>` of an owned record nested in another type argument or payload (`Result<Option<P>, E>`, `Option<Option<P>>`)
  stays `type/type_argument`; the message names the owned value and R-6e-31g
  ([nested payload](tests/must_reject/sdl11_opt_nested_payload.pruv)).
  GAPFIX-29 (2026-12-11, LMAPPLAN177-G1 / 181-G1 / 181-G2 / 169-G2, LMAPQY-G3): owned vectors and String-holding
  records inside wrappers, as hand Rust writes them. (1) `Option<Vec<E>>` of a value enum `E` (fieldless or with
  i64 / bool / u64 / usize / fieldless-enum payloads) is an R-6e-31 owned buffer like `Option<Vec<R>>` (local,
  parameter, result, record field). (2) `Result<Vec<T>, F>` with an explicit error `F` (an integer, bool or value
  struct / enum) and `T` a scalar or a user type owns its Ok vector like the `Some` payload: `Ok(move v)` moves it,
  a `match` moves it into the `Ok` binder, `is_ok(r)` / `len(ok_val(r))` are contract terms; LLVM stores it in the
  R-6e-29 inline owner layout next to the error word. (3) an enum variant payload may be a `Vec<E>` of a value enum
  (`Kept(states: Vec<E>)`), with `len(variant_field(r, E::V, f))` in contracts. (4) an R-6e-31g plain collection
  struct may hold a field of a plain owned enum (`model: TextField` with `Text(value: String)`), and a record whose
  own fields are owned (a `Vec<String>` field included) is an `Option` payload in Pruv code and as a read entry
  parameter (`Option<R>`, Rust `&Option<R>`). (5) a `Vec` element record may hold a plain owned enum field next to a
  value record field (`Vec<McpServer>` with `scope: Scope`, `Project(id: String)`), also as a read entry parameter.
  Every shape reuses an existing owned layout and drop path; the runtime sample runs on both back ends with LLVM
  allocation balance. Proof story: nothing new; the payload is the existing buffer / record value. Still refused:
  entry results `Option<Vec<E>>`, `Result<Vec<E>, F>` and a result enum with a `Vec<E>` payload, entry parameters
  `Option<Vec<R>>` and `Vec<R>` of a record with an `Option<Vec<E>>` field (`type/entry_signature`), `Vec<Vec<E>>`
  of an enum (`type/foreign_owned_type`, R-6e-22b rows are i64 / bool / String), and `Result<P, F>` of a record
  (`type/type_argument`); `Result<Vec<T>, F>` with a `String` / `f64` error, an implicit or explicit `i64` error over a
  non-`i64` vector, or a `usize` / `u64` / `u32` / `i32` element (`small_int_unsupported`), and `Result<Vec<E>, F>` of
  a String-payload enum `E` (also through `Ok::<..>` / `Err::<..>`); an `Option<R>` of a record with a map or nested
  row field; and a `Vec<R>` entry parameter whose record holds a String-payload enum without a host vector layout.
  Test: [runtime](tests/runtime/gapfix29_rt_owned_wrappers.pruv).
  GAPFIX-30 (2026-12-11, LMAPPLAN177-G1 / 178-G1 / 181-G1 / 185-G1): host entries over the GAPFIX-29 shapes, one
  generated Rust API for both back ends (the LLVM bindings and the Rust back end emit the same `pub fn` lines). Read
  entry parameters: (1) `Option<Vec<R>>` of a native element record `R` (String fields included) and `Option<Vec<E>>`
  of a value enum `E` (Rust `&Option<Vec<R>>`; LLVM passes the native `{ i1, { ptr, len, cap } }` Option by pointer,
  built as a non-owning view like `Option<R>`; f64 fields of `R` are `double` slots); (2) `Vec<R>` of a record holding an `Option<Vec<R2>>` field (element
  and entry forms only; a declaration-form record result with a scalar `Option<Vec<i64>>` field stays refused, R-6f-16);
  (3) a payload enum whose variant holds another payload enum (`Row(id: TextField, ..)`, `Value(e: E)` with
  `Text(s: String)`), laid out as the nested native enum; the raw entry checks the inner tag, descriptors and UTF-8
  before the body. Entry results: (4) `Option<Vec<E>>` / `Option<Vec<R>>` take
  the 32-byte tagged descriptor (`[tag, ptr, len, cap]`) and (5) `Result<Vec<E|R>, F>` with `F` a plain error word
  takes the 40-byte one (`[ok, ptr, len, cap, err]`); the host adopts the buffer (`Vec::from_raw_parts`) and the LLVM
  balance counts it as adopted. These ABIs exist only for explicit host entries: in a program without `pub` items a
  fn with one of these params or results stays internal (no `pruv_abi_*` wrapper, R-6f-7). Proof story: nothing new; the entry boundary only changes the ABI. Still refused
  (`type/entry_signature`): `Vec<E>` of a payload enum whose variant holds an `Option<usize>` or a String (LMAPAAC-G1,
  needs a native-enum vector element kind), a result enum with a `Vec<E>` payload, and `Vec<Vec<E>>`.
  Test: [runtime](tests/runtime/gapfix30_rt_entry_shapes.pruv), [legacy internal](tests/spec/gapfix30_legacy_internal.pruv).
- R-6e-31h **Borrowed read of an owned String / buffer payload (SD-LANG-12, 2026-12-01).** A statement `match`, `if let`
  or `let else` whose scrutinee is a borrowed place of type `Option<String>` or `Option<[T]>` (an R-6e-29 / R-6e-31
  buffer payload) views the payload and moves nothing. A borrowed place is a read parameter, a field path of a read
  parameter record or of a map view binding, or a field path of a single `vec_get` element (a nested
  `vec_get(vec_get(..).f, j).g` path keeps the R-6e-29 / R-6e-31e rule and is `type/foreign_borrow`, since an element that holds a `Vec` of records is an owned aggregate after R-6p-21). The Some binder has the
  view type (`str` for `String`, `[T]` for `[T]`), is read-only and cannot be moved or returned as an owned value (an
  owned use of it is usually `type/type_mismatch`, a move or owned return of an array binder `type/array_alias`, a
  write `type/immutable`); the
  scrutinee root (the vector for a `vec_get` element) stays borrowed for the arms, so an `inout` use of it inside an
  arm is `type/recursive_borrow` (an `inout` use of a read parameter root is `type/inout_argument`, as anywhere).
  SD-LANG-14: a value-form `match` on such a place views the payload the same way (Rust `match o.as_deref() { .. }`
  as an expression); an arm cannot give the view away (`Some(a) => a` for a `String` result is `type/type_mismatch`,
  `move a` of an array binder `type/array_alias`). SD-LANG-14: an `Option<Vec<T>>` place is viewed too; its Some
  binder is the borrowed `Vec<T>` (read-only like a read parameter: `move a`, a whole-binding alias or a return of it
  is `type/foreign_move` / `type/foreign_borrow`, an `inout a` is `type/inout_argument`, a write `type/immutable`,
  an element write `a[0] = x` `type/not_array`; a value-form `Some(a) => a` of an owned `Vec` result stops earlier at
  `type/value_branch_owned`; an element write into a `str` binder is `type/immutable_string`);
  Rust `match o.as_ref() { Some(a) => .. }` (`a: &Vec<T>`).
  An owned place (a local, a `take` parameter, an owned record field under R-6e-31e) keeps the consuming R-6e-29 match;
  an `inout` parameter field stays R-6e-31e. A `let c: Option<String> = t.at` copy of a borrowed place stays
  `type/foreign_borrow` (it would be a hidden clone; match the place instead). Rust `match o.as_deref() { Some(s) => .. }` (hand Rust shape; a `vec_get`
  element field stays a place inside the Vec). Proof story: the verifier models the scrutinee as the same option value
  (the binder is `some_val(o)`); the ownership pass skips the move because the payload is only read. LLVM: the option
  slot is read in place, the binder is the payload's `{ptr, len}` storage, nothing is zeroed or freed; an option
  payload LLVM does not store inline stays `codegen/unsupported_type` there (`Option<[f64]>` runs since SD-LANG-33).
  Tests: [accept](tests/spec/r6e_31h_accept.pruv), [while let view](tests/spec/r6e_31h_while_let.pruv), [map view field](tests/spec/r6e_31h_map_view_field.pruv), rejected: [map view binder returned owned](tests/spec/r6e_31h_map_view_move.pruv), [nested vec_get path](tests/spec/r6e_31h_nested_vec_get.pruv); accepted: [lent to a str parameter](tests/runtime/sdl12_opt_borrowed_str_arg.pruv), [used as a str value](tests/runtime/sdl12_opt_borrowed_str_use.pruv), [read parameter](tests/spec/r6e_29_read_param_match.pruv),
  [read record field](tests/spec/r6e_31h_field_read.pruv), [array field](tests/spec/r6e_31h_array_field.pruv), [runtime](tests/runtime/sdl12_opt_borrowed_payload.pruv),
  [hand turns shape, VecDeque element fields (SD-LANG-13, pkgs 1820)](tests/runtime/sdl13_turns_shape.pruv),
  [value match on String and array places (SD-LANG-14)](tests/spec/r6e_31h_value_accept.pruv), [runtime value match](tests/runtime/sdl14_opt_value_view.pruv),
  [runtime `Option<Vec<T>>`](tests/runtime/sdl14_opt_vec_view.pruv), [`Option<Vec<T>>` accept](tests/spec/r6e_31h_vec_view.pruv), [tuple component of a read parameter](tests/spec/r6e_31h_tuple_param.pruv), rejected:
  [str view bytes written](tests/spec/r6e_31h_immutable_string.pruv), [Vec view index-assigned](tests/spec/r6e_31h_not_array.pruv),
  [value match arm hands an `[i64]` view out](tests/spec/r6e_31h_value_branch_owned.pruv),
  [binder given away](tests/spec/r6e_31h_binder_move.pruv), [value match arm gives the view away](tests/spec/r6e_31h_value_match.pruv),
  [value match: vector mutated in an arm](tests/must_reject/sdl14_value_view_vec_mutate.pruv),
  [value match: array binder moved](tests/must_reject/sdl14_value_view_array_move.pruv),
  [value match: parameter moved after](tests/must_reject/sdl14_value_view_param_move.pruv),
  [`Option<Vec<T>>` binder moved](tests/must_reject/sdl14_vec_view_move.pruv), [`Option<Vec<T>>` binder passed inout](tests/must_reject/sdl14_vec_view_inout.pruv),
  [vector mutated in the arm](tests/must_reject/sdl12_view_vec_mutate.pruv), [array binder moved](tests/must_reject/sdl12_view_array_move.pruv),
  [array binder written](tests/must_reject/sdl12_view_array_write.pruv).
  LG7-4 (2026-12-10): a stored view of the Some binder borrows the place root (the vector for a `vec_get` element,
  the parameter for a read parameter or its field). Inserting it as a key of a `HashMap<ref str, V>` /
  `HashSet<ref str>` (R-6g9-22) merges that root into the table's borrow set, and `vec_get::<String>(v, i)` on an
  `Option<Vec<String>>` binder `v` is a view with the same root. A table that outlives the root (a vector declared in
  an inner block) is `type/borrow_escape`; writing, moving or passing the root as `inout` while the table is still
  used is `type/borrow_conflict`. An owned (consuming) match gets no such view. Rust
  `if let Some(id) = items[j].item.item_id.as_deref() { last.insert(id, j); }` and
  `for s in v { seen.insert(s.as_str()); }`, with no copy. Tests: [field key](tests/runtime/lmapvb_rt_some_field_key.pruv),
  [vector keys](tests/runtime/lmapvn_rt_some_vec_keys.pruv), rejected: [inner owner](tests/must_reject/lmapvb_some_key_inner_owner.pruv),
  [root written while the table lives](tests/must_reject/lmapvb_some_key_write_live.pruv).
- R-6e-31i **`take o: Option<P>` (SD-LANG-13, 2026-12-02).** A `take` parameter may have the type `Option<P>` of an
  R-6e-31g plain collection struct `P`. The callee owns the option: a `match o` moves the payload into the binder, a
  `move o` gives it away, and a use after either is `type/foreign_move` (also a second use in the same loop body; a
  move in a loop body that the next iteration would repeat is `type/foreign_loop_move` at the loop head, or at an
  explicit `continue` that reaches the next iteration), as for an owned local. The argument is a `move` of an owned local or `take` parameter, a call result, `Some(..)` or `None`;
  a plain read of an option (a read parameter or a local without `move`) would be a hidden clone and is
  `type/foreign_move` ("a take Option<P> argument needs Some(..), None, a call result or move"). Rust `o: Option<P>`
  (hand shape, passed by value). Proof story: the parameter is the R-6e-31g option value; nothing new is assumed.
  LLVM (SD-LANG-18): the callee copies the by-value option into an owner slot, dropped at function end (also on a
  failing entry check of a contract that reads it, as other `take` owners) unless the body moved it on; a check
  failing in the body (a domain or bounds check, a `substr` / string slice check, a return or call cost check) frees
  every `take` owner the function still holds before the stop (an owned descriptor, an `Option<P>`, a native vec of
  handoff records; a host `take [u8]` descriptor) (SD-LANG-19: a moved owner left its slot, so it is not
  freed again; a call's moved arguments stay the caller's until the call, and a failing return cost check also frees
  the pending result) ([body check](tests/runtime/sdl19_take_fail_body.pruv),
  [return cost check](tests/runtime/sdl19_take_fail_cost.pruv), [call cost check](tests/runtime/sdl19_take_call_cost.pruv),
  [substr](tests/runtime/sdl19_take_fail_substr.pruv), LLVM alloc balance at the stop). SD-LANG-20: every failing
  check (not only a cost, `vec_get`, freed-requires or foreign-string stop) releases the pending temporaries (a moved
  owner waiting as a call argument) and the owned locals of every open scope before the stop, also in a function
  without `take` parameters, as Rust unwinding drops them ([moved argument](tests/runtime/sdl20_fail_moved_local.pruv),
  [loop-body and outer locals](tests/runtime/sdl20_fail_scope_local.pruv), LLVM alloc balance at the stop). The scope is
  the failing function's own owners: a caller's locals, a struct literal under construction, a result being built in
  `return` (its source local is already recorded as moved) and contract-evaluation regions are left to the process exit
  (SD-LANG-21, docs/RUST_PARITY_SPEC.md 19.41). LLVM emits the releases once per distinct live-owner state and stop:
  checks with the same ones share one failure pad (the message operands pass through entry allocas), so the code size
  does not grow with checks x owners; a pending temporary (a moved owner waiting as a call argument) is released at
  the check site before the branch to the pad, one release per temporary; a payload that is not an extended record struct stays
  `codegen/unsupported_type` ("a take Option<P> parameter needs the Rust backend").
  Tests: [accept](tests/spec/r6e_31i_take_opt.pruv), [runtime](tests/runtime/sdl13_take_opt_struct.pruv),
  [argument shapes: call result, `Some(p)`, forwarded take](tests/runtime/sdl14_take_opt_shapes.pruv) (both backends,
  LLVM alloc balance), [LLVM accept](tests/spec/r6e_31i_llvm.pruv), [LLVM forward and drop](tests/runtime/sdl18_opt_take.pruv), rejected:
  [read argument](tests/spec/r6e_31i_read_arg.pruv), [use after match](tests/spec/r6e_31i_after_match.pruv),
  [read argument, must_reject](tests/must_reject/sdl13_take_opt_read_arg.pruv),
  [moved twice](tests/must_reject/sdl13_take_opt_twice.pruv).
- R-6e-31j **`Some(p)` of an owned record moves it (SD-LANG-14, 2026-12-02).** `Some::<P>(p)` where `p` is an
  owned local or a `take` parameter of an R-6e-31g collection struct `P` moves `p` into the option, as Rust
  `Some(p)` does; it is not a copy, so it needs no `alloc`. A later use of `p` is `type/foreign_move` ("use after
  move"); `Some(p)` of a read parameter is `type/foreign_move` ("moving a borrowed parameter"). Other owning
  positions keep their copy rule (`let q: P = p` and `return p` need `alloc`; Rust elides the clone at a last use).
  Writing a field of a record moved whole (`Some(q)` then `q.n = 5`, or `keep(move q)` then `q.n = 5`) is
  `type/foreign_move` ("use after move", Rust E0382); reassigning the whole record restores it. Rust `Some::<P>(p)`
  (hand shape); LLVM loads the record and zeroes the source slot, so its drop at scope end frees nothing. Proof story: nothing new; the option value is the R-6e-31g
  value. Tests: [accept](tests/spec/r6e_31j_some_move.pruv), [whole reassignment after Some](tests/spec/r6e_31j_reassign_after_some.pruv), [runtime, `Some(move q)` of an owned enum local's binder](tests/runtime/sdl15_some_binder_move.pruv), [runtime](tests/runtime/sdl14_some_take.pruv),
  [runtime, payload contents after the move](tests/runtime/sdl14_some_take_content.pruv),
  rejected: [read parameter](tests/spec/r6e_31j_read_param.pruv), [field write after Some](tests/spec/r6e_31j_field_write.pruv),
  [use after Some](tests/must_reject/sdl14_some_take_use.pruv),
  [read parameter](tests/must_reject/sdl14_some_read_param.pruv), [field write after Some](tests/must_reject/sdl14_some_field_write.pruv),
  [field write after move](tests/must_reject/sdl14_move_field_write.pruv).
- R-6e-31k **Handing an owned `Option<P>` on (SD-LANG-15, 2026-12-02).** For an owned `Option<P>` local `o` (P an
  R-6e-31g collection struct), `return move o` hands it back as Rust `return o` does: no clone, no `alloc`. A bare
  `return o` keeps the copy rule of R-6e-31j (a clone, so it needs `alloc`); without `alloc` it is
  `effect/missing_effect`, and the fix names `move o` when that clone is the only one in the function (with more
  clones it only asks for `alloc`). In `match o { Some(q) => .. }` on such a local that no arm
  names again, `move q` takes the payload: LLVM binds `q` to the payload storage of `o`, loads it and zeroes it, so
  the local frees nothing twice; `Some(P { .. })` and `Some(call())` build the payload in an owning position (no
  temporary drop); a function with a `cost` clause does the same. Proof story: nothing new. Tests:
  [accept](tests/spec/r6e_31k_return_move.pruv), [runtime, both backends](tests/runtime/sdl15_opt_move_binder.pruv),
  [runtime with a cost clause](tests/runtime/sdl15_opt_move_cost.pruv), rejected:
  [two clones](tests/spec/r6e_31k_two_clones.pruv),
  [bare return without alloc](tests/spec/r6e_31k_return_clone.pruv),
  [bare return without alloc](tests/must_reject/sdl15_return_option_clone.pruv).
  SD-LANG-17: a bare `Some(q)` of a record binder (P holding buffers) of a user-enum `match` on an owned local moves
  `q` exactly as `Some(move q)` does (Rust moves it out of the by-value `match`): the `match` takes the local, so a
  later use of `q` or of the local is `type/foreign_move` "use after move", and on a read parameter or a borrowed value
  it stays `type/foreign_move` "moving a borrowed parameter". LLVM frees an `Option<P>` local at scope end and the old
  payload on reassignment (a moved-out local is zero, so nothing is freed twice). A plain name of the local in an
  owning position (`let c = o`, `c = o`, `return o`, a struct field; a take argument needs `move o`) moves it like
  `move o` when it is the whole value of `let`, `=` or `return` and no later statement names it, and clones it
  otherwise (as the Rust backend does), and a match arm that reassigns its
  `Option<P>` scrutinee first moves the payload into the binder, which its arm then drops (the arm cannot read the
  local before that: `type/foreign_move`) (SD-LANG-17 end audit); the same holds for a field scrutinee `match w.a`
  (w an owned local record) whose arm assigns `w.a` or `w` (SD-LANG-18 end audit; [runtime, both
  backends](tests/runtime/sdl18_opt_field_arm_reassign.pruv), [arm read, rejected](tests/must_reject/sdl18_opt_field_arm_read.pruv)). `Some(call())` keeps the payload
  facts of the call. SD-LANG-18 (LLVM, as Rust drops these values): an `Option<P>` field of a record is freed when
  the record is dropped, deep-cloned when the record is cloned, and its old payload is freed on a field assignment
  ([runtime](tests/runtime/sdl18_opt_field.pruv)); an `Option<P>` temporary (a `Some(..)` argument of a read
  parameter, a matched call result that is never bound) is freed after its statement, a matched one after the selected
  arm, also on an early return ([runtime](tests/runtime/sdl18_opt_temp.pruv)); when a top-level `match o` is followed by
  `o = ..` that does not read `o`, the binder's last whole-value use (`let`/`=` of the bare binder, a statement directly in the `Some` arm, in a
  function with no `ref` or borrowing struct local) moves the payload instead of cloning it ([runtime, no clone
  call](tests/runtime/sdl18_opt_match_move.pruv), [a `ref` view keeps the clone](tests/runtime/sdl18_opt_view_move.pruv)); SD-LANG-19:
  the last whole-value use on each path through nested `if` branches of the arm also moves, and on a path that does
  not move the payload stays in `o`, which `o = ..` frees ([runtime, both branches, no clone
  call](tests/runtime/sdl19_opt_match_move_nested.pruv), [a move on each branch into a different
  place](tests/runtime/sdl20_opt_match_move_both.pruv)); a use in a loop body (it may run twice), a binder shadowed by a
  `let`, a function with a `ref` or borrowing struct local, a function that meters cost (the move is off while
  cost is metered), and an assignment value that reads `o` keep the clone. Tests: [runtime](tests/runtime/sdl17_some_binder_bare.pruv), [drop, runtime](tests/runtime/sdl17_opt_drop.pruv),
  [name move, runtime](tests/runtime/sdl17_opt_name_copy.pruv), [same-statement read, runtime](tests/runtime/sdl17_opt_name_stmt.pruv), [arm reassign, runtime](tests/runtime/sdl17_opt_arm_reassign.pruv), [arm read, rejected](tests/must_reject/sdl17_opt_arm_read.pruv),
  [payload bytes](tests/spec/r6e_31k_some_call_bytes.pruv), rejected: [wrong byte](tests/spec/r6e_31k_some_call_bytes_wrong.pruv),
  [binder used after](tests/must_reject/sdl17_some_binder_used.pruv), [local used after](tests/must_reject/sdl17_some_binder_scrut_live.pruv),
  [read parameter](tests/must_reject/sdl17_some_binder_borrowed.pruv).
- R-6e-31l **`Option<ref str>` view local of an `Option<String>` place (SD-LANG-30, 2026-12-03).** An immutable
  `let o: Option<ref str> = P`, where `P` is a name or field path of type `Option<String>` (a local, a read
  parameter, or a field of one, including a field of an `inout` struct parameter, whose root is then frozen the same
  way; an `inout` parameter of type `Option<String>` itself is `type/inout_type` as before), views the place: `o` is an R-6g9-8 view wrapper whose tag is the tag of `P` and
  whose `Some` payload is the `str` of the String. `let o: Option<str> = P` with such a place is the same view (the
  spelling is normalized to `Option<ref str>`); with a name or field path that is already such a view it is a copy of
  the view with the same provenance roots; `Option<str>` anywhere else stays `type/type_argument` (a call result
  included). Rules: the place is read, not moved; its root is a shared R-6g9-4 provenance root of `o` and of the
  `Some` binder, so a write, move or `inout` use of the root while either is live is `type/borrow_conflict`; a
  `let mut` view is `type/borrow_signature`; the binder is a read-only `str` (an owned `String` use is
  `type/type_mismatch`); a source that is neither an `Option<String>` place nor such a view (for example `Option<[u8]>`) and a view returned as an
  owned `Option<String>` are `type/type_mismatch`. Proof story: the verifier binds `o` to the value of `P` (same tag
  and payload), and the freeze keeps that true while `o` lives. Code: Rust `let o: Option<&str> = P.as_deref();`;
  LLVM reads the `{ i1, { ptr, len, cap } }` slot in place and keeps the tag and `{ ptr, len }` (`{ null, 0 }` on
  `None`, so the source payload is not used), so nothing is owned or freed by `o`; the runtime sample runs on both backends. Tests:
  [accept](tests/spec/r6e_31l_option_view.pruv), [runtime](tests/runtime/sdl30_rt_option_view.pruv), rejected:
  [write while live](tests/spec/r6e_31l_write_while_live.pruv), [`let mut`](tests/must_reject/sdl30_optview_let_mut.pruv),
  [owned binder](tests/must_reject/sdl30_optview_owned_binder.pruv), [byte source](tests/must_reject/sdl30_optview_bytes.pruv),
  [call source](tests/must_reject/sdl30_optview_call.pruv), [escape](tests/must_reject/sdl30_optview_escape.pruv),
  [wrong length](tests/must_reject/sdl30_optview_len.pruv), and (SD-LANG-31) moving the owner, assigning the whole
  struct that owns the field, and writing the root while a view copy lives (all `type/borrow_conflict`):
  [move owner](tests/must_reject/sdl31_optview_move_owner.pruv),
  [whole struct](tests/must_reject/sdl31_optview_whole_struct.pruv),
  [copy root](tests/must_reject/sdl31_optview_copy_root.pruv). Rows: RUST_PARITY 19.59, 19.60, 19.62.
- R-6e-32 **Draining a range of a vector (SD-LANG-13, 2026-12-02).** `vec_drain::<T>(inout P, a: i64, b: i64) -> ()`
  removes the elements `[a, b)` of a `Vec<T>` or `VecDeque<T>` place and is a whole statement; it needs no `alloc`.
  The place follows R-6e-10 (an owned mutable local, an inout parameter or a mutable field, a deque place as for
  `vec_clear`); a read-only place is `type/inout_argument`, and a `Vec<ref str>` view list does not support it
  (`type/borrow_signature`). The verifier proves `0 <= a && a <= b && b <= len(P)` (`verify/call_requires`), then
  sets the length to `len(old P) - (b - a)`, keeps `P[k] == old(P)[k]` for `k < a` and moves the tail down,
  `P[k] == old(P)[k + (b - a)]` for `a <= k`, preserving sibling fields. The removed elements are dropped once.
  Rust emits hand `P.drain(a as usize..b as usize);` (`P.drain(..b as usize);` for a literal `0` start) when the
  catalog runs unchecked (R-6e-18); otherwise it first checks the range and fails as a foreign `requires`
  violation. LLVM (SD-LANG-17, gap 32b) drains a native vector or deque in place with the same range check in
  the same modes: the removed elements are dropped once, a `Vec` moves its tail down with one memmove, a
  `VecDeque` moves its shorter side like Rust (the front side moves up and the head advances, so a prefix drain
  `0..k` drops k elements and moves none); other element kinds stay `codegen/unsupported_type` (rust_only).
  Tests: [accept](tests/spec/r6e_32_vec_drain.pruv), [run-time range check](tests/spec/r6e_32_drain_guard.pruv),
  [run-time stop under `--no-verify`](tests/runtime/sdl14_drain_guard_stop.pruv) (both backends),
  [runtime](tests/runtime/sdl13_vec_drain.pruv) (both backends), [LLVM accept](tests/spec/r6e_32_drain_llvm.pruv),
  [wrapped deque ring and records](tests/runtime/sdl17_drain_ring.pruv),
  rejected: [range not proved](tests/spec/r6e_32_drain_range.pruv),
  [tail fact](tests/spec/r6e_32_drain_tail.pruv), [read-only vector](tests/spec/r6e_32_drain_borrowed.pruv),
  [view list](tests/spec/r6e_32_drain_view_list.pruv),
  [statement only](tests/must_reject/sdl13_drain_value.pruv).
- R-6e-32b **Moving a deque into a vector (SD-LANG-17, gap 57).** `vec_from_deque::<T>(move d) -> Vec<T>`
  consumes a `VecDeque<T>` and requires `! alloc`. The result has the input length and preserves every element
  in front-to-back order. An owned binding requires `move`, and a borrowed deque cannot supply the take argument
  (`type/foreign_move`). Rust emits `Vec::from(d)`. LLVM transfers the live elements in logical order for native
  deque layouts and reports `codegen/unsupported_type` for unsupported layouts.
  Tests cover [length and element order](tests/spec/r6e_32b_from_deque.pruv),
  [wrapped deque on both backends](tests/runtime/r6e_32b_from_deque.pruv),
  [missing move](tests/spec/r6e_32b_from_deque_bare.pruv) and [vector argument](tests/spec/r6e_32b_from_deque_vec.pruv).
- R-6e-33 **Removing, inserting and popping owned vector elements.** For an owned `Vec<T>` place `P`
  (R-6e-10), `vec_remove::<T>(inout P, i) -> T` moves out element `i` and shifts the suffix down.
  It requires `0 <= i < len(P)`. `vec_insert::<T>(inout P, i, x) -> () ! alloc` consumes `x` and
  shifts the suffix up. It requires `0 <= i <= len(P)` and `len(P) < 2^40`. Both use
  `verify/call_requires`. Removal decreases the length by one and insertion increases it by one.
  Elements before `i` retain their values. The removed result is the prior value at `i`; the inserted
  element becomes the value at `i`. `vec_pop::<T>(inout P) -> Option<T>` has no precondition. It
  moves out the last element as `Some` and decreases the length by one, preserving the prefix.
  An empty vector stays empty and returns `None`. View-list pop follows R-6g9-11.
  Live views of the destination cause `type/borrow_conflict`, and an argument that reads the destination
  causes `type/inout_alias`. A field destination preserves sibling fields. The elements retain their
  type invariants. Checked execution evaluates the arguments and checks the bounds before mutation.
  Rust emits `.remove`, `.insert` and `.pop`; LLVM moves slots and grows the buffer before shifting
  the suffix for insertion. The methods `v.remove(i)`, `v.insert(i, x)` and `v.pop()` use the same
  operations. `v.swap(i, j)` is the element-place form of R-6g9-12. User functions shadow builtin names.
  Tests cover [element and length facts](tests/spec/gapfix5b_facts.pruv),
  [both backends](tests/runtime/gapfix5b_owned_vec.pruv),
  [checked removal](tests/runtime/gapfix5b_remove_stop.pruv), [checked insertion](tests/runtime/gapfix5b_insert_stop.pruv),
  [live views](tests/must_reject/gapfix5b_remove_borrow.pruv), and length changes across
  [calls](tests/must_reject/gapfix5b_wrapper_length.pruv) and [loops](tests/must_reject/gapfix5b_loop_length.pruv).
- R-6e-33a **`u32`, `u64` and `usize` enum payloads (SD-LANG-39F, M12-09, 2026-12-04; `usize` GAPFIX-11, 2026-12-08).** A payload
  field of a user enum may have the type `u64` (`enum Num { Float(bits: u64), Int(n: i64) }`), like hand Rust `Float(u64)`, or
  `usize` (`enum DRef { Source(at: usize), Keep }`, hand Rust `Source(usize)`; one 64-bit word, 64-bit targets only as R-6p-23).
  A direct `u32` payload has range 0 through 4294967295. The Rust field is `u32`. The LLVM word ABI
  uses the low 32 bits on input and zero-extends on output. See [runtime](tests/runtime/lang51_word.pruv).
  Direct `u8`, `u16`, `i8`, `i16`, `i32` and `isize` payload fields stay `type/small_int_unsupported`. Everything below
  holds for `usize` as for `u64`. The payload follows R-6p-5: an `i64` value is not a `u64` payload
  (`type/type_mismatch`), `i64(b)` of a bound payload must be proven `<= i64::MAX` (`verify/cast_range`), and
  `variant_field(e, Num::Float, bits)` needs its variant guard (`verify/variant_domain`) as for an `i64` payload. The
  verifier models the payload as an unbounded integer with the range `0 ..= 2^64-1`, as for a `u64` struct field. Rust
  prints the tuple-variant field `u64`; LLVM keeps the 64 bits in the payload word and reads them as `u64` (unsigned
  compare and print), so values above `i64::MAX` survive construction, `match`, and `==` (R-6e-30)
  (both backends at runtime). A `pub enum` with `u64` / `usize` payloads in a host entry signature works on both backends:
  on LLVM a value-only enum keeps the P11 word ABI (one i64 word per payload; the binding converts with `as`, every bit
  pattern is a valid value, so the raw entry adds no payload check). Other narrow payloads still need P11. Such a value enum E
  (payloads only `i64` / `bool` / `u32` / `u64` / `usize` / fieldless enums) is also admitted inside `Option<E>` as a host read
  parameter and result (LMAPPLAN132-G1, 2026-12-10; hand Rust `fn working_since(last: Option<TurnStatus>, n: usize) ->
  Option<Since>`, no alloc, clone or drop): on LLVM the Option tag word precedes the enum tag word and one word per payload
  slot (read = pointer to the words, result = out pointer), full 64-bit values kept; the proof is unchanged. An `Option<E>`
  whose E has any other payload keeps the whole-type scan, and `take` / `inout` of a value Option stays refused. Tests:
  [runtime](tests/runtime/lmapplan132_rt_option_enum_usize.pruv), [repro shape, --no-verify](tests/runtime/lmapplan132_rt_since_repro.pruv),
  rejected: [i32 payload in Option](tests/must_reject/lmapplan132_option_enum_i32_payload.pruv),
  [unguarded narrowing](tests/must_reject/lmapplan132_option_enum_usize_cast.pruv). Tests (usize):
  [accept](tests/spec/r6e_33a_usize_payload.pruv), [runtime](tests/runtime/r6e_33a_usize_payload.pruv), rejected:
  [ensures above i64::MAX](tests/must_reject/r6e_33a_usize_top_bit.pruv), [i32 payload](tests/must_reject/r6e_33a_i32_payload.pruv), [u8 in a tuple payload, llvm](tests/spec/r6e_33a_tuple_u8_reject.pruv). Tests: [accept](tests/spec/r6e_33_u64_payload.pruv),
  [i64 value](tests/spec/r6e_33_u64_payload_i64.pruv), [runtime](tests/runtime/m12_09_u64_enum.pruv), rejected:
  [i64 value](tests/must_reject/m12_09_mixed.pruv), [unguarded variant_field](tests/must_reject/m12_09_unguarded.pruv),
  [cast above i64::MAX](tests/must_reject/m12_09_cast.pruv), [u8 payload](tests/must_reject/m12_09_u8_payload.pruv).
  The same full-word reading holds for the `u64` / `usize` fields of a record that is the payload of an `Option<S>` entry
  result on LLVM (GAPFIX-12 item 5, GAPFIX11-D5: `-> Option<AB{ahead: u64, behind: u64}>` takes the `Option<AB{i64, i64}>`
  word layout and the binding converts with `as`).
  GAPFIX-13 (LMAPUQ-G1): the same holds for the record as a read `Option<S>` entry *parameter* (hand Rust
  `copy: Option<CopyCounts>`, `CopyCounts { included: usize, excluded: usize }`): the binding writes the fields as
  words with `as`, every bit pattern is a valid `u64` / `usize`, so the raw entry adds no field check; the verifier
  models the fields with the range `0 ..= 2^64-1` as everywhere else.
  GAPFIX-42 extends the word form to `Option<S>` read parameters and results and to the Ok payload of
  `Result<S, i64>` results when S is a plain, unsealed value record of integer and bool fields (no host alias,
  tuple, borrowed field or nested record). Each integer has its declared range, including negative signed
  values and the full unsigned high bit. R-6p-9 applies to each field. The first word is the tag (zero for
  None or Err, one for Some or Ok on write, nonzero means present on read). The S words follow in declaration
  order, then the i64 error word for Result. Inactive words are zero on write and ignored on read. All values
  are Copy. None and Err require no payload construction, allocation or drop. Conversions in source still
  require range proofs. Direct scalar Result type arguments keep R-6p-3.
  Tests: [round trip and failure cases](tests/runtime/gapfix42_entry.pruv), rejected
  [Option input](tests/must_reject/gapfix42_input.pruv), [Option output](tests/must_reject/gapfix42_option.pruv),
  [Result output](tests/must_reject/gapfix42_result.pruv).
  Tests: [accept, u64 top bit](tests/spec/g12_5_opt_wide_record_result.pruv), [nested u32 field, llvm](tests/spec/g12_5_opt_u32_record_reject.pruv),
  [Option<S> parameter, usize::MAX and u64 top bit](tests/spec/g13_3_opt_wide_record_param.pruv), [nested u32 field parameter, llvm](tests/spec/g13_3_opt_u32_record_param_reject.pruv).
- R-6e-15 **Owned text from a borrow.** `string_from(t) -> String` needs `! alloc` and takes
  the same `str` argument as the text parameter of `string_push_str`. The verifier checks
  `len(t) <= 2^40` and establishes that the fresh result has length `len(t)` and matches every byte
  of `t`. Rust uses `t.to_string()` for the sole copy. LLVM allocates a native byte buffer
  of length `len(t)` and copies `t` into it once.
  Tests cover [copying text](tests/spec/r6e_15_string_from.pruv),
  [missing effect](tests/spec/r6e_15_from_no_alloc.pruv), [non-text argument](tests/spec/r6e_15_from_non_text.pruv),
  [false postcondition](tests/spec/r6e_15_from_wrong_ensures.pruv), and [LLVM lowering](tests/spec/r6e_15_from_llvm.pruv).
- R-6e-16 **Moving a field out.** For a receiver `p` mutable under R-6e-2, `p.g = move p.f;`
  moves an owned `String`, `Vec<i64>` or `Vec<bool>` field, or a buffer field `[i64]`, `[u8]` or `[bool]`,
  to a disjoint field path of the same
  root and type. `let t: T = move p.f;` moves the field into an ordinary owned local of its type.
  Both forms support nested struct field paths. The immediately next statement in the same block
  must assign to exactly the moved path `p.f`. Its right-hand side may be an owning expression
  allowed for field replacement and may not mention `p`. It may also be a move from a disjoint
  same-typed field of `p`, in which case the following statement must restore that field in turn.
  For example, `let t: String = move p.f; p.f = move p.g; p.g = move t;` swaps two fields.
  LANG-57 also admits a storage-owning record field of a local or `take` record in the consuming
  forms below. Both records are ordinary non-generic, non-recursive structs without borrowed fields.
  A disjoint sibling stays readable. The moved path and its ancestors stay unavailable, including
  during evaluation of a replacement, until a mutable destination is reinitialized. A replacement
  drops the previous field only on paths where it still owns a value. See [partial moves](tests/spec/lang57_move.pruv).
  Consuming form (G-R09-4, extended by LG9 G-LG8-1/G-LG8-3): `let t: T = move d.f;` of any field type this rule
  moves (`String`, `Vec<i64>`, `Vec<bool>`, `[i64]`, `[u8]`, `[bool]`), at any nested struct field path, may stand
  without a restore when `d` is a `let` local record (since R-6g8-5 also an immutable one) or a `take` record
  parameter (which the callee owns). The
  same holds for `f(move d.f)` as a `let` initializer, a call statement or a `return` value when the field move is
  the direct argument of a `take` parameter of `f`, it is the only field move of the call, and no other argument
  names `d` (otherwise the field move keeps its non-consuming errors, e.g. `type/array_alias` for
  `let n = f(move d.a, d.n);`, while `return f(move d.a, d.n);` gives `type/foreign_move` from the return check).
  P10 (G-B2-L1): `return move d.f;` is the consuming form too, under the same root rules (the rest of `d` drops at
  the return; since GAPFIX-33 a consuming match binder too, see R-6g8-4). The consuming form on a match binder (also a `map_take` binder) and on a plain or `inout` root stays
  `type/foreign_move`. It moves the field out of `d` (a partial move, R-6g8-5): a later use of that field or of
  `d` whole is `type/foreign_move` "use after move" ("binding may have been moved" on some
  paths, `type/foreign_loop_move` for a loop that does not restore it), the other fields stay usable, and
  assigning the field or `d` again revives it. A restore in the
  next statement keeps the form above. `p.g = move p.f;` and moves from `inout` and plain roots keep
  the errors below. Rust emits the partial move `d.f` (P10: hand Rust; the root is declared `mut`, also for a
  `take` parameter, so a restore can reassign the field). LLVM lowers buffer fields at any path as above, including native String and scalar vector fields.
  Tests: [take field](tests/runtime/lg9_rt_take_field_move.pruv), [field kinds](tests/runtime/lg9_rt_field_move_kinds.pruv),
  [take argument](tests/runtime/lg9_rt_field_move_arg.pruv), [use after](tests/must_reject/lg9_move_field_arg_use_after.pruv),
  [other argument](tests/must_reject/lg9_move_field_arg_other_mention.pruv),
  [borrowed root](tests/must_reject/lg9_move_field_arg_borrowed.pruv),
  [return](tests/spec/p10_field_move_return.pruv), [return false contract](tests/spec/p10_field_move_return_false.pruv),
  [return from a read parameter](tests/spec/p10_field_move_return_borrowed.pruv).
  EI-1 extends consuming field moves to an owned, non-recursive, non-generic native payload enum
  in a plain, unsealed, non-host record without borrowed fields. The root must be an owned local or a
  `take` parameter outside arm binders. Moving the field transfers the selected payload and leaves the
  other fields to be dropped. R-6e-12a governs a later consuming match on the extracted local.
  Tests cover [a removed record](tests/runtime/shadow_ei.pruv), [a repeated move](tests/must_reject/shadow_ei_moved.pruv)
  and [a borrowed scrutinee](tests/must_reject/shadow_ei_borrow.pruv).

  R-6g8-5b (SD-LANG-34, 2026-12-03, gap SD28-G1): the consuming form also covers fields of any collection type
  (`Vec<T>`, `VecDeque<T>`, `HashMap<K, V>` for every element type), as in Rust where moving a
  non-`Copy` field out of an owned binding is a partial move: `let d: VecDeque<It> = move r.q;` on a `take` record
  `r` (or a `let` local record) needs no restore, later reads of the other fields stay valid, the rest of `r` drops at
  scope end, and every partial-move error above applies unchanged (an `inout` root still needs the next-statement
  restore; a plain read parameter cannot give up a field at all, `type/foreign_move` even with a restore). Scope: a
  record with a `HashSet` field is not an aggregate, so it cannot be a `take` parameter (`type/foreign_move` at the
  function); `Vec`/`VecDeque` fields work on both back ends; moving a `HashMap` field out of a `take` record is Rust only (LLVM
  `codegen/unsupported_type`). LLVM records may still own the maps of R-6z1-13b (`i64`/`bool` keys with
  `Option<f64>` or flat record values) and read or update them in place; only this field move needs the Rust back end. Scope tests:
  [HashSet take](tests/must_reject/sdl34_fm_hashset_take.pruv), [plain parameter](tests/must_reject/sdl34_fm_plain_param.pruv),
  [HashMap field on LLVM](tests/must_reject/sdl34_fm_map_field_llvm.pruv). Tests: [accept](tests/spec/r6g8_5b_field_collection_move.pruv),
  [sibling field after move (SD-LANG-36)](tests/spec/r6g8_5b_sibling_after_move.pruv),
  [same name in an inner block stays `type/shadow` (SD-LANG-36)](tests/spec/r6g8_5b_shadow_after_move.pruv), [must_reject](tests/must_reject/sdl36_fm_shadow_after_move.pruv),
  [runtime, alloc balance](tests/runtime/sdl34_rt_field_move_late.pruv),
  [moved field read](tests/must_reject/sdl34_fm_reuse_moved_field.pruv),
  [record after move](tests/must_reject/sdl34_fm_whole_after_move.pruv),
  [inout root](tests/must_reject/sdl34_fm_inout_source.pruv),
  [moved on one path](tests/must_reject/sdl34_fm_branch_maybe_moved.pruv), spec reject
  [moved field read](tests/spec/r6g8_5b_reuse_moved_field.pruv).
  Outside R-6e-2 and these forms, field moves are `type/foreign_move`. A missing or invalid
  restore, or a move between overlapping paths, has the same code and the message
  "a field moved out must be reassigned by the next statement". Moving a path held by an active
  match, collection borrow or map iteration is `type/recursive_borrow` under the overlap rules
  of R-6e-8 and R-6e-13.
  Rust emits `::std::mem::take(&mut p.f)` without cloning behind an `inout` root, and the partial move `p.f` from
  a root the function owns (a local or a `take` parameter; P10). The verifier reads the old field into
  the destination at zero cost and retains its symbolic source value until the restore.
  Owned collection fields require the Rust backend. Buffer fields also lower to LLVM: the move copies the
  field's `{ptr, len, cap}` into the destination and stores the empty array into the field without freeing,
  and the restore is an ordinary field replacement. Any other array field move is `type/array_alias`.
  Tests cover [field transfer](tests/spec/r6e_16_move_field.pruv),
  [swapping](tests/spec/r6e_16_swap.pruv), [mutable collection views](tests/spec/r6e_16_in_get_mut.pruv),
  [missing restoration](tests/spec/r6e_16_not_restored.pruv) and [held paths](tests/spec/r6e_16_held_borrow.pruv).
- R-6e-17 **Borrowing a vector as an array argument.** A read of a `Vec<i64>` or `Vec<bool>` place
  may be passed to an unmarked parameter of type `[i64]` or `[bool]`, respectively, of a Pruv
  function. The place may be a local, parameter, binder or field path. This conversion is unavailable
  for `take` or `inout` parameters, trusted Rust calls and positions other than call arguments.
  Rust passes `place.as_slice()` without allocating or copying. The verifier uses the vector's existing
  length and contents. A call that borrows a field of a vector-bearing binding cannot also move
  that binding (`type/foreign_move`). LLVM (LG-28) passes the vector header's data pointer and
  length as the parameter's pair, also without a copy. In contracts the conversion still requires
  the Rust backend (`codegen/unsupported_type`).
- R-6e-18 **Appending a slice to a vector.** `vec_extend_from_slice::<T>(inout P, s: [T]) -> ()` for `T`
  `i64` or `bool` is a whole statement and needs `! alloc`. The place `P` follows R-6e-10; other
  element types follow the record rule below or are `type/foreign_owned_type`. Rust emits `P.extend_from_slice(&(s)[..]);` with no
  per-element loop. Unless the catalog runs unchecked (verified, foreign checks not `all`, no foreign
  functions), Rust first checks `len(P) + len(s) <= 2^40` and otherwise fails as a foreign `requires`
  violation. The verifier proves the new length is at most 2^40 and sets it to
  `len(old P) + len(s)`, keeps the old prefix and makes the suffix equal to `s`, preserving sibling
  fields. LLVM (GAPFIX-14c E, LMAPJY-G1) lowers it to one reserve to `len(P) + len(s)` (amortized like Rust's
  `reserve`; the same 2^40 check first when unverified), one `memcpy` when the slice slots have the Vec slot width (a
  narrow-stored `[i64]` widens element by element) and the length store. Tests:
  [accept](tests/spec/r6e_18_vec_extend.pruv), [reject element type](tests/spec/r6e_18_extend_string.pruv),
  [reject borrowed vector](tests/spec/r6e_18_extend_borrowed.pruv),
  [run-time length check](tests/spec/r6e_18_extend_guard.pruv).
  For a record element `R`, the source is a read `Vec<R>` and the destination is an `inout Vec<R>`.
  The same length bound and alias rules apply. Each appended element is a clone of its source element,
  including owned fields. The source remains usable after the call. Rust uses `extend_from_slice`;
  LLVM copies plain records and clones records with owned storage into the reserved tail.
  [Record extension](tests/spec/lang37_extend_records.pruv).
- An owned vector can start empty with room for `n` elements using
  `vec_with_capacity::<T>(n)`, with allocation effect and a `usize` capacity bounded by 2^40. The same capacity bound
  and allocation effect apply to `map_with_capacity::<K, V>(n)` and `set_with_capacity::<K>(n)`.
  Each creates an empty table with room for at least `n` distinct keys.
  Its initial length is zero. [Runtime examples](tests/spec/lang39_replace.pruv).
- R-6e-19 **Reserving vector capacity.** `vec_reserve::<T>(inout P, n) -> ()` is a whole statement that
  needs `! alloc`; the place `P` and `T` follow R-6e-10. The verifier requires `0 <= n <= 2^40`
  (`verify/call_requires`) and keeps `len(P)`, every element and sibling fields unchanged; capacity is not
  modelled, so the proof knows only the length invariant. Rust emits `P.reserve((n) as usize);` (with the same
  run-time `requires` check as R-6e-18 when the catalog runs checked); when the unchecked reserve directly follows
  `let mut P: Vec<T> = vec_new::<T>();` the pair is one `Vec::with_capacity((n) as usize)` (LMAPFM-P1), so a writer can then `vec_push` or
  `vec_extend_from_slice` without filling the tail first. Both backends support reserving a local
  `Vec<i64>` or `Vec<bool>`, and (LLVM since LG-29) a vector of records or enums, whose element size and
  alignment come from the element layout. For every native vector element kind, LLVM reserves up to
  `min(len(P) + n, 2^40)` elements when growth is needed and caps push/insert doubling at 2^40. Tests:
  [accept](tests/spec/r6e_19_vec_reserve.pruv), [reject](tests/spec/r6e_19_reserve_unbounded.pruv),
  [records and enums on both backends](tests/spec/r6e_19_reserve_record_llvm.pruv), [capacity and take-slot IR](tests/abi/perfdebt5/check_perfdebt5.py).
- R-6e-20 **Recursion through a vector (LB1).** A field of a non-generic struct, or a payload field of a
  non-generic enum variant, may have type `Vec<S>` where `S` is a non-generic struct or enum in the same recursive
  group, e.g. `enum Value { Null, Num(n: i64), Arr(items: Vec<Value>), Obj(fields: Vec<Field>) }` with
  `struct Field { key: Vec<i64>, value: Value }`. Such a field is a plain `Vec<S>` in Rust (no `Box`) and does not
  count when checking that the type has a finite value (an empty vector ends the recursion). Generic recursion
  through a vector stays `type/recursive_generic_type`; recursion through a `HashMap` value or any other wrapper
  stays rejected (`type/foreign_owned_type` or `type/recursive_type`); HashMap payload recursion is later work.
  On `Vec<S>` the operations `vec_new`, `vec_push` (whose payload is a constructor, call result or `move`),
  `len`, `vec_get` (a borrowed read: a `match` scrutinee, a read-only argument or a field read) and
  `vec_at_mut` (in-place replacement of an element or of one of its fields, keeping order and duplicates) are
  allowed. **Size measure:** `size(x)` of such a value is 1 plus the weights of its fields, and a `Vec<S>` field
  weighs the sum of the sizes of its actual elements, whatever the owner (also a struct outside the recursive
  group that holds a `Vec<S>`). A `vec_get` element is never an owned value: returning it, binding it with `let`,
  or using it as a constructor field or `vec_push` payload is `type/foreign_owned_type`, and a `match` on it (also
  through a field, `match vec_get::<N>(ns, i).v`, also through a nested element read) borrows the outermost `ns` for the arm (`type/recursive_borrow`); a field of a borrowed element is not owned either (`type/foreign_owned_type`). A read
  parameter is not a `vec_push` payload (`type/foreign_move`; there is no implicit clone). When a generic type is
  also recursive through a `HashMap`, `type/recursive_generic_type` is reported. The verifier models that sum per element type with facts
  that hold for every real value only: an empty vector sums to 0 (also an input vector observed with `len == 0`), `vec_push` adds the size of the pushed element,
  a write through `vec_at_mut` replaces the old element size by the new one, and an element read at a proved index
  `0 <= i < len` (in code or in a contract, `size(v[i])`, also under a quantifier) has size at most the sum. The run-time check of a `requires` that indexes an element in `size` is not generated (`codegen/unsupported_type` with `--no-verify`). There is no axiom that a child is always smaller, so recursion on an
  element read from the parameter proves `decreases size(v)`, while recursion on the same value is
  `verify/recursive_decrease`. The run-time `size` contract sums the element sizes in the same way. LLVM lowers
  these types by R-6e-21.
  Tests: [accept value tree](tests/spec/r6e_20_value_tree.pruv),
  [accept last-key lookup and in-place replace](tests/spec/r6e_20_lookup_last.pruv),
  [reject same-value recursion](tests/spec/r6e_20_same_value.pruv),
  [reject generic](tests/spec/r6e_20_generic.pruv), [reject HashMap](tests/spec/r6e_20_hashmap.pruv),
  [accept LLVM tree](tests/spec/r6e_21_llvm_tree.pruv),
  [accept observed empty vector and child](tests/spec/r6e_20_observed.pruv),
  [accept moved local payload](tests/spec/r6e_20_push_moved.pruv),
  [reject element of another vector](tests/spec/r6e_20_other_vec.pruv),
  [reject old size after child replace](tests/spec/r6e_20_grow_child.pruv),
  [reject outer owner size](tests/spec/r6e_20_outer_owner.pruv),
  [reject owned element read](tests/spec/r6e_20_owned_get.pruv),
  [reject replace during a field match](tests/spec/r6e_20_field_borrow.pruv),
  [reject borrowed payload](tests/spec/r6e_20_push_borrowed.pruv),
  [reject generic HashMap](tests/spec/r6e_20_generic_hashmap.pruv),
  [reject replace during a nested element match](tests/spec/r6e_20_nested_borrow.pruv),
  [reject owned field of a borrowed element](tests/spec/r6e_20_field_owned.pruv),
  [accept quantified child size](tests/spec/r6e_20_forall_child.pruv).
- R-6e-21 **Owned collections in values on LLVM, and across the host boundary (LB3).** On the LLVM backend a
  `Vec<S>` of R-6e-20 is a `{ ptr, i64, i64 }` (data, length, capacity) with the `S` values stored inline, and a
  `Vec<i64>` / `Vec<bool>` field of a struct or enum payload is the same native vector (R-6p-12); the operations of R-6e-20 print the
  same output as the Rust backend. Each owned value is created, overwritten, moved and dropped exactly once: an
  assignment builds the new value before it drops the old one, `move` leaves an empty place that drops to nothing,
  and growing a vector moves its elements without a copy. **Host ABI (V4).** On the Rust backend such values cross
  a call by Rust ownership (passed by value, the receiver owns and drops them; read parameters are borrows). On the
  LLVM backend a native vector or a §6d handle never crosses the C ABI, except the scalar vector, String and eligible record vector
  positions of a root host entry, eligible tuple components, enum payloads and owned fields of a first inout state (R-6p-12 through R-6p-17, as `pruv_owned_v1` descriptors); any other host entry whose signature has one is
  rejected as under the Limits below (`type/entry_signature`, or `codegen/unsupported_type` at the LLVM layer). The
  allocator that made a block frees it: native vector buffers use the runtime node allocator
  (`pruv_node_alloc_v1` / `pruv_node_realloc_v1` / `pruv_node_free_v1`), §6d handles the shim's Rust allocator, and the two are never mixed.
  On failure (a resource failure or a failed run-time check) the program stops; values owned by the failing call
  are not handed back, and the moved arguments of a call belong to the callee from the call on. A future C ABI for
  owned collections must name the allocator in the symbol version (as `_v1` does) and give the free function with
  the value. Borrowed views lower to `{ ptr, i64 }` on LLVM (R-6g9-1) and borrowing structs (R-6g-11) to an
  aggregate whose `ref` fields are that pair (R-6g9-2); neither crosses a host entry (`type/borrow_signature`),
  except the borrowed entry results of R-6f-7 (Rust and LLVM) and the read `ref S` entry
  parameter of R-6g9-21 (Rust `&S`; LLVM bindings `&S` in the element layout; raw "c" `codegen/unsupported_type`).
  Tests: [accept LLVM tree](tests/spec/r6e_21_llvm_tree.pruv),
  [reject host entry](tests/spec/r6e_21_host_entry.pruv); measurements and the test table in
  L3_LB3 (`pruv-internal/notes/docs/L3_LB3.md`).
- R-6e-22 **Vectors of declared aggregates on LLVM (L-gaps VL).** The native vector of R-6e-21 also holds a declared
  non-recursive struct or enum `S`, wherever `Vec<S>` occurs: a struct field, a parameter (including `inout`), a
  result, a `let`, or a `vec_new` / `vec_push` / `vec_get` / `vec_at_mut` call, for every element type the checker
  admits as a vector element (a plain value, or an owned aggregate with `[u8]`, `[u16]` or `[i64]` buffers or `Vec<i64>` / `Vec<bool>`
  handles, including the [owned enum payloads](tests/spec/bm25c_payload.pruv) of R-6e-3). Replacing a slot drops
  the old variant’s owned fields. Growing a borrowed vector updates its header in the active variant.
  Each element is dropped with its owned fields when the vector
  is dropped or replaced, and a field assignment through `vec_at_mut` drops the old field value. Output and the
  allocation balance match the Rust backend. An internal vector element can own a native String field. A root host entry with a nominal vector element accepts R-6p-14 and R-6p-21 records and the value enums specified in R-6p-21; `Vec<Vec<i64>>` is internal only (R-6e-22b) and stays `type/entry_signature` at a host entry except as a bare result (R-6f-12a) or bare read parameter (R-6f-12b, [accept](tests/spec/r6f_12a_nested_vec_result.pruv)) ([accept owned vector of aggregates](tests/spec/r6p_9_owned_vec.pruv)). Tests: [accept field, inout and vec_at_mut](tests/spec/r6e_22_vl_struct.pruv),
  [accept handle field, plain enum and copy struct](tests/spec/r6e_22_vl_plain.pruv),
  [accept String element field](tests/spec/r6e_22_vl_string.pruv),
  [accept read-only parameter and result in legacy mode, both backends](tests/spec/lg3_vec_struct.pruv).
- R-6e-22b **Two-level vectors `Vec<Vec<T>>` (LG7-5, rows LMAPAI-G1, LMAPPLAN133-G1).** A vector whose element is a
  `Vec<T>` row with `T` = `i64`, `bool` or `String` is a supported type in internal code: a `let`, a struct field, an
  internal parameter (read, `inout`, `take`) and a result. `vec_new::<Vec<T>>()` makes an empty one and
  `vec_push::<Vec<T>>(move rows, move row)` moves the row in (Rust `rows.push(row)`; a named row argument without
  `move` is `type/foreign_move`, a fresh row such as `vec_new::<T>()` moves by itself, there is no implicit deep copy). `vec_get::<Vec<T>>(rows, i)` is a read view of row `i`, never a
  copy: it is bound only as `let row: ref Vec<T> = vec_get::<Vec<T>>(rows, i);` (the R-6g9-21 `ref` local; hand Rust
  `let row = &rows[i];`, emitted `let row: &Vec<T> = &rows[i];`), passed to a read parameter, or read in place by
  `len(...)`; binding it to an owned `Vec<T>` local is `type/foreign_owned_type`, and a `ref Vec<T>` local of any other
  source or a `ref Vec<T>` parameter is `type/borrow_signature` (a read `Vec<T>` parameter is already a borrow). While a row view is live the outer
  vector cannot be changed (`type/borrow_conflict`, R-6g9-21). In proofs the outer vector is a length and an
  index-to-row map; each row is a length-carrying buffer (its cells are the R-6e-21 element values, UTF-8 for
  `String`), a push keeps the old rows, and every outer and inner index needs its own bound proof
  (`verify/call_requires`). Contracts may read `rows[i]` and `len(rows[i])`. A third level
  (`Vec<Vec<Vec<T>>>`), `Vec<HashMap<..>>` and other row elements stay `type/foreign_owned_type`; host entries with
  a nested vector, also inside a record or enum, are `type/entry_signature`, except a bare
  `Vec<Vec<T>>` result (R-6f-12a) and a bare read parameter (R-6f-12b). On LLVM (LG7-6) each row's
  `{ ptr, len, cap }` header is stored inline in the outer slot (24 bytes, align 8 on 64-bit), as hand Rust: a push
  or a move copies the row header only, outer regrowth moves the headers and never touches the row buffers, a
  `ref Vec<T>` row local is a non-owning copy of the header, the outer drop frees every initialised row (and each
  `String` cell) once on every exit path, and the clone of an owning value (such as a record holding the outer vector)
  builds independent row and cell buffers. Allocations equal hand Rust (no per-row extra allocation). Tests:
  [accept parameter](tests/spec/r6e_22b_nested_vec_param.pruv),
  [accept push keeps old rows](tests/spec/r6e_22b_nested_vec_push_keeps.pruv),
  [accept runtime rows, UTF-8 cells, move from a field, regrow](tests/runtime/lmapai_rt_nested_vec_move.pruv),
  [reject lost row length](tests/spec/r6e_22b_reject_push_lost_row.pruv),
  [reject row bound](tests/spec/r6e_22b_reject_row_bound.pruv),
  [reject row copy](tests/spec/r6e_22b_reject_row_copy.pruv), [reject entry record](tests/spec/r6e_22b_reject_entry_record.pruv), [accept LLVM native](tests/spec/r6e_22b_nested_vec_llvm.pruv),
  [accept drop once on early return](tests/runtime/lmapai_rt_nested_vec_drop.pruv),
  [accept runtime contract rows, size, clear, take](tests/runtime/lmapai_rt_nested_vec_contract.pruv),
  [reject depth](tests/must_reject/lmapai_nested_vec_depth.pruv),
  [reject missing move](tests/must_reject/lmapai_nested_vec_missing_move.pruv).
- R-6e-23 **Handing a String over as a str (L-gaps 3).** `string_into_str(move s) -> str` consumes the owned
  `String` `s` (a `take` argument: a `take` parameter, an owned local, or another `move` source) and gives its
  buffer to the result without copying, so it needs no `! alloc` (hand `let t: String = s;`). After the call `s` is dead until reassigned. The proof
  knows `len(result) == len(s)` and every byte (`result[i] == s[i]`), as for `string_to_str`. `string_to_str(s)`
  stays the borrowing copy; the copy-free form is chosen by writing `move`. Moving a borrowed parameter or using
  `s` afterwards is `type/foreign_move`. Code: Rust passes the `String` itself; LLVM moves the native `String`'s
  buffer, length and capacity into the result (no `pruv_copy_v2`, no helper call; the moved local is left empty).
  An empty `String` hands over whatever buffer it has (null with capacity 0, or a reserved block), still with no
  copy and no allocation. Tests: [accept](tests/spec/lg3_into_str.pruv), rejects
  [borrowed parameter](tests/spec/lg3_into_str_borrowed.pruv),
  [use after the handover](tests/spec/lg3_into_str_use_after.pruv),
  [wrong length postcondition](tests/spec/lg3_into_str_ens.pruv).
- R-6e-23b **Handing an owned str over as a String (SD-LANG-15, gap 55).** `str_into_string(move v) -> String` is the
  inverse of R-6e-23: it consumes an owned `str` (an owned local, the payload binder of an owned `match` scrutinee, a
  field moved under the R-6e-23 field rules, or a call result) and gives its buffer to the `String` without copying, so it
  needs no `! alloc` (hand Rust `let u: String = v;` / `Some(v)`, since a `str` value is a Rust `String`). This keeps a
  decoded `str` payload (`Field::Value(text: str)`) on the hand single copy when it is stored as `Option<String>`;
  `Option<str>` stays `type/type_argument` (the `String` form is the type argument). After the call `v` is dead until
  reassigned. The proof knows `len(result) == len(v)` and every byte, as for `string_from`, with the same requires
  `len(v) <= 2^40` (`verify/call_requires`). Rejected: a bare name without `move` (`type/foreign_move` "missing move in a
  consuming argument"), a later use (`type/foreign_move` "use after move"), a read parameter or the payload binder of a
  read parameter (`type/foreign_move` / `type/array_alias`, Rust `&str`; the fix is a `string_from` copy, since a `take`
  str parameter is itself rejected), and any other argument such as a literal, a field read, a value `if` / `match`, or a
  call whose result borrows an argument (`ref str from(s)`) (`type/foreign_move` "str_into_string needs an owned str";
  copy it with `string_from`). A field `move h.t` follows the R-6e-23 field rules (an owned local is then partly moved;
  restoring the field in the next statement is not a field rule, as for a `String` field). Code: Rust emits the argument
  itself (no helper call); LLVM hands the buffer, length and capacity of the moved local, binder or field over (the
  `move` already emptied the source; no `pruv_copy_v2`), so no buffer is copied or left without an owner. An owned call
  result is handed over too, after the length check (SD-LANG-18, [runtime, no copy](tests/runtime/sdl18_opt_str_handoff.pruv)).
  SD-LANG-34 (row 55 / 13b closed): the decoded-field shape `Text::Decoded(v) => Field::Value(move v)` on an owned
  local, then `Some::<String>(str_into_string(move v))`, moves the one buffer through both enums with no copy (hand
  `get_str(..).map(str::to_owned)` copies once); the same move from a read parameter's binder stays
  `type/array_alias` ([enum hop](tests/spec/r6e_23b_enum_hop.pruv),
  [read parameter hop](tests/must_reject/sdl34_str_hop_read_param.pruv)). Tests: [accept](tests/spec/r6e_23b_str_into_string.pruv),
  [runtime](tests/runtime/sdl15_str_into_string.pruv), rejected: [missing move](tests/spec/r6e_23b_missing_move.pruv),
  [not owned](tests/spec/r6e_23b_literal.pruv), [read parameter binder](tests/spec/r6e_23b_read_param_binder.pruv),
  [use after](tests/must_reject/sdl15_str_into_string_use.pruv), [read parameter](tests/must_reject/sdl15_str_into_string_param.pruv), [borrowed call result](tests/spec/r6e_23b_borrowed_call.pruv), [value if](tests/spec/r6e_23b_value_if.pruv), [module call accepted](tests/spec/r6e_23b_module_call/root.pruv), [runtime field move](tests/runtime/sdl15_str_field_move.pruv).
  SD-LANG-17: the hand form (the argument itself) is for verified code only; `--no-verify`, `--foreign-checks all` and
  a program with a trusted function keep the wrapper, which checks `len(v) <= 2^40` like LLVM. The String keeps every
  byte. Tests: [`--no-verify`, runtime](tests/runtime/sdl17_str_into_string_nv.pruv), [bytes](tests/spec/r6e_23b_bytes.pruv),
  [wrong byte](tests/spec/r6e_23b_bytes_wrong.pruv).
- R-6e-24 **Return inside a mutable element arm (L-gaps 15).** A `return` (with or without a value) may stand inside
  the `Some` arm of `map_get_mut` or `vec_at_mut` (R-6e-4, R-6e-7), also inside arms nested on disjoint fields
  (R-6e-8); it ends the borrow like hand Rust `return` inside `if let Some(d) = v.get_mut(i)`. The verifier first
  evaluates the returned value, then writes every enclosing arm's binder back into its collection, innermost first
  (the same write-back, element-size sum included, as at the end of the arm), and proves the postcondition on that
  state. The returned value cannot move a field out of the binder (R-6g8 field moves still need the restoring next
  statement, `type/foreign_move`); `break` / `continue` out of the arm stay `type/loop_jump_map` and a `return`
  inside a map iteration stays `type/foreign_contract`. Code: Rust emits the `return` inside the `get_mut` match;
  LLVM's `vec_at_mut` binder is the element's slot, so the change is already in place. Tests:
  [accept vec](tests/spec/lgaps15_arm_return.pruv), [accept map](tests/spec/lgaps15_arm_return_map.pruv), rejects
  [change before the return is kept](tests/spec/lgaps15_arm_return_lost.pruv),
  [nested arm writes both back](tests/spec/lgaps15_arm_return_nested_lost.pruv),
  [moving a field out at the return](tests/spec/lgaps15_arm_return_move.pruv). When the collection path starts at
  a place alias (`let a = inout c; .. vec_at_mut(inout a.docs, i)`), the write-back, at the arm's end or at the
  `return`, rebuilds the path on the alias target's current value, so a sibling field written through the target
  inside the arm is kept ([accept](tests/spec/lgaps15_arm_return_alias.pruv),
  [reject](tests/spec/lgaps15_arm_return_alias_lost.pruv)).
- **Values, not pointers.** Recursive and buffer-bearing values are independent: copying one deep-copies everything,
  and changing a copy never changes the original. Parameters, field reads and `match` bindings are read-only views
  and do not allocate (the one exception: R-6e-12a moves an array binder out of a consumed scrutinee). Putting an existing value into an owning place (`let`, assignment, constructor field,
  `return`) copies it and needs `! alloc`; a fresh constructor or call result moves without a copy. Any constructor
  of a recursive value needs `! alloc`. While a `match` arm views part of a mutable local, that local cannot be
  changed (`type/recursive_borrow`). Whole-value `==`/`!=` on values that contain arrays (including a `[T; N]` struct field), strings or owned collections is rejected
  (`type/eq_type`); compare tags, lengths and elements instead. The same holds through generics (P7-1 R1): a call
  that binds a type parameter compared with `==`/`!=` in the callee's contracts or cost clauses (directly, or by passing it on to
  such a callee) to a type holding a `[T; N]` (alone, in a struct, or in an `Option`/enum payload) is `type/eq_type`
  at that call; other generic calls take such types as usual.
- **Limits.** Recursive and buffer-field types cannot be generic arguments, `Option`/`Result` payloads or G6
  collection elements, except the owned aggregates of R-6e-3 and the vector edges of R-6e-20. Functions whose signatures use these types are internal, except
  the Rust entries in R-6e-5, R-6e-6 and R-6f-2. In explicit mode other host entry signatures
  with such types are `type/entry_signature`. A property such as "x is somewhere in the tree"
  must be stated with the existing contract operations, and not every recursive property is
  expressible. Proofs about deeply nested or very wide types can be slow. Native stack depth is not checked: very
  deep recursion, copying or freeing can overflow the stack (a resource failure, never a successful result).
  `--no-verify` does not check `decreases` and may recurse forever. Run-time `requires` that use `size`, `==` or
  field reads of recursive values count one unit of the 2^30 contract budget per node visited.
- **New error codes:** `decreases_syntax`, `recursive_decreases` (missing measure), `recursive_polymorphism`,
  `recursive_generic_type`, `recursive_borrow`, `size_type`, `recursive_nonneg`, `recursive_decrease`; reused:
  `recursive_type` (type without a finite value), `field_type`, `type_argument`, `eq_type`, `missing_effect`.

## 6f. Modules and visibility (G4)
Full contract: `docs/G4_SPEC.md` (§10–§13 are the implemented decisions). Example: `examples/g4_backend/`.
```
// root.pruv                               // arithmetic.pruv
mod arithmetic;                            pub fn increment(x: i64) -> i64
pub fn bounded(x: i64) -> i64                requires 0 <= x && x <= 10
  requires 0 <= x && x <= 10                 ensures result == x + 1
  ensures result == x + 1                  { return x + 1; }
{ return crate::arithmetic::increment(x); }
```
- **Files.** The command-line file is the root. `mod name;` (top level only) loads `name.pruv` next to the root;
  inside `a.pruv`, `mod b;` loads `a/b.pruv`. Only declared files are loaded, each exactly once. No inline modules,
  `pub mod`, path attributes or `mod.pruv`.
- **Explicit mode.** A root that contains `mod` or a top-level `pub` switches the whole program to explicit
  visibility. Then unmarked `fn`/`struct`/`enum` items are private to their file. A root with neither keeps the old
  single-file rules and output unchanged.
- **Paths.** Other modules' items are reached only by full paths from `crate`: `crate::math::clamp(x)`,
  `crate::model::Event::Hit`, `crate::model::Pair<i64, bool>`, `crate::math::first::<i64>(a)`. Plain names look only
  in the same file, then builtins. There is no `use`, `self`, `super` or relative path.
- **Visibility.** `pub` makes an item usable from every module. Fields and variants of a visible type are always
  visible. A public signature or contract may mention only public types and items (checked through field types too);
  a function a public contract calls directly must be `pub` (section 6, user functions in contracts);
  private helpers are fine inside bodies. A constant is a value, not an item a caller must see: a
  public contract may use a private constant of its own module ([test](tests/spec/p12b_private_const_contract/root.pruv)). `pub trusted rust fn` is rejected: wrap it in a public Pruv function.
- **Function attributes.** Write at most one of `#[cold]`, `#[inline]` or `#[inline(always)]` directly before a
  non-`pub` top-level `fn` item (generic fns allowed, any module). The attribute affects generated Rust (R-7-3);
  checking and verification are unchanged. Other attributes and arguments are `parse/unknown_attribute`.
  A recognized attribute before `pub fn`, `opaque fn`, `trusted rust fn`, a type, `mod`, another attribute or the
  end of the file, and any `#[` inside a body, is `parse/attribute_position`.
- **Host entries.** In explicit mode only root `pub` non-generic functions are host entries by default. Node-API may also select individual child entries (R-7-9). A parameter of
  collection, recursive or buffer-field type, or an `inout` parameter (section 6g, Host limits), is
  `type/entry_signature`, subject to R-6p-8, R-6e-5, R-6e-6, R-6f-2, R-6f-4, R-6f-6, R-6f-9, R-6f-11, R-6f-15 and R-6e-31m. The same restriction applies to results, subject to R-6p-8, R-6f-1, R-6f-3, R-6f-7, R-6f-8, R-6f-12 and R-6f-23. Ordinary entries can be
  exported through `--rust-bindings` and the LLVM
  `pruv_abi_<name>` interface. Unselected child `pub` functions are for Pruv callers only. An optional root `main`
  must be `pub fn main() -> ()`. A child `main` is an ordinary function.
- R-6f-1 **Vector entry results.** In explicit mode a root `pub` non-generic function may return `Vec<i64>` or
  `Vec<bool>`. The generated Rust module exposes it like any other host entry (`pub fn`, or `pub(crate) fn` under
  manifest `raw_entries`, section 7 Raw entries) returning `::std::vec::Vec<i64>` or `::std::vec::Vec<bool>`.
  LLVM and `--rust-bindings` expose scalar vector results through R-6p-12 and record vector results through R-6p-14. Vector results of eligible R-6p-21 records are native on LLVM; other vector results that pass the earlier parse and type checks are rejected at LLVM host entries with `codegen/unsupported_type` naming the entry, and `Vec<Vec<i64>>` is `type/entry_signature` (internal only, R-6e-22b; [reject](tests/spec/r6e_22b_reject_entry_record.pruv)) except as a bare result (R-6f-12a) or bare read parameter (R-6f-12b). Outside R-6p-8, other collection and
  extended-type results remain `type/entry_signature`. Legacy mode is unchanged.
- R-6f-2 **Typed resident state entries.** In explicit mode the first parameter of a root `pub` entry may be
  `inout st: S` for a non-generic struct `S`, including a state struct (R-6e-3). The Rust backend emits it,
  as `pub fn e(st: &mut S, ...)`, or `pub(crate) fn` under `raw_entries` "crate" or "unsafe" where the host keeps
  a `PruvStore<S>`. LLVM and its Rust bindings accept the flat states in R-6p-15. Other LLVM states and Rust `raw_entries` "c" are rejected with
  `codegen/unsupported_type` naming the entry. `requires` on `st` are checked at entry and skipped under
  `--trust-callers`, like other entry `requires`.
- R-6f-3 **Struct entry results.** In explicit mode a root `pub` non-generic function may return a
  non-generic struct `R` that has at least one collection field, whose fields are plain values (no
  `[T]` or `str` buffer anywhere),
  `Vec<i64>`, `Vec<bool>`, `Vec<String>` or `Vec<E>` for an owned aggregate `E` (R-6e-3). Since R-6p-21 `E` may hold `Vec<String>`,
  `Vec<S>` or `[u8]` fields (a nested `Vec<Effect>` with `Vec<String>`, a `Vec<Reply>` with `Vec<String>`, a `Vec<Sess>` with a `[u8]` field are accepted on both backends:
  [nested element](tests/spec/r6f_3_nested_element.pruv), [nested String field](tests/spec/r6f_3_nested_vec_string_field.pruv), [buffer element](tests/spec/r6f_3_buffer_element.pruv), [enum payload](tests/spec/r6f_3_enum_llvm.pruv)). The Rust entry returns `R` by value (`pub fn e(..) -> R`, fields `pub`), so the host
  owns the moved-out result without a copy. A `Vec<String>` field is exposed as
  `::std::vec::Vec<::std::string::String>`. Its length and the length of each string must be at most
  2^40, as in R-6d-1. The entry trusts those length bounds for the returned field.
  Except for R-6f-3a, a `HashMap` field (`type/entry_signature`, [reject](tests/spec/r6f_3_reject_map_field.pruv)) and other nested collections outside R-6p-21 remain rejected. LLVM supports scalar and string vector fields through the R-6f-16 word ABI.
  LLVM also accepts vectors of plain scalar-field records. R-6p-21 adds native record results and nested record vector fields. Legacy mode is unchanged.
  The entry may also return a non-generic enum `E` whose payload fields are plain values, `Vec<i64>`,
  `Vec<bool>` or such a struct `R` without a `Vec<String>` field, with at least one owned field.
  A non-generic enum can also own an `Option<String>` or `Vec<String>` directly. Construction moves the
  value into the active variant. A read borrows it. Returning the enum transfers ownership of the active
  payload to the caller, including each string of the vector. `None`, `Some("")` and an absent variant remain
  distinct. See [runtime](tests/runtime/lang51_enum.pruv). The Rust entry returns `E` by value
  (`pub fn e(..) -> E`, a `pub enum`), so a variant's collections move to the host without a copy. Other
  payloads stay `type/entry_signature` and the LLVM backend rejects enums outside R-6p-16 with `codegen/unsupported_type`.
- R-6f-3a **Rust host results and borrowed events.** A direct result of a root host entry can be
  `Option<[u8]>`. Rust returns `Option<Vec<u8>>` by value. A direct `alloc` in `Some` takes the
  expected byte element type. Inputs of this type stay [rejected](tests/must_reject/entry_bytes_param.pruv).
  A root entry can also return a non-generic Pruv record containing a `HashMap<String, i64>` field
  alongside other such maps, `i64`, `f64`, and vectors of host elements or plain collection records.
  The existing restrictions on nested vectors and owned option fields still apply.
  A map with [integer keys](tests/must_reject/entry_index_map.pruv) does not qualify.
  Both results move the owned storage into the host. Neither adds a C layout
  ([LLVM bytes](tests/must_reject/entry_bytes_llvm.pruv), [LLVM index](tests/must_reject/entry_index_llvm.pruv)).
  A shared enum parameter can hold an owned vector of records and optional text. This additional
  Rust form accepts a non-generic enum with non-recursive, non-generic, unsealed Pruv records,
  vectors of those records, `Vec<String>`, `String`, `Option<String>`, `bool` and `i64`.
  The caller lends the enum. The normal representation checks descend through the active variant,
  including present text payloads that the function can read. This does not admit a
  [consuming event](tests/must_reject/entry_event_take.pruv).
  See the [Rust host probes](tests/l3/abi/check_proven_entries.py).
- R-6f-4 **Owned String entry parameters.** A Rust host entry, with or without a state
  parameter, may take an owned `String` using `take key: String`; the wrapper passes ownership
  to the body without a copy. A direct LLVM host entry uses R-6p-13.
- R-6f-6 **Owned aggregate entry parameters.** In explicit mode a Rust host entry may take a parameter
  `x: S` or `take x: S` of an owned aggregate `S` (R-6e-3), including one with `Vec<i64>`, `Vec<bool>`,
  `String` or `[u8]` fields. A borrowed `x: S` is `x: &S` in Rust and a `take x: S` is `x: S`, moved into the
  body without a copy; a `[u8]` field is `Vec<u8>`. Outside R-6p-8, field lengths (at most 2^40, section 7
  item 6) are trusted, not checked per call, for both the borrowed and the `take` form; the host caller must keep them. `requires` on `x` are checked at entry unless `--trust-callers`.
  The rs/rust backend retains R-6p-8's per-element 2^40 length checks because Rust String and Vec lengths can exceed 2^40 on 64-bit hosts; on 32-bit hosts the check is dead since `isize::MAX < 2^40`.
  A `take` parameter follows R-6e-12 in the body (`type/foreign_move` after a move). A struct that is not an
  owned aggregate (a `[bool]` or `str` field, a generic struct) is not covered by this rule (an `[i64]` field
  is covered since L-gaps 13, [accept](tests/spec/lgaps13_entry_i64_buffer.pruv)); it keeps
  the plain-value and R-6e-6 entry rules and is otherwise `type/entry_signature`.
  R-6p-21 admits eligible LLVM records as read and take parameters, including records with a `Vec<S>` field on both backends
  and (GAPFIX-7b) flat records whose owned fields are only `String` or `[u8]` ([accept](tests/spec/r6f_6_llvm.pruv)).
  Other owned aggregates retain `codegen/unsupported_type` on LLVM and under `raw_entries` "c".
- R-6f-7 **Borrowed view entry results (LGAP-CONTRACT LG-3, 2026-12-04).** In explicit mode a root `pub` non-generic
  host entry may return `ref str` or `ref [u8]` (R-6g-11) with `-> ref T from(p1, .., pn)`. The `from` list is
  non-empty, names each parameter at most once, and names direct read `str` / `[u8]` parameters or a read text vector under R-6g9-23 (not `take`,
  `inout`, a field path, `host`, a scalar or another type); anything else, and any other borrowed type at an entry
  (such as a borrowing struct), stays `type/borrow_signature`. The same direct sources also allow
  `Option<ref str>` and `Option<ref [u8]>` results under R-6g9-8. The Rust entry and LLVM Rust binding
  return `Option<&'a str>` or `Option<&'a [u8]>`. The LLVM output slot is 24 bytes, aligned to 8,
  with a 64-bit presence tag followed by the pointer and byte length. None clears both payload slots.
  Some preserves even an empty non-null view's address. The tag alone decides presence.
  LANG-57 adds `Option<ref R> from(p)` at a typed Rust entry with a single read record source,
  no `take` or `inout` parameters and no cost clause. Both records own storage. Return `None`,
  `Some(p)`, a field projection in `Some`, or `Some(vec_get::<R>(place, i))` rooted in that source.
  A read row may select an inner vector. The logical result is an `Option<R>`. Internal calls to
  this entry are rejected. The Rust binding returns `Option<&'a R>` from the original record by
  slot identity, including for equal elements. No raw C entry is emitted. See [lookup](tests/spec/lang57_loan.pruv).
  Tests cover [both payloads and two sources](tests/spec/lang54.pruv), [missing source](tests/spec/r6f_7_option.pruv)
  and [wrong source](tests/spec/lang54_escape.pruv). GAPFIX-14a S4d (LG-3, 2026-12-08): a
  `ref [u16]` result is allowed the same way, its `from` list naming only direct read `[u16]` parameters (Rust
  `pub fn clip16<'a>(s: &'a [u16], ..) -> &'a [u16]`; LLVM `{ ptr, len }` with `len` in u16 elements in the 16-byte out
  slot, bindings `&'a [u16]`). Tests: [accept](tests/spec/g14a_s2b_u16_entry.pruv),
  [runtime, non-zero start, empty, two sources, both backends](tests/runtime/g14a_2b_entry_u16_view.pruv),
  [from a `[u8]` parameter](tests/spec/g14a_s2b_u16_from_u8.pruv), [from `inout`](tests/spec/g14a_s2b_u16_from_inout.pruv),
  [outside the from list](tests/spec/g14a_s2b_u16_escape.pruv). The body follows R-6g-11:
  a result whose provenance is outside the `from` list is `type/borrow_escape`, a `str` cut not proved on a
  character boundary is `verify/utf8_boundary`, and a `[u8]` → `str` view not proved valid UTF-8 (for example by
  `requires utf8_valid_span(b, lo, hi)`) is `verify/utf8_invalid`. The Rust entry is
  `pub fn e<'a>(s: &'a str, ..) -> &'a str` (or `&'a [u8]`), body and wrapper, with no copy; the `raw_entries`
  "unsafe" forwarder (`pub unsafe fn e<'a>`) and the `--proven-entries` twin (`&'a PruvStr` / `&'a PruvArr<u8>`)
  keep the same lifetime, so the Rust borrow checker holds the host to it. A `--no-verify` build keeps the
  R-6g-10 run-time boundary / UTF-8 checks of the view before it is returned. Entry `requires` are checked as for
  other entries; `ensures` on the result are proved, not checked at run time (no run-time promise). GAPFIX-2: the
  LLVM backend covers it. The raw `pruv_abi_<f>(args.., ptr %out)` writes `{ ptr, len }` of the result (16 bytes, the
  slot of an owned `str` / `[u8]` result) with no `pruv_shrink_v2`, no copy and no allocation, and the host never
  frees it. For plain borrowed byte and text results with ordinary shared slice, text, scalar integer,
  boolean, fieldless enum or `Option<usize>` inputs, the private typed twin returns the two-word descriptor
  by value (hidden first return pointer on Win64). The bytes belong to a `from` argument (or are static data) and are valid only while the host keeps that
  argument alive and unmodified. `--rust-bindings` returns `&'a str` / `&'a [u8]` tied to the `from` arguments. The
  `raw_entries` "c" (Rust and LLVM) has no view ABI and rejects it (`codegen/unsupported_type`). The node bridge
  (bridge/node) compiles a fixed source list with hand-written adapters and has no view adapter: no bridge source
  uses a view result, and a view-returning entry added there would need its own adapter (no diagnostic exists for it).
  The writable out slot must not overlap the argument bytes or descriptors (the host owns that contract, as for every
  entry). A result that may come from `from(a, b)` is valid only while both `a` and `b` stay alive and unmodified
  (the Rust binding gives it the shared lifetime `'a`, the intersection). Tests:
  [runtime both backends](tests/runtime/gapfix2_entry_views.pruv), [local](tests/must_reject/gapfix2_entry_local.pruv),
  [owned temp](tests/must_reject/gapfix2_entry_temp.pruv), [inout](tests/must_reject/gapfix2_entry_inout.pruv), [legacy stays internal](tests/spec/r6f_7_legacy_internal.pruv), [runtime](tests/spec/r6f_7_view_results.pruv),
  [unsafe forwarder](tests/spec/r6f_7_raw_unsafe.pruv), [proven twin](tests/spec/r6f_7_proven.pruv),
  [bad from](tests/spec/r6f_7_from_inout.pruv), [escape](tests/spec/r6f_7_escape.pruv),
  [UTF-8 boundary](tests/spec/r6f_7_utf8_boundary.pruv), [UTF-8 bytes](tests/spec/r6f_7_utf8_invalid.pruv),
  [LLVM](tests/spec/r6f_7_llvm.pruv), [raw C](tests/spec/r6f_7_raw_c.pruv).
- R-6f-8 **Owned String option entry results (LGAP-ENTRY LG-11, 2026-12-04).** In explicit mode a Rust host entry
  may return `Option<String>`, `Result<String, E>` or `Result<Option<String>, E>` (R-6e-29) where `E` is a plain
  host value (a scalar such as `i64`, `f64` or `bool`, a tuple of plain values, or a plain enum or struct; a `String`
  error stays `type/entry_signature`; an array or `Vec` error is `type/result_error_type` as for any `Result`). The Rust
  entry returns the value as is (`pub fn e(..) -> ::std::option::Option<::std::string::String>`), so the host owns
  the moved-out string without a copy; its length is trusted like an R-6p-8 `String` result. Parameters of these
  types stay `type/entry_signature`, except a read `Option<String>` parameter (R-6f-15). On LLVM (L-LG11) `Option<String>` and
  `Result<String, E>` cross as a tagged descriptor `{ tag, pruv_owned_v1, err }` (32 / 40 bytes) when `E` is `i64`,
  a unit struct (error word 0) or a fieldless enum (error word = variant index in declaration order; the binding
  rebuilds the variant with an explicit `match` on `Err` only) (GAPFIX-14c D, LMAPQS-G4, LMAPUL-G1);
  `Result<Option<String>, E>` (48 bytes) needs `E = i64`. Other errors (payload enums, records with fields, generic
  unit structs and generic enums, on `--emit ll` and `--emit obj` alike) and a `raw_entries = "c"` program on either
  back end reject the entry with `codegen/unsupported_type`
  ([generic unit error](tests/must_reject/g14c_d_generic_unit_error.pruv),
  [raw_entries c](tests/must_reject/g14c_d_raw_c_result_string.pruv)). Tests: [runtime](tests/spec/r6f_8_string_results.pruv), [LLVM](tests/spec/r6f_8_llvm.pruv),
  [String error](tests/spec/r6f_8_string_error.pruv),
  [unit / enum error on LLVM](tests/runtime/g14c_rt_result_string_err.pruv).
- R-6f-9 **`Vec<String>` entry parameters (LGAP-ENTRY LG-13, 2026-12-04).** In explicit mode a Rust host entry may
  take a read `words: Vec<String>` (Rust `&::std::vec::Vec<::std::string::String>`) or `take words: Vec<String>`
  (Rust `::std::vec::Vec<::std::string::String>`, moved into the body without a copy). Like R-6p-8 the entry checks
  the vector length and every string length against 2^40 before the body (`pruv: invalid representation`).
  PERFRM4-E1 (2026-12-04): in verified Rust output a read parameter whose every mention is `len(words)`,
  `vec_get(words, i)` or the whole vector passed to a function parameter of the same kind checks each string where
  `vec_get` reads it instead, with the same message, so a call that never reads an element has no per-element loop
  (an unread element cannot change the result). Other parameters, `take` ones and `--no-verify` keep the loop.
  An `inout` `Vec<String>` stays `type/entry_signature`. The original LLVM (LGAP-LLVM) parameter forms are as follows. LLVM takes a `take` one next to plain bool / integer parameters, read parameters (`str`, arrays, `Vec`; a read
  `Vec<String>` next to a `take` one is outside LG-13) and other `take Vec<String>` ones (LGC2-P1: a move ends every borrow of the vector and two
  owned values are distinct, so the typed Rust binding, whose caller is safe Rust, cannot alias them), and a read one
  (LG-LLVM-4, LMAPAJ-G1 / LMAPAK-N1) next to any parameters that are read or `inout` arrays (LMAPHM-G1: `&mut [T]`
  cannot alias `&[String]`). The
  signatures only this relaxation accepts have no raw C `pruv_abi_<f>` symbol (the raw entry checks no overlap of string element buffers), only
  `pruv_abi_<f>__typed`, the unchecked entry that only the safe Rust binding is supported to call (it stays a linkable
  symbol, so C code that declares it by hand is outside the supported ABI), so the documented C name fails to link instead of aliasing arguments
  (GAPFIX-1b; [signature check](tests/abi/check_vecstr_typed_only.py),
  [taken vectors with read arrays](tests/spec/lgfix1_llvm_take_vecstr.pruv),
  [a failing `requires` frees both taken vectors](tests/spec/lgfix1_llvm_take_vecstr_fail.pruv),
  [read vector with `inout` array](tests/spec/lgfix1_llvm_read_vecstr_inout.pruv)). Its Rust bindings pass a read vector as a view array
  of `{ptr,len,cap}` triples that sits on the stack for up to 32 strings, so a typical call allocates nothing
  (PERFRM4-E3, LG-LLVM-2), through the `__typed` entry: the views come from `&[String]` (valid UTF-8, `len == cap`),
  so that entry checks only each string length against 2^40 inline, without the per-element descriptor and UTF-8
  calls of the C entry (LMAPAP-P1). LG-LLVM-9 (2026-12-04): in verified LLVM output the `__typed` entry applies the
  PERFRM4-E1 rule above to such a read parameter (no per-element loop; the body checks each string `vec_get` reads
  against 2^40, same message); the C entry and `--no-verify` keep the loop
  ([LLVM lazy](tests/spec/lgllvm9_lazy_elem.pruv)). LG-LLVM-DEBT-3 (LGLLVM6-V1): a contract may also read `v[k]`
  when the entry's checked top-level `requires` contains a conjunct `forall k in 0..len(r): (.. && len(v[k]) <= C
  && ..)` with `C <= 2^40` (or `< C` with `C <= 2^40 + 1`), where `r` is `v` or tied to it by top-level
  `len(a) == len(b)` conjuncts, and the entry is not `trust_callers`: that requires runs exactly before the body and
  fails with `requires` for any string over `C`, so it replaces the 2^40 loop. Only the entry where such a walk starts
  loses its loop: another host entry reached from a bounded one (and the functions it calls) still checks its
  `vec_get` reads, but keeps its own loop unless its own walk passes, since the host may call it directly
  ([LLVM bounded](tests/spec/lgllvmdebt3_bounded_elem.pruv), [over the bound](tests/spec/lgllvmdebt3_bounded_elem_fail.pruv),
  [entry reached from a bounded one](tests/spec/lgllvmdebt3_bounded_direct.pruv)). GAPFIX-14c F1: the `__typed`
  entry of a `take Vec<String>` also drops the per-element `pruv_owned_check_v1`, since the binding builds every
  element descriptor from a Rust `String` (`[0,0,0]` for capacity 0, the checked copy path above 2^40); it keeps the
  outer descriptor check, and the C entry keeps both. Tests: [runtime](tests/spec/r6f_9_vec_string_param.pruv),
  [LLVM runtime](tests/spec/r6f_9_llvm_vec_string_param.pruv), [LLVM mixed](tests/spec/r6f_9_llvm_vec_string_mixed.pruv), [LLVM tuple](tests/spec/r6f_9_llvm_vec_string_tuple.pruv),
  [LLVM take](tests/spec/r6f_9_llvm.pruv), [LLVM inout](tests/spec/r6f_9_llvm_inout.pruv).
  When these forms do not cover a read or taken `Vec<String>` beside an R-6p-14 record vector, an R-6p-21
  record, an inout state, or another R-6p-11 owned descriptor, LLVM passes the R-6p-21 field layout directly.
  The outer descriptor holds String descriptors of size 24 and alignment 8. The Rust binding borrows
  `&PruvOwned<PruvText>` or consumes `PruvOwned<PruvText>` by value, transferring both allocation
  levels without copying. A signature already covered by LG-13 or GAPFIX-1b keeps its binding and entry symbols.
  The raw mixed entry supports native descriptors, native record parameters, inout arrays or state and plain
  bool/integer arguments with a unit, bool/integer, descriptor or native record result. Additional ABI forms
  (for example a read `str` view or a sealed word record) have only the typed symbol in a new mixed signature.
  See [mixed arguments](tests/spec/mixed_vec_params.pruv) and [C and Rust callers](tests/abi/check_mixed_vec_params.py).
- R-6f-9a **Equality-only reads of `Vec<String>` elements.** In verified Rust and LLVM output, a string
  `vec_get(q, i)` or `q[i]` directly used as an argument of `string_eq` is an equality operand, as is an
  argument of `str_cmp` tested directly for equality or inequality with literal zero. An equality index qualifies for the R-6f-9 lazy walk in any contract or loop invariant the back end
  accepts, without a checked element bound. A string `vec_get` also qualifies as an equality operand when it
  initializes an immutable `ref str` let whose name is bound once in the function and whose uses are all direct
  equality operands (an owned `let e: str = vec_get::<String>(..)` is `type/foreign_owned_type`).
  For each function and parameter in a passing lazy walk, omit the per-read `vec_get` string-length check
  if all its element reads are equality operands. Passing the whole vector is allowed by R-6f-9, and each
  callee's reads are judged separately. The entry still checks the vector length.
  Why this is sound (for the whole call, not one function): every read of an element that is not an equality
  operand, in any function the vector reaches, keeps its check, so a run that reads an overlong element that way
  still stops with `pruv: invalid representation` (later than before, as under R-6f-9). A run that ends normally
  observed every overlong element only through equality. Replace each distinct overlong string, everywhere in the
  input, with its own fresh string of length at most 2^40 that is none of the strings the run compared. Fresh
  strings exist: there are more than 2^(2^43) strings of length at most 2^40, and a run that compared that many
  distinct values would take more than 2^(2^43) steps. The renaming is injective and avoids every compared value,
  so every equality outcome, and with it the run, the result and the contracts (which see the elements only through
  equality), is the same as on the renamed input, which satisfies the model's 2^40 bound. `string_eq` operands
  include `[u8]` views, which the renaming treats the same way.
  Tests: [equality scan](tests/spec/lgvecstr_eq_scan.pruv), [str_cmp equality scan](tests/spec/lgvecstr_cmp_scan.pruv),
  [owned let](tests/spec/lgvecstr_eq_owned_let.pruv).
- R-6f-9b **Unread buffer paths of record entry parameters (GAPFIX-12 item 6a, 2026-12-08).** In verified Rust output,
  for a read (not `take`, not `inout`) host entry parameter `p` whose type is `S`, `Vec<S>` or `Option<S>` / `Option<String>`
  (S a non-generic, non-recursive, non-sealed user struct or enum), the entry walk that checks buffer lengths against
  2^40 skips every field and payload no executed code reads. The scan follows `p` through its function and every
  Pruv function it reaches: `len(p)`, `vec_get::<S>(p, i)` and the root itself are element roots; a field projection
  `root.f` reads `f`; a `match` on a root or on `root.f` whose binders are all unused reads only the tag (no payload);
  passing a root, `root.f` or the whole vector to a read parameter of the same type of a Pruv (not trusted, not
  foreign) function reads what that parameter reads (a call cycle reads everything). Any other mention reads the
  whole value: a let binding, a return, a comparison of a whole element, a pass to a `take` / `inout` / trusted
  parameter, a rebinding of the name, and every mention inside `requires` / `ensures` / loop invariants / `decreases` /
  `assert` other than `len(p)`. Proof-only code is read before it is erased (audit M1/M2): when the function header's
  `requires` / `ensures` / `decreases` / `cost`, a loop invariant or measure, an `assert`, a `ghost let` initialiser or
  the argument of a `lemma` call mentions `p` or a match binder over `p`, other than `len(p)` of a vector parameter and
  `is_some(x)` / `is_none(x)` (tag facts, no buffer length), the whole of `p` counts as read, in that function and in
  every caller that passes to it. A local that executed code binds from `p` (let, assignment, map loop) is not traced
  further: computing it already counts as a read of every path it reads (a whole element, a field, a call followed
  into the callee, whose own proof reads are marked), so a proof fact about the local can only rest on bounds of paths
  that keep their walk ([derived local](tests/spec/g12_6_derived_local.pruv): `n = len(r.a)` in an assert keeps the
  `a` walk, the never-read `b` has none). The marks are taken before erasure and specialisation, by
  `check::opaque_inline` and again by the Rust code generator API (OR-only). A type that reaches no buffer is not
  analysed; a summary larger than 64 nodes counts as read (audit M4: records that double at each level stay linear). A read path keeps today's walk; the vector length check stays. `--no-verify` output,
  LLVM entries (whose typed record vectors already skip the element walk) and `take` / `inout` parameters are unchanged.
  Why this is sound: a buffer no executed operation reads cannot change any result or any branch; the verifier still
  assumes the bound on every path ([verify/overflow](tests/spec/g12_6_read_field_unbounded.pruv) stays), and
  every path that some operation or contract reads is still checked before the body runs. Equality-only and
  read-site checks for fields (the R-6f-9 analogue) are not part of this rule.
  PERF-14 S2 (2026-12-09), only under the PERF-14 S1 condition of R-6d-2 (verified, foreign checks not `all`, no user
  `trusted rust fn`, no `--trust-callers`, no `raw_entries`): (1) EqOnly (an exception to the sentence above, for executed code only): a `String` / `str` field projection used only as
  a direct operand of `string_eq` (including lowered text equality) does not read the field (R-6f-9a: equality does not depend on the
  bound), so it is not walked; any other use of the same field in the scanned code still reads it. (2) A `take`
  parameter `q` of a host entry (never of an internal callee: an internal call's result does not go to the host) is
  scanned like a read one through exactly one alias `let [mut] A = move q;` (bound once, not a ghost let, no `ensures`
  on the entry). `len(A)`, element roots of `A` and calls are read as above; `return A`, `return vec_push::<S>(move A, x)`
  and `A = vec_push::<S>(move A, x)` hand the vector back without reading its elements. Host-visible change: an
  element path the entry never reads is handed back to the host as it came in, even if it is longer than 2^40, instead
  of being refused at entry. The vector length check stays. A `take` parameter without such an alias keeps every walk.
  Tests: [unread fields](tests/spec/g12_6_unread_fields.pruv), [unused payload](tests/spec/g12_6_unused_payload.pruv),
  [len-read field](tests/spec/g12_6_len_read_field.pruv), [walk kept](tests/spec/g12_6_walk_kept.pruv),
  [take keeps every field](tests/spec/g12_6_walk_kept_take.pruv), S2 [take returned](tests/spec/p14_s2_take_returned.pruv) and
  [its --no-verify walk](tests/spec/p14_s2_take_no_verify.pruv), [an inout write keeps the walk](tests/spec/p14_s2_inout_kept.pruv), [EqOnly is per use](tests/spec/p14_s2_eq_len_kept.pruv), audit cases [partial move](tests/spec/p14_s2_partial_move_kept.pruv),
  [same-named binder](tests/spec/p14_s2_same_name_kept.pruv), [alias passed to a reader](tests/spec/p14_s2_alias_call.pruv), walk kept for a read only in
  [decreases](tests/spec/g12_6_kept_decreases.pruv), [cost](tests/spec/g12_6_kept_cost.pruv),
  [a ghost initialiser](tests/spec/g12_6_kept_ghost.pruv), [an erased lemma argument](tests/spec/g12_6_kept_lemma.pruv);
  [a used Some binder](tests/spec/g12_6_used_some_binder.pruv), [--no-verify keeps the full walk](tests/spec/g12_6_no_verify_walk.pruv);
  unit tests `elem_touch::tests::doubling_records_hit_the_cap`, `elem_touch::confirm_tests::{bufferless_doubling_records_are_skipped,
  codegen_api_marks_proof_reads}`.
  GAPFIX-21 (2026-12-10), entry boundary of record vectors. (1) Option binder projection: a `match` on `root.f` where
  `f: Option<S>` (S a plain non-sealed, non-generic, non-recursive user struct, not a host type), with no other
  patterns, a `Some` arm binding exactly one name `b` that is bound once in the function, never assigned and not
  mentioned in any contract, reads the tag of `f` plus, inside the payload, only what the uses of `b` read: `b.g`
  reads `g`; passing `b` to a read parameter of type `S` of a Pruv function reads what that parameter reads. Any other
  use of `b` reads the whole payload, as before. The Rust entry walk then checks only those payload paths, under
  `if let Some(..)`. (2) What crosses the boundary, per back end. Rust output: the host's `&Vec<S>` (and `&S`,
  `&Option<..>`) is borrowed as is, nothing is copied; the entry checks the vector length and, for verified output,
  every buffer path the analysis marks as read (R-6f-9b), at entry, before the body runs, wherever the existing rules give Rust an entry walk at all (where they leave the bound to the host, they still do); `--no-verify` and
  `inout` parameters and `take` parameters outside the PERF-14 S2 alias form walk every path. LLVM output with
  `--rust-bindings`: the LLVM body reads the `repr(C)` mirror types, not the host's std types (whose layout Rust does
  not specify), so each read record or record-vector parameter is converted per call into a borrowed mirror view:
  strings and vectors become pointer/length views of the host buffers (no copy of their bytes); a mirror array is
  allocated per call for each vector whose elements need the mirror layout (the parameter itself and each nested
  record vector that is converted) and freed when the call returns. For verified output, a read record-vector
  parameter (`&Vec<S>`, whose element descriptors the `__typed` entry the bindings call does not check; the raw C entry still checks them) is built from the same executed-code analysis
  (without the EqOnly class, because LLVM equality reads the bytes; a mention in proof code still counts as a read,
  so it keeps the full view): a field or payload that can hold a buffer and that no executed code reads gets a blank
  value (empty string or vector view, `None`), a payload whose tag alone is read keeps the tag with a blank payload,
  and a part that holds no buffer always keeps its real value. Why this is sound: the blank replaces only data no
  executed operation reads, so no result, branch or effect can depend on it.
  GAPFIX-E4 applies this rule to direct read records and matched `Option<Record>` parameters in verified LLVM
  Rust bindings. The binding checks buffer lengths on the original storage for omitted fields, including
  fields used only in erased proofs. It retains projected fields used by runtime contracts and combines
  reads from all match arms. An unrecognized whole-value use keeps the full view. The typed adapter trusts
  the binding's active record representation for a present option just as it does a direct record.
  Raw entries retain their checks. Mixed entries that validate every descriptor, `inout` / `take` parameters
  and `--no-verify` output still convert every path. See [projection and mutation](tests/runtime/e4_nested_state.pruv)
  and [invalid postcondition](tests/must_reject/e4_option_projection.pruv).
  Tests: [record vector entry touch](tests/runtime/g21_rt_vec_record_entry_touch.pruv) (both back ends, read-only and
  `inout`, the host changes the vector between calls), unit test `elem_touch::gapfix21_tests::option_binder_projection`.
  GAPFIX-23 (2026-12-10), host view of read record vectors (LLVM output with `--rust-bindings`, verified only). A read
  parameter `q: Vec<S>` (S a host record, not `take`, `inout` or by-reference, entry not mixed) is a host view when
  every contract mentions it only as `len(q)` (GAPFIX-27 below: only `requires`) and the body uses it only as `len(q)`, `vec_get(q, i)` or passed whole
  to a read `Vec<S>` parameter of a Pruv function that is itself a host view (closure). For a host view, what is
  borrowed: the host's `&Vec<S>` buffer itself for the call (data pointer and the real length; no mirror array is
  built). What is checked, where: the binding checks the length against 2^40 before the call, as for any vector; the
  index of each `vec_get` is checked (or proved) in the LLVM body against that real length, as before, so proof facts
  still remove the check. Each element read calls a Rust shim emitted next to the binding, which writes a borrowed
  mirror view of element `i` (only the paths R-6f-9b marks as read, as GAPFIX-21) into a stack slot of the reading
  function; strings and vectors inside stay pointer/length views of the host buffers. Nested record vectors that the
  view builds are kept by the call and freed when it returns. The raw C entry `pruv_abi_*` keeps the mirror ABI and
  checks every descriptor as before; `inout`, `take`, `--no-verify` and parameters used any other way keep the
  GAPFIX-21 mirror conversion. Under cross-language LTO the shims inline; without LTO they are real calls (same
  results, slower). Test: [host view](tests/runtime/g23_rt_vec_record_hostview.pruv) (both back ends, `--no-verify`
  too, the host changes the vector between calls).
  GAPFIX-24 (2026-12-10), how the shim is reached and what it checks. The `__hostview` entry takes, before the view
  keep, the binding's constant shim table (one private Rust fn per host-view parameter, in parameter order). The
  body calls the shim symbol directly; the binding defines it strong (`#[no_mangle]`, a call of the table's fn), and
  the LLVM module defines it weak as a forwarder through the table slot (no trap stub). So a C-only link, an rlib /
  static archive whose member with the strong symbol is not extracted, and a link without LTO all reach a working
  shim; when the strong symbol is linked it prevails and can inline under (Thin)LTO (an optimizer decision, not a
  guarantee). Two bindings with the same symbol prefix in one link clash on the strong shims, as on other entries. Length bound: every view builder of
  the binding's `pruv_conv` (`view_str`, `view_slice`, `keep`, `vec_in`, so every `view_<T>`; the helpers are named `pruv_ck*`, so a
  parameter name cannot shadow them) checks the 2^40 bound; a host-view shim checks the element's direct `String` / `Vec` fields
  that are viewed before its first nested conversion with one combined test up front (later fields and nested buffers
  keep their own checks, in conversion order). The entry's own vector parameters (host-view, scalar, `Option<Vec<_>>`,
  each text of an `Option<Vec<String>>`) are checked before any conversion; a moved vector is checked before its
  elements are converted. An unread enum part is blanked (tag kept,
  payload buffers empty), so unread parts are neither viewed nor checked, as on rs/rust. rs/rust checks the (read) buffers of a
  record or enum passed directly too (`Option<String>` fields included). Failure prints `pruv: invalid representation: <len> ...` and exits 101 at
  once on rs/llvm (no unwinding: a panic would drop borrowed views and free the host's buffers); rs/rust panics as
  for its other entry checks. The check per element read was the main remaining cost of a host view
  (bench/l3/stopsum M); GAPFIX-26 below narrows it to the fields each read site needs. Tests: [length, record](tests/runtime/g24_rt_len_bound_record.pruv),
  [length, element enum](tests/runtime/g24_rt_len_bound_hostview.pruv),
  [length, element fields](tests/runtime/g24_rt_len_bound_hostview_field.pruv),
  [inout state with a host view](tests/runtime/g24_rt_vec_record_inout.pruv),
  [length, record option](tests/runtime/g24_rt_len_bound_record_opt.pruv),
  [unread enum](tests/runtime/g24_rt_hostview_enum_unread.pruv),
  [binding as an rlib](tests/runtime/g24_rt_hostview_rlib.pruv) (LLVM; without LTO the module object comes from a
  static archive), [weak forwarders](tests/runtime/g24_rt_hostview_forwarder.pruv) (LLVM, strong shims left out).
  GAPFIX-26 (2026-12-10), where a host-view element is checked. Each `vec_get` site of a host view passes its shim a
  constant check mask; the shim checks the direct `String` / `Vec` fields (those of the combined test above) whose bit is
  set and views the others unchecked; a direct field with no bit (the 64th on) is checked at every site. A site `vec_get(q, i).f` sets only the bit of `f`, or none when that projection is a
  direct operand of the builtin `string_eq` (R-6f-9a: the result of an equality does not depend on the bound; LLVM
  compares the two lengths and then the bytes, with no arithmetic on a length); `vec_get(q, i).f.g` counts as a read of
  `f`; any other site (a whole element, a field from the 64th on, also as an equality operand) checks every viewed direct field, as before. Nested buffers keep their own checks in every site. So the same field may go unchecked at an equality site
  and be checked, with the same message and exit 101, at a site that reads its length or bytes otherwise; the proofs'
  bound holds for every value an executed operation other than equality reads (the fresh-string argument of R-6f-9a
  covers the compared ones). The mask is an argument of the shim, the strong symbol, the table slot and the weak
  forwarder (`i64` after `%hv.t`), so a link without LTO still checks per site (a run-time test of the mask). rs/rust
  is unchanged (its entry walk and EqOnly rule above), as are `--no-verify` and the raw C entry. Tests:
  [equality site](tests/runtime/g26_rt_hostview_eq_site.pruv) (both back ends: a field over 2^40 compared only by
  `string_eq` and an unread nested string over 2^40 do not stop the call; [its --no-verify run](tests/runtime/g26_rt_hostview_eq_site_nv.pruv) stops),
  [length site](tests/runtime/g26_rt_hostview_site_len.pruv) (the same field read by `len` at another site stops in every mode).
  GAPFIX-27 (2026-12-10), nested host views. Only executed code decides whether a read `Vec<S>` parameter is a host
  view: `requires` (checked at the entry) may still mention it only as `len(q)`, but `ensures`, loop invariants and
  `decreases` and `assert`s, which verified output erases, may read its elements (`q[j].f`); the rule above for the
  body is unchanged. A `Vec<String>` field or payload inside a viewed value (a host-view element, a record or enum
  parameter) is the host's own String buffer, not a view array built per call: under Rust's `{cap, ptr, len}` String
  layout (the once-per-process probe of R-6f-12b / LMAPAU-P1) the buffer read from 8 bytes in is a run of
  `{ptr, len, _}` cells, and the LLVM body reads only the ptr and length words of a `Vec<String>` element (the third
  word is the next String's capacity, past the buffer for the last cell). Each String length of that field is checked
  against 2^40 where the view is made (one combined test, then the exact check names the first). Any other String
  layout keeps the per-call view array. So a read-only entry whose element reads reach only String, `Vec<String>`,
  enum and `Option<String>` fields allocates nothing per call; nested record vectors are still built and kept per
  call. rs/rust and the raw C entry are unchanged; `--no-verify` keeps the mirror path (its `Vec<String>` fields use
  the same buffer view). Test:
  [nested host view](tests/runtime/g27_rt_nested_hostview.pruv) (both back ends; the harness counts 0 allocations
  over 300 read-only calls).
  GAPFIX-28 (2026-12-11), host-view element reads at hand cost. The shim views a record element field by field
  itself (not through `view_<S>`), and the payload buffer of an `Option<String>` / `Option<Vec<_>>` field joins the
  combined up-front test and the site mask (the bit of the option field). The direct fields the shim's view names
  before its first nested record vector field are tested up front and then viewed unchecked; a direct field after
  that point keeps its own checked view, and a nested field (`Vec<String>`, `Vec<Record>`) checks its inner buffers
  in its own builder. A failed check exits the process (`too_long`), so no view is dropped on an unwind path. The
  shim is small enough for (Thin)LTO to inline into the reading
  loop, where the element's unread mirror fields are dead stores. A site bound whole, `let x = vec_get(q, i)` (`x` bound
  once, never assigned), sets the bits of the fields executed code reads through `x`: `x.f` sets the bit of `f`, except
  as a direct `string_eq` operand or as the value of a `let y = x.f` whose every mention is a direct `string_eq`
  operand; passing `x` whole to a read parameter (not `take` / `inout`) of the same record type of a Pruv function adds
  the bits that function needs through that parameter (its `requires` and executed body, by the same rules, through
  at most 8 calls). Any other mention checks every viewed direct field, as before. The bound argument is GAPFIX-26's.
  The binding's `pruv_conv` view builders (`view_str`, `view_slice`, `view_strs`, `keep`, their unchecked `_u` forms
  and every `view_<T>` / `blank_<T>`) are `unsafe fn`: their results are owned descriptors over borrowed host memory
  (dropping one frees the host's buffer), so code of the module that includes the binding cannot make one in safe
  code; the generated wrappers call them in `unsafe` blocks and keep every result in `ManuallyDrop`. The public
  binding API, rs/rust and the raw C entry are unchanged; `--no-verify` builds get the same shim and site masks,
  as with GAPFIX-26. Test: [nested host view](tests/runtime/g27_rt_nested_hostview.pruv)
  (`count_first`: a `let`-bound element passed to an equality-only callee is viewed unchecked, the first element
  passed to a `len` reader is checked; 0 allocations).
  GAPFIX-34 (2026-12-11, LMAPGF31-G1 / G2, LMAPPLAN196-G1, LMAPACN-G1 = LMAPACP-G1, LMAPPLAN198-G1).
  (a) A read top-level `q: Option<Vec<S>>` entry parameter (S a host record) is a host view too when the body has no
  `requires` mention of `q`, exactly one statement `match q { Some(v) => .., None => .. }` (the R-6e-31h borrow), and
  its `Some` binder `v` is read only as `len(v)` / `vec_get(v, i)`; the binding passes
  `PruvRecordOption::Some(pruv__view_host(v))` (the host's own buffer, no per-call view array or `Keep`), and the
  body's `vec_get(v, i)` sites call the element shim as for a plain `Vec<S>` host view. (b) A read top-level `Vec<E>`
  of a value enum (payloads of value fields only), and a nested `Vec<E>` / `Option<Vec<E>>` field of a viewed record
  (also under an `Option<Vec<S>>` root's `Some` binder), is viewed the same way (the nested shim `view_<E>` per read
  element), so a read-only call over such values allocates nothing. A record whose enum field carries a `Vec<E>`
  payload is not a host entry type (`type/entry_signature`, LMAPPLAN177-G1 entry part), so that path has no entry.
  Other shapes keep the per-call view arrays. The `__hostview` entry checks a host-view `Vec<E>` descriptor with
  byte layout (the hand buffer of a zero-size or 1-byte enum is not 8-aligned); the raw entry keeps the mirror check. (c) LLVM `inout` record entry: a record whose
  fields are flat (ints, bool, String, ...) plus scalar `Option` fields (`Option<usize>` / `Option<i64>` / `Option<bool>` /
  `Option<u8>` and the other wide ints) is passed as a pointer to the `pruv_elements` layout, moved in before the call and
  adopted back after it, as other `inout` host records; the raw entry walks such a record like other typed roots
  (each option tag 0 or 1, a `Some` bool payload byte 0 or 1) before the body; an `inout` record with an `Option<String>` (or any other owned
  option) field stays `codegen/unsupported_type` on LLVM. (d) rs/rust: a runtime `requires` may read a field of a
  `Vec<record>` element (`len(items[j].name) <= N`, also under `forall`), lowered as a bounds-checked `get`.
  The Rust check can also inspect an optional owned record on a vector parameter element and
  borrow its text or optional text fields through `some_val`. The check rejects an absent payload
  at an unguarded projection and does not consume the record.
  (e) `Option<E>` where a payload field of `E` is itself an enum with an owned payload (`Ai(s: String, root: Root)`
  with `Root { Remote(id: String, ..) }`, non-recursive) is admitted like the one-level case (R-6e-31g positions) on
  both back ends. See R-6f-3 for direct `Vec<String>` payloads.
  Tests: [host views](tests/runtime/gapfix34_rt_hostview.pruv) (both back ends, 0 allocations over 100 read-only
  calls), [inout scalar options](tests/runtime/gapfix34_rt_inout_opt.pruv),
  [requires over a Vec element field](tests/runtime/gapfix34_rt_vec_requires.pruv),
  [its violation](tests/runtime/gapfix34_rt_vec_requires_bad.pruv),
  [nested owned enum in an Option](tests/runtime/gapfix34_rt_option_nested_enum.pruv); rejected:
  [inout Option<String> on LLVM](tests/must_reject/gapfix34_inout_option_string.pruv),
  [moving a borrowed vector into an enum](tests/must_reject/lang51_borrow.pruv),
  [enum field with a Vec<E> payload in an entry record](tests/must_reject/gapfix34_audit_enum_payload_vec_enum.pruv).
  Audit tests: [zero-size enum host view](tests/runtime/gapfix34_rt_audit_zst.pruv),
  [Option root nested vector, 0 allocations](tests/runtime/gapfix34_rt_audit_opt_nested.pruv),
  raw inout [bad tag](tests/runtime/gapfix34_rt_audit_raw_tag.pruv) and [bad bool](tests/runtime/gapfix34_rt_audit_raw_bool.pruv).
  GAPFIX-36 extends the nested host view to borrowed value matches on an optional vector field and to
  whole arm binders passed to a read-only Pruv helper. A qualifying helper returns a scalar and reads its
  vector only through `len` and `vec_get`. Its specialized body receives the caller's nested element shim.
  The [record-vector](tests/runtime/gapfix31_rt_nested_hostview.pruv) and
  [enum-vector](tests/runtime/gapfix34_rt_hostview.pruv) runtime rows check both returned values and allocations.
  An entry result record with a value-only record field beside a vector of value enums uses the native
  record result layout. The same layout applies when the vector holds records with owned fields, or when
  a flat record combines an owned string with a narrow integer and every scalar occupies a full 64-bit word. An optional result containing a plain child
  record and a vector of records with owned text options uses the native tagged result layout
  ([Fold, review and log tail results](tests/runtime/gapfix36_rt_results.pruv)).
- R-6f-11 **`Option<[u16]>` entry parameters (LGAP-ENTRY LG-10, 2026-12-04).** In explicit mode a Rust host entry may
  take a read `o: Option<[u16]>`. It keeps the R-6e-31d Rust form of a read option parameter,
  `&::std::option::Option<::std::vec::Vec<u16>>` (not `Option<&[u16]>`), and the body matches it as a borrowed view
  (R-6e-31h). Before the body the entry checks the `Some` array length against 2^40 (`pruv: invalid representation`,
  as R-6p-8). With R-6f-15, R-6f-23 and R-6e-31m these are the exceptions to the R-6e-31a host option ban. A `take` parameter and an `Option<[u16]>` result stay `type/entry_signature`; LLVM keeps
  `codegen/small_int_unsupported` (R-6p-9). Tests: [runtime](tests/spec/r6f_11_u16_option_param.pruv),
  [take](tests/spec/r6f_11_take.pruv), [LLVM](tests/spec/r6f_11_llvm.pruv).
- R-6f-12 **`Vec<String>` entry results (LGAP-VECRES LG-27, 2026-12-04).** In explicit mode a Rust host entry may
  return a bare `Vec<String>`. The Rust entry returns it by value (`pub fn e(..) -> ::std::vec::Vec<::std::string::String>`,
  also in the `--proven-entries` twin), so the host owns the moved-out vector and its strings without a copy; the vector
  length and each string length are trusted (at most 2^40) like an R-6f-3 `Vec<String>` field. Only the bare result is
  covered here: `Option<Vec<String>>` is R-6f-23, `Result<Vec<String>, E>` stays
  `type/foreign_owned_type`, a bare `Vec<Vec<T>>` is R-6f-12a, and an `inout` `Vec<String>` parameter stays `type/entry_signature` (R-6f-9). LLVM
  (LG-LLVM-2) returns the result through the out descriptor `{data,len,cap}` of `{ptr,len,cap}` string descriptors, and
  its `--rust-bindings` entry returns `::std::vec::Vec<::std::string::String>` by adopting the runtime's buffers
  (`Vec::from_raw_parts`, the runtime allocates them through the Rust allocator with the same layouts; no copy and no
  UTF-8 re-check). The same adoption replaces the copy of an owned String result (R-6f-8, `pruv__adopt_string`).
  Rust `raw_entries` "c" still rejects the entry with `codegen/unsupported_type` (no C ABI).
  In an ordinary Pruv function an indexed result element is a borrowed `str` in postconditions.
  The same bounds proof as for a parameter is required, including under a quantifier. Length and
  equality read the returned bytes without moving them. The trusted Rust restriction in R-6d-1 still applies.
  Tests: [runtime](tests/spec/r6f_12_vec_string_result.pruv) (both backends), [false equality](tests/must_reject/lang52_text_result.pruv), [raw C](tests/spec/r6f_12_raw_c.pruv).
- R-6f-12a **`Vec<Vec<T>>` entry results (LG7-7, row LMAPAI-G1, 2026-12-10).** A host entry may return a bare
  two-level vector `Vec<Vec<T>>` (R-6e-22b, `T` = `i64`, `bool` or `String`), as hand Rust
  `pub fn parse_csv(text: &str) -> Vec<Vec<String>>`. The Rust backend returns it by value
  (`::std::vec::Vec<::std::vec::Vec<..>>`). LLVM returns it through the out descriptor `{data,len,cap}` whose slots are
  the inline row headers `{ptr,len,cap}` of R-6e-22b (a `String` row's slots are again `{ptr,len,cap}` byte buffers);
  the `--rust-bindings` entry has the same signature as the Rust backend and adopts every level
  (`pruv__adopt_rows`): when a Rust `Vec<T>` is 24 bytes with align 8 each outer slot is overwritten in place by the
  `Vec<T>` built from that row (`Vec::from_raw_parts`; `String` rows through `pruv__adopt_strings`), so no row buffer
  and no String byte is copied (`String` rows also need a 24-byte, align-8 `String`; otherwise
  `pruv__adopt_strings` builds each String anew); with any other `Vec` layout it collects the adopted
  rows into a new outer vector and frees the runtime's outer buffer. The binding never assumes the order of the words
  inside a Rust `Vec`. With the 24 / 8 layouts of current Rust (`Vec<T>` and `String`) handing the result over
  allocates nothing; this covers the result hand-over only (other parts of the binding, such as an empty taken
  input vector, may still allocate). A result crosses outward, so it needs no
  incoming length check ("Length bound at host boundaries"); its lengths are at most 2^40 by the proof. Only the bare
  result is covered: a record or enum holding a nested vector and nested vector parameters stay
  `type/entry_signature` (R-6e-22b; bare read parameters are R-6f-12b), and `Option<Vec<Vec<T>>>` / `Result<..>` are not types
  (`type/foreign_owned_type`, a nested vector is no type argument). The entry has no raw C symbol (the binding calls
  `__typed`, or the GAPFIX-24 `__hostview` form when a read parameter uses it), and `raw_entries` "c" rejects it with
  `codegen/unsupported_type` on both backends. Next to an `f64` parameter LLVM keeps the P18a refusal
  (`codegen/unsupported_type`, as for a `Vec<String>` result).
  Tests: [runtime parse_csv, empty rows, i64 / bool rows, allocations and layouts](tests/runtime/lmapai_rt_nested_vec_entry.pruv)
  (both backends), [accept](tests/spec/r6f_12a_nested_vec_result.pruv),
  [reject Option result](tests/spec/r6f_12a_reject_option_nested_result.pruv), [raw C](tests/spec/r6f_12a_raw_c.pruv).
- R-6f-12b **`Vec<Vec<T>>` entry parameters (LG7-8, row LMAPAI-G1, 2026-12-10).** A host entry may take a bare read
  two-level vector `Vec<Vec<T>>` (R-6e-22b, `T` = `i64`, `bool` or `String`), as hand Rust
  `pub fn widest(rows: &Vec<Vec<String>>) -> i64`. Both backends bind it as `&::std::vec::Vec<::std::vec::Vec<..>>`
  (LLVM keeps the Rust backend's signature, so a host call `f(&rows)` is the same; `&[Vec<T>]` would differ from it).
  The Rust backend lends the vector itself. The LLVM `--rust-bindings` entry builds one array of R-6e-22b row headers
  `{ptr,len,cap}` per call (on the stack up to 32 rows, else one heap block of 24 bytes per row) pointing at the
  host's row buffers; no row and no String byte is copied (a `String` row is read from 8 bytes in under the LMAPAU-P1
  `{cap,ptr,len}` layout probe, else through one view array of `{ptr,len,len}` cells per call). Length bound ("Length
  bound at host boundaries"): in every mode the outer length and each row length are checked to be at most 2^40 at
  entry. A `String` cell length is checked at entry too, except in verified output when the body reads the parameter
  only as `len(rows)`, `len(vec_get(rows, i))` and through immutable `ref` row locals
  (`let row: ref Vec<String> = vec_get::<Vec<String>>(rows, i);`) that it reads only as `len(row)` and
  `vec_get::<String>(row, j)` (ghost code and proved lemma calls count, before their erasure, as R-6f-9b): then each
  such cell read checks that cell (as R-6f-9b checks only read paths), so an entry that reads only row lengths never
  walks the Strings (nor builds cell views). The message is the SPEC one
  (`pruv: invalid representation: <n> (..)`, exit 101). `take` and `inout` nested parameters stay
  `type/entry_signature` (R-6e-22b), as does a record or enum holding a nested vector. LLVM accepts the parameter
  only when every parameter of the entry is a read parameter; otherwise it is `codegen/unsupported_type` (use the Rust
  backend), and next to an `f64` parameter it keeps the P18a refusal (`codegen/unsupported_type`). The entry has no raw C symbol, and `raw_entries` "c" rejects it with `codegen/unsupported_type`.
  Tests: [runtime cell bytes, widths, grid and bool rows, allocations](tests/runtime/lmapai_rt_nested_vec_entry.pruv)
  (both backends), [row lengths only, no String walk](tests/runtime/lmapai_rt_nested_vec_rowlen.pruv),
  [cell length bound](tests/runtime/lmapai_rt_nested_vec_len_bound.pruv),
  [row length bound](tests/runtime/lmapai_rt_nested_vec_row_bound.pruv),
  [lemma argument keeps the walk](tests/runtime/lmapai_rt_nested_vec_ghost_read.pruv),
  [ghost cell read keeps the walk](tests/runtime/lmapai_rt_nested_vec_ghost_let.pruv), [accept](tests/spec/r6f_12b_nested_vec_param.pruv),
  [reject LLVM next to inout](tests/spec/r6f_12b_reject_llvm_inout.pruv),
  [reject take](tests/must_reject/r6p_8_vec_nested.pruv).
- R-6f-13 **Entry `requires` implied by the typed inputs (LGAP-VECRES LMAPI-N2, 2026-12-04).** The Rust compiler
  leaves out the run-time check of an entry `requires` clause only when every value the host can pass satisfies it.
  A clause is left out when each of its `&&` conjuncts is `true` or an integer comparison (`<`, `<=`, `>`, `>=`, `!=`)
  that holds over the whole range of both operands. Operand ranges: an integer literal or named constant is its value;
  an integer parameter (not rebound) is the range of its type; a field of a plain user struct parameter is the range of
  the field type; `len(x)` of a `str`, `String` or array parameter is `0..=2^40` when the entry checks that length
  first (the length bound below), otherwise `0..=i64::MAX`. Any other operand, `||`, `==`, a call, a quantifier or
  arithmetic keeps the clause, so a check of unchecked host input (for example `0 <= n` on an `i64`, `n <= LIMIT`)
  always stays and stops a bad host call before the body with the same message. Entries whose checks are fused
  (P3-F1) keep every clause. LLVM entries are unchanged. Measured on bench/l3/browser and screen: none of their clauses
  is implied by the types, so their generated Rust and their entry cost are unchanged (the `mostly` / `capture` checks
  are the soundness cost of `i64` host inputs; `--trust-callers` removes them). Test:
  [implied requires](tests/spec/r6f_13_implied_requires.pruv).
- R-6f-14 **Branch-free entry `forall` checks over `Vec<i64>` (CONTRACT-ENTRY LMAPI-N2, 2026-12-04).** In a verified
  Rust build the run-time check of a `forall` clause takes the P3 branch-free prefilter (a loop with no early exit and
  unchecked reads that the compiler can vectorize) also when the clause reads a `Vec<i64>` parameter `v[k + c]` and when
  a bound is a negated literal or named constant (`-LIMIT`). The prefilter runs only when the range fits `i64`, every
  read is in bounds and the range is no longer than the remaining contract iteration budget; it then charges the budget
  exactly as the scalar loop would. When it fails (or a guard does not hold) the scalar loop runs, so a bad host input
  still stops the call before the body with the same `pruv: requires violated` message, and every element is still
  checked. `--no-verify` and LLVM entries are unchanged. Scalar range clauses on `i64` inputs (browser `mostly`, screen
  `capture`) stay: they are the soundness cost of unchecked `i64` host inputs (`--trust-callers` removes them).
  A Rust entry check (also with `--no-verify`) reads an integer or `bool` field of a struct parameter (also `inout`)
  from the parameter itself, widening only that field, instead of copying the whole struct into the `i128` contract
  mirror; the values compared and the message are the same.
  A sorted-shaped `forall` (`a[i] <= a[j]` for `i <= j`) over float elements keeps the pairwise check: the adjacent
  form compares nothing on a one-element array, so a NaN would pass (LLVM already excluded floats).
  Tests: [prefilter](tests/spec/r6f_14_vec_forall_prefilter.pruv), [scalar kept](tests/spec/r6f_14_scalar_kept.pruv),
  [field direct](tests/spec/r6f_14_field_direct.pruv), [sorted NaN](tests/spec/r6f_14_sorted_nan.pruv).
- R-6f-15 **`Option<String>` entry parameters (LG-OPT-STR LMAPAS-G1, 2026-12-04).** In explicit mode a Rust host entry may
  take a read `o: Option<String>` (a TS `x?: string` or `string | undefined`). Like R-6f-11 it keeps the R-6e-31d Rust
  form of a read option parameter, `&::std::option::Option<::std::string::String>`, so the host lends the option it
  already holds (for example `std::env::var(..).ok()`) without a copy, and the body matches it as a borrowed str
  (`match o.as_deref()`). `is_some(o)` and the `Some` payload stay contract terms as for any R-6e-29 option. Before the
  body the entry checks the `Some` string length against 2^40 (`pruv: invalid representation`, as R-6p-8). A `take`
  parameter stays `type/entry_signature`; `Option<String>` results are R-6f-8. LLVM (LG-OPT-STR-L LGOPTSTR-L1,
  2026-12-05) takes it as `(present: i64, ptr, len)` in the C ABI (present 0 = `None`, then ptr and len are not read)
  and its Rust binding keeps the same `&Option<String>` surface (`match o.as_deref()`); the C entry also checks the
  `Some` bytes as UTF-8 like a raw `str` parameter, the typed Rust entry skips that check. LLVM still refuses (`codegen/unsupported_type`)
  such a parameter in an entry that also has an `inout` or `out` parameter. Next to a `take` parameter (GAPFIX-12
  LMAPPLAN102-G1, 2026-12-08) it is accepted with no raw C symbol: only the typed `pruv_abi_f__typed` entry exists, as
  for a GAPFIX-1b relaxed `Vec<String>` signature, because a C caller could pass the option bytes as a view into a
  buffer it also moves (safe Rust cannot). Tests: [take vector](tests/spec/g12_1_take_vec_opt_string.pruv),
  [take record vector](tests/spec/g12_1_take_vec_rec_opt_string.pruv),
  [inout reject](tests/must_reject/g12_1_inout_vec_opt_string.pruv). Tests:
  [runtime](tests/spec/r6f_15_string_option_param.pruv), [take](tests/spec/r6f_15_take.pruv),
  [LLVM](tests/spec/r6f_15_llvm_string_option_param.pruv), [LLVM reject](tests/spec/r6f_15_llvm.pruv).
- R-6f-16 **String and byte-buffer fields in struct entry results (LG-REC-OUT LMAPAH-G1, 2026-12-04).** An R-6f-3 struct result may also
  have owned `String`, `[u8]` and `Option<String>` fields next to its plain and R-6f-3 collection fields, and one such field is
  enough to make it a result record (a TS `{ family: string; style?: string; weight: number; italic: boolean }`). The
  Rust entry returns it by value as hand Rust does (`pub fn e(..) -> R`, fields `pub`, `::std::string::String` /
  `::std::option::Option<::std::string::String>`), so the host owns the moved-out strings without a copy; each string
  length is trusted like an R-6p-8 `String` result. Only entry results are widened: an enum payload struct with a
  `String` field, a tuple result with a `String` component, an `Option<Vec<T>>`, `Option<[T]>` or other owned-option
  field (except `Option<String>` and the native R-6p-21 vector options) stay `type/entry_signature`; a parameter of such a
  struct follows R-6f-6 and the native read and take layouts of R-6p-21. A root entry may also return `Option<R>` or `Result<R, i64>`; inside that entry a local
  of exactly the result type may hold the sum, and `Some(r)` / `Ok(r)` of an owned local moves it (no `alloc` for a
  copy). Matching such a local by value moves the payload, so a second match is `type/foreign_move`. LLVM passes flat records with plain fields and owned String or byte-buffer fields through the final word-buffer pointer.
  Each String or byte-buffer field occupies three words (pointer, length, capacity). The Rust binding adopts
  a byte buffer as `Vec<u8>` using the same capacity convention. An option adds a tag and a result also reserves
  a word for the error. The Rust binding adopts each active string buffer with positive capacity and copies
  borrowed bytes with zero capacity. A plain scalar-field record returned by one LLVM entry can be passed
  directly to an `inout` parameter of the same type. Tests: [inout](tests/spec/lg_ownout_gate.pruv), [record](tests/spec/r6f_16_string_record_result.pruv),
  [sum](tests/spec/lg_ownout_record_sum.pruv), reject [second match](tests/must_reject/lg_ownout_result_match_twice.pruv),
  [owned option field](tests/must_reject/r6f_16_option_vec_field.pruv), reject
  [`Option<[i64]>` field](tests/spec/r6f_16_option_array_field.pruv), [tuple](tests/spec/r6f_16_tuple_result.pruv).
  GAPFIX-13 (LMAPPLAN104-G1, LMAPUN-G1, 2026-12-08): the error of such a `Result<R, E>` may also be a non-generic
  fieldless enum (hand Rust `-> Result<Config, Refusal>`, `Config` with `String`, `Option<String>`, `Vec<String>` and
  enum fields); everything above holds as for `i64` (the error is a plain value, the payload moves as before). Rust backend:
  the entry returns `::std::result::Result<R, E>` by value. LLVM entries with an unsealed native-layout success record that contains a string or vector field (including optional strings) and a fieldless
  error enum store an eight-byte success tag, the aligned record slot, then an eight-byte error variant index.
  Only the active slot is initialized. The Rust binding adopts the success fields only on Ok.
  Existing i64-error entries and word-layout records owning only byte arrays retain their word layout. An error enum with a payload keeps `type/type_argument`.
  Tests: [accept, Rust](tests/spec/g13_2_result_record_enum_err.pruv), [LLVM entry](tests/spec/g13_2_result_record_enum_err_mixed.pruv),
  reject [second match](tests/must_reject/g13_2_result_enum_err_match_twice.pruv), [payload error enum](tests/must_reject/g13_2_result_payload_enum_err.pruv).
  GAPFIX-39: a two-field result record containing one `String` and one `u32` uses its native layout for
  explicit entries with one or more read `str` or `u32` parameters only. Existing entries with a `Vec<i64>`
  parameter retain the word output and its zero-extended integer field.
- R-6f-17 **`HashMap<String, V>` at the entry boundary (LG-16, 2026-12-05).** A Rust host entry may take a read
  `HashMap<String, V>` parameter and return an owned `HashMap<String, V>` result, where `V` is `i64`, `bool` or a plain
  non-generic struct without an invariant that is either a plain host value or an R-6f-3 / R-6f-16 result record (so
  `String` and `Option<String>` fields are fine; a record's other fields get the R-6f-16 check). The parameter is lent as `&::std::collections::HashMap<String, V>` and
  the result moves out by value, the same shape hand Rust writes (no key lists or word packets). The parameter checks
  the map length and each key and `String` field length (`<= 2^40`) at the entry like any owned host input. `take` and
  `inout` map parameters, non-`String` keys and other `V` stay rejected (`type/entry_signature`, `type/inout_type`);
  `V` may also be `String` or `Option<String>` (LG16-F2, R-6e-5; Rust `&HashMap<String, String>`, value lengths checked
  like keys). LLVM (LG-MAP-L3, 2026-12-05) gives the same Rust surface for `V` = `i64`, `bool` and `String`: the
  host packs the lent map into a borrowed entry list that the entry rebuilds as a native table (keys and values are
  borrowed, never freed; each length checked, and UTF-8 checked by the C entry only: the `__typed` entry the binding
  calls takes the `String` guarantee), and a result table is copied into an owned entry list the
  host adopts into its `HashMap` (key and value buffers move, so nothing is copied twice). Record and
  `Option<String>` values keep `codegen/unsupported_type` on LLVM (LG16-L3,
  [record](tests/spec/r6f_17_llvm_record.pruv)). Tests: [runtime](tests/spec/r6f_17_host_map.pruv),
  reject [take](tests/spec/r6f_17_take.pruv), [i64 key](tests/spec/r6f_17_int_key.pruv),
  [Option field](tests/spec/r6f_17_option_field.pruv), [LLVM](tests/spec/r6f_17_llvm.pruv).
- R-6f-18 **Integer vector in an entry result.** A root entry may return `Result<Vec<i64>, i64>`.
  Rust moves the vector into the public result. LLVM writes the tag, three vector descriptor words and the
  error word to the result buffer. The host receives `Result<Vec<i64>, i64>` and takes ownership of
  the active vector (K14-G2: the binding adopts the runtime block as the `Vec` without a copy). Tests: [runtime](tests/spec/r6f_18_vec_result.pruv), [internal result rejected](tests/spec/r6f_18_internal_vec.pruv).
- R-6f-21 **Record vector fields in entry results (GAPFIX-4, LMAPQL-G7).** A root entry may return one record whose fields are
  `Vec<i64>`, `Vec<bool>`, `Vec<String>`, `Vec<S>`, `Option<S>`, enums and scalars, where every nested record follows R-6p-21
  (as hand Rust's `pub fn match_events(..) -> MatchOutput`). Both backends return it by value: rs/rust with ordinary Rust fields,
  rs/llvm as one native R-6p-21 record written through the final `out` pointer that the binding adopts without a copy
  (`PruvOwned<..>` fields, R-6p-14). No new check, layout or syntax: R-6p-21 already gives parameters and results this layout.
  Optional scalar vector fields follow R-6p-21. Growable `inout Vec<i64>` parameters follow R-6p-12.
  Tests: [record](tests/spec/r6f_21_vec_result_record.pruv), [growth](tests/spec/r6f_21_inout_vec_param.pruv), [optional fields](tests/spec/r6p_21_entry_option_vec.pruv).
- R-6f-23 **`Option<Vec<T>>` entry results (GAPFIX-11, 2026-12-08).** A root entry may return `Option<Vec<T>>` for `T` in
  `String`, `i64`, `bool`, `u64`, `usize`, `u32`, `i32` (hand Rust `pub fn e(..) -> Option<Vec<String>>`). R-6e-31m extends this rule to read parameters and record-vector results.
  `Result<Vec<T>, E>` other than the R-6f-18 `Result<Vec<i64>, i64>`, `Option<Option<Vec<w>>>`
  and `Vec<Option<Vec<w>>>` stay rejected (`type/foreign_owned_type` / `type/small_int_unsupported`). Inside Pruv the type is an
  ordinary owned option (R-6e-31): `Some(move v)` moves `v`, a `match` moves the option and its payload binder, and a use after
  either move is `type/foreign_move`; R-6p-23 admits `Option<Vec<w>>` as the one two-level wide shape. No new proof facts.
  rs/rust returns the Rust type by value. rs/llvm uses the R-6f-8 out convention: the final `out` pointer receives 32 bytes
  `{ int64_t tag; pruv_owned_v1 value; }` (tag 0 = None, 1 = Some; a None descriptor is written as zero), the out slot is in the
  overlap scan (also against the owned buffers of record arguments), and the result is produced by Pruv so the entry adds no checks. Only a host entry gets this ABI: a legacy (implicit-mode) internal function with an `Option<Vec<T>>` result gets no `pruv_abi_*` wrapper. A C caller owns a Some payload: it frees each of
  the first `len` String buffers (size 1, align 1), then the outer buffer by `cap` (24-byte descriptors, align 8; scalar vectors
  by `cap` with their element size). The `--rust-bindings` entry returns `Option<Vec<T>>` by adopting the buffers without a copy
  (LG-27 `Vec<String>` adoption, `Vec::from_raw_parts` for scalar vectors). Tests: [accept](tests/spec/r6f_23_opt_vec_result.pruv),
  [runtime](tests/runtime/r6f_23_opt_vec_result.pruv), [param reject](tests/spec/r6f_23_param_reject.pruv), C and Rust callers (`tests/abi/check_opt_vec_result.py`), rejected:
  [move reuse](tests/must_reject/r6f_23_move_reuse.pruv), [second match](tests/must_reject/r6f_23_rematch.pruv),
  [take param](tests/must_reject/r6f_23_read_param.pruv), [nested option](tests/must_reject/r6f_23_nested_option.pruv),
  [Vec of Option<Vec>](tests/must_reject/r6f_23_vec_option_vec.pruv).
- R-6e-31m **Optional record-vector results and borrowed vector parameters (GAPFIX-13).**
  An R-6p-21 element record `S` may occur in a direct `Option<Vec<S>>`. Construction moves the vector,
  and matching an owned option transfers its active payload. A root entry may return it by value.
  LLVM uses the R-6f-23 32-byte result slot, zeroes the inactive descriptor and adds no result checks.
  The Rust binding moves the initialized elements and their owned fields into the returned `Vec<S>`, whose drop releases them.
  For the scalar and String elements of R-6f-23, a read parameter is `&Option<Vec<T>>`. The LLVM entry takes an i64
  presence word and a descriptor pointer. Tag 0 ignores the pointer. Tag 1 checks the descriptor, then String
  descriptors and UTF-8 or bool bytes as applicable. Any other tag stops with `pruv: invalid representation: n (option tag)`.
  Raw output storage must be disjoint from the active descriptor and its buffers. A take or inout neighbour requires
  a typed-only entry or a refusal. At entry the option model implies `is_some(xs) ==> len(some_val(xs)) <= 2^40`.
  Tests: [result](tests/spec/g12_2_opt_vec_rec_result.pruv), [read parameters](tests/spec/g12_2_opt_vec_param.pruv),
  [move reuse](tests/must_reject/g12_2_opt_vec_rec_move_reuse.pruv), [nested option](tests/must_reject/g12_2_opt_opt_vec_rec.pruv),
  [inout](tests/must_reject/g12_2_opt_vec_inout_param.pruv), [nested vector](tests/must_reject/g12_2_opt_vec_nested_element.pruv),
  [inout String](tests/spec/r6f_23_param_reject.pruv), [inout scalar](tests/spec/r6p_12_option_vec.pruv), [C caller](tests/abi/r6f_23_caller.c), [raw entry checks](tests/spec/g12_2_opt_vec_param_llvm.rs).
- R-6f-20 **Sealed records.** `sealed struct S` (optionally preceded by `pub`) is a non-generic LG16 struct.
  Its fields may be plain scalars, `String`, `Option<String>`, arrays of i64, u8 or bool, or vectors of i64, bool or String.
  Only Pruv constructs values. Both Rust host interfaces expose private fields and derive only Clone and Debug.
  An entry may borrow or take S and return S or Option<S>. LG16/LG23 prove the invariant at return, under
  `is_some` for Option. An entry result of Result with S in either payload (any error type) is `type/entry_signature`.
  Nested boundary types and inout parameters are excluded; in explicit mode a private function may still take or return
  `Vec<S>` (without explicit mode every function is an entry, so `Vec<S>` is rejected).
  On LLVM, a sealed entry whose signature also has `[f64]` or `Vec<f64>` is `codegen/unsupported_type`, and a taken
  `String` or scalar-vector field buffer with no capacity crosses as null (a taken `Vec<String>` field crosses as its own
  descriptor, except that capacity 0 becomes a fresh Pruv buffer of capacity 1). Private ownership preserves representation facts established at construction,
  allowing consumers to omit field representation checks while still checking their requires clauses.
  The raw C ABI excludes sealed records. On LLVM (LG-LLVM-DEBT-4), a sealed `Vec<String>` field has the binding type
  `pruv_strings::PruvStrings`, which owns the Pruv descriptor (outer `cap * 24 / 8` block of `{ data, len, cap }` slots,
  each element a `cap / 1` block of the Rust allocator) and offers `len`, `is_empty`, `get`, `iter` (`&str`),
  `Index<usize, Output = str>`, Clone and Debug. Read, take and result pass that descriptor in constant time, with no
  per-element check: only Pruv constructs it (private field of a sealed record; Clone copies exact lengths), so its
  representation facts are those of Pruv construction; adoption keeps the O(1) checks `cap == 0 ==> data == null`
  and `0 <= len <= cap`. The Rust backend keeps `Vec<String>`. A standalone taken `Vec<String>` parameter moves its
  host buffers (`{ cap, ptr, len }` String order, probed once per process; like a taken `String` its binding needs the
  Rust allocator runtime, `pruv_runtime_rust_allocator_v2`) instead of copying each String; a String
  with capacity above 2^40 is still copied through the checked allocator, and other layouts copy as before. Tests cover [field bounds](tests/spec/r6f_20_sealed_basic.pruv),
  [string lengths](tests/spec/r6f_20_sealed_strings.pruv), [optional results](tests/spec/r6f_20_sealed_option.pruv),
  [empty taken fields](tests/spec/r6f_20_sealed_grow.pruv), [private sealed types](tests/spec/r6f_20_sealed_internal.pruv),
  [direct invalid result](tests/spec/r6f_20_sealed_bad_direct.pruv), [f64 vectors on LLVM](tests/spec/r6f_20_sealed_f64_llvm.pruv)
  and [f64 slices without explicit mode](tests/spec/r6f_20_sealed_f64_legacy.pruv).
- **Proof.** Every function is verified, including private and unused ones; a caller sees the callee's contract and,
  for a function that can be expanded (section 6, L3 P07, R-6-1), the fact `result == <body>` at its call, from any
  module. It sees no other part of the body. Recursion and recursive types may span modules. Host entries check `requires` at run
  time unless `--trust-callers` (Rust leaves out clauses the typed inputs imply, R-6f-13); `--no-verify` checks `requires` on every call.
- **Diagnostics** in explicit mode carry a `file` field (relative to the root, `/` separators). New codes include
  `parse/module_syntax`, `parse/visibility_syntax`, `parse/module_file`, `type/private_item`, `type/public_interface`,
  `type/entry_signature`, `type/entry_main` (see `docs/G4_SPEC.md` §8 for the full table).
- **Library directories (G4b-0).** Full rule: `docs/G4B_LIB_SPEC.md`. `--lib DIR` (repeatable, order kept) only changes
  where the file of a `mod NAME;` written in the root is looked up (`NAME` other than `std`):
  `ROOT_DIR/NAME.pruv` plus `DIR/NAME.pruv` for each `--lib`. Exactly one hit is used; none is `parse/module_file`
  (its hint adds `pass --lib DIR`); more than one is `parse/lib_module_conflict`. Children of a library module resolve
  inside that library (`DIR/NAME/x.pruv`); libraries are never consulted below the root, and `std` is never taken from
  one. Library files show as `@lib/NAME.pruv` / `@lib/NAME/x.pruv` in diagnostics (never the real `DIR`). A library
  module is mounted at `crate::NAME` like a local one and names its siblings by `crate::OTHER`, so the root must
  declare them too. The alias check applies; a legacy root ignores `--lib`. `DIR` must be an existing directory.

## 6g. In-place array parameters: `inout` (G5)
Full contract: `docs/G5_SPEC.md` (§2–§8 and §15 for deferred limits). R-6g-1 below replaces its §2.1
statement-boundary rule for calls; the rest of that contract still applies. Examples: `examples/g5_*.pruv`, `tests/runtime/g5_r*`.
LG5 tests: `tests/runtime/lg5_rt_inout_reassign.pruv`, `tests/must_reject/lg5_inout_reassign_len.pruv`,
`tests/must_reject/lg5_inout_reassign_entry/` (and the tests named in R-6g-2 and R-6g-4).
```
fn set_at(inout a: [i64], i: i64, v: i64) -> ()
  requires 0 <= i && i < len(a)
  ensures a[i] == v
  ensures forall k in 0..len(a): k != i ==> a[k] == old(a)[k]
{ a[i] = v; }

let mut w: [i64] = copy(a);
set_at(inout w, 0, 7);
```
- **Syntax and types.** `inout name: T` on a parameter, `T` one of `[i64]`, `[u8]`, `[bool]` or `[T]` with `T: Element`
  (section 6c), `i64` or `bool` under R-6g-4, `String` under R-6g-14, a non-generic struct under R-6g-2, a map under R-6e-7 and R-6e-14, or a vector under R-6e-10; any other type is `type/inout_type`. The mode is not part of the type. The caller must write `inout`
  at the call (`type/inout_argument` if missing or extra). The marked argument must name a mutable place of
  exactly the parameter's type (see R-6g-3 for field paths). Immutable locals, ordinary parameters,
  read-only `match` binders, elements and calls are rejected. `inout` is contextual, not a keyword;
  malformed or combined modes (e.g. with `take`) are `parse/inout_syntax`.
- **Bulk fill.** On an `inout` slice, `a.fill(v);` evaluates the value once and replaces every
  element with it. The element type and range requirements are the same as for a single store,
  including when the slice is empty. The caller retains the original storage and length.
  Every in-range read after the call returns the stored value. Rust uses the slice method and LLVM uses a byte fill for byte slices.
  [Runtime and contracts](tests/spec/lang41_fill.pruv).
- **What the callee may do.** Read, index, `len`, `copy`, and assign elements (`a[i] = e`, with the usual bounds,
  `u8` range and refinement proofs). A callee may reassign an `inout` array parameter as a whole under the
  assignment rules in section 6c. It may pass `a` unmarked to a read-only parameter or forward it as `inout a`.
  Moving, storing or returning the view itself is `type/array_alias`.
  An `inout` array uses the resizable ABI if its storage may be reallocated or its length changed, through whole
  reassignment, `resize`, `arr_reserve`, `arr_push`, `arr_append`, or in-place `truncate`. Passing the parameter
  directly or indirectly to another resizable `inout` parameter also selects this ABI. Rust uses `&mut Vec<T>` and
  LLVM passes a pointer to the caller's `{ptr, len, cap}` slot. The fixed ABI uses `&mut [T]` in Rust and a
  pointer and length in LLVM. A host entry (R-6f, explicit mode) requires the fixed ABI (`type/entry_signature`).
  The caller learns a new length from `ensures` when the callee can change the length. Capacity-only operations
  preserve the length, including when the parameter is forwarded.
- **Exclusivity.** A whole marked binding may occur nowhere else in the same call's arguments, including inside nested calls
  or `len(a)`: `f(inout a, a)`, `f(inout a, len(a))` and `f(inout a, inout a)` are `type/inout_alias`. Compute
  `let n: i64 = len(a);` first. Read-only arguments may alias each other. Holds in every mode, also under
  `--no-verify` and `--trust-callers`. Mutable access while a `match` arm views the same root is `type/recursive_borrow`.
- **`old`.** `old(a)` names the entry contents of an `inout` array parameter `a` of the enclosing function; legal only in
  that function's `ensures`, `invariant`, `assert` and ghost initializers (R-6-5b) (`type/old_context`,
  `type/old_argument` otherwise: locals,
  ordinary parameters and nested `old` are rejected). For an `inout` parameter `x` of a non-generic struct
  (LG22) `old(x)` is its entry value and `old(x.f.g)` means `old(x).f.g`. The operand may also be a place chain of
  `.field` and `[index]` steps from such a parameter, or `len` of one that is an array (LG23): `old(a[i])` means
  `old(a)[i]`, `old(len(c.a))` means `len(old(c).a)`. An index inside the operand is read at the current point, so it
  may not mention an `inout` parameter or `old` (`type/old_argument`; write `old(a)[old(b)[0]]` explicitly). Other
  operands (`old(a[0] + 1)`, a generic struct parameter, which cannot be `inout`) stay `type/old_argument`. It always means function entry. In `requires`
  a parameter is its entry value; in `ensures` an `inout` parameter is its final value. `len(a) == len(old(a))` is
  always known for an `inout` parameter whose length the callee cannot change. If the callee can change the length,
  only `ensures` relate `len(a)` and `len(old(a))`. `old` is a proof object: no copy, no run-time check. Arrays still cannot be compared with `==`.
  For an `inout v: Vec<T>` parameter, `old(v)`, `len(old(v))` and `old(v)[k]` use the entry contents
  and length under R-6g9-23.
- **Frame.** After `f(inout a, ...)` the caller knows only what `f`'s `ensures` says about `a`: fresh contents, and the
  same length when the callee cannot change it. An unconstrained element is arbitrary, even if the body never writes it, so state the frame
  (`k != i ==> a[k] == old(a)[k]`). Other variables keep their values. The `requires` are proved on the pre-call
  arrays and `old` refers to them. `ensures` of an `inout` function are always applied at the call.
- R-6g-1 **Inout calls in expressions.** A user function call with an `inout` argument may occur at any
  depth in a code expression if all of the following conditions hold. The statement is one simple statement.
  For `if`, `while` or `match` it consists only of the condition or scrutinee.
  1. A place passed `inout` has no overlapping mention elsewhere in the statement, including the assignment target, other
     operands or arguments, and other `inout` calls. Overlapping mentions in the same call's arguments are
     `type/inout_alias`. Elsewhere the error is `type/inout_context` and says that the binding is passed
     inout and also mentioned elsewhere in this statement.
  2. The call is evaluated exactly once when the statement is reached. It cannot be in a `while` condition,
     the right operand of `&&` or `||`, or any other part that may be skipped or repeated. Violations are
     `type/inout_context` and say that the call may be skipped or repeated.
  3. The statement is not an element or field assignment. Violations are `type/inout_context`.
  4. No call with an effect other than `alloc` runs before the inout call in the statement. Violations are
     `type/inout_context` and say that a call with effects runs before it.

  Rust and LLVM evaluate the call in place. Expressions evaluate left to right, with arguments evaluated
  before the call they belong to. The verifier may model inout calls in fresh temporaries before the statement,
  in their original evaluation order. The existing checks on whole-expression calls still apply. The builtins
  `copy_range`, `store_be`, `store_le`, `arr_reserve`, `arr_push` and `arr_append` require whole expression statements.
- R-6g-2 **Struct inout parameters.** `inout x: S` is allowed for a non-generic struct `S`, emitted as
  `x: &mut S`. The callee may assign fields of `x` (also nested), use R-6e-2 on `x.f`, pass `x.f` to
  `map_get_mut`, forward `inout x` and replace `x` whole under R-6g-13. A generic struct is
  `type/inout_type`. The caller passes `inout y` for a `let mut` local or `inout` parameter `y`, with the alias
  rules for arrays. `old(x)` and `old(x.f)` give the entry value (LG22). After the call the caller
  knows only the callee's `ensures` about `y`, with one frame rule (LG5): the caller keeps `len` of every array
  field of `y` (through nested struct fields) that `f` cannot change, that is, `f` contains no field assignment,
  move, or resizing `inout` pass of that field or of an enclosing field (transitively through the functions `f`
  calls). All other contents of `y` come only from `ensures`. A callee that does change the field leaves its
  length unknown (`index_oob` at a later index relying on the old length). A field assignment `p.f = alloc(n, v)`
  takes its element type from the field type, as a typed `let` does (`p.a = alloc(4, 200)` for a `[u8]` field,
  `p.b = alloc(2, true)` for a `[bool]` field; `alloc(3, 300)` for a `[u8]` field is `verify/elem_range`).
  Tests: `tests/runtime/lg5_rt_struct_len_frame.pruv`, `tests/runtime/lg5_rt_field_alloc_hint.pruv`,
  `tests/must_reject/lg5_struct_len_changed.pruv`, `tests/must_reject/lg5_field_alloc_u8_range.pruv`.
- R-6g-13 **Whole assignment of a struct `inout` parameter (IW).** `x = e;` on `inout x: S` (S a non-generic
  struct) stores the value of `e` into the caller's storage, as a field assignment does for one field: Rust emits
  `*x = e;`, LLVM evaluates `e` completely, drops the old value (its owned buffers and collections) and stores the new
  one through the parameter pointer. `e` follows the ordinary struct assignment rules (a constructor, call result,
  `move` of an owned local, or a value whose array fields come from `copy`, `alloc`, a call or a move) and may read
  `x`. The verifier writes the new value to `x`, so `ensures` see it and `old(x)` keeps the entry value; the LG5
  frame of R-6g-2 treats the statement as a change of every array field, so after the call the caller knows `x`
  only from the callee's `ensures`. `*x = e` stays the collection binder form (`type/type_mismatch`).
  Tests: `tests/spec/r6g_13_iw_whole.pruv` (runtime, both backends), `tests/spec/r6g_13_iw_frame.pruv`,
  `tests/spec/r6g_13_iw_post.pruv`, `tests/spec/r6g_13_iw_deref.pruv`.
- R-6g-3 **Inout field paths.** A user call may pass `inout x.f1...fn` with at least one field.
  The root must be a `let mut` local, an `inout` parameter, or the mutable binder of a
  `map_get_mut` or `vec_at_mut` `Some` arm. The field type must exactly match the parameter type.
  An invalid root or mismatched type is `type/inout_argument`.
  The path must be disjoint from every path on that root held by an enclosing mutable collection arm
  or field-path `match` (R-6e-8). An overlap is `type/recursive_borrow`.
  Paths overlap when either is a prefix of the other, with the bare root as the empty path.
  Overlap with any other argument mention, including another marked argument, is `type/inout_alias`.
  Rule 1 of R-6g-1 applies per path, so disjoint sibling reads and inout arguments are allowed.
  The verifier uses the current field value as the pre-call argument and writes a fresh value constrained
  by the callee's `ensures` back along that path only. Where `old` is supported it refers to the pre-call
  value. Sibling fields and other elements of enclosing collections retain their values.
  Rust passes `&mut x.f1...fn` directly, including when `x` is already a mutable reference.
- R-6g-4 **Scalar inout parameters.** Non-entry Pruv functions may declare `inout n: i64`
  or `inout n: bool`, read `n` and assign it with `n = e`. The caller marks an exactly
  matching mutable local, inout parameter, field path or mutable scalar collection binder
  with `inout`; the exclusivity rules of R-6g-1 and R-6g-3 apply. In `ensures` the name
  denotes the final value. The caller learns only what those clauses guarantee about it.
  `old(n)` names the entry value (R-6g5-4) and a scalar inout root entry is `type/entry_signature`.
  Rust uses `n: &mut T`, reads `(*n)`, writes `*n = e;` and passes a mutable borrow.
  The LLVM backend passes a pointer to the scalar (a load on read, a store on write), so both backends support
  scalar `inout`. A scalar `u8` does not exist. Tests: `tests/runtime/lg5_rt_scalar_inout.pruv`,
  `tests/must_reject/lg5_scalar_inout_ensures.pruv`.
- R-6g-14 **String inout parameters (GAPFIX-25).** A non-entry Pruv function may declare `inout s: String`.
  The caller marks an exactly matching mutable place: a `let mut` local, an `inout` String parameter (forwarded
  `inout s`) or a String field path `inout x.f` under R-6g-3. A missing mark or an immutable place is
  `type/inout_argument`; the exclusivity rules of R-6g-1 and R-6g-3 apply (`f(inout s, inout s)` and
  `f(inout s, s)` are `type/inout_alias`). The callee may read `s` (`len`, `str` arguments, `string_eq`, ..), forward
  it `inout`, replace it whole (`s = e;`, which drops the old buffer) and use the builder self-assign forms on it,
  `s = string_push_str(move s, t)`, `string_push_char`, `string_prepend_char`, `string_push_int`, `string_truncate`
  and any `s = f(move s, ..)` call whose first parameter is `take`: the call borrows the buffer and the result is
  stored back into the caller's slot. No other argument of that call may mention `s` (`type/foreign_borrow`, e.g.
  `s = string_push_int(move s, s[0])`); a non-`take` first parameter keeps the `type/foreign_move` of a moved borrow. Any other move of `s` (`let t = move s;`, `return move s;`, `move s` as a plain argument)
  is `type/foreign_move`. In `ensures`, `invariant` and
  `assert` the name is the final (current) value and `old(s)` / `len(old(s))` the entry value; the caller learns
  only what the `ensures` state about the new length or contents: no length is kept across the call or across a loop
  that passes `s` `inout` (every inout String is length-changing), also for a field path `inout d.f`. `old` of a
  local alias (`let x = inout s;`, also `old(x.f)` through `let x = inout d;` of a record) is `type/old_argument`. A call with an `inout` String argument inside
  `requires`, `ensures`, `invariant` or `assert` is `type/call_in_contract`, as for every `inout` call.
  Code: Rust uses `s: &mut String` and passes `&mut s` (`s` when forwarding, `&mut x.f` for a field); in verified
  code the builder forms become `s.push_str(t)`, `s.push(c)`, `s.truncate(n)` on the reference with no clone and
  no `mem::take`; under `--no-verify` a take-function round trip is `*s = f(::std::mem::take(s), ..)`. LLVM passes a
  `noalias nocapture` pointer to the caller's `{ptr, len, cap}` slot and grows the buffer in place (`realloc` through
  the slot), the same code as for a `let mut` String local. A host entry (root `pub`) may take an `inout String`
  under R-6g-14a.
  Tests: `tests/spec/r6g_14_inout_string.pruv`, `tests/spec/r6g_14_inout_string_post.pruv`,
  `tests/runtime/gapfix25_rt_inout_string.pruv` (and its `_nv` twin), `tests/must_reject/gapfix25_*.pruv`.
- R-6g-14a **`inout String` host entry parameters (LG7-9, LMAPPLAN134-G1).** A root `pub fn` may declare
  `inout out: String`; the Rust output and the `--rust-bindings` of the LLVM output both expose `out: &mut String`
  (hand Rust `pub fn write_to(s: &str, out: &mut String)`). Inside the entry the parameter follows R-6g-14 unchanged.
  Length: on entry `len(out)` (bytes) <= 2^40 is checked before the representation checks, the `requires` and the first
  write, in every mode (`--trust-callers` and `--no-verify` too; message `pruv: invalid representation: n (str length)`,
  exit 101), so the verifier assumes it like every host `str` (section 7, "Length bound at host boundaries"). Growth
  inside is bounded as for an internal `inout String`: proved in verified code (an append needs a `requires` on
  `len(out)`, else `verify/call_requires`), checked before the growth otherwise. `old(out)` is the entry value; the host
  caller learns the final length only from the `ensures`. Rust output: the entry is `out: &mut String` with the
  length check in the public wrapper and the body called with the same reference (no clone, no `mem::take` in verified
  code). LLVM: only the typed entry `pruv_abi_<f>__typed` exists; it takes a `pruv_owned_v1 *` to a `{ptr, len, cap}`
  slot and hands that slot to the body as its own inout String slot (in-place growth through `realloc`, R-6g-14). The
  binding checks the length and writes nothing to `*out` before the call. A non-empty String with capacity <= 2^40
  lends its own block (capacity included) and, after the call, the String rebuilt from the UPDATED slot
  (`pruv__adopt_string`) is written over `*out` without dropping the old value, whose block the slot took over. An
  empty String goes over as null / 0 / 0, and a capacity above 2^40 (length within the bound) as an exact-capacity
  copy (normalised, not truncated); in both cases `*out` keeps its own block until the call returns, and the rebuilt
  String is assigned over it (dropping a reserved block then). So the entry's checks of the other inputs (a `str` over
  2^40, a bad record) and the `requires` run before any write, and a stop there leaves `*out`, its capacity included,
  as it was. It never assumes Rust
  `String` field order. A stop inside the entry (a failed `requires`, a growth past 2^40 under `--no-verify`) exits the
  process (R-6p-11), so no path frees the caller's block twice or after a `realloc`. The entry keeps its typed symbol
  even when another parameter would take the host-view shape
  ([record vector and inout String](tests/spec/r6g_14a_inout_hostview.pruv)). Allocator: the slot's block is the host's own, so the body grows and frees it with the
  host's allocator; this needs the runtime built with `PRUV_RUST_ALLOCATOR`, and the binding references the runtime
  marker `pruv_runtime_rust_allocator_v2`, so linking against a `malloc` runtime fails at link time instead of copying
  the String in and out on every call (a copy per call would cost O(len) where Rust costs O(1)). Cost: O(1) handoff,
  zero bytes copied (below a 2^40 capacity), the realloc count of the hand Rust `push_str` loop. A raw C export is `codegen/unsupported_type`
  (`&mut String` has no C ABI; also under manifest `raw_entries = "c"`). `inout str` stays `type/inout_type`,
  an `inout Vec<String>` entry parameter stays `type/entry_signature`, and aliasing stays `type/inout_alias`
  ([inout str](tests/spec/r6g_14a_inout_str.pruv), [inout Vec<String>](tests/spec/r6g_14a_inout_vec_string.pruv)).
  Tests: [runtime](tests/runtime/gapfix25_rt_entry_string.pruv),
  [typed only](tests/spec/r6p_13_string_inout.pruv), [growth without requires](tests/must_reject/gapfix25_entry_growth.pruv),
  [length claim](tests/must_reject/gapfix25_entry_old_len.pruv), [allocator counts, stop order and no raw symbol](tests/abi/check_owned_string.py),
  [check order and over-bound check](pruvc-rs/crates/pruv-core/src/bindings.rs) (unit test
  `inout_string_checks_first_and_writes_back_after_call`).
- **Generics.** `fn swap<T: Element>(inout a: [T], ...)` works like any G3 function; `swap::<i64>(inout w, i, j)`
  (`examples/g5_generic_swap.pruv`). It is specialized per element type, also across modules.
- **Loops.** A loop that passes an array as `inout` treats it as changed: an `inout` parameter or a local keeps its
  length unless the loop can also reassign it as a whole (LG5) or the callee's parameter is resizable. State what the loop preserves in `invariant`s
  (`old` may be used there); `--infer` may miss such invariants but never keeps a false one.
- **Refinements.** An annotation on an `inout` parameter is an entry `requires` only, not an output guarantee; state
  that in `ensures`. A refined local passed `inout` must satisfy its refinement again right after the call
  (`verify/refinement_assign`), proved from `ensures` (a length-only refinement follows from the preserved length).
- **Modes and back ends.** Verified and safe (`--no-verify`) modes both work. Safe mode checks the `requires` of an
  `inout` function on every call to it, including under `--trust-callers`, which only skips checks at host entries;
  other internal calls follow the existing safe-mode rules. For fixed ABI arrays, Rust emits
  `&mut [T]` and LLVM passes the existing pointer and length with `noalias nocapture`. Passing the parameter
  does not allocate or copy. Programs without `inout` compile exactly as before.
- **Host limits.** In explicit mode a root `pub` non-generic function may take `inout` array parameters
  (`[i64]`, `[u8]`, `[bool]`) on both back ends: Rust emits `&mut [T]`, the LLVM ABI symbol takes the pointer and
  length, and `--rust-bindings` forwards `b: &mut [T]` (section 7; `tests/runtime/g5_r19_resident_entry`). The host
  supplies the buffer and keeps its length. A scalar `inout` entry parameter is `type/entry_signature`; an `inout`
  struct is allowed only as the R-6f-2 typed state entry. In legacy mode an `inout` function is automatically
  internal (private, child-`pub` and generic functions may always use `inout`). Trusted Rust calls follow R-6p-18.
- **Not supported.** Elements as `inout` places,
  `str` (`String` is R-6g-14), collection types outside R-6e-7, or generic struct `inout` parameters (non-generic structs are R-6g-2), `old` of anything but a place chain (or its `len`) from an array or struct `inout` parameter, mutable host entries outside the array, state, R-6g-14a and R-6p-12 forms.
- **New error codes:** `inout_syntax`, `inout_type`, `inout_argument`, `inout_alias`, `inout_context`, `old_context`,
  `old_argument`; reused: `immutable`, `array_alias`, `recursive_borrow`, `entry_signature`, `foreign_signature`,
  `reserved`, `refinement_assign`.
- **Field places (LG6).** A scalar field path (`f(inout c.n)`, `f(inout d.c.n)`) and a resizable array field
  (`f(inout d.a)` where `f` uses the resizable ABI for `a`) work on both back ends. After the call the caller knows the field's
  length only from the callee's `ensures`. Tests: `tests/runtime/lg6_rt_field_inout.pruv`,
  `tests/must_reject/lg6_field_inout_reassign_len.pruv`.

## 6g2. Borrowed slice arguments: `subview` (LG6)

- R-6g-5 **Form.** `subview(b, lo, hi)` passes the elements `b[lo]` to `b[hi - 1]` to a function without a copy.
  `b` is an array (`[i64]`, `[u8]`, `[bool]` or a generic `[T]`): a local, a parameter or a field path rooted at
  one. Any other source (a call result such as `copy(b)`, an index) is `type/view_context`.
  `lo` and `hi` are `i64`. There is no lifetime syntax and no slice type. The callee declares an ordinary
  non-`inout` array parameter and cannot tell whether it got a whole array or a view.
- R-6g-6 **Where it may appear.** Only as a direct argument of a call to a Pruv function, in a non-`inout`
  parameter whose array type matches `b`. Anywhere else is `type/view_context`: a `let` or assignment, a `return`,
  a struct literal, a contract, an argument of a builtin or foreign function, an `inout` position, or anywhere
  inside the three operands of another `subview` (also through a nested call); the error is at the inner `subview`. `subview` is a builtin name (`type/reserved`); the shorter `view` was not taken because existing programs define functions named `view`.
  Exception (LG8): `copy(subview(b, lo, hi))` is allowed, with the `subview` as the only direct argument of the builtin `copy`; it yields an owned array of `hi - lo` elements with the same obligations as above (`0 <= lo <= hi <= len(b)`, `verify/index_oob`). An array subview is still rejected by `len`. For text consumers see R-6b-7.
- R-6g-7 **Proof.** At the call the verifier proves `0 <= lo`, `lo <= hi` and `hi <= len(b)`
  (`verify/index_oob`). The callee's parameter `v` then has exactly `len(v) == hi - lo` and
  `v[i] == b[lo + i]` for every `i` in range, so the callee's `requires` are proved from `b`.
- R-6g-8 **No escape, no write.** The rules for array parameters already keep a view inside the call. The callee
  cannot write it (`type/immutable`), return it or store it in a field (`type/array_alias`), or push it into
  a `Vec` (`type/foreign_owned_type`) without `copy`. The view exists only during the call.
  `subview(b, ...)` counts as a use of `b` for `type/inout_alias`, so neither `b` nor a struct holding it
  can be passed `inout` in the same call. A `par` branch argument cannot be a view
  (`type/parallel_argument`). Nothing can write `b` while the view lives.
- R-6g-9 **Code.** Rust passes `&b[lo..hi]` (unchecked when verified). LLVM passes the array pointer advanced by
  `lo` elements and the length `hi - lo`. Neither copies or allocates. The callee is compiled as before, so
  index checks it proved stay removed. In safe mode (`--no-verify`) the caller checks the range at run time
  and panics with the array range error.
- Tests: `tests/runtime/lg6_rt_view*.pruv`, `tests/must_reject/lg6_view_*.pruv`. New error code: `view_context`.
- R-6g-10 **String views (LG25).** `subview(x, lo, hi)` may also be the direct argument of a non-`inout` `str`
  parameter. Then `x` is a `str` or a `[u8]` (a local, a parameter or a field path rooted at one), and the callee
  gets a borrowed `str` of the bytes `x[lo..hi]`: no copy, no allocation, no `! alloc`. R-6g-6 and R-6g-8 apply
  unchanged; a `str` source for an array parameter stays `type/type_mismatch` (section 6b: `str_from_utf8` makes an owned `str`,
  while `str_from_utf8_view` returns an optional borrow).
  - `str` source: the verifier proves `0 <= lo <= hi <= len(x)` (`string_slice_range`), then
    `is_char_boundary(x, lo) && is_char_boundary(x, hi)` (`utf8_boundary`), as for `substr`.
  - `[u8]` source: the verifier proves `0 <= lo <= hi <= len(x)` (`index_oob`), then that the span is valid UTF-8
    (`utf8_invalid`): `utf8_valid` of the span (its ASCII fact), or `utf8_valid(x)` with both `lo` and `hi`
    char boundaries of `x` (the byte formula of `is_char_boundary`: the end points, or a byte `< 128` or `>= 192`).
    A valid UTF-8 buffer cut where no continuation byte starts gives valid pieces, so this is sound.
  - The callee's parameter `t` has `len(t) == hi - lo` and `t[k] == x[lo + k]`.
  - Code: Rust passes `x.get_unchecked(lo..hi)` for a `str` source and `str::from_utf8_unchecked` of the byte
    span for a `[u8]` source when verified, so the proven path has no run-time UTF-8 or boundary check. LLVM passes
    the pointer advanced by `lo` and the length `hi - lo`. In safe mode (`--no-verify`) the caller checks the range,
    then the boundaries (`str` source, the `substr` messages) or the bytes (`[u8]` source, `pruv: invalid UTF-8
    (len n)` with `n = hi - lo`), and panics.
  - Tests: [views](tests/runtime/lg25_str_view.pruv), `tests/must_reject/lg25_*_view_*.pruv`.

## 6g3. Borrowed views and borrowing structs: `ref` (LB2)

A borrowed view is a read-only `&[u8]` / `&str` that lives in a local, a function result or a struct field, as in
hand Rust `struct Req<'a> { method: &'a [u8], .. }` or `fn text_of<'a>(src: &'a [u8], .., buf: &'a mut Vec<u8>)
-> &'a [u8]`. Pruv does not write lifetimes. It tracks, for every borrowed value, the set of variables it may borrow
(its provenance) and whether each is borrowed shared or exclusive, and checks the uses of those variables while the
borrowed value is live.

- R-6g-11 **Borrowed views.**
  - *Types.* `ref [u8]` and `ref str` (`ref` is contextual, only in type position) are borrowed views. A
    non-generic struct may have `ref` fields; it is then a borrowing struct (Rust `struct Doc<'a>`). A `ref` type or
    a borrowing struct is allowed only as the type of an immutable `let`, a function result, a field of a borrowing
    struct, and (borrowing struct only) a read parameter, a `let mut` local, an `inout` parameter (R-6g9-6) or a
    variant field of a borrowing enum (R-6g9-17).
    Anywhere else (`let mut` of a `ref` type, a parameter declared `ref`, `inout` of a `ref` type, `take`,
    an enum payload except under R-6g9-17, a `Vec`/`Option`/map element or generic argument except the `Vec<B>` positions of R-6g9-18, a generic function, a host entry (except the
    borrowed results of R-6f-7 and the read `ref S` parameter of R-6g9-21) or `par` argument) is `type/borrow_signature`.
  - *Results.* A function whose result is `ref T` or a borrowing struct writes `-> T from(p1, .., pn)` (`from` is
    contextual), naming at least one parameter, each at most once; each `pi` is a `[u8]` / `str` parameter (read or `inout`) or a
    borrowing-struct read parameter. A missing or bad `from` list is `type/borrow_signature`, and so is an `ensures`
    that names an `inout` parameter of the `from` list (Rust cannot read the buffer after lending it to the result).
  - *Making a borrow.* `subview(x, lo, hi)` bound to a `ref` local (G-DB63-1), returned from a `ref` function or
    stored in a `ref` field; a call of a `ref` function; a field read of a borrowing struct; a struct literal with
    `ref` fields; a `ref` local; a string literal for `ref str` (static, no provenance). A `[u8]` / `str` variable
    in a `ref` position (field of a literal, `return` of a `ref` function) borrows it whole.
    `str_bytes(s)` borrows the whole byte range of `s` (R-6b-6).
  - *Provenance.* The provenance of a borrow is a set of root variables, each *shared* or *exclusive*. `subview` of
    / whole borrow of `x`: `x`, shared (an `inout` parameter of the current function counts as a variable).
    `str_bytes(s)` inherits the provenance of its source like `subview`. A call:
    for each argument at a `from` position, the provenance of that argument (a `ref` / borrowing local) or its root
    variable, shared for a read argument and exclusive for an `inout` argument. A field read of a borrowing struct,
    a copy of a `ref` local, a borrowing-struct field of a record (`d.child`): the provenance of the source. A view
    of an owned `[u8]` / `str` field of a local record (`subview(d.scratch, ..)`): the record variable `d` only.
    A struct literal: the union over its `ref` fields. The
    argument at a `from` position must be a variable, field path, `subview` or `ref` value.
  - *Live range.* A `ref` / borrowing local is live at a statement iff some path from that statement reaches a
    mention of it (path liveness, R-6g9-4).
  - *Exclusivity.* In the live range of a borrow, a shared root may be read but not assigned, stored into (element
    or field), passed `inout` (including `arr_reserve`, `arr_push` and `arr_append`), moved, or given to `resize`/
    `truncate`-assign, `vec_push` or `vec_clear`; an exclusive
    root may not be used at all. A violation is `type/borrow_conflict`. This is the Rust rule (`&` / `&mut`), so
    the generated Rust borrow-checks.
  - *Escape.* The provenance of a returned borrow must be a subset of the `from` parameters; a local root is
    `type/borrow_escape`. A borrowing-struct `from` parameter lends only what the struct borrows (Rust `&Doc<'a>`):
    passing a borrowing local at that position gives the local's provenance, and a returned view of an owned field
    of the parameter (`subview(d.scratch, ..)`) is `type/borrow_escape`. A `ref` value in an owned position (`let o: [u8] = m`, an owned field, an owned return) is
    `type/array_alias`; `copy(m)` makes an owned array (and needs `alloc`). A store into a view is `type/immutable`.
  - *Proof.* A view bound from `subview(x, lo, hi)` is proved and modelled as `copy(subview(x, lo, hi))` (R-6g-7,
    R-6g-10: `len == hi - lo`, element `k` is `x[lo + k]`, the str boundary / UTF-8 obligations), with no copy at
    run time. A call result is a fresh value constrained by the callee's `ensures`, and a field read is the field.
    Exclusivity freezes every root while a borrow is live, so these facts stay true.
  - *Code.* Both backends; this item gives the Rust form. A borrowing struct is `struct Doc<'a>` with `&'a [u8]` / `&'a str` fields; a `ref` function
    is `fn f<'a>(..)` (body and wrapper) whose `from` parameters are `&'a [u8]`, `&'a str`, `&'a mut
    ::std::vec::Vec<u8>` (resizable `inout`), `&'a mut [u8]` (fixed `inout`) or `&Doc<'a>`, and whose result is
    `&'a [u8]`, `&'a str` or `Doc<'a>`. A `ref` local is `&[u8]` / `&str`; a view is the same unchecked (verified) or
    checked (`--no-verify`) slice expression as a `subview` argument. No `to_vec` or `clone`. LLVM lowers views
    under R-6g9-1 and borrowing structs under R-6g9-2.
  - Tests: [document borrowing its input](tests/spec/r6g_11_doc_input.pruv),
    [result from either of two sources](tests/spec/r6g_11_two_sources.pruv),
    [subview bound to a local](tests/spec/r6g_11_local_view.pruv), [copy then reuse](tests/spec/r6g_11_copy_owned.pruv),
    [struct forwarded](tests/spec/r6g_11_struct_forward.pruv),
    [owned field of a local record](tests/spec/r6g_11_owned_field_local.pruv);
    rejects [local escape](tests/spec/r6g_11_escape_local.pruv), [struct escape](tests/spec/r6g_11_escape_struct.pruv),
    [owned field escape](tests/spec/r6g_11_escape_owned_field.pruv),
    [buffer reuse](tests/spec/r6g_11_reuse_buf.pruv), [exclusive read](tests/spec/r6g_11_read_exclusive.pruv),
    [owner grows](tests/spec/r6g_11_realloc_owner.pruv), [owner store](tests/spec/r6g_11_store_owner.pruv),
    [owner moved](tests/spec/r6g_11_move_owner.pruv), [loop](tests/spec/r6g_11_loop_conflict.pruv),
    [no from](tests/spec/r6g_11_no_from.pruv), [duplicate from](tests/spec/r6g_11_from_duplicate.pruv), [ref parameter](tests/spec/r6g_11_ref_param.pruv),
    [let mut](tests/spec/r6g_11_mut_ref.pruv), [store into a view](tests/spec/r6g_11_store_view.pruv),
    [owned alias](tests/spec/r6g_11_own_alias.pruv).
- R-6g-12 **String literal arguments (G-DB63-2).** A string literal that is the direct argument of a non-`inout`,
  non-`take` `str` parameter of a Pruv function is a borrowed static string: it needs no `! alloc` (Rust passes
  `"abc"`, LLVM the read-only global). A literal in an owned position still allocates. R-6g4-5 extends
  literal lending to read-only `[u8]` parameters.
  Tests: [literal argument](tests/spec/r6g_12_literal_arg.pruv), [owned literal](tests/spec/r6g_12_literal_owned.pruv).

## 6g4. Buffer growth (LB5)

- R-6g4-1 **Reserve array capacity.** `arr_reserve(inout a, n) -> ()` is a whole statement and requires
  `! alloc`. The destination is a `let mut` local array or a resizable `inout` array parameter of type
  `[i64]`, `[u8]`, or `[bool]`. The verifier requires `0 <= n <= 2^40` (`call_requires`) and preserves the
  length and every element. Capacity is not modeled. If capacity is below `len(a) + n`, the Rust backend
  calls `Vec::reserve_exact` with the additional count and LLVM reserves through `min(len(a) + n, 2^40)` with
  `pruv_regrow_v2`. Every legal subsequent array length fits within the 2^40 bound. Neither writes elements. The name `arr_reserve` is reserved.
  Tests: [reserve and append](tests/spec/r6g4_1_reserve_push.pruv), [count limit](tests/spec/r6g4_1_reserve_limit.pruv),
  [unreadable tail](tests/spec/r6g4_1_reserve_tail.pruv), [read-only parameter](tests/spec/r6g4_1_reserve_readonly.pruv),
  [live view](tests/spec/r6g4_1_reserve_borrow.pruv), [missing effect](tests/spec/r6g4_1_reserve_effect.pruv),
  [nested call](tests/spec/r6g4_1_reserve_statement.pruv), [reserved name](tests/spec/r6g4_1_reserve_reserved.pruv),
  [resizable small result](tests/spec/r6g4_1_reserve_small.pruv), [bounded growth](tests/spec/r6g4_1_bounded_growth.pruv).
- R-6g4-2 **Append an array element.** `arr_push(inout a, v) -> ()` is a whole statement, accepts the
  same destinations as R-6g4-1, and requires `! alloc`. The verifier requires, for `[u8]`, `0 <= v <= 255`
  (`elem_range`); the length bound is a run-time stop (R-6g4-2a). The new length is the old length
  plus one. The old prefix is preserved and the new last element is `v`. The operation assigns to `a` for
  loop framing and conflicts with live views under R-6g-11. Rust calls `Vec::push`. If the buffer is full,
  LLVM grows its capacity to `min(2^40, max(2 * cap, len(a) + 1, 4))` with `pruv_regrow_v2`, then writes the new element.
  Spare capacity is never zero-filled. The name `arr_push` is reserved.
  Tests: [reserve and append](tests/spec/r6g4_1_reserve_push.pruv),
  [byte range](tests/spec/r6g4_2_push_byte_range.pruv), [loop framing](tests/spec/r6g4_2_push_loop_frame.pruv),
  [read-only parameter](tests/spec/r6g4_2_push_readonly.pruv), [live view](tests/spec/r6g4_2_push_borrow.pruv),
  [missing effect](tests/spec/r6g4_2_push_effect.pruv), [nested call](tests/spec/r6g4_2_push_statement.pruv),
  [reserved name](tests/spec/r6g4_2_push_reserved.pruv).
- R-6g4-2a **Push length stop (SD-LANG-35, 2026-12-03; gap SD33-LB).** Hand `Vec::push` has no length precondition: a
  push past the capacity limit stops the program (capacity overflow). `arr_push(inout a, v1, .., vk)` (R-6g4-2, R-6g5-5)
  therefore has no `len(a) + k <= 2^40` precondition. Both back ends emit, in verified code too, one length test before
  the push and stop the program with exit 101 and `pruv: arithmetic error: arr_push length exceeds 2^40` when the new
  length would pass 2^40 (Rust `if a.len() > (1 << 40) - k { panic!(..) }` before `push`/`extend_from_slice`, LLVM the
  `pruv_panic_arith` guard before the capacity test). The verifier assumes `len(a) + k <= 2^40` at the push (a path past
  it does not return), so a push in a loop over an unbounded count proves, as `lib ent_bound::index_complete` and the
  hand do. The bound after a push is `len(a) <= 2^40` only: a strict `len(a) < 2^40` is not proved
  (`verify/ensures`), and the element range (`elem_range`) and the index checks of later reads stay. The stop is not
  reached in a test (an array of 2^40 elements); the emitted test is checked in the generated code. `arr_append`,
  `arr_reserve` and the `Vec`/`String` pushes keep their preconditions. Tests: [accept](tests/spec/r6g4_2a_push_stop.pruv),
  [values before the stop](tests/spec/r6g4_2a_push_order.pruv),
  rejected: [strict bound](tests/spec/r6g4_2a_push_bound.pruv), [length unchanged](tests/must_reject/sdl35_push_len_same.pruv),
  [read past the count](tests/must_reject/sdl35_push_loop_past.pruv), [byte range](tests/must_reject/sdl35_push_byte_range.pruv).
- R-6g4-3 **Truncate in place.** Without cost accounting, `x = truncate(x, m)` shortens an eligible
  destination in place, using the same place eligibility as `x = resize(x, n, v)`, including eligible array
  fields. Rust checks the length in safe mode and calls `Vec::truncate`. LLVM applies the same range
  check as the copy form and updates the tracked length, retaining the block and capacity. The required
  effect, bounds and prefix semantics of `truncate` are unchanged.
  Tests: [local, inout, and field truncation](tests/spec/r6g4_3_truncate_assign.pruv),
  [out-of-range length](tests/spec/r6g4_3_truncate_out_of_range.pruv).
- R-6g4-4 **Exact capacity on resize growth.** In-place resize in Rust reserves
  `(n as usize).saturating_sub(x.len())` additional elements with `Vec::reserve_exact` before
  calling `Vec::resize`. LLVM already grows the block to capacity `n` with `pruv_regrow_v2`
  when needed. Existing capacity sufficient for `n` is retained.
  Tests: [exact reserve before resize](tests/spec/r6g4_4_resize_exact.pruv),
  [length below the existing length](tests/spec/r6g4_4_resize_shrink.pruv).
  - R-6g4-4a **Resize into reserved room** (SD-LANG-16, gap 60): when an earlier `arr_reserve(inout x, ..)` of the
    same function reserved the place `x`, the Rust in-place resize is `x.resize(n, v)` with no second
    `reserve_exact` (hand Rust reserves once, then writes). Only capacity can differ (`Vec::resize` grows by its own
    rule if the reserve was smaller); length and elements are unchanged, and LLVM is unchanged.
    Tests: [accept](tests/spec/r6g4_4a_resize_reserved.pruv), [below the length](tests/spec/r6g4_4a_resize_shrink.pruv).
    A reserve inside a nested block (a branch or loop body) does not count for a resize after that block; that resize
    keeps its own `reserve_exact` (SD-LANG-17, [branch](tests/spec/r6g4_4a_resize_branch.pruv)).
- R-6g4-5 **Lend literal UTF-8 bytes.** A string literal passed directly to a non-`inout`, non-`take`
  `[u8]` parameter of a Pruv function is a static read-only byte view and requires no `! alloc`.
  Its length and elements are the literal's UTF-8 bytes, including when proving a callee's
  `requires`. Rust uses the literal's `.as_bytes()` and LLVM passes the read-only global's pointer
  and byte length. The view also has static lifetime for calls with `! async`. A non-literal `str` remains
  a type error, and `inout` and `take` parameters do not accept a literal by this rule.
  Tests: [UTF-8 bytes and async call](tests/spec/r6g4_5_literal_bytes.pruv),
  [inout parameter](tests/spec/r6g4_5_literal_inout.pruv), [take parameter](tests/spec/r6g4_5_literal_take.pruv),
  [non-literal string](tests/spec/r6g4_5_literal_value.pruv),
  [runtime contract indexing](tests/spec/r6g4_5_literal_contract_index.pruv),
  [literal in a predicate body](tests/spec/r6g4_5_literal_predicate.pruv).
- R-6g4-6 **Append an array range.** `arr_append(inout a, src, s, n) -> ()` is a whole statement and
  requires `! alloc`. The destination is a `let mut` local or resizable `inout` array, including a
  mutable array field under R-6g-3. Both arrays may be `[i64]`, both `[u8]`, or both `[u16]`.
  A `[u8]` source may also append to an `[i64]` destination by widening each byte. The source and scalar
  arguments must not mention an overlapping destination place (`type/inout_alias`). The verifier
  requires `0 <= s && 0 <= n && s + n <= len(src) && len(a) + n <= 2^40` (`call_requires`), where
  `s` and `n` are `i64`. The new length is the old length plus `n`. The old prefix is preserved
  and `a[old_len + k] == src[s + k]` for `0 <= k < n`. The operation assigns to `a` for loop
  framing and conflicts with live views under R-6g-11. Rust calls `Vec::extend_from_slice` or
  `Vec::extend` over a widening iterator. If the new length exceeds capacity, LLVM grows the
  buffer to `min(2^40, max(2 * cap, len(a) + n, 4))` with `pruv_regrow_v2`, then copies the range with
  `memcpy` or a widening loop. The name `arr_append` is reserved.
  Tests: [bulk append](tests/spec/r6g4_6_append_bulk.pruv), [start](tests/spec/r6g4_6_append_start.pruv),
  [count](tests/spec/r6g4_6_append_count.pruv), [length limit](tests/spec/r6g4_6_append_limit.pruv),
  [alias](tests/spec/r6g4_6_append_alias.pruv), [missing effect](tests/spec/r6g4_6_append_effect.pruv),
  [read-only parameter](tests/spec/r6g4_6_append_readonly.pruv), [live view](tests/spec/r6g4_6_append_borrow.pruv),
  [loop framing](tests/spec/r6g4_6_append_loop_frame.pruv), [loop length bound](tests/spec/r6g4_6_append_loop_bound.pruv),
  [nested call](tests/spec/r6g4_6_append_statement.pruv), [reserved name](tests/spec/r6g4_6_append_reserved.pruv),
  [element type](tests/spec/r6g4_6_append_type.pruv).
  - R-6g4-6a **A fixed array source** (SD-LANG-16, gap 61): the source of `arr_append` may be a fixed
    `[T; N]` value whose element buffer `[T]` is a permitted source for the destination (so `[u8; N]` appends to
    `[u8]` or, widened, to `[i64]`; `[i64; N]` appends to `[i64]`). The requires, result and framing are those of
    R-6g4-6 with `len(src) == N`. Rust borrows the array in place (`let pruv_src = &sb;`, then
    `extend_from_slice`); LLVM copies from the array's own storage. Other element pairs stay `type/type_mismatch`.
    Tests: [accept](tests/spec/r6g4_6a_fixed_src.pruv), [count](tests/spec/r6g4_6a_fixed_count.pruv),
    [element type](tests/spec/r6g4_6a_fixed_type.pruv), [runtime](tests/runtime/r6g4_6a_fixed_src.pruv).
    SD-LANG-17: the source may also be a const-generic `[T; N]` parameter (`len(a)` is `N`), and `[u16; N]` appends to
    `[u16]`; in LLVM a fixed field of a local record is read at its own address
    ([accept](tests/spec/r6g4_6a_fixed_u16.pruv), [runtime](tests/runtime/sdl17_append_sources.pruv)).
- R-6g4-7 **Truncate an array in place** (SD-LANG-37, mcp gap T). `arr_truncate(inout a, n) -> ()`, written
  `a.truncate(n)` on an array place, is a whole statement with the destination rules of `arr_reserve`
  (R-6g4-1, R-6g5-2): a `let mut` local array, an `inout` array parameter, or a mutable array field place of
  element type `i64`, `u8`, `u16` or `bool`. A read-only place is `type/inout_argument`; the count may not
  mention the destination (`type/inout_alias`). It needs no `! alloc`. Requires `n >= 0`
  (`verify/call_requires`, "precondition of arr_truncate: n >= 0"); the new length is
  `ite(n < len(old a), n, len(old a))` and every kept element is unchanged, as `vec_truncate` (R-6e-10b).
  Rust calls `Vec::truncate` on the place; unverified code first stops on `n < 0` with
  `pruv: foreign requires violated: arr_truncate: n >= 0` (exit 101). LLVM stores `min(n, len)` as the new
  length and keeps the block and capacity, with the same stop when not verified.
  Tests: [accept](tests/spec/r6g4_7_arr_truncate.pruv), [negative count](tests/spec/r6g4_7_arr_truncate_neg.pruv),
  [runtime](tests/runtime/sdl37_rt_arr_truncate.pruv), [runtime stop](tests/runtime/sdl37_rt_arr_truncate_neg.pruv),
  must_reject [count](tests/must_reject/sdl37_arr_truncate_neg.pruv),
  [length](tests/must_reject/sdl37_arr_truncate_len.pruv), [read-only](tests/must_reject/sdl37_arr_truncate_readonly.pruv),
  [alias in the count](tests/must_reject/sdl37_arr_truncate_alias.pruv) (`type/inout_alias`).

## 6g5. Byte and field buffers (LB6)

- R-6g5-1 **Copy string bytes.** When the destination of `copy_range(inout a, i, src, j, n)` or
  `arr_append(inout a, src, s, n)` is `[u8]`, the source may be a `str` value (a parameter, local, or
  borrowed view). The source is read as the string's UTF-8 bytes, so `len(src)` and `src[k]` are its byte
  length and bytes. A string literal source is a static read-only byte view and needs no `! alloc` of
  its own. All other rules of R-5-1 and R-6g4-6 are unchanged. A `str` source for an `[i64]` destination is
  a type error (`type/type_mismatch`). Rust borrows the source with `.as_bytes()` and calls
  `copy_from_slice` or `Vec::extend_from_slice`. LLVM copies the bytes with `memcpy`.
  Tests: [string bytes](tests/spec/r6g5_1_str_bytes.pruv), [i64 destination](tests/spec/r6g5_1_str_words.pruv),
  [append to i64](tests/spec/r6g5_1_str_append_words.pruv), [source range](tests/spec/r6g5_1_str_range.pruv).
- R-6g5-2 **Grow an array field.** The destination of `arr_reserve` and `arr_push` may be a mutable array
  field place under R-6g-3 (for example `inout bk.data` where `bk` is a `let mut` local or an `inout`
  parameter), as for `arr_append`. The verifier rebuilds the enclosing value with the grown field; the
  other fields are unchanged. Rust calls `Vec::reserve_exact` and `Vec::push` on the field in place. LLVM
  grows the field's block in place. A field of a read-only value is rejected (`type/inout_argument`).
  Tests: [field growth](tests/spec/r6g5_2_field_grow.pruv), [read-only value](tests/spec/r6g5_2_field_readonly.pruv),
  [byte range](tests/spec/r6g5_2_field_byte_range.pruv).
- **UTF-8 spans and reverse byte search** (Rust catalog, code only, no allocation).
  `str_char_span(s: str, start: i64, end: i64) -> (i64, i64)` converts the half-open
  scalar range to byte offsets in one traversal. Prove `0 <= start <= end`.
  Each ordinal at or beyond the scalar count maps to `len(s)`. The verifier knows
  the offsets are ordered UTF-8 boundaries in `0..=len(s)` and equal for equal ordinals.
  `str_rfind_byte(s: str, byte: i64, lo: i64, hi: i64) -> i64` returns the last matching
  absolute byte offset in `s[lo..hi]`, or `hi` on a miss. Prove `0 <= lo <= hi <= len(s)`
  and `0 <= byte <= 255`. The endpoints need not be character boundaries.
  The verifier knows the result lies in `lo..=hi` and a hit holds the requested byte.
  LLVM reports `codegen/unsupported_type` for both operations.
  [Proof](tests/runtime/text_span.pruv), [reversed range](tests/must_reject/span_reversed.pruv),
  [past end](tests/must_reject/rfind_outside.pruv).
- R-6g5-3 **Find a byte.** `find_byte(a, b, lo, hi) -> i64` searches `a[lo..hi]` for the byte `b`. `a` is
  `[u8]` or `str` (a string literal is a static byte view); `b`, `lo` and `hi` are `i64`. It is code only
  (`type/effect_in_contract` in a contract) and has no effects. The verifier proves, in order,
  `0 <= lo`, `lo <= hi`, `hi <= len(a)` (`verify/index_oob`) and `0 <= b <= 255` (`verify/elem_range`).
  The result `r` then satisfies `lo <= r <= hi`, `forall k in lo..r: a[k] != b`, and `r < hi ==> a[r] == b`:
  it is the first match, or `hi` when there is none. A non-byte array is `type/type_mismatch`. Both
  backends call `memchr` on a non-empty range (R-6g5-3a). Safe mode checks the range and the byte value at
  run time.
  Tests: [find byte](tests/spec/r6g5_3_find_byte.pruv), [contract](tests/spec/r6g5_3_find_contract.pruv),
  [i64 array](tests/spec/r6g5_3_find_words.pruv), [range](tests/spec/r6g5_3_find_range.pruv),
  [byte value](tests/spec/r6g5_3_find_value.pruv), [result bound](tests/spec/r6g5_3_find_past.pruv).
- R-6g5-3a **`find_byte` code shape.** Rust emits the C library `memchr` (declared in a local
  `extern "C"` block; std already links the C library, no crate) on `a[lo..hi]` (unchecked slicing when
  verified), the shape of hand `BufRead::read_until`; an empty range returns `hi` without the call, and a
  null result is `hi`, else `lo` plus the match offset. LLVM emits the same call (`declare ptr @memchr`).
  The proof contract is R-6g5-3 unchanged. Tests: [shape](tests/spec/r6g5_3a_find_memchr.pruv), [no match
  is `hi`](tests/spec/r6g5_3a_find_memchr_reject.pruv), [runtime both backends, verified and safe mode, empty
  range, match at `lo` and at `hi - 1`, bytes 0 and 254, string literal](tests/runtime/sdl32_rt_find_byte.pruv).
- R-6g5-4 **Entry value of a scalar `inout`.** `old(x)` also names the entry value of a whole `inout`
  parameter of type `i64` or `bool`, in `ensures`, loop invariants and asserts. The verifier keeps the
  entry value as an immutable snapshot, as for arrays and structs; at a call site `old(x)` in the callee
  contract is the caller's argument value before the call. The operand must still be the bare name of an
  `inout` parameter (`type/old_argument` otherwise). Emitted code is unchanged: `x: &mut i64` with no ghost
  argument.
  Tests: [scalar old](tests/spec/r6g5_4_old_scalar.pruv), [non-inout operand](tests/spec/r6g5_4_old_value.pruv),
  [wrong contract](tests/spec/r6g5_4_old_wrong.pruv), [len of a scalar](tests/spec/r6g5_4_old_len.pruv).
- R-6g5-5 **Push several values.** `arr_push(inout a, v1, .., vk)` takes 1 to 16 values (2 to 17
  arguments; `type/arity` otherwise). Each value has the element type of `a`. It means `k` pushes in source
  order, done in one step: `len(a) + k <= 2^40` is a run-time stop, assumed by the verifier (R-6g4-2a), and, for a
  `[u8]`, the verifier proves each value in `0..=255` (`verify/elem_range`); then `len(a)` grows by `k` and `a[len + i] == v(i+1)`.
  The values may not mention `a` (`type/inout_alias`). Rust emits `a.extend_from_slice(&[v1, .., vk])` from a
  stack array, with no heap temporary; LLVM grows once and stores the `k` values. One value still emits
  `a.push(v)`.
  Tests: [several values](tests/spec/r6g5_5_push_many.pruv), [byte range](tests/spec/r6g5_5_push_byte.pruv),
  [value type](tests/spec/r6g5_5_push_type.pruv), [alias](tests/spec/r6g5_5_push_alias.pruv),
  [order](tests/spec/r6g5_5_push_order.pruv).

## 6g6. Array prefixes and text ranges (LB7)

- R-6g6-2 **Prefix copies in aggregate contracts.** An array built from another array's range, by
  `copy(subview(a, lo, hi))`, `arr_append(inout b, a, s, n)` or `copy_range`, may be passed to a callee
  whose contract has a `sum`/`count`/`max`/`min` whose bounds read that array (for example
  `count(k in 0..b[t]: ..)` under `forall t`). Such a program verifies as for a plain array argument; the
  verifier never fails with an internal error, and the names it gives such ranges never meet a program
  name. The range rules are unchanged: a source range past the
  end is `verify/index_oob` or `verify/call_requires`. Rust emits `a[lo..hi].to_vec()` for the copy and
  `Vec::extend_from_slice` for the append (unchecked slicing when verified); LLVM copies with `memcpy`.
  Tests: [prefix count](tests/spec/r6g6_2_prefix_count.pruv), [wrong claim](tests/spec/r6g6_2_prefix_wrong.pruv),
  [past the end](tests/spec/r6g6_2_prefix_past.pruv),
  [named ranges stay distinct](tests/spec/r6g6_2_prefix_name.pruv).
- R-6g6-3 **Text ranges into String builders.** The text argument of the catalog operations
  `string_push_str(move s, text)` and `string_from(text)`, and of `str_parse_i64(text)` (R-6e-28), may be `subview(t, lo, hi)` directly, where `t` is a
  `str` or `[u8]` place. No temporary String is made: the range is borrowed for the call. For a `str` the
  range must satisfy `0 <= lo <= hi <= len(t)` (`verify/string_slice_range`) and both cuts must be
  character boundaries (`verify/utf8_boundary`); for a `[u8]` the range is `verify/index_oob` and the
  chosen bytes must be valid UTF-8 (`verify/utf8_invalid`). A `subview` given to any other text builtin, or kept in a binding,
  stays `type/view_context`. Rust passes `&t[lo..hi]` (unchecked when verified) straight to the
  `push_str` / `String::from` wrapper. Tests: [range](tests/spec/r6g6_3_text_range.pruv),
  [past the end](tests/spec/r6g6_3_text_past.pruv), [other builtin](tests/spec/r6g6_3_text_kept.pruv).
- R-6g6-3a **Text ranges in `string_eq` (LG-REC-OUT LMAPCA-G1, 2026-12-04).** Either argument of `string_eq(a, b)` may
  be `subview(t, lo, hi)` of a `str` place, under the R-6g6-3 `str` range rules (`verify/string_slice_range`,
  `verify/utf8_boundary`). The range is compared in place with no temporary, as hand Rust writes
  `s[a..b] == *"lit"` (Rust `t.get_unchecked(lo..hi).as_bytes() == b.as_bytes()` when verified, a checked slice under
  `--no-verify`; LLVM compares the borrowed bytes). A `[u8]` source is `type/type_mismatch`; a `String` source and
  `subview` in other text builtins stay as before. Tests: [range](tests/spec/r6g6_3a_string_eq_subview.pruv),
  [unproved cut](tests/spec/r6g6_3a_cut_unproved.pruv), reject [`[u8]` source](tests/spec/r6g6_3a_u8_source.pruv).

## 6g7. Unit results (LB8)

- R-6g7-1 **`Result<(), E>`.** A function return, a parameter or a local may have type `Result<(), E>`
  (`Result<()>` when `E` is `i64`). The unit value `()` is written only as the payload of `Ok`:
  `Ok::<(), E>(())`. Anywhere else `()` is `parse/syntax`. `Ok(())` for a non-unit payload, and `Ok(v)` with
  a value for a unit payload, are `type/type_mismatch`. In a `match`, the Ok arm of a unit result is written
  `Ok(())` and binds nothing; a binder there, or `Ok(())` on a non-unit result, is `type/match_arity`.
  `ok_val` of a unit result is `type/type_mismatch` (use `is_ok`). `e?` on a unit result is allowed only as
  a whole expression statement `e?;`; using its value is `type/try_position`. `Result<(), E>` is not a
  value type: as a struct or enum field it is `type/field_type`, and as a type argument (`Option<..>`,
  `Vec<..>`, generics) it is `type/type_argument` or `type/foreign_owned_type`. Rust emits
  `Result<(), E>`, `Ok::<(), E>(())` and `Ok(()) =>` as written by hand; `e?;` lowers to a match whose Ok arm
  is `Ok(())`. LLVM gives the Ok payload an empty slot (`{}`, zero ABI words), so the layout is
  `{ i1, {}, E }`; `Result<(), String>` is supported on both backends wherever `Result<T, String>` with a
  value `T` is. A unit result may cross the host boundary (a parameter or return of a function called from Rust:
  zero words for the Ok payload, `()` on the Rust side) and may appear in contracts (`is_ok`, `err_val`, `==`
  and `!=` with `Ok::<(), E>(())`), whose runtime checks compare the tags and, for two `Err`, the errors. An
  unqualified `Ok(())` stays a `Result<i64>` constructor (§G3) and is therefore `type/type_mismatch`; write
  `Ok::<(), E>(())`. A field type with the wrong number of type arguments, e.g. `Result<(), i64, bool>`, is
  `type/type_arity` before the field rule applies.
  Tests: [unit try](tests/spec/r6g7_1_unit_try.pruv), [String error](tests/spec/r6g7_1_unit_string.pruv),
  [host boundary and contracts](tests/spec/r6g7_1_unit_abi.pruv), [field arity](tests/spec/r6g7_1_unit_field_arity.pruv), [`()` elsewhere](tests/spec/r6g7_1_unit_outside.pruv),
  [unit into a value](tests/spec/r6g7_1_unit_payload.pruv), [value into unit](tests/spec/r6g7_1_unit_value.pruv),
  [ok_val](tests/spec/r6g7_1_unit_ok_val.pruv), [value of `?`](tests/spec/r6g7_1_unit_try_value.pruv),
  [field](tests/spec/r6g7_1_unit_field.pruv), [type argument](tests/spec/r6g7_1_unit_targ.pruv),
  [binder](tests/spec/r6g7_1_unit_bind.pruv), [pattern on a value](tests/spec/r6g7_1_unit_pattern.pruv).

## 6g8. Builder pushes without temporaries (LB9)

- R-6g8-1 **Text ranges into process arguments.** The text argument of `proc_args_push(move a, arg)` may be
  `subview(t, lo, hi)` directly, under the same rules as R-6g6-3: no temporary is made, the range is
  borrowed for the call, a `str` range must satisfy `0 <= lo <= hi <= len(t)` (`verify/string_slice_range`)
  with both cuts on character boundaries (`verify/utf8_boundary`), and a `[u8]` range is
  `verify/index_oob` with valid UTF-8 bytes (`verify/utf8_invalid`). Rust passes `&t[lo..hi]` (unchecked
  when verified) to the wrapper, which pushes it as hand Rust does with `cmd.arg(&t[lo..hi])`.
  Tests: [range](tests/spec/r6g8_1_args_range.pruv), [past the end](tests/spec/r6g8_1_args_past.pruv).
- R-6g8-2 **Scalar pushes.** `string_push_char(move s, c: i64) -> String` (effect `alloc`) appends the
  UTF-8 encoding of the Unicode scalar value `c` without a temporary string. It requires
  `0 <= c <= 0x10FFFF`, `c` outside `0xD800..=0xDFFF` and `len(s) + 4 <= 2^40` (`verify/call_requires`).
  The result keeps `s` as its prefix, has length `len(s) + w` where `w` is 1, 2, 3 or 4 for `c` below
  `0x80`, `0x800`, `0x10000` or above, and its new bytes are the standard UTF-8 encoding of `c`. Rust
  writes `s.push(c)` with the `char` built unchecked after the requires check (checked, with a runtime
  failure, when checks are off); LLVM calls the same wrapper through the shim.
  Tests: [push](tests/spec/r6g8_2_push_char.pruv), [surrogate](tests/spec/r6g8_2_push_surrogate.pruv),
  [width](tests/spec/r6g8_2_push_width.pruv).
- R-6g8-2b **A `char` pushed as is.** The scalar argument `c` of `string_push_char` and `string_prepend_char`
  may also be a `char` value (a `chars()` binder, a `char` parameter or local, a char literal); its code point is
  the `c` of R-6g8-2, so the scalar-value requires holds by the type and only `len(s) + 4 <= 2^40` is left to
  prove. A `u8` argument must be proved ASCII (`c < 128`, `verify/call_requires`, R-6p-5e); an integer
  literal takes `i64`. Other types are `type/type_mismatch`; `string_push_str` takes text. The statement `x = string_push_char(move x, c)` on a
  local `x` with a `char` `c` is emitted by the Rust backend as hand `x.push(c);` in verified code (as LG1 MI,
  not with `--foreign-checks all`, a trusted function or cost mode, which keep the checking wrapper), and
  `x = string_prepend_char(move x, c)` is hand `x.insert(0, c);` under the same conditions (SD-LANG-13; field places
  in R-6g8-2c); other forms pass `(c as i64)` to the R-6g8-2 wrapper. Under the same conditions an `i64` scalar
  `c` is in place too (PERF-RS-1, 2026-12-04): verified code proved the scalar-value requires, so a literal is a
  char literal (`x.push('[')`) and another value is `x.push(unsafe { char::from_u32_unchecked(c as u32) })`
  (likewise `insert(0, ..)` and field places). LLVM widens the `char` code point
  to `i64` and uses the same encoder. Tests: [runtime](tests/runtime/sdl12_push_char.pruv), [wrapper kept under `--foreign-checks all`](tests/runtime/sdl12_push_char_all.pruv),
  [accept](tests/spec/r6g8_2b_char_arg.pruv), [width](tests/spec/r6g8_2b_char_len.pruv),
  [u8](tests/must_reject/sdl12_push_u8.pruv), [push_str](tests/must_reject/sdl12_push_char_text.pruv).
- R-6g8-2c **A `char` pushed into a field, prepended in place (SD-LANG-13, 2026-12-02).** The R-6g8-2b hand form
  also covers a field place and the prepend: `P.f = string_push_char(move P.f, c)` is `P.f.push(c);` and
  `x = string_prepend_char(move x, c)` / `P.f = string_prepend_char(move P.f, c)` is `x.insert(0, c);` /
  `P.f.insert(0, c);`, under the same conditions (verified code, a `char` `c`, the moved source is the assigned place;
  `--no-verify`, `--foreign-checks all`, a trusted function, cost mode and a boxed (recursive) field path keep the
  checking wrapper). Rust `String::insert(0, c)` gives the same string as the wrapper, the code point first, and the
  proof is the R-6g8-2 one (`len(s) + 4 <= 2^40`, the encoding at 0, `s` shifted by its width). A form whose result goes
  to another place (`let t = string_push_char(move s, 'x')`) keeps the wrapper with `(c as i64)`. LLVM is unchanged
  (the R-6g8-2b encoder). Tests: [accept](tests/spec/r6g8_2c_field_prepend.pruv),
  [runtime](tests/runtime/sdl13_push_char_field.pruv), [wrapper under `--foreign-checks all`](tests/spec/r6g8_2c_field_all.pruv),
  [wrapper under `--no-verify`](tests/spec/r6g8_2c_field_noverify.pruv), [wrapper with a trusted function](tests/spec/r6g8_2c_field_trusted.pruv),
  [wrapper on a boxed field path](tests/spec/r6g8_2c_field_boxed.pruv) (cost mode needs `--no-verify`, so the `--no-verify` test covers it),
  [field `u8`](tests/spec/r6g8_2c_field_u8.pruv), [field `u8`, must_reject](tests/must_reject/sdl13_push_field_u8.pruv).
- R-6g8-2d **Truncate a `String` (SD-LANG-16, gap 59).** `string_truncate(move s, m) -> String` keeps the first `m`
  bytes of `s` (catalog, no effect). It requires `0 <= m && m <= len(s) && is_char_boundary(s, m)`
  (`verify/call_requires`); the result has length `m` and the bytes `s[0..m]`. `is_char_boundary` also reads a `String`
  (code and contracts). `x = string_truncate(move x, m)` and `P.f = string_truncate(move P.f, m)` in verified code are
  hand `x.truncate(m as usize);` / `P.f.truncate(m as usize);` (the R-6g8-2c in-place rule: `--no-verify`,
  `--foreign-checks all`, a trusted function, cost mode and a boxed field path keep the checking wrapper, which panics
  like the requires). LLVM keeps the buffer and capacity and stores the new length after a boundary check. A missing
  `move` is `type/foreign_move`. Tests: [accept](tests/spec/r6g8_2d_truncate.pruv),
  [inside a char](tests/spec/r6g8_2d_truncate_boundary.pruv), [past the end](tests/spec/r6g8_2d_truncate_range.pruv),
  [runtime](tests/runtime/r6g8_2d_string_truncate.pruv), [runtime `--no-verify`](tests/runtime/r6g8_2d_string_truncate_nv.pruv),
  [missing move, must_reject](tests/must_reject/sdl16_truncate_no_move.pruv). `is_char_boundary(s, i)` of a `String` in
  code reads `s.as_str()` in Rust ([runtime](tests/runtime/r6g8_2d_boundary_string.pruv)), and the runtime check of a
  contract borrows it (`take s: String`, [runtime](tests/runtime/r6g8_2d_boundary_take.pruv)).
  The checking wrapper charges the contract budget for the prefix comparison of its ensures (`len(result)` bytes) and
  panics under `--no-verify` at a cut inside a char on both backends (SD-LANG-17,
  [budget](tests/runtime/sdl17_truncate_budget.pruv), [`--no-verify`](tests/runtime/sdl17_truncate_nv_reject.pruv)).
- R-6g8-3 **Static text locals.** An immutable `let x: str = "lit";` whose every read is a borrow (a `str`
  parameter of a catalog or user call, `len(x)`, `x[i]`, or the source of `subview` / `substr`) is emitted by
  the Rust backend as `let x: &'static str = "lit";`, as hand Rust
  writes it: no `String::from`, no heap copy. A local that is returned, stored, moved, reassigned or read any
  other way stays an owned `String`. Since R-6g9-3 such a local needs no `alloc` effect. Several bindings may
  share a name when they are in disjoint blocks and each is an immutable static text local initialized by a literal
  or a static text function call. A read after the branches is `type/unknown_name`.
  LG7-12 (LMAPXQ-G1, LMAPWZ-G2): the initialiser is judged recursively: a string literal (including `""`), an
  R-6g9-19 static text call, or a value `if` / exhaustive value `match` whose every result arm is one of these (guarded,
  `_`, slice and tuple arms included). Only the result arms are judged; conditions, scrutinees, guards and call arguments keep their
  own type and effect rules (a literal there still allocates). The selection needs no `alloc`: Rust binds
  `let tag: &'static str = if c { "a" } else { "bb" };` (or the `match`, an `else if` chain as hand Rust writes it),
  LLVM joins the chosen arm's read-only global `{ ptr, len }` with no copy and nothing freed. The verifier sees the
  chosen arm's bytes and length. Such a local that is returned, stored or moved keeps the owned rules (each literal arm
  is a `String` and needs `! alloc`), and `let mut word: ref str` assigned in arms stays `type/borrow_signature`
  (write `let word: str = match status { .. };`). Tests: [runtime](tests/runtime/r6g8_3_static_branch.pruv),
  [codegen](tests/spec/r6g8_3_static_branch_codegen.pruv); rejects [owned](tests/must_reject/r6g8_3_owned_branch_effect.pruv),
  [`let mut` view](tests/must_reject/r6g8_3_mut_ref_branch.pruv).
  Tests: [branch bindings](tests/spec/r6g8_3_branch_let.pruv),
  [out of scope](tests/must_reject/r6g8_3_branch_let_scope.pruv), [static](tests/spec/r6g8_3_static_str.pruv), [user call](tests/spec/r6g8_3_static_user.pruv),
  [no alloc](tests/spec/r6g8_3_static_effect.pruv), [owned](tests/spec/r6g9_3_owned_still_allocs.pruv).
- R-6g8-4 **Field moves out of a consuming match binder.** In a consuming match (R-6e-16: the scrutinee
  is an owned `let` local and no arm names it again), a binder whose payload type is a struct may give up
  one field with `let t = move b.f;`. As with G-R09-4 the move is a partial move (R-6g8-5): a later use of
  `b.f` or of `b` whole in that arm is `type/foreign_move` (a move on only some paths leaves it maybe moved),
  the other fields of `b` stay readable,
  `return move b.f` moves the field out too (GAPFIX-33: nothing of the arm runs after it), and a whole `move b` follows R-6e-12b. A binder of a match that is not consuming keeps the R-6e-16 rule. Rust emits the
  partial move `let t = b.f;` with no `Clone` and no `mem::take`, as hand Rust writes `Ok(doc) => doc.tape`;
  LLVM moves the field out of the payload slot and empties it, with no `@pruv_copy`.
  Tests: [field](tests/spec/r6g8_4_binder_field.pruv), [use after](tests/spec/r6g8_4_binder_after.pruv),
  [return](tests/spec/r6g8_4_binder_return.pruv), [named scrutinee](tests/spec/r6g8_4_binder_named.pruv),
  [branch](tests/spec/r6g8_4_binder_branch.pruv), [whole move](tests/spec/r6g8_4_binder_whole.pruv).
- R-6g8-5 **Partial moves (L-gaps M).** A consuming field move (G-R09-4: `let t = move s.f;` or the single
  `f(move s.f)` take argument, with no restore in the next statement; GAPFIX-33 (LMAPPLAN202-G1): or the single field
  move of a `return` value that the result owns: the value itself or a constructor argument (`Some(..)`, a struct or
  enum literal) down from it, `return Some(move h.name);`, when the value names `s` nowhere else; a move under a
  call argument, an index or an operator stays refused, [index](tests/must_reject/gapfix33_return_move_index.pruv)) may take from an immutable `let` local
  record as well as a `let mut` one, a `take` parameter or a consuming-match binder (GAPFIX-33: also the struct
  `Some(h)` binder of an owned option, a user call result or an owned local no arm names, which owns its record as in
  SD-LANG-11; hand Rust `Some(h) => Some(h.name)`), as Rust's partial move
  `let t = s.f;`. It moves only the path `s.f`, not `s`: afterwards a read or move of `s.f` (or a path under
  it), and any use of `s` whole (a read argument, `inout s`, `move s`, `return s`), is
  `type/foreign_move` "use after move"; a proof clause is checked after its calls are expanded, so it conflicts
  only where it reads the moved path; reads, moves and writes of the other fields (`s.n`, `s.g`, `s.f2.h` when
  `f2` is not `f`) stay legal. Assigning `s.f` (or `s` whole) revives it; for an immutable `let` source that assignment is `type/immutable`. A field moved on only some paths is
  maybe moved after the join ("binding may have been moved"); a field of an outer record moved in a loop body
  and not reassigned by the end of every path of the body and before every `continue` (labeled too) is
  `type/foreign_loop_move`. `s.g[i] = v` needs only `s.g`. A match binder's moved fields end with its arm. Moves from `inout` and
  plain parameters keep their errors. Rust emits `::std::mem::take(&mut s.f)` and declares an immutable source
  `let mut s` (a match binder keeps the real move `let t = b.f;`); LLVM moves the field out and empties its slot,
  and the scope-end drop of `s` frees the other fields once (the emptied slot frees nothing).
  In a consuming `match p.switched` on an owned `Option<R>` field, `Some(change)` can move the record
  with `move change` even when the arm also reads or moves a sibling such as `p.account`. LLVM empties
  the payload in the matched field's storage. The matched path stays consumed in both arms.
  A live view of the owner across that move is a `type/borrow_conflict`.
  Tests: [sibling move and allocation balance](tests/runtime/gapfix33_rt_return_move.pruv),
  [reuse of the matched field](tests/must_reject/gapfixe2_partial_reuse.pruv),
  [live alias](tests/must_reject/gapfixe2_partial_alias.pruv).
  GAPFIX-33 tests: [runtime](tests/runtime/gapfix33_rt_return_move.pruv) (both backends, allocation balance),
  [read parameter](tests/must_reject/gapfix33_return_move_read_param.pruv),
  [root named twice](tests/must_reject/gapfix33_return_move_named_twice.pruv),
  [Some binder used after](tests/must_reject/gapfix33_some_binder_use_after.pruv).
  Tests: [accept](tests/spec/r6g8_5_partial_move.pruv) (runtime on both backends, allocation balance),
  [whole after](tests/spec/r6g8_5_whole_after.pruv), [field after](tests/spec/r6g8_5_field_after.pruv),
  [maybe](tests/spec/r6g8_5_maybe.pruv), [read whole](tests/spec/r6g8_5_read_whole.pruv),
  [loop](tests/spec/r6g8_5_loop.pruv), [continue](tests/spec/r6g8_5_continue.pruv),
  [labeled continue](tests/spec/r6g8_5_labeled_continue.pruv), [inout whole](tests/spec/r6g8_5_inout_whole.pruv),
  [immutable restore](tests/spec/r6g8_5_immutable_restore.pruv), [proof clause field](tests/spec/r6g8_5_proof_field.pruv),
  [binder again](tests/spec/r6g8_5_binder_again.pruv) (runtime on both backends).

## 6g9. Borrows past one call (B bundle)

- R-6g9-1 **LLVM views.** On the LLVM backend a value of type `ref [u8]` or `ref str` is a `{ ptr, i64 }` view
  (data, length). Ownership is decided by type before expression shape: a view is never owned, whatever produced
  it (a place, `subview`, a call of a `from` function, a string literal), so it is never freed and never copied.
  A `ref` local is a stack slot holding the pair (no capacity word); a read `[u8]` / `str` argument is passed as
  today (`ptr` + length); a `-> ref [u8] from(..)` / `-> ref str from(..)` result is returned by value as
  `{ ptr, i64 }` (no `%out`), and the data pointer of a read `from` parameter is not `nocapture`. A view of a
  resizable `inout` buffer (one a `from` result borrows) is the slot's data and length read after the callee's last
  write; that buffer is scratch storage, so `buf = resize(buf, n, v)` may also shrink it (`0 <= n`). A
  fixed-length `inout` array is viewed through its data pointer and length directly. An enum payload owns its
  value, so a view there is `type/array_alias`. In a function with a `ref` local no builtin or nested call takes
  an array (local or struct field) at its last use: `copy`, `truncate`, `str_from_utf8` and `resize` of an array a
  live view reads stay copies, and no view is passed to the host ABI. A string literal in a view position is the read-only
  global. Borrowing structs lower under R-6g9-2.
  Tests: [view result](tests/spec/r6g9_1_view_result.pruv), [inout source](tests/spec/r6g9_1_inout_source.pruv),
  [copy beside a view](tests/spec/r6g9_1_view_copy.pruv), [truncate](tests/spec/r6g9_1_view_truncate.pruv),
  [str_from_utf8 in a branch](tests/spec/r6g9_1_view_utf8_branch.pruv),
  [nested resize](tests/spec/r6g9_1_view_nested_resize.pruv), [field copy](tests/spec/r6g9_1_view_field_copy.pruv),
  [shrink then regrow](tests/spec/r6g9_1_view_shrink_regrow.pruv),
  [literal](tests/spec/r6g9_1_literal.pruv), [subview local](tests/spec/r6g_11_local_view.pruv),
  [two sources](tests/spec/r6g_11_two_sources.pruv), [copy then reuse](tests/spec/r6g_11_copy_owned.pruv);
  rejects [enum payload](tests/spec/r6g9_1_enum_payload.pruv).
- R-6g9-2 **LLVM borrowing structs.** On the LLVM backend a borrowing struct is an extended aggregate whose `ref`
  field is the `{ ptr, i64 }` view inline, not the owned `{ ptr, i64, i64 }` field form:
  `struct Doc { src: ref [u8], tape: [i64], n: i64 }` is `{ { ptr, i64 }, { ptr, i64, i64 }, i64 }`, the size and
  field order of Rust's `Doc<'a>` (`&'a [u8]`, `Vec<i64>`, `i64`). Every reader of a buffer field that needs only
  its data and length loads the first two words, which a `ref` field and an owned field share. Ownership is decided
  by type: a constructor evaluates a `ref` field in a borrowing position (a place, `subview` or `from` result is
  stored as its pair, never copied), the drop helper skips `ref` fields, the clone helper copies their pair, and
  the last-use field move of `copy(d.f)` never applies to a `ref` field. Like any extended aggregate the struct is
  read through a `ptr` parameter and returned through `ptr %out`; the data pointer of a read `from` parameter is
  not `nocapture`, since the result's `ref` field holds it. A borrowing struct may carry an `invariant`, on both
  backends, and the invariant may mention `ref` fields. Moving one owned field out of a `let mut` borrowing struct
  (R-6g9-6, `let t = move p.tape;`) consumes the struct like an owned one; its remainder drop skips the `ref`
  fields as above.
  Tests: [document](tests/spec/r6g9_2_doc.pruv), [invariant](tests/spec/r6g9_2_doc_invariant.pruv),
  [forwarded](tests/spec/r6g9_2_forward.pruv), [empty `ref` field](tests/spec/r6g9_3_empty_field.pruv),
  [copy of a borrowed source](tests/spec/r6g9_2_copy_source.pruv), [contract constructor](tests/spec/r6g9_2_contract_ctor.pruv);
  a borrowing struct as an enum payload is R-6g9-17.
- R-6g9-3 **Static views need no `alloc`.** An R-6g8-3 static text local is the literal's read-only global (Rust
  `let x: &'static str = "lit";`, LLVM the global with no copy, also in a recursive or metered function), so it
  needs no `alloc` effect: `effect/missing_effect` no longer fires for it. A literal in any owned position still
  allocates (R-6g-12 unchanged), so a returned, stored or moved text local keeps `! alloc`. The empty array
  literal `[]` in a `ref [T]` position (a `ref` let, the result of a `from` function, a `ref` field,
  or the byte view input of `str_from_utf8_view`) is a static
  empty view with no provenance: it allocates nothing, is never freed, and Rust writes it as hand Rust does,
  `&[]` (`return &[];` in `text_of`). `[]` anywhere else (a call argument, a string operand, a `ref str`) is
  `type/type_mismatch`. A quantifier binder that contract expansion inlines does not hide a local of the same name.
  Tests: [static local](tests/spec/r6g9_3_static_local.pruv), [empty view](tests/spec/r6g9_3_empty_view.pruv),
  [`ref` field](tests/spec/r6g9_3_empty_field.pruv), [quantifier binder](tests/spec/r6g9_3_quant_shadow.pruv),
  [no alloc](tests/spec/r6g8_3_static_effect.pruv); rejects
  [owned still allocates](tests/spec/r6g9_3_owned_still_allocs.pruv), [`[]` owned](tests/spec/r6g9_3_empty_owned.pruv),
  [call argument](tests/spec/r6g9_3_empty_call_arg.pruv), [string operand](tests/spec/r6g9_3_empty_string_eq.pruv),
  [`ref str`](tests/spec/r6g9_3_empty_ref_str.pruv).
- A local fixed table can hold a nongeneric enum whose variants have no payloads.
  Indexing returns the enum value at the selected position and requires the ordinary
  fixed-array bounds proof. [Runtime and proof](tests/spec/lang39_replace.pruv).
- R-6g9-3a **Empty fixed tables (LG-REC-OUT LMAPCB-G1, 2026-12-04).** `[]` given an expected type `[T; 0]` (a `let`
  with that annotation, a `[T; 0]` field or result) is the empty array literal, as hand Rust writes
  `let names: [&str; 0] = [];`, so a generated `[str; N]` table also works when the source table is empty. It is
  typed like any array literal of that type; a loop over it runs no body. `[]` elsewhere keeps R-6g9-3, including a
  call argument for a `[T; 0]` parameter (bind it with a `let` first) and any position inside a contract (where a
  fixed array field of a literal must stay a place).
  Tests: [empty table](tests/spec/r6g9_3a_empty_table.pruv); reject [`[str; 1]`](tests/spec/r6g9_3a_nonempty_table.pruv),
  [contract](tests/spec/r6g9_3a_contract_literal.pruv).
- R-6g9-4 **Path liveness.** A borrow (a `ref` local or a borrowing-struct local) is live at a statement iff
  some control-flow path from that statement reaches a mention of the borrow before its `let` is reached again.
  Paths follow the statements: an `if` goes to either branch, a `match` to any arm, a loop head to its body or
  past the loop, the end of a loop body back to the head, and a `return` ends the path. The R-6g-11
  exclusivity rule applies at every statement where the borrow is live, so a view whose last use is inside one
  branch of an `if` frees its roots for the rest of that branch and for the other branch, as in hand Rust (NLL),
  while a view used anywhere in a loop body after its `let` outside the loop stays live, through the back edge, on
  the paths of the body that can reach that use (a path that leaves by `return` frees it). Only statements
  reachable from the function entry are checked: a statement after a `return` in the same block is not, as rustc
  does not borrow-check unreachable code. At a borrow `let` itself, a `move` of a root of the new borrow's own
  provenance (`Doc { src: x, scratch: move x }`) is `type/borrow_conflict`. This replaces the earlier block rule ("a loop or `if` that mentions it counts whole"); it
  accepts strictly more programs, and every R-6g-11 reject test still rejects with the same diagnostic.
  P10 (G-B4-Q1): a store of an integer, `bool` or `char` value (`a[i] = v;`, `s.f = v;`, `s.f[i] = v;`) evaluates its
  index and then its value into locals before it writes the target, so those operands are a point of their own
  before the write: a view whose last read is in them is dead at the write (`b[0] = m[0] + 1;` with `m` a view of
  `b`, hand Rust under NLL). A view read again after the store stays `type/borrow_conflict`. Tests:
  [last read in the store](tests/spec/p10_last_read_store.pruv), [read after](tests/spec/p10_last_read_live.pruv).
  The statement graph has one join point per `if` and `match`, so each block has at most one exit; the provenance
  and scope maps are shared across blocks and restored by an undo log, not copied. Liveness is a backward
  gen/kill over bit sets (one bit per borrow) computed by reverse-order sweeps until no set changes (at most loop depth
  + 2 sweeps), and uses meet per-root masks of the shared and exclusive borrows, so the cost is
  O((d+2)·S·B/64 + M·B/64 + Σ|provenance|) for S statements, loop depth d, B borrows and M root mentions
  (pruv-internal/notes/docs/B_BUNDLE_SPEC.md §4.3).
  Tests: [dies in if](tests/spec/r6g9_4_dies_in_if.pruv), [loop still live](tests/spec/r6g9_4_loop_still_live.pruv),
  [nested loops](tests/spec/r6g9_4_nested_loops.pruv), [outer loop live](tests/spec/r6g9_4_nested_outer_live.pruv),
  [many views](tests/spec/r6g9_4_many_views.pruv), [after return](tests/spec/r6g9_4_after_return.pruv),
  [move in own init](tests/spec/r6g9_4_move_in_own_init.pruv),
  [move after return](tests/spec/r6g9_4_move_after_return.pruv); cost: tests/view_liveness_cost.py.
- R-6g9-5 **Place bindings.** `let d = inout P;` with P ::= `x` | `P.f` | `P[i]` | `if c { P } else { P }` makes
  `d` an alias of the place P chooses at the binding (Rust `let d = &mut P;`); the index and the condition are
  evaluated once, there. The root `x` is a `let mut` local or an `inout` parameter, both arms of an `if` have the
  same root and type, and an element place indexes an `[i64]` or `[bool]` array; anything else (a call, `subview`,
  a map lookup, another element type) is `type/place_binding`. `d` behaves like an `inout` parameter of the
  enclosing scope: reads see the place, writes change it, `inout d` passes it on. A place binding is an exclusive
  borrow of its root folded into the R-6g9-4 liveness pass (one bit per binding): while it is live, any mention of
  a path overlapping its footprint, contract clauses included, is `type/borrow_conflict`, reported at the
  statement that holds the mention (a second place binding over an overlapping footprint is such a mention).
  A place binding of non-copy type that is returned, stored or moved is `type/borrow_escape`; `let mut d = inout P`
  is `type/borrow_signature`. Verification copies P into `d` at the binding (proving `verify/index_oob` for an
  element under the arm's condition) and writes `d` back to the root after the last statement of the binding's
  block that mentions `d`, and at every `return` while it is live; a loop that uses `d` keeps it live to the loop
  exit, so there is no write-back on the back edge. This is exact because nothing can observe the root while `d`
  is live. Struct invariants are checked where they are for owned structs: an `inout` parameter's invariant at
  function exit (`verify/struct_invariant`), a local's not in mid-body, as for a field assignment (this departs
  from pruv-internal/notes/docs/B_BUNDLE_SPEC.md §5.2, which asked for a separate check at every write-back). The checker cost is the
  R-6g9-4 bound with B counting place bindings too, so O(statements x roots) per function; verification adds one
  copy-in and one write-back per binding exit. LLVM lowers a whole-array place (`let d = inout b;` of a local or
  `let d = inout s.a;` of a buffer field) to the place's own `{ data, len, cap }` storage, so a resize through `d`
  resizes the place (P10, G-B5-R10; `String`/`Vec` places and external types need the Rust backend).
  Tests: [whole array](tests/spec/p10_place_array.pruv), [if field](tests/spec/r6g9_5_if_field.pruv), [index bump](tests/spec/r6g9_5_index_bump.pruv),
  [vector element](tests/spec/r6g9_5_vec_elem.pruv), [loop region](tests/spec/r6g9_5_loop_region.pruv);
  rejects [two roots](tests/spec/r6g9_5_two_roots.pruv), [root read](tests/spec/r6g9_5_root_read.pruv),
  [contract mention](tests/spec/r6g9_5_contract_mention.pruv), [escape](tests/spec/r6g9_5_escape.pruv),
  [root invariant](tests/spec/r6g9_5_root_invariant.pruv).
- R-6g9-6 **Mutable borrowing structs.** A borrowing struct (R-6g-11) may be the type of a `let mut` local or of an
  `inout` parameter (Rust `let mut u = Units { .. }` and `fn next(u: &mut Units<'_>)`, the jstr cursor and the hand
  JSON `Parser { input, pos, tape }`). Owned fields are assigned, pushed to and passed `inout` as in an owned
  struct; a `ref` field (or a borrowing-struct field) is assigned from a view (`u.raw = subview(x, ..)`).
  - *Provenance.* A `let mut` borrowing local holds the provenance of its initializer, and an `inout` parameter `u`
    holds `{u}` (shared), for its whole scope. A whole assignment `u = e`, and an assignment to a `ref` or
    borrowing-struct field of `u`, must give a provenance that is a subset of what `u` holds (a root exclusive in
    `e` must be exclusive in `u`); anything else is `type/borrow_escape`. This departs from
    pruv-internal/notes/docs/B_BUNDLE_SPEC.md §4.1, which grew the held set by union at each assignment: the union is not sound for a
    view copied out of `u` (`let r = u.raw;`) before a later assignment in a loop, because `r` would keep the old
    set, and the subset rule needs no fixed point, so the R-6g9-4 pass stays one pass. To hold data from another
    source, bind a new borrowing local.
  - *Liveness.* A whole assignment `u = e` to a `let mut` borrowing local ends the old borrow, as a `let` does
    (R-6g9-4 kill of `u`'s bit; the target is not a use of the borrow). A source may therefore be written between
    the last use of the old value and the assignment, and after the last use of the new value. A view copied out of
    `u` before the assignment keeps its own bit and stays live to its own last use. A whole assignment while a view
    of an owned field of `u` is live (`let t = subview(u.tape, ..)`) is `type/borrow_conflict`, as for owned
    structs. A value that moves a root it borrows (`p = Parser { input: subview(x, 1, 3), tape: move x, .. }`) is
    `type/borrow_conflict`, as for a `let`. A place binding of an owned field (`let d = inout u.pos;`) uses `u`, so
    `u`'s borrow is live before it. The cost is the R-6g9-4 bound: one extra kill bit per assignment.
  - *Limits.* A whole assignment of an `inout` borrowing-struct parameter follows R-6g-13 (its views must come from
    data that outlives the caller's borrow, else `type/borrow_escape`);
    `from(u)` naming an `inout` borrowing struct is `type/borrow_signature` (the result would outlive the `&mut`
    reborrow; no hand form needs it); a place binding (R-6g9-5) whose place has a borrowed type (`let d = inout u;`,
    `let d = inout u.raw;`) is `type/place_binding`, while a place binding of an owned field (`let d = inout u.pos;`)
    is allowed. A `ref` field is a shared view even in a mutable struct: storing to its elements is
    `type/immutable`, passing it `inout` (to a function or a growing builtin) is `type/inout_argument`, and moving it
    out is `type/array_alias`. `let mut` of a `ref` view stays `type/borrow_signature`. A field moved out of a borrowing struct
    follows R-6e-16 like an owned struct (docs/L3_RESTRUCTURE_SPEC.md G-B2-L1).
  - *Code.* Rust: an `inout` parameter is `&mut Units<'_>`, a local `let mut u: Units = ..` and a reassignment
    `u = Units { .. };`, with no `clone` or `to_vec`; a `ref` field store is a plain slice assignment
    (`u.raw = &u.raw[1..];`). LLVM: the struct is the R-6g9-2 aggregate, an `inout` parameter a pointer to it, as
    for owned structs; a `ref` field store writes the view pair, and no view is dropped on reassignment.
  - Tests: [jstr cursor](tests/spec/r6g9_6_cursor.pruv), [parser with owned tape](tests/spec/r6g9_6_parser.pruv),
    [owned-field view then rebuild](tests/spec/r6g9_6_owned_view.pruv),
    [copied view outlives rebuild](tests/spec/r6g9_6_derived_view.pruv),
    [rebuild in a loop](tests/spec/r6g9_6_loop_rebind.pruv), [owned-field place](tests/spec/r6g9_6_place_field.pruv),
    [replace a ref field](tests/spec/r6g9_6_ref_assign.pruv), [move an owned field](tests/spec/r6g9_6_move_owned.pruv);
    rejects [store a foreign view](tests/spec/r6g9_6_store_foreign.pruv),
    [rebuild from another source](tests/spec/r6g9_6_rebind_foreign.pruv),
    [owned-field view live](tests/spec/r6g9_6_owned_view_conflict.pruv),
    [copied view live](tests/spec/r6g9_6_derived_view_write.pruv), [from inout](tests/spec/r6g9_6_from_inout.pruv),
    [whole place](tests/spec/r6g9_6_place_whole.pruv), [ref-field place](tests/spec/r6g9_6_ref_place.pruv),
    [ref field passed inout](tests/spec/r6g9_6_ref_inout.pruv), [ref field moved](tests/spec/r6g9_6_move_ref.pruv),
    [rebuild moves a borrowed root](tests/spec/r6g9_6_rebind_move.pruv),
    [write before an owned-field place](tests/spec/r6g9_6_place_root_live.pruv),
    [rebuild after an earlier error](tests/spec/r6g9_6_rebind_after_error.pruv).
- R-6g9-7 **Typed views and field lending.** `ref [i64]` and `ref [bool]` are views like `ref [u8]` (R-6g9-1): a
  `let` local, a `from` result, a `ref` field, a `subview` of an `[i64]` / `[bool]` buffer, and the static empty view
  `[]` (R-6g9-3). The UTF-8 and string-literal forms stay `ref [u8]` / `ref str` only. A `from` entry may also be a
  field path `p.f` or `p.f.g` (the hand JSON tape access `fn record<'a>(doc: &'a Document<'_>, id: i64) -> &'a [i64]`
  returning `&doc.tape[a..b]`).
  - *Signature.* `p` is a read parameter of struct type (owned or borrowing); every step names a field, every step
    but the last is an owned struct field (not a `ref` field and not a borrowing-struct field), and the last field
    is an owned buffer (`[u8]`, `[i64]`, `[bool]`, `str`). Anything else, an `inout` or `take` parameter, a
    repeated entry, or both `p` and a path of `p` in one list, is `type/borrow_signature`. A `ref` field is named
    through its struct (`from(doc)`), since the struct only borrows it.
  - *Provenance.* In the callee a view of the owned field path `p.f` holds the roots `{p, p.f}`; `from(p.f)` permits
    exactly those, so returning a view of another owned field is `type/borrow_escape`, and `from(p)` still does not
    permit a view of an owned field of `p` (R-6g-11). At a call the argument for `p` must be a place; the result
    borrows its root variable, shared, plus the matching field path when that root is itself a read struct parameter
    (so a lending function can forward another). Rust borrows all of `&doc`, so writing, assigning or moving any part
    of the root, or a buffer that a borrowing root itself borrows (`&'a Document<'_>` keeps those borrows alive),
    while the view is live (R-6g9-4) is `type/borrow_conflict`; after the last use it is allowed.
  - *Code.* Rust: the named parameter is `doc: &'a Document<'_>` (borrowing struct) or `b: &'a Batch` (owned
    struct), the result `&'a [i64]`, locals `&[i64]` / `&[bool]`, with no `clone` or `to_vec`. LLVM: the parameter
    is the struct pointer (`nocapture` as for `from(p)`), and a view of an owned `{ ptr, i64, i64 }` field is the
    `{ ptr, i64 }` pair of its data pointer and range; element widths follow the element type.
  - Tests: [tape record and bool window](tests/spec/r6g9_7_record.pruv),
    [forward, nested owned field, empty view](tests/spec/r6g9_7_forward.pruv);
    rejects [write while lent](tests/spec/r6g9_7_lend_then_write.pruv),
    [move while lent](tests/spec/r6g9_7_lend_then_move.pruv), [another field](tests/spec/r6g9_7_other_field.pruv),
    [path to a scalar](tests/spec/r6g9_7_bad_path.pruv), [path to a ref field](tests/spec/r6g9_7_ref_path.pruv),
    [inout parameter](tests/spec/r6g9_7_inout_param.pruv), [write the document's source](tests/spec/r6g9_7_source_write.pruv),
    [store into the lender](tests/spec/r6g9_7_store_self.pruv), [a borrowed ref field](tests/spec/r6g9_7_other_ref.pruv),
    [nested record's source](tests/spec/r6g9_7_nested_source.pruv), [an owned Vec](tests/spec/r6g9_7_vec_view.pruv).
- R-6g9-8 **View payloads.** A *view wrapper* is `Option<V>` or `Result<V>` (= `Result<V, i64>`) whose first type
  argument is directly a view `V` (`ref [u8]`, `ref [i64]`, `ref [bool]`, `ref str`; not a borrowing struct). It is
  allowed as a `from` function result, as the type of an immutable `let`, and as the first type argument of
  `Some` / `None` / `Ok` / `Err` (the hand tape access `fn value<'a>(doc: &'a Document<'_>, id: i64) ->
  Result<&'a [i64], i64>`).
  - *Signature.* A non-generic internal function or root Rust host entry may take a read-only `Option<ref str>` parameter by value.
    A host entry with this parameter has no inout arguments. Its LLVM binding passes presence, byte pointer and
    length, with the usual length and UTF-8 checks. None ignores the pointer and length.
    Its `Some` binder borrows the caller's text for the call. The parameter cannot be a source in a `from` list.
    A non-generic Rust host entry without inout parameters also accepts `Option<ref R>` for a supported
    storage-owning plain record R. Match it by reference. The Rust argument is `Option<&R>` and LLVM
    reads the usual optional record mirror. This entry is callable only from the host.
    See [optional record reads](tests/spec/lang56.pruv).
    A wrapper in another parameter position, or anywhere else (`let mut`, field, nested in another type, a typed error
    `Result<V, E>`, a `Vec` or user generic argument, a host boundary outside this input case and R-6f-7, or a foreign boundary) is `type/borrow_signature`.
  - *Provenance.* A wrapper is a borrow local like a view (R-6g9-4: its own liveness bit). `Some::<V>(e)` /
    `Ok::<V>(e)` take the provenance of the view `e`; `None` / `Err` borrow nothing; a `from` call that yields a
    wrapper borrows its arguments as a view result does (R-6g9-7). Returning a wrapper whose payload is not covered
    by the `from` list is `type/borrow_escape`. A `match` on a wrapper (and `?`, which is a `match`) does not
    consume it: the `Some` / `Ok` binder is a view with the scrutinee's provenance and its own liveness, so writing
    the source while the wrapper or the binder is live is `type/borrow_conflict`.
    A string selection passed directly to a view constructor would own a temporary. Bind the selection
    to a view local first ([temporary payload](tests/spec/lang55_selection.pruv)).
  - *Proof.* The payload uses the copy model of a view: `Some` / `Ok` wrap the view value, `some_val` / `ok_val`
    and the binder give it back with the view's well-formedness. The accessors stay contract-only.
  - *Code.* Rust: `Option<&'a [T]>` / `Result<&'a [T], i64>` with the result lifetime on the payload, locals
    `Option<&[T]>` / `Result<&[T], i64>`, no `clone` or `to_vec`. LLVM: `{ i1, { ptr, i64 } }` /
    `{ i1, { ptr, i64 }, i64 }` returned by value on both backends; the wrapper is never owned or dropped.
  - Tests: [tape value, forward, `?`, `ref [u8]` / `ref str` payloads](tests/spec/r6g9_8_value.pruv);
    rejects [escaping payload](tests/spec/r6g9_8_payload_escape.pruv),
    [payload of a local](tests/spec/r6g9_8_payload_local.pruv),
    [write while live](tests/spec/r6g9_8_write_while_live.pruv),
    [write while the binder is live](tests/spec/r6g9_8_binder_live.pruv),
    [`let mut`](tests/spec/r6g9_8_let_mut.pruv), [parameter](tests/spec/r6g9_8_param.pruv),
    [field](tests/spec/r6g9_8_field.pruv), [typed error](tests/spec/r6g9_8_typed_err.pruv),
    [nested](tests/spec/r6g9_8_nested.pruv), [inside a generic function](tests/spec/r6g9_8_generic.pruv).
- R-6g9-10 **Local lists of `str` views (4.4b-NV).** `let mut parts: Vec<ref str> = vec_new::<ref str>();` declares a
  list of borrowed `str` views local to its function (hand `let mut parts: Vec<&str> = Vec::new();`).
  - *Operations.* Only `vec_push::<ref str>(inout parts, v)`, `vec_get::<ref str>(parts, i)` (a `ref str` view),
    `vec_sort_by::<ref str>(inout parts, cmp)`, `vec_sort_by_key::<ref str>(inout parts, key)` (R-6z2-5),
    `vec_clear::<ref str>(inout parts)`, `vec_reserve::<ref str>(inout parts, n)`, `vec_pop::<ref str>(inout parts)` (R-6g9-11), `len(parts)`, `vec_join::<ref str>(parts, sep)` (R-6g9-16) and, in contracts only, `vec_views_len::<ref str>(parts, k)` (R-6g9-13), with the
    usual bounds and length obligations of those calls; the `inout` operations need a `let mut` list (`type/immutable`). Except for the cases below and R-6g9-10b, any other use of the list (an argument, a result, a `move`, a copy,
    a field, an assignment to it) is `type/borrow_escape`; another `vec_*` call, an operation without the
    `::<ref str>` type argument, a list initialised other than by `vec_new::<ref str>()`, a list named like a
    parameter or bound twice, and a list in a generic function are `type/borrow_signature`. `Vec<ref [u8]>` and `vec_pop` are R-6g9-11. Iteration with `for` over a list remains unsupported. A record field containing `Vec<ref [u16]>` is outside these local-list rules.
  - *Parameters and results.* A non-generic internal function without a result loan
    can read a `Vec<ref str>` argument as `&[&str]`. Pass a named text view list to this parameter.
    A Rust host entry can return `Vec<ref str> from(s, ids)` with `return move parts;` for a local
    text view list. Each pushed view must come from the declared sources or static storage.
    The caller owns the outer vector and borrows the text. The LLVM binding converts the descriptors
    to Rust references and frees only the descriptor buffer. Such entries cannot be called internally.
    See [list arguments and results](tests/spec/lang56.pruv).
  - *Values.* `v` is any `str` view argument (R-6g9-1): a `str` parameter or local, a field, a `subview`, a view
    local, a `from` call result, a string literal (static). An owned `str` local or field is borrowed, not moved.
  - *Provenance.* The list is a borrow local (R-6g9-4) whose provenance is the union of every pushed value's
    provenance, computed to a fixed point over the function. Each root must be a parameter or a local declared before
    the list in the same or an enclosing block (the list is dropped after it); a push of a view of anything else is
    `type/borrow_escape`. Writing a root while the list is live is `type/borrow_conflict`; a `vec_get` view has the
    list's provenance and its own liveness.
  - *Proof.* The list is modelled as a `Vec<String>` written in place: a push appends the view's bytes and a
    clear empties it, so `len(parts)` and the bytes of `vec_get(parts, k)` are known (a source cannot change while
    the list is live).
  - *Code.* Rust: `Vec<&str>`, `parts.push(v)` (`&s` for an owned local), `*parts.get_unchecked(i as usize)` when the
    bound is proven (verified build; `parts.push(v)` then has no length check; LG7-B4, R-6g9-11), `parts.len()`, `parts.clear()`, `parts.reserve(n)`; no `String` is made. LLVM (L-gaps 3): a native vector of
    `(ptr, len, 0)` views (capacity 0, so dropping the list frees only its buffer), with the same bound checks;
    the output and allocation balance match the Rust backend. An owned `Vec<String>` on LLVM is a native vector of
    owned Strings (R-6e-31f, SD-LANG-32); only a trusted Rust `Vec<String>` result stays `codegen/unsupported_type`.
  - Tests: [split at '/', read back](tests/spec/r6g9_10_view_list.pruv), [value sources](tests/spec/r6g9_10_sources.pruv);
    rejects [local declared after the list](tests/spec/r6g9_10_late_local.pruv),
    [list leaves its operations](tests/spec/r6g9_10_leaves_ops.pruv),
    [write while live](tests/spec/r6g9_10_write_while_live.pruv), [missing `ref` type argument](tests/spec/r6g9_10_owned_targ.pruv),
    [generic function](tests/spec/r6g9_10_generic.pruv), [other operation](tests/spec/r6g9_10_other_op.pruv),
    [LLVM trusted `Vec<String>` result](tests/spec/r6g9_10_llvm.pruv), [length after a push](tests/spec/r6g9_10_len_after_push.pruv).
- R-6g9-10a **Local lists of record references.** In a non-generic function a local
  `let mut rows: Vec<ref R> = vec_new::<ref R>();` borrows elements of `Vec<R>` or `VecDeque<R>` for a non-generic,
  non-borrowing record R. The source in `vec_push::<ref R>(inout rows, vec_get::<R>(source, i))`
  is a read parameter or a field path rooted in one. The list never escapes. Its roots are the
  union of the sources, as in R-6g9-10. Read an element with
  `let row: ref R = vec_get::<ref R>(rows, i);`. Other operations are `len`, `vec_reserve` and
  the two stable sorts of R-6z2-5. Proofs use whole logical records. Rust stores shared references
  and LLVM stores non-owning pointers into stable buffers. Dropping the list frees only its slots.
  [Runtime examples](tests/runtime/ref_sort.pruv), [escape](tests/must_reject/ref_sort_element.pruv),
  [mutable source](tests/must_reject/ref_sort_mutable.pruv).
- R-6g9-10b **One inout list of text views.** A non-generic Pruv function returning unit may declare one
  `inout out: Vec<ref str>`. Its mandatory `from(s)` after `-> ()` names exactly one direct read `str` parameter.
  For example, `fn tokens(s: str, inout out: Vec<ref str>) -> () from(s) ! alloc` becomes
  `fn tokens<'a>(s: &'a str, out: &mut Vec<&'a str>)`. Only the elements share the source lifetime.
  - Call as `tokens(text, inout parts)` with a mutable local text-view list or another such parameter. The
    caller keeps its list and may read, modify or forward it under R-6g9-10. Its roots grow by the roots of
    `text` (even after a clear), with the same declaration-order, fixed-point and liveness rules as a push.
    Writing a root while a list or a derived view is live is `type/borrow_conflict`.
    A string selected by value with `if` or `match` is a temporary (`type/borrow_escape`). Bind the
    selection to a `ref str` local first to borrow the selected view.
  - The callee has the R-6g9-10 operations. New views must derive solely from `s` or static literals, including
    through helpers. Existing elements are readable but do not establish that their source is `s`. An unrelated
    source, a temporary that would not outlive the list, or a list escaping its operations is rejected
    (`type/borrow_escape` for unlisted roots or escaping uses, `type/borrow_signature` for unsupported origins
    or signatures, including list results and fields). An owned vector or byte-view list cannot substitute.
  - Proof uses the same in-place `Vec<String>` model. An `ensures` can expose `len(out)`, element lengths and
    bytes such as `out[0][0]` to the caller. LLVM uses the local view-list layout internally. A public host
    entry with this parameter requires Rust source output (no C or LLVM host ABI).
  - Tests: [split and prove bytes](tests/spec/r6g9_10b_tokens.pruv), [missing source](tests/spec/r6g9_10b_missing.pruv),
    [temporary](tests/spec/r6g9_10b_temporary.pruv), [append without scanning](tests/spec/r6g9_10b_append.pruv),
    [wrong source](tests/must_reject/vl_source.pruv), [live root](tests/must_reject/vl_conflict.pruv),
    [result](tests/must_reject/vl_result.pruv), [field](tests/must_reject/vl_store.pruv).
- R-6g9-11 **Lists of `[u8]` views and `vec_pop` (L-gaps 4).** `let mut parts: Vec<ref [u8]> = vec_new::<ref [u8]>();`
  is the R-6g9-10 list with `[u8]` views (hand `Vec<&[u8]>`): the same operations, values (any `[u8]` view argument,
  an owned `[u8]` local is borrowed, `[]` is the static empty view), provenance, liveness and code rules. Every
  `vec_*` operation's type argument must name the list's own element (`vec_push::<ref str>` on a `Vec<ref [u8]>`, or a
  `Vec<ref [u8]>` initialised by `vec_new::<ref str>()`, is `type/borrow_signature`). The proof model is the same
  `Vec<String>` of bytes (no UTF-8 fact is used). `vec_pop::<ref T>(inout parts)` on either list drops the last view
  and has result `unit` (a program's own `vec_pop` function keeps the name); it requires `len(parts) >= 1` (`verify/call_requires`), and after it `len(parts)` is one
  less. Code: Rust `{ parts.pop(); }` (with `--no-verify`, a failed pop panics with the requires message); LLVM
  stores the length less one. The run-time check of each of these view-list operations (`vec_push` `len < 2^40`, `vec_get` bounds,
  `vec_pop` `len(parts) >= 1`, `vec_join` total `<= 2^40`, `vec_reserve` `0 <= n && n <= 2^40`) is emitted on both
  backends exactly when the build is unverified; `--foreign-checks` and `trusted rust fn` declarations do not change
  them (LG7-B4, 4.4o-VP, LG12-RS in L-gaps 13: verified code proves the reserve bound, `verify/call_requires`
  otherwise). LLVM frees live buffers before a failed pop.
  - Tests: [`[u8]` pieces with `..` popping, `str` pop](tests/spec/lgaps4_byte_list.pruv),
    [a program's own `vec_pop` wins](tests/spec/lgaps4_user_vec_pop.pruv),
    [unverified empty pop fails with balanced frees](tests/spec/lgaps6_pop_free.pruv),
    [with a heap array and an enclosing block's owner](tests/spec/lgaps7_pop_free_heap.pruv),
    [unverified out-of-range `vec_reserve` on a `[u8]` list](tests/spec/lgaps7_reserve_free.pruv),
    [verified reserve without its check](tests/runtime/lgaps12_view_checks.pruv);
    rejects [unbounded verified reserve](tests/must_reject/lgaps13_view_reserve_unbounded.pruv),
    [pop of a possibly empty list](tests/spec/lgaps4_pop_empty.pruv),
    [`str` operation on a `[u8]` list](tests/spec/lgaps4_byte_list_targ.pruv),
    [`[u8]` list from `vec_new::<ref str>`](tests/spec/lgaps4_byte_list_new.pruv),
    [source write while live](tests/spec/lgaps4_byte_list_live.pruv),
    [`vec_clear` on an immutable list](tests/spec/lgaps4_immutable_clear.pruv).
- R-6g9-12 **`swap` and `replace` (P10, L-gaps 5).** `swap(inout P, inout Q)` exchanges two places and has result
  `unit`; `replace(inout P, e)` stores `e` in `P` and returns the old value (type `T`), with no copy. A place is a
  `let mut` local, an `inout` parameter or a field path rooted at one (`s.data`, `d.a.b`); both places of `swap` and the
  value of `replace` have the place's type `T`, which is a scalar or an owned value (`[u8]`, `[T]`, `String`, a struct;
  not a view or a borrowing struct, `type/borrow_signature`; not a fixed-length array `[T; N]`, `type/inout_argument`).
  An `inout` parameter or a map binder is a place only when an assignment could replace it whole (a scalar, a
  resizable array, owned `Vec<T>` or a struct); an `inout` `HashMap` parameter or a map binder is `type/immutable`. A non-place argument, a missing `inout` or an immutable
  local is `type/inout_argument`; overlapping places (`swap(inout x, inout x)`, `swap(inout s.f, inout s.f)`) or a
  `replace` value that mentions the place is `type/inout_alias` (a field and its own struct never have one type, so
  `swap(inout s.f, inout s)` is `type/inout_argument`); both are code-only (`type/effect_in_contract`) and
  take no type argument. The value of `replace` is consumed like an assignment (`move` for an owned local). The
  names are contextual: a program's own `swap` / `replace` function keeps the name and is called as usual.
  An element of a resizable array is also a place (P10-M1, L-gaps 8): `swap(inout v[i], inout v[j])` and
  `replace(inout v[i], e)` with `v` a `let mut` local or an `inout` parameter of a concrete element array type
  (`[i64]`, `[u8]`, `[u16]`, `[bool]`; an immutable local is `type/immutable`) and a plain index (a name,
  a literal or arithmetic on them that does not mention `v`). Both elements of a `swap` are of the same array
  (two arrays: `type/inout_argument`). An index or the `replace` value that mentions `v` is `type/inout_alias`;
  any other operand of the same statement that mentions `v` is `type/inout_context`; a live view of `v` is
  `type/borrow_conflict`. Elements of an owned `Vec<T>` follow the same index and alias rules,
  including `String` and records with owned fields, within the element types supported by the backend.
  A vector receiver can be a mutable local, an `inout` parameter or a mutable struct field path.
  View-list and `VecDeque` elements are outside this rule. Rust emits `v.swap(i, j)` or
  `std::mem::replace(&mut v[i], e)`. A vector element `replace` used as a statement drops its
  result once. Element assignment uses R-6g9-23.
  See [owned vector places](tests/runtime/gapfix5b_owned_vec.pruv),
  [field places](tests/spec/gapfix5b_facts.pruv), and [unproven distinct indices](tests/must_reject/gapfix5b_swap_alias.pruv).
  - *Proof.* Here `old` is the value just before the call. After `swap`, `P == old(Q)` and `Q == old(P)` (lengths and bytes of owned values included); after
    `replace`, the result is `old(P)` and `P == e`. There is no obligation of its own; a refined local passed as a place must satisfy its range after the call
    (`verify/refinement_assign`, as for any `inout` argument). An element place stores into the array: each index
    carries the range obligation `0 <= i < len(v)` (`verify/index_oob`), the two indexes of a `swap` must be proven
    different (`verify/inout_alias`), a `replace` value in a `[u8]` / `[u16]` array carries the element range
    (`verify/elem_range`), and a `replace` into a refined element array (`[i64 | lo..=hi]`) proves the stored
    element's range (`verify/refinement_assign`, as `v[i] = e` does; a `swap` only permutes and has no such check).
  - *Code.* Rust: `::std::mem::swap(&mut P, &mut Q)` / `::std::mem::replace(&mut P, e)` (an array place is the whole
    `&mut Vec<T>`, so an `inout` array parameter passed to them is resizable). Element places: `v.swap(i, j)` and
    `::std::mem::replace(unsafe { v.get_unchecked_mut(i) }, e)` when verified; with `--no-verify` the indexes are
    checked (`pruv_idx`, `pruv_get` / `pruv_set`; for a `Vec` element `pruv_idx` before `std::mem::replace`). LLVM: a
    `Vec` element place reads and writes the two slots of the native `Vec` buffer directly (`swap` reads both slots and
    stores them crossed; `replace` reads the old slot, stores the new value and returns the old one), after the `len`
    bounds guards with `--no-verify`; other places are read and written
    in their storage form (a local slot, or the field's storage), so nothing is allocated or freed (an old value used in place is dropped with the statement's temporaries); output and
    allocation balance match the Rust backend.
  - Tests: [scalars, `[u8]` locals, `inout` parameters, struct fields, whole structs, `String`](tests/spec/lgaps5_mem.pruv),
    [a program's own `swap` / `replace` win](tests/spec/lgaps5_user_mem.pruv),
    [the old value read in place, an old struct passed on](tests/spec/lgaps5_mem_use.pruv),
    [an `inout` `Vec` parameter swapped with a local](tests/spec/lgaps5_swap_vec_param.pruv);
    rejects [a place swapped with itself](tests/spec/lgaps5_swap_alias.pruv),
    [the same field twice](tests/spec/lgaps5_swap_overlap.pruv),
    [a `replace` value that reads the place](tests/spec/lgaps5_replace_alias.pruv),
    [an immutable local](tests/spec/lgaps5_swap_immutable.pruv),
    [places of two types](tests/spec/lgaps5_swap_types.pruv),
    [a fixed-length array](tests/spec/lgaps5_replace_fixed.pruv),
    [a wrong length fact after swapping an `inout` `Vec` parameter](tests/spec/lgaps5_swap_vec_param_fact.pruv),
    [a wrong fact about the `replace` result](tests/spec/lgaps5_replace_fact.pruv),
    [a wrong fact after `swap`](tests/spec/lgaps5_swap_fact.pruv),
    [a refined local out of range after `replace`](tests/spec/lgaps5_replace_refine.pruv) and
    [after `swap`](tests/spec/lgaps5_swap_refine.pruv);
    element places [`[i64]`, `[u8]`, `[bool]` and an `inout` parameter](tests/spec/lgaps8_mem_index.pruv), rejects
    [indexes not proven different](tests/spec/lgaps8_swap_index_alias.pruv),
    [`replace` index out of range](tests/spec/lgaps8_replace_index_oob.pruv),
    [`swap` index out of range](tests/spec/lgaps8_swap_index_oob.pruv),
    [`[u8]` element out of range](tests/spec/lgaps8_replace_index_elem.pruv),
    [a refined element out of range](tests/spec/lgaps8_replace_index_refine.pruv),
    [a live view of the array](tests/spec/lgaps8_replace_index_view.pruv) and
    [elements of two arrays](tests/spec/lgaps8_swap_index_arrays.pruv);
    `Vec` element places [`Vec<i64>`, `Vec<bool>` and an `inout` parameter](tests/spec/lgaps14_vec_mem.pruv),
    [a `Vec<String>` element](tests/spec/lgaps14_vec_replace_elem.pruv), rejects
    [indexes not proven different](tests/spec/lgaps14_vec_swap_alias.pruv),
    [one element twice](tests/spec/lgaps14_vec_swap_same.pruv),
    [index out of range](tests/spec/lgaps14_vec_replace_oob.pruv),
    [a `replace` value that reads the `Vec`](tests/spec/lgaps14_vec_replace_alias.pruv),
    [elements of two `Vec`s](tests/spec/lgaps14_vec_swap_two.pruv) and
    [an immutable `Vec`](tests/spec/lgaps14_vec_replace_immutable.pruv).

- R-6g9-13 **Total view length of a list (4.4k-VS, L-gaps 6).** `vec_views_len::<ref T>(parts, k)` with `T` the
  list's own element (`str` or `[u8]`) and `k: i64` is the byte length of the first `k` views of an R-6g9-10/11 list,
  `S(parts, k) = len(parts[0]) + ... + len(parts[k-1])`. It is allowed only in contracts (asserts, invariants);
  in code it is `type/contract_only`, and another element type is `type/borrow_signature`. Reading it does not
  count as a use of the list. *Proof.* `S(parts, 0) == 0`; for `0 <= k <= len(parts)`,
  `0 <= S(parts, k) <= S(parts, len(parts))`; for `0 <= k < len(parts)`, `S(parts, k + 1) == S(parts, k) + len(parts[k])`.
  `vec_push` adds the pushed view's length to the total, `vec_pop` subtracts the last view's, and `vec_clear`
  makes it 0. Both stable sorts preserve the total, though prefix lengths can change.
  A `k` outside `0..=len(parts)` is unspecified: programs must not rely on it (after a `vec_pop` the verifier may still
  relate it to the views before the pop). *Code.* None (contracts are not
  emitted). This lets a builder that copies every view prove its length bound without a run-time guard, as in
  the §9 path normalizer (hand `out.join("/")`).
  - Tests: [path normalizer](tests/spec/lgaps6_views_len.pruv), [`[u8]` list](tests/spec/lgaps6_views_len_bytes.pruv);
    rejects [in code](tests/spec/lgaps6_views_len_code.pruv), [wrong total](tests/spec/lgaps6_views_len_wrong.pruv),
    [element type](tests/spec/lgaps6_views_len_targ.pruv); quantified (LG12-QK, L-gaps 13):
    [inside `0..=n`](tests/spec/lgaps13_views_len_quant_range.pruv), rejects
    [at `k == -1`](tests/must_reject/lgaps13_views_len_below.pruv),
    [at `k == n + 1`](tests/must_reject/lgaps13_views_len_above.pruv).
- R-6g9-14 **String capacity and front insert (4.4k-SR, L-gaps 6).** Catalog operations with `! alloc`:
  `string_with_capacity(n) -> String` (hand `String::with_capacity(n as usize)`), `string_reserve(s, n) -> String`
  consuming `s` (hand `s.reserve(n as usize)`), and `string_prepend_char(s, c) -> String` consuming `s` (hand
  `s.insert(0, c)`). *Proof.* `with_capacity` and `reserve` require `0 <= n <= 2^40` (`verify/call_requires`);
  `with_capacity` gives length 0 and `reserve` keeps every byte (capacity is not modelled).
  `prepend_char` requires `c` to be a Unicode scalar value and `len(s) + 4 <= 2^40` as `string_push_char`
  (R-6g8-2); the result has length `len(s) + w` where `w` is the UTF-8 width of `c`, its first `w` bytes are the
  encoding of `c` and `result[w + k] == s[k]`. *Code.* Rust calls the hand methods in G6 helpers with the catalog's
  run-time `requires` checks; LLVM grows the native `String` buffer inline with the same checks (R-6p-13).
  - Tests: [capacity, reserve, front insert](tests/spec/lgaps6_str_reserve.pruv); rejects
    [wrong first byte](tests/spec/lgaps6_str_prepend_wrong.pruv), [capacity range](tests/spec/lgaps6_str_cap_range.pruv).
  - The `string_reserve` checking wrapper (`--foreign-checks all`, `--no-verify`, trusted) charges the contract budget for
    its snapshot (`len(s)` bytes) and its byte comparison (`len(result)` bytes) on both backends, as the R-6g8-2d
    truncate wrapper (SD-LANG-18; [budget](tests/runtime/sdl18_reserve_budget.pruv)).
- R-6g9-15 **Appending to a `[u8]` field of a list element (4.4h-FA, L-gaps 6).** `arr_append` and `arr_push`
  (R-6g4-6, R-6g5-2) take `inout d.f` where `d` is the mutable binder of a `vec_at_mut` `Some` arm (R-6g-3), so
  a `[u8]` field of a `Vec` element grows in place with no move-out and restore. The verifier writes the grown
  field back into that element only; other elements and sibling fields keep their values. Rust emits
  `d.f.extend_from_slice(..)` / `d.f.push(..)` on the element; LLVM grows the field's block in place. Fields of
  a `let mut` local and of an `inout` parameter were already places (R-6g5-2).
  - Tests: [element field append](tests/spec/lgaps6_field_append.pruv); reject
    [another element claimed to grow](tests/spec/lgaps6_field_append_frame.pruv).
- R-6g9-16 **Joining a view list (LG6-VJ, L-gaps 7).** `vec_join::<ref T>(parts, sep)` with `T` the list's own
  element joins an R-6g9-10/11 list with `sep` between views (hand `parts.join(sep)`): for `T = str`, `sep` is a
  `str` view argument and the result is an owned `String`; for `T = [u8]`, `sep` is a `[u8]` view argument and the
  result is an owned `[u8]` (`sep` takes any view form: a literal, a `subview`, a local, `[]`). It has effect
  `alloc`, reads the list (not a move) and needs the list as a plain name; a program's own `vec_join` function
  keeps the name, and passing a view list to it is an escape (`type/borrow_escape`). *Proof.* With `n = len(parts)`, `L = len(sep)` and
  `S` the R-6g9-13 view sum, the result length is `0` when `n == 0` and `S(parts, n) + (n - 1) * L` otherwise, and
  every byte is known: byte `S(parts, k) + k * L + j` is `parts[k][j]` for `j < len(parts[k])`, followed by
  `sep[j]` for `j < L` when `k < n - 1`. It requires that length to be at most `2^40` (`verify/call_requires`). A
  `String` result is valid UTF-8 because its pieces are `str` views, so the Rust backend emits no run-time UTF-8
  scan and neither does LLVM. *Code.*
  Rust: `parts.join(&sep[..])` (with `--no-verify`, a result over `2^40` bytes fails with the requires message).
  LLVM: one pass sums the lengths, then the result buffer is allocated once (`[u8]` or the native `String`)
  and the views and separators are copied in order; with the
  bound check on, the total is checked before allocating. Output and allocation balance match the Rust backend.
  - Tests: [`str` and `[u8]` joins, byte facts](tests/spec/lgaps7_join_bytes.pruv),
    [path normalizer with `out.join("/")`](tests/spec/lgaps7_join.pruv);
    rejects [wrong length](tests/spec/lgaps7_join_len_wrong.pruv), [wrong byte](tests/spec/lgaps7_join_byte_wrong.pruv),
    [list passed to a program's own `vec_join`](tests/spec/lgaps7_join_user.pruv); the bound is inclusive
    ([`2^40` bytes accepted](tests/spec/lgaps8_join_bound.pruv), [one byte over](tests/spec/lgaps8_join_bound_sep.pruv)).
    With `--no-verify`, LLVM saturates the running sum and computes `(n - 1) * L` and the total with overflow
    intrinsics, so a wrapped total cannot pass the bound check (LG7-B1).
  - `parts.join(sep)` accepts a `Vec<String>` or `Vec<ref str>` and a `str` separator. The
    list and separator are read-only. The owned UTF-8 result has the same length formula and
    size obligation as the view-list join. [Both list types and an empty list](tests/spec/lang39_join.pruv),
    [wrong separator](tests/must_reject/lang39_join_type.pruv).
- R-6g9-17 **Borrowing enums (4.4zg-LB, L-gaps 30).** A non-generic enum with a variant field of borrowing
  struct type carries its lifetime (Rust `enum E<'a>`). An immutable local or an internal non-generic read
  parameter may hold it. A result requires a `from` list, even for a unit variant. The list may be empty (`from()`,
  4.4zh-FL): the result then holds no loans (Rust `fn f<'a>(..) -> E<'a>`, a free lifetime), so a returned value that
  holds any loan is `type/borrow_escape` and a call of it holds none; a missing `from` and an empty `from()` on any
  other borrowing result (a borrowing struct or a `ref`) stay `type/borrow_signature`. A constructor inherits
  the sources and access modes of its borrowing payloads; scalar and unit variants carry no loans. A call inherits
  the union of its declared arguments' sources. Returning any other source is `type/borrow_escape`.
  Each borrowing match binder holds the scrutinee's loans through its own last use. A binder's owned buffer
  belongs to that binder and cannot escape as an outer loan. The consuming match conditions of R-6e-12a/b permit
  moving a whole borrowing struct binder. Remaining owned fields of the active variant drop once on every exit,
  including return, break, continue and error propagation. Direct ref payloads, recursive borrowing enums,
  nesting borrowing enums in records or enums, containers, generic arguments, host or extern boundaries,
  `par`, `let mut`, `inout`, `take` and partial moves from the borrowing binder are `type/borrow_signature`.
  Tests: [conversion](tests/spec/r6g9_2_enum_payload.pruv), [exit paths](tests/spec/r6g9_17_exit_drop.pruv),
  [binder liveness](tests/spec/r6g9_17_binder_live.pruv), [invalid document](tests/spec/r6g9_17_bad_doc.pruv), [free result](tests/spec/r6g9_17_free_result.pruv);
  rejects: [escape](tests/spec/r6g9_17_enum_escape.pruv), [tape escape](tests/spec/r6g9_17_tape_escape.pruv), [no from](tests/spec/r6g9_17_no_from.pruv), [free result escape](tests/spec/r6g9_17_free_escape.pruv), [free struct](tests/spec/r6g9_17_free_struct.pruv), [mut](tests/spec/r6g9_17_mut.pruv), [inout](tests/spec/r6g9_17_inout.pruv), [vec](tests/spec/r6g9_17_vec.pruv), [nested](tests/spec/r6g9_17_nested.pruv), [partial move](tests/spec/r6g9_17_partial_move.pruv), [partial source](tests/spec/r6g9_17_partial_source.pruv), [partial param](tests/spec/r6g9_17_partial_param.pruv), [read move](tests/spec/r6g9_17_read_move.pruv), [use after move](tests/spec/r6g9_17_use_after_move.pruv).
- R-6g9-18 **Lists of borrowing structs (4.4zh-VB, P11-zh).** For a borrowing struct `B` (not a borrowing enum), a
  non-generic function body (a host function's body too; only signatures are limited) may declare
  `let mut v: Vec<B> = vec_new::<B>()` (exactly this initializer; `vec_new::<B>()` anywhere else is
  `type/borrow_escape`, unless an earlier check rejects the position, e.g. a `Vec<B>` result is `type/borrow_signature`), each list name bound once in the function (a second `let` of it, even in a disjoint block,
  is `type/borrow_signature`), and an internal non-generic function may take a read parameter `Vec<B>` (Rust `&Vec<B<'_>>`, as a read owned `Vec<S>`). Elements are added only by
  the self-push `v = vec_push::<B>(move v, move b)`, where `b` is a whole movable `B` local or a consuming match binder
  (R-6g9-17); the push moves `b`'s ownership and loans into `v` and keeps the earlier elements and their loans. As
  for any `Vec` element, `B`'s invariant is not proved at the push; it is proved where an element is passed to a `B`
  parameter (`verify/struct_invariant`). `len(v)` is allowed in code and contracts. `vec_get::<B>(v, i)` is allowed only as a
  direct read argument of an internal function whose matching parameter is a read `B`; it proves
  `0 <= i && i < len(v)` and reads the element at that index. `v` itself may be passed only as the argument of a read
  `Vec<B>` parameter. A local list's provenance is the union, to a fixed point, of its pushed values' sources (a list holds only
  shared loans: pushing a value that holds an exclusive, `inout`-lent loan is `type/borrow_conflict`: at the lend if the list is
  live there, else at the next use of the lent root while the list is live); each root must be a parameter or a `let` local declared before the list in the same or an
  enclosing block (a match binder is not such a root), else `type/borrow_escape`. A read `Vec<B>` parameter is its own shared root, as a read `B` parameter. While the list is
  live (R-6g9-4), the access limits of R-6g-11 hold for its roots: writing or moving a root is
  `type/borrow_conflict`; a call checks a list or element argument against its other arguments
  until the call ends, even at the list's last use. Passing a `vec_get` to a parameter that is named (or whose field
  path is named) in the callee's result `from` list and any other use of the list in a body are `type/borrow_escape`;
  binding, assigning or returning a `vec_get` is `type/foreign_owned_type`, as for any non-copy element. Contracts are
  proof-only and may read the list (`len(v)`, `v[i]` and its fields) like any read value. A `Vec<B>` result (with or without `from`), a field or variant of type `Vec<B>`,
  `Vec<Vec<B>>`, other generic arguments, `take` or `inout` `Vec<B>`, host or extern signatures, `Option<B>`
  and a `Vec` of a borrowing enum are `type/borrow_signature`; a `Vec<B>` `par` argument is `type/parallel_argument`
  (as any `Vec`). Dropping the list drops each element's owned fields
  once, then the buffer; borrowed fields are not dropped.
  Tests: [qwen shape](tests/spec/r6g9_18_qwen.pruv), [last use](tests/spec/r6g9_18_last_use.pruv), [exit paths](tests/spec/r6g9_18_exit_drop.pruv), [other inout](tests/spec/r6g9_18_inout_other.pruv), [contract reads](tests/spec/r6g9_18_contract.pruv);
  rejects: [late local](tests/spec/r6g9_18_late_local.pruv), [write live](tests/spec/r6g9_18_write_live.pruv), [exclusive loan](tests/spec/r6g9_18_exclusive_read.pruv), [exclusive loan before the list](tests/spec/r6g9_18_exclusive_late.pruv), [alias call](tests/spec/r6g9_18_alias_call.pruv), [get from](tests/spec/r6g9_18_get_from.pruv), [get let](tests/spec/r6g9_18_get_let.pruv), [no from](tests/spec/r6g9_18_no_from.pruv), [with from](tests/spec/r6g9_18_with_from.pruv), [field](tests/spec/r6g9_18_field.pruv), [inout](tests/spec/r6g9_18_inout.pruv), [nested](tests/spec/r6g9_18_nested.pruv), [option](tests/spec/r6g9_18_option.pruv), [get out of range](tests/spec/r6g9_18_get_oob.pruv), [unnamed list](tests/spec/r6g9_18_unnamed.pruv), [element invariant](tests/spec/r6g9_18_invariant.pruv).

- A function whose body binds an immutable literal `[str; N]` table and directly
  returns one indexed cell can return `str` under the static text result rules below.
  The table's string literals outlive the local array.
- R-6g9-19 **Static text results (LG1-2 G1).** A user fn whose result is `str`, that declares no `alloc`, has no type
  parameters or `cost` clause, and whose every `return` is a string literal (including `""`) is a static text fn: Rust returns
  the literal's `&'static str` (no copy, no allocation), and its literal returns charge no `alloc`.
  The view spelling `-> ref str` with no `from` list names the same fn when it declares no `alloc` and every return is a
  string literal (GAPFIX-18, LMAPVZ-G2; [runtime](tests/runtime/g18_rt_ref_str_literal.pruv)), as an internal fn; a
  root `pub` host entry keeps the R-6f-7 `from` rule, so its literal form is spelled `-> str`. Any other `-> ref str`
  without a `from` list stays `type/borrow_signature`, and the owned form of a `-> ref str` static text fn is `-> str ! alloc`. A call of a static
  text fn may only be the whole value, or (LG7-12) a result arm of the value `if` / `match`, of an immutable `let x: str = name(..);` that R-6g9-3 makes a static text local
  (x is read only by borrowing: `len`, an index, a `str` parameter); Rust binds `let x: &'static str`. Any other use
  is `type/static_text` with the fix to add `! alloc`; with `! alloc` the fn keeps the owned `String` result of
  today. GAPFIX-2: in explicit mode a `pub` static text fn is a host entry that returns the literal's `&'static str` (Rust and
  `--rust-bindings`; raw LLVM `pruv_abi_<f>` writes `{ ptr, len }` of the read-only global with no shrink and no free; the
  host never frees it; `raw_entries` "c" rejects it; the node bridge has no adapter for it). `! alloc` keeps the owned `String` result. In a
  program without `pub` items a fn that would be a static text entry stays `type/static_text`. Tests:
  [rust entry](tests/spec/r6g9_19_entry.pruv), [llvm entry](tests/spec/r6g9_19_entry_llvm.pruv),
  [runtime](tests/runtime/gapfix2_entry_views.pruv). The verifier sees the same `str` value and
  the fn's `ensures`. LLVM (L-1) returns the literal's read-only global as a `{ ptr, len }` view (no copy, no
  allocation) and the caller binds it as a static text local that it never frees. The empty literal has length
  zero and points to a one-byte constant. With `! alloc` (STR-LIT-1), a fn
  that is otherwise a static text fn (an empty literal is allowed) and whose parameters are all read `bool` or integer
  values keeps its owned `String` result and, in verified Rust, also gets a private `&'static str` twin with the
  same body; a call in a borrow position (a `str` read argument, `len`, `string_eq`, `string_push_str`'s source, a
  borrow-only `let x: str`) calls the twin and allocates nothing, and every other use keeps the owned call. Pruv call
  sites, typing and verification are unchanged. Verified LLVM also specializes a direct call initializing a
  uniquely named immutable borrow-only `let x: str` when the helper has only the `alloc` effect and its body
  consists of literal returns and scalar branches and each argument is a scalar variable or literal. The private helper returns the literal global and byte length.
  The caller can read the view across statements and loop exits without taking ownership. Owned calls and the
  host ABI retain the original result. Metered callers, unverified compilation, trusted callers and
  nondefault foreign-check modes use the owned path. [Runtime case](tests/runtime/perf15_literal.pruv).
  In verified Rust (STR-COPY-1) a `let mut x: str` initialised with a
  string literal, assigned only string literals and otherwise read only by borrowing (as a static text local) is
  `let mut x: &'static str`, and `string_to_str(s)` of a `String` local in a borrow position (a `str` read argument,
  `string_push_str`'s source) borrows `s` (`s.as_str()`) instead of copying it, except under `--foreign-checks all`,
  whose copy helper charges the contract budget; every other use keeps the owned forms. Tests:
  [accept](tests/spec/r6g9_19_accept.pruv), [with `! alloc`](tests/spec/r6g9_19_owned.pruv),
  [owning use](tests/spec/r6g9_19_owning.pruv), [empty literal](tests/spec/r6g9_19_empty.pruv),
  [no `pub` items](tests/spec/r6g9_19_legacy.pruv), [direct call argument](tests/spec/r6g9_19_direct.pruv),
  [LLVM](tests/spec/r6g9_19_llvm.pruv), [host entry](tests/spec/r6g9_19_entry.pruv), [runtime, both backends](tests/runtime/lg1_2_g1_static.pruv),
  [runtime, UTF-8 bytes, no allocation](tests/runtime/l3_static_str.pruv),
  [`! alloc` twin](tests/spec/strlit1_static_str.pruv), [borrowed results](tests/spec/strcopy1_borrow_result.pruv), [checks all keeps the copy](tests/spec/strcopy1_checks_all.pruv), [struct field use](tests/must_reject/l3_static_str_escape.pruv), [wrong `ensures`](tests/must_reject/l3_static_str_bad_ensures.pruv).
- R-6g9-21 **Read borrows of a record (SD-LANG-16, gaps 58/62).** `ref S` with `S` a non-generic user struct that
  holds no borrowed field is a read borrow of a record. A parameter `c: ref S` of a non-generic function is a read
  parameter (no `inout`, no `take`): the checker and the verifier see an `S` value, exactly as for `c: S`. Rust takes
  `c: &S` for every such `S` (a plain struct too, where `c: S` stays a by-value copy); a call passes `&x` (a `ref S`
  name passes on as is), a field read is `c.f` and a whole value use is `*c` (hand Rust). A local
  `let d: ref S = P;` (immutable, in a non-generic function) borrows the place `P`: a local or parameter, a field
  path of one, or `vec_get::<S>(v, i)` of a place `v` (the element in place, no copy and no `! alloc`, where
  R-6e-31 asks a copy of an owned element); Rust binds `let d: &S = &P;`. `let row: ref Vec<T> = vec_get::<Vec<T>>(rows, i);`
  is the same local for a row of a two-level vector (R-6e-22b). The LB2 rules of R-6g9-1 hold: while `d`
  is live, its source cannot be assigned, passed `inout`, moved or regrown (`type/borrow_conflict`); `move d` is
  `type/foreign_move`; a `ref S` value of a call, `let mut d: ref S`, an `inout`/`take` or generic `ref S`
  parameter, a `ref S` result or field are `type/borrow_signature`; `ref` of a scalar or a generic type is
  `parse/syntax`. Returning `d` or passing it to an owning position copies the record (with `! alloc` when `S`
  holds a buffer), as for a read parameter. LLVM: a `ref S` parameter passes the record like `c: S`, and a `ref S`
  local is a shallow copy of the source record (buffers shared, not owned; sound because every write to the source
  while the borrow is live is `type/borrow_conflict`) and is never released by its scope. Tests: [accept](tests/spec/r6g9_21_accept.pruv),
  [vec_get local](tests/spec/r6g9_21_local.pruv), [LLVM](tests/spec/r6g9_21_llvm.pruv), [mutable local](tests/spec/r6g9_21_mut.pruv),
  [inout parameter](tests/spec/r6g9_21_inout.pruv), [conflict](tests/spec/r6g9_21_conflict.pruv), [move](tests/spec/r6g9_21_move.pruv),
  [call value](tests/spec/r6g9_21_value.pruv), [scalar](tests/spec/r6g9_21_scalar.pruv), [runtime](tests/runtime/r6g9_21_ref_struct.pruv).
  End audit: any other source (a literal, a call, an operator) is `type/borrow_signature`; `d` of a field path keeps
  the whole owner borrowed (assigning another path of the owner is still `type/borrow_conflict`); borrowing a moved
  place is `type/foreign_move` (use after move); a `ref S` local of a by-value or `take` parameter or a value local
  is `&c` in Rust, and the name is a plain value again after its block. Tests:
  [value sources, runtime](tests/runtime/r6g9_21_ref_value.pruv), [field reborrow](tests/must_reject/sdl16_ref_local_reborrow_field.pruv),
  [moved source](tests/must_reject/sdl16_ref_local_moved.pruv), [temporary source](tests/must_reject/sdl16_ref_local_temp.pruv).
  Enum parameters (GAPFIX-32, LMAPPLAN176-G1): `e: ref E` with `E` a non-generic user enum (with payloads or
  fieldless) is the same read parameter: Rust takes `e: &E`, a call passes `&x` (a `ref E` name passes on as is),
  and a `match e` matches `*e`; LLVM passes the value like `e: E`. It is not a host entry parameter, and a `ref E`
  local, an `inout`/`take` `ref E` parameter (`type/borrow_signature`) and a generic enum (`parse/syntax`) stay
  rejected. Tests: [runtime](tests/runtime/gf32_ref_enum.pruv), [inout](tests/spec/r6g9_21_enum_inout.pruv),
  [take](tests/spec/r6g9_21_enum_take.pruv), [generic](tests/spec/r6g9_21_enum_generic.pruv).
  The LLVM shallow copy of a `ref S` local is sound because no write to the source (a field, a nested field, a
  buffer push, an `inout` pass) is accepted while `d` is live (SD-LANG-17, [field write](tests/must_reject/sdl17_ref_local_field_write.pruv),
  [buffer push](tests/must_reject/sdl17_ref_local_buf_push.pruv), [runtime](tests/runtime/sdl17_ref_local_buf.pruv)).
  GAPFIX-14a S4a (2026-12-08): a root `pub` non-generic host entry may take a read `ref S` parameter too, plain or
  owned record (hand `pub fn plan(facts: &SlotFacts, n: i64) -> i64`): Rust body, wrapper and the `--rust-bindings`
  LLVM wrapper take `&S` (`&pruv_elements::S` in the bindings for a record with owned fields, `&S` for a record of
  scalars, f64 included); the LLVM raw ABI passes the record as for `c: S`.
  `inout` / `take` stay `type/borrow_signature`, and `raw_entries` "c" has no borrowed record form
  (`codegen/unsupported_type`). Tests: [entry accept](tests/spec/g14a_s2c_entry_ref_plain.pruv),
  [runtime, plain and owned records, both backends](tests/runtime/g14a_2c_entry_ref_record.pruv),
  [entry inout](tests/spec/g14a_s2c_entry_ref_inout.pruv), [entry take](tests/spec/g14a_s2c_entry_ref_take.pruv), [raw "c"](tests/spec/g14a_s2c_entry_ref_raw_c.pruv),
  [scalar and f64 records, both backends](tests/runtime/g14a_2d_audit2.pruv).
- R-6g9-22 **Borrowed text and byte keys.** A non-generic function may declare a local
  `HashMap<K, V>` with scalar values or a `HashSet<K>` for `K = ref str` or `K = ref [u8]`.
  The two key types are distinct, including in read parameters, results and typed operations.
  Choose the representation at construction. Text can expose its bytes through `str_bytes`.
  Byte keys accept arbitrary binary data, including embedded zeros and malformed UTF-8.
  A table never interprets those bytes as text. Requiring conversion in the other direction
  would exclude binary keys or add validation to every insertion and lookup.
  - **Operations.** Construct an empty table, reassign a map with
    `m = map_insert::<ref str, V>(move m, k, v)`, or use `set_insert::<ref str>(inout s, k)`.
    Read with `len`, `map_get`, `map_contains`, `set_contains` or contract-only `map_lookup`.
    Typed operations use the declared key and value arguments.
  - **Parameters.** An unmarked parameter accepts a shared borrow of a local or read parameter of the same
    borrowed-key type. The callee may read the table or forward it to another identical read parameter.
    Moving, returning or inserting into a read parameter is forbidden. `inout` and `take` parameter
    declarations are `type/borrow_signature`. [Read parameter](tests/spec/r6g9_22_param.pruv).
  - **Values.** Insert a text view, including a literal, subview, borrowed result or direct
    `vec_get::<String>(p, i)` element read.
  - **Provenance.** Insertions accumulate the key roots under R-6g9-10. Each root must outlive the table.
    A live table prevents writes, moves and `inout` passes of its roots (`type/borrow_conflict`); lookup keys
    add no provenance. Like a view list, a table's name is declared once in its function (no other `let`, `for` or `match` binder) and is not a
    parameter name (`type/borrow_signature`). A function may return `move m` with a
    `from(...)` result covering every root. A `from` `Vec<String>` or `[String]` parameter of such a function (Rust `&'a [String]`)
    reaches another user function, in the body or a contract, only as the same kind of parameter
    (`type/borrow_signature`, [pass](tests/spec/r6g9_22_from_pass.pruv),
    [contract](tests/spec/r6g9_22_from_contract.pruv)). The caller binds the result to a borrowed table local.
    Other escapes are `type/borrow_escape`; unsupported operations are `type/borrow_signature`.
  - **Byte keys.** Supply a byte slice or a borrowed subview. A `split_byte` piece keeps the
    input as its root even after the loop. Equality and hashing use the length and the bytes in
    the slice, independent of address and of bytes outside the slice.
  - **Proof.** Text keys retain the owned table's encoding. Byte keys use the slice key
    encoding of R-6e-5a, with units outside the slice zeroed before forming the lookup term.
  - **Code.** Rust stores `&str` or `&[u8]`. LLVM stores the pointer and byte length with zero capacity.
    [Binary keys](tests/spec/lang53_bytes.pruv), [live byte root](tests/spec/lang53_byte_root.pruv),
    [mixed key types](tests/spec/lang53_byte_type.pruv).
  - **Tests.** [Map](tests/spec/r6g9_22_map.pruv), [set](tests/spec/r6g9_22_set.pruv),
    [result](tests/spec/r6g9_22_result.pruv), [live root](tests/spec/r6g9_22_write_while_live.pruv),
    [inout root](tests/spec/r6g9_22_inout_root.pruv), [one name](tests/spec/r6g9_22_dup_name.pruv),
    [arm binder](tests/spec/r6g9_22_arm_name.pruv),
    [decreases](tests/spec/r6g9_22_decreases_targ.pruv), [exact spelling](tests/spec/r6g9_22_type_case.pruv),
    [f64, bool and u8 values](tests/spec/r6g9_22_values.pruv).

- R-6g9-23 **Vector element views, writes and entry snapshots.** A function returning `ref str` or `Option<ref str>` can list a read `Vec<String>`
  parameter in `from`. This includes Rust host entries with read parameters only. They can also
  return lists of these views (R-6g9-10). Wrap a selected view in `Some` or return `None` for a
  missing element ([selection](tests/spec/lang56.pruv)). It can return `vec_get::<String>(v, i)`, a `ref str` local bound to that element,
  or a `subview` of either. A view of a local vector cannot escape (`type/borrow_escape`).
  Listing an `inout` or `take` vector, or a vector of another element type, gives `type/borrow_signature`.
  The result borrows the caller's argument root through its last use. Writing, moving or passing that
  root as `inout` while the view lives gives `type/borrow_conflict`.
  The verifier checks the element index at the read, models the text as the selected element's bytes and
  length, and uses the callee's ensures for the fresh result at a call. Rust lends `&'a [String]` and
  returns `&'a str`. LLVM returns the element's pointer and length. Both borrow the bytes in place.
  Tests include [returned views](tests/spec/r6g9_23_views.pruv), [local escape](tests/spec/r6g9_23_escape.pruv),
  [live view](tests/spec/r6g9_23_live.pruv), [inout source](tests/spec/r6g9_23_inout_from.pruv),
  [take source](tests/spec/r6g9_23_take_from.pruv), [wrong element type](tests/spec/r6g9_23_nonstring_from.pruv),
  [out-of-range read](tests/spec/r6g9_23_view_oob.pruv) (`verify/call_requires` at the `vec_get`), and the
  [unchecked out-of-range read](tests/spec/r6g9_23_view_nocheck.pruv) that stops at run time (exit 101) under `--no-verify`.
  For an `inout v: Vec<T>` parameter, `old(v)` freezes the verifier's element array and length at function
  entry. `len(old(v))` and `old(v)[k]` read that snapshot in ensures, invariants and asserts.
  Using `old(v)` in executable code gives `type/old_context`. Applying it to a read parameter
  gives `type/old_argument`. Tests cover the [entry snapshot](tests/spec/r6g9_23_old.pruv),
  the [entry length](tests/spec/r6g9_23_old_len.pruv),
  a [false postcondition](tests/spec/r6g9_23_old_wrong.pruv), the [executable context](tests/spec/r6g9_23_old_context.pruv),
  and the [read parameter](tests/spec/r6g9_23_old_argument.pruv).
  Assignment places for owned `Vec<T>` have the grammar `P ::= v[i] | s.f[i]`, where `f`
  may be a struct field path and the root is a `let mut` local or an `inout` parameter.
  An index or value that mentions the root gives `type/inout_alias`, a live view gives
  `type/borrow_conflict`, and a read parameter or immutable local gives `type/immutable`.
  A field of an indexed element is rejected as an `inout` argument (`type/inout_argument`).
  The verifier checks `0 <= i < len(vector)` (`verify/index_oob`), stores the element at
  `i`, preserves length, and rebuilds the containing struct for a field write.
  The value is consumed and the old element is dropped once.
  Whole assignment `v = e` to an `inout v: Vec<T>` replaces the caller's vector and drops the old vector.
  Rust emits `*v = e`. The builtin assignment `v = vec_push::<T>(move v, x)` writes back to the same
  vector in place (Rust `v.push(x)`), with the ordinary push length requirement. Other moves of an
  `inout` vector are rejected. The statement `vec_push::<T>(inout v, x)` gives
  `type/inout_argument` with a hint to use the assignment.
  On a named mutable owned vector or String, `v.push(value);` and `s.push_str(text);` check the
  resulting length against 2^40 before the usual append. A text argument such as a subview or a
  function result is evaluated once. String also supports `push(c)` (4 bytes of room), `push_int(i)`
  for i64, `push_uint(u)` for usize and `push_int_pad(i, width)` for nonnegative i64 with a literal
  width from 1 through 19 (20 bytes of room for each integer). Both backends stop if the required
  room is unavailable even with verification. The proof conservatively includes an unchanged
  state for that branch. The explicit builtins retain their length obligations.
  For a single builder in a forward loop with a zero-based unit counter, the compiler can synthesize
  a checked upper bound from the entry length and the maximum bytes appended per iteration.
  Literals count by UTF-8 bytes. A branch test can bound a place or indexed read by a constant.
  Existing invariants mentioning the builder take precedence. The generated invariant must itself
  be established and preserved. See [checked methods](tests/spec/lang56.pruv) and
  [two consecutive loops](tests/spec/lang57_append.pruv).
  See [owned assignments and pushes](tests/runtime/gapfix5b_owned_vec.pruv) and
  [the rejected push statement](tests/must_reject/gapfix5b_push_statement.pruv).
  Tests cover [writes](tests/spec/r6g9_23_place_write.pruv), [live views](tests/spec/r6g9_23_place_live.pruv),
  [index aliases](tests/spec/r6g9_23_place_alias.pruv), [field aliases](tests/spec/r6g9_23_place_field_alias.pruv),
  [read parameters](tests/spec/r6g9_23_place_read.pruv), [immutable locals](tests/spec/r6g9_23_place_local.pruv), [a non-owned element path](tests/spec/r6g9_23_place_nonowned.pruv),
  [out-of-range writes](tests/spec/r6g9_23_place_oob.pruv), and the [unchecked out-of-range write](tests/spec/r6g9_23_place_nocheck.pruv)
  that stops at run time (exit 101) under `--no-verify`.
- R-6g9-24 **Record text views (LG7-4, 2026-12-10).** A non-generic internal function returning `ref str` can list a
  read record parameter (`a: S` or `a: ref S`, a plain record that is not itself a borrowing struct) in `from(a)`. It
  can also return `Option<ref str>` by borrowing an optional text field, including a narrow
  `from(a.detail)` ([optional field](tests/spec/lang56.pruv)). A direct text result
  can return `a.f` for an owned `String` field, the Some binder of a read-matched `Option<String>` field (R-6e-31h),
  or a value `match` whose every arm is such a view (the result is the chosen arm's view; its sources are the union of
  the arms' sources). `from(a.f)` narrows the result to the field `a.f`; returning a sibling field's view, or a view of
  a local, is `type/borrow_escape`. Listing an `inout` or `take` record stays `type/borrow_signature`, and so does a
  root `pub` entry that lists a record in `from` (R-6f-7). The caller shares the record's storage until the result's
  last use: writing, moving or passing the record as `inout` meanwhile is `type/borrow_conflict`. The argument must be
  a place; a temporary (a record literal, or a value `if` / `match` of them) is `type/borrow_signature`, and so is a
  record that owns no heap storage, directly or through nested records (a Copy value passed by value). A value `match` is returned as a view only when its scrutinee is a borrowed place
  (R-6e-31h), and so must every value `match` nested in its arms; a match over an owned scrutinee is `type/type_mismatch`. Rust
  `fn note_text<'a>(a: &'a Act) -> &'a str` returning `&a.title` or the `as_deref()` binder; LLVM returns the field's
  `{ptr, len}` in place. No copy is made. Tests: [runtime](tests/runtime/lmapxh_rt_record_text_view.pruv), rejected:
  [local returned](tests/must_reject/lmapxh_record_text_local.pruv), [sibling field under a narrow from](tests/must_reject/lmapxh_record_text_wrong_field.pruv),
  [record written while the view lives](tests/must_reject/lmapxh_record_text_write_live.pruv),
  [entry result from a record](tests/must_reject/lmapxh_entry_record_text_from.pruv),
  [temporary argument](tests/must_reject/lmapxh_record_text_temp_arg.pruv), [owned scrutinee](tests/must_reject/lmapxh_record_text_owned_match.pruv),
  [Copy record](tests/must_reject/lmapxh_copy_record_from.pruv), [branch temporary](tests/must_reject/lmapxh_record_text_branch_temp.pruv),
  [nested owned match](tests/must_reject/lmapxh_record_text_nested_owned_match.pruv), [Copy record with a `String`-named type](tests/must_reject/lmapxh_copy_record_named_string.pruv),
  accepted: [nested record storage and nested view match](tests/runtime/lmapxh_rt_nested_record_text.pruv); spec: [views](tests/spec/r6g9_24_views.pruv),
  [sibling](tests/spec/r6g9_24_sibling.pruv), [local](tests/spec/r6g9_24_local.pruv), [live view](tests/spec/r6g9_24_live.pruv),
  [entry](tests/spec/r6g9_24_entry.pruv).

## 6h. Files (G10)

`fs` is the file-system effect, independent of `io` (stdout) and `alloc`. Direct and transitive calls
must declare their effects. `File` is an owned type: local, borrowed parameter, `take` parameter or
result; never nested in aggregates/collections or exposed in a host-entry signature. Host entries take paths
as `str`; paths are relative to the process working directory.

| Operation | Effects | Meaning / contract |
|---|---|---|
| `file_open_read(path: str) -> File` | fs | readable iff ok; not writable; size 0 |
| `file_create(path: str) -> File` | fs | truncate/create; writable iff ok; not readable; size 0 |
| `file_read_all(take f: File) -> File` | fs, alloc | requires readable; read remaining bytes into the handle; readable iff ok; not writable; failure clears buffer |
| `file_write_str(take f: File, text: str) -> File` | fs | requires writable; write UTF-8 bytes; writable iff ok; not readable; size 0 |
| `file_write_bytes(take f: File, data: [u8]) -> File` | fs | same as write_str, for bytes |
| `file_close(take f: File) -> bool` | fs | consume/close; true only if ok and final flush succeeds |
| `file_ok(f: File)`, `file_readable(f: File)`, `file_writable(f: File) -> bool` | none | status/mode observers, usable in code and contracts |
| `file_size(f: File) -> i64` | none | buffered byte count, >= 0 |
| `file_byte(f: File, i: i64) -> i64` | none | requires 0 <= i < size; returns 0..255 |

Pass ownership with `move f`; a moved/closed binding cannot be read until reassigned. Branch joins and loops
follow §6d. Borrowing never transfers ownership. Every live owner is dropped on scope exit, including early
return; drop closes the handle and ignores errors. Explicit close reports flush success; it does not sync
to disk. OS failures become `file_ok == false`, not panics. Verification models each operation's result only
through its catalog contract: writing and reopening a path does not prove its contents.

```
fn sum_bytes(f: File) -> i64
  requires file_size(f) <= 1000000
  ensures result >= 0
{
  let mut s: i64 = 0;
  let mut i: i64 = 0;
  while i < file_size(f)
    invariant 0 <= i && i <= file_size(f) && 0 <= s && s <= 255 * i
    decreases file_size(f) - i
  {
    s = s + file_byte(f, i);
    i = i + 1;
  }
  return s;
}
pub fn checksum(path: str) -> i64 ! fs, alloc
  ensures result >= -1
{
  let f: File = file_open_read(path);
  if !file_readable(f) { return -1; }
  let g: File = file_read_all(move f);
  if !file_ok(g) || file_size(g) > 1000000 { return -1; }
  return sum_bytes(g);
}
```

Rust uses `pruv_File`; LLVM uses an opaque pointer and the same Rust operations in the §6d shim emitted with
`--rust-bindings`, including observers and drop. Link with Rust; `--emit exe|obj` rejects File programs with
`codegen/foreign_target`. `--foreign-checks` follows §6d: with `--no-verify`, reading a write handle exits 101
with `pruv: foreign requires violated:`. Programs without File retain their generated output.

## 6i. Parallel calls: par (G7)

A `par` statement runs two or more semicolon-terminated unit calls and joins them
before the next statement. `par` remains an ordinary identifier elsewhere.

```pruv
fn set(inout a: [i64], x: i64) -> ()
  requires len(a) > 0
  ensures a[0] == x
{ a[0] = x; }

fn pair(inout a: [i64], inout b: [i64]) -> ()
  requires len(a) > 0 && len(b) > 0
  ensures a[0] == 7 && b[0] == 9
{
  par { set(inout a, 7); set(inout b, 9); }
}
```

Each branch must call an ordinary Pruv function returning `()`. Arguments are
binding names, integer/bool literals, or `inout name`; bind calculations first.
Boundary types are `i64`, `bool`, primitive arrays (`[i64]`, `[u8]`, `[bool]`),
and supported concrete `Element` specializations. Arrays are borrowed, never
moved or copied. A binding passed `inout` by one branch may not be read or written by another
branch; read-only inputs may repeat. These rules apply even with
`--no-verify --trust-callers`.

The entire reachable branch call graph may use only the `alloc` effect, with no
trusted Rust functions, catalog operations, or nested `par`. Ordinary pure
builtins and sequential helpers are allowed. The caller may perform I/O outside
the group; branch allocation effects propagate to it. Scheduling adds no source
effect. Arguments are captured once in branch and parameter order before workers
start. All started workers join before normal continuation; successful results
match sequential calls in source order. Execution order and overlap are unspecified.

Verification checks every callee normally and proves all branch preconditions
against the same group-entry state. At join it assumes their postconditions,
including unit calls without inout; written arrays retain their lengths and only
contracted contents. `old` in a branch contract refers to its group-entry values.
Safe mode retains bounds, arithmetic and branch precondition checks even under
`--trust-callers`; postconditions are not checked dynamically.

A caught worker panic joins started workers and exits 101. Spawn failure joins
started workers, prints `pruv: parallel spawn failed`, and exits 101. Failures do
not roll back mutations. Process-fatal failures and LLVM runtime check exits may
terminate immediately; no Rust panic unwinds across the callback ABI.

The Rust backend uses scoped threads. LLVM keeps branch bodies in LLVM and emits
private callbacks with stack contexts; its generated `--rust-bindings` file
contains the synchronous Rust thread bridge. Emit IR and bindings, compile the
IR with the usual Pruv runtime, and link with a Rust host. Native `--emit exe` and
`--emit obj` reject `par` with `codegen/parallel_target`.

## 6j. Cost bounds: cost and spent (Stage 5)

A function may state an upper bound on the work it performs. The verifier proves
that every execution stays within it.

```pruv
fn sum(a: [i64]) -> i64
  requires len(a) <= 1_000_000
  cost len(a)
{
  let mut s: i64 = 0;
  let mut i: i64 = 0;
  while i < len(a)
    invariant 0 <= i && i <= len(a)
    invariant spent == i
    decreases len(a) - i
  { s = s + a[i]; i = i + 1; }
  return s;
}
```

The header clause `cost <i64 expr>` comes last (`requires* ensures* decreases?
cost?`), at most once. It is a contract expression over the parameters, evaluated
in the entry state, and must be defined there; `result`, `old` and `spent` are not
allowed in it. `spent` is the number of units this call has spent so far. It may
appear only in `invariant` and `assert` of a function with `cost`. `cost` and
`spent` are keywords.

Units: each `while` iteration adds 1 before the body; a call `f(args)` adds
`1 + C_f` evaluated on the actual arguments (the callee's stated bound, not its
real spending); `alloc(n, v)` adds `1 + n`; `copy(a)` adds `1 + len(a)`; `truncate(a, m)` adds `1 + m`;
`resize(a, n, v)` adds `1 + n`; `sha256(b)` adds 33 for the 32-byte result buffer; `par`
adds every branch's call units once at group entry from the captured arguments.
Everything else costs 0. Every return must satisfy `spent <= C`, where `C` is the
bound at entry. A function without `cost` is unchanged.

A function with `cost` may call only functions with `cost`
(`effect/cost_callee`), and may not use foreign, catalog or file operations
(`effect/cost_unsupported`). Loops forget `spent` like any assigned variable, so
a loop needs a `spent` invariant. A failed return check is `verify/cost_bound`
with a counterexample; an undefined bound is `verify/contract_domain`. Generic
functions may have `cost`, and a `pub` function's bound is part of its interface.

Verified mode erases `cost` and `spent`: Rust source, LLVM IR and bindings are
byte-identical to the program without them. Safe mode (`--no-verify`) keeps a
checked counter per cost function on both backends. It evaluates `C` at entry
with the run-time contract evaluator (after the function's own `requires` checks
unless `--trust-callers`; outside its domain `pruv: requires undefined`). A
return with `spent > C` or a negative `C`, a call whose evaluated callee bound
is negative, or counter overflow panics `pruv: cost exceeded` (exit 101). `--trust-callers` does not disable these
checks; `assert` stays erased.

## 6k. The standard module: std (G8)

Full contract: `docs/G8_SPEC.md`. Examples: `examples/g8_std_clamp.pruv`, `examples/g8_std_index.pruv`,
`examples/g8_std_modules/`.

The compiler ships one module of twelve verified functions written in ordinary Pruv. It is source, not a
precompiled library: the bundled file is parsed, checked and proved together with your program.

```pruv
mod std;

pub fn bounded(x: i64) -> i64
  ensures 0 <= result && result <= 100
{
  return crate::std::clamp_i64(x, 0, 100);
}
```

- **One import, at the root.** `mod std;` in the root file loads the bundled module. It is the only way in: no `use`,
  no bare `std::`, no implicit import. `mod std;` in a child is `parse/std_import_location`. Like any `mod`, it
  switches the program to explicit visibility (section 6f), so a root `main` must be `pub`.
- **Qualified calls.** Every module, root or child, calls `crate::std::<name>(...)`. A function of your own named
  `min_i64` stays your own; plain names never fall back to std. Std functions may not appear in contracts: write the
  property itself (`forall k in 1..len(a): a[k - 1] <= a[k]`), not `crate::std::is_sorted_i64(a)`.
- **Contracts.** The twelve functions and their exact contracts are listed in `docs/G8_SPEC.md` section 4:
  `min_i64`, `max_i64`, `clamp_i64` (requires `lo <= hi`), `abs_i64` (requires `x > i64::MIN`), `checked_add_i64`
  and `checked_sub_i64` (return `None` exactly when the mathematical result leaves i64), `sum_i64`, `contains_i64`,
  `index_of_i64` (the first matching index, `None` when absent), `is_sorted_i64` (nondecreasing, empty and singleton
  arrays are sorted), `array_max_i64` (requires `len(a) > 0`) and `reverse_i64 ! alloc` (a fresh array; the input is
  unchanged). A call proves the callee's `requires` on your arguments and then knows only its `ensures`, exactly as
  for your own functions.
- **Sum bounds.** `sum_i64` requires `len(a) <= 1_000_000` and every element in `-1_000_000_000..=1_000_000_000`.
  This keeps every prefix of the left-to-right sum within 10^15. It rejects some inputs whose sum would fit; bounding
  only the final sum would not be sound. For other inputs, write your own loop or use `checked_add_i64`.
- **Proof on every compile.** A verified compilation that imports std proves all twelve bundled functions, used or
  not, before generating anything. There is no cache, certificate or trusted copy. A std proof that fails or returns
  unknown fails the whole compilation with its ordinary code (`verify/ensures`, `verify/overflow`, ...) and the file
  label `@std/std.pruv`. Without `mod std;`, nothing is loaded and output is byte-identical to before.
- **Errors.** Your calls report ordinary diagnostics: `verify/call_requires` for an unproved precondition (with a
  counterexample), unknown-function resolution for a misspelled name, unknown-module resolution when `mod std;` is
  missing. `parse/std_source` means the compiler's own bundled resource is missing or unreadable: reinstall the
  compiler; do not create a `std.pruv` of your own.
- **Safe mode.** `--no-verify` proves nothing (neither your code nor std) but keeps parsing and checking, checks
  index and overflow at run time, and checks every std `requires` on every call (`pruv: requires violated:
  crate::std::<name>`). `--trust-callers` only skips the root entry's `requires`; the checks inside std calls stay.
- **Host wrappers.** Std functions are Pruv-only APIs. They are never exported as `pruv_abi_*` symbols or Rust
  bindings, and both backends give them internal linkage. To call one from Rust or C, write a root `pub` wrapper
  with a plain-value signature:
  ```pruv
  mod std;
  pub fn safe_add(a: i64, b: i64) -> Option<i64> { return crate::std::checked_add_i64(a, b); }
  ```
  A wrapper may return the `reverse_i64` result; ownership passes to the host as for any owned array result.
- **Migrating a module named std.** `std` is now reserved for the bundled module. If your project has a `std.pruv`
  next to the root and declares `mod std;`, compilation fails with `parse/std_module_conflict` (even if the file is
  identical to the bundle, and also for a directory or dangling link of that name). Rename the file and the
  `crate::std::...` paths that used it, e.g. to `mystd.pruv` and `crate::mystd::...`. Other module names and local
  identifiers named `std` are unchanged.
- **Packaging.** The Python compiler reads `stdlib/std.pruv` next to its `pruvc/` package directory, never from the
  working directory or an environment path, so copy or install both directories together. The Rust compiler embeds
  the same file at build time; its binary needs no file next to it.
- R-6k-1 **Shared library module isotime (LMAPBB-G2, 2026-12-05).** Not part of std: `bench/l3/lib/isotime.pruv`,
  loaded with `mod isotime;` and `--lib bench/l3/lib` (section 6f). Pure `i64` civil math (proleptic Gregorian, UTC),
  no host call, both back ends.
  - `iso_from_ms(ms: i64) -> String ! alloc` is JS `new Date(ms).toISOString()`: `YYYY-MM-DDTHH:MM:SS.mmmZ`, 24
    bytes. It requires `ISO_MIN_MS <= ms <= ISO_MAX_MS` (`-62167219200000` = `0000-01-01T00:00:00.000Z`,
    `253402300799999` = `9999-12-31T23:59:59.999Z`); the expanded `+YYYYYY` years are not produced.
  - `ms_from_iso(text: str) -> Option<i64>` is JS `Date.parse(text)` for exactly two forms: `YYYY-MM-DD` (UTC
    midnight) and `YYYY-MM-DDTHH:MM:SS(.mmm)?(Z|+HH:MM|-HH:MM)`. As in V8 the day is `01`..`31` for every month (a
    day past the month end rolls over: `2020-02-30` is March 1), hour `24` is accepted only as `24:00:00(.000)` (the
    next midnight), and an offset hour is `00`..`23`. Anything else is `None`, including texts `Date.parse` accepts:
    other `Date.parse` forms stay on the host. These are a date-time with no zone (local time), RFC 2822 and other
    legacy text, a year or year-month alone, `HH:MM` without seconds, 1, 2 or 4+ fraction digits, lowercase `t`/`z`,
    a space for `T`, an offset without its colon, expanded `+YYYYYY`/`-YYYYYY` years and surrounding white space.
    A `Some` value lies within two days of the `ISO_MIN_MS..ISO_MAX_MS` range.
  - The round trip `ms_from_iso(iso_from_ms(x)) == Some(x)` is proved at the field level: `iso_from_ms` asserts that
    the fields it prints give back `x` through the same `days_from_civil` and field sum that `ms_from_iso` uses
    (`days_are`, `ms_is`). The builder does not model digit values (R-6e-28), so the digit text itself is checked by
    the tests and by the `bench/l3/isotime` judge against Node.
  Tests: [accept](tests/spec/r6k_1_isotime.pruv), [out of range](tests/spec/r6k_1_isotime_range.pruv),
  [pre-1970 value](tests/spec/r6k_1_isotime_sign.pruv).

## 6l. Child processes: proc (G10)

Full contract: `docs/G10_PROC_SPEC.md`. Tests: `tests/g10_proc/`, `tests/runtime/g10p_r*`.

`proc` is the effect for running child programs, independent of `io`, `fs` and `alloc`. `Process` is an owned
type with the `File` placement rules, and it is **must-consume**: every handle, including the one a failed spawn
returns, must end in `proc_wait` or `proc_kill`; scope exit cannot drop it. `ProcessArgs` is an ordered list of
UTF-8 arguments with the same placement rules, affine with auto-drop; an argument is never split or parsed.

| Operation | Effects | Meaning / contract |
|---|---|---|
| `proc_args_new() -> ProcessArgs`, `proc_args_push(take a, arg: str) -> ProcessArgs` | alloc | build the list; `proc_args_len` counts it; push requires `proc_args_len(a) < 2^40` and adds one (R-6l-2) |
| `proc_run(program: str, args: Vec<String>, cwd: str, env_names: ProcessArgs, env_values: ProcessArgs, timeout_ms: i64, cap: i64, keep_stdin_open: bool) -> Result<String, i64>` | proc, alloc | blocking capture with a deadline and independent decoded UTF-8 byte limits (R-6l-7) |
| `proc_spawn_direct(program: str, args: ProcessArgs, cwd: str) -> Process` | proc, alloc | direct child only, null streams, closed stdin, must consume (R-6l-9) |
| `proc_spawn_detached(program: str, args: ProcessArgs, cwd: str) -> Process` | proc, alloc | new group, null streams, closed stdin, must consume (R-6l-8) |
| `proc_pid(p: Process) -> i64` | proc | borrowed child pid in 0..4294967295, zero if spawn failed |
| `proc_signal(pid: i64, group: bool, force: bool) -> Option<bool>` | proc | group or individual, KILL if force else TERM. Some(true) sent, Some(false) gone, None denied or indeterminate |
| `proc_alive(pid: i64) -> bool`, `proc_group_gone(pid: i64) -> bool` | proc | individual existence and confirmed group absence |
| `proc_signal_raw(pid: i64, group: bool, sig: i64) -> i64` | proc | 0 probe, 15 TERM, 9 KILL. Returns 0 success, 1 absent, 2 denied, 3 invalid or unknown |
| `proc_start_marker(pid: i64) -> Result<String, i64>` | proc, alloc | same-boot marker or Err(1) if unavailable |
| `proc_start_id(pid: i64) -> Result<String, i64>` | proc, alloc | opaque start identifier or Err(1) if unavailable |
| `proc_pause(ms: i64) -> ()` | proc | blocking poll delay in milliseconds, clamped to 0..50 |
| `proc_spawn(program: str, args: ProcessArgs, cwd: str) -> Process` | proc, alloc | no requires; ok and stdin open, or not ok with error 1 or 2. `cwd == ""` inherits |
| `proc_spawn_env(program: str, args: ProcessArgs, cwd: str, env_names: ProcessArgs, env_values: ProcessArgs) -> Process` | proc, alloc | same contract as `proc_spawn`; the child inherits the parent environment, then the pairs are set in order (last wins, no removal); unequal counts, empty name, `=` or NUL in a name, NUL in a value: error 1 |
| `proc_spawn_quiet(program: str, args: ProcessArgs, cwd: str) -> Process` | proc, alloc | same contract as `proc_spawn`; the child's stderr is the null device, so stream 2 holds no bytes and reaches end of file at the first read (R-6l-3) |
| `proc_spawn_env_quiet(program: str, args: ProcessArgs, cwd: str, env_names: ProcessArgs, env_values: ProcessArgs) -> Process` | proc, alloc | same contract as `proc_spawn_env`; stderr is the null device as in `proc_spawn_quiet` (R-6l-4) |
| `proc_write_str(take p, text: str)`, `proc_write_bytes(take p, data: [u8]) -> Process` | proc, alloc | requires ok and stdin open; writes everything |
| `proc_close_stdin(take p) -> Process` | proc, alloc | requires ok and stdin open; ensures stdin closed |
| `proc_read(take p, stream: i64, max: i64) -> Process` | proc, alloc | requires ok, stream 1 or 2, `1 <= max <= 2^40` (R-6l-1); next chunk of at most `max` bytes; EOF iff the chunk is empty |
| `proc_read_all(take p) -> Process` | proc, alloc | requires ok and stdin closed; the rest of both streams (bytes not delivered by earlier reads) |
| `proc_bytes(p, stream: i64) -> [u8]` | alloc | independent copy of a public buffer |
| `proc_wait(take p) -> Result<i64>`, `proc_kill(take p) -> Result<i64>` | proc, alloc | no requires; reap (kill first) and consume; `Ok(code)` or `Err(error)` |
| `proc_ok(p)`, `proc_error(p)`, `proc_stdin_open(p)`, `proc_eof(p, stream)`, `proc_size(p, stream)`, `proc_byte(p, stream, i)` | none | observers, usable in code and contracts; `proc_byte` requires `0 <= i < proc_size(p, stream)` and returns 0..255 |

`proc_error` is `0..6`: 0 none, 1 bad input (empty program, NUL, a Windows `.bat`/`.cmd` file, which is never
run), 2 spawn failed, 3 read, 4 write, 5 reap, 6 kill request. The first error is kept; a failed update closes
stdin and empties both buffers, so only `wait`/`kill` remain allowed. `Ok(7)` is exit code 7, not a failure; a
Unix signal exit is the negative signal number, a Windows code its unsigned 32-bit value. Both output pipes are
drained internally whichever stream is read, so a full stderr cannot hang a stdout reader. Observers never
query the OS: the same value always answers the same, and new output becomes visible only at the next effect
operation. Ordinary spawns provide no protocol deadlock, timeout or process tree handling; a wait returns at the reap of the direct child
whatever a descendant holds (R-6l-5).

- R-6l-7 All Windows process launches use CREATE_NO_WINDOW. Outside a Loop, `proc_run` borrows an
  argument vector, inherits cwd and environment with the overrides and validation of `proc_spawn_env`,
  and drains stdout and stderr on the calling thread. With `keep_stdin_open` true the child
  receives a pipe held open without input until the direct child's exit is observed or the call is
  cancelled, then closed so descendants that inherited it read EOF while output is still drained. False connects stdin to
  the null device (immediate EOF). No preconditions. The verifier gives a well-formed String on
  success or a code in 1..3 or 5..9 inclusive. Bad input (1) includes a timeout outside
  1..=2^40 milliseconds or a cap outside 0..=2^40 bytes. Errors 2, 3, 5 and 6 mean spawn, read,
  exit observation or reap, and kill failures. A single monotonic deadline starts after spawn
  and covers both output EOFs and direct child exit. Keep reading each stream until its last
  writer closes or the deadline expires, including output from descendants after direct exit.
  If both pipes close first, wait for the child within the same deadline. Block on readiness and
  exit notifications without periodic wakeups or pipe reader threads. Reap only after capture
  succeeds or after initiating cleanup on Unix. If direct exit was observed before the deadline
  but a pipe is still open at expiry, finish with that exit status and the output decoded so far.
  Otherwise an unobserved exit at expiry gives timeout (7).
  Each stream independently allows exactly cap bytes of decoded UTF-8, counting each replacement
  character as three bytes. Discard decoded stderr. Finish incomplete sequences at each stream's
  EOF, but discard an undecoded suffix on deadline cancellation. Exceeding either cap gives 8
  even after direct exit. At deadline or overflow, hard-kill the Unix group or Windows Job
  and reap the leader, including when the deadline yields a successful prefix.
  OS scheduling and cleanup can add latency. Unix descendants leaving the group can escape.
  Closing the Windows Job also ends remaining members on normal return, while Unix leaves
  surviving descendants alone on normal return.
  Nonzero or signal exit gives 9. Success returns stdout decoded as UTF-8 with replacement, with error 8 if
  decoding would exceed the String length bound. Tests [accept](tests/spec/r6l_7_run.pruv),
  [reject](tests/spec/r6l_7_run_error.pruv), [runtime](tests/runtime/g10p_run.pruv).
- R-6l-8 Detached spawn validates inputs like `proc_spawn` and has the same errors. Both public buffers
  start empty with EOF flags false. Stdin is closed even on success. Both reads immediately reach EOF.
  These process operations have no preconditions. OS observations are fresh, including the bounded pid.
  A start ID uses macOS BSD start seconds and microseconds, Linux boot ID and stat field 22, or Windows
  creation ticks. On Linux `proc_start_marker` reads only `/proc/<pid>/stat` and returns decimal field 22
  without consulting boot_id. Compare such markers only within one boot. Other platforms return
  the same value as `proc_start_id`. Compare like identifiers before signalling. An unreadable ID for a live pid
  leaves identity unknown. Checks are snapshots and do not make a later signal atomic.
  Unix uses a new process group, positive pid or negative group target, kill with signal zero for
  existence (EPERM counts as alive), ESRCH for absence and EPERM for denial. Invalid targets, including
  group 1 and nonpositive inputs, never broadcast or confirm absence. Windows starts suspended with
  CREATE_NEW_PROCESS_GROUP and CREATE_NO_WINDOW and assigns a kill-on-close Job before resuming.
  `proc_signal_raw` distinguishes success (0), ESRCH or confirmed absence (1), EPERM or Windows
  access denial (2) and any other failure (3), including invalid targets, unsupported signals
  and missing Jobs. Signal zero never delivers a signal. The other selectors are 15 and 9.
  On Windows both signal choices terminate forcibly. Group operations need the live Job in the same generated
  module. Missing Job means no delivery and no confirmation. Zero active processes confirms absence.
  `proc_kill` on a detached handle targets the group before reaping. After a poll reaps a Unix
  leader, automatic cleanup no longer signals its reusable group number. `proc_wait` reaps only
  the leader. Releasing the last Windows Job handle also terminates surviving members.
  Tests [accept](tests/spec/r6l_8_tree.pruv), [reject](tests/spec/r6l_8_stdin.pruv),
  [runtime](tests/runtime/g10p_tree.pruv).
- R-6l-9 Use `proc_spawn_direct` for a helper whose lifetime is independent of any descendants.
  It has the validation, errors, inherited environment, cwd and initial handle state of
  `proc_spawn_detached` (R-6l-8). All three streams use the null device. No pipes or collectors
  are created. Stdin is closed, both buffers start empty with EOF flags false and reads
  immediately reach EOF. There is no precondition. Unlike a quiet spawn it cannot exchange
  data. Unlike detached spawn it creates no process group and no Windows Job. Unix inherits
  the caller's group. Windows uses CREATE_NO_WINDOW without suspension or a new group.
  Wait, exit polling and kill cover only the direct child. Its PID does not identify a new
  group for signalling. Descendants receive no cleanup guarantee.
  Tests [accept](tests/spec/r6l_9_direct.pruv), [reject](tests/spec/r6l_9_stdin.pruv),
  [runtime and proof](tests/runtime/g10p_tree.pruv), [hand Rust](tests/g10_proc/detached.rs).
- R-6l-1 A `proc_read` whose `max` is not proved to be in `1..=2^40` is `verify/call_requires`. Tests:
  [accept](tests/spec/r6l_1_read_max_ok.pruv), [reject](tests/spec/r6l_1_read_max_zero.pruv).
- R-6l-2 `proc_args_push(take a, arg)` requires `proc_args_len(a) < 2^40` and ensures the count is one more; a
  push whose count bound is not proved is `verify/call_requires`. Tests:
  [accept](tests/spec/r6l_2_args_push_ok.pruv), [reject](tests/spec/r6l_2_args_push_unbounded.pruv).
- R-6l-3 `proc_spawn_quiet(program, args, cwd)` (L-gaps 14) spawns like `proc_spawn` but hands the child's stderr to
  the null device: nothing the child writes there reaches the parent's buffers or the parent's own stderr, and a
  large stderr write never blocks the child. Stream 2 is an empty stream: `proc_read(p, 2, max)` adds no bytes and
  sets `proc_eof(p, 2)`, and `proc_read_all` leaves `proc_size(p, 2) == 0`. The verifier gives it the `proc_spawn`
  contract (it does not assume the empty stream), and the handle is must-consume. In an event loop
  (`ev_add_process`) stream 2 is at end of file from the start: `ev_eof(l, slot)` turns true at the stdout read
  that reaches end of file, with no read of stream 2 (L-gaps 16, row 4.4za-QE), and the end event comes once
  stdout is drained, without waiting for the stream-2 reader. Code: both backends share `pruv_proc_spawn_in` with `Stdio::null()` for stderr, stream 2 as an
  already ended stream with no reader thread (`pruv_proc_ended`, SD-LANG-18 R27: hand Rust starts one stdout thread only), and a `quiet`
  flag that `pruv_ev_process` copies into the slot's stream-2 end; LLVM
  calls the shim `pruv_g6_proc_spawn_quiet`. Tests: [accept](tests/spec/r6l_3_quiet_ok.pruv), [reject](tests/spec/r6l_3_quiet_unchecked.pruv),
  [runtime](tests/runtime/g10p_r23_quiet.pruv), [event loop](tests/runtime/g10a_r23_quiet_ev.pruv),
  [eof without a stream-2 read](tests/runtime/g10a_r23_quiet_eof.pruv),
  [end event at once](tests/runtime/g10a_r23_quiet_exit.pruv),
  [leaked handle](tests/must_reject/g10p_quiet_unconsumed.pruv), [unchecked write](tests/must_reject/g10p_v_quiet_unchecked.pruv).
- R-6l-4 `proc_spawn_env_quiet(program, args, cwd, env_names, env_values)` (L-gaps 16, row 4.4za-EQ) is
  `proc_spawn_env` with stderr handed to the null device, the hand Rust `Command::env(..).stderr(Stdio::null())`:
  the environment pairs and their error 1 cases are those of `proc_spawn_env`, and stream 2 behaves as in R-6l-3
  (empty, at end of file from the start in an event loop). The verifier gives it the `proc_spawn` contract and
  the handle is must-consume. Code: `pruv_proc_spawn_env_quiet` calls `pruv_proc_spawn_in` with the pairs and
  `quiet`; LLVM calls the shim `pruv_g6_proc_spawn_env_quiet`. Tests: [accept](tests/spec/r6l_4_env_quiet_ok.pruv),
  [reject](tests/spec/r6l_4_env_quiet_unchecked.pruv), [runtime](tests/runtime/g10p_r24_env_quiet.pruv),
  [leaked handle](tests/must_reject/g10p_env_quiet_unconsumed.pruv),
  [unchecked write](tests/must_reject/g10p_v_env_quiet_unchecked.pruv).
- R-6l-5 **A wait does not follow a descendant (SD-LANG-18, R33).** `proc_wait`, `proc_kill`, `ev_proc_wait`,
  `ev_proc_wait_for` (when it ends the slot) and `ev_remove` reap the direct child, then wait at most 50 ms for both output
  streams to end. A stream still open after that is held by a descendant (a grandchild that inherited the pipe):
  its reader thread (and a stdin writer blocked on a pipe nobody reads) is left to end on its own, discarding what
  it reads, and the stream counts as ended, not failed. The hand Rust form `kill()` + `wait()` returns at the reap
  the same way. A stream that failed before then is still error 3; a stream that only sees the other stream's failure
  (the slot error is shared) is not joined while still open. The verifier contract does not change. Code:
  `pruv_proc_finish` / `pruv_proc_finish_stream(q, until)` (`PRUV_PROC_GRACE_MS`), a left reader is moved to a private
  queue (`PruvEvRx::detach`) so it never writes into a reused loop slot. Tests: [wait](tests/runtime/g10p_sdl18_orphan.pruv),
  [event loop wait](tests/runtime/g10a_sdl18_orphan.pruv) (the child exits 5 while a grandchild holds both pipes),
  [leaked handle still rejected](tests/must_reject/g10p_quiet_unconsumed.pruv),
  [failed stderr](tests/runtime/g10a_sdl18_orphan_err.pruv),
  [accept](tests/spec/r6l_5_wait_reaps.pruv), [reject](tests/spec/r6l_5_wait_then_close.pruv).
- R-6l-5b **A writer that missed its deadline gets no grace (SD-LANG-19).** When `ev_proc_write_for` returns at its
  deadline with the stdin writer still blocked in a piece (the half-close of rule 6 of G10-ASYNC-DEADLINE), the
  writer is left at once, the same way a held stream is left after the 50 ms grace of R-6l-5: it ends on its own when
  the child or the descendant holding stdin reads or exits. A later end of the slot (`ev_proc_wait`,
  `ev_proc_wait_for` including a zero timeout, `ev_remove`, `ev_close`) waits only for the output streams. The hand
  `write_all` on a timed-out writer thread is not joined either. A left writer that has already ended when the slot
  ends is still joined without waiting, so its panic stays code 8 (end audit). Values and the verifier contract do
  not change. Tests: [zero-time wait after a write timeout](tests/runtime/g10a_sdl19_write_timeout_wait.pruv) (the
  child exits 5, a grandchild holds only stdin; both backends), [panic of a left writer](tests/runtime/g10a_sdl19_left_writer_panic.pruv)
  (test hook `writer_left_panic`). Since SD-LANG-23 this rule applies only where the writer thread exists (not on
  unix, R-6l-5d).
- R-6l-5c **An end of a process slot waits for its stdin writer without a sleep poll (SD-LANG-22, R33 join poll).**
  When a slot that started a stdin writer thread (`ev_proc_write_for`) ends (`ev_proc_wait`, `ev_proc_wait_for` when
  it ends the slot, `ev_remove`, `ev_close`, the drop of the loop), the end tells the writer to stop, reaps the child as
  in R-6l-5 and then waits on the writer job's condvar until the writer marks itself done (its last step, also on a
  panic), at most the 50 ms grace (0 ms for a writer left by R-6l-5b). A writer that marked done is joined; one that
  has not when the grace runs out is left to end on its own (not joined; its thread ends when its write does), as
  G10-ASYNC-DEADLINE rule 7 says. The writer releases the child's stdin before it marks done. The hand drops the child's stdin and joins / waits without a sleep loop; the former
  form polled `is_finished` with `thread::sleep(1 ms)` and paid a 1 ms quantum on every close whose writer had not
  ended yet (34% of the codex runner samples in SHAPE-DIFF-27). Order, error codes (a writer panic is still code 8)
  and the verifier contract do not change. Code: `PruvEvJob.done`, `PruvEvWriterDone` (drop guard in
  `pruv_ev_writer`), `pruv_ev_end`; LLVM uses the same Rust runtime through the §6d shim. Tests:
  [close after a finished write](tests/runtime/g10a_sdl22_close_after_write.pruv) (test hook `slow_writer_end`: the
  writer ends 300 us after the end starts waiting; the fastest close stays under 1 ms and no loop thread outlives it:
  a sleep poll fails the first, a close that leaves the writer at once fails the second; both backends),
  [writer past the grace](tests/runtime/g10a_sdl22_close_past_grace.pruv) (hook `writer_past_grace`: the writer ends
  300 ms after the stop; the close returns after at least 50 ms and under 250 ms with the writer thread still alive),
  [accept](tests/spec/r6l_5c_write_then_remove.pruv), [reject](tests/spec/r6l_5c_remove_keeps_exit.pruv).
  Since SD-LANG-23 a slot has a writer thread only off unix (R-6l-5d); on unix the end has no writer to wait for.
- R-6l-5d **`ev_proc_write_for` writes on the caller thread on unix (SD-LANG-23, R30 / R31).** The hand writes the
  borrowed request with one `write_all` on its own thread. On unix the runtime does the same with a deadline: the
  child's stdin is switched to non-blocking for the call (`fcntl` `O_NONBLOCK`, the old flags restored after),
  `write` takes what the pipe accepts and `poll(POLLOUT)` waits for room until the deadline. The request is not
  copied (before: `data.to_vec()` into the writer job and a `to_vec` of every 4096-byte piece) and no thread is
  started; on a deadline or a write error stdin is dropped at once (the half-close of G10-ASYNC-DEADLINE rule 5), so
  nothing of the request outlives the call and no writer is left (SD-LANG-22 reverted R30 because a timed-out write
  kept the request alive in the writer). The bytes the pipe took before the deadline reach the child (before: at most
  the piece being written). The first write is always tried (so `timeout_ms == 0` succeeds for a request the pipe
  takes at once, where the writer thread half-closes); a later one (after a partial write, an interrupted call
  or a poll return) only before the deadline, so no write succeeds past it. A failed flag restore counts as a write
  error (half-close), so no non-blocking stdin outlives the call. `ev_proc_write` / `ev_proc_close_stdin` act on
  stdin directly. Windows writes on the caller thread too (R-6l-5g); other targets keep the
  writer thread of rule 6, with R-6l-5b and R-6l-5c. Error codes and the verifier contract do not change (only the `timeout_ms == 0` case above);
  LLVM uses the same Rust runtime through the §6d shim. Code: `pruv_ev_write_direct`, `pruv_ev_sys`,
  `pruv_ev_write_for`. Tests: [deadline keeps no copy](tests/runtime/g10a_sdl23_write_deadline_memory.pruv) (8 MiB
  to stdin a grandchild never reads: the heap peak grows by under 1 MiB, nothing stays alive, no thread; the writer
  build grows by 8 MiB; both backends), the unix branches of [writer panic](tests/runtime/g10a_r26_writer_panic.pruv),
  [left writer panic](tests/runtime/g10a_sdl19_left_writer_panic.pruv) and
  [writer past the grace](tests/runtime/g10a_sdl22_close_past_grace.pruv) (no thread, no code 8, no grace),
  [accept](tests/spec/r6l_5d_write_for_then_wait.pruv), [reject](tests/spec/r6l_5d_close_after_half.pruv).
- R-6l-5e **A loop process slot is read on the caller thread on unix (SD-LANG-24, R28 / R29).** The hand reads the
  child's stdout into its own buffer and wakes once per batch. On unix the runtime does the same: `ev_add_process`
  switches the child's output pipes to non-blocking (`fcntl` `O_NONBLOCK`) and starts no reader thread; `ev_wait`
  waits in `poll(POLLIN)` on them until its deadline or the next timer; `ev_proc_read_into` with nothing queued reads
  the pipe straight into `dst` (one `read`, no queue, no chunk allocation; before: a reader thread read a 64 KiB chunk,
  queued it under the mutex, woke the caller through the condvar, and the call copied it out again), and
  `ev_proc_read` reads at most 64 KiB into the shared buffer when nothing is queued (queued bytes are copied out as
  before, up to `max`). A read with nothing ready gives 0 bytes, as an empty queue did. The queue still takes bytes in four cases, each up to the 1 MiB cap per stream (`PRUV_EV_READ_CAP`):
  a hang-up is read once to tell data from end of file; a stream `ev_wait` reported ready twice with no read of it in between (a caller may
  poll once more before it reads; or one with bytes queued ahead) is read into the queue, so a stream left unread holds
  its child only at the cap, as the reader thread did; and bytes read while `ev_proc_wait_for` or a stdin write
  (`ev_proc_write`, `ev_proc_write_for`, R-6l-5d) waits. A read under 16 KiB is queued at its size (as
  `pruv_ev_chunk` did for the reader thread). A queue at the cap is still polled and reads one more byte (so a queue holds at
  most the cap plus one byte), so an end of file right at the cap is seen (the reader thread reported it with a full
  queue too). The end-of-slot drain (R-6l-5) stops at its 50 ms
  bound also while a descendant keeps writing. Queued bytes are always read before the pipe, so order,
  end of file (published only after queued bytes are drained), error code 7 and event kinds do not change. Reader
  threads stay where they are needed: off unix, on a target with no claimed `O_NONBLOCK` constant (below), for a
  stream with a test hook (`read1` / `read2` / `proc_io`), for a process read outside a loop (`proc_read`,
  `proc_read_all`, `proc_write` start them on first use), and in a loop that also has a socket, a listener or a
  thread-fed process (the next `ev_wait` starts the threads of its direct slots, so one condvar wait serves all
  slots). The rest of a direct pipe when the slot ends is read and dropped on the caller thread until the reap
  deadline, then (still held by a descendant) by a discard thread, as R-6l-5 drained it. The verifier contract does
  not change; LLVM uses the same Rust runtime through the §6d shim. Code: `pruv_ev_pipe_read`, `pruv_ev_pipe_fill`,
  `pruv_ev_probe`, `pruv_ev_read_queue`, `pruv_ev_wait`, `pruv_ev_direct_mixed`, `pruv_proc_start`,
  `pruv_proc_drain`. Tests: [values and order](tests/runtime/g10a_sdl24_direct_read.pruv) (end of file, a deadline
  with nothing more, a line written in two pieces 300 ms apart and a last line without a newline, the cap: 512 KiB
  per stream with stderr left unread arrives whole; 1.5 MiB holds stdout until stderr is read; exactly 1 MiB on both streams then exit frees the slot through
  `ev_proc_wait_for`; both backends), [drain bound](tests/runtime/g10a_sdl24_drain_busy.pruv) (hook `drain_busy`: every drain read returns
  bytes while a grandchild holds the outputs 3 s; `ev_close` ends within 1.5 s, the old drain took 3 s),
  [deadline keeps no copy](tests/runtime/g10a_sdl24_read_deadline_memory.pruv) (2 x 4 MiB read until a wait hits
  its deadline: the heap peak grows by under 112 KiB with a 64 KiB caller buffer, no thread; the reader-thread build
  grows by 350-400 KiB), [accept](tests/spec/r6l_5e_read_until_end.pruv),
  [reject](tests/spec/r6l_5e_read_after_close.pruv).
  **Other slots, failures and empty reads (SD-LANG-25, 19.49 audit).** While `ev_proc_wait_for` waits for one slot,
  or a stdin write waits for its pipe (also a write to a thread-read slot while another slot reads directly), the
  direct pipes of every other live process slot are read into their queues too (one read per stream per pass, up to
  the cap), as their reader threads would, so no other child is held at the pipe size; `ev_proc_wait` on a running
  child starts the reader threads of the other direct slots for the blocking wait. Direct reads go to a stack buffer,
  so a read that finds nothing allocates nothing. A `poll` that fails
  (not `EINTR`) is not retried at once: in `ev_wait` (also `ev_wait(0)`, whose look at a slot is a poll) the direct
  slots start their reader threads and the loop waits on
  the condvar from then on; in `ev_proc_wait_for` the slice is waited out. A direct slot whose reader thread cannot
  start (when its loop changes to threads, or at `ev_add_process` when its pipe cannot be made non-blocking) gets
  setup error 2 (not the read error 7 its dropped sender records; the first error of a slot stays), reported by the next `ev_wait` as a slot error event
  (kind 5; after any bytes already queued on the slot, which come first as data events; a loop closed with no
  wait in between gives the stream failure 8 from `ev_close`), not left with a stream nobody reads; a discard thread that cannot start at the end of a slot is reported
  (the stream fails) instead of taken as started. `ev_proc_read_into` with an empty `dst` reads the pipe once into the
  queue (bytes stay queued for the next read), so an empty destination still observes end of file. In the async runtime on unix
  (with `O_NONBLOCK`) a process read outside a loop starts its reader threads at its first proc operation (`proc_read`, `proc_read_all`, `proc_write`,
  `proc_wait`), not at spawn: a child that is never read by its parent can be held at the pipe size until then, as
  documented in G10_PROC_SPEC. `nfds_t` is `unsigned long` on Linux, Android, Solaris and illumos and `unsigned int`
  elsewhere. Code: `pruv_ev_wait_for`, `pruv_ev_write_slot`, `pruv_ev_direct_threads`, `pruv_ev_read_queue`,
  `pruv_proc_drain`, `pruv_ev_probe`, `pruv_ev_end`, `pruv_ev_pipe_fill`, `pruv_ev_sys::Nfds`. Tests: [poll failure](tests/runtime/g10a_sdl25_poll_fail.pruv) (hook
  `poll_fail`: every poll fails; the values and order of the direct-read test are unchanged, both backends),
  [thread start failure](tests/runtime/g10a_sdl25_direct_spawn_fail.pruv) (hook `direct_spawn_fail`, which drops the pipes and
  the thread senders as a failed spawn does: a listener plus a process slot; event 5 on the process slot within 1.5 s, `ev_close` gives 2, no thread left),
  [other slots and empty reads](tests/runtime/g10a_sdl25_direct_more.pruv) (a 2 MiB child gives at least 1 MiB at once
  after `ev_proc_wait_for` or `ev_proc_wait` on another slot and after a 300 ms stdin write to another slot; empty reads give no byte
  and see end of file), `cargo test --release` (`async_prelude_nonblock_targets`: MIPS / SPARC lines, `Nfds`).
  **Unix `O_NONBLOCK` per target (SD-LANG-24, SD-LANG-23 audit B).** The runtime's `fcntl` flag is a
  per-target constant, not the Linux value everywhere: Linux and Android `0o4000` (MIPS `0o200`, SPARC `0x4000`),
  the Apple and BSD targets `4`, Solaris and illumos `0x80`. On any other unix target the constant is 0, which means
  not claimed: `ev_proc_write_for` keeps the writer thread (R-6l-5b) and the output pipes keep their reader threads,
  so no wrong flag is ever set. Code: `pruv_ev_sys::O_NONBLOCK`. Tests: the R-6l-5d / R-6l-5e tests on the host
  target, `cargo test --release` (`async_prelude_nonblock_targets`).
- R-6l-5f **A reader-thread batch fills the queue up to the cap (SD-LANG-27).** When a process reader thread (a loop
  slot that keeps its threads, R-6l-5e) holds a batch larger than the room left under the 1 MiB queue cap of its stream,
  it queues the part that fits and keeps the rest until the caller reads, as the direct pipe read and the socket reader
  do. The kept part is split off into its own buffer, so a byte of a batch that crosses the cap is copied once more
  (an exception to R-6l-6's one copy, only at the cap). Before, it kept the whole batch, so a stream whose child wrote at least 1 MiB stopped one batch short of the cap
  (for example 1044480 = cap - 4096) and a read with no wait after `ev_proc_wait_for` saw less than the cap. Tests:
  `tests/runtime/g10a_sdl25_direct_more` (all three ways reach the full 1 MiB again). It runs with the test-only async
  hook `queue_len` (SD-LANG-28, SD-LANG-29; no code without it): `ev_proc_wait`, `ev_proc_wait_for` (when it ends the
  slot) and `ev_proc_write_for` record the longest stream queue of the loop under the loop lock where they return
  (`PRUV_HOOK_QUEUED`; an empty `ev_proc_write_for`, or one that fails its argument check (bad or closed slot, `ms` outside 0..=86400000), returns before the queue is touched and records nothing), so the bar counts the bytes queued when the step returned, not bytes a reader queued while
  later reads made room (SD-LANG-28 recorded it at the first read). Process reader threads send fixed 3000-byte batches
  (they read until 3000 bytes or end of file), so with 1048576 = 349 * 3000 + 1576 the batch that reaches the cap is
  split at any load on targets with the direct pipe read (the unix targets whose `O_NONBLOCK` is claimed, R-6l-5d: the reader thread starts with an empty slot 0 queue; elsewhere, including a unix target with no claimed `O_NONBLOCK`, the reader runs before the slot is added, so the test checks the split on the claimed targets only): 1576 bytes are queued and the 1424-byte remainder is kept; the first split records the remainder's
  length (`PRUV_HOOK_SPLIT`) and the test asserts 1424 after `ev_proc_wait`. The test then reads both streams to end of
  file (stderr is read and dropped) and checks that stdout gives exactly the child's 2 MiB with every byte equal to the
  child's byte at that offset, so the remainder arrives once and in order after the cap was read. With the old
  whole-batch wait the test fails (the queue stops at 349 * 3000 = 1047000).
  **Ordering hook for the transport exit window (SD-LANG-27, test only).** The compile-time async hook `exit_timer`
  (PRUV_ASYNC_TEST_HOOK, spec field `"async_hook"`) makes the loop's earliest timer due (with every timer due within
  1 s of it, so tests put their timers at least 1 s apart; which of two such close timers reports first is not
  tested) and waits up to 5 s for the
  waited child to exit at the start of every `ev_proc_wait_for`, so the child's exit and that timer are both present in
  the same 10 ms wait. Without the hook the line is not emitted (no code, no cost). With it, bench/l3/pkgs/transport
  `receive` after end of file gives -4 (child exited, exit code kept) for the overall timer (ready) and for the
  initialize timer (MCP init window, not ready), and a poll right after still reports that timer (-1 / -2). No
  language rule changes: `ev_proc_wait_for` keeps its `proc` effect. Tests: `tests/runtime/g10a_sdl27_transport_order`
  (manifest with the transport package, both backends), `tests/must_reject/sdl27_wait_for_effect` (`effect/missing_effect`),
  [accept](tests/spec/r6l_5f_wait_for_accept.pruv), [reject](tests/spec/r6l_5f_wait_for_effect.pruv).
- R-6l-5g **`ev_proc_write_for` writes on the caller thread on windows too (SD-LANG-36, R30 / R31).** The hand
  (bench/l3/codex/hand/codex.rs) writes the request with `write_all` on the caller thread on every target and reads the
  child's stdout on a reader thread on every target. On windows the runtime now writes like R-6l-5d: std opens the
  runtime's end of a piped stdin with `FILE_FLAG_OVERLAPPED`, so each `WriteFile` is overlapped and the call waits on
  its event until the deadline; a write still pending then is cancelled (`CancelIoEx`) and always waited out
  (`GetOverlappedResult`) before the borrowed bytes are released, and stdin is half-closed at once. The wait time is
  recomputed from the deadline after each pending write; a missed deadline (`WAIT_TIMEOUT`) always gives code 2 with
  the half-close, and a failed wait or write gives 1. The request is not
  copied (before: `data.to_vec()` into the writer job) and no writer thread is started or left. The first write is
  always tried and a later one only before the deadline, as on unix. R29 stays: the windows output pipes keep their
  reader threads (the hand uses one there too), so the direct read of R-6l-5e stays unix only, and a child that
  answers while the write waits is drained by them. Error codes and the verifier contract do not change. Code:
  `pruv_ev_win`, `pruv_ev_write_direct`, `pruv_ev_write_for` (`#[cfg(windows)]`); other non-unix targets keep the
  writer thread. Tests (windows lane, rust back end): the `any(unix, windows)` branches of
  [deadline keeps no copy](tests/runtime/g10a_sdl23_write_deadline_memory.pruv) (heap peak under 1 MiB for 8 MiB, no
  thread), [writer panic](tests/runtime/g10a_r26_writer_panic.pruv),
  [left writer panic](tests/runtime/g10a_sdl19_left_writer_panic.pruv),
  [writer past the grace](tests/runtime/g10a_sdl22_close_past_grace.pruv) and
  [write_for](tests/runtime/g10a_r24_write_for.pruv), `tests/must_reject/sdl36_write_for_then_write` (`verify/call_requires`),
  [accept](tests/spec/r6l_5g_write_for_then_write.pruv), [reject](tests/spec/r6l_5g_write_after_half.pruv).
- R-6l-5h **Windows lane check of the process write rows (SD-LANG-38).** R-6l-5b and R-6l-5g hold on windows as
  written; no runtime change. The `orphan_in` mode of the process test child now clears the inherit flag of its stdout
  and stderr handles (`SetHandleInformation`) before it spawns the grandchild, so the grandchild inherits only stdin,
  as the fixture says and as close-on-exec gives on unix (std spawns with handle inheritance on, so before the
  grandchild held the stdout pipe and the slot ended only when it exited). The `close_stdout` mode closes the standard
  output handle on windows too (it was a no-op there). With these the windows lane runs
  [zero-time wait after a write timeout](tests/runtime/g10a_sdl19_write_timeout_wait.pruv) (< 70 ms),
  [wait keeps stdin](tests/runtime/g10a_sdl18_wait_keeps_stdin.pruv) and the write-only elapsed check of
  [deadline keeps no copy](tests/runtime/g10a_sdl23_write_deadline_memory.pruv) (< 1 s for an 8 MiB request that the
  grandchild never reads; it is now checked on windows too). That check fails if the runtime's end of the stdin pipe
  were not opened with `FILE_FLAG_OVERLAPPED` (a blocking `WriteFile` would not return at the deadline), so it is the
  test of that assumption of R-6l-5g. The verifier contract does not change: the existing
  [accept](tests/spec/r6l_5g_write_for_then_write.pruv) / [reject](tests/spec/r6l_5g_write_after_half.pruv) and
  `tests/must_reject/sdl36_write_for_then_write` (`verify/call_requires`) stay the rule tests.
- R-6l-6 **Received bytes move as whole read buffers (SD-LANG-19, R28 / R29).** A loop reader thread (process
  stream or socket) reads into a 64 KiB buffer and queues that buffer itself (a read of under 16 KiB is copied into
  a fitting one instead, so a short read does not hold 64 KiB); `ev_read` / `ev_proc_read` / the read-into forms copy
  from the queued chunks into the caller's buffer, and a collector `recv` takes a whole chunk. So a byte of a full
  read is copied once after the read, as the hand `BufReader` + `extend_from_slice` does; a byte of a short read
  (under 16 KiB) is copied twice. The 1 MiB in-flight cap (`PRUV_EV_READ_CAP`) counts bytes per output stream of a
  process slot, as before (at most 16 full chunks of one stream, plus one byte on a direct pipe, R-6l-5e); a queue a collector gathered before the slot is
  attached is handed over whole and may already hold more. Values, event order and the verifier contract
  do not change; the runtime g10a / g10n / g10p groups and the proc consumers' piece tests are the tests.
  Since SD-LANG-24 a unix loop process slot has no reader thread (R-6l-5e); sockets and the other cases keep this path.

```
pub fn version(program: str, cwd: str) -> Result<i64> ! proc, alloc
{
  let mut args: ProcessArgs = proc_args_new();
  args = proc_args_push(move args, "--version");
  let mut p: Process = proc_spawn(program, args, cwd);
  if !proc_ok(p) { return proc_wait(move p); }
  p = proc_close_stdin(move p);
  if !proc_ok(p) { return proc_kill(move p); }
  p = proc_read_all(move p);
  if !proc_ok(p) { return proc_kill(move p); }
  let out: [u8] = proc_bytes(p, 1);
  return proc_wait(move p);
}
```

Rust uses `pruv_Process`/`pruv_ProcessArgs` and reader threads; LLVM uses opaque pointers and the same Rust
runtime in the §6d shim emitted with `--rust-bindings`. `--emit exe|obj` rejects proc programs with
`codegen/foreign_target`. Functions with `Process` parameters are internal only, so their contracts are proved,
never checked at run time. Run on macOS and Linux (CI) and on Windows (`tests/g10_proc/windows.py`, manual).

## 6m. TCP sockets: net (G10)

Full contract: `docs/G10_NET_SPEC.md`. Tests: `tests/g10_net/`, `tests/runtime/g10n_r*`.

`net` is the effect for blocking TCP, independent of `io`, `fs`, `proc` and `alloc`. `Socket` (a connection) and
`Listener` (a bound server port) are owned types with the `File` placement rules, and both are **must-consume**
like `Process`: every handle, including a failed one, must end in `net_close` or `net_listener_close`.

| Operation | Effects | Meaning / contract |
|---|---|---|
| `net_listen(host: str, port: i64) -> Listener` | net, alloc | requires `0 <= port <= 65535` (0 = OS-chosen); ok and `net_listener_port` the bound port, or error 1 or 2 and port 0 |
| `net_accept(l: Listener) -> Socket` | net, alloc | borrows `l`; requires `net_listener_ok(l)`; ok and write-open, or error 5. Blocks |
| `net_connect(host: str, port: i64) -> Socket` | net, alloc | requires `1 <= port <= 65535`; ok and write-open, or error 1 or 2 |
| `net_write_str/write_bytes(take s, ...) -> Socket` | net, alloc | requires ok and write-open; writes everything |
| `net_shutdown_write(take s) -> Socket` | net, alloc | requires ok and write-open; half-close, reading continues |
| `net_set_timeout(take s, ms: i64) -> Socket` | net, alloc | requires ok, `0 <= ms <= 86400000` (0 = none); read and write timeout |
| `net_read(take s, max: i64) -> Socket` | net, alloc | requires ok, `1 <= max <= 2^40` (R-6m-1); next chunk of at most `max` bytes; EOF iff the chunk is empty |
| `net_read_all(take s) -> Socket` | net, alloc | requires ok; the bytes up to EOF not delivered by earlier reads |
| `net_bytes(s) -> [u8]` | alloc | independent copy of the public buffer |
| `net_close(take s)`, `net_listener_close(take l) -> Result<i64>` | net, alloc | no requires; release; `Ok(0)` or `Err(first error)` |
| `net_ok(s)`, `net_error(s)`, `net_write_open(s)`, `net_eof(s)`, `net_size(s)`, `net_byte(s, i)`, `net_listener_ok(l)`, `net_listener_error(l)`, `net_listener_port(l)` | none | observers, usable in code and contracts; `net_byte` requires `0 <= i < net_size(s)` and returns 0..255 |

`net_error` is `0..6`: 0 none, 1 bad input (empty host, NUL), 2 connect or listen failed, 3 read, 4 write,
shutdown or set_timeout, 5 accept, 6 a timeout set by `net_set_timeout` expired. The first error is kept; a
failed update closes the write side and empties the buffer, so only `net_close` remains allowed. Observers never
query the OS: data becomes visible only at the next effect operation. `net_read_all` does not close the write
side; a peer that waits for our EOF needs `net_shutdown_write` first. TLS, UDP, HTTP, DNS, async and
multiplexing are not part of this slice.

- R-6m-1 A `net_read` whose `max` is not proved to be in `1..=2^40` is `verify/call_requires`. Tests:
  [accept](tests/spec/r6m_1_read_max_ok.pruv), [reject](tests/spec/r6m_1_read_max_zero.pruv).

```
pub fn ask(host: str, port: i64, q: [u8]) -> Result<i64> ! net, alloc
  requires 1 <= port && port <= 65535
{
  let mut s: Socket = net_connect(host, port);
  if !net_ok(s) { return net_close(move s); }
  s = net_write_bytes(move s, q);
  if !net_ok(s) { return net_close(move s); }
  s = net_shutdown_write(move s);
  if !net_ok(s) { return net_close(move s); }
  s = net_read_all(move s);
  let answer: [u8] = net_bytes(s);
  return net_close(move s);
}
```

Rust uses `pruv_Socket`/`pruv_Listener` over `std::net`; LLVM uses opaque pointers and the same Rust runtime in
the §6d shim emitted with `--rust-bindings`. `--emit exe|obj` rejects net programs with
`codegen/foreign_target`. Functions with `Socket` or `Listener` parameters are internal only, so their contracts
are proved, never checked at run time. Run on macOS and Linux (CI) and on Windows (`tests/g10_net/windows.py`,
manual), over the loopback.

## 6n. Readiness loops: async (G10)

`Loop` is an owned, fixed-capacity readiness multiplexer for sockets, listeners, child processes and one-shot
timers. Declare `! async` for loop operations; `alloc` is also required (except `ev_refresh`, R-6r-4c). Socket operations additionally need
`net`, process operations need `proc`, and `ev_remove` / `ev_close` require both. `async` is forbidden in `par`.

| Operations | Meaning |
|---|---|
| `ev_new(cap)` | Create 1..4096 slots; no worker starts until a resource is added |
| `ev_add_socket`, `ev_add_listener`, `ev_add_process` | Consume the loop and resource, returning a loop; `ev_last` is the lowest free slot |
| `ev_add_timer(l, ms)` | Add a one-shot timer, 0..86400000 ms |
| `ev_wait(l, timeout_ms)` | One event; -1 waits indefinitely, 0 polls, otherwise at most 86400000 ms |
| `ev_wait_until(l, d)` | One event, or no event once the clock reading reaches `d` (`d <= ev_now_ms(l) + 86400000`); refreshes the reading (R-6r-4a) |
| `ev_refresh(l)` | Refreshes the stored monotonic reading without waiting or taking an event (R-6r-4c) |
| `ev_read(l, slot, max)`, `ev_proc_read(l, slot, stream, max)` | Nonblocking read into the shared public buffer; stream is 1 (stdout) or 2 (stderr); max is 1..2^40 |
| `ev_read_into(take l: Loop, slot: i64, inout dst: [u8], inout n: i64) -> Loop` | Nonblocking read from a socket slot into the caller's buffer |
| `ev_proc_read_into(take l: Loop, slot: i64, stream: i64, inout dst: [u8], inout n: i64) -> Loop` | Nonblocking read from a process slot into the caller's buffer; stream is 1 (stdout) or 2 (stderr) |
| `ev_write`, `ev_proc_write` | Write all bytes to a write-open slot; may block |
| `ev_shutdown_write`, `ev_proc_close_stdin` | End writes while keeping reads available |
| `ev_accept(l, slot)` | Nonblocking accept; `ev_last == -1` if nothing is pending |
| `ev_proc_wait(l, slot)` | Wait and reap (kill a failed slot), free the slot, publish `ev_exit` |
| `ev_proc_wait_for(l, slot, timeout_ms)` | Wait at most 0..86400000 ms with stdin left as it is; if the child exited and its outputs ended, act as `ev_proc_wait` (kind becomes 0, stdin closed), else keep the slot (kind 3, `ev_write_open` and `ev_exit` unchanged). Stdin closes only on `ev_proc_close_stdin`, a failed `ev_proc_write_for`, or when the slot ends (R-6n-1) |
| `ev_proc_write_for(l, slot, data, timeout_ms)` | Write with a deadline; on a deadline or a closed pipe stdin is half-closed (`ev_write_open` false) and the slot stays usable, not failed |
| `ev_remove(l, slot)` | Cancel, join workers and free a non-free slot |
| `ev_close(l)` | Consume the loop and end all slots; `Ok(number ended)` or `Err(code)` |
| `ev_ok`, `ev_error`, `ev_cap`, `ev_count`, `ev_last`, `ev_exit` | Observe the last published state |
| `ev_now_ms` | The stored monotonic ms reading (set by `ev_new`, refreshed by `ev_wait_until` and `ev_refresh`; R-6r-4a, R-6r-4c) |
| `ev_kind`, `ev_eof`, `ev_write_open` | Observe an in-range slot: kind 0 free, 1 socket, 2 listener, 3 process, 4 timer |
| `ev_event_slot`, `ev_event_kind` | Last event: 0 timeout, 1 data, 2 accept, 3 end, 4 timer, 5 slot error |
| `ev_size`, `ev_byte`, `ev_bytes` | Buffer size, in-range byte, and independent owned byte copy |

All updates take `move l` and return the next loop. Except `ev_new`, `ev_close` and `ev_refresh` (R-6r-4c),
operations require `ev_ok(l)`.
Check the slot kind, range, capacity and write-open state before the relevant operation. An add consumes its resource
even on failure. `Loop` cannot be copied, stored in a container or exposed in a host entry; every normal path must
consume it with `ev_close` or transfer it to another owner. Observers read snapshots, never the OS. A byte copy survives
later updates and close. Reads publish EOF only after queued bytes are drained; size zero alone means nothing yet.
The `*_read_into` operations copy up to `len(dst)` queued bytes into `dst[0..n)`, leaving the rest of
`dst`, its length, and the shared public buffer unchanged on a valid call. They set `n` to the number
copied and guarantee `0 <= n <= len(dst)`. An empty queue (on unix a direct process pipe with nothing ready,
R-6l-5e), an empty destination, or a failed slot produces zero bytes. On a drained stream they publish EOF or a pending read error as the corresponding
`ev_read` or `ev_proc_read` does. Check `ev_eof` for EOF, which for a process requires both streams
to have been observed drained at end of stream. A return count of zero alone does not indicate EOF.
Wait scans round-robin, reports one event, and frees fired timers. End and error events are reported once.

- R-6n-1 **A bounded process wait keeps stdin (SD-LANG-18, SD21-G1).** `ev_proc_wait_for` does not close the child's
  stdin: a child that ends its stdout but waits for stdin end before exiting stays alive, the slot stays kind 3 with
  `ev_write_open` unchanged, and the caller sees its own deadline (Rust: `Child::try_wait` with stdin kept, then a
  sleep). Stdin closes on `ev_proc_close_stdin`, on a failed `ev_proc_write_for`, or when the slot ends (`ev_proc_wait`,
  a `ev_proc_wait_for` that frees it, `ev_remove`, `ev_close`). Tests: [accept](tests/spec/r6n_1_wait_for_keep.pruv),
  [reject](tests/spec/r6n_1_wait_for_closes.pruv).
- R-6n-2 **A process end event follows the drained outputs (SD-LANG-34, gap SD26-END).** `ev_wait` reports the end
  event (kind 3) of a process slot only after both output queues are empty and both streams have ended, so no byte
  of that slot is read after its end event, and the first `ev_proc_read` / `ev_proc_read_into` of each stream after it
  returns zero bytes and publishes EOF (`ev_eof` true once both are read); a later `ev_wait(l, 0)` reports no event
  for the slot (end events are reported once). This is the host order on every target (Rust shim, also used by LLVM).
  A loop that keeps a "draining after end" flag therefore sees the same packets as one that stops at the end event
  on every real host; only the test-only `end_defer` hook (R-6n-2a) tells the two apart.
  The order is a run-time host property, not a proof fact: the verifier does not assume that a read
  after the end event is empty (`verify/assert`). Tests: [runtime](tests/runtime/g10a_sdl34_end_order.pruv) (both back ends,
  `--no-verify` as the other `g10a_` cases), [accept](tests/spec/r6n_2_end_order.pruv),
  [not proved](tests/spec/r6n_2_end_order_not_proved.pruv).
- R-6n-2a **Test-only end-defer hook (SD-LANG-37, gap SD26-END).** A build with the compile-time test switch
  `PRUV_ASYNC_TEST_HOOK=end_defer` (runtime spec field `"async_hook": "end_defer"`; G10_ASYNC_SPEC 5.8) changes one
  host step: the first empty `ev_proc_read` / `ev_proc_read_into` of each process stream after that slot's end event
  returns zero bytes without publishing the stream's end (once per slot index and stream per program run); the next
  read of that stream publishes it as R-6n-2. The end event is still reported once, so a loop that stops reading at
  the end event and waits again sees no event and no EOF, while a loop that keeps draining reaches EOF; a fixture can
  so check that a program drains after the end event. Only an end not yet published is deferred: a read of a drained
  stream that has already ended before the end event (the child closed it early) publishes that end there, so the
  fixtures read a stream only while its bytes are outstanding. Without the switch the generated code holds no hook line (no
  cost in normal builds), and the hook is not a program function (`type/unknown_fn`). Both back ends (the LLVM host
  driver uses the same Rust host). Tests: [runtime](tests/runtime/g10a_sdl37_end_defer.pruv) (both back ends; its
  generated Rust holds the hook line, `g10a_sdl34_end_order`'s does not), [runtime slots 0 and
  32](tests/runtime/g10a_sdl37_end_defer_slots.pruv) (each slot index and stream defers once; `ev_proc_read_into`),
  [reverse order](tests/runtime/g10a_sdl38_end_defer_rev.pruv) (SD-LANG-38: stream 2 read first, so stream 1's own bit
  is checked),
  [must_reject](tests/must_reject/sdl37_end_defer_not_program.pruv).

Error codes: 1 internal (including invalid input), 2 setup (worker spawn, descriptor clone, timeout reset), 3 read, 4 write, 5 write timeout, 6 accept, 7 process I/O, 8 reap.
Slot failures leave the loop usable and require removing that slot; spawn failure makes the loop failed, so close it.
Close preserves the first published failure, even after its slot is removed. Runtime contract violations exit 101.
Writes may block (accepted sockets have no write timeout; process writes can use `ev_proc_write_for`); this is readiness multiplexing, without `async fn` / `await`.
LLVM uses the Rust shim; native `--emit exe|obj` requires the Rust host build and reports `codegen/foreign_target`.

```pruv
fn timer() -> i64 ! async, net, proc, alloc {
  let mut l: Loop = ev_new(1);
  l = ev_add_timer(move l, 50);
  l = ev_wait(move l, -1);
  let r: Result<i64> = ev_close(move l);
  match r { Ok(n) => { return n; } Err(e) => { return -e; } }
}
```

## 6o. Opaque predicates: opaque fn, reveal, opaque_total (L3 P13o)
```
pub opaque fn good(a: [i64], i: i64) -> bool
{ return 0 <= i && i < len(a) && a[i] > 0; }

pub fn read(a: [i64], i: i64) -> i64
  requires good(a, i)
  ensures result > 0
{
  reveal good;
  return a[i];
}
```
- R-6o-1 **Declaration.** `opaque fn` (or `pub opaque fn`) declares a predicate that follows the rules for user
  functions in contracts (section 6, L3 P06) and returns `bool`. Any other result type is `type/opaque_signature`.
- R-6o-2 **Callers see a symbol.** In every proof query an application `F(args)` is an uninterpreted `bool` symbol:
  facts that only carry it along (from `requires` to `ensures`, between equal arguments) need nothing more, and a
  code call of `F` gets no body fact (R-6-1). A proof that needs the body fails with the code of the failed
  obligation (such as `verify/index_oob`) and a hint "opaque F is not revealed here; add reveal F; ...". One
  exception: an application whose arguments mention a variable bound by an enclosing `forall`/`exists`/`count` is
  its body instead of a symbol (an equation `F(args) == body` cannot mention a bound variable), so such a proof does
  not need `reveal`; this is sound because the body is total (R-6o-4). Opaque calls inside that body stay symbols
  unless their own arguments mention a bound variable, in which case the same exception expands them too. At run
  time (contract checks under `--no-verify`, host-entry `requires`) the body is evaluated as usual.
- R-6o-3 **`reveal F;`** is a statement in a function body; `F` is resolved like a call path. From that point on the
  current proof path, applications of `F` equal its body. It does not reveal opaque functions that `F` calls. A
  target that is not an opaque function is `type/reveal_target`.
  The equation `F(args) == body` holds everywhere (both are total, R-6o-4), so it is assumed unguarded. Facts the
  body's evaluation adds about its values (such as the UTF-8 facts of the `str` values it reads, R-6b-3) hold only
  where the application is evaluated: the verifier keeps the path guard of every occurrence of an application and
  assumes those facts under that guard, both at once and when a later `reveal` adds the equation (LG30, G-LG29-1;
  [test](tests/runtime/lg30_opq_guard.pruv)). An occurrence inside a quantifier keeps the enclosing bound variables
  with its guard, so a later `reveal` assumes the facts for every value of them under the guard. The range of an
  enclosing quantifier is not part of the guard (G-LG30-3).
- R-6o-4 **`opaque_total`.** Each opaque body is proved defined (no out-of-range index, overflow or division fault)
  for every argument, with no `requires` and no range assumption on its parameters, so a symbol never stands for an
  undefined value. A body that is not total is `verify/opaque_total`; guard reads with `&&` as above.

- R-6o-5 **`opaque pred fn`** (L-gaps 24) declares an opaque contract-only predicate: its body follows the `pred fn`
  rules (section 6, R-6-2: it may quantify and `count`, and code cannot call it, `type/pred_in_code`) and R-6o-1..4
  hold as for `opaque fn` (a symbol until `reveal`, the body proved total). It exists so a contract can name a
  quantified fact that callers carry without reading it. After verification every application is replaced by its
  body like any contract-only predicate, so no code is generated for it.

Tests: [accept](tests/spec/r6o_1_opaque_bool.pruv) (all four rules), [accept R-6o-5](tests/spec/r6o_5_opaque_pred.pruv),
[accept R-6o-5 zero-arg count](tests/spec/r6o_5_pred_count0.pruv), [run-time entry check](tests/runtime/lg24_opq_pred_entry.pruv);
reject [R-6o-1](tests/spec/r6o_1_opaque_i64.pruv), [R-6o-2](tests/spec/r6o_2_no_reveal.pruv),
[R-6o-3](tests/spec/r6o_3_reveal_target.pruv), [R-6o-4](tests/spec/r6o_4_total.pruv),
R-6o-5 [code call](tests/spec/r6o_5_pred_code_call.pruv), [no reveal](tests/spec/r6o_5_pred_no_reveal.pruv),
[not total](tests/spec/r6o_5_pred_total.pruv),
[recursive](tests/spec/r6o_5_pred_recursive.pruv), [captured argument](tests/spec/r6o_5_pred_capture.pruv),
[captured through a nested call](tests/spec/r6o_5_pred_capture_nested.pruv).

- R-6o-7 **`lemma fn` (SD-LANG-9, gap 51).** `lemma fn name(params) -> () requires .. ensures .. [decreases ..] { body }`
  (or `pub lemma fn` in a non-root module) declares a proof-only function. Its body is checked and verified like any
  function body (`verify/ensures` when it does not prove its `ensures`), and a caller proves its `requires`
  (`verify/call_requires`) and then assumes its `ensures`, as for any call. After verification the lemma and every call
  of it are removed, so no code is emitted (Rust and LLVM). Removal does not change a verified run because:
  the signature returns `()`, declares no effects (so the body cannot allocate, `effect/missing_effect`) and has no
  `inout` or `take` parameter, no type parameter, cost clause or `opaque` marker, is not `main` and is not a root
  `pub lemma fn` (a host entry): all `type/lemma_signature` (a signature that also breaks a general rule can report that
  rule first, such as `type/foreign_move` for `take x: i64`; `opaque lemma fn` and `lemma opaque fn` are
  `parse/syntax`); a lemma body calls only lemmas and builtins without effects (`type/lemma_call`; a ghost
  initializer in a lemma body may also call effect-free functions, R-6-5b), while its contracts
  call what any contract may; a call of a lemma is a whole expression statement `name(..);` (in a contract, an
  `assert`, a `par` block or a value position it is `type/lemma_call`, unless the value position already breaks a
  general rule such as `type/unit_let` or `type/return_type`), and a lemma is never a callback value
  (`type/lemma_call`; `type/closure_position` where the parameter has a closure type such as `FnMut`); its arguments are places, integer and bool literals, operators and `len(..)` only
  (`type/lemma_argument`), so dropping them drops no call, and the verifier proves each of them free of faults
  (`verify/index_oob`, `verify/div`, `verify/overflow`). Under `--no-verify` nothing is proved, so lemmas are not
  removed: each call stays an ordinary call whose `requires` and arguments are checked at run time, and a lemma the
  verifier would reject (such as a `while` whose `decreases` does not decrease) runs as written. The one exception is
  a lemma call with an argument that reads a ghost local (R-6-5): that argument is erased, so the call is erased too. In a verified run every lemma
  terminates: a `while` carries its mandatory `decreases`, a `for` has its generated measure, and a recursive lemma
  needs a `decreases` clause (`type/recursive_decreases`), which makes a
  recursive lemma an induction proof. `lemma` stays an ordinary name elsewhere. Proof story: the call is the usual
  call rule (assert `requires`, assume `ensures`); the assumed fact is sound because the body was proved for every
  argument meeting `requires` and terminates. Tests: [runtime, both backends, no code](tests/runtime/r6o_7_lemma.pruv),
  [runtime, `--no-verify` keeps the checked call](tests/runtime/r6o_7_lemma_nv.pruv), [pred in a contract](tests/spec/r6o_7_pred_contract.pruv),
  [induction](tests/spec/r6o_7_lemma_induction.pruv), rejected: [assert](tests/spec/r6o_7_value_use.pruv),
  [signature](tests/spec/r6o_7_signature.pruv), [call argument](tests/spec/r6o_7_argument.pruv), [result](tests/must_reject/sdl9_lemma_result.pruv),
  [effect](tests/must_reject/sdl9_lemma_effect.pruv), [inout](tests/must_reject/sdl9_lemma_inout.pruv),
  [allocation](tests/must_reject/sdl9_lemma_alloc.pruv), [host entry](tests/must_reject/sdl9_lemma_host.pruv),
  [main](tests/must_reject/sdl9_lemma_main.pruv), [callback](tests/must_reject/sdl9_lemma_callback.pruv),
  [contract](tests/must_reject/sdl9_lemma_contract.pruv), [par](tests/must_reject/sdl9_lemma_par.pruv),
  [body call](tests/must_reject/sdl9_lemma_body_call.pruv), [argument](tests/must_reject/sdl9_lemma_argument.pruv),
  [false ensures](tests/must_reject/sdl9_lemma_false.pruv), [recursion](tests/must_reject/sdl9_lemma_recursive.pruv),
  [requires](tests/must_reject/sdl9_lemma_requires.pruv).
- R-6o-8 **block-scoped reveal (SD-LANG-10, gap 52).** `reveal F, G in { .. }` reveals each named opaque function
  (R-6o-3; a name that is not an opaque function is `type/reveal_target`) only up to the block's closing `}`: inside
  the block applications of `F` equal its body as after `reveal F;`, and at the block's end, on every path that
  reaches it, the verifier drops the equations (and the facts their evaluation added) of the functions the block
  revealed, so later obligations see `F` as a symbol again. Facts proved inside the block (an `assert`, a call's
  `ensures`, an assignment) stay. A function already revealed when the block starts stays revealed after it; in nested
  blocks only the block that revealed a function hides it. A path that leaves the block by `return` or `?` ends there;
  a `break` / `continue` that leaves the block hides the functions it revealed on that edge too (SD-LANG-11), so the
  loop's exit and next iteration see them as symbols. The end drops one occurrence of each fact the block's equations
  pushed: an equal fact from before the block (a `requires`) and the equation of a function revealed before the block
  (even when met while evaluating a scoped function's body) stay, and so does the equation of a function an
  enclosing block revealed that was met while the inner block's function body was evaluated (SD-LANG-19, A2: it
  belongs to the enclosing block and leaves at that block's end). A `return`, `break` or `continue` may be the block's
  last statement (it ends the enclosing statements as if written in place; a `let .. else` block ending so diverges); a
  statement after a block that ends with `break` / `continue` is `type/loop_jump_unreachable` (after `return` it is
  accepted, as after a plain `return`). The block
  is proof-only: Rust and LLVM emit its statements in place with no block of their own, so a `let` (or `let .. else`)
  directly in it is `parse/syntax` (the binding would outlive the block); statements nested in an `if`, `match` or
  loop inside it are ordinary. `reveal F, G;` without `in { }` is `parse/syntax` (one name per plain `reveal`).
  Proof story: dropping hypotheses only weakens a path, and each fact kept was proved while the equations held.
  Tests: [accept](tests/spec/r6o_8_reveal_block.pruv), [runtime, both backends, no code](tests/runtime/r6o_8_reveal_block.pruv),
  rejected: [scope end](tests/spec/r6o_8_scope_end.pruv), [scope end on an `if` path](tests/must_reject/sdl10_reveal_block_after.pruv),
  [let in the block](tests/must_reject/sdl10_reveal_block_let.pruv), [target](tests/must_reject/sdl10_reveal_block_target.pruv),
  [several names without a block](tests/must_reject/sdl10_reveal_list_no_block.pruv),
  [statement after a block ending in break](tests/must_reject/sdl11_reveal_block_jump_then_stmt.pruv),
  [break leaves the scope](tests/must_reject/sdl11_reveal_block_break_scope.pruv),
  [plain reveal on another path](tests/must_reject/sdl11_reveal_block_branch_leak.pruv) (the kept facts are per path);
  accepted tail jumps and kept facts: [runtime, both backends](tests/runtime/sdl11_reveal_block_tail.pruv),
  [let .. else](tests/runtime/sdl11_reveal_let_else.pruv); nested blocks (SD-LANG-19): [outer equation kept](tests/spec/r6o_8_nested_keep.pruv),
  [inner equation dropped](tests/spec/r6o_8_nested_drop.pruv), [outer equation dropped at the outer end](tests/spec/r6o_8_nested_outer_drop.pruv); an equation of a block-revealed function that the body
  of a plainly revealed function pushes stays that block's, so a later block of the same function drops it again
  (SD-LANG-19 end audit): [rejected](tests/spec/r6o_8_unscoped_inner.pruv).
  SD-LANG-20: a fact the block's end drops also leaves the verifier's per-path deduplication, so a later read adds it
  again (the fact ids only: the size / well-formedness facts of a recursive value first observed in the block keep
  their term id, so a later read does not repeat them, which can only reject more): the UTF-8 validity `W` of a `str` field first read in the revealed body (R-6b-3, R-6b-5a) holds again for a
  read of the same field after the block ([field read after the block](tests/spec/r6o_8_obs_after_block.pruv); still rejected: [two non-boundaries are not a
  boundary next](tests/spec/r6o_8_obs_after_block_2.pruv));
  a fact still present (pushed before the block) keeps its single occurrence.

## 6p. Scalar integer widths (P1, P3)
```
struct Pixel { r: u8, count: u16 }

fn mix(a: u8, b: u8) -> u8
  requires i64(a) + i64(b) <= 255
  ensures i64(result) == i64(a) + i64(b)
{ return a + b; }

fn to_byte(x: i64) -> u8
  requires 0 <= x && x <= 255
{ return u8(x); }
```
The width, signedness and range of every scalar integer type come from one table (`pruvc-rs/crates/pruv-core/src/intwidth.rs`),
read by the checker, the verifier and both backends.

- R-6p-1 **Types, literals and arithmetic.** `u8` (0..=255) and `u16` (0..=65535) are scalar value types (Copy) for
  parameters and returns of private functions, `let`/`let mut` locals, assignment, struct fields, and contracts.
  An integer literal takes the type the context expects (a `let` annotation, an argument, a return, a field, an
  assignment target, or the other operand when that operand is `u8`/`u16`), else `i64`; a literal outside the
  range of that type is `type/int_range`. `+ - * / %` and the comparisons take two operands of one integer type and
  `+ - * / %` give that type; mixing `u8`, `u16` and `i64` is `type/type_mismatch` (there are no implicit
  conversions). The verifier proves each result is in the range of its type (`verify/overflow`, which for `-`
  includes `result >= 0`) and each divisor non-zero (`verify/div`). It models `u8`/`u16` values as integers with
  range facts (parameters, call results, field reads and loop-changed variables are known to be in range); bit-vector
  terms are used only for bitwise operators. Binary bit operations follow R-6p-20. Unary `-` and `!` on `u8`/`u16` are
  `type/small_int_op`. Code: Rust spells the types `u8`/`u16` and proven operations are plain operators; LLVM uses
  `i8`/`i16`, `add/sub/mul nuw`, `udiv`/`urem` and unsigned compares. With `--no-verify` an out-of-range result stops
  the program with `pruv: arithmetic error: overflow in +` (exit 101) on both backends; nothing wraps. `print` of a
  `u8`/`u16` prints its value. Tests: [accept](tests/spec/r6p_1_accept.pruv), [reject](tests/spec/r6p_1_reject.pruv).
- R-6p-2 **Casts.** The one conversion syntax is a call named by the target type: `u8(x)`, `u16(x)`, `i64(x)`, with
  `x` of any scalar integer type (`as` stays reserved). A widening cast (every value of the source type is a value of
  the target: `u8` to `u16`/`i64`, `u16` to `i64`, or the same type) always succeeds and the verifier knows
  `result == x`. A narrowing cast (`i64` to `u8`/`u16`, `u16` to `u8`) must be proven in range: the verifier proves
  `min <= x <= max` of the target type (`verify/cast_range`), and nothing wraps or saturates. In a contract a
  narrowing cast keeps the value and needs the same range as a domain fact (R-6p-5f; it was `type/cast_range`
  before 2026-12-09). Code: proven
  narrowing is `x as u8` in Rust and `trunc` in LLVM; with `--no-verify` an out-of-range value stops the program with
  `pruv: arithmetic error: cast out of range` (exit 101). Tests: [accept](tests/spec/r6p_2_accept.pruv),
  [reject](tests/spec/r6p_2_reject.pruv), [contract](tests/spec/r6p_2_reject_contract.pruv).
- R-6p-3 **Not yet supported.** These are rejected with `small_int_unsupported` and a message naming the later
  bundle (R-6p-23 admits `u64 usize u32 i32` directly in `Option` and `Vec`): `u8`/`u16` as a type argument (`Vec<u16>`, `Result<u8, i64>`, generics; P11; `Option<u16>` is R-6p-5d, `Option<u8>` R-6p-5g) or an enum payload other than `u32` / `u64` / `usize` (P11; those are R-6e-33a), stage
  `parse` or `type`; in the signature of a trusted rust (foreign) function, a narrow integer or `[u16]` inside
  `Option`/`Result` (an `Option<u16>` parameter or result is `type/foreign_signature`, `Result<u16, i64>` is
  `type/small_int_unsupported`, `Option<u8>` or `Result<u8, i64>` stay
  `parse/small_int_unsupported` (R-6p-5g keeps that for trusted signatures), and `Option<[u16]>` is `type/small_int_unsupported` since R-6e-31d), a `[u16]` nested in a struct (stage `type`) and a
  direct `char` (stage `parse`), while direct integers, borrowed `[u16]` parameters and value tuples of integers and
  bools are accepted (R-6p-18); and, on the LLVM backend, the host-facing positions
  that R-6p-9 lists as still rejected with this code (stage `codegen`; fixed arrays, scalar `inout` and an owned
  `Vec<T>` keep their own codes there;
  a private function or a child-module `pub` function whose signature holds such a type, directly or inside a struct,
  is never a host entry). Since P3 the integer types `u32 i32 usize isize u64 i8 i16` exist (R-6p-5), and
  indexes and `decreases` measures follow R-6p-5. Tests: [accept](tests/spec/r6p_3_accept.pruv),
  [reject](tests/spec/r6p_3_reject.pruv).
- R-6p-4 **`[u16]` buffers (P2).** `[u16]` (owned) and `ref [u16]` (borrowed, with the `from(...)` and `subview` rules
  of R-6g-5..11 and R-6g9) hold UTF-16 code units, or any 16-bit unsigned values: Pruv never validates or normalises
  them, so lone surrogates (`0xD800`, `0xDFFF`) and reversed pairs are plain values. They follow the `[u8]` rules
  with the range `0..=65535` taken from the width table: a read `a[i]` is an `i64` the verifier knows is in
  `0..=65535`; a write `a[i] = v`, the fill of `alloc(n, v)` and `resize(a, n, v)`, and `arr_push(inout a, v)` must prove
  `0 <= v <= 65535` (`verify/elem_range`). `len`, `copy`, `truncate`, `resize`, `copy_range`, `copy_within`,
  `arr_reserve`, `arr_push`, `arr_append` and `eq_range` take `[u16]` with operands of one type (`[u16]` is never
  widened into `[i64]`; mixing is `type/type_mismatch`). `find_byte`, `str`/UTF-8 builtins, `load_*`/`store_*`,
  `string_eq` and IO buffers stay `[u8]`. There is no builtin `[u8]`/`[u16]` conversion and no builtin key order
  or hash: compare and hash keys with a Pruv function over `ref [u16]` (lexicographic code-unit order is the order of
  Rust `&[u16]`; see [example](examples/p2_u16_keys.pruv)). Code: Rust stores `Vec<u16>` and borrows `&[u16]`
  (`a[i] as i64` reads, `v as u16` proven writes, `pruv_set_u16` with `--no-verify`); LLVM stores `i16` elements (2
  bytes, align 2), zero-extends reads and truncates proven writes. Tests: [accept](tests/spec/r6p_4_accept.pruv),
  [reject](tests/spec/r6p_4_reject.pruv), [false contract](tests/spec/r6p_4_reject_contract.pruv).
- R-6p-5 **Other scalar widths (P3).** `u32` (0..=2^32-1), `i32`, `i8`, `i16`, `u64` (0..=2^64-1), `usize` and `isize`
  follow R-6p-1 and R-6p-2 with the range from the width table. Pruv targets 64-bit machines only: `usize` is 64-bit
  unsigned (the range of `u64`) and `isize` is 64-bit signed (the range of `i64`); they stay distinct types (mixing
  is `type/type_mismatch`, convert with `usize(x)`). A `u64`/`usize` value above `i64::MAX` is a plain value: the
  verifier models every width as an unbounded integer with range facts, literals up to `18446744073709551615` are
  accepted where the context type is `u64`/`usize`, `i64(x)` of such a value must be proven `<= i64::MAX`
  (`verify/cast_range`), and `print` writes it unsigned. A contract may also cast between two 64-bit types
  (`i64`, `u64`, `usize`, `isize`), since contract values are unbounded integers and nothing is truncated; other
  narrowing casts in a contract follow R-6p-5f. Signed code division truncates toward zero and the remainder has the dividend's sign. Both operations
  require a nonzero divisor and exclude the width's minimum divided by -1 (`verify/div`). Contract arithmetic retains
  mathematical Euclidean division. Expanding an ordinary function in a contract preserves the truncating
  semantics of division and remainder in its executable body. Unsigned `n.div_ceil(d)` computes the least integer whose product with nonzero
  `d` is at least `n`, including when `n + d - 1` would overflow. Binary bit operations
  follow R-6p-20. The existing restrictions on unary `-` and `!` still apply. **Indexes:** an array index
  (`a[i]` read or write on `[i64]`, `[u8]`, `[u16]` or `[bool]`) may be `i64` or any unsigned width
  (`u8 u16 u32 u64 usize`); the verifier proves `0 <= i < len(a)` as for `i64`. `len(a)` defaults to `i64` and keeps the
  2^40 cap (TIDY_SPEC 4.2-3) and takes `usize` in the contexts of R-6p-5e. `Vec`, `str` and `String`
  also accept unsigned positions as in R-6p-5e. A signed index other than `i64` is `type/small_int_unsupported`.
  Hash maps use keyed operations without bracket syntax. Numeric range bounds are P4.
  **Measures:** a `decreases` measure may be of any integer type. **Arrays** of these widths (`[u32]`, `[usize]`, ...)
  are `parse/small_int_unsupported` (parity row P3-1), except for a read parameter `[usize]` (R-6p-21). Code: Rust spells each type by its name, proven arithmetic is
  plain operators, and a proven `usize` index is `*a.get_unchecked(i)` (other unsigned widths add `as usize`); LLVM
  uses `i8 i16 i32 i64` with signed or unsigned instructions and zero-extends a narrower index; `/` and `%` are
  `udiv`/`urem` for every width, since the signed domain rule leaves only non-negative operands. With `--no-verify`
  out-of-range arithmetic stops the program with `pruv: arithmetic error: overflow in OP`, an out-of-range cast
  with `pruv: arithmetic error: cast out of range`, and a signed `/` or `%` outside the domain with
  `pruv: arithmetic error: division outside domain: ...` (exit 101) on both backends; nothing wraps.
  Tests: [accept](tests/spec/r6p_5_accept.pruv), [reject](tests/spec/r6p_5_reject.pruv),
  [false contract](tests/spec/r6p_5_reject_contract.pruv).
- R-6p-5a **`usize` and `i64` compared in contracts (SD-LANG 6, 2026-11-30).** In a contract (a `pred` body,
  `requires`, `ensures`, loop `invariant` or `assert`) a comparison `==`, `!=`, `<`, `<=`, `>`, `>=` may have one
  `usize` operand and one `i64` operand, as in `i64(n) == c.begun` with a `usize` field. The comparison is
  between the two unbounded integers of the proof model (R-6p-5), so nothing is cast or truncated and no range
  obligation arises. A bare integer literal operand still takes the other operand's type. Runtime `requires`
  checks evaluate both operands as `i128` with their own signedness on both backends. In code the mix stays
  `type/type_mismatch`, and arithmetic (`+`, `-`, `*`, ...) on mixed operands stays `type/type_mismatch` in
  contracts too. A `pred` parameter of type `usize` is R-6p-5b.
  Tests: [accept](tests/spec/r6p_5a_usize_i64_contract.pruv), [reject in code](tests/spec/r6p_5a_usize_i64_code.pruv),
  [runtime](tests/runtime/sdlang_6_usize_pred.pruv), must_reject `sdlang_6_wrong_ensures`, `sdlang_6_arith`,
  `sdlang_6_requires`.
- R-6p-5b **`usize` pred parameters (SD-LANG-1, 2026-12-01).** A `pred` (and any function expanded in a contract,
  P06) may take `usize` parameters next to `i64`, `bool`, the plain arrays and structs. The expansion substitutes the
  argument as written, as for an `i64` parameter, so the parameter is the unbounded proof integer of the argument.
  No `>= 0` fact is assumed for the parameter: a `usize` variable argument carries its own range fact, while an
  expression argument (`nonneg(k - 1)`) is taken as it is, so `requires nonneg(k - 1)` is a real obligation of
  each caller. An argument must have type `usize` (an `i64` argument, also in a
  contract, is `type/type_mismatch`); a bare literal takes `usize`. Arithmetic mixing the `usize` parameter with
  an `i64` stays `type/type_mismatch` (R-6p-5a). Both backends expand the pred; no Rust function is emitted for it.
  Tests: [expression argument](tests/spec/r6p_5b_usize_pred_expr_arg.pruv), [accept](tests/spec/r6p_5b_usize_pred.pruv), [wrong ensures](tests/spec/r6p_5b_usize_pred_ensures.pruv),
  [mixed arithmetic](tests/spec/r6p_5b_usize_pred_mixed.pruv), [i64 argument](tests/spec/r6p_5b_usize_pred_i64_arg.pruv),
  [runtime](tests/runtime/r6p_5b_usize_pred.pruv).
- R-6p-5e **usize positions and u8 bytes on str and Vec (LG-USIZE, 2026-12-06).** `s[i]` on `str` or
  `String`, the bounds of a string `subview`, the index of `vec_get(v, i)` and `v[i]` in a contract accept
  `i64` or `u8 u16 u32 u64 usize`. A string read in code returns `u8` for an unsigned index and `i64` for
  an `i64` index; contracts observe the same unbounded byte integer. The verifier uses the existing index
  bounds and scalar ranges, including 0..=255 for the byte. In code and contracts, a direct index
  of `[u8]`, `str` or `String` passed to a user function's `u8` parameter reads the stored byte at
  its native width even with an `i64` index. This does not narrow an `i64` variable or arithmetic
  expression, relax index bounds or change the default read type. See [byte calls](tests/runtime/lang50_byte.pruv)
  and [invalid width](tests/must_reject/lang50_mix.pruv). A direct `len(x)` takes `usize` when expected or
  when compared, added or subtracted with a `usize` operand. Multiplication or remainder with a `usize` operand
  keeps `len(x)` as `i64` and fails with `type/type_mismatch`. `usize(len(x))` also uses the native length word.
  Rust emits `x.len()` and proven `get_unchecked(i)` for a `usize` index. Two `u8` operands, or a byte and a bare
  literal in 0..=255, compare as `u8` in Rust and `i8` in LLVM. `string_push_char` and `string_prepend_char`
  accept an ASCII `u8` (R-6g8-2b). Rust's in-place form uses `b as char` and LLVM writes one byte. With
  `--no-verify` a non-ASCII byte fails the runtime requires check. Signed narrow indexes remain rejected.
  Hash maps still use keyed operations without bracket syntax. Mixing `i64` and `usize` variables in code or in
  contract arithmetic is `type/type_mismatch`. R-6p-5a comparisons and explicit 64-bit contract casts still apply.
  Tests: [accept](tests/spec/r6p_5e_accept.pruv), [reject](tests/spec/r6p_5e_reject.pruv),
  [reject mix](tests/spec/r6p_5e_reject_mix.pruv), [runtime](tests/runtime/r6p_5e_usize_str.pruv),
  [push ASCII guard](tests/runtime/r6p_5e_push_char_u8_guard.pruv),
  [prepend ASCII guard](tests/runtime/r6p_5e_prepend_char_u8_guard.pruv),
  must_reject `r6p_5e_i32_index`, `r6p_5e_mix_code`, `r6p_5e_len_i64_mix`, `r6p_5e_push_char_high`,
  `r6p_5e_contract_arith`, `r6p_5e_oob`, `r6p_5e_vec_get_oob`, `r6p_5e_str_contract_oob`,
  `r6p_5e_vec_contract_oob`, `r6p_5e_len_mul`, `r6p_5e_len_rem`.
- R-6p-5f **Narrowing casts in contracts (GAPFIX-14b S1f, 2026-12-09; LMAPSD-G1, LMAPPZ-S1).** `u8(e)`,
  `u16(e)`, `i32(e)` and the other narrowing casts may appear in a contract and in an expanded body. The cast keeps
  the value (contract integers are unbounded); its domain is `min <= e <= max` of the target, a
  `verify/contract_domain` obligation under the cast's guard (so an unreached cast behind a false antecedent needs
  nothing, and `u8(x) == u8(x)` still needs the range). An expanded function may take a parameter of any scalar
  integer width (`fn sep(b: u8)`), so a contract calls the same helper the code calls with an explicit `u8(..)`
  (no `i64` twin). Run-time requires check the range in i128 on both back ends and stop with
  `pruv: requires undefined: u8 cast outside its range` (exit 101) under `--no-verify`. The 64-bit pairs keep
  R-6p-5. Tests: [accept](tests/spec/g14b_1f_contract_narrow_cast.pruv),
  [unreached](tests/spec/g14b_1f_cast_guarded_ok.pruv), [out of range](tests/spec/g14b_1f_narrow_cast_out.pruv),
  [contract](tests/spec/r6p_2_reject_contract.pruv), [runtime](tests/runtime/g14b_rt_narrow_cast_requires.pruv),
  must_reject `g14b_1f_cast_unbounded`.
- R-6p-5c **Euclidean division `div_euclid` / `rem_euclid` (SD-LANG-1, 2026-12-01).** `div_euclid(a, b)` and
  `rem_euclid(a, b)` take two `i64` operands and return `i64`, with Rust's `i64::div_euclid` / `i64::rem_euclid`
  meaning: `a == b * q + r` with `0 <= r < |b|`. The proof obligation (code `verify/div`, message "divisor != 0 and
  not i64::MIN / -1", fix text "prove divisor != 0 and not (dividend == i64::MIN && divisor == -1)" since SD-LANG-2; before it
  repeated the plain `/` text "divisor > 0 and dividend >= 0") is that `b != 0` and not `a == i64::MIN && b == -1`; the verifier's integer `div` / `mod` are
  the same Euclidean operations, so the result is exact (for example `rem_euclid(z, 146097)` is in `0..146097`).
  In a contract and in a `pred` body (or another function expanded in a contract) they follow R-6-2e (until
  2026-12-09 they were `type/effect_in_contract` and `type/pred_signature` there); other operand types are
  `type/type_mismatch`; the names are reserved (`type/reserved`). The Rust backend prints `i64::div_euclid(a, b)`
  (with `--no-verify`, `i64::checked_div_euclid` and a panic outside the domain); the LLVM backend rounds
  `sdiv` / `srem` to the Euclidean result and checks the domain first with `--no-verify`. The `verify/div` fix text
  names the `div_euclid` / `rem_euclid` domain (divisor != 0, not `i64::MIN / -1`).
  Tests: [pred body](tests/spec/r6p_5c_pred_body.pruv), [accept](tests/spec/r6p_5c_euclid.pruv), [zero divisor](tests/spec/r6p_5c_zero_divisor.pruv), [rem_euclid zero divisor](tests/spec/r6p_5c_rem_zero_divisor.pruv),
  [i64::MIN / -1](tests/spec/r6p_5c_min_neg_one.pruv), [in a contract](tests/spec/r6p_5c_in_contract.pruv),
  [reserved name](tests/spec/r6p_5c_reserved.pruv), [u8 operand](tests/spec/r6p_5c_u8.pruv),
  [wrong ensures](tests/spec/r6p_5c_wrong_ensures.pruv), [runtime](tests/runtime/r6p_5c_euclid.pruv), [runtime --no-verify guard](tests/runtime/r6p_5c_euclid_guard.pruv).
- R-6p-5d **`Option<u16>` (SD-LANG-2, 2026-12-01).** `u16` is a type argument of `Option` only: `Option<u16>` is a
  type of a local, parameter, result, struct field and enum payload field, built with `Some::<u16>(x)` /
  `None::<u16>` or, where `Option<u16>` is expected, with untyped `Some(x)` / `None` (the payload is then checked
  against `u16`, so `Some(70000)` is `type/int_range`). It is a value type (`Copy`), matched like `Option<i64>`; the
  `Some(v)` binder is a `u16`. R-6p-23 extends Option to four more widths. R-6p-5g admits `Option<u8>` the same way. Other narrow type arguments stay R-6p-3: `Option<i8|i16|isize>` is
  `parse/small_int_unsupported`, `Result<u16, E>` `type/small_int_unsupported`, `Option<u16>` as a generic
  declaration argument `type/type_argument`, as a `Vec` element or `HashMap` value `type/foreign_owned_type`;
  `Option<i64>` and `Option<u16>` do not convert (`type/type_mismatch`). Proof story: the verifier models the
  payload as an integer with the `u16` well-formedness fact `0 <= v <= 65535` under `is_some`, so `some_val(x)` in a
  contract and the match binder carry that range. Rust prints `Option<u16>`; LLVM lowers it as the other narrow
  Option payloads (done, both backends at runtime); a `pub` LLVM host entry with an `Option<u16>` parameter or result keeps
  `codegen/small_int_unsupported` (R-6p-9). A tuple element of type `Option<u16>` works as the other positions. `HashMap<[u16], i64>` keys are SD-LANG-3.
  Tests: [accept](tests/spec/r6p_5d_option_u16.pruv),
  [Vec element](tests/spec/r6p_5d_vec_elem.pruv), [Result<u16, E>](tests/spec/r6p_5d_result_u16.pruv),
  [literal range](tests/spec/r6p_5d_literal_range.pruv), [Option<i64>](tests/spec/r6p_5d_i64_option.pruv),
  [generic argument](tests/spec/r6p_5d_generic_arg.pruv), [runtime](tests/runtime/r6p_5d_option_u16.pruv),
  [enum payload runtime](tests/runtime/r6p_5d_option_u16_enum.pruv).
- R-6p-5g **`Option<u8>` (LG7-10, LMAPVT-G5, 2026-12-10).** `u8` is a type argument of `Option` exactly where R-6p-5d
  admits `u16` (hand Rust themeread `fn channel(..) -> Option<u8>`): a local, read parameter, result, struct field,
  tuple element and enum payload field, built with `Some::<u8>(x)` / `None::<u8>` or, where `Option<u8>` is expected,
  untyped `Some(x)` / `None`. Only the direct argument of `Option`, `Some` and `None` admits `u8`: `Result<u8, i64>`,
  `Result<i64, u8>`, `Option<Vec<u8>>`, `HashMap<i64, u8>` (a `ref str` key keeps R-6g9-22) and a user generic `P<u8>` stay `parse/small_int_unsupported`
  (R-6p-3), `Option<u8>` as a generic declaration argument or inside another `Option` is `type/type_argument`, as a
  `Vec` element `type/foreign_owned_type`, and as a direct parameter or result type argument of a trusted rust signature
  `parse/small_int_unsupported` (nested deeper it is still refused, by `type/foreign_signature` or `type/type_argument`). It is a
  value type (`Copy`): a `take` parameter is `type/foreign_move`, an `inout` parameter `type/inout_type`. `Some(256)`
  is `type/int_range`; `Some(u8(x))` needs `0 <= x <= 255` proved (`verify/cast_range`, R-6p-2). Proof story: as
  R-6p-5d, the payload carries the `u8` well-formedness fact `0 <= v <= 255` under `is_some`, so `some_val(o)` in a
  contract and the `Some(v)` binder are in range (no overflow check on `i64(a) + i64(b)` of two binders). Rust prints
  `Option<u8>` (`Some::<u8>(1u8)`); LLVM lowers it internally as `{ i1, i8 }` (the payload widened with `zext`).
  LLVM host ABI (LG7-11, 2026-12-10): at a root host entry an `Option<u8>` read parameter, result, record field or
  enum payload field takes the native optional layout of R-6p-23 with size 2 and alignment 1: the tag byte (0 None,
  1 Some) at offset 0 and the payload byte at offset 1, `PruvOption<u8>` (`repr(C, u8)`) in `--rust-bindings`. A
  parameter is passed as a pointer, a result through a trailing out pointer (the caller provides 2 writable bytes); the
  raw `pruv_abi_*` entry checks each parameter pointer and that every such tag byte is 0 or 1 before the body (else
  `pruv: invalid representation: ... (record tag or pointer)`, exit 101); the payload byte of a `None` may be loaded
  with the 2-byte value but is never used. A record that keeps the R-6p-9 word serialization (a value-enum field
  beside it, GAPFIX-17) carries an `Option<u8>` field as an `Option<u32>` field there: a tag word (nonzero is `Some`)
  and a payload word truncated to 8 bits. The safe binding takes and returns
  `Option<u8>` (`fn channel(x: i64) -> Option<u8>`, the rs/rust signature) and converts with a `match`, with no
  allocation and no drop. A tuple component stays `codegen/tuple_host_unsupported` (R-6p-10), as for `Option<u32>`.
  Tests: [result](tests/spec/r6p_5d_option_u8.pruv), [parameter](tests/spec/r6p_23_option_u8.pruv),
  [literal range](tests/spec/r6p_5g_literal_range.pruv), [generic argument](tests/spec/r6p_5g_generic_arg.pruv),
  [LLVM host entry](tests/spec/r6p_5g_llvm_host.pruv), [runtime](tests/runtime/lmapvt_rt_option_u8.pruv),
  [raw tag check](tests/runtime/lmapvt_rt_option_u8_tag.pruv),
  [literal](tests/must_reject/lmapvt_option_u8_literal.pruv), [unproved cast](tests/must_reject/lmapvt_option_u8_unproved_cast.pruv),
  [Result<u8, i64>](tests/must_reject/lmapvt_result_u8.pruv).
- R-6p-6 **Narrow integers and `[u16]` at the Rust host boundary (P12a).** On the Rust backend a `pub` function (a
  host entry of a single-file or module program, or a `pub` function of a module) may take and return any integer
  type of R-6p-1 and R-6p-5 and take a borrowed `[u16]` (and `[u8]`, as before). Code: the Rust wrapper spells each
  type by its Rust name and takes `&[u16]` (hand Rust `pub fn reference(sid: &[u16], k: u8) -> u16`); a Rust value of
  a narrow type is always in its range, so the wrapper adds no range check, and a slice gets the same length
  representation check as `&[i64]`; `requires` is checked in the wrapper as for `i64`. Nothing is converted or copied
  at the boundary. A `requires` on an integer is evaluated in `i128`, so `u64::MAX` passes `x > 0`; contract arithmetic whose
  `i128` result is out of range, and an element read `sid[i]` outside the slice, stop with
  `pruv: requires undefined: ...` (exit 101) instead of wrapping, and an element read checks its own index.
  With `--trust-callers` the contract checks may be dropped but the length representation check stays. A struct whose
  fields have such types crosses as the Rust struct with the same field types; a narrow enum payload keeps the P11
  rule, except a `u64` / `usize` payload (R-6e-33a, both backends). A `take` or `inout` `[u16]`/`[u8]` parameter follows the `[i64]` rules (`Vec<T>`, `&mut [T]` for `T` = `u8` or `u16`). An owned `[u16]` result (a `take` parameter returned with `move`, or `copy()`) is `Vec<u16>`. A scalar
  `inout` of any integer width at a host entry stays `type/entry_signature` (R-6g-4). A fixed-length array `[T; N]` at
  a host entry stays `type/fixed_array_position`. Still rejected with
  `small_int_unsupported`: a narrow Option or Result payload in a trusted signature (P11) and, on the LLVM backend including its Rust bindings, the integer, `char` and `[u16]` positions R-6p-9
  lists as still rejected (stage `codegen`; fixed arrays, scalar `inout` and owned `Vec<T>` keep the codes named there). A child-module `pub` function is not a host entry, so on
  LLVM it keeps such types like any internal function. Tests: [accept](tests/spec/r6p_6_host_accept.pruv),
  [requires](tests/spec/r6p_6_host_requires.pruv), [module](tests/spec/r6p_6_host_module/root.pruv),
  [requires reads an element](tests/spec/r6p_6_host_requires_elem.pruv), [trust callers](tests/spec/r6p_6_host_trust.pruv),
  [modes](tests/spec/r6p_6_host_modes.pruv), [LLVM module](tests/spec/r6p_6_host_module_llvm/root.pruv), [LLVM reject](tests/spec/r6p_6_host_reject_llvm.pruv),
  [owned result](tests/spec/r6p_6_host_owned.pruv), [LLVM struct field reject](tests/spec/r6p_6_host_reject_llvm_field.pruv),
  [foreign narrow Option reject](tests/spec/r6p_6_host_reject_foreign.pruv),
  [foreign Option of `[u16]` reject](tests/spec/r6p_6_host_reject_foreign_u16.pruv).
- R-6p-7 **Tuples, constants and aliases in module programs (P12b).** A module program (G4) may declare tuple types,
  `const`/`pub const` and `type`/`pub type` in any file. A constant and an alias belong to the module that declares
  them: inside it they are used by the bare name, elsewhere by `crate::m::NAME` / `crate::m::Alias<..>`; a constant's
  initializer is evaluated in its module and may name only constants of the same file, and two modules may each
  declare a constant of one name with different values. An alias's right side is resolved in its declaring module,
  even when used from another one. A non-`pub` constant or alias used from another module is `type/private_item`; an
  unknown `crate::m::NAME` constant is `type/unknown_name`. Public aliases are expanded before the visibility checks:
  `pub type A = Private;` and a `pub fn` signature using such an alias are `type/public_interface`; an alias cycle
  through module paths is `type/alias_cycle`. A tuple type is identified by its resolved component types: `(Pair, i64)`
  in module `a` and `(crate::a::Pair, i64)` elsewhere are one type, and two modules' own `Pair` give two different
  tuples (`type/type_mismatch`). A module constant path inside a constant initializer or a fixed length `[T; N]` stays
  `type/const_expr`. Code: Rust prints module constants under encoded names, uses print aliases expanded, and tuples
  are native Rust tuples, so a host entry `-> (i64, u8)` is that Rust tuple. On LLVM a host-facing value tuple
  follows R-6p-10 (P12e); other host-facing tuples keep the codes listed there; internal tuples follow R-6s-5. Tests:
  [tuple](tests/spec/p12b_tuple_module/root.pruv), [constants](tests/spec/p12b_const_module/root.pruv),
  [aliases](tests/spec/p12b_alias_module/root.pruv), [tuple identity](tests/spec/p12b_tuple_identity/root.pruv),
  [LLVM internal](tests/spec/p12b_internal_llvm/root.pruv), [LLVM host](tests/spec/p12b_host_tuple_llvm.pruv),
  [private constant](tests/must_reject/g4_p12b_private_const/root.pruv),
  [private alias](tests/must_reject/g4_p12b_private_alias/root.pruv),
  [public alias](tests/must_reject/g4_p12b_public_alias/root.pruv),
  [signature alias](tests/must_reject/g4_p12b_signature_alias/root.pruv),
  [cycle](tests/must_reject/g4_p12b_cycle/root.pruv), [LLVM object](tests/must_reject/p12b_llvm_tuple.pruv).

- R-6p-8 **Rust owned collections and mutable state (P12c).** A root host entry reads `Vec<T>` as `&Vec<T>`,
  takes it as `Vec<T>`, and returns it as `Vec<T>`. The element is `i64`, `bool`, or an admissible public
  non-generic record without an effective invariant, including records with owned byte arrays and strings.
  Read, take and result positions for `String` are `&String`, `String` and `String`. Read and result positions
  for `str` are `&str` and `String`. A first `inout` public state struct crosses as `&mut State`.
  Before checking any `requires`, the wrapper checks host vector lengths, string byte lengths, and nested
  buffers in vector elements and state against the inclusive 2^40 bound. Verified and unverified entries check
  contracts on borrowed inputs. Trusting callers skips contracts and retains length checks. Ownership moves
  once to the body on success and unwinds on failure. Descriptor handoff costs O(1) with zero copied bytes.
  Nested validation costs O(n) in the elements visited. Vector `inout` other than `Vec<i64>` (R-6p-12), invariant-bearing state or vector
  elements, scalar `inout`, and non-first state remain `type/entry_signature`; R-6p-21 admits record vector elements that hold `Vec` fields ([accept](tests/spec/r6p_8_reject_llvm.pruv)) while a `HashMap` field stays `codegen/unsupported_type` on LLVM ([reject](tests/spec/r6p_8_reject_map_element_llvm.pruv)); the state is a public
  non-generic struct. `inout String` is admitted by R-6g-14a (`&mut String`, typed entry only), `inout str` is `type/inout_type`, `take str` is `type/foreign_move`,
  nested vectors (`Vec<Vec<i64>>`, internal only by R-6e-22b) are `type/entry_signature` (a bare result is R-6f-12a, a bare read parameter R-6f-12b), and non-i64 integer vector elements
  (`Vec<u16>`) are `small_int_unsupported` (stage `type` since R-6p-5d; `Vec<u8>` stays stage `parse`). R-6p-12 admits direct scalar vectors on LLVM and R-6p-13 admits direct String. R-6p-14 admits eligible record vectors and R-6p-15 admits first inout flat state. Owned enum and tuple entries follow R-6p-16 and R-6p-17. Other newly admitted signatures have no LLVM, LLVM Rust bindings
  or raw C ABI (`codegen/unsupported_type`).
  Tests: [ownership and state](tests/spec/r6p_8_owned.pruv), [requires](tests/spec/r6p_8_requires.pruv),
  [trusted callers](tests/spec/r6p_8_trust.pruv), [invariant state](tests/spec/r6p_8_reject_invariant.pruv),
  [LLVM](tests/spec/r6p_8_reject_llvm.pruv), [native record vector](tests/spec/r6p_14_struct_vec.pruv),
  [raw C](tests/must_reject/r6p_8_raw_c.pruv), [nested](tests/must_reject/r6p_8_vec_nested.pruv),
  [`Vec<u16>`](tests/must_reject/r6p_8_vec_u16.pruv), [`take str`](tests/must_reject/r6p_8_str_take.pruv),
  [`inout String`](tests/spec/r6p_13_string_inout.pruv) (R-6g-14a).
- R-6p-9 **Narrow integers and `[u16]` at the LLVM host boundary (P12d).** On the LLVM backend a root host entry
  (and an implicit entry of a legacy file) may take and return `u8 u16 u32 u64 usize i8 i16 i32 isize` as the C
  integer of the declared width (`uint8_t` .. `int64_t`; `usize`/`isize` are 64-bit), take a read `sid: [u16]` as
  `const uint16_t *sid, int64_t sid_len`, and return an owned `[u16]` through the array return rule (`void` plus a
  last out pointer to `{ uint16_t *data, int64_t len }`). An eligible public struct with such fields keeps the word
  serialization in field order, one 64-bit word per integer field, sign- or zero-extended on write and truncated to
  the declared width on read. On SysV (x86-64 Linux and aarch64 Apple, the non-Windows targets `--target` accepts) the 8- and 16-bit parameters and results of
  the `pruv_abi_*` wrapper carry `zeroext` (unsigned) or `signext` (signed); on WinX64 no such attribute is set and
  only the declared width is read. `--rust-bindings` declares the same widths, `&[u16]` for a read slice and
  `Vec<u16>` for a result (taken over with `Vec::from_raw_parts`, freed by `Drop`; an empty result is `Vec::new()`).
  Every buffer length is checked before any memory read, `requires` or the body, also under `--trust-callers`:
  `0` and `2^40` pass, a negative or larger length stops with `pruv: invalid representation: <len> (array length)`
  (exit 101). Next to an `inout` buffer the overlap check counts 2 bytes per `u16` element. All `u16` values,
  surrogates included, pass unchanged. A result whose capacity differs from its length is shrunk with
  `pruv_shrink_v2(data, cap, len, 2, 2)` before the handoff; the C caller frees a non-empty result once. Still
  rejected: `take` and `inout` `[u16]`, a `[u16]` struct field and `char` at an LLVM host entry, a narrow integer outside R-6p-14 through R-6p-16 in
  a G9 extended signature or a `raw_entries="c"` program, and the standalone binding generator of an explicit
  entry (`codegen/small_int_unsupported`); a narrow Option or Result payload outside R-6p-23 (R-6p-3); an owned general `Vec<T>` outside R-6p-12 and R-6p-14 (`codegen/unsupported_type`); fixed arrays
  (`type/fixed_array_position`); scalar `inout` (`type/entry_signature`); tuples other than the value tuples of
  R-6p-10. Direct String entries follow R-6p-13. Cost: scalars, slice borrows and the result handoff O(1), no input element copied; struct conversion linear
  in its words; at most one O(output) copy when the shrink reallocates.
  GAPFIX-42: for a read-only entry returning `Option<usize>` or a plain, unsealed, non-host record of two
  or three full-width integers (`i64 u64 isize usize`), the private LLVM typed twin returns by value. This
  applies with zero or more integer, bool, fieldless enum, read slice, str or `Option<usize>` parameters
  and no take or inout. The Rust binding returns the record itself (`repr(C)` in that binding) without a word
  array. A top-level `Option<usize>` argument becomes two scalar arguments (presence, index or zero).
  An optional result uses a two-word tag/value return, zeroing the inactive index. The safe Rust API uses
  ordinary Option throughout. No Rust enum layout is assumed across C linkage. Two words return in registers
  on SysV (LLVM `[2 x i64]` on Apple arm64 and `{ i64, i64 }` on x86-64, matching rustc for LTO).
  Three words, and both sizes on Windows x64, use the platform's implicit result pointer.
  There is no allocation, drop or error conversion. Length and requires failures retain their existing order.
  Raw entry layouts and representation checks are unchanged. Tests: [values](tests/runtime/gapfix42_entry.pruv),
  rejected [index](tests/must_reject/gapfix42_index.pruv), [record](tests/must_reject/gapfix42_flat.pruv).
  GAPFIX-43: at an explicit Rust entry with no foreign declarations or raw C mode, a non-generic,
  fieldless enum of up to 256 variants uses the declaration index in one byte (R-6p-21). The typed
  twin accepts and returns that enum directly. It returns bool as a C bool. Raw word parameters and
  results still use i64. A raw byte-enum word is checked at full width before conversion, including
  inside a record or an active Some. An invalid tag stops with invalid representation (exit 101)
  before requires. None ignores the inactive word. No Rust value is made from an unchecked raw tag.
  A read-only flat word record of bool flags or integers, bools and at least one such enum or optional
  enum can cross the private boundary by pointer to its C layout. An optional field uses a C union
  with a byte discriminant, never Rust Option padding or a presumed niche. For results larger than
  16 bytes the typed call returns this record by value using the platform hidden result pointer.
  The same return rule applies to a value enum with at most 256 variants, only i64/u64/usize
  payload fields and at least one variant with two or more fields. Its binding uses repr(C, u8)
  and writes only the active payload at offset eight. These aggregate returns exclude take, inout
  and map inputs. Values are Copy, with no allocation, ownership transfer or drop. The checked callee
  still checks requires. Tests: [both backends](tests/runtime/gapfix43_entry.pruv),
  [raw tags](tests/runtime/gapfix43_tag.rs), [unknown variant](tests/must_reject/gapfix43_tag.pruv),
  [bad arity](tests/must_reject/gapfix43_payload.pruv), [wrong bool](tests/must_reject/gapfix43_bool.pruv).
  R-6p-23 adds native optional payloads and vector elements of size and alignment (8,8) for
  u64/usize or (4,4) for u32/i32; R-6p-5g adds the `Option<u8>` payload (size 2, alignment 1).
  Tests: [accept](tests/spec/r6p_9_narrow.pruv), [legacy entry](tests/spec/r6p_9_legacy.pruv),
  [inout reject](tests/spec/r6p_9_inout.pruv), [nested owned Vec accept (R-6p-21)](tests/spec/r6p_9_owned_vec.pruv), [owned Vec accept (R-6p-21)](tests/spec/r6p_8_reject_llvm.pruv), [HashMap element reject](tests/spec/r6p_8_reject_map_element_llvm.pruv),
  [take reject](tests/spec/r6p_6_host_reject_llvm.pruv), [field reject](tests/spec/r6p_6_host_reject_llvm_field.pruv),
  [G9 extended reject](tests/spec/r6p_9_reject_ext.pruv), [char reject](tests/must_reject/g2a_scalar_i32.pruv),
  [trusted rust fn reject](tests/spec/r6p_6_host_reject_foreign.pruv), [raw entries reject](tests/must_reject/r6p_9_raw_u8.pruv),
  [C caller, lengths on the one- and two-buffer paths, x86-64 IR of every width](tests/abi/check_narrow_host.py), [WinX64](tests/abi/winci/src/p12d_narrow.pruv).

- R-6p-10 **Value tuples at the LLVM host boundary (P12e).** On the LLVM backend a root host entry (and an implicit
  entry of a legacy file) may take, return and hold in a public struct field, an `Option`/`Result` payload or an enum
  variant field a value tuple: a tuple whose components, after alias expansion, are each `i64`, `bool`, `u8 u16 u32 u64
  usize i8 i16 i32 isize`, a public struct that is a host type by itself (R-6p-9, so all its fields are word-serialized)
  or a value tuple (tuple types have 2 to 8 components, so there is no unit tuple). Tuple identity is the R-6p-7 rule,
  so `(crate::a::Pair, i64)` named from two modules has one layout. A tuple crosses in the aggregate word serialization
  of R-6p-9 structs: components in order, one 64-bit word per scalar (`bool` as 0/1, narrow integers sign- or
  zero-extended on write and truncated to the declared width on read), struct and tuple components flattened depth
  first. A parameter is `const int64_t *`; a result is `void` plus a last `int64_t *out`; a tuple is never an LLVM
  first-class aggregate at the boundary, so no target aggregate rule applies and SysV `zeroext`/`signext` stays on
  direct narrow scalars only. `--rust-bindings` passes and returns the native Rust tuple in the same order. A `bool`
  word inside a tuple (at any depth, also a `bool` field of a struct component, read only when its
  `Option`/`Result`/variant payload is the active one) other than 0 or 1 stops with `pruv: invalid representation:
  <word> (bool 0..=1)` (exit 101) before `requires` and the body, also under `--trust-callers`; `bool` fields of a
  struct outside any tuple keep the nonzero-is-`true` rule. Still rejected at an LLVM root host entry (an implicit entry
  of a legacy file keeps its earlier acceptance and gets only the `bool` rule): an owned tuple outside R-6p-17, `codegen/tuple_llvm_owned`; a tuple with a `char`, enum, `Option` or
  `Result` component, `codegen/tuple_host_unsupported` (a fixed-array component is already `type/fixed_array_position`,
  a struct or enum component that is not a host type by itself `type/entry_signature`); an `inout` tuple keeps
  `codegen/unsupported_type` and trusted value tuples follow R-6p-18. Cost:
  O(words) per crossing, O(1) for a fixed-size tuple; no allocation and no host shim per tuple type.
  Tests: [accept](tests/spec/r6p_10_tuple.pruv), [modules](tests/spec/r6p_10_tuple_module/root.pruv), [LLVM
  host](tests/spec/p12b_host_tuple_llvm.pruv), [LLVM object](tests/must_reject/p12b_llvm_tuple.pruv), [C caller, bool
  words, x86-64 IR](tests/abi/check_tuple_host.py), [WinX64](tests/abi/winci/src/p12e_tuple.pruv),
  [char](tests/spec/r6p_10_char.pruv), [owned String](tests/spec/r6p_10_owned_string.pruv), [owned
  bytes](tests/spec/r6p_10_owned_bytes.pruv), [trusted rust fn](tests/spec/r6p_10_foreign.pruv),
  [Option](tests/spec/r6p_10_option.pruv).

- R-6p-11 **LLVM owned-buffer ABI v1 (P12f).** The runtime header `pruvc/pruv_owned.h` publishes
  `PRUV_OWNED_ABI_V1` and the matching version symbol. A descriptor holds a data pointer, length and capacity
  in elements. Allocate and free with the same capacity, element size and alignment. Size must be positive
  and divisible by alignment (a power of two at most 16), or allocate and check stop with
  `pruv: arithmetic error: invalid element layout`; free does not diagnose layout, so passing the allocation's
  valid layout is the caller's precondition. Check all taken descriptors before handoff and before
  `requires`, including under `--trust-callers`: length is nonnegative and at most capacity, capacity is in
  0..=2^40, and the byte size fits i64. Zero capacity requires null data; positive capacity requires non-null
  aligned data. Violations stop with `pruv: invalid representation: <value> (<field> of owned buffer)`
  (len, cap, byte size or data; exit 101). Handoff occurs after the last check; a later recoverable failure
  frees all taken inputs as handed off, except the R-6p-12 typed-binding case (PERFDEBT-4 C2), which registers no
  handoff and leaves those inputs to process exit. Whether buffers allocated after handoff (growth of an empty taken input,
  a partially built result) are freed before the process exits is unspecified. Only a normal return transfers the
  result to the host.
  R-6p-12 through R-6p-17 apply this ABI to scalar vectors, String, record vectors, flat inout state, owned enum payloads and owned tuple components.
  For signatures that pass type checking, other owned positions get `codegen/unsupported_type` and owned tuples outside R-6p-17 get `codegen/tuple_llvm_owned`,
  except narrow integer elements outside R-6p-9 and R-6p-14 through R-6p-17 (`take [u16]` and the like), which keep `codegen/small_int_unsupported`.
  Cost: O(1) per descriptor check and handoff, no copy for an ABI allocation; partial cleanup is linear in the
  initialized prefix. `--rust-bindings` puts `PruvOwned<T>` and `PruvOwnedRaw` in a module `pruv_owned` (the
  `pruv_` prefix is reserved, so no user type collides); `PruvOwned::from_slice` copies once in O(len).
  P12f shipped only the runtime entry points and the contract (the first generated wrappers that take a descriptor are
  R-6p-12), so the
  check/handoff/cleanup order above is exercised by a C caller that follows it (tests/abi/owned_caller.c); the
  generated wrappers apply it from P12g.
  Existing array results retain their two-field data/length layout (capacity equals length).
  Tests: [array result](tests/spec/r6p_11_array_result.pruv), [owned tuple](tests/spec/r6p_10_owned_bytes.pruv),
  [C caller](tests/abi/owned_caller.c), [Rust bindings and allocation balances](tests/abi/check_owned_abi.py),
  [WinX64](tests/abi/winci/c_caller_p12f.c).
- R-6p-12 **Scalar vector entries on LLVM.** Direct `Vec<i64>`, `Vec<bool>` and the four R-6p-23 vectors use
  `const pruv_owned_v1 *` for read and `pruv_owned_v1 *` for take. A result uses a final
  `pruv_owned_v1 *out` and a void return. Element size and alignment are (8,8) for i64/u64/usize, (4,4) for u32/i32 and (1,1) for bool.
  Even with trusted callers, every descriptor passes R-6p-11 before any bool element check.
  A byte outside 0..=1 stops with `pruv: invalid representation: <byte> (bool 0..=1)` (101).
  Then all taken inputs transfer together before requires and the body. A recoverable stop frees
  taken inputs once, as handed off (R-6p-11; the typed-binding exception is below). After the call the contents of a taken
  descriptor are unspecified. Reads borrow in place. Normal return publishes the complete descriptor including
  spare capacity, freed once by the host. Descriptor check and handoff cost O(1), with zero bytes
  copied for ABI allocations. Bool validation costs O(len). Bindings use `&Vec<T>` for read and
  `Vec<T>` for take and result, the rs/rust types (K14-G2, 2026-12-10, replacing `PruvOwned<T>`). LG-LLVM-DEBT-2 (2026-12-05): the bindings pass a read `&Vec<T>` through
  the `__typed` entry as a view descriptor (its buffer, null when empty, `cap == len`), which skips that parameter's descriptor check and bool scan:
  Rust typing keeps `len <= cap` and valid `T` values, and the binding first checks `len <= 2^40` with the rs/rust
  message and panic (`pruv: invalid representation: n (array length)`). The C entry
  `pruv_abi_<f>` keeps both checks. PERFDEBT-4 C2 (2026-12-08): the same holds for a taken `Vec<T>` (after the same length check the binding
  hands over the Vec's own block in a fresh descriptor per argument, shrinking a capacity above 2^40 to the length and reserving one
  element for capacity 0, because the take handoff finds a buffer by address; the bindings reference the Rust allocator marker), so `__typed` also skips a take's
  descriptor check and bool scan (outside the R-6p-21 record scan: with a record root in the same signature the scan's
  own bool phase for that vector stays); and when every declared `take` parameter of the entry is such a vector (not a
  tuple or enum holding one, not the mixed form of R-6f-9) `__typed` registers no handoff record. Then, for a stop
  during that typed call, the taken buffers that only the handoff record reached (a vector the body still holds in a
  caller frame when a callee stops) are not freed before the process exits; the stop still exits with 101, and
  `atexit` handlers (such as an allocation counter) see them as live. The C entry keeps the checks, the handoff and
  the stop cleanup (tests/abi/check_owned_vec.py balances). LG-LLVM-DEBT-3 (2026-12-05): a `PruvOwned<T>` result (or result field) is taken
  over with the hidden unsafe `from_pruv`, which skips `pruv_owned_check_v1`: the Pruv runtime allocated it
  (byte size checked, growth clamped to `cap <= 2^40` for every vector element kind and for
  byte arrays and String blocks) or it is a taken input with a valid descriptor. Pruv pushes keep
  `len <= cap`, and its typing keeps valid `T` values; only the O(1) fact that a `cap == 0` descriptor has null data
  stays checked inline (`pruv: invalid representation`). A scalar `Vec<T>` result becomes the host `Vec<T>` through `pruv__adopt_vec`
  with no copy (a `cap == 0` buffer with elements, static data, is copied once). `PruvText::from_pruv` applies the same inline check to an owned String result. Pruv typing guarantees its UTF-8. Eligible nominal vector elements follow R-6p-14 and eligible flat state follows R-6p-15. Other nested owned values
  and other inout vector positions retain their previous restrictions.
  A root `inout Vec<i64>` is an exclusive Rust `&mut Vec<i64>` on both backends. No argument may alias
  the mutable vector or its elements (R-6g, `type/inout_alias`). A self-assigned push may reallocate, so no
  element view may outlive it. Rust uses the caller's vector directly. The LLVM binding checks the length
  before transfer and moves ownership into a mutable descriptor for the typed entry only (no raw C symbol).
  Capacity zero uses a null pointer. Even an empty reserved vector retains its block. Capacity above 2^40
  is reduced to the length before transfer. On normal return, including an error value, the caller takes
  the updated pointer, length and capacity exactly once. The old block is never dropped again by the binding.
  A failed precondition precedes body writes. An LLVM stop exits the process (101) without write-back.
  No rollback is promised after a body write. Allocation failure follows the runtime's allocation rules.
  Tests: [entries](tests/spec/r6p_12_scalar_vec.pruv), [C and Rust callers](tests/abi/check_owned_vec.py),
  [WinX64](tests/abi/winci/c_caller_p12g.c), [inout option parameter](tests/spec/r6p_12_option_vec.pruv) (an `Option<Vec<T>>` result is R-6f-23),
  [inout](tests/must_reject/r6p_8_vec_inout.pruv), [legacy take slot](tests/spec/r6p_12_legacy_take_slot.pruv).

- R-6p-13 **String entries on LLVM.** A root host entry reads a String through a borrowed
  `const pruv_owned_v1 *`, takes it through `pruv_owned_v1 *`, and returns it through a final
  `pruv_owned_v1 *out` with void return. Byte size and alignment are (1,1). At the raw entry every descriptor
  passes R-6p-11 before UTF-8 validation, including under `--trust-callers`. Invalid UTF-8
  stops with exit 101 and the failing byte offset. Only after validation do all taken inputs
  transfer, before requires. A subsequent failure releases each taken input once. Only a normal
  return writes the output, which the host frees once. Descriptor validation and handoff cost
  O(1) with zero buffer bytes copied. UTF-8 validation costs O(len). The Rust binding borrows, consumes or returns `PruvText`. Its constructors accept Rust text or validate a byte slice once. The typed entry relies on this UTF-8 invariant. Tests: [entries](tests/spec/r6f_4_take_string_llvm.pruv),
  [inout String, typed entry only (R-6g-14a)](tests/spec/r6p_13_string_inout.pruv),
  [`Result<i64, String>` result rejection](tests/must_reject/r6p_13_result_string.pruv), [C caller](tests/abi/winci/c_caller_p12g_str.c),
  [allocation counts and Rust bindings](tests/abi/check_owned_string.py).

- R-6p-14 **Record vector entries on LLVM.** A root entry reads `Vec<S>` as
  `const pruv_owned_v1 *`, takes it as `pruv_owned_v1 *` and returns it through
  a final `pruv_owned_v1 *out` written only on normal return. Elements have the LLVM
  struct layout in declaration order, including alignment padding and trailing padding.
  S is a nonempty public non-generic record without effective invariants. R-6p-16 also admits S inline and as a vector element in enum payloads. Supported fields are integer
  scalars, one-byte booleans, String or [u8] descriptors, and the fields specified in R-6p-21. For the flat fields covered here, under all trust modes the raw C entry
  checks all outer descriptors (the mixed form of R-6f-9 checks argument by argument, in parameter order), then each
  initialized element's bool bytes, nested descriptors
  and UTF-8 strings. The typed entry used by `--rust-bindings` (GAPFIX-5c) skips the outer descriptor check for a read `Vec<S>`. For both read and take it skips
  this per-element validation and (RGN) every overlap check below, here and in the R-6p-21 record scan. String elements and fields carry their UTF-8 invariant in `PruvText`. Byte fields retain `PruvOwned<u8>`.
  PERFDEBT-2 (LLVMSLOW-C1, 2026-12-08): in the R-6p-21 record scan (record, state, wide Option and enum roots outside
  the mixed form of R-6f-9) the typed entry also skips the root pointer's null and alignment check, the root's enum and
  Option tag checks, its descriptor checks and its bool bytes: the binding passes a Rust reference (non-null, aligned) to a
  `pruv_elements` record, Rust enum or `PruvOption` value, whose tags and bools Rust typing keeps valid, and whose `PruvOwned` fields hold the descriptor facts above. It also skips UTF-8 checks for String fields, including active Option and enum payloads. The
  raw C entry keeps every check (pruv-core `abi` tests `typed_record_roots_drop_value_checks`,
  `typed_record_scan_keeps_root_checks_and_drops_region_walk`).
  With an `inout` array or record in the same signature, each element's String
  and [u8] buffer (data through capacity) must not overlap any inout region either; an overlap is a
  requires stop (`inout argument overlaps another argument`). Failure exits 101 before ownership
  transfers. Take transfers before requires. The overlap scan is O(elements × inout arguments).
  After validation the raw wrapper copies each taken slot into distinct local storage for the LLVM body.
  LLVM marks each take-slot pointer `noalias`. A taken `[u8]` passes its buffer address, length and capacity by value.
  The typed wrapper receives distinct moved values from Rust. Descriptor checks and handoff are O(1) and copy zero buffer bytes. Nested checks are linear in elements
  and String bytes. Inout state follows R-6p-15. Bindings borrow or consume `PruvOwned<pruv_elements::S>`. Drop releases nested
  buffers then the outer allocation. C callers free each initialized owned field with layout (1,1)
  and then the outer buffer with S's size and alignment, using capacity in each call.
  In the mixed descriptor form of R-6f-9, the raw entry checks arguments in declaration order. For each
  vector it validates the outer descriptor and the initialized elements, including String descriptors and UTF-8,
  before inspecting the next argument. One R-6p-21 overlap sweep follows all representation checks.
  A failing requires after handoff releases each taken vector's initialized owned fields and then its outer buffer.
  `--owned-header PATH` emits the C11 layout and a per-record inline free function, and
  `#define PRUV_LAYOUT 2` (declaration order with compact fieldless enums as in R-6p-21).
  Regenerate the matching C header and binding together with the object. A layout-1 native buffer
  containing such tags cannot be reused with layout 2. `--abi-manifest PATH` (ll or obj output, GAPFIX-14c G)
  writes one JSON object: `raw_layout` (the same number) and, per host entry, `symbol` / `prototype` of the raw C entry,
  `typed_symbol` / `typed_prototype` of the `__typed` twin (null when absent; f64 entries have only the raw symbol and
  relaxed `Vec<String>` entries only the twin), `typed_caller: "rust_bindings"` (the twin skips the checks the generated
  bindings guarantee, so C callers use the raw symbol), the params (name, `read` / `take` / `inout`, type) and the
  result (type, kind `owned` / `static` / `borrowed` / `value`, the `from` params, and `release: "pruv_owned_free_v1"`
  for owned results). The prototypes are read from the emitted IR; an entry `<name>` pairs with the symbols
  `pruv_abi_<name>` and `pruv_abi_<name>__typed` exactly ([method named typed](tests/runtime/g14c_rt_abi_manifest_method.pruv)).
  The `--owned-header` and `--abi-manifest` paths differ from every output, the input, the `--manifest` file and
  `<out>.foreign.json` (usage error). The generated bindings print a `pruv__adopt_*`
  helper only when a wrapper or method of the same text calls it (GAPFIX7B-N6).
  Tests: [manifest](tests/runtime/g14c_rt_abi_manifest.pruv), [narrow field layout](tests/spec/r6p_14_struct_vec.pruv), [empty result](tests/spec/r6f_1_llvm_entry.pruv), [C caller](tests/abi/winci/c_caller_p12g_svec.c), [entries](tests/abi/winci/src/p12g_svec.pruv),
  [Rust caller, failure order and allocation counts](tests/abi/check_owned_struct_vec.py),
  [nested record vector](tests/spec/r6p_9_owned_vec.pruv), [invariant element](tests/must_reject/r6p_8_vec_invariant.pruv),
  [inout vector](tests/must_reject/r6p_8_vec_inout.pruv), [inout record vector](tests/must_reject/r6p_14_struct_vec_inout.pruv),
  [nested buffer overlap, trailing padding and spare capacity](tests/abi/check_owned_struct_vec.py),
  [take slots alongside read and inout arguments](tests/spec/r6p_14_take_storage.pruv).

- R-6p-15 **Mutable state entries on LLVM.** A root host entry accepts a first `inout st: State`
  by pointer to the native R-6p-14 record layout. The nonempty public non-generic record has no effective
  invariant. Integer and bool fields are inline, as are the owned String and [u8] descriptors.
  The host supplies aligned state storage. A null state, invalid descriptor, invalid bool byte
  or malformed UTF-8 stops with exit 101 under every trust mode. The wrapper checks descriptors first, then bool bytes and UTF-8, then overlap.
  Successful checks are followed by take handoff, requires and the body. For overlap it checks the state storage and each owned allocation through capacity against other
  argument regions, including owned buffers nested in record vector elements. Overlap stops with
  `inout argument overlaps another argument` (raw C entry; the typed entry has no overlap check, R-6p-21 RGN). Representation and overlap failures leave state
  untouched and release nothing. A failed requires releases taken inputs once without changing state.
  Updates write directly into the caller's record. Replacement releases the old allocation with its
  capacity. After body execution begins, a stop may leave any valid state. The generated `pruv_element_State_free_fields` helper frees each
  remaining owned state field once using its current data and capacity and byte layout (1,1).
  The raw wrapper copies taken slots after overlap validation as in R-6p-14. Descriptor checks and handoff cost O(1) per descriptor with zero buffer bytes copied. Nested validation
  costs O(n) in the elements and bytes checked. Rust bindings borrow `&mut pruv_elements::State`.
  GAPFIX-E4 extends the typed Rust binding to a state with at least one vector of native records whose
  elements own storage. Its top-level fields are integers, bools, String, byte buffers, vectors or options
  supported by the native entry layout. Only the first parameter may be mutable state. The binding moves
  each field into the native layout, converts element arrays where layouts differ and transfers the final
  fields back to the same host record on return. Element arrays need not retain their addresses or capacity.
  These entries have no raw C symbol. See [nested state](tests/runtime/e4_nested_state.pruv) and
  [state position](tests/must_reject/e4_state_position.pruv).
  Tests: [scalar state](tests/spec/r6f_2_llvm_entry.pruv), [value-only vector field rejection](tests/spec/r6p_15_state_vec.pruv), [C and Rust ownership checks](tests/abi/check_owned_state.py),
  [C layout and overlap](tests/abi/winci/c_caller_p12g_state.c).

- R-6p-16 **Owned enum entries on LLVM.** At a root host entry a public non-generic enum E with an owned
  payload has an int64 ordinal (zero-based declaration order) followed by a naturally aligned union of
  variant records. Each variant stores its fields in declaration order: i64, byte bool, String, [u8],
  Vec<i64>, Vec<bool>, Vec<S> or an inline R-6p-14 record S. Owned buffers use inline R-6p-11 descriptors.
  A read parameter is `const E *`, take is `E *`, and a result uses a final `E *out` and void return.
  Under every trust mode, tags are checked before payload access, then active descriptors, bool bytes,
  UTF-8 and initialized vector elements are checked. Owned buffers through capacity (including nested
  buffers) must be disjoint from inout regions. A representation or overlap stop exits 101 and frees
  nothing. Take handoff precedes requires and body execution. A false requires releases all taken buffers
  once (see the [false-requires test under `--no-verify`](tests/abi/check_owned_enum.py)).
  The wrapper writes `*out` only after the body returns successfully. A stop exits the process before that write. Buffers allocated after handoff during
  result construction can remain allocated until process exit. Per descriptor, checking and handoff
  are O(1) and copy zero buffer bytes. Nested checks are O(n) for a fixed signature.
  The C11 header publishes the layout, tag constants and `E_free`, which releases just the active
  variant's buffers, including initialized record vector fields before their outer allocation. Generated
  Rust bindings borrow `&pruv_elements::E` or transfer `pruv_elements::E` by value. Dropping it releases
  the active fields. Tests: [entry](tests/spec/r6p_16_enum.pruv), [C and Rust callers](tests/abi/check_owned_enum.py),
  [native layout](tests/abi/winci/c_caller_p12g_enum.c), [generic vector element](tests/must_reject/lg3_host_record_vec_generic/root.pruv),
  [invariant in a result payload](tests/must_reject/lg3_host_enum_result_invariant/root.pruv),
  [nested record vector rejection](tests/spec/r6f_3_enum_llvm.pruv).

- R-6p-17 **Owned tuple entries on LLVM.** A root host entry can read, take and return a tuple of
  R-6p-10 values and owned components. Each scalar occupies one R-6p-10 word. Each String, owned
  buffer ([u8], [i64], [u16]) or eligible R-6p-12/R-6p-14 vector occupies three consecutive 64-bit words
  (data pointer, length, capacity in elements). Component zero starts at word zero. Each following
  component starts at the preceding offset plus the preceding width. Value structs and nested value tuples retain their flattened R-6p-10 widths. For example, the offsets
  of `(String, i64)` are 0 and 3, and `([u8], Vec<i64>)` uses six words.
  Read takes `const int64_t *words`, take uses `int64_t *words`, and a result uses a final
  `int64_t *out_words` and void return. Rust bindings borrow or consume a native tuple of
  scalars, `PruvOwned<T>` buffers and `PruvText` strings. The typed entry relies on the R-6p-13 UTF-8 invariant.
  In every trust mode the raw wrapper validates descriptors, then representations (including bool
  words, bool elements and UTF-8), then checks overlapping argument regions (using capacity for
  owned buffers) when at least one region is taken or inout (the raw C entry only; the `--rust-bindings` typed entry checks no overlap, R-6p-21 RGN). Read-only regions may overlap. In an entry with a tuple input an
  overlap stops with `overlapping argument storage` (also when one side is an inout state, instead of the R-6p-15 message). Each taken tuple passed by slot uses distinct wrapper-local storage. Separate taken buffers also undergo the overlap check before handoff. Failure before handoff exits 101 with no frees. After handoff a false
  requires releases each taken component once. Results are serialized after the body returns;
  partial construction follows R-6p-11. The generated C free helper releases each descriptor,
  including initialized record elements, and clears it. Descriptor checks cost O(1) each.
  Same-layout transfers copy zero buffer bytes; element checks are O(n). Overlap checks between two record vectors with owned fields compare their reachable ranges pairwise.
  Tests: [entry](tests/spec/r6p_17_owned_tuple.pruv), [C and Rust callers](tests/abi/check_owned_tuple.py),
  [WinX64](tests/abi/winci/c_caller_p12g_tuple.c), [unsupported buffer](tests/spec/r6p_17_unsupported.pruv).

- R-6p-18 **Trusted Rust function positions.** Both backends accept signed and unsigned Pruv integers as parameters
  and results, borrowed `[u16]` parameters, and nested value tuples of integers and bools. A plain `xs: [u16]` parameter
  is the borrowed form; `ref [u16]` and `[u16]` inside another type yield `small_int_unsupported` (stage `type`,
  or `parse` for `[u16]` inside `Option`/`Result`). Rust uses native types.
  The LLVM adapter uses width-matched integers (SysV sign/zero extension on 8/16-bit arguments and results,
  none on WinX64), a `const uint16_t *` and an `int64_t` element count, or R-6p-10 words in component order. A tuple parameter
  is a `const int64_t *`; a tuple result uses a final `int64_t *` and void return. Bool words are 0/1.
  The helper checks requires before the Rust call in default and all modes, and ensures afterwards in all mode.
  Off skips both. Narrow integer predicates use i128. Scalars and borrows cost O(1); tuples cost O(words).
  After the length check, LLVM transfers `String` and `Vec<i64>` descriptors without copying, preserving spare capacity.
  Zero capacity uses a null pointer; capacity above 2^40 incurs one shrink. Narrow Option/Result payloads retain
  `parse/small_int_unsupported`, as does a direct `char` (stage `parse`). A tuple containing a struct, char, enum, Option, Result or
  owned component retains `type/foreign_signature`. Borrowed results follow R-6p-19. On the Rust backend a trusted function may take ownership of
  a non-generic Pruv record without borrowed fields. Pass it with `move`. Its postcondition cannot refer to the
  consumed record. A trusted function may also borrow an eligible scalar, scalar vector or plain record with
  `inout`. Rust receives `&mut T`; ordinary alias checks and the callee's postconditions govern the caller.
  See [mutable arguments](tests/spec/lang42_host_inout.pruv) and [owned record](tests/spec/lang42_host_take_record.pruv). Tests: [char](tests/spec/r6p_18_char.pruv), [direct char](tests/spec/r6p_18_direct_char.pruv), [result](tests/spec/r6p_18_result.pruv), [inout](tests/spec/r6p_18_inout.pruv), [option](tests/spec/r6p_18_option.pruv), [option_result](tests/spec/r6p_18_option_result.pruv), [string](tests/spec/r6p_18_string.pruv), [struct](tests/spec/r6p_18_struct.pruv), [take](tests/spec/r6p_18_take.pruv), [trusted](tests/spec/r6p_18_trusted.pruv), [both backends](tests/runtime/p12h_trusted.pruv), [requires](tests/runtime/p12h_requires.pruv), [capacity and allocation balance](tests/runtime/p12h_owned.pruv), [WinX64](tests/abi/winci/src/p12h_trusted.pruv), [ensures default](tests/runtime/p12i_ensures_default.pruv), [ensures all](tests/runtime/p12i_ensures_all.pruv), [requires off](tests/runtime/p12i_requires_off.pruv), [nested tuples](tests/runtime/p12i_nested.pruv), [u16 elements](tests/runtime/p12i_units.pruv), [LLVM take](tests/spec/r6p_18_take_llvm.pruv), [wrapping](tests/runtime/p12i_wrapping.pruv), [drop and grow balance](tests/runtime/p12i_owned.pruv), [two take buffers](tests/runtime/p12i_take_arrays.pruv), [enum param](tests/must_reject/p12i_enum_param.pruv), [enum result](tests/must_reject/p12i_enum_result.pruv), [option param](tests/must_reject/p12i_option_param.pruv), [option result](tests/must_reject/p12i_option_result.pruv), [result param](tests/must_reject/p12i_result_param.pruv), [result result](tests/must_reject/p12i_result_result.pruv), [ref u16](tests/must_reject/p12i_ref_units.pruv), [extern](tests/must_reject/p12i_extern.pruv).

- R-6p-19 **Host views.** A `trusted rust fn f(i: i64) -> ref str from(host) ! io ensures E = "::path";`
  takes only integer or bool parameters, none named `host`. Its result borrows the shared host root until
  the next non-view io call (or `print`). A view live across or passed to that call yields `type/borrow_conflict`;
  a view read in the same statement as the call counts as live, and so does an unnamed view in an earlier
  operand (call argument, index base; no binary operator takes a `str` operand) of an expression whose later operand makes the call.
  Returning a view or storing it in a record yields `type/borrow_escape`. Other trusted borrowed results
  yield `type/foreign_signature`; a trusted `ref str` parameter keeps `type/borrow_signature`. Earlier
  parameter and result checks keep their codes and run first (`char` is `parse/small_int_unsupported`, `ref [u16]`
  results `type/small_int_unsupported`, fixed arrays `type/fixed_array_position`). `host` is reserved: a user
  from-list naming it yields `type/borrow_signature` even when a parameter is called `host`. A view fact whose
  from-list adds a parameter (`from(host, i)`) or that has no `ensures` yields `type/foreign_signature`; assigning a
  view to a record field is `type/borrow_escape`. A view fact does not end other views.
  Rust returns `&'static str`, checks length <= 2^40, and binds an `&str` without copying.
  LLVM passes the adapter two out slots; after the same helper check it writes the pointer to the host-owned bytes and
  the length into them (an empty view writes a null pointer), and the view is a borrowed `str` that is never copied or freed. Tests: [generated Rust](tests/spec/r6p_19_accept.pruv), [LLVM](tests/spec/r6p_19_llvm.pruv), [LLVM live](tests/spec/r6p_19_llvm_live.pruv), [view](tests/runtime/r6p19_view.pruv), [no_io](tests/must_reject/r6p19_no_io.pruv), [host_param](tests/must_reject/r6p19_host_param.pruv), [text](tests/must_reject/r6p19_text.pruv), [bytes](tests/must_reject/r6p19_bytes.pruv), [array_result](tests/must_reject/r6p19_array_result.pruv), [bytes_result](tests/must_reject/r6p19_bytes_result.pruv), [param_root](tests/must_reject/r6p19_param_root.pruv), [no_root](tests/must_reject/r6p19_no_root.pruv), [record_param](tests/must_reject/r6p19_record_param.pruv), [record_result](tests/must_reject/r6p19_record_result.pruv), [user_root](tests/must_reject/r6p19_user_root.pruv), [live_fact](tests/must_reject/r6p19_live_fact.pruv), [live_user](tests/must_reject/r6p19_live_user.pruv), [arg](tests/must_reject/r6p19_arg.pruv), [nested](tests/must_reject/r6p19_nested.pruv), [argument order](tests/must_reject/r6p19_arg_order.pruv), [escape](tests/must_reject/r6p19_escape.pruv), [store](tests/must_reject/r6p19_store.pruv), [index](tests/must_reject/r6p19_index.pruv), [same statement](tests/must_reject/r6p19_same_stmt.pruv), [host name](tests/must_reject/r6p19_host_name.pruv), [ref param](tests/must_reject/r6p19_ref_param.pruv), [char param](tests/must_reject/r6p19_char_param.pruv), [u16 result](tests/must_reject/r6p19_u16_result.pruv), [fixed param](tests/must_reject/r6p19_fixed_param.pruv), [while](tests/must_reject/r6p19_p12i_while.pruv), [if](tests/must_reject/r6p19_p12i_if.pruv), [match](tests/must_reject/r6p19_p12i_match.pruv), [from(host, i)](tests/must_reject/r6p19_p12i_mixed_roots.pruv), [field assign](tests/must_reject/r6p19_p12i_field_assign.pruv), [no ensures](tests/must_reject/r6p19_p12i_no_ensures.pruv), [two views](tests/runtime/r6p19_p12i_two_views.pruv), [narrow params](tests/runtime/r6p19_p12i_narrow.pruv), [across a view fact](tests/runtime/r6p19_p12i_across_view.pruv), [empty view](tests/runtime/r6p19_p12i_empty.pruv).
- R-6p-20 **Integer bit operations.** On a `u64` left operand, `&`, `|`
  and `^` take a `u64` right operand and give `u64`; `<<` and `>>` take an integer count of any width (a literal count is
  `i64`) and give `u64`; `>>` is a logical shift. A narrower integer right operand of `&`, `|`, `^` (`u64 | u32`) is
  `type/small_int_op` (write `u64(b)`); any other right type is `type/type_mismatch`. The verifier proves the
  count is in `0..64` (`verify/shift_range`) and that `<<` loses no set bit (`verify/overflow`: the result is below
  2^64, so `x << k` is `x * 2^k`). The result is the unsigned 64-bit value; the proof keeps `a & b <= a, b`,
  `a | b >= a, b`, `a | b, a ^ b <= a + b` and `a >> k <= a`. In a contract (requires, ensures, invariant, assert) the
  operands are unbounded integers, so the verifier proves each operand is in `0..2^64`, the count is in `0..64` and
  `<<` loses no set bit (`verify/contract_domain`); `(w - x) >> 1` with a possibly negative `w - x` is rejected.
  For the other integer widths (`u8`, `u16`, `u32`, `usize`, `i8`, `i16`, `i32`, `isize`), masks operate
  on operands of the same type. Shifts require a count from zero up to, excluding, the left
  operand’s width. A left shift discards high bits. A right shift extends the sign bit for signed
  operands and inserts zeros for unsigned operands. Each result has the left operand’s type.
  Rust emits the operator on `u64` (under `--no-verify` the count and lost-bit checks run and
  call `pruv_ovf`); LLVM emits `and`/`or`/`xor`/`shl`/`lshr` on i64 with the same guards. Tests:
  [accept](tests/spec/r6p_20_u64_bits.pruv), [lost bits](tests/spec/r6p_20_lost_bits.pruv),
  [shift count](tests/spec/r6p_20_shift_count.pruv), [mixed widths](tests/spec/r6p_20_mixed.pruv),
  [native widths and signed shifts](tests/spec/lang41_bits.pruv), [u32](tests/spec/r6p_20_narrow.pruv), [u32 right operand](tests/spec/r6p_20_narrow_right.pruv),
  [contracts](tests/spec/r6p_20_contract_bits.pruv), [contract domain](tests/spec/r6p_20_contract_wrap.pruv),
  [`--no-verify` lost-bit stop on both backends](tests/runtime/sdl5_rt_lost_bits.pruv),
  [runtime, u64 count](tests/runtime/sdl4_rt_u64bits.pruv).
- R-6p-20b **trailing_zeros (SD-LANG-32, 2026-12-03).** `trailing_zeros(x) -> i64` counts consecutive
  zero bits starting at the least significant bit. It takes exactly one argument (`type/arity`) of type
  `i8`, `i16`, `i32`, `i64`, `isize`, `u8`, `u16`, `u32`, `u64` or `usize`. A bare integer literal has type
  `i64`. Other types, including `char`, `bool`, `f64`, `str`, arrays, options and structs, yield
  `type/type_mismatch`. The builtin is code only. Calls in requires, ensures, invariant, assert or
  decreases yield `type/effect_in_contract`. It has no effects or proof obligations. For argument width W
  (64 for `isize` and `usize`), the verifier assumes `0 <= r && r <= W` and `(x == 0) == (r == W)`.
  The count for zero is W. Rust emits `((ARG as T).trailing_zeros() as i64)` with the argument type T
  in both verification modes. LLVM: `llvm.cttz.iW` at the argument's own width with zero defined (`i1 false`, so zero gives W), zero-extended to i64. Tests:
  [r6p_20b_trailing_zeros.pruv](tests/spec/r6p_20b_trailing_zeros.pruv),
  [r6p_20b_trailing_zeros.json](tests/spec/r6p_20b_trailing_zeros.json),
  [r6p_20b_trailing_zeros_reject.pruv](tests/spec/r6p_20b_trailing_zeros_reject.pruv),
  [r6p_20b_trailing_zeros_reject.json](tests/spec/r6p_20b_trailing_zeros_reject.json),
  [sdl32_tz_arity0.pruv](tests/must_reject/sdl32_tz_arity0.pruv) and [sdl32_tz_arity2.pruv](tests/must_reject/sdl32_tz_arity2.pruv) (`type/arity`),
  [sdl32_tz_bool.pruv](tests/must_reject/sdl32_tz_bool.pruv),
  [sdl32_tz_bool.json](tests/must_reject/sdl32_tz_bool.json),
  [sdl32_tz_char.pruv](tests/must_reject/sdl32_tz_char.pruv),
  [sdl32_tz_char.json](tests/must_reject/sdl32_tz_char.json),
  [sdl32_tz_contract.pruv](tests/must_reject/sdl32_tz_contract.pruv),
  [sdl32_tz_contract.json](tests/must_reject/sdl32_tz_contract.json),
  [sdl32_tz_u8_bound.pruv](tests/must_reject/sdl32_tz_u8_bound.pruv),
  [sdl32_tz_u8_bound.json](tests/must_reject/sdl32_tz_u8_bound.json),
  [sdl32_rt_trailing_zeros.pruv](tests/runtime/sdl32_rt_trailing_zeros.pruv),
  [sdl32_rt_trailing_zeros.json](tests/runtime/sdl32_rt_trailing_zeros.json),
  [sdl32_rt_trailing_zeros.rs](tests/runtime/sdl32_rt_trailing_zeros.rs).
- R-6p-20c **trailing_zeros lowest set bit (SD-LANG-34, 2026-12-03).** In code, the verifier also assumes that for
  `x != 0` bit `r` is the lowest set bit of `x`: on the 64-bit two's-complement pattern `P` of the argument
  (sign- or zero-extended from its own width; a nonzero value has the same low bits),
  `P & (-P) == 1 << r`. So `band(x, 1 << r) != 0` and `band(x, wrapping_add(wrapping_shl(1, r), -1)) == 0` (written with wrapping steps: for `r == 63`, `1 << 63` is `i64::MIN` and the plain `- 1` is out-of-range arithmetic). When the argument is a
  `load_le`/`load_be` word or a bit builtin result over one, the fact is stated on that recorded byte pattern, so
  a jump `pos + trailing_zeros(masked) / 8` to the first byte whose mask bit is set proves the byte facts of
  that byte (the serde `SliceRead::skip_to_escape` shape). Nothing changes for `x == 0` (`r == W`) or in
  generated code. Tests: [r6p_20c_tz_lowbit.pruv](tests/spec/r6p_20c_tz_lowbit.pruv),
  [r6p_20c_tz_lowbit.json](tests/spec/r6p_20c_tz_lowbit.json);
  must_reject [sdl34_tz_next_bit.pruv](tests/must_reject/sdl34_tz_next_bit.pruv) (bit `r + 1` is not known, `verify/ensures`),
  [sdl34_tz_zero_arg.pruv](tests/must_reject/sdl34_tz_zero_arg.pruv) (no fact for a zero argument, `verify/ensures`),
  [sdl34_tz_jump_past.pruv](tests/must_reject/sdl34_tz_jump_past.pruv) (a jump one byte past the hit,
  `verify/invariant_entry`); spec reject [r6p_20c_tz_next_bit.pruv](tests/spec/r6p_20c_tz_next_bit.pruv).

- R-6p-21 **Option, enum and vector fields in LLVM entry records.** A nonempty public non-generic
  R-6p-14 record without effective invariants may have a public non-generic fieldless enum or an
  enum with R-6p-16 owned payloads, an Option of i64, bool, String, S or either enum kind, or a Vec of i64, bool,
  String or S, where S is an eligible record. The record uses the same native layout as a read
  parameter through `const S *`, a take parameter through `S *`, a result through a final `S *out`,
  or a `Vec<S>` element. For a top-level owned record, an eligible direct record field is inlined
  at natural alignment and may not itself have a direct record field. Only a direct record field that owns storage
  makes the record native this way; a record whose direct record fields are all value-only keeps its earlier ABI
  ([test](tests/spec/r6f_16_value_nested_result.pruv)), and value-only direct record fields next to an owning one are
  inlined the same way ([test](tests/spec/r6p_21_nested_mixed_fields.pruv)). A record with an owning direct record
  field is native as a direct parameter or result and, since GAPFIX-18, as the payload of a read `Option` parameter
  or an `Option` result; it is not a `Result` payload ([Result](tests/must_reject/r6p_21_nested_result_payload.pruv)).
  LANG-57 supports an optional value enum beside vector fields in a typed entry record. A record
  carrying an optional bool or i64 vector can be an owned enum payload. An owned value `if` can
  select fresh optional bool or i64 vectors. The Rust binding preserves full unsigned words in
  nested optional counters, u16 ports in optional text records, and the bits of floating-point
  fields in optional flat records. Read flat floating-point records can accompany optional value
  records at typed entries. See [entry round trips](tests/spec/lang57_entries.pruv).
  GAPFIX-18 (LMAPWD-G1): an R-6p-16 owned-payload enum may also have a payload field of a public fieldless enum
  (`by: By`, one tag word as in a record field) or an `Option` of one (`by: Option<By>`, laid out as the record
  field `Option<By>`), at any entry position the enum already takes (direct field, Option field, result)
  ([runtime](tests/runtime/g18_rt_enum_payload_enum_field.pruv)). A raw C entry that receives such an enum checks the
  option flag byte (0 or 1) and the tag word of an active `By` like the outer tag, stopping with `invalid representation`
  ([tag](tests/runtime/g18_rt_raw_enum_inner_tag.pruv), [flag](tests/runtime/g18_rt_raw_enum_inner_flag.pruv)).
  An `Option<R>` result of such a record, and an `Option<E>` result of a native host enum, keep the internal
  `{ tag byte, payload }` layout (`pruv_elements::PruvOption<T>`), which the Rust binding returns as `Option<T>`
  ([test](tests/runtime/g18_rt_option_nested_result.pruv), [enum](tests/runtime/g18_rt_option_enum_result.pruv)). GAPFIX-33
  (LMAPPLAN204-G1): so does an `Option<R>` result whose record R has no word result form because a direct field is a
  `Vec` of native element records or of value enums (`Plan { items: Vec<Item { text: String }>, more: usize }`,
  `Marks { statuses: Vec<Status>, .. }`); the binding adopts the payload's buffers as a `Vec<R>` result does (no copy).
  R may also hold narrow integer fields and value-record siblings of that vector (GAPFIX-33 audit,
  [runtime](tests/runtime/gapfix33_rt_audit_opt.pruv)).
  An R with an `Option<record>` field keeps the refusal ([runtime](tests/runtime/gapfix33_rt_entry_abi.pruv),
  [refused](tests/must_reject/g17_option_record_vec_result.pruv)). Narrow integer fields of a native record parameter have
  their C layout and do not make the entry reject ([test](tests/spec/r6p_21_narrow_field_param.pruv)).
  R-6e-6 declaration restrictions still apply, except that (GAPFIX-19, LMAPPLAN117-G1) a record this rule lays out
  natively may hold an R-6e-6 nested-collection record (`A { labels: Vec<String> }`) as a direct field or inside an optional field beside any field
  form above, such as `Option<usize>` in the parent or the child, or a `Vec<R>` or `Vec<String>` in the parent, not only beside the
  holder-record field set. An optional child must itself be a permitted Option payload under R-6e-31g
  ([runtime](tests/runtime/g19_rt_nested_record_entries.pruv)). Such a parent is then a holder
  record under every R-6e-6 holder rule: it may not be a direct field of another record or an `Option` / `Result`
  payload ([field](tests/must_reject/g19_native_holder_in_record.pruv),
  [option](tests/must_reject/g19_native_holder_option_result.pruv)).
  A flat record owning only String or [u8] buffers uses native read and take parameters and R-6f-16 word
  results, except for the layout-compatible full-word integer and String combination described above. GAPFIX-19 (LMAPPLAN116-G1): so does a record that keeps the R-6f-16 word result ABI for a payload value enum
  beside a String (`e: ExitCode` with `Code(n: i64)`) and also has an owned `Option` field (`Option<String>`): the word
  ABI carries such a field only in a result, so as a read or take parameter the record is native
  ([runtime](tests/runtime/g19_rt_value_enum_option_param.pruv)). GAPFIX-20 (GAPFIX19-S1): the word ABI has no form
  for a narrow integer field (`usize`, `u8`, ...) of a record that owns storage, so such a record with a payload
  value enum is native in every position, as a result too (a value-only record keeps one word per narrow field) ([runtime](tests/runtime/g20_rt_value_enum_usize_record.pruv)). `Vec<Option<W>>` of
  an owning record stays `type/foreign_owned_type`
  ([option](tests/must_reject/g19_vec_option_record_field.pruv));
  an `Option` parameter of a record with a `Vec<String>` field is accepted since GAPFIX-29 (R-6e-31g). Adding support for enum options and direct record fields preserves the ABI of value-only records.
  LLVM lays out fields in declaration order with natural alignment.
  A fieldless enum is its zero-based tag. GAPFIX-43 uses one byte for the R-6p-9 compact enums
  in code, mirror fields and result vector storage. A type used directly as a vector or slice
  parameter element, an enum payload field (including optional), or a Result error retains its i64 tag
  throughout the module. Other noncompact tags are also i64. A compact enum vector result transfers
  its allocation to Rust with the original length and capacity. Projecting a compact field from
  vec_get reads that field at its native offset, after the usual index check or proof
  ([reject](tests/must_reject/gapfix43_vec.pruv)). An owned enum aligns the variant union to eight
  bytes after that tag. An option has a one-byte tag (0 None, 1 Some), the payload at the payload's natural alignment
  after it (byte 1 for a bool, byte 8 for an 8-aligned payload) and size
  `round_up(align + sizeof(payload), align)`, the same layout as LLVM `{ i1, T }`; a tag above 1 is
  a representation failure. An enum option stores the enum at byte 1 for a compact tag and byte 8 otherwise. A Some tag activates the enum tag
  check, followed by checks and cleanup of the selected variant. String, [u8] and Vec use
  R-6p-11 descriptors. Vector element size and alignment follow the element's native layout.
  Under every trust mode the raw C entry validates tags before inspecting active payloads, then descriptors in
  field order and initialized vector elements (including their tags and descriptors), then bool bytes before String UTF-8.
  The `--rust-bindings` typed entry skips the root value checks listed in R-6p-14 (PERFDEBT-2: root null/alignment, tags,
  descriptors, bools), the outer descriptor of a read `Vec<S>` (PERFDEBT-5 S1) and the UTF-8 of String positions (typed
  `PruvText`, PERFDEBT-5 S2).
  Its record scan omits per-element loops: safe Rust supplies valid tags and bools, and a String position only accepts a
  `PruvText`, which is built from `&str`/`String` or through `PruvText::from_utf8` (an `Err` for ill-formed UTF-8); a byte
  buffer in a String position is a Rust type error. The raw C entry checks a region list through each active allocation's full capacity in bytes,
  including spare capacity, against inout regions and other active owned buffers. For the mixed descriptor
  form of R-6f-9 the same sweep covers every outer buffer, every active String buffer, the argument slots,
  inout regions and the result slot. Any overlap exits 101 with `pruv: requires violated: <entry>: overlapping argument storage`
  before ownership transfer. RGN (2026-12-07): the typed entry checks no
  argument overlap (no region list, no R-6p-14 / R-6p-15 / R-6p-17 overlap calls): its only supported caller is the safe Rust binding,
  where a taken argument is moved, an inout one is `&mut`, the result slot is binding-local and each `PruvOwned` owns its
  allocation alone, so rustc refuses every alias with a taken or inout argument and only read arguments can share bytes
  (accepted: reads are never written or freed) ([alias check](tests/abi/check_owned_option.py)). Representation
  and overlap failures exit 101 before ownership transfer and release nothing. None and inactive
  variants leave their payload bytes unexamined. Cleanup visits active owned fields in declaration
  order and only the initialized prefix of a vector before releasing its outer allocation.
  C11 emits layouts and cleanup helpers. LLVM Rust bindings use `#[repr(C, i64)]` for tagged
  enum payloads and `#[repr(C, u8)]` for options, and drop only the active fields. Rust backend entries expose ordinary Rust types.
  An entry record made only of integers, bools and `Option<i64|bool>` fields keeps its word ABI
  (R-6p-3); the same record reached as a field, vector element or enum payload uses this layout. GAPFIX-13
  (LMAPUI-G1): this includes the element of a top-level `Vec<K>` entry parameter or result (hand Rust `rows: &[K]`,
  `-> Vec<K>`, K with `Option<i64>` / `Option<bool>` fields), which was `codegen/unsupported_type` before; the raw
  entry checks each element's option tags and bool bytes as for any R-6p-21 element. Test:
  [Vec of a scalar-option record](tests/spec/g13_3_vec_scalar_option_record.pruv).
  **LANG-49.** A read parameter `[T]` borrows a slice of usize, String, record or enum elements
  in internal functions and explicit host entries. The same element must be valid for a read
  `Vec<T>` in that position, including its backend layout restrictions. Records must be nonempty,
  unsealed and free of invariants, host handles and borrowed fields. Owned String, optional
  String, optional numeric and vector fields are allowed. Both Rust interfaces take `&[T]`. The LLVM
  entry uses the read vector descriptor and initialized element checks.
  A caller lends a vector place or another slice directly, or passes `subview(v, lo, hi)`
  for the half-open range. The range must prove `0 <= lo <= hi <= len(v)`. Its length is
  `hi - lo` and element `i` is `v[lo + i]`, with the element's field domains preserved.
  An empty slice is valid, including the empty tail. Only a fieldless enum slice at a host
  entry retains the implicit precondition `len(xs) > 0` at calls and
  checked entries. The raw entry rejects every tag outside `0..variant_count`, even in an unread element.
  A standalone `Vec<E>` has no such nonempty precondition. Indexing a slice parameter uses the same proof
  obligation and borrowing rules as `vec_get`, with a runtime bounds check under `--no-verify`.
  The slice cannot move, become a Vec, or outlive the call. A record containing a String cannot be copied
  out. See [reads](tests/runtime/lang49_slices.pruv), [empty enum slice](tests/runtime/lang49_empty.pruv),
  [bad tag](tests/runtime/lang49_tag.rs), [unguarded index](tests/must_reject/lang49_index.pruv),
  [borrowed move](tests/must_reject/lang49_move.pruv), [text move](tests/must_reject/lang49_text_move.pruv),
  [short range](tests/must_reject/lang49_check_range.pruv), [runtime range](tests/runtime/lang49_range.pruv), [optional field](tests/must_reject/lang49_event_index.pruv),
  [vector parameter](tests/must_reject/lang49_window_vec.pruv), [negative cut](tests/must_reject/lang49_transition_range.pruv) and
  [vector field move](tests/must_reject/lang49_entry_move.pruv).

  A read `[usize]` borrows the initialized prefix of a `Vec<usize>` or a host slice.
  The index and length rules above apply. Owned, taken and mutable `[usize]` arrays remain unsupported.
  An internal function may borrow `inout xs: [R]` for a non-generic record satisfying the
  read-slice restrictions above with only `i64` fields. It accepts a mutable vector place
  or a reborrow of a mutable slice. Use `vec_at_mut::<R>(inout xs, i)` to edit an element.
  The slice cannot be moved, replaced, resized, or passed as a vector. It has no host entry ABI.
  See [runtime](tests/runtime/e5_slices.pruv), [read forwarding](tests/must_reject/e5_usize.pruv)
  and [resize rejection](tests/must_reject/e5_resize.pruv).

  A native `Vec<E>` can also hold a non-generic enum owning text. Alongside empty variants and i64, bool,
  u64 and usize fields, it admits String and flat records of i64, bool, String and `Option<String>` with
  at least one text field. A read keeps ownership with the caller. A take transfers the initialized elements.
  A push moves its payload, a pop transfers it to Some, and dropping the vector drops only the active
  fields of remaining elements. The raw entry checks tags before interpreting active descriptors and
  validates UTF-8 only for active text. See [ownership](tests/runtime/lang49_owned.pruv),
  [record field](tests/runtime/lang49_field.pruv) and [copy rejection](tests/must_reject/lang49_copy.pruv).

  A record field, entry parameter or result of type `Vec<E>` also admits a fieldless enum or an enum whose
  fields are all i64, bool, u64 or usize. The vector proof model retains the length, element tag and active
  payload facts used by indexed matches. LLVM uses the R-6p-11 descriptor and adopts an owned result. Each
  element has the tag width above and, for payload variants, an eight-aligned union. The raw entry checks each initialized
  tag against the variant count and each active bool byte against 1. The typed binding accepts valid Rust enums.
  A value-payload enum beside an owning enum uses the same native layout. A record of scalars and value-payload
  enums alone retains the word ABI. Only an explicit host entry exports a `Vec<E>` parameter or result; in a
  program without entry marks such a function stays internal, as before. Tests cover [fieldless elements](tests/spec/g12_4_vec_enum_field.pruv),
  [value payloads](tests/spec/g12_4_vec_value_enum.pruv), [mixed enums](tests/spec/g12_4_mixed_payload_enums.pruv)
  and [unsupported i32 payload](tests/must_reject/g12_4_vec_enum_i32_payload.pruv).
  A read entry can borrow an `Option<S>` containing an owning record eligible as an option payload.
  Rust exposes `&Option<S>`. The LLVM entry takes a pointer to an i64 tag followed by the native record.
  A raw tag outside 0..=1 fails with `pruv: invalid representation: n (option tag)`. Only Some activates
  the record checks, including string lengths. Matching Some exposes the record's usual field facts.
  Tests cover [read Some and None](tests/spec/g12_4_opt_record_param.pruv) and
  [refused inout](tests/must_reject/g12_4_opt_record_inout.pruv).
  A path back to the same record, including through Option, Vec or enum payloads, is rejected
  with `codegen/unsupported_type` or the existing recursive-type diagnostic. Generic record fields,
  fixed arrays and f64 payloads remain outside this ABI. R-6p-15 inout state still admits only
  integer, bool, String and [u8] fields.
  Entry records may also contain `Option<Vec<i64>>` or `Option<Vec<bool>>`. A tag byte at offset 0
  selects None (0) or Some (1). Only Some has an active vector descriptor at offset 8 (32 bytes total,
  alignment 8). A present empty vector differs from None. Rust callers use native `Option<Vec<T>>`;
  a returned Some transfers ownership of the backing allocation exactly once.
  An optional result of a record with such a field uses the native outer tag and record payload.
  Tests: [optional scalar vector](tests/spec/r6p_21_entry_option_vec.pruv), [entry records](tests/spec/r6p_21_entry_record.pruv), [C and Rust ownership](tests/abi/check_owned_option.py). GAPFIX-7b: [enum options](tests/spec/r6p_21_option_enum.pruv), [String and byte buffers](tests/spec/r6p_21_flat_buffers.pruv),
  [nested record](tests/spec/r6p_21_nested_record.pruv), [owned fields runtime](tests/runtime/r6p_21_owned_fields.pruv),
  [enum options in `Vec<S>` elements](tests/runtime/r6p_21_vec_option_enum.pruv), [depth 2 reject](tests/must_reject/r6p_21_deep_entry.pruv),
  [nested holder with a sibling vector](tests/runtime/gapfix36_rt_results.pruv), [C and Rust callers](tests/abi/check_entry_record_fields.py).

- R-6p-23 **Wide integer type arguments.** For each `w` in `u64 usize u32 i32`, the Rust backend emits
  `Option<w>` and `Vec<w>` with the Pruv spelling. Both backends admit locals, read parameters, results,
  struct fields, enum payload fields and tuple components (a tuple is a synthetic struct, as `Option<u16>` under
  R-6p-5d; at an LLVM root host entry an `Option` tuple component stays `codegen/tuple_host_unsupported` per R-6p-10),
  and vectors can be taken. Two two-level shapes are admitted: `Option<Vec<w>>` (R-6f-23), in every internal position an `Option<Vec<i64>>` takes under R-6e-31 ([field](tests/spec/r6f_23_opt_wide_vec_field.pruv)); `Option<Option<w>>` stays `small_int_unsupported` ([reject](tests/spec/r6p_23_nested.pruv)).
  The second, `Vec<Option<s>>` for a scalar `s` (`bool` or a wide `w`), is admitted in locals, internal parameters and results, with
  `vec_push`, `vec_get` and `vec_at_mut`; the `vec_at_mut` binder is a scalar slot, so `*e = Some::<s>(x)`,
  `*e = None::<s>` and a copy `match *e` are allowed (GAPFIX-18, LMAPWC-G1). LLVM stores the element as the
  internal `{ i1, s }` option with no drop. A struct field of that type stays `type/foreign_owned_type`
  ([reject](tests/spec/r6p_23_vec_option_field.pruv)) and a root host entry parameter or result stays
  `type/entry_signature`. Tests: [push, get and vec_at_mut writes](tests/runtime/g18_rt_vec_option_usize.pruv), [an element read in a runtime requires](tests/runtime/g18_rt_vec_option_requires.pruv).
  The other forms of this rule apply to internal functions and root host entries. Existing restrictions on trusted foreign calls and other type arguments still apply.
  `Some::<w>(x)`, `None::<w>` and their contextually typed forms construct the option.
  A Some binder, `some_val`, and an in-bounds vector element carry the range of `w`, including in a
  contract index, a for loop or iterator loop (R-6q-2, R-6q-4) and a `vec_at_mut` binder; a binder keeps its range
  when a loop havocs it. A scalar `vec_at_mut`/`map_get_mut` binder read as `*n` is a copy (`return *n` is allowed).
  The inclusive ranges are 0 through 2^64−1 for u64/usize,
  0 through 2^32−1 for u32 and −2^31 through 2^31−1 for i32. A `usize` from either source can index a buffer or vector with the usual
  bounds proof. A push, indexed write or write through a `vec_at_mut` binder requires the element type. Converting an `i64` requires an explicit cast and proof
  of its target range (`verify/cast_range`). An out-of-range typed literal is `type/int_range`.
  LLVM represents the option as `{ i1, iN }` internally. The raw entry reads it through a pointer
  and writes a result through a final out pointer. The C option has a `uint8_t tag` at offset zero,
  with 0 for None and 1 for Some. Before reading the payload, the raw entry rejects any other tag
  with `pruv: invalid representation` and exit 101. The naturally aligned `value` field is
  `uint64_t` for u64/usize (offset 8, total size 16), `uint32_t` for u32 or `int32_t` for i32
  (offset 4, total size 8). An entry record with such a field uses the R-6p-21 native layout.
  Rust bindings use `#[repr(C, u8)] PruvOption<w>` except for the direct typed `usize` case of R-6p-9. Vectors use the R-6p-12 descriptor, element
  size and alignment, and `PruvOwned<w>` bindings. Every bit pattern represents a valid element.
  Raw entries check the descriptor in constant time and transfer or borrow the buffer in place.
  Typed entries retain the R-6p-12 and R-6p-21 validation and overlap exemptions.
  `HashMap<String, usize>` is an internal native table: each value occupies one unsigned 64-bit
  slot. It does not extend the top-level map ABI or admit integer widths in arbitrary type arguments.
  `Result<u64, E>` admits a non-generic fieldless error enum E. The ordinary result word layout
  stores all 64 success bits without sign conversion, or the error variant index on failure.
  Tests: [positions and proof facts](tests/spec/r6p_23_positions.pruv), [unproven cast](tests/must_reject/r6p_23_u32_cast.pruv),
  [boundaries](tests/runtime/r6p_23_boundaries.pruv), [tuples, iterators and binders](tests/runtime/r6p_23_mixed.pruv),
  [scalar binder copy](tests/spec/r6p_23_scalar_binder.pruv), [top bit](tests/must_reject/r6p_23_top_bit.pruv),
  [option top bit](tests/must_reject/r6p_23_option_top_bit.pruv), [loop binder](tests/must_reject/r6p_23_loop_binder.pruv),
  [C and Rust callers](tests/abi/check_wide_int.py).

## 6q. For loops (P4)
```
fn sum(a: ref [u16], n: u32) -> u64
  requires len(a) <= 1000 && n <= 1000
{
  let mut s: i64 = 0;
  for x in a invariant 0 <= s && s <= index(x) * 65535 { s = s + x; }
  let mut t: u64 = 0;
  for i in 0..n invariant t <= u64(i) * 1000 { t = t + u64(i); }
  return t;
}
```
The parser lowers each `for` to a `while` in a scope of its own (`if true { let ..; while .. }`), so drops, borrow
write-back, invariants and the cost bound take the `while` path. `for` is contextual at the start of a statement.


- R-6q-1 **Numeric ranges.** `for i in a..b invariant <bool>* { body }` runs `body` for `i = a, a+1, .., b-1` and
  not at all when `a >= b`. `a` and `b` are evaluated once, in that order, before the first iteration, so changing a
  variable named in `b` inside the body does not change the count. The bounds are of one integer type (R-6p-1, R-6p-5;
  a literal bound takes the type of the other bound, two literals are `i64`) and `i` has that type. `i` is
  read-only in the body (`type/immutable`). The loop has no `decreases` clause (`parse/for_decreases`): the verifier
  uses the generated measure `b - i`. It proves the user invariants on entry and after each step, as for `while`, and
  in the body it knows `a <= i < b` (so `a[i]` with `b <= len(a)` needs no other fact); after the loop the invariants
  hold with `i == max(a, b)`, joined with the state of each `break` (R-6r-1). Code: Rust emits `for i in a..b { .. }` and LLVM the counted `while` loop; a proven
  `a[i]` in the body is an unchecked read. Tests: [accept](tests/spec/r6q_1_accept.pruv),
  [reject](tests/spec/r6q_1_reject.pruv), [false contract](tests/spec/r6q_1_reject_contract.pruv),
  [runtime](tests/runtime/p4_rt_for.pruv).
  **Reverse ranges** (L-gaps 14): `for i in (a..b).rev() invariant <bool>* { body }` runs `body` for
  `i = b-1, b-2, .., a` and not at all when `a >= b`; bounds, typing, evaluation order and the read-only `i` are as
  above. In the body the verifier knows `a <= i < b`, as for a forward range. In an invariant `i` names the low end of
  the part already visited: `b` before the first iteration, the last body value after each step, and `min(a, b)`
  after the loop (joined with each `break`); the generated measure is `i - a`. Only a half-open range takes `.rev()`;
  `(P).rev()` over a slice or `Vec` place and `(a..=b).rev()` are `parse/for_iterable`. Code: Rust emits
  `for i in (a..b).rev() { .. }` and LLVM the counted `while` loop stepping down. Tests:
  [accept and runtime](tests/spec/lgaps14_for_rev.pruv), [false contract](tests/spec/lgaps14_for_rev_contract.pruv),
  [invariant](tests/spec/lgaps14_for_rev_invariant.pruv), [index](tests/spec/lgaps14_for_rev_oob.pruv),
  [assignment](tests/spec/lgaps14_for_rev_assign.pruv), [slice](tests/spec/lgaps14_for_rev_slice.pruv).
- R-6q-2 **Slice and Vec loops.** `for x in P invariant <bool>* { body }` iterates the elements of a place `P` (a
  local or parameter, or a field path of one) of type `[i64]`, `[u8]`, `[u16]`, `[bool]`, `[f64]` (SD-LANG-33), `ref [T]` of those, or
  `Vec<T>` with `T` an integer type, `bool` or `f64`, or a fixed array `[T; N]` (P7-1 B, a local, parameter or struct field;
  its `N` elements, typed as `a[k]` is), in index order. `x` is a read-only copy of the element, typed as the
  index read `P[k]` is (`i64` for `[u8]`/`[u16]`, with its range known). In an invariant, `index(x)` is the number of
  elements already visited (the position of `x` in the body, `len(P)` after the loop). For a plain read-only
  element loop this position is also available inside nested `while` and counted loop invariants unless
  a function named `index` is in scope. The accessor is invariant-only and also names the counter in a quantifier `trigger` of such an invariant (L-gaps 15; tests:
  [trigger](tests/spec/lgaps15_for_slice_trigger.pruv), [lost fact](tests/spec/lgaps15_for_slice_trigger_lost.pruv)); a
  quantifier that binds the loop's own name shadows it, and `index(x)` there is the ordinary call
  ([shadow](tests/spec/lgaps15_for_slice_trigger_shadow.pruv)). The body holds `P` read-only: assigning, storing into, moving, place-binding (`let d = inout ..`) or passing `inout` an overlapping path,
  including the whole root, is `type/recursive_borrow`; disjoint sibling paths stay usable. The verifier treats the
  loop as `while k < len(P)` with `x == P[k]` and the invariants `0 <= k <= len(P)` and `len(P)` unchanged. Whole-name
  builtins that write `P` (`store_be`, `copy_within`, `arr_push` and the like) are `type/recursive_borrow` too. Code:
  Rust emits `for &x in P.iter() { .. }` (with `let x = x as i64;` for `[u8]`/`[u16]` and for a refined array kept in
  a narrow storage layout), with no index or bound check; LLVM
  emits the counted loop with unchecked element reads. A loop over `Vec<i64>`, `Vec<bool>`, the R-6p-23 integer vectors or (SD-LANG-33, R-6z1-5) `Vec<f64>` runs on both backends (native LLVM vectors, R-6p-12); borrowed iteration over `Vec<String>` is R-6q-4; other `Vec` loops are Rust only (P4-2 `type/for_iterable` for non-scalar binders), except for vectors of plain structs or enums and shared iteration over supported records with owned fields (R-6q-7). Both backends support `for row in rows.iter()` and `for row in &rows` for those records.
  Tests: [accept](tests/spec/r6q_2_accept.pruv), [reject](tests/spec/r6q_2_reject.pruv),
  [false contract](tests/spec/r6q_2_reject_contract.pruv), [runtime](tests/runtime/p4_rt_for.pruv),
  [Vec runtime](tests/runtime/p4_rt_for_vec.pruv), [layout and sibling runtime](tests/runtime/p4_rt_for_layout.pruv),
  [builtin write](tests/must_reject/p4_for_store_be.pruv), [place binding](tests/must_reject/p4_for_place_bind.pruv).
- R-6q-3 **Not yet supported.** `for (i, x) in P` over an array, view or `Vec` without an adapter is
  `type/for_enumerate` (write `P.iter().enumerate()`, R-6q-4); inclusive ranges `a..=b`, `map`, `filter`,
  `take_while`, a second adapter (such as `.enumerate().rev()`), `zip` with anything but `Q.iter()`, and `rev` on
  anything but a half-open range, `P.iter()` or `P.iter_mut()` (R-6q-5) are `parse/for_iterable` (P15-2); non-integer range bounds, `.iter()`
  on a value that is not a slice, fixed array or `Vec`, and `Vec` of other element types (owned enums, owned records and `String` in a bare loop; plain records are R-6q-7) are `type/for_iterable`;
  `break`/`continue` are R-6r. Map iteration stays R-6e-13.
  Tests: [reject](tests/spec/r6q_3_reject.pruv), [accept](tests/spec/r6q_3_accept.pruv), [adapter](tests/must_reject/p4_for_adapter.pruv),
  [inclusive](tests/must_reject/p4_for_inclusive.pruv), [Vec of String](tests/must_reject/p4_for_vec_string.pruv),
  [chain](tests/must_reject/p15_iter_chain.pruv), [not iterable](tests/must_reject/p15_iter_nonslice.pruv).
- R-6q-4 **Iterator loops (P15).** `for x in P.iter()`, `for x in P.iter().rev()`,
  `for (i, x) in P.iter().enumerate()` and `for (x, y) in P.iter().zip(Q.iter())` iterate a place `P` (and `Q`) of the
  R-6q-2 element types, each with zero or more invariants and no `decreases` clause (`parse/for_decreases`); a label
  (`'name: for ..`) is allowed. `P.iter()` alone is the R-6q-2 loop. A single binder over `enumerate`/`zip`, or a pair
  binder over `.iter()` or `.rev()`, is `parse/for_iterable`. The verifier uses one hidden counter `k` with the
  R-6q-2 facts: `x == P[k]` (`rev`: `x == P[len(P) - 1 - k]`, so an empty `P` runs no step); `enumerate` binds
  `i == k`; `zip` runs while `k < len(P) && k < len(Q)` with `y == Q[k]` and the invariants `k <= len(P)`,
  `k <= len(Q)`, both lengths unchanged, so it stops at the shorter one and proves no length equality. In an
  invariant `index(x)` (and `index(y)`) is `k`. The body holds `P` and `Q` read-only (`type/recursive_borrow`).
  Code: Rust emits the hand chain without indexing: `for &x in P.iter().rev() {`, `for (i, &x) in
  P.iter().enumerate() { let i = i as i64; ..`, `for (&x, &y) in P.iter().zip(Q.iter()) {` (with the R-6q-2 widening
  casts); LLVM emits the counted loop as for R-6q-2. Both backends run every form over the R-6q-2 element types
  (`Vec` elements are `i64`, `bool` or the R-6p-23 integer vectors; other `Vec` element types follow R-6q-2). Tests:
  [accept and runtime](tests/spec/r6q_4_iter.pruv), [reject](tests/spec/r6q_4_reject.pruv),
  [false contract](tests/spec/r6q_4_reject_contract.pruv), [chain](tests/must_reject/p15_iter_chain.pruv),
  [binder](tests/must_reject/p15_iter_binder.pruv), [pair binder](tests/must_reject/p15_iter_pair_plain.pruv),
  [mutation](tests/must_reject/p15_iter_mutate.pruv), [zip mutation](tests/must_reject/p15_zip_mutate.pruv),
  [measure](tests/must_reject/p15_iter_decreases.pruv), [enumerate index](tests/must_reject/p15_enum_index.pruv),
  [element arithmetic](tests/must_reject/p15_map_overflow.pruv), [zip length](tests/must_reject/p15_zip_len.pruv),
  [empty rev](tests/must_reject/p15_rev_empty.pruv), [zip single binder](tests/must_reject/p15_zip_single.pruv),
  [rev pair binder](tests/must_reject/p15_rev_pair.pruv), [zip left mutation](tests/must_reject/p15_zip_left_mutate.pruv),
  [zip over a range](tests/must_reject/p15_zip_range.pruv).
- R-6q-4 also supports `for piece in text.split(sep)` over borrowed UTF-8 text. A `str` separator
  matches non-overlapping substrings. A `char` matches one Unicode scalar value. A char array literal
  such as `['/', '\\']` or `&['/', '\\']` matches any of its members. A fixed array place of type `[char; N]` may also be passed by shared reference. Each iteration borrows
  a contiguous UTF-8 slice of the input, with byte length at most `len(text)`. Leading, adjacent and
  trailing matches yield empty pieces. An empty string separator splits on scalar boundaries and
  includes both empty ends. An empty char array yields the whole text once.
  In a split invariant `index(piece)` is the scan cursor. It starts at zero, increases strictly
  on every pass and ends at `len(text) + 2`, including after the final empty piece. For
  `lines()` the corresponding limit is `len(text)`. It is not a count of pieces.
  [Order, boundaries and lengths](tests/spec/lang39_split.pruv), [wrong separator](tests/must_reject/lang39_split_type.pruv).
- R-6q-4 supports `for piece in data.split_byte(delimiter)` on a `[u8]` place. The delimiter is
  evaluated once as a `u8`. Each match consumes one byte, with the same cursor and empty-piece
  rules as a nonempty text delimiter. Empty input yields one empty piece. Each piece borrows
  the input as `ref [u8]`. No UTF-8 boundary is assumed. [Binary split](tests/spec/lang53_bytes.pruv).
- R-6q-4 also supports `for line in text.lines()` on a borrowed UTF-8 string. Each line is a
  borrowed slice of the input. LF terminates a line and an immediately preceding CR is part of
  that terminator. A lone CR remains in the line. Empty input yields no lines, a final terminator
  adds no extra line, and each adjacent terminator ends an empty line. `text.lines().count()`
  returns the number of lines as a `usize`. [Line boundaries and count](tests/spec/lang41_lines.pruv).
- R-6q-4 also supports `for word in &words` and `for word in words.iter()` when `words` is a
  `Vec<String>`. Each `word` borrows the current string as a read-only text view for that iteration.
  The loop keeps the vector borrowed. [Runtime](tests/spec/lang39_word_iter.pruv),
  [mutating the vector](tests/must_reject/lang39_word_iter_mutate.pruv).
  Borrowed slices support `P.iter().count()` (the length as usize). For an i64 slice, `P.iter().sum()` is its
  mathematical sum when all elements are proved nonnegative and the sum fits i64. An overflowing reduction is rejected.
  Borrowed text supports UTF-8 byte prefix and suffix tests with `starts_with` and `ends_with` in code and contracts.
  The empty pattern matches every text. A longer pattern never matches. Runtime preconditions use the same byte
  comparison as code. See [text and option contracts](tests/runtime/g18_rt_requires_option_record.pruv).
  `s.encode_utf16().count()` returns a usize between zero and the UTF-8 byte length, zero exactly for empty text.
  Slice-pair copy `dst[i..end].copy_from_slice(&src[j..limit]);` takes distinct named integer slices and usize
  endpoints. Both half-open ranges must be in bounds and equal in length. Array allocation accepts a usize length
  under the existing length obligation. On f64, `x.round()` rounds halfway cases away from zero. Conversion of
  the rounded value to i64 retains the finite range obligation. [Runtime and proof examples](tests/spec/lang43_values.pruv).
  In a value expression, `P.iter().position(predicate)` returns the index of the first match as
  `Option<usize>`. A present index is strictly below `len(P)`. `all` returns true when every
  element passes, including an empty input. `any` returns true when at least one element passes.
  Each consumer stops as soon as its answer is known. The inline predicate reads the current
  element and may read captures. String elements reach the predicate as borrowed `str`.
  [Bounds and runtime](tests/spec/lang39_consumers.pruv), [wrong result type](tests/must_reject/lang39_consumer_callback.pruv),
  [escaping predicate](tests/must_reject/lang39_consumer_escape.pruv).
- R-6q-5 **Mutable iterator loops (P16).** `for x in P.iter_mut()`, `for x in P.iter_mut().rev()`,
  `for (i, x) in P.iter_mut().enumerate()` and `for (x, y) in P.iter_mut().zip(Q.iter())` iterate a mutable place `P`
  (a `let mut` slice or fixed array, an `inout` slice parameter, or a field path of one) of the R-6q-2 scalar element
  types; `Q` is read-only as in R-6q-4, `Q.iter_mut()` is `parse/for_iterable` and a `Q` overlapping `P` is
  `parse/iter_mut_alias`. The head borrows `P` mutably for the whole loop, with or without a store in the body: a `P`
  that is not a mutable place is `type/immutable`, and a view of `P` live across the loop is `type/borrow_conflict`.
  The loop is the R-6q-4 counted
  loop: `x` names the slot `P[k]` (`rev`: `P[len(P) - 1 - k]`) and is used only as `*x` (read) and `*x = e` (store);
  any other use of `x` (a copy, an argument, `x = e`, `x[j] = e`, `x.f = e`) is `parse/iter_mut_binder`. While the body runs `P` is borrowed by the slot: a mention of `P`,
  of a field path that is a prefix or an extension of `P` (so `len(P)`, `P[j]`, `P[j] = e`, `arr_push(inout P, ..)`,
  a call taking the owning struct), or a closure literal in the body is `parse/iter_mut_alias`; sibling fields of the
  owning struct stay usable. So `len(P)` is fixed and the invariant `len(P) == E` holds. A store `*x = e` is the
  element store `P[k] = e` with its range obligation (`verify/elem_range` for `u8`/`u16`, `verify/overflow` for
  arithmetic). The loop havocs `P`, so the facts about the visited part and the frame of the unvisited part
  (`forall j in index(x)..len(P): P[j] == old(P)[j]`) are user invariants. `iter_mut` over a `Vec` is
  `type/for_iterable` (P16-2). Code: Rust emits `for x in P.iter_mut() {`, `for x in P.iter_mut().rev() {`,
  `for (i, x) in P.iter_mut().enumerate() { let i = i as i64; ..`, `for (x, &y) in P.iter_mut().zip(Q.iter()) {`,
  with `*x` reads (widened `((*x) as i64)` for narrow slice elements) and `*x = e;` stores (`*x = (e) as u8;`; a
  fixed array `[u8; N]` stores at its element type; without verification a narrow store checks its range like
  `pruv_set_u8` and stops with exit 101), so no index or bound check is emitted; LLVM emits the counted loop with index reads and stores. Both backends run every
  form. Tests: [accept and runtime](tests/spec/r6q_5_iter_mut.pruv), [reject](tests/spec/r6q_5_reject.pruv),
  [false contract](tests/spec/r6q_5_reject_contract.pruv), [length change](tests/must_reject/p16_len_change.pruv),
  [aliasing read](tests/must_reject/p16_alias_read.pruv), [aliasing store](tests/must_reject/p16_alias_write.pruv),
  [field path](tests/must_reject/p16_field_alias.pruv), [owning struct](tests/must_reject/p16_struct_alias.pruv),
  [binder copy](tests/must_reject/p16_binder_copy.pruv), [binder assign](tests/must_reject/p16_binder_assign.pruv),
  [u8 store range](tests/must_reject/p16_u8_range.pruv), [arithmetic](tests/must_reject/p16_mul_range.pruv),
  [empty collection](tests/must_reject/p16_empty_index.pruv), [frame](tests/must_reject/p16_frame.pruv),
  [zip partner](tests/must_reject/p16_zip_mut_second.pruv), [closure](tests/must_reject/p16_closure.pruv),
  [by-value slice](tests/must_reject/p16_view_param.pruv), [not iterable](tests/must_reject/p16_nonslice.pruv),
  [Vec](tests/must_reject/p16_vec.pruv), [fixed narrow arrays](tests/spec/r6q_5_fixed.pruv),
  [unverified store range](tests/spec/r6q_5_store_range.pruv), [read-only head](tests/must_reject/p16_readonly_head.pruv),
  [live view](tests/must_reject/p16_view_live.pruv), [zip self](tests/must_reject/p16_zip_self.pruv),
  [slot index store](tests/must_reject/p16_slot_index.pruv), [slot field store](tests/must_reject/p16_slot_field.pruv).
- In code, `s.chars().count()` on `str` or `String` counts Unicode scalar values without allocation and
  returns an `i64` (or `usize` where expected, like `len`) between zero and `len(s)`, zero exactly for empty text. Both backends count each scalar
  once, including combining characters and NUL. [Examples](tests/napi/entries.pruv).
- R-6q-6 **Character loops (SD-LANG-6).** `for c in P.chars()` iterates the Unicode scalar values of a `str` or
  `String` place `P` (a binding or field path) with one binder `c: char`, zero or more invariants and no `decreases`
  clause (`parse/for_decreases`); a label is allowed. An adapter after `chars()` (`.rev()`, `.enumerate()`, ...), a pair
  binder, and `chars()` as a `zip` partner are `parse/for_iterable`; `chars()` on a value that is not a `str` or
  `String` is `type/for_iterable`. The verifier uses one hidden byte offset `k` from 0 with the invariants
  `0 <= k <= len(P)` and `len(P)` unchanged, and measure `len(P) - k`; each step adds the UTF-8 width `w` of `c`. The
  facts at each step: `c` is a scalar value (R-6t-4: `0..=0x10FFFF` without the surrogates), `1 <= w <= 4`,
  `k + w <= len(P)`, and `P[k] < 128` exactly when `c < 128` and exactly when `w == 1`, with `c == P[k]` then; a
  non-ASCII `c` also gives `k + 2 <= len(P)` inside the body (before `w` is read at the step). No
  other relation between `c` and the bytes is known, so a character count is not `len(P)`. In an invariant `index(c)`
  is `k`, the bytes already visited. The body holds `P` read-only (`type/recursive_borrow`); `break` and `continue`
  are R-6r. Code: Rust emits `for c in P.chars() {`, with no offset or decode code; LLVM (SD-LANG-10) walks the bytes with the
  offset and decodes each scalar with its UTF-8 width, so the runtime sample runs on both backends. Tests: [accept](tests/spec/r6q_6_chars.pruv),
  [runtime](tests/runtime/r6q_6_chars.pruv), [count](tests/spec/r6q_6_char_count.pruv),
  [non-ASCII lead](tests/spec/r6q_6_non_ascii.pruv), [mutation](tests/spec/r6q_6_mutate.pruv),
  [adapter](tests/spec/r6q_6_adapter.pruv), [not text](tests/spec/r6q_6_not_text.pruv),
  [scalar bound](tests/must_reject/sdl6_chars_overflow.pruv), [zip](tests/must_reject/sdl6_chars_zip.pruv),
  [decreases](tests/spec/r6q_6_decreases.pruv), [pair binder](tests/spec/r6q_6_pair.pruv).
  `for (i, c) in P.char_indices()` exposes the same byte counter as an immutable `i: i64`
  alongside `c: char`. Each iteration starts at `0 <= i < len(P)` and advances by the scalar width.
  Empty text yields no pairs. The same place, invariant, borrow and adapter rules apply.
  Rust emits one `char_indices()` loop and LLVM reuses the character decoder's byte offset.
  On a `char` in code, `c.len_utf8()` and `c.len_utf16()` return `usize`. The UTF-8 width
  is 1 below U+0080, 2 through U+07FF, 3 through U+FFFF and 4 above that. The UTF-16
  width is 1 through U+FFFF and 2 above that. Both widths are exact in proofs.
  [Width and truncation](tests/spec/lang53_bytes.pruv).
  [Offsets](tests/spec/lang53.pruv), [missing binder](tests/must_reject/lang53_indices.pruv).
- R-6q-6d **Unicode classification and lowercasing.** In code, a `char` supports zero-argument
  predicates returning `bool`. The Rust backend and the generated LLVM Rust bindings use the
  same Rust standard library properties for `is_alphabetic()` (Alphabetic, including some
  combining marks), `is_numeric()` (General_Category Nd, Nl or No, i.e. `\p{N}`),
  `is_alphanumeric()` (their union), `is_whitespace()` (White_Space), `is_lowercase()`
  (Lowercase) and `is_uppercase()` (Uppercase). These properties and case mappings follow
  the host toolchain's `char::UNICODE_VERSION`. For exact `\p{L}`, `is_letter()` uses
  Lu, Ll, Lt, Lm and Lo from [Unicode 17.0.0](https://www.unicode.org/Public/17.0.0/ucd/extracted/DerivedGeneralCategory.txt).
  No normalization or grapheme segmentation takes place. Script predicates use these inclusive
  hexadecimal ranges from the Script property in
  [Scripts.txt 17.0.0](https://www.unicode.org/Public/17.0.0/ucd/Scripts.txt), excluding
  shared characters such as the Common prolonged sound mark U+30FC.
  - `is_hangul()` covers 1100..11FF, 302E..302F, 3131..318E, 3200..321E, 3260..327E, A960..A97C,
    AC00..D7A3, D7B0..D7C6, D7CB..D7FB, FFA0..FFBE, FFC2..FFC7, FFCA..FFCF, FFD2..FFD7, FFDA..FFDC.
  - `is_han()` covers 2E80..2E99, 2E9B..2EF3, 2F00..2FD5, 3005, 3007, 3021..3029, 3038..303B, 3400..4DBF,
    4E00..9FFF, F900..FA6D, FA70..FAD9, 16FE2..16FE3, 16FF0..16FF6, 20000..2A6DF, 2A700..2B81D, 2B820..2CEAD,
    2CEB0..2EBE0, 2EBF0..2EE5D, 2F800..2FA1D, 30000..3134A, 31350..33479.
  - `is_hiragana()` covers 3041..3096, 309D..309F, 1B001..1B11F, 1B132, 1B150..1B152, 1F200.
  - `is_katakana()` covers 30A1..30FA, 30FD..30FF, 31F0..31FF, 32D0..32FE, 3300..3357, FF66..FF6F, FF71..FF9D,
    1AFF0..1AFF3, 1AFF5..1AFFB, 1AFFD..1AFFE, 1B000, 1B120..1B122, 1B155, 1B164..1B167.

  `for d in c.to_lowercase()` copies a scalar place once and iterates the one to three
  scalars of Rust's locale-independent `char::to_lowercase` without allocating. In loop
  invariants `index(d)` counts output scalars. This iterator is only available in a loop.
  `s.to_lowercase() -> String` on a borrowed `str` or `String` requires `! alloc`. It applies
  Rust's full-string conversion, including contextual Greek final sigma. Both backends check
  the 2^40 byte representation limit after conversion. LLVM needs the generated Rust bindings
  for these methods. Standalone LLVM object and executable targets report `codegen/foreign_target`.
  `s.nfc() -> String` borrows a UTF-8 `str` or `String` and requires `! alloc`. It returns an
  owned canonical composition (NFC, Unicode 17.0, matching Node 26.4.0 on scalar strings).
  Both backends copy ASCII directly. For programs using NFC the Rust output or LLVM Rust
  bindings include the normalizer and Unicode tables once. The compiler derives the tables
  at build time from `unicode-normalization = "=0.1.25"`. The host compiles the emitted
  source with its own standard library and needs no normalization crate or compiler build
  directory. The same output length limit applies. Proof preserves emptiness in both directions,
  not byte length.
  [NFC effect](tests/must_reject/gapfixe2_nfc_alloc.pruv),
  [Runtime and proof](tests/spec/lang53_unicode.pruv), [wrong arity](tests/must_reject/lang53_unicode_arity.pruv),
  [missing effect](tests/must_reject/lang53_unicode_alloc.pruv).

- R-6q-6b **Step width is the push width (SD-LANG-15, gap 54).** In a `for c in P.chars()` body the step width `w`
  of R-6q-6 is the UTF-8 width of `c`: 1, 2, 3 or 4 for `c` below `0x80`, `0x800`, `0x10000` or above, the same `w`
  `string_push_char(out, c)` adds (R-6g8-2). So a loop that pushes each `c` once keeps `len(out) <= index(c)` (or
  `len(out) == index(c)`), and the pkgs text `one_line` hand shape proves `len(result) <= len(s)`. Proof story: the
  verifier reads `c` as one uninterpreted function of the bytes and the offset, `c == char_at(P, k)`, and the width at
  the step as the UTF-8 width of that same term; `chars()` decodes valid UTF-8, whose shortest-form encoding of a
  scalar value has exactly that width. Pushing another character or `c` twice still needs its own bound
  (`verify/invariant_preserved`). Code is unchanged (Rust `for c in s.chars() { out.push(c); }`, LLVM as R-6q-6).
  Tests: [accept](tests/spec/r6q_6b_push_width.pruv), [runtime](tests/runtime/sdl15_push_width.pruv),
  rejected: [other character](tests/spec/r6q_6b_other_char.pruv), [pushed twice](tests/must_reject/sdl15_chars_push_twice.pruv).
  SD-LANG-17: the width also agrees with a width computed from `i64(c)` against 128 / 2048 / 65536
  ([accept](tests/spec/r6q_6b_width_explicit.pruv), [wrong width](tests/spec/r6q_6b_width_wrong.pruv)).
- R-6q-6a **Tuple field places (SD-LANG-7).** The place `P` of `P.chars()` (and of `P.iter()` / `P.iter_mut()`) may
  step through a tuple index like a named field (`p.0.chars()`, `w.q.1.chars()`); every R-6q-6 rule and fact holds, and
  for `chars()` a component that is not text is `type/for_iterable`; `iter_mut()` needs a mutable root (`inout p`, else
  `type/immutable`), and a malformed index such as `p.00` is `parse/tuple_index`, also in a `zip` partner. Rust emits `for c in p.0.chars() {`. Proof story: the place is
  the same field path the R-6q-6 offset and its invariants range over. LLVM: as R-6q-6 (an owned tuple such as
  `(String, i64)` is `codegen/tuple_llvm_owned` first, so the runtime sample runs on Rust only).
  Tests: [accept](tests/spec/r6q_6a_tuple_chars.pruv), [runtime](tests/runtime/r6q_6a_tuple_chars.pruv),
  [iter / iter_mut](tests/spec/r6q_6a_tuple_iter.pruv),
  rejected: [not text](tests/spec/r6q_6a_tuple_not_text.pruv), [count](tests/must_reject/sdl7_tuple_chars_count.pruv),
  [read iter_mut](tests/spec/r6q_6a_tuple_iter_read.pruv), [zip index](tests/spec/r6q_6a_zip_index.pruv).
- R-6q-6c **UTF-16 unit loops (SD-LANG-30, r10).** `for u in P.encode_utf16()` iterates the UTF-16 code units of a
  `str` or `String` place `P` with one binder `u: u16`; the R-6q-6 forms hold (invariants and a label allowed; a
  `decreases` clause is `parse/for_decreases`; an adapter, a pair binder and `encode_utf16()` as a `zip` partner are
  `parse/for_iterable`; a place that is not text is `type/for_iterable`; the body holds `P` read-only,
  `type/recursive_borrow`). The verifier keeps the R-6q-6 byte offset `k` and a hidden pending flag `h` (0 or 1) with
  the low unit `l`: a scalar `c = char_at(P, k)` below `0x10000` is one unit `u == c` and steps `k` by its UTF-8 width;
  a scalar at or above `0x10000` gives the high unit `0xD800 + (c - 0x10000) / 1024`, and its step keeps the low
  unit `l = 0xDC00 + (c - 0x10000) % 1024`, sets `h = 1` and steps `k` by 4; the next pass gives `u == l` with `k`
  unchanged and its step sets `h = 0`. The measure is `2 * (len(P) - k) + h` (the high step lowers it by 7, the low
  step by 1), and the loop runs while `k < len(P)` or `h == 1`. In an invariant `index(u)` is `k` at the start of the
  pass (in the body `index` is `type/unknown_fn`, as for R-6q-6), so a high unit sees the offset of its character and its low unit the offset after it: a unit
  count is not bounded by `index(u)` alone (`verify/invariant_preserved`), but a count of the units outside
  `0xD800..=0xDFFF` is. Within these invariants `pending_low(u)` denotes the hidden `i64` flag `h`.
  The stronger invariant `units + pending_low(u) <= index(u)` reserves one byte for the low unit and
  proves the total unit bound without changing the meaning of `index`. When a character is read (no low unit pending), the R-6q-6 facts at `k` hold: the lead byte
  is ASCII exactly when the character is (and then equals it), else `k + 2 <= len(P)`. A `break` or `continue` may
  end the body. Code: Rust emits `for u in P.encode_utf16() {`; LLVM decodes the scalar with the R-6q-6 decoder at `k`
  and selects the high or low unit (the pending low unit is kept in a local), so the runtime sample runs on both
  backends. Tests: [accept](tests/spec/r6q_6c_encode_utf16.pruv), [runtime](tests/runtime/sdl30_rt_encode_utf16.pruv),
  rejected: [surrogate units](tests/must_reject/sdl30_utf16_surrogate.pruv),
  [unit count](tests/spec/r6q_6c_unit_count.pruv), [adapter](tests/must_reject/sdl30_utf16_adapter.pruv),
  [zip](tests/must_reject/sdl30_utf16_zip.pruv), [not text](tests/must_reject/sdl30_utf16_not_text.pruv),
  [decreases](tests/must_reject/sdl30_utf16_decreases.pruv), [mutation](tests/must_reject/sdl30_utf16_mutate.pruv).
  SD-LANG-31: `index(u)` is 0 on loop entry, so an invariant that needs it holds on entry
  ([index zero](tests/spec/r6q_6c_index_zero.pruv); with 1 instead it is `verify/invariant_entry`,
  [reject](tests/spec/r6q_6c_index_zero_reject.pruv)); a pair binder `for (i, u) in s.encode_utf16()` is
  `parse/for_iterable` ([pair binder](tests/must_reject/sdl31_utf16_pair.pruv)). Rows: RUST_PARITY 19.59, 19.60, 19.62.
- R-6q-7 **Vec of plain records (SD-LANG-9, gap 50).** Shared iteration over a vector of records with owned fields binds each element by reference. The binder follows the same read and move rules as a `ref S` local borrowed from `vec_get`. When iterating a vector field, a write to a disjoint sibling field is allowed. [Sibling write](tests/runtime/lang47_record_iter.pruv), [owned vector in a borrowing record](tests/spec/lang47_iter_view_owner.pruv), [overlapping write](tests/spec/lang47_iter_overlap.pruv).
  `for e in P` and `for e in P.iter()` (with every R-6q-4
  adapter) also accept `Vec<T>` with `T` a plain non-generic struct or enum: one that is `Copy` (fields and payloads
  are integers, `bool`, `f64`, fixed arrays, tuples, `Option`/`Result` and other plain records; no `String`, `Vec`, map
  or other owned field, R-6e-31 extended types excluded). `e` is a read-only copy of the element, as
  `vec_get::<T>(P, k)` gives in code, and every R-6q-2 and R-6q-4 rule and fact holds with the element at the adapter's
  position (`k`, or `len(P) - 1 - k` under `.rev()`): `e` is that element (so `e.f` is `P[k].f` and a match on `e` sees
  the variant of `P[k]`; a record with an `f64` or array field has no whole-record `==` (`type/eq_type`), and `e.x == e.x`
  on an `f64` field is IEEE and fails on NaN), `index(e)` is the visit count `k` (R-6q-4, also under `.rev()`), and the body holds `P` read-only (`type/recursive_borrow`). A `Vec`
  of a generic struct stays `type/for_iterable`. A supported non-generic record with owned fields can be read with
  `P.iter()` or by index using the borrowed `vec_get` forms. Bare iteration and chained adapters retain the Copy requirement for records. Code: Rust emits `for &e in P.iter() {` (the hand-Rust `for e in &events` loop with a `Copy`
  element); LLVM emits the counted loop over the native vector and reads each element by value, so both backends run
  it (a record with an `f64` field runs on both back ends since SD-LANG-33). Proof story: the
  loop is the R-6q-2 `while k < len(P)` with `e` bound to the element at the position; the element value is the one the
  verifier already tracks for `P[k]`. Tests: [runtime](tests/runtime/r6q_7_vec_struct.pruv),
  [shared owned element](tests/spec/r6q_7_owned_element.pruv), [element fact](tests/spec/r6q_7_vec_struct_fact.pruv), [rev position](tests/spec/r6q_7_rev_position.pruv), rejected: [rev swapped](tests/spec/r6q_7_rev_swapped.pruv), [false contract](tests/spec/r6q_7_false_contract.pruv),
  [owned element (must_reject)](tests/must_reject/sdl9_for_vec_owned.pruv),
  [no range](tests/must_reject/sdl9_for_vec_struct_bound.pruv), [write](tests/must_reject/sdl9_for_vec_struct_write.pruv).

## 6r. Loop control (P5)
```
fn pair(n: i64) -> i64
  requires 0 <= n && n <= 50
  ensures result >= -1
{
  let mut r: i64 = -1;
  'outer: for i in 0..n invariant r == -1 {
    for j in 0..n invariant r == -1 {
      if i * j == 12 { r = i * 100 + j; break 'outer; }
      if j > i { continue 'outer; }
    }
  }
  return r;
}
```
`break` and `continue` are statements; each ends its block (statements after one in the same block are
`type/loop_jump_unreachable`). Outside a `while` or `for` body they are `type/loop_jump_outside`.

- R-6r-1 **Break and continue.** `break;` leaves the innermost `while` or `for`; `continue;` ends the current
  iteration. In a `for` loop, `continue` runs the step (the next `i` or the next element), as in Rust. The verifier
  treats each `continue` as a back edge: the loop invariants must hold there and, for `while`, the `decreases`
  measure must be strictly below its value at the iteration start (`verify/invariant_preserved`,
  `verify/decreases_decrease`); as on the end-of-body edge, `>= 0` is checked at each iteration start (section 7
  item 5), so the measure may go negative only on an edge after which the condition is false; a `for` measure is generated and decreases by the step. After the loop the state is
  the join of the normal exit (invariants and the negated condition) and the state at each `break`, so a fact holds
  after the loop only if it holds on every exit. Drops of owned locals and the write-back of live `inout` place
  bindings run on every exit edge (`break`, `continue`, the end of the body and `return`). A jump may not leave a
  map iteration `for (k, v) in m` or a mutable collection `Some` arm (`type/loop_jump_map`). Code: Rust emits native
  `break;`/`continue;` with no flag variables, and LLVM branches to the loop exit, the condition, or (for a `for`
  `continue`) the step block. Tests: [accept](tests/spec/r6r_1_accept.pruv), [reject](tests/spec/r6r_1_reject.pruv),
  [false contract](tests/spec/r6r_1_reject_contract.pruv), [runtime](tests/runtime/p5_rt_loop.pruv),
  [exit edges runtime](tests/runtime/p5_rt_exit.pruv), [decreases](tests/must_reject/p5_continue_decreases.pruv),
  [outside](tests/must_reject/p5_jump_outside.pruv), [unreachable](tests/must_reject/p5_jump_unreachable.pruv),
  [map](tests/must_reject/p5_jump_map.pruv).
- R-6r-2 **Labels.** `'name: while`, `'name: loop` and `'name: for` label a loop; `break 'name;` and `continue 'name;` target it
  from any depth of nested loops. A label names a loop only (`parse/loop_label_target`); `'static`, `'_` and keyword
  labels such as `'fn`, `'loop` or `'ref` (Rust rejects them) are `parse/loop_label_name`; a label already used by an enclosing loop is `type/loop_label_duplicate`; a jump to a
  label no enclosing loop has is `type/loop_label_unknown`. The verifier rules of R-6r-1 apply to the targeted loop:
  a labeled `continue` is a back edge of that loop and a labeled `break` joins its exit state. Code: Rust emits
  `'name: for`/`'name: while` with `break 'name;`/`continue 'name;`. Tests: [accept](tests/spec/r6r_2_accept.pruv),
  [reject](tests/spec/r6r_2_reject.pruv), [false contract](tests/spec/r6r_2_reject_contract.pruv),
  [duplicate](tests/must_reject/p5_label_duplicate.pruv), [target](tests/must_reject/p5_label_target.pruv),
  [reserved name](tests/must_reject/p5_label_static.pruv), [keyword](tests/must_reject/p5_label_keyword.pruv), [ref](tests/must_reject/p5_label_ref.pruv).
- R-6r-3 **Not yet supported.** `break` followed by a value is `parse/break_value`; `loop` as an expression, and a
  `loop` statement without a `decreases` clause (R-6r-4), are `parse/loop_unsupported`; a `continue` followed by anything
  but an optional label and `;`, and a `break` missing its `;` before `}`, are `parse/loop_jump_syntax`;
  adapters beyond R-6q-4 stay `parse/for_iterable` (P15-2). Tests: [reject](tests/spec/r6r_3_reject.pruv),
  [accept](tests/spec/r6r_3_accept.pruv), [loop](tests/must_reject/p5_loop.pruv),
  [loop expression](tests/must_reject/p5_loop_expr.pruv), [continue value](tests/must_reject/p5_continue_value.pruv),
  [missing semicolon](tests/must_reject/p5_break_semicolon.pruv).
- R-6r-4 **Measured `loop` (SD-LANG-4, 2026-12-01).** `['name:] loop invariant I.. decreases m { B }` is the loop
  `while true invariant I.. decreases m { B }`: the same verifier rules (R-6r-1; invariants hold on entry and on every
  back edge, `m` is non-negative and strictly decreases on every back edge, a `break` joins the exit state). The
  `decreases` clause is required (`parse/loop_unsupported`); a second `decreases` on a loop is `parse/syntax`
  (as on `while`). A bare `loop` whose body has no `break` that leaves it (an
  unlabeled `break` outside any nested loop, or `break 'name` to its own label) never ends normally, so as the last
  statement of a function body (or of a branch that must return) it counts as a return: the function needs no trailing
  `return` (otherwise `type/missing_return`). Code: Rust `['name:] loop { .. }` (rustc treats it as diverging); LLVM
  branches on the constant condition and ends the exit block with `unreachable` when no `break` leaves the loop.
  `while true` keeps the old rule (it needs a trailing return). Tests: [accept](tests/spec/r6r_4_loop.pruv),
  [break exit](tests/spec/r6r_4_break_exit.pruv), [false contract](tests/spec/r6r_4_wrong_ensures.pruv),
  [runtime](tests/runtime/sdl4_rt_loop.pruv), [labeled exit](tests/must_reject/sdl4_loop_labeled_exit.pruv),
  [measure](tests/must_reject/sdl4_loop_decreases.pruv), [no measure](tests/must_reject/p5_loop.pruv),
  [invariant on entry](tests/must_reject/sdl5_loop_entry.pruv), [invariant kept](tests/must_reject/sdl5_loop_kept.pruv),
  [measure may be negative](tests/must_reject/sdl5_loop_neg.pruv).
- R-6r-4a **Loop ended by a deadline (SD-LANG-30, 2026-12-03; designed in SD-LANG-29, gap SD34-PB).** Hand Rust loops on a
  transport step until a line arrives or the overall deadline passes; Pruv needs `decreases` (R-6r-4). A `Loop` value
  stores one monotonic (`Instant`-based, `0..2^62`) millisecond reading: `ev_new` takes it, `ev_wait_until` and
  `ev_refresh` refresh it, and every other update keeps it. `ev_now_ms(l) -> i64` reads the stored value (an observer
  of `l`, so two reads of the same `l` agree, as the other `ev_*` observers do; no `old` is needed).
  `ev_wait_until(take l: Loop, d: i64) -> Loop`
  (`async, alloc`) requires `ev_ok(l)` and `d <= ev_now_ms(l) + 86400000` (the range of `ev_wait`); it waits, as
  `ev_wait`, for one event until the reading reaches `d` (a timeout of the inner wait at a reading below `d` waits
  again, so it never reports a timeout early) and ensures what `ev_wait` ensures except the `-1` rule, plus
  `ev_now_ms(result) >= ev_now_ms(l)` and, when `result` has no event (`ev_event_kind == 0`),
  `ev_now_ms(result) > ev_now_ms(l) || ev_now_ms(result) >= d`. The 1 MiB read cap refills, so it is not a measure;
  the second part is a program counter `left` of events allowed within one reading: set to `N` when `ev_now_ms` strictly
  grew, lowered by one on an event at the same reading, and `left == 0` leaves the loop (an error the caller reports).
  Pruv has no `max`, so the form keeps `ev_now_ms(l) < d` as an invariant: `loop invariant 0 <= left && left <= N &&
  ev_ok(l) && ev_now_ms(l) < d && d <= ev_now_ms(l) + 86400000 decreases (d - ev_now_ms(l)) * (N + 1) + left { .. }`
  under the existing R-6r-4 rule. A step whose reading grew lowers the first factor by at least 1 (the reset of `left`
  stays under `N + 1`), a step at the same reading lowers `left`, and the path where `ev_now_ms(l) >= d` must `break`
  (or return) before `continue` or the end of the body (else the invariant fails on the back edge). Without the
  `left` part, or with `left` refilled on an event, the measure does not decrease (`verify/decreases_decrease`); a
  deadline past one day is `verify/call_requires`; a `loop` with no `decreases` stays `parse/loop_unsupported` (R-6r-3).
  Code: Rust `pruv_ev_wait_until` (a loop of `pruv_ev_wait` with the remaining time) and `l.now`; LLVM the same
  runtime through the async shim. Tests: [accept](tests/spec/r6r_4a_deadline_loop.pruv),
  [runtime both backends](tests/runtime/sdl30_rt_deadline_loop.pruv), [cap loop](tests/spec/r6r_4a_cap_loop.pruv),
  rejected: [no measure](tests/spec/r6r_4a_deadline_reject.pruv),
  [no deadline break](tests/must_reject/sdl30_deadline_no_break.pruv),
  [refill on event](tests/must_reject/sdl30_deadline_refill.pruv),
  [time only measure](tests/must_reject/sdl30_deadline_time_only.pruv),
  [deadline past a day](tests/must_reject/sdl30_deadline_day.pruv). SD-LANG-31: one call outside a loop proves the
  reading did not go back and, with no event, `ev_now_ms(l) > before || ev_now_ms(l) >= d`; `ev_now_ms(l) >= d` alone
  is `verify/assert`: the contract is weaker than the runtime on purpose. The runtime returns no event only once the
  reading reaches `d` (it waits again after an earlier inner timeout), but the ensures allow a no-event result with a
  reading that grew and is still below `d`, so a proof may not assume `ev_now_ms(l) >= d` after a timeout and the
  loop form above keeps its `ev_now_ms(l) >= d` check and break. `d` exactly one day past the reading is accepted, one millisecond
  more is `verify/call_requires`. Tests: [post-check](tests/spec/r6r_4a_post_check.pruv),
  [runtime early return](tests/runtime/sdl31_rt_deadline_single.pruv),
  rejected: [reached d only](tests/must_reject/sdl31_deadline_post_no_d.pruv),
  [day plus one](tests/must_reject/sdl31_deadline_day_single.pruv). Rows: RUST_PARITY 19.59, 19.60, 19.62.
- R-6r-4b **Clock reading saturates at 2^62 ms (SD-LANG-33, 2026-12-03).** The monotonic reading stored in a `Loop`
  (R-6r-4a) is the milliseconds since the first reading in the process, capped at `2^62` (Rust
  `elapsed().as_millis().min(1 << 62)`; the LLVM backend calls the same runtime through the async shim). The proof
  assumes `0 <= ev_now_ms(l) && ev_now_ms(l) <= 2^62` for every `Loop`, so a deadline `ev_now_ms(l) + 86400000` stays in
  `i64` without an overflow check, and the cap itself is a possible value (a strict `< 2^62` is not proved,
  `verify/ensures`). At the cap the reading stops growing; `ev_wait_until` with `d` above the cap then keeps waiting for
  an event instead of reporting a timeout, so its no-event ensures (`ev_now_ms(result) > ev_now_ms(l) ||
  ev_now_ms(result) >= d`) is never returned false. The cap is about 146 million years of uptime and is not reached in a
  test. Tests: [accept](tests/spec/r6r_4b_clock_cap.pruv), rejected:
  [strict bound below the cap](tests/must_reject/sdl33_clock_below_cap.pruv).
- R-6r-4c **Fresh clock reading without a wait (SD-LANG-35, 2026-12-03).** Hand Rust takes
  `Instant::now()` before computing a new deadline. `ev_refresh(take l: Loop) -> Loop ! async`
  has no requires and neither waits nor takes an event. It stores the maximum of the previous reading
  and the current reading from the same monotonic clock as `ev_wait_until`. It ensures
  `ev_now_ms(result) >= ev_now_ms(l)` and `0 <= ev_now_ms(result) && ev_now_ms(result) <= 2^62`
  (R-6r-4b). Every other observer retains its previous value, including error, last, event slot and
  kind, per-slot kind, EOF and write-open flags, buffered bytes, exit status, capacity, and count.
  Code: Rust `l.now = pruv_ev_clock().max(l.now)`; LLVM calls the same helper through the async shim.
  Tests: [accept](tests/spec/r6r_4c_refresh.pruv), [spec reject](tests/spec/r6r_4c_refresh_reject.pruv),
  [runtime both backends](tests/runtime/sdl35_rt_refresh.pruv),
  rejected (`verify/assert`): [equality](tests/must_reject/sdl35_refresh_same.pruv),
  [strict increase](tests/must_reject/sdl35_refresh_strict.pruv).
- R-6r-5 **Value `if` of `Result<(), E>` (SD-LANG-5, 2026-12-01).** `()` counts as a value payload, so a value `if`
  or `match` may choose a `Result<(), E>` (and `Option<E>`, `Result<P, E>`) when `E` and `P` are values (R-6w-2), as in
  hand Rust `let e = if wire { env_check_wire(n) } else { env_check(n) };`. Each arm is proved under its path
  condition (R-6w-3) and the callee's `ensures` hold for the chosen arm. A `Result` with a `String` payload stays
  `type/value_branch_type`; a bare `unit` value `if` is rejected before that (`type/unit_let` for `let u: () = ..`,
  `type/return_type` for a returned `()`). A value `if` written directly as a call argument is not R-6r-5 yet (bind it
  with `let` first; SD-LANG-6). Code: Rust `(if c { a } else { b })`, `Ok::<(), E>(())` for a
  literal arm; LLVM the `{i1, payload}` pair of the chosen arm. Tests: [accept](tests/spec/r6r_5_value_if_result.pruv),
  [runtime both backends](tests/runtime/sdl5_rt_value_if_result.pruv), rejected:
  [wrong ensures](tests/must_reject/sdl5_value_if_result_wrong.pruv),
  [String payload](tests/must_reject/sdl5_value_if_result_string.pruv),
  [String payload, spec](tests/spec/r6r_5_string_reject.pruv).

## 6s. Tuples (P6)
```
fn div(a: i64, b: i64) -> Result<(i64, i64), String> ! alloc
  requires 0 <= a && 1 <= b && b <= 1000
  ensures is_ok(result) ==> ok_val(result).0 * b + ok_val(result).1 == a
{
  return Ok::<(i64, i64), String>((a / b, a % b));
}
```
A tuple type `(T1, .., Tn)` has 2 to 8 components (`parse/tuple_arity`); `()` stays the unit type and is not a
component (`parse/tuple_component`). Components are scalars, structs, enums, tuples and owned values (`String`,
`Vec<T>`, arrays). A tuple is a value type with fields `0`, `1`, .. and follows the struct rules for moves, drops and
borrows.

- R-6s-1 **Literals and projection.** `(a, b)` builds a tuple where its type is known: a typed `let`, a call argument,
  a `return`, a field or a turbofish constructor payload such as `Ok::<(A, B), E>((a, b))`; elsewhere it is
  `type/tuple_needs_type`. `t.0`, `t.1`, .. read a component (`t.1.0` for nested tuples); an index past the last
  component is `type/unknown_field` and a non-decimal index such as `t.01` is `parse/tuple_index`. `t.i = e;`
  assigns a component of a `let mut` tuple. The verifier models a tuple as a struct with one field per component, so
  contracts state facts about components (`result.0 == p.1`). Code: Rust emits native tuples, `(A, B)` types,
  `(a, b)` literals and `t.0` projections; LLVM lays a scalar tuple out like a struct. Tests:
  [accept](tests/spec/r6s_1_accept.pruv), [reject](tests/spec/r6s_1_reject.pruv),
  [false contract](tests/spec/r6s_1_reject_contract.pruv), [runtime](tests/runtime/p6_rt_scalar.pruv),
  [arity](tests/must_reject/p6_arity.pruv), [unit component](tests/must_reject/p6_component.pruv),
  [index](tests/must_reject/p6_index.pruv), [range](tests/must_reject/p6_field_range.pruv),
  [untyped literal](tests/must_reject/p6_literal_untyped.pruv).
- R-6s-2 **Destructuring.** `let (a, mut b, _): (A, B, C) = e;` binds each component; patterns nest
  (`let (x, (mut y, _)): (i64, (i64, i64)) = t;`) and `_` skips a component. The type annotation is required
  (`parse/tuple_needs_type`) and the pattern has one binder or `_` per component (`parse/tuple_pattern_type`). The
  verifier sees one `let` per component of a fresh temporary, so each binder equals its component. Code: Rust folds
  the lowered lets back into one `let PAT: T = e;`. Tests: [accept](tests/spec/r6s_2_accept.pruv),
  [reject](tests/spec/r6s_2_reject.pruv), [false contract](tests/spec/r6s_2_reject_contract.pruv),
  [pattern arity](tests/must_reject/p6_pattern_arity.pruv), [needs type](tests/must_reject/p6_needs_type.pruv).
- R-6s-3 **Owned components.** Destructuring `let (k, s): (String, S) = move t;` moves every owned component out of
  `t` once; `t` is consumed. `let k: String = move t.0;` moves one component out of a tuple local as a partial move
  (R-6g8-5): the other components stay readable, and a later read of `t` whole or of `t.0` is `type/foreign_move`
  until `t.0` or `t` is assigned again. Each owned component is dropped once.
  An owned tuple is an Option/Result payload only where an owned struct is (`type/type_argument` otherwise). A
  tuple whose components LLVM stores like struct fields (arrays, `Vec<i64>`, `Vec<bool>`) runs on LLVM; one with a
  `String` or another owned collection outside R-6p-17 needs the Rust backend, and LLVM reports `codegen/tuple_llvm_owned` (P12). Tests:
  [accept](tests/spec/r6s_3_accept.pruv), [reject](tests/spec/r6s_3_reject.pruv),
  [false contract](tests/spec/r6s_3_reject_contract.pruv), [runtime](tests/runtime/p6_rt_owned.pruv),
  [moved tuple](tests/must_reject/p6_moved_reuse.pruv), [partial move](tests/must_reject/p6_partial_move.pruv),
  [LLVM](tests/must_reject/p6_llvm_owned.pruv).
- R-6s-4 **Tuples in collections.** `Vec<(A, B)>` holds tuples, also with owned components: `vec_push` moves a tuple
  in, `vec_get::<(A, B)>(v, i).0` borrows a component. `for x in v` over elements with owned components stays
  `type/for_iterable` (P15-2/P16); index the Vec instead. Tests: [accept](tests/spec/r6s_4_accept.pruv),
  [reject](tests/spec/r6s_4_reject.pruv), [runtime](tests/runtime/p6_rt_owned.pruv),
  [for](tests/must_reject/p6_for_owned.pruv).
- R-6s-5 **Payloads and limits.** Tuples are `Result`/`Option` payloads and function parameters and results;
  contracts project through `ok_val(result).0` and `some_val(result).1`; `match` arms take tuple patterns such as
  `Some((a, b))` (R-6u-1). Not yet supported: tuple structs `struct P(A, B);`
  (`parse/tuple_struct`); tuple types inside a generic declaration (`parse/tuple_generic`). Tuples in a module
  program follow R-6p-7. Tests: [accept](tests/spec/r6s_5_accept.pruv),
  [reject](tests/spec/r6s_5_reject.pruv), [false contract](tests/spec/r6s_5_reject_contract.pruv),
  [runtime](tests/runtime/p6_rt_result.pruv), [tuple struct](tests/must_reject/p6_tuple_struct.pruv),
  [generic](tests/must_reject/p6_generic.pruv), [arity](tests/must_reject/p6_module.pruv).

## 6t. Constants and characters (P7)
```
const LIMIT: i64 = 4 * 1024;
const FIRST: char = 'A';

fn is_digit(c: char) -> bool
  ensures result == ('0' <= c && c <= '9')
{
  return '0' <= c && c <= '9';
}
```
- R-6t-1 **Characters.** `char` is a Unicode scalar value: `0..=0x10FFFF` without the surrogates `0xD800..=0xDFFF`.
  It is a Copy value with `== != < <= > >=`; arithmetic and unary `-` on it are `type/char_op`, a char is not an array index and an integer
  literal where a char is expected is `type/type_mismatch`. Literals: `'a'`, the escapes `\n \r \t \0 \\ \' \"`,
  `\xHH` up to `\x7F` and `\u{H..}` (1 to 6 hex digits, `_` allowed after the first, a scalar value). `b'a'` is a `u8` byte literal (ASCII
  characters and the same escapes except `\u{..}`, `\xHH` up to `\xFF`; `b'\u{41}'` is `parse/char_literal`). An empty literal, more than one character, a surrogate or an
  out-of-range escape is `parse/char_literal` (`'if'` too: a quote right after a name ends a char literal, not a label). The verifier models a char as an integer with that range. Code: Rust
  emits `char` and each literal as a Rust literal of the same value (`'\u{1F600}'` may print as `'😀'`); LLVM uses `i32`. Tests: [accept](tests/spec/r6t_1_accept.pruv),
  [reject](tests/spec/r6t_1_reject.pruv), [false contract](tests/spec/r6t_1_reject_contract.pruv),
  [runtime](tests/runtime/p7_rt_char.pruv), [surrogate literal](tests/must_reject/p7_char_literal.pruv),
  [empty literal](tests/must_reject/p7_char_literal_empty.pruv), [arithmetic](tests/must_reject/p7_char_op.pruv),
  [negation](tests/must_reject/p7_char_neg.pruv), [two characters](tests/must_reject/p7_char_multi.pruv),
  [`\u{_..}`](tests/must_reject/p7_char_u_underscore.pruv), [byte `\u{..}`](tests/must_reject/p7_byte_u_escape.pruv), [index](tests/must_reject/p7_char_index.pruv),
  [word width](tests/must_reject/p7_char_word_width.pruv).
- R-6t-2 **Char conversions.** `u32(c)` (and any width that holds `0..=0x10FFFF`) converts a char to its code
  point; `char(x)` converts from `u32`, `u8` or `char`. Every other conversion to or from char, including from a non-integer, is `type/char_cast`. `char(b)`
  of a `u8` always fits; `char(x)` of a `u32` is a range obligation: the verifier must prove `x` is a scalar value
  (`verify/cast_range`), and in contracts the conversion is rejected like every narrowing cast. Code: a proven
  conversion is `char::from_u32_unchecked`; under `--no-verify` Rust uses `char::try_from` and LLVM a range test,
  both stopping with "cast out of range". Tests: [accept](tests/spec/r6t_2_accept.pruv),
  [reject](tests/spec/r6t_2_reject.pruv), [false contract](tests/spec/r6t_2_reject_contract.pruv),
  [runtime](tests/runtime/p7_rt_char_proven.pruv), [run-time check](tests/runtime/p7_rt_char_cast_fail.pruv),
  [narrowing](tests/must_reject/p7_char_narrow.pruv), [from bool](tests/must_reject/p7_char_cast_bool.pruv),
  [in a contract](tests/must_reject/p7_char_contract_cast.pruv).
- R-6t-3 **Constants.** `const NAME: T = expr;` at module level declares a constant of an integer width, `char`, `f64` or a fixed table as below
  (`type/const_type` for other types, including bool). For integer and character constants the compiler evaluates `expr` at compile time from literals,
  other constants (in any order; a cycle is `type/const_expr`), `+ - * / %`, unary `-` and int-width or char
  conversions; anything else is `type/const_expr`. `/` and `%` take the run-time domain (section 7: truncate toward zero and exclude the overflow pair): a zero divisor is `type/const_div_zero` and a
  minimum divided by -1 is `type/const_range`. Every value is checked against the type it has: the operands and result of an
  arithmetic step against `T`, the operand of a conversion against its own type and the result against the target
  (`type/const_range`). An operand of another type, or an integer literal as a char constant, is `type/const_type`. A use of the name is the value, so the verifier knows it exactly. A parameter, local, binder,
  `for` binder, function or field named like a constant, or a second constant of the same name, is `parse/const_shadow`. A constant name is upper case (`A-Z`, digits, `_`, starting with a letter), as in Rust style; any other name, `result` included, is `parse/const_name`. A constant is an ordinary typed operand: `1 + N` with `N: u8` is `u8`, `0..N` is a range and `a[N]` an index. Constants
  and `pub const` in a module program follow R-6p-7 (parity row P7-3).
  A fixed table such as `const T: [i64; 3] = [2, 3, 5];` holds one integer width or static `str`
  literals. List and repeat initializers must match the declared length (`type/fixed_array_length`).
  The storage cap of R-6t-4 applies. Integer cells use the scalar constant evaluator and can refer
  to scalar constants in any declaration order and to cells of earlier tables in the same file.
  Scalar initializers cannot refer to table cells. In code and contracts
  a table is read as `T[i]` with a closed integer constant expression for `i` (`type/const_expr` for
  a dynamic index). The compiler checks `0 <= i < N` at compile time (`type/const_range`), even with
  `--no-verify`. The proof and LLVM use the selected value, and Rust retains the named integer table access.
  [Runtime](tests/runtime/lang48_const.pruv), [length](tests/must_reject/lang48_length.pruv),
  [bounds](tests/must_reject/lang48_index.pruv), [width](tests/must_reject/lang48_cell.pruv).
  A binary64 constant accepts float literals, other binary64 constants, unary negation,
  integer-to-float constant casts and binary `+ - * /`. Each arithmetic step follows R-6z1-3,
  including rounding, signed zero, infinities and NaN. A nonconstant initializer is
  `type/const_expr`. [Folded constants](tests/spec/lang41_float_const.pruv). Code: Rust emits `const NAME: T = value;` with the evaluated value and
  spells uses by name; LLVM uses the value. Tests: [accept](tests/spec/r6t_3_accept.pruv),
  [reject](tests/spec/r6t_3_reject.pruv), [false contract](tests/spec/r6t_3_reject_contract.pruv),
  [runtime](tests/runtime/p7_rt_const.pruv), [call](tests/must_reject/p7_const_expr.pruv),
  [cycle](tests/must_reject/p7_const_cycle.pruv), [bool](tests/must_reject/p7_const_type.pruv),
  [mismatch](tests/must_reject/p7_const_mismatch.pruv), [division](tests/must_reject/p7_const_div_zero.pruv),
  [range](tests/must_reject/p7_const_neg_range.pruv), [char range](tests/must_reject/p7_const_char_range.pruv),
  [shadow](tests/must_reject/p7_const_shadow.pruv), [duplicate](tests/must_reject/p7_const_dup.pruv),
  [duplicate name](tests/must_reject/p7_const_pub.pruv), [lower case](tests/must_reject/p7_const_result.pruv),
  [for binder](tests/must_reject/p7_const_for_binder.pruv), [char from int](tests/must_reject/p7_const_char_int.pruv),
  [negative division](tests/must_reject/p7_const_neg_div.pruv).
- R-6t-4 **Fixed-length arrays (values).** `[T; N]` is a local value type written in a `let` annotation;
  `T` is an integer of any supported width, `char`, `bool`, `f64` (8 bytes, R-6z1-6), or a flat tuple of these
  scalar types. The tuple element size includes alignment between fields and trailing padding in declaration order.
  `N` is a closed constant expression (literals,
  constants, `+ - * / %`, casts) evaluated in its own width, `>= 0`; `N = 0` is allowed. One array holds at most
  65536 bytes (element size times `N`, overflow included). The literals are `[a, b, c]` (all elements of one type; an
  annotation fixes it, otherwise the first element that is not a bare integer literal, otherwise `i64`) and `[x; N]`
  (`x` evaluated once). Elements are evaluated left to right; an index target is evaluated before its index, and
  `a[i] = v` evaluates `i`, then `v`, then stores. Assignment and `let b: [T; N] = a` copy the whole array, and
  `a = [a[1], a[0]]` evaluates the whole right side before storing. `len(a)` is `N` (an `i64`). Proof: the array is
  an SMT array with the constant length `N`; an index `0 <= i < N` is an obligation (`verify/index_oob`), so a
  constant in-range index needs no runtime check, and a read is known to lie in the element's range (also after a
  loop that writes the array, which forgets the values). Code: Rust
  `[T; N]` by value, a proven index as `get_unchecked`, an unproven one checked with the usual out-of-bounds panic;
  LLVM `[N x E]` (bool as `i8`, char as `i32`) in a stack slot, copies by `memcpy`. A zero-length literal is
  written `[x; 0]` (`[]` stays the empty view). Parameters and results (P7-1 B): a `[T; N]` parameter is passed by
  value (a copy, no `alloc` effect) and a `[T; N]` result is returned by value; an `inout a: [T; N]` parameter
  writes the caller's array in place, keeps its length `N` and element range across the call, and `old(a)`,
  `old(a)[i]` and `len(old(a))` name its entry value. A `[T; N]` argument is lent as the read-only `[T]` of the same
  element (`[i64]`, `[u8]`, `[u16]`, `[bool]`) for the duration of one call of a Pruv function whose parameter is a
  plain `[T]` (not `take`, not `inout`, not `trusted`/extern, and not a function whose result borrows its arguments
  with `from`), generic ones included (`count::<i64>(a)` for `fn count<T: Element>(a: [T])`); the callee sees
  `len(a) == N`. A place binding `let d = inout a` (also `inout if c { a } else { a }` or a choice between fixed
  fields of one struct) names the same storage and can be passed on as `inout d`. Code: Rust passes `[T; N]` by value and lends `&a[..]`; LLVM passes a
  pointer to a fresh caller copy (by value), to the caller's slot (`inout`) or to caller storage for the result,
  and lends the slot address with the constant length. A host entry (a non-generic `pub` function of the program
  root that is not a `pred` or an `impl` function) or a `trusted rust fn` with a fixed-length array anywhere in its
  signature is `type/fixed_array_position` (an `extern fn` is `parse/reserved_name` before that), and in the
  legacy (no `pub`) mode such a function is internal only. A `pub` function of a child module or a dependency is not
  a host boundary: it takes and returns `[T; N]` (also inside struct fields, narrow elements included) by value like
  a private function (L-gaps 20, 4.4c-IS). Tests: [module](tests/runtime/g4_lgaps20_fixed_module/root.pruv),
  [module index](tests/must_reject/g4_lgaps20_fixed_module_oob/root.pruv). `Option<[T; N]>` (L-gaps 20) stands
  wherever `[T; N]` itself may (local, parameter, result, field of a non-generic struct or enum) and nowhere else (a
  `Vec` element, generic field, tuple component, other type argument or `Result` payload is
  `type/fixed_array_position`, `Option<Option<[T; N]>>` `type/type_argument`); it is a plain value written `Some::<[T; N]>(a)` /
  `None::<[T; N]>`. A `Some(a)` binder is a read-only `[T; N]` with `len(a) == N` and the element range, a contract
  reads `some_val(o)[i]` under the partial-operation rule, and `==` on it is `type/eq_type` (the payload cells past N
  are free in the proof). Rust emits `Option<[T; N]>`; LLVM stores `{ i1, [N x E] }`, builds `Some::<[T; N]>(a)` by
  copying from the storage of `a`, and copies the payload into fresh storage for the binder. Tests: [option](tests/runtime/lgaps20_option_fixed.pruv),
  [binder index](tests/must_reject/lgaps20_option_fixed_oob.pruv),
  [some_val index](tests/must_reject/lgaps20_option_fixed_some_val_oob.pruv),
  [eq](tests/must_reject/lgaps20_option_fixed_eq.pruv), [Vec](tests/must_reject/lgaps20_option_fixed_vec.pruv),
  [generic field](tests/must_reject/lgaps20_option_fixed_generic_field.pruv),
  [tuple](tests/must_reject/lgaps20_option_fixed_tuple.pruv), [host](tests/must_reject/lgaps20_option_fixed_host.pruv),
  [field eq](tests/must_reject/lgaps20_option_fixed_eq_field.pruv),
  [Result payload](tests/must_reject/lgaps20_option_fixed_result_payload.pruv),
  [nested](tests/must_reject/lgaps20_option_fixed_nested.pruv),
  [user generic](tests/must_reject/lgaps20_option_fixed_user_generic.pruv),
  [generic enum](tests/must_reject/lgaps20_option_fixed_generic_enum.pruv),
  [binder write](tests/must_reject/lgaps20_option_fixed_binder_write.pruv),
  [unguarded some_val](tests/must_reject/lgaps20_option_fixed_unguarded.pruv),
  [trusted](tests/must_reject/lgaps20_option_fixed_trusted.pruv).
  Fields (P7-1 B): a non-generic struct may hold `[T; N]` fields by value; the struct stays a plain
  value (copy on assignment), `s.f[i]`, `s.f[i] = v` (also through `inout` and nested struct paths) and
  `s.f = <array>` work like a local array, a contract sees `len(s.f) == N` and the element range, and `old(s).f[i]`
  names the entry value. The host entry / `trusted rust fn` signature check looks through struct fields, so such a struct cannot
  cross that boundary either. Code: Rust a `[T; N]` struct field; LLVM `[N x E]` inline in the struct. A variant
  of a non-generic enum may hold `[T; N]` fields the same way (`E::A(a)` copies `a` in, a `match` binder is a
  read-only copy with length `N` and the element range); `==` on such an enum is `type/eq_type`, and the host entry
  signature check looks through variant fields too. Code: Rust a `[T; N]` variant field; LLVM `[N x E]` in the payload.
  Contracts (P7-1 B): a literal `[a, b]` / `[x; N]` may appear in `requires`, `ensures`, `assert`, `invariant`,
  `decreases` and quantifier bodies; its index must be proven in range like any contract index (`contract_domain` in
  `requires`), and `len` of a literal is `N`. `for x in a` over a fixed array is R-6q-2. Slice patterns (P7-1 B): a
  `match` on a `[T; N]` place takes prefix patterns of exactly `N` elements or of at most `N` with an unnamed `..`;
  binders read `a[i]` with the element type. Another length or a later arm (only the first arm can match) is
  `type/match_arms`, and a named rest `rest @ ..` (a view of the array) `type/fixed_array_operation`.
  In a contract a struct literal or enum constructor takes a `[T; N]` field from a variable or a field path
  (`S { a: p }`, `E::A(s.a)`), and `variant_field(e, E::A, a)` reads a fixed field; a literal or call there is
  `type/fixed_array_operation` (bind it with a `let` first). Such a constructor also works where the contract builds a real value
  (`size(S { a: p })`, `variant_field` in a program with recursive types); the array adds nothing to `size`.
  Rejected: `[T; N]` as a field of a generic struct or enum, a tuple component or type argument (other than the
  direct payload of `Option`), and
  nested fixed arrays, are `type/fixed_array_position`; an element type other than a scalar (a view `[T]` too) is
  `type/fixed_array_element`; a negative or oversized length is `type/fixed_array_length`; a non-constant length is
  `type/const_expr` and a `bool` (a literal, `!`, a comparison, `&&`/`||`) or `char` length `type/const_type`; whole-array `==`/`!=`, use as a view `[T]`
  outside the call-duration lend (a `[T]` or `ref [T]` local, a `take` argument, an argument of a `from` function or
  of a call inside a contract) are `type/fixed_array_operation`; a wrong element
  count is `type/type_mismatch`, and an `inout [T]` parameter given a `[T; N]` is `type/inout_argument` unless R-6t-4d allows the lend; `copy(a)`
  of a fixed local is a new owned `[T]` (R-6t-4e, SD-LANG-3), `move a` `type/foreign_move` (a fixed array is a plain value) and a
  fixed array as a `par` branch argument `type/parallel_argument`. Fields of generic types, tuples, type
  arguments, nested arrays and a named rest in a slice pattern are parity row P7-8. The length bound `[T; <=N]`
  (section 7a) is unchanged. Tests: [accept](tests/spec/r6t_4_accept.pruv), [reject](tests/spec/r6t_4_reject.pruv),
  [index](tests/spec/r6t_4_reject_index.pruv), [literals](tests/runtime/p7_rt_fixed_literal.pruv),
  [order](tests/runtime/p7_rt_fixed_eval.pruv), [proven](tests/runtime/p7_rt_fixed_proven.pruv),
  [unverified](tests/runtime/p7_rt_fixed_oob_unverified.pruv), [for](tests/runtime/p7_rt_fixed_for.pruv),
  [contract literals](tests/runtime/p7_rt_fixed_contract_lit.pruv),
  [slice patterns](tests/runtime/p7_rt_fixed_slice_pattern.pruv), [enum fields](tests/runtime/p7_rt_fixed_enum.pruv), [contract ctors](tests/runtime/p7_rt_fixed_enum_contract.pruv), [real ctors](tests/runtime/p7_rt_fixed_g9_ctor.pruv), [place if](tests/runtime/p7_rt_fixed_place_if.pruv), [generic lend](tests/runtime/p7_rt_fixed_generic_lend.pruv),
  [move](tests/must_reject/p7_fixed_move.pruv), [par](tests/must_reject/p7_fixed_par.pruv), [copy](tests/must_reject/p7_fixed_copy.pruv),
  [type](tests/must_reject/p7_array_type.pruv),
  [char element](tests/must_reject/p7_array_char_type.pruv), [owned](tests/must_reject/p7_fixed_owned.pruv),
  [nested](tests/must_reject/p7_fixed_nested.pruv), [field](tests/runtime/p7_rt_fixed_field.pruv),
  [nested field](tests/runtime/p7_rt_fixed_field_nested.pruv), [host field](tests/must_reject/p7_fixed_field_host.pruv),
  [length](tests/must_reject/p7_fixed_large.pruv),
  [equality](tests/must_reject/p7_fixed_eq.pruv), [argument](tests/must_reject/p7_fixed_arg.pruv),
  [count](tests/must_reject/p7_fixed_count.pruv), [out of bounds](tests/must_reject/p7_fixed_oob.pruv),
  [by value and inout](tests/runtime/p7_rt_fixed_param.pruv), [lend](tests/runtime/p7_rt_fixed_borrow.pruv),
  [lend to from](tests/must_reject/p7_fixed_borrow_from.pruv), [inout view](tests/must_reject/p7_fixed_inout_view.pruv),
  [lend element](tests/must_reject/p7_fixed_borrow_elem.pruv).

## 6u. Patterns (P8)

Tuple patterns in match arms, `if let` and `let else` (bundle P8a). The checker decides each pattern once: it expands
`if let` and `let else` into a full `match` whose missing variants take the else block, and lowers each tuple pattern
into one `let` per component of the bound payload. The verifier and both backends read that one result. The Rust
backend prints the source form back (`if let`, `let .. else`, nested tuple patterns) for scalar targets; a borrowed
enum or collection target prints the equivalent full `match`. Slice patterns lower to a chain of length tests
over the target (R-6u-4) and `while let` lowers to a loop whose head is a full `match` that breaks on the other
variants (R-6u-5).

- R-6t-4a **`copy_range` into a fixed array place (SD-LANG 4, 2026-11-30).** The destination of
  `copy_range(inout d, i, src, j, n)` may be a mutable `[T; N]` place (a `let mut` local, an `inout` parameter or a
  field of one) with `T` `i64`, `u8` or `u16`; the source is a `[T]` view (for `u8` also a `str` value under
  R-6g5-1: a literal, a `str` parameter or local) or the same place (a `copy_within` shape). A const-generic
  `[T; N]` parameter is not covered (`type/type_mismatch`). The obligations are those of a `[T]` destination with `len(d) == N`:
  `i, j, n >= 0`, `i + n <= N`, `j + n <= len(src)`; afterwards `d[p]` is `src[j + p - i]` inside the range and
  unchanged outside, and the length stays `N`. Rust copies into the array slice (`copy_from_slice` /
  `copy_within`); LLVM passes the place address and the constant `N` to the same memcpy / memmove path, with the
  same runtime checks under `--no-verify`. Unchanged: a `[bool; N]` destination, `copy_within` / `arr_push` on a
  fixed local and a source of another element type stay `type/type_mismatch`; `arr_sort` on a fixed place stays
  `type/sort_elem`; `copy_within` on a fixed field and an immutable fixed local stay `type/inout_argument`; lending a fixed place as a mutable `[T]` parameter is R-6t-4d (SD-LANG-2); binding a fixed result
  as a `[T]` local directly stays as it is; `copy` it (R-6t-4e). Tests: [accept](tests/spec/r6t_4a_copy_range_fixed.pruv),
  [str source](tests/spec/r6t_4a_copy_range_fixed_str.pruv), [reject copy_within](tests/spec/r6t_4a_within_fixed.pruv),
  [runtime](tests/runtime/sdlang_4_copy_range_fixed.pruv), must_reject `sdlang_4_*`.
- R-6t-4c **A `[u8]` / `[u16]` element read into a narrow place (SD-LANG-1 3, 2026-12-01).** A `[u8]` or
  `[u16]` element read `s[i]` is typed `i64` (R-6t-1). When that bare read (an `Index` of a `[u8]` / `[u16]`
  variable, nothing around it) is the value of an element store into a `u8` / `u16` fixed array place
  (`d[i] = s[i]` on `[u8; N]` / `[u16; N]`) or of a `let` declared `u8` / `u16`, the checker rewrites it to the
  cast `u8(s[i])` / `u16(s[i])` (R-6t-3). The cast range follows from the element facts, so the verified program
  needs no extra `requires` (the `verify/cast_range` obligation of the cast is discharged by those facts); under `--no-verify` both backends keep the checked cast (`try_from`, panic "cast out
  of range"). Verified Rust and LLVM load the stored width directly, including for an explicit matching cast. Unchanged: any other expression (`s[i] + 1`), an
  `[i64]` source and a `u8` field place stay `type/type_mismatch`; binding a fixed `[u8; N]` result as a `[u8]`
  local directly stays as it is (`copy` it, R-6t-4e); lending a fixed place as a mutable `[u8]` parameter is R-6t-4d. Tests:
  [accept](tests/spec/r6t_4c_narrow_elem.pruv), [reject i64 source](tests/spec/r6t_4c_narrow_i64.pruv),
  [reject expression](tests/spec/r6t_4c_narrow_expr.pruv), [reject ensures](tests/spec/r6t_4c_narrow_ensures.pruv),
  [runtime](tests/runtime/r6t_4c_narrow_elem.pruv).
- R-6t-4d **A fixed place lent to an `inout [T]` parameter (SD-LANG-2 3, 2026-12-01).** A whole `[T; N]` local
  declared `let mut` or an `inout [T; N]` parameter may be passed `inout` to an `inout [T]` parameter of a function
  declared in the program when the element types are equal and that parameter is not in the resize set (R-6t-4a's
  `resize_params`: the callee, or any function it forwards the parameter to, never grows, shrinks or reserves it).
  The check runs after all bodies, so forwarding is followed. The callee sees `len(d) == N` for the call and the
  caller keeps `len(a) == N` (a fixed array has no other length); element facts after the call come only from the
  callee's `ensures`, as for any inout array. Rust lends `&mut a` (the unsized coercion `&mut [T; N]` to `&mut [T]`);
  LLVM passes the fixed storage address and the constant `N` (the non-resizing `ptr, i64` ABI). Rejected, all
  `type/inout_argument`: a parameter in the resize set (`arr_push`, `arr_reserve`, forwarded to such a function),
  a library callee (only program functions are followed), another element type, a non-`mut` local, a
  field, element or call place written as the argument (a place binding `let q = inout s.buf; f(inout q);` lends
  through the binding and is accepted; the verifier drops the element facts of `s.buf` as for any inout call).
  A callee whose closure writes to the captured parameter (an `FnMut` capture, no body to follow) is treated as
  resizing (conservative, `type/inout_argument`); a closure that only reads it is accepted. A builtin called directly keeps its own operand rule (`arr_push(inout a, x)` on a
  `[T; N]` is `type/type_mismatch`). Tests: [accept](tests/spec/r6t_4d_fixed_inout.pruv),
  [reject push](tests/spec/r6t_4d_fixed_inout_push.pruv), [reject forwarded](tests/spec/r6t_4d_fixed_inout_fwd.pruv),
  [reject reserve](tests/spec/r6t_4d_fixed_inout_reserve.pruv), [reject element type](tests/spec/r6t_4d_fixed_inout_elem.pruv),
  [runtime](tests/runtime/r6t_4d_fixed_inout.pruv), [runtime param](tests/runtime/r6t_4d_fixed_inout_param.pruv).
- R-6t-4e **`copy` of a fixed local is an owned `[T]` (SD-LANG-3 3, 2026-12-01).** `copy(a)` where `a` is a
  `[T; N]` local or parameter (written as a bare name) has type `[T]`: a new owned array of length `N` holding the
  elements of `a`; it is `! alloc`. Before SD-LANG-3 this was `type/type_mismatch`. `a` stays usable (a fixed array
  is a plain value, no last-use move applies) and the two do not alias: writes to the copy leave `a` unchanged,
  and the verifier knows `len(copy(a)) == N` and every element. Rust emits `a.to_vec()`; LLVM calls `pruv_copy` /
  `pruv_copy_v2` on the fixed storage with the constant `N`. The element type is `i64`, `u8`, `u16` or `bool`; a
  fixed array of any other element is `type/type_mismatch` before codegen. SD-LANG-4: the argument may also be a call whose result is a
  fixed array (`copy(fmt(x))`, Rust `fmt(x).to_vec()`); the callee's `ensures` facts hold for the copy, and LLVM copies
  from the caller's result slot, which needs no free. The result keeps the element
  type (`let v: [i64] = copy(a)` on a `[u8; N]` is `type/type_mismatch`). Tests:
  [accept](tests/spec/r6t_4e_copy_fixed.pruv), [reject alias](tests/spec/r6t_4e_copy_fixed_alias.pruv),
  [reject element type](tests/spec/r6t_4e_copy_fixed_elem.pruv), [runtime](tests/runtime/r6t_4e_copy_fixed.pruv),
  must_reject `sdlang_3_*`, [call argument](tests/spec/r6t_4e_copy_call.pruv),
  [call argument, wrong ensures](tests/spec/r6t_4e_copy_call_wrong.pruv), [call argument runtime](tests/runtime/sdl4_rt_copy_call.pruv),
  [moved local / field runtime](tests/runtime/sdl4_rt_copy_moved.pruv). A `copy` of a fixed local or fixed field that the
  enclosing return moves is still a new `Vec` (`stamp.to_vec()`): the move shortcut of an owned array local does not
  apply to a plain fixed value (gap 11b).
- R-6t-5 **Function length parameters and fixed arrays of string literals.** A function may declare
  `const N: i64` in its generic parameter list, alongside ordinary type parameters. Structs and enums
  cannot declare const parameters. In an array type `[T; N]` or repeat literal `[x; N]`, a length
  parameter must stand alone. A length such as `N + 1` is rejected there. In the body and contracts
  `N` itself is an immutable `i64` value. Its proof term is the same length as `len(a)` for `a: [T; N]`,
  and each specialization replaces it with the concrete integer. [Runtime](tests/runtime/lang48_const.pruv),
  [unknown name](tests/must_reject/lang48_unknown.pruv), [precondition](tests/must_reject/lang48_requires.pruv). An abstract element type must have the `Element` bound. Its length is bounded
  using the widest admissible element so that one bound applies throughout the declaration.
  A call may give lengths explicitly with a nonnegative `i64` literal, as in `f::<13>(...)`, or
  pass through one of the caller's length parameters. When lengths are omitted, each is inferred
  from the corresponding fixed-array arguments, including list and repeat literals and already
  typed values. Those arguments must agree with each other and with any explicit length. A length
  with no array argument to infer it from must be explicit. Ordinary type arguments must still
  be explicit (`type/type_arity`).
  A fixed array of `str` is a by-value internal parameter or immutable local. Its list or repeat
  literal contains only static string literals, including the empty string `""`. It incurs no
  `alloc` effect. Such an array cannot appear in `Option`, a struct or enum field, a result,
  a `take` or `inout` parameter, a mutation, a whole-array equality or inequality, or an array
  pattern. A `for` loop over it is not supported (`type/fixed_array_position`); iterate the
  indexes with `for i in 0..len(a)` instead. An array pattern over a fixed array whose length is
  a length parameter is not supported either (`type/match_type`); test `len(a)` instead. A type
  alias of `str` names the element the same way as `str`.
  Indexing produces a borrowed `str` that may be passed to a borrowed string parameter.
  Each element occupies 16 bytes (pointer and byte length), so a concrete array can hold up to
  4096 elements under the 65536-byte limit. A zero-length array is written `[""; 0]`.
  The verifier checks each generic function once with a symbolic integer length constrained by
  zero and the array size limit. Calls substitute the actual length in the contract and result
  type. Each string array cell is a buffer with the usual byte-length, byte-range and UTF-8 facts
  on an in-bounds read, quantified over the bound variables when the read is under a `forall`.
  Literal cells hold their exact UTF-8 bytes. Indexing still requires a
  proof of `0 <= i < len(a)`, including when zero is a possible length.
  Both backends specialize code by the concrete length and any ordinary type arguments. Arrays
  of string descriptors use Rust `[&'static str; N]` or LLVM `[N x { ptr, i64 }]`, with static
  literal storage and by-value descriptor copies.
  Tests: [accept](tests/spec/r6t_5_accept.pruv),
  [index rejection](tests/spec/r6t_5_reject_index.pruv),
  [runtime](tests/runtime/g4_lg25_const_fields/root.pruv).

- R-6u-1 **Tuple patterns in arms.** A match arm binds a tuple payload by components: `Some((a, b))`, `Ok((a, _))`,
  `E::V((x, (y, _)))`, and a top-level `match t { (a, b) => { .. } }` over a tuple value. `E::V((a, b))` reads one tuple field; `E::V(a, b)` reads two fields. Each binder equals its component
  and `_` skips one. A top-level tuple match may also test integer literals, booleans and enum variants
  in component positions. A statement match on two `Option<String>` fields reads their payloads as borrowed text.
  It evaluates the scrutinee once, takes the first matching arm and requires
  the arms together to cover every possible tuple (`type/match_arms`). For example,
  `match (a, b) { (true, 0) => 1, (_, n) => n }` is exhaustive. A tuple pattern must match the arity of the tuple
  (`type/tuple_pattern_type`); constructor arity stays `type/match_arity` and a repeated or outer name is
  `type/shadow`. Components bound by a pattern are integers, `bool` or `char` (`type/tuple_pattern_owned`); bind the
  payload and destructure it with a `let` (R-6s-2, R-6s-3) for owned components. Tests:
  [accept](tests/spec/p8_tuple_arm_accept.pruv), [reject](tests/spec/p8_tuple_arm_reject.pruv),
  [owned](tests/spec/p8_tuple_arm_owned.pruv), [false contract](tests/spec/p8_tuple_arm_reject_contract.pruv),
  [Some](tests/spec/p8_tuple_arm_some.pruv), [enum](tests/spec/p8_tuple_arm_enum.pruv),
  [top level](tests/spec/p8_tuple_arm_top.pruv), [refutable components](tests/spec/lang36_tuple_patterns.pruv), [runtime](tests/runtime/p8_rt_tuple_arm.pruv).
- R-6u-2 **`if let`.** `if let P = e { A } else { B }` evaluates `e` once and runs `A` with the pattern's binders
  when `e` matches `P` (a constructor of `Option`, `Result` or a user enum, with tuple patterns as in R-6u-1), and
  `B` otherwise; `else` is optional and `else if ..` chains. It checks as the full `match` whose other variants run
  `B`, so a contract must hold on both paths, and a borrow or move in `e` is checked as for `match` (a value both
  borrowed and moved in `e` is `type/foreign_borrow`). Binders are scoped to `A` (`type/shadow` on reuse). Tests:
  [accept](tests/spec/p8_if_let_accept.pruv), [reject](tests/spec/p8_if_let_reject.pruv),
  [false contract](tests/spec/p8_if_let_reject_contract.pruv), [irrefutable](tests/spec/p8_if_let_irrefutable.pruv),
  [runtime](tests/runtime/p8_rt_if_let.pruv),
  [borrowed target](tests/must_reject/p8_borrow_target_if.pruv),
  [match target](tests/must_reject/p8_borrow_target_match.pruv).
- R-6u-3 **`let else`.** `let P = e else { B };` evaluates `e` once; when it matches, the binders of `P` are in scope
  for the rest of the enclosing block, and otherwise `B` runs. `B` must not reach its end: it ends with `return`,
  `break` or `continue` (labels as in R-6r-2), or an `if`/`match` whose every branch does
  (`type/let_else_fallthrough`; a `break` inside an inner loop leaves only that loop). A pattern that matches every
  value (the only variant of an enum) with an else block is `type/irrefutable_pattern`, for `if let` as well. An
  early `return` in `B` must meet the function's `ensures`. A plain name after `let` keeps the typed `let`; a
  constructor pattern followed by `;` instead of `else { .. }` is `parse/let_else_syntax`. Tests:
  [accept](tests/spec/p8_let_else_accept.pruv), [reject](tests/spec/p8_let_else_reject.pruv),
  [inner loop](tests/spec/p8_let_else_reject_loop.pruv), [irrefutable](tests/spec/p8_let_else_irrefutable.pruv),
  [syntax](tests/spec/p8_let_else_syntax.pruv), [false contract](tests/spec/p8_let_else_reject_contract.pruv),
  [runtime](tests/runtime/p8_rt_let_else.pruv), [borrowed target](tests/must_reject/p8_borrow_target_let.pruv).
- R-6u-4 **Slice patterns.** A `match` over an array place (`[i64]`, `[u8]`, `[u16]`, `[bool]` or a `ref` view of
  one; a local, a parameter or a field path rooted at one) may use slice arms: `[]`, `[a, b]` (exact length), `[a, ..]`
  (at least that length), `[a, rest @ ..]` and `[..]`. Each prefix element is a binder or `_`; a binder holds the
  element as a scalar (`i64` for integer elements, `bool` for `bool`). A named rest is a read-only view of the
  elements after the prefix (`subview(a, k, len(a))`, a `ref` local checked like one, R-6g-11, live by R-6g9-4). Arms are tried in source
  order, so an arm is a length test. Every arm of such a match is a slice arm (`type/match_type` otherwise, and for a
  target that is not an array place: bind a call result with a `let` first). An arm whose lengths earlier arms already
  take, and a length no arm takes, are `type/match_arms`. The rest `..` appears once, as the last element
  (`parse/slice_pattern_rest`). Slice patterns are not accepted in `if let`, `let else` or `while let`. A fixed-length
  array `[T; N]` place is R-6t-4. Tests:
  [accept](tests/spec/p8_slice_accept.pruv), [reject](tests/spec/p8_slice_reject.pruv),
  [false contract](tests/spec/p8_slice_reject_contract.pruv), [rest](tests/spec/p8_slice_rest.pruv),
  [target](tests/spec/p8_slice_target.pruv), [runtime](tests/runtime/p8_rt_slice.pruv),
  [shadowed arm](tests/must_reject/p8_slice_shadowed_arm.pruv), [call target](tests/must_reject/p8_slice_call_target.pruv),
  [mixed arms](tests/must_reject/p8_slice_mixed_arms.pruv), [lone arm](tests/spec/p8_slice_one_arm.pruv),
  [view target](tests/must_reject/p8_slice_view_call.pruv), [rest write](tests/must_reject/p8_slice_rest_write.pruv).
- R-6u-5 **`while let`.** `'l: while let P = e invariant I decreases D { B }` (label and invariants optional,
  `decreases` required as for `while`, R-6r-1) evaluates `e` before each iteration, including after `continue`, and
  runs `B` with the binders of `P` when `e` matches; when it does not match the loop ends. `break` leaves without
  evaluating `e` again. `D` is evaluated before `e`: an iteration whose head matches must have `D >= 0`, and each back
  edge must make `D` smaller than at that iteration's start; a head that fails needs neither and costs no iteration.
  The invariant holds before each evaluation of `e`. Patterns are those of `if let` (R-6u-2); a pattern that matches
  every value is `type/irrefutable_pattern`, and a value both borrowed and moved in `e` is `type/foreign_borrow`.
  `while let None = ..` over a mutable collection target (`map_get_mut`, `vec_at_mut`) ends through the `Some` arm,
  which cannot be left by `break` (`type/loop_jump_map`, R-6r-1); match the `Some` arm instead.
  Tests: [accept](tests/spec/p8_while_let_accept.pruv), [reject](tests/spec/p8_while_let_reject.pruv),
  [false contract](tests/spec/p8_while_let_reject_contract.pruv), [runtime](tests/runtime/p8_rt_while_let.pruv), [cost](tests/runtime/p8_rt_while_let_cost.pruv),
  [irrefutable](tests/must_reject/p8_while_let_irrefutable.pruv),
  [borrowed target](tests/must_reject/p8_borrow_target_while.pruv),
  [mutable None](tests/must_reject/p8_while_let_mut_none.pruv).
- R-6u-5a **Measure guarded by the head (GAPFIX-14b S4, 2026-12-09; REPORT2-G1).** When `e` is pure (a name or a
  field path of one), the domain of `D` (for example `some_val(parent)` in `decreases i64(some_val(parent))`) and
  `D >= 0` are proved only under "`e` matches `P`" at the head, and the back-edge decrease `D_next < D_start` only
  under "`e` matches `P`" on the back-edge state (`is_some(p)` for `Some(x) = p`, the variant test for an enum
  pattern): an edge whose next head fails ends the loop. Invariants are proved on every edge as before. Any other
  `e` (a call such as `vec_pop(inout s)`) keeps the unguarded rule above. Tests:
  [accept](tests/spec/g14b_4_while_let_payload.pruv), [not decreasing](tests/spec/g14b_4_while_let_not_decreasing.pruv).
  A pattern with a literal, `_` or nested part (R-6u-6, `while let Some(0) = p`) is the same loop: the guard is the
  variant test together with the payload tests over names, literals and operators that the pattern makes (here
  `is_some(p) && some_val(p) == 0`); a part it cannot state (a nested constructor) leaves the variant test alone,
  which still only weakens obligations on edges that end the loop (GAPFIX-14b audit B-03). The same guard applies to
  `while true { match e { .. } }` whose failed arms are a lone `break;`. Tests:
  [nested](tests/spec/g14b_4_while_let_nested.pruv), [nested not decreasing](tests/spec/g14b_4_while_let_nested_spin.pruv),
  [hand-written while true match](tests/spec/g14b2_4_while_true_match.pruv), [hand-written not decreasing](tests/spec/g14b2_4_while_true_match_spin.pruv).

- R-6u-6 **Wildcard, literal and nested patterns (P9a-6).** In a `match` statement and a value `match` (R-6w-5) an
  arm may be `_ =>` (every value), and a payload position may hold, besides a binder or a tuple pattern (R-6u-1), `_`,
  an integer literal (`Some(0)`, `Ok(-1)`, `Some(-9223372036854775808)`, on an
  integer payload), `true`/`false` (on a `bool` payload)
  or a nested constructor pattern (`Err(Halt::Done)`, `Some(Ok(x))`, `E::V(F::W(0), _)`) on an `Option`, `Result` or
  enum payload, to any depth. A literal on a payload of another type and a constructor of another type are
  `type/type_mismatch` and `type/match_type` (`type/unknown_variant` for a variant the enum does not have); arity is
  `type/match_arity`. Every value must reach an arm: a missing case is `type/match_arms`, whose message names it
  (`(Err, Halt::Stalled)`); literal arms over an integer need a binder or `_` arm for the rest. The checker lowers
  such a match to a decision tree of plain matches and `if v == lit` tests, so the verifier proves each arm under
  its full pattern and the failure of the arms above it, and both backends run the tree (the Rust backend prints the
  lowered tree, parity row P9a-7). The scrutinee is evaluated once, also under a lone `_` arm (its calls, effects
  and proof obligations stay); a value `match` whose only arm is `_` needs an `Option`, `Result` or enum scrutinee
  (`type/match_type`). A payload binder is the payload itself (an owned payload is moved or borrowed as in a plain
  match, never copied), and it is not visible in another arm; like a plain match binder it may not shadow an outer
  name (`type/shadow`). A lone `_` arm on a place keeps the place assignable in the arm body. `Ok(_)` on a
  `Result<(), E>` is `Ok(())` (P9a-7). In a payload position, a constructor of another enum or of the other built-in
  type (`Some(B::P)` on an `Option<A>`, `Some(Ok(1))` on an `Option<Option<i64>>`) is `type/match_type` (P9a-7);
  `type/unknown_variant` stays for a variant the expected enum does not have. The same patterns are accepted in
  `if let`, `let else` and `while let` (R-6u-9), with `|` alternatives (R-6u-10), guards (R-6u-11) and `@` bindings
  (R-6u-12). Tests:
  [accept](tests/spec/p9_pattern_accept.pruv), [missing case](tests/spec/p9_pattern_reject.pruv),
  [false contract](tests/spec/p9_pattern_reject_contract.pruv), [let else](tests/spec/p9_pattern_let.pruv),
  [runtime](tests/runtime/p9_rt_pattern_order.pruv), [owned](tests/runtime/p9_rt_pattern_owned.pruv),
  [nested missing](tests/must_reject/p9_pattern_missing.pruv),
  [literal missing](tests/must_reject/p9_pattern_missing_lit.pruv),
  [literal type](tests/must_reject/p9_pattern_lit_type.pruv),
  [variant type](tests/must_reject/p9_pattern_variant_type.pruv), [arity](tests/must_reject/p9_pattern_arity.pruv),
  [false contract on one arm](tests/must_reject/p9_pattern_false_ensures.pruv),
  [index in a general arm](tests/must_reject/p9_pattern_arm_index.pruv), [if let](tests/must_reject/p9_pattern_if_let.pruv),
  [lone `_` and owned binders](tests/runtime/p9_rt_pattern_wild.pruv),
  [lone `_` precondition](tests/must_reject/p9_pattern_wild_requires.pruv),
  [constructor on a scalar](tests/must_reject/p9_pattern_ctor_scalar.pruv),
  [binder names](tests/runtime/p9_rt_pattern_names.pruv), [shadow](tests/must_reject/p9_pattern_shadow_value.pruv).
- R-6u-7 **Arm order and unreachable arms (P9a-6).** In a match with a pattern of R-6u-6, arms are tried in source
  order and the first arm that matches runs, as in Rust (a specific arm before a general one takes its values first).
  An arm that no value can reach because the arms above it take every value it matches (`Some(0)` after `Some(x)`,
  any arm after `_`) is `type/unreachable_arm`. A match with only plain patterns keeps the one-arm-per-variant rule
  (a repeated variant is `type/match_arms`). Tests: [accept](tests/spec/p9_pattern_order_accept.pruv),
  [reject](tests/spec/p9_pattern_order_reject.pruv), [after a binder](tests/must_reject/p9_pattern_unreachable.pruv),
  [after `_`](tests/must_reject/p9_pattern_unreachable_wild.pruv).
- R-6u-8 **Literal arms on a scalar (P9a-6).** A statement or value match on `str` accepts string
  literals, as in `match s { "" => 0, "é" => 1, _ => 2 }`. An unguarded default is required
  (`type/match_arms`). Each test is text equality (R-6e-11), so the verifier knows the matching bytes
  and the preceding tests that failed. A value match tests a place or a literal. A literal of another
  type is `type/type_mismatch`. [Both forms](tests/runtime/lang48_text.pruv),
  [missing default](tests/must_reject/lang48_match_default.pruv), [wrong kind](tests/must_reject/lang48_match_kind.pruv),
  [false contract](tests/must_reject/lang48_false.pruv).
  A top-level integer arm may use two signed or unsigned integer literals as an inclusive
  `lo..=hi` pattern. Both must fit the scrutinee type. In a match with ranges all integer
  patterns must be nonempty and disjoint, even with guards (`type/match_arms`), and a wildcard
  is still required. Both endpoints participate in the proof as ordered comparisons of the
  same scrutinee. Half-open patterns are `parse/syntax`. [Both forms](tests/spec/lang53.pruv),
  [overlap](tests/must_reject/lang53_overlap.pruv), [missing case](tests/must_reject/lang53_missing.pruv).
  A `match` statement or value `match` over an integer or `bool`
  scrutinee may have literal arms (`0 =>`, `-1 =>`, `true =>`) followed by a `_` arm; integer literals need a `_` arm
  for the rest (`type/match_arms`), `true` and `false` together cover a `bool`. A literal that does not fit the
  scrutinee's type is `type/int_range`; a literal on another type, or `true` on an integer, is `type/type_mismatch`;
  a repeated literal is `type/unreachable_arm` (R-6u-7). There is no binder arm at the top (`parse/syntax`; use `_`
  and the scrutinee). The checker lowers the match to one `if k == l1 { .. } else if k == l2 { .. } else { .. }`
  chain, so the verifier follows one path per arm (not two per arm, as separate `if` statements would) and each arm
  is proved under the failure of the arms above it. The scrutinee is evaluated once: a statement `match` over an
  expression that is not a place binds it to a fresh local first; a value `match` over an `i64` or `bool` expression
  that is not a place evaluates it once into the binder of `match Some(e) { Some(k) => <chain>, None => <last arm> }`
  (P9a-6c; the `None` arm is unreachable), and over a narrower integer its literal arms test a local, a parameter or
  a field path rooted at one (`type/match_type`; bind the value with `let` first: the lowering wraps the scrutinee in an `i64` `Some`). A literal
  top pattern is accepted in `if let`, `let else` and `while let` (R-6u-9). Tests: [accept](tests/spec/p9_int_match_accept.pruv),
  [reject](tests/spec/p9_int_match_reject.pruv), [runtime](tests/runtime/p9_rt_int_match.pruv),
  [value call](tests/must_reject/p9_int_match_value_call.pruv), [value call accept](tests/spec/p9_int_match_value_call_accept.pruv),
  [value call runtime](tests/runtime/p9_rt_match_call_lit.pruv), [if let](tests/must_reject/p9_int_match_if_let.pruv),
  [let else](tests/must_reject/p9_int_match_let_else.pruv), [bool partial](tests/must_reject/p9_int_match_bool_partial.pruv),
  [on an Option](tests/must_reject/p9_int_match_option.pruv),
  [bool on an integer](tests/must_reject/p9_int_match_bool_on_int.pruv),
  [repeated](tests/must_reject/p9_int_match_repeat.pruv), [range](tests/must_reject/p9_int_match_u8_range.pruv),
  [beyond every type](tests/must_reject/p9_int_match_big_lits.pruv),
  [false contract](tests/must_reject/p9_int_match_false_ensures.pruv); the verifier's path count is pinned by
  `pruvc-rs/crates/pruv-proof/tests/int_match_paths.rs` (24 arms).
- R-6u-9 **Match patterns in `if let`, `let else` and `while let` (P9a-7).** The pattern of these forms may be any
  pattern of a `match` arm: a variant pattern with the `_`, literal, nested and tuple sub-patterns of R-6u-6 and
  R-6u-1, `_`, a literal on an integer, `bool` or `str` (R-6u-8), a top tuple pattern `(a, b)` (R-6u-1) or a slice
  pattern on an array place (R-6u-4), and `|` alternatives (R-6u-10). Such a form is the `match` whose arms are the
  pattern's alternatives and one last `_` arm (`[..]` for slice patterns) that runs the else block (`if let`), the
  else block (`let else`) or `break` (`while let`); it is checked, proved and run as that match (R-6u-6, R-6u-7), so
  the else path knows that the pattern failed. A pattern that matches every value is `type/irrefutable_pattern` when
  the else block is not empty and always for `while let` (R-6u-3, R-6u-5); an `if let` without else whose pattern
  matches every value runs its block. A slice pattern follows the same rule (P9a-8): one that matches every array
  (`[..]`, `[_, ..] | []`) with a non-empty else block is `type/irrefutable_pattern`, and without one it runs its
  block. A `while let` with such a pattern is the loop `while true` whose body starts
  with that match: unlike the plain `while let` of R-6u-5 its head is an ordinary statement, so every iteration,
  including the one whose head fails, needs `D >= 0`, and the failing head is counted as an iteration of the loop
  (the obligation is stronger, never weaker). Tests: [accept](tests/spec/p9_pattern_let_accept.pruv),
  [runtime](tests/runtime/p9_rt_pattern_let.pruv), [literal if let](tests/must_reject/p9_int_match_if_let.pruv),
  [literal let else](tests/must_reject/p9_int_match_let_else.pruv),
  [failed pattern](tests/must_reject/p9_pattern_if_let.pruv),
  [irrefutable](tests/must_reject/p9_if_let_irrefutable.pruv),
  [slice irrefutable](tests/spec/p9_slice_let_irrefutable.pruv), [slice let else](tests/must_reject/p9_slice_let_else_irrefutable.pruv),
  [slice covering every array](tests/spec/p9_slice_let_all.pruv).
- R-6u-10 **Or-patterns (P9a-7).** A `match` arm (statement or value) and the pattern of an `if let`, `let else` or
  `while let` may be `P1 | P2 | ..`, top-level alternatives that share one body (and guard): the arm is one arm per
  alternative, in order, each with a copy of the body, so arm order, coverage and unreachable alternatives follow
  R-6u-7 (`type/unreachable_arm` names the alternative). Every alternative binds the same names
  (`parse/or_pattern`) and gives each shared name one type, as in Rust (`type/or_pattern_type`, P9a-8; a tuple
  binder is compared by component); the copied body is checked once per alternative. `|` inside a payload (`Err(A | B)`, `Some(Some(1 | 2) | None)`, P9a-8) is
  distributed into top-level alternatives before the arm is parsed, the outermost `|` first (`Some(Some(1)) |
  Some(Some(2)) | Some(None)`), so it follows the same rules (names per alternative are `parse/or_pattern` at the
  inner `|`); an arm expands to at most 64 top-level alternatives ([limit](tests/must_reject/p9_or_payload_limit.pruv), `parse/or_pattern`), and `|` inside a slice pattern stays
  `parse/syntax`. Tests: [names](tests/spec/p9_pattern_let.pruv), [names in match](tests/must_reject/p9_or_pattern_names.pruv),
  [accept](tests/spec/p9_pattern_guard_accept.pruv), [shared name type](tests/spec/p9_or_pattern_type.pruv),
  [value form](tests/must_reject/p9_or_pattern_value_type.pruv), [in a payload](tests/spec/p9_or_pattern_payload.pruv),
  [payload runtime](tests/runtime/p9_rt_or_payload.pruv), [payload names](tests/must_reject/p9_or_payload_names.pruv).
- R-6u-11 **Match guards (P9a-7).** A `match` arm (statement or value) of a variant, `_` or literal pattern may end
  its pattern with `if c` before `=>`. The arm runs when its pattern matches and the `bool` expression `c` (which reads
  the arm's binders) is true; otherwise the arms below are tried, as in Rust. A guarded arm does not count for
  coverage, so the arms below must still cover its values (`type/match_arms`), and the arms below are proved under
  the negated guard. The checker lowers the guard to an `if c { arm } else { rest }` of the decision tree (R-6u-6).
  Slice and top tuple arms take no guard (`type/match_guard`). As in Rust a guard cannot change a place: an `inout`
  argument in a guard is `type/inout_context`, so the arms below test the value that was matched. A value `match` whose tree starts with a guard
  (a guarded first `_` arm) reads its scrutinee as a place: over an expression that is not one it is
  `type/match_type`; bind the value with `let` first. Tests: [accept](tests/spec/p9_pattern_guard_accept.pruv),
  [runtime](tests/runtime/p9_rt_pattern_let.pruv), [slice](tests/must_reject/p9_guard_slice.pruv),
  [missing](tests/must_reject/p9_guard_missing.pruv), [proof](tests/must_reject/p9_guard_proof.pruv), [inout](tests/must_reject/p9_guard_inout.pruv),
  [computed scrutinee](tests/must_reject/p9_guard_value_computed.pruv).
- R-6u-12 **`@` bindings (P9a-7).** In a payload position, `name @ p` binds the payload to `name` (as a binder does)
  and tests it against the sub-pattern `p` (`_`, a literal, a nested variant pattern or another `name @ p`):
  `Some(i @ Some(x))`, `Some(v @ 5)`. The payload is not copied: when different arms bind it under different
  names (`E::A(s) if .. => .., E::A(t) => ..`, `Pair(s, 1)` then `Pair(t, n)`), each arm's binder is renamed to the
  tree's name inside its body, in the statement form as in the value form (P9a-8), so an owned payload needs no
  `! alloc` and an array payload is not an alias. A renamed arm whose body declares its binder again (a `let`, a
  nested match binder, a `for` or quantifier variable, or a value match in its guard) is `type/shadow`, as for any binder. Tests: [renamed
  binders](tests/spec/p9_pattern_rename_accept.pruv), [runtime](tests/runtime/p9_rt_pattern_rename.pruv),
  [let](tests/must_reject/p9_rename_shadow_let.pruv), [nested match](tests/must_reject/p9_rename_shadow_match.pruv),
  [guard](tests/must_reject/p9_rename_shadow_guard.pruv), [guard, value form](tests/must_reject/p9_rename_shadow_guard_value.pruv). A missing sub-pattern is `parse/at_pattern`, as is `name @` on the whole matched value (bind it with
  `let` first). Tests: [accept](tests/spec/p9_pattern_guard_accept.pruv), [runtime](tests/runtime/p9_rt_pattern_let.pruv),
  [top](tests/must_reject/p9_at_pattern_top.pruv), [empty](tests/must_reject/p9_at_pattern_empty.pruv).
  Foreign constructors in payloads: [enum](tests/must_reject/p9_pattern_foreign_ctor.pruv),
  [built-in](tests/must_reject/p9_pattern_foreign_builtin.pruv).
## 6v. Type aliases (P9a)
```
type Code = i64;
type Res<T> = Result<T, Code>;
type Row = [i64; 3];

fn head(r: Row) -> Res<i64> { if r[0] < 0 { return Err(r[0]); } return Ok(r[0]); }
```
- R-6v-1 **Transparent aliases.** `type Name<P, ..> = T;` names an existing type; every use is that type, with the
  arguments in place of the parameters. An alias adds no type of its own: invariants, integer ranges, `Result`
  payloads, proofs and both backends' layouts are those of `T`. Aliases may be used before their declaration and may
  name other aliases. They appear in every type position (parameters, results, `let` annotations, fields, type
  arguments, array and fixed-array elements, after `ref`, a constant's type, which counts as a use); values and
  patterns use the original constructors. A use-site refinement refines `T` (`x: Code | 0..=9`). A position limit of
  `T` still applies at each use (a `[T; N]` alias as a type argument is `type/fixed_array_position`, `ref` of a
  non-array alias `parse/syntax`); a tuple reached through an alias inside a generic declaration, and a generic alias
  whose right side is a tuple, are `parse/tuple_generic` (R-6s-5); a generic alias over `[P; N]` of its parameter is
  `type/fixed_array_element` (as in generic code). The name starts with a capital letter, is not a built-in name
  (`Option`, `Result`, ..: `type/reserved`), and refinements are not allowed on the right side
  (`parse/refinement_position`). A parameter starts with a capital letter and does not name a declared or built-in
  type (`type/type_parameter`); every parameter appears on the right side (an unused one is `type/type_parameter`, as
  hand Rust E0091; SD-LANG-32). A use is the parameter in the parsed right side: a constant of the same name in an array
  length or the last segment of a `crate::` path is not a use ([dropped parameter](tests/must_reject/sdl32_alias_dropped_param.pruv),
  [const length](tests/must_reject/sdl32_alias_const_len_param.pruv), [path segment](tests/must_reject/g4_sdl32_alias_path_param/root.pruv)). So a use never
  takes an argument that is not checked as a type. A name declared as both an alias and a struct or enum, or two aliases with one name,
  is `type/dup_type`; a wrong number of arguments `type/type_arity`; an alias that reaches itself (also through
  arguments that only grow, `type A<T> = Option<A<Option<T>>>`) `type/alias_cycle`, reported for unused aliases too.
  Aliases and `pub type` in a module program follow R-6p-7 (parity row P9a-1).
  Code: the Rust module keeps a `type Name = T;` item for each used non-generic alias of a scalar, a fixed array of
  scalars or a tuple of these whose name is not a Rust 2021 prelude, common std or `Pruv` runtime name; uses print the expanded type (parity row
  P9a-2). Tests: [runtime](tests/runtime/p9_rt_alias.pruv),
  [with patterns](tests/runtime/p9_rt_alias_p8.pruv), [cycle](tests/must_reject/p9_alias_cycle.pruv),
  [growing cycle](tests/must_reject/p9_alias_growing_cycle.pruv), [duplicate](tests/must_reject/p9_alias_duplicate.pruv),
  [arity](tests/must_reject/p9_alias_arity.pruv), [self cycle](tests/must_reject/p9_alias_module.pruv),
  [false contract](tests/must_reject/p9_alias_false_ensures.pruv), [positions](tests/runtime/p9_rt_alias_pos.pruv),
  [array cycle](tests/must_reject/p9_alias_array_cycle.pruv), [constants](tests/runtime/p9_rt_alias_const.pruv),
  [constant cycle](tests/must_reject/p9_alias_const_cycle.pruv), [tuple in generic](tests/must_reject/p9_alias_tuple_generic.pruv),
  [parameter shadow](tests/must_reject/p9_alias_param_shadow.pruv), [reserved](tests/must_reject/p9_alias_reserved.pruv),
  [ref of a scalar](tests/must_reject/p9_alias_ref_scalar.pruv), [refined use](tests/must_reject/p9_alias_refine_false.pruv),
  [prelude names in async code](tests/runtime/p9_rt_alias_async.pruv).

## 6w. Value `if` (P9a-3) and value `match` (P9a-5)
```
let v: u8 = if b { 200 } else { k };
return if i < len(a) { a[i] } else { -1 };
let y: [i64] = if c { move x } else { mk(n) };
return match s { Shape::Circle(r) => { 3 * r * r }, Shape::Empty => 0 };
```
- R-6w-1 **Value `if`.** `if c { e1 } else { e2 }` is an expression wherever a value is read (a `let` initializer,
  an assignment, a `return`, an operand, a call argument). `c` is `bool`; `else` is required (`parse/syntax`), and
  `else if` chains nest. Each arm block holds exactly one expression and no statements (`parse/syntax`). Evaluation
  order: `c`, then only the chosen arm; operands to the left of the `if` run before `c`, operands to the right after
  the arm (`a() + (if c { b() } else { d() })` calls `a`, then one of `b`, `d`). An `if` at the start of a statement
  stays the statement form; write a value `if` there inside parentheses or as an initializer.
- R-6w-2 **Types.** The expected type of the position types every arm, so a narrow literal arm takes it
  (`let v: u8 = if b { 200 } else { k }`) and a tuple literal arm takes the tuple type; without one, the first arm that
  is not a bare literal fixes the type and the other arm is checked against it (`type/type_mismatch`). The result
  type is an integer, `bool`, `char`, a non-borrowing struct or enum, an `Option`/`Result` of these, a tuple, an array,
  a `String`/`str`, a collection, an extended struct or a type parameter (P9a-8: every type argument is a value,
  R-6p, and each application is proved and compiled with its own type). A fixed array, a view (except the `ref str` /
  `ref [T]` view `if` of R-6w-9), a borrowing struct,
  a handle and a `Result` with a `String` error are `type/value_branch_type` (a `unit` value `if` is `type/unit_let` or
  `type/return_type` earlier) (R-6r-5: a `Result<(), E>` is a value). For an owned type (arrays,
  strings, collections, extended structs and tuples with an owned component) every arm is a new value: a call (not one whose
  result borrows an argument through `from` or `ref`), a literal, a constructor or a bare `move x` (`type/value_branch_owned`; write `move x` or `copy(x)`); a `move x` arm
  stands only where the result is consumed (a `let`, a `return`, an owned argument), and a string literal arm makes a
  `String`, so the function needs `! alloc`. A value `if` in a contract is R-6w-10. `else if let` is not a value arm.
- R-6w-3 **Proof and ownership.** The verifier evaluates each arm under its path condition: an arm's obligations
  (an index, a division, a callee's `requires`) and a callee's `ensures` hold only when the arm is chosen, and the
  result is `ite(c, v1, v2)`. A value moved in one arm is maybe-moved after the `if` (`type/foreign_move` on a later
  use). An `inout` call in an arm is `type/inout_context`, as for the right operand of `&&`.
- R-6w-4 **Code.** Rust prints its own value `if` (`(if c { e1 } else { e2 })`), so a proved index in an arm stays an
  unchecked read. LLVM branches to the chosen arm, joins a scalar with `phi` and any other value through an
  entry-block slot; each arm's temporaries end inside the arm, and an owned result read in place is a statement
  temporary. Tests: [values](tests/runtime/p9_rt_if_value.pruv),
  [unchecked index](tests/runtime/p9_rt_if_unchecked.pruv), [call order](tests/runtime/p9_rt_branch_order.pruv),
  [owned arms](tests/runtime/p9_rt_owned_arm.pruv), [tuples](tests/runtime/p9_rt_if_tuple.pruv),
  [owned tuple](tests/runtime/p9_rt_if_tuple_owned.pruv), [no else](tests/must_reject/p9_if_no_else.pruv),
  [two expressions](tests/must_reject/p9_if_two_exprs.pruv), [arm types](tests/must_reject/p9_if_types.pruv),
  [condition type](tests/must_reject/p9_if_cond_type.pruv), [arm move](tests/must_reject/p9_if_arm_move.pruv),
  [arm inout](tests/must_reject/p9_if_arm_inout.pruv), [false contract](tests/must_reject/p9_if_false_ensures.pruv),
  [borrowed owned arm](tests/must_reject/p9_if_owned_borrow.pruv), [contract](tests/must_reject/p9_if_contract.pruv),
  [type parameter](tests/spec/p9_value_if_generic.pruv).
- R-6w-5 **Value `match`.** `match v { P1 => { e1 }, P2 => e2, .. }` is an expression wherever a value is read, as
  for R-6w-1. An arm pattern is a statement `match` pattern on an `Option`, a `Result` or a user enum (`Some(x)`,
  `Err(e)`, `E::V(a, b)`, `E::W`, 6a, with the `_`, literal and nested patterns of R-6u-6), or a literal arm on an
  integer, `bool` or `str` (R-6u-8); the arms cover every case
  (`type/match_arms`, also for a value `match` with no arms). An arm value is a block
  holding exactly one expression, or a bare expression followed by `,` or the closing `}` (`parse/syntax`). Tuple
  patterns (R-6u-1: `Some((a, b))`, nested `Ok((a, (c, _)))`, `E::V((_, h))`, or top-level tuple arms over a
  tuple) and slice arms (R-6u-4 and R-6t-4 on a fixed array) are accepted with the statement rules and codes; each
  binder reads its component or element, a slice arm is a length test tried in order (each read is proved under its
  arm's test), and a named rest is read by `len(rest)`, `rest[i]` (proved against the rest view, `0 <= i <
  len(rest)`; an index that calls a function is `type/match_type`, as it is read by the test and the read) and as an
  array argument. A binder that a nested value `match` in its arm binds again is `type/shadow`. A refutable tuple match accepts a tuple expression of copied components. A slice or irrefutable tuple-arm
  scrutinee is a place: a local, a parameter or a field path rooted at one (`type/match_type`; bind a call result
  with a `let`), so a nested value `match` on a rest binder is `type/match_type` too (use a `match` statement). A
  tuple pattern inside a nested variant pattern (`Some(Ok((a, b)))`) is `parse/value_match_pattern`, in both forms.
  A binder names the payload in its arm only (`type/unknown_name` elsewhere). Evaluation order: `v` once, then only
  the chosen arm; operands to the left run before `v`, operands to the right after the arm. A `match` at the start
  of a statement stays the statement form.
  A block ending in a function `return` cannot currently supply a value-match arm.
- R-6w-6 **Types.** The arms are typed as the arms of a value `if` (R-6w-2): the expected type types every arm,
  otherwise the first arm that is not a bare literal fixes the type (`type/type_mismatch`); the same result types
  are supported (`type/value_branch_type`), an owned result needs a new value in every arm
  (`type/value_branch_owned`), and a value `match` in a contract is `type/value_branch_context`. The scrutinee is
  any statement `match` scrutinee with the statement form's ownership (P9a-6 remaining): a scrutinee that holds
  owned or borrowed data (an array or string payload, an extended enum) is read in place, so a read parameter is
  matched by reference and a local stays readable after the match (also in the rest of the statement), with each
  binder a view of its payload, except that the whole value of a `return` consumes a dead owned local as the
  statement form does (its binders are owned, so `copy(b)` is the payload itself); a `Result<_, String>` is consumed as in the statement form (R-6w-7); a direct
  `map_get`, `vec_get` or `map_take` call (R-6e-14, `map_take` on the Rust backend only) is matched as is. A
  mutable accessor (`map_get_mut`, `vec_at_mut`, P9a-8) is matched as is too: the arms read the element the
  accessor found (proved as the statement form's `Some` payload, `0 <= i < len` for `vec_at_mut`) and nothing is
  written back, as an arm value cannot change it. A payload of a type parameter (`Option<T>` in a generic function)
  may be the result type (P9a-8, as for R-6w-2). Tests:
  [owned scrutinee](tests/spec/p9_value_match_owned_scrutinee.pruv),
  [mutable accessor](tests/spec/p9_value_match_scrutinee.pruv),
  [generic result](tests/spec/p9_value_match_generic_result.pruv),
  [runtime](tests/runtime/p9_rt_value_match_mut.pruv),
  [map_take on LLVM](tests/spec/p9_value_match_take_llvm.pruv).
- R-6w-7 **Proof and ownership.** The verifier evaluates each arm under its pattern's test with the binder facts of
  that payload (its range, its well-formedness), so an arm's obligations and a callee's `ensures` hold only when
  that arm is chosen; the result is the nested choice `ite(t1, v1, ite(t2, v2, .. vn))`. A value moved in one arm is
  maybe-moved after the `match` (`type/foreign_move`), and an `inout` call in an arm is `type/inout_context`. A
  `Result<_, String>` scrutinee is consumed (a read parameter or a second read is `type/foreign_move`, as for the
  statement form), and an arm reading a borrowed array payload is proved against that payload. An arm value cannot
  `move` a binder (`type/foreign_move`; use `copy(b)` or a `match` statement). Tests:
  [String parameter](tests/spec/p9_value_match_string_param.pruv),
  [String reuse](tests/spec/p9_value_match_string_reuse.pruv),
  [payload bounds](tests/spec/p9_value_match_payload_oob.pruv),
  [moved binder](tests/spec/p9_value_match_move_binder.pruv).
- R-6w-8 **Code.** Rust prints its own value `match` (`(match v { P1 => { e1 }, .. })`, patterns as the statement
  form prints them, the arm enum named as the lowered enum of a generic or module type), so a proved index in an arm
  stays an unchecked read. Tuple binders print as component reads of the payload binder (`pruv_tup_d0.1`) and slice
  arms as a length `if` chain with unchecked element reads (parity row P9a-7). LLVM lowers the statement `match` whose arms store their value into an entry-block result
  slot; each arm's temporaries end inside the arm, an owned result read in place is a statement temporary, and no
  arm takes the buffer of an outer local at its apparent last use (the rest of the enclosing statement may still read
  it). Tests: [values](tests/runtime/p9_rt_match_value.pruv), [no take in an arm](tests/runtime/p9_rt_match_take.pruv),
  [generic enum and unit payload](tests/runtime/p9_rt_match_generic.pruv),
  [module enums](tests/runtime/g4_r16_value_match/root.pruv),
  [unchecked index](tests/runtime/p9_rt_match_unchecked.pruv), [call order](tests/runtime/p9_rt_match_order.pruv),
  [owned arms](tests/runtime/p9_rt_match_owned.pruv),
  [owned and borrowed scrutinees, accessor calls](tests/runtime/p9_rt_match_scrutinee.pruv) (printed as the
  statement `match`, binders viewed by a prelude `let c: i64 = *c;`, arm values as tail expressions; never matched
  by value unless the statement form would consume it), [missing arm](tests/must_reject/p9_match_missing.pruv),
  [duplicate arm](tests/must_reject/p9_match_duplicate.pruv), [arm types](tests/must_reject/p9_match_types.pruv),
  [arm move](tests/must_reject/p9_match_arm_move.pruv), [arm inout](tests/must_reject/p9_match_arm_inout.pruv),
  [false contract](tests/must_reject/p9_match_false_ensures.pruv),
  [unguarded index](tests/must_reject/p9_match_arm_index.pruv),
  [borrowed owned arm](tests/must_reject/p9_match_owned_borrow.pruv),
  [contract](tests/must_reject/p9_match_contract.pruv), [tuple pattern](tests/must_reject/p9_match_pattern.pruv),
  [binder scope](tests/must_reject/p9_match_binder_scope.pruv), [arm comma](tests/must_reject/p9_match_arm_comma.pruv).
- R-6w-9 **View value `if` (GAPFIX-14a S3, 2026-12-08).** The value of `let s: ref str = ..` or `let x: ref [T] = ..`
  may be a value `if` whose arms are view values: a `str` / array parameter, a `ref` local, a `subview`, a `from`
  call, a String place (R-6d-3d), a string literal (for `ref str`) or a nested value `if` (hand
  `let src: &str = if use_err { err } else { out };`, `if k == 0 { &r.name } else if k == 1 { &r.tag } else { "" }`).
  Nothing is copied or consumed; the view borrows the roots of both arms (R-6g-11), so writing, moving or passing
  `inout` either root while the view is live is `type/borrow_conflict`. An arm that is a temporary (`string_from(..)`,
  a call returning an owned value) has no place to borrow: `type/borrow_signature`. A value `if` of `ref S` records
  stays `type/borrow_signature`, and a value `if` in any other position keeps R-6w-1..4 (an owned `String` arm that
  is not new is `type/value_branch_owned`). Code: Rust prints the arms as views (`if c { err } else { &r.name }`);
  LLVM branches and joins the `{ data, len }` of the chosen arm through a slot (never a `select`: only the chosen arm
  runs, so an unchosen `subview` is never range checked). Tests: [accept](tests/spec/g14a_s2a_view_if.pruv),
  [runtime, params, String fields, nested, subview on an empty input, arrays, both backends](tests/runtime/g14a_2a_view_if.pruv),
  [root write while live](tests/spec/g14a_s2a_view_if_write_live.pruv), [else arm root](tests/spec/g14a_s2a_view_if_else_write.pruv),
  [arm root passed inout](tests/spec/g14a_s2a_view_if_arm_inout.pruv), [`ref [u8]` arm root](tests/spec/g14a_s2a_view_if_bytes_write.pruv),
  [temporary arm](tests/spec/g14a_s2a_view_if_temp_arm.pruv), [temporary arm, must_reject](tests/must_reject/g14a_mr10_value_if_temp_arm.pruv),
  [`ref S` arms](tests/spec/g14a_s2a_view_if_ref_struct.pruv), [argument position](tests/spec/g14a_s2a_view_if_param_pos.pruv).
  An arm that does not type-check keeps its own code ([unknown function](tests/spec/g14a_s2a_view_if_unknown_fn.pruv),
  [`string_from(false)`, `type/type_mismatch`](tests/spec/g14a_s2a_view_if_bad_arg.pruv); a call of another type
  such as `len(a)`, [`type/type_mismatch`](tests/spec/g14a_s2a_view_if_scalar_call.pruv));
  arms of a `vec_get::<String>` element view and a literal join ([runtime](tests/runtime/g14a_1c_audit_views.pruv));
  a `[u8]` view `if` of a `vec_get::<ref [u8]>` element and a parameter, an arm condition that allocates, and a local
  named `vif` ([runtime, both backends](tests/runtime/g14a_2d_audit2.pruv)).
- R-6w-10 **Value `if` in contracts (GAPFIX-14b S2/S1b, 2026-12-09).** A value `if` whose type is an integer, `bool`
  or `f64` may stand in a `requires`, `ensures`, `invariant`, `assert`, `decreases` and in a pred or expanded function
  body (hand `if flag { a } else { b }`; it replaces the split `c ==> result == a`, `!c ==> result == b`). It means
  `ite(c, e1, e2)`; the domain of an arm (an index, `some_val`, a division, a callee's `requires`) is needed only on
  its own path: `dom(c) && (c ==> dom(e1)) && (!c ==> dom(e2))`, also for the `if` chains an expanded function
  folds to (`verify/contract_domain` otherwise). A value `if` of any other type in a contract (an `Option`, a
  record, a string) is `type/value_branch_context`; a value `match` in a contract stays `type/value_branch_context`
  (write an `if is_variant(..)` chain). Run-time `requires` evaluate only the chosen arm on both back ends.
  Tests: [accept](tests/spec/g14b_2_value_if_contract.pruv), [wrong arm](tests/spec/g14b_2_value_if_wrong.pruv),
  [unguarded `some_val`](tests/spec/g14b_2_value_if_some_unguarded.pruv), [Option type](tests/spec/g14b_2_value_if_option.pruv),
  [guarded arm domain](tests/spec/g14b_1b_value_if_arm_domain.pruv), [arm meaning](tests/spec/g14b_1b_value_if_arm_wrong.pruv),
  [nested arms](tests/spec/g14b_1b_nested_arm_domain.pruv), [unguarded call argument](tests/spec/g14b_1b_call_arg_domain.pruv),
  [runtime, both backends](tests/runtime/g14b_rt_value_if_requires.pruv), [Option type, must_reject](tests/must_reject/p9_if_contract.pruv).

## 6x. Methods (P9b)
```
struct Counter { n: i64, step: i64 }

impl Counter {
    fn new(step: i64) -> Counter requires step >= 0 { return Counter { n: 0, step: step }; }
    fn get(self) -> i64 { return self.n; }
    fn bump(inout self) -> () requires self.n >= 0 && self.n <= 1000 && self.step >= 0 && self.step <= 100
        ensures self.n == old(self).n + old(self).step { self.n = self.n + self.step; }
    fn into_n(take self) -> i64 { return self.n; }
}

fn run(k: i64) -> i64 requires k >= 0 && k <= 50 { let mut c: Counter = Counter::new(k); c.bump(); return c.get(); }
```
- R-6x-1 **Impl blocks.** `impl Name { fn .. }` at the top level declares functions of the struct or enum `Name` of the
  same file. Several blocks of one type are allowed and may come before the type. A block holds only `fn` items
  (`fn` or `pub fn`, no attributes, named without a leading `_`, possibly generic); a path type, `impl Trait for Name`,
  a missing type or `{`, any other item, a function name starting with `_` and an unclosed block are
  `parse/impl_syntax` (an attribute on a method is `parse/attribute_position`). A generic type has the generic block
  `impl<T, ..> Name<T, ..> { .. }` (P9b-3): its parameters are the type's, written once each and in order, so a
  specialized impl (`impl<T> Name<i64>`, `impl Name<i64>`, `impl<T> Name<T, T>`) and a method type parameter that
  repeats one of the block's are `parse/impl_syntax`. The block's parameters come first in every function of the
  block (`Name::<A>::f::<U>(..)`, `x.f::<U>(..)` with the owner's arguments taken from the receiver's type), and the
  functions are specialized and proved per application like generic functions (R-6r). Written type arguments of a
  path call stand where Rust takes them: exactly the block's count on the type, the function's own after its name
  (`Name::f::<A>(..)` for a block argument, `C::<i64>::f(..)` for a non-generic `C` are `parse/generic_syntax`,
  tests/spec/p9b3_path_reject_targs.pruv); `inout self` follows the inout
  rule for generic structs. A name that is not a struct or enum of the program, or a block whose parameter count
  differs from the type's (`impl G` of a generic `G`, `impl<T> S<T>` of a non-generic `S`), is `type/impl_type`, also
  for an empty block, at the block header (tests/spec/p9b3_impl_accept.pruv, tests/spec/p9b3_impl_reject_*.pruv). Two functions of one type with one name (also across blocks) are
  `type/dup_method`; a function named like a variant of its enum is `type/method_name_clash`. A method may share its
  name with a field (`c.n` and `c.n()` are different). `pub` on a block is `parse/visibility_syntax` (the methods
  carry the visibility, R-6x-5). Inside a block `Self` names `Name` everywhere a type name may stand (parameter and
  result types, struct literals `Self { .. }`, paths `Self::f(..)`, contracts; in a generic block `Self` is
  `Name<T, ..>` in types and `Name::<T, ..>` in expressions, and `Self::V` is a variant pattern or reference
  `Name::V` as in a non-generic block, tests/spec/p9b3_self_variant_accept.pruv); outside an impl block `Self` stays
  `parse/reserved_name` (tests/spec/p9b2_self_accept.pruv, tests/spec/p9b2_self_reject.pruv).
- R-6x-2 **Receivers.** The first parameter of an impl function may be the receiver `self` (read), `inout self` or
  `take self`, without a type: its type is `Name`, and it follows the rules of a parameter of that mode (R-6g, the
  owned-value rules), including `old(self)` in `ensures` of `inout self`. A function without a receiver is an
  associated function. `self` is reserved everywhere else (as a binding, parameter or field name, after another
  parameter, outside an impl block: `parse/reserved_name`); a receiver with a type is `parse/impl_syntax`. The
  contracts (`requires`, `ensures`, `decreases`, `cost`) of impl functions are proved exactly as those of free
  functions, at the definition and at every call.
- R-6x-3 **Static calls.** `Name::f(args)` calls the impl function `f` of `Name` (with a receiver too: `Name::get(c)`,
  `Name::bump(inout c)`). `x.m(args)` is a method call on a receiver `x` whose static type is the struct or enum `Name`
  (also a generic one, P9b-3: `Name<A>`), and the call is `Name::m(x, args)` (`Name::<A>::m(x, args)`) with the
  receiver passed in the method's mode (read: `x`, inout: `inout x`, take: `move x`). The static type of `x` is known
  for a variable, parameter or `self` (its declared type), a field (also of a generic struct, at its type arguments)
  or array element of a known type, an element of a `Vec<T>` in a contract `v[i]` and in code `vec_get::<T>(v, i)`,
  the result of a call of a function (of a generic one at its written type arguments; also a method call, so chains
  `Name::new(k).get()` resolve left to right), a struct literal, a variant, a binder of a `match` statement or value
  `match` arm (its payload field's type, also of a generic enum, `Option` and `Result`, and the names of nested and
  tuple patterns), a name of a destructuring let, and the binder of `for x in v` over a slice of a known element
  type (a `for` over a `Vec` binds only integers and bool, R-6q). Resolution is static; there are no
  traits and no dynamic dispatch. A type without method `m`, a non-user type, or a function without a receiver
  called with a dot is `type/unknown_method`; a receiver of unknown static type (a value `if` or value `match`
  result) is `type/method_receiver` (tests/spec/p9b3_recv_accept.pruv,
  tests/spec/p9b3_recv_reject.pruv), and so is a receiver of an
  `inout self` method that is not a variable or field path of one. A `take self` method takes a non-place receiver as
  its value (a struct literal or a call result; other values follow the take argument rules of R-6g). The receiver's mode is then
  checked as an argument: an inout method on an immutable binding is `type/inout_argument`, a use after a take
  method is a use after move.
- R-6x-4 **Code.** The Rust back end prints the functions of `Name` in `impl Name { .. }` blocks under their own names
  (receivers `self`, `&mut self`), method calls as `x.m(args)` and other uses as `Name::f`; the generated checked
  bodies and entry checks of a method are methods of the block too. The LLVM back end emits the functions as free
  symbols `Name__f`; its Rust bindings print the same `impl Name { .. }` wrappers. Panic texts and diagnostics name
  the function `Name::f` (`crate::m::Name::f` in a program with modules) on both back ends. A method named like a
  prelude trait method that derived or blanket impls give the type or a reference to it (`eq`, `ne`, `cmp`, `clone`,
  `into`, `try_into`, `fmt`, ..) is called in the path form `Name::eq(x, ..)`, so Rust's method probe cannot pick the
  trait method. A generated helper that takes the receiver after other parameters (the small-result
  variant) stays a free function; impl functions get no `--proven-entries` twin (they are not host entries).
  Tests: [runtime](tests/runtime/p9b_rt_counter.pruv), [enum and field receivers](tests/runtime/p9b_rt_enum_field.pruv),
  [small result](tests/runtime/p9b_rt_small.pruv), [owner names](tests/runtime/p9b_rt_names.pruv),
  [proven entries](tests/runtime/p9b_rt_proven.pruv), [trait method names](tests/runtime/p9b2_rt_trait_names.pruv),
  [panic text](tests/runtime/p9b2_rt_panic_name.pruv). A generic impl block (R-6x-1) gives one `impl <type stem> { .. }`
  per application of the type that its specialized functions need (an associated function whose owner application
  no function builds stays a free function); its panic texts name the function `Name::f` too. Two specializations of
  a method with its own type parameters on one owner application (`b.with::<bool>(..)` and `b.with::<i64>(..)`) are
  both printed under their function stems (Rust has no overloading). Tests:
  [generic impl and receivers](tests/runtime/p9b3_rt_generic.pruv), [generic panic text](tests/runtime/p9b3_rt_panic_name.pruv),
  [unknown method](tests/must_reject/p9b_unknown_method.pruv), [false ensures](tests/must_reject/p9b_false_ensures.pruv),
  [violated requires](tests/must_reject/p9b_call_requires.pruv), [take then use](tests/must_reject/p9b_take_use.pruv).
- R-6x-5 **Methods and modules.** An impl block may be in any module of a program with modules (G4), next to its
  type. `pub fn` in an impl block exports the method beyond its module; without `pub` it is private to the module of
  the type (as a free function in explicit mode). From another module the associated functions are called by the type's path
  `crate::m::Name::f(args)`, and methods of a value of type `crate::m::Name` with a dot; a call of a method without
  `pub` from another module (by path or dot) is `type/private_item`. A method never is a host entry, even `pub` in the
  root, so it has no `--proven-entries` twin (exporting methods to the host is parity row P9b-4), and its signature
  is no host boundary (narrow integers are allowed). A `pub` method's signature follows the public interface rule
  (a private type in it is `type/public_interface`), and a public contract may call only `pub` methods, by path or
  dot (P06, `type/public_interface`). Two methods of one type with one name are `type/dup_method` here too. The Rust code is
  that of R-6x-4 with the owner's Rust type name: `impl <type stem> { .. }`, `x.m(..)` and `<type stem>::f(..)`.
  A generic impl type of another module is called as `crate::m::Name::<A>::f::<U>(args)` (the loader tells it from a
  variant `crate::m::Enum::<A>::V(args)`).
  Tests: [runtime](tests/runtime/g4_p9b2_modules/root.pruv), [generic](tests/runtime/g4_p9b3_modules/root.pruv).

## 6y. Closures (P13)

A closure is a function literal passed as an argument. It cannot escape: it lives only for the call it is passed to. Design and encoding:
docs/RUST_PARITY_SPEC.md section 10. Closures are single-file only (module mode is P13-2) and only on the Rust back end, except the comparator sort
closure literal of R-6z2-5, which both back ends take, also in a one-module program (GAPFIX-32).

- R-6y-1 **Syntax.** A closure-kind type is `Fn(T1, inout T2) -> R`, `FnMut(..) -> R` or `FnOnce(..) -> R`, where `-> R`
  can be omitted for unit. Its parameters are read or `inout`. A closure literal is `|p: T, inout q: U| -> R { stmts }`,
  `|p: T| { stmts }` (unit result) or `|| { stmts }`. An `inout` literal parameter may also be written `|p: inout U|`.
  Parameter types are required. `return` inside the body returns
  from the closure. A `take` parameter of a literal or of a closure-kind type (`Fn(take T)`), or an `inout`/`take`
  parameter whose type is closure-kind, is `type/closure_param`. Test: [take parameter](tests/spec/p13_reject_take_param.pruv).
- R-6y-2 **Captures and kinds.** The free names of the body that are parameters or locals of the enclosing function
  are its captures. A capture used with `move x` is moved. A capture that is assigned (`x =`, `x.f =`, `x[i] =`) or
  passed `inout` is mutable. Any other capture is shared. The closure's kind is `FnOnce` if it moves a capture,
  otherwise `FnMut` if it mutates one, otherwise `Fn`. An `Fn` parameter takes an `Fn` closure, an `FnMut` parameter
  takes `Fn` or `FnMut`, and an `FnOnce` parameter takes any kind. Other pairs are `type/closure_kind`. A capture
  whose type is not declared (a `match` or `for` binder, including slice and reversed-range loops) is
  `type/closure_capture` (P13-2). Tests:
  [shared](tests/spec/p13_shared_accept.pruv), [mutable](tests/spec/p13_mut_accept.pruv),
  [move](tests/spec/p13_once_accept.pruv), [Fn given a mutating closure](tests/spec/p13_reject_kind_mut.pruv),
  [FnMut given a moving closure](tests/spec/p13_reject_kind_move.pruv),
  [slice binder](tests/spec/p13_reject_for_slice.pruv), [reversed-range binder](tests/spec/p13_reject_for_rev.pruv).
- R-6y-3 **No escape.** A closure-kind type is allowed only as the type of a read parameter of a non-generic function.
  A `pub fn` cannot have one (P13-2). A `trusted rust fn` allows only `FnMut` (R-6y-8). Inside its function, a closure parameter can only be called
  (`f(args)`). It cannot be used as a value, passed on to another call (P13-2), or named in a contract. A literal is
  allowed only as a whole argument at a closure-kind parameter of a call that is the whole value of a `let`,
  assignment, `return` or expression statement (not an `if`/`while`/`match` head, P13-2).
  Everything else is `type/closure_position`. This includes a closure-kind result, `let` value, array element,
  struct field, returned literal and nested literal. Tests: [let](tests/spec/p13_reject_let.pruv),
  [return](tests/spec/p13_reject_return.pruv), [collection](tests/spec/p13_reject_collection.pruv),
  [field](tests/spec/p13_reject_field.pruv), [passed on](tests/spec/p13_reject_param_use.pruv).
- R-6y-4 **Borrows for the call.** A closure's mutable and moved captures are borrowed mutably for the whole call.
  Its shared captures are borrowed shared. An `inout` argument rooted at any capture is `type/inout_alias`, and so
  is any other argument of the same call that mentions a mutable or moved capture, or that moves (`move x`) a
  shared capture. Tests:
  [mutable capture passed inout](tests/spec/p13_reject_alias_mut.pruv),
  [shared capture passed inout](tests/spec/p13_reject_alias_read.pruv). A shared capture is also a read of its
  local at the call for the caller's move and borrow checks: [moved local](tests/spec/p13_reject_shared_moved.pruv),
  [live place binding](tests/spec/p13_reject_shared_place.pruv).
- R-6y-5 **Proof model.**
  - The callee proves its body for every closure. A call `f(args)` has no precondition, gives an arbitrary result
    and may change its `inout` arguments to any values of their types, so an `ensures` that relies on the closure is
    `verify/ensures`.
  - The caller does not see the body either. After the call, mutable captures hold arbitrary values of their types
    (`verify/assert` on an assumption) and moved captures are consumed.
  - The body is verified as its own function with no precondition. Its range obligations and bounds proofs must hold
    for all inputs (`verify/overflow` for range obligations, `verify/index_oob` for bounds).
  - The body's effects must be within the callee's effects (`effect/missing_effect`).
  - Inline facts of the body are P13-2.
  - A cycle of calls that passes through a closure body or a callback has no measured call, so it is
    `type/recursive_decreases` (P13-2): [recursion](tests/spec/p13_reject_recursion.pruv),
    [callback recursion](tests/spec/p13_g4_reject_recursion.pruv).
  Tests: [callee assumes](tests/spec/p13_reject_callee_assumes.pruv),
  [caller assumes](tests/spec/p13_reject_caller_assumes.pruv), [body](tests/spec/p13_reject_body.pruv),
  [effect](tests/spec/p13_reject_effect.pruv).
- R-6y-6 **FnOnce single use.** An `FnOnce` parameter is called at most once on every path of the callee body:
  - a sequence adds its calls;
  - `if` and `match` take the maximum of their branches, except that a `match` guard's calls also count on every
    later arm (a false guard falls through);
  - a call inside a loop counts as many;
  - a `return` ends the path.
  A path with more than one call is `type/closure_once`. Tests: [two calls](tests/spec/p13_reject_once_twice.pruv),
  [call in a loop](tests/spec/p13_reject_once_loop.pruv), [guard then later arm](tests/spec/p13_reject_once_guard.pruv),
  [guard in a value match](tests/spec/p13_reject_once_guard_value.pruv), [one call per path](tests/spec/p13_once_accept.pruv).
- R-6y-7 **Code.**
  - The Rust back end prints a closure parameter as `f: impl Fn(A..) -> R`, `mut f: impl FnMut(..) -> R` or
    `f: impl FnOnce(..)`, using the Rust types of user function parameters.
  - A literal is lifted into a function of its parameters followed by its captures, and the argument is
    `|p: A, ..| lifted(p, .., captures)`.
  - A program without closures generates the same code as before.
  - A closure-kind parameter is not a trusted rust fn: the trusted-fn `[u16]` boundary (R-6p-3; `[u16]` only as a
    direct parameter) does not apply to its parameter types, so `f: FnOnce(inout Vec<Field>)` with
    `struct Field { key: [u16], .. }` is accepted and Rust prints `impl FnOnce(&mut Vec<Field>)` (SD-LANG-39F; before,
    `type/small_int_unsupported` named a trusted fn the program did not have). A real trusted fn with such a parameter
    keeps that rejection. Tests: [runtime](tests/runtime/p13_once_field_u16.pruv), rejected:
    [real trusted fn](tests/must_reject/p13_real_foreign_nested_u16.pruv).
  - The LLVM back end rejects a closure with `codegen/unsupported_type` "a closure (P13) needs the Rust backend"
    (parity row P13-1).
  Test: [LLVM](tests/spec/p13_llvm_reject.pruv).
- R-6y-8 **Callback of a trusted fn (G4).**
  - A `trusted rust fn` may have one or more `FnMut` read parameters. The host receives them as
    `&mut dyn FnMut(A..) -> R`, with `&mut T` for an `inout` parameter.
  - The signature's parameter types must be trusted parameter types (R-6d-1) or an `inout` host record (R-6d-4),
    and its result a trusted result type (unit allowed); otherwise `type/foreign_signature`. A trusted fn with a callback may also take an `inout` host record itself (the host
    receives `&mut T`, and the record is any value of its type after the call).
  - The argument is a Pruv function name or a literal without captures. Captures are `type/closure_capture`.
  - A named function must have no `requires` other than `requires true`, since the host calls it with any arguments
    (`type/callback_contract`). Its parameters and result must equal the signature (`type/closure_kind`). Its
    effects must be within the trusted fn's effects.
  - The trusted fn's contract cannot name the callback (`type/closure_position`).
  - The callback body is verified as an ordinary function.
  Tests: [runtime](tests/spec/p13_g4_accept.pruv), [requires](tests/spec/p13_g4_reject_requires.pruv),
  [capture](tests/spec/p13_g4_reject_capture.pruv), [contract names the callback](tests/spec/p13_g4_reject_ensures.pruv).
  Must-reject copies of every front-end reject test (all but the LLVM test) are in tests/must_reject/p13_*.

## 6z. Traits (P14)

A trait is a set of method signatures with contracts and laws. Dispatch is static: a bounded type parameter is
replaced by its concrete type when the generic function is monomorphized. Design: docs/RUST_PARITY_SPEC.md section 11.
Traits are single-file only (module mode is `parse/trait_syntax`, P14-2). Both back ends generate them, since after
monomorphization a trait call is an ordinary method call.

- R-6z-1 **Syntax.** `trait Name { items }` declares a trait. An item is a method signature `fn m(self, p: T) -> R
  effects requires .. ensures ..;` (the receiver `self` is required, and `Self` names the implementing type) or a
  law `law name(a: Self, ..) { bool expression }`, whose expression may have one top-level `==>`; `pub trait` is
  allowed and makes nothing else public. `impl Name for Type { fns }` implements it for a non-generic struct or enum
  of the file (a generic type named without arguments is `type/impl_type`). A malformed trait or impl (including
  type arguments after the type, a method without `self` and a law without an expression), a trait in a program of
  several modules (one explicit-mode file is allowed), two trait items of one name, a law with a nested or second
  `==>`, and a `take` receiver or a non-receiver `inout` or `take` parameter are `parse/trait_syntax`. A trait method may declare `inout self`. The implementation must match the receiver mode. Calls
  through a trait bound borrow the implementing value mutably for the call. A trait impl
  item other than `fn` is `parse/impl_syntax` (R-6x-1). A law is checked with each impl (R-6z-3). `dyn Name` is
  `parse/dyn_trait`: there is no dynamic dispatch.
  Tests: [dyn](tests/spec/p14_reject_dyn.pruv), [inout parameter](tests/spec/p14_reject_inout.pruv), [mutable receiver](tests/spec/lang40_trait.pruv),
  [take receiver](tests/spec/p14_reject_take.pruv), [no receiver](tests/spec/p14_reject_receiver.pruv),
  [empty law](tests/spec/p14_reject_law_empty.pruv), [nested `==>`](tests/spec/p14_reject_law_nested.pruv),
  [repeated item](tests/spec/p14_reject_dup_item.pruv), [pub trait](tests/spec/p14_eq_accept.pruv),
  [user law, two impls](tests/spec/p14_law_accept.pruv).
- R-6z-2 **Conformance.** An impl defines every method of its trait once and nothing else, and a (trait, type) pair
  has one impl. A missing, extra or repeated method and a second impl are `type/trait_impl`; an unknown trait is
  `parse/impl_syntax`, as with no trait in the file (R-6x-1). Each
  method's receiver mode, parameter modes and types, result and effects equal the trait's with `Self` = the type;
  otherwise `type/trait_signature`. The impl's methods are ordinary methods of the type (6x), so one type cannot
  implement two traits that both have a method of one name (`type/dup_method`, P14-2).
  Tests: [missing method](tests/spec/p14_reject_missing.pruv), [duplicate impl](tests/spec/p14_reject_dup.pruv),
  [signature](tests/spec/p14_reject_signature.pruv), [extra method](tests/spec/p14_reject_extra.pruv).
- R-6z-3 **Contracts and laws.** An impl method may weaken the trait's `requires` and strengthen its `ensures`. For
  each method the compiler proves that under the trait's `requires` the impl's `requires` holds and the impl's
  `ensures` implies the trait's `ensures`; a failure is `verify/trait_contract`. For each law it proves the law for
  all values of its parameters, with each method call known only by the impl's contract; a failure is
  `verify/trait_law`. These proofs emit no code.
  Tests: [weaker ensures](tests/spec/p14_reject_contract.pruv), [stronger requires](tests/spec/p14_reject_requires.pruv),
  [stronger requires on a parameter](tests/spec/p14_reject_param_requires.pruv), [law](tests/spec/p14_reject_law.pruv),
  [transitivity](tests/spec/p14_reject_trans.pruv), [user law](tests/spec/p14_law_accept.pruv).
- R-6z-4 **Bounds.** A function type parameter may have one trait bound `T: Name`. A dot call `x.m(..)` on a value of
  bounded type `T` calls the trait method and is checked and proved against the trait's signature and contract
  (laws are not assumed, P14-2); type arguments on that call are `type/trait_signature`. A bound on a struct or enum type parameter is `type/generic_bound`. A type argument
  for a bounded parameter must be a type with an impl of the trait or a type parameter with the same bound;
  otherwise `type/trait_bound`. Tests: [accept](tests/spec/p14_accept.pruv), [unmet bound](tests/spec/p14_reject_bound.pruv),
  [unbounded parameter passed on](tests/spec/p14_reject_bound_param.pruv),
  [generic proof sees only the trait contract](tests/spec/p14_reject_generic_ensures.pruv),
  [type arguments on a trait call](tests/spec/p14_reject_targs.pruv).
- R-6z-5 **Built-in Eq and Ord.** A program that names `Eq` or `Ord` and declares no trait of that name gets
  `trait Eq { fn eq(self, o: Self) -> bool; laws refl, sym, trans }` and
  `trait Ord { fn cmp(self, o: Self) -> i64 ensures -1 <= result && result <= 1; laws refl (a.cmp(a) == 0),
  antisym (a.cmp(b) == 0 - b.cmp(a)), trans (a.cmp(b) <= 0 && b.cmp(c) <= 0 ==> a.cmp(c) <= 0) }`.
  Built-in impls for `i64`, `bool`, `str`, `[u8]` and `[u16]` are P14-2 (P11 for the slice types).
  A type may implement both (their laws are named per trait).
  Tests: [accept, Eq and Ord on one type](tests/spec/p14_accept.pruv), [Eq](tests/spec/p14_eq_accept.pruv), [law](tests/spec/p14_reject_law.pruv).
- **Code** (part of R-6z-4). Monomorphization replaces a trait call by the impl method of the concrete type. The trait, its
  stubs and the conformance proofs emit nothing, so the generated code is that of ordinary methods; the Rust back end
  prints them as inherent methods, not as `impl Trait for Type` (parity row P14-3). Test: [accept](tests/spec/p14_accept.pruv).
  Must-reject copies of every reject test are in tests/must_reject/p14_*.

## 6z1. Floating point: f64 (P18a)

`f64` is IEEE binary64 with exact semantics: the proof sort is `FloatingPoint(11, 53)` with round to nearest even,
NaN and both infinities are values, and nothing is modelled as a real number or assumed non-NaN. The sign bit
shows through arithmetic (`1.0 / z`), which is modelled exactly, and through `f64_to_bits` (R-6z1-12); in the proof model no built-in reads a NaN
payload (at run time `f64_to_bits` returns the real bits). Design: docs/RUST_PARITY_SPEC.md section 15. Both back ends since SD-LANG-33, with the LLVM limits of R-6z1-5
and R-6z1-7.

- R-6z1-1 **Type and literals.** `f64` is a scalar type of locals, parameters, results, `let mut`, assignment,
  conditions and contracts, and a component of other types (R-6z1-6) and of host, trusted and foreign signatures
  (R-6z1-7). A literal is digits `.` digits with an optional exponent (`1.5`, `2.5e-3`) or digits
  with an exponent (`1e3`); it is always `f64` and its value is the round-to-nearest-even value of the decimal text.
  The integer and fraction digits take `_` separators as R-1-2 (repeats allowed: `1_000.2__5` is `1000.25`); the exponent
  digits take none, and integer or fraction digits ending in `_` are `parse/bad_int` / `parse/float_literal`.
  A literal that rounds to infinity is `parse/float_literal`; there is no NaN or infinity literal (`0.0 / 0.0` and
  `1.0 / 0.0` give them). An integer literal is never `f64`, and an `f64` operand mixed with an integer or `bool`
  operand is `type/type_mismatch`. `-x` is IEEE negation.
  Tests: [literals](tests/spec/r6z1_literal.pruv), [infinite literal](tests/spec/r6z1_literal_inf.pruv),
  [mixed operands](tests/spec/r6z1_mix.pruv), [value if](tests/spec/r6z1_value_if.pruv),
  [`_` separators](tests/spec/r6z1_literal_underscore.pruv), [trailing `_`](tests/spec/r6z1_literal_trailing_underscore.pruv).
- R-6z1-2 **Compare, classify, select.** `< <= > >=` are IEEE comparisons (false when either side is NaN), `==` is
  IEEE equality (`NaN != NaN`, `0.0 == -0.0`) and `!=` its negation, as in Rust. `f64_is_nan(x)`,
  `f64_is_infinite(x)` and `f64_is_finite(x)` (neither) return `bool`. `f64_min(a, b)` and `f64_max(a, b)` are Rust
  `f64::min`/`max`: a NaN side gives the other side, two NaN give NaN, and for `+0.0` and `-0.0` the result is either
  one. `f64_clamp(x, lo, hi)` is Rust `f64::clamp`: the call obligation `lo <= hi` (false for a NaN bound) is
  `verify/call_requires` (in a contract `verify/contract_domain`), and a NaN `x` stays NaN. `f64_abs(x)` is the absolute value and `f64_fract(x)` is
  `x - trunc(x)` (Rust `x.fract()`). The `f64` builtin and the `f64_*` builtin names are reserved (`type/reserved`) in single-file and module programs.
  Tests: [accept](tests/spec/r6z1_classify.pruv), [NaN clamp bound](tests/spec/r6z1_clamp_nan.pruv),
  [sign of a zero minimum](tests/spec/r6z1_min_zero.pruv), [clamp in a contract](tests/spec/r6z1_clamp_contract.pruv),
  [reserved name](tests/spec/r6z1_reserved.pruv), [reserved round](tests/must_reject/r6z1_14_reserved_round.pruv),
  [reserved round in a module](tests/must_reject/g4_r6z1_14_reserved_round/root.pruv).
  A checked entry may omit a finite test on the successful path when ordered comparisons to
  finite literals bound that same parameter on both sides, including a bound in the next
  `requires` clause. The comparisons exclude NaN and both infinities. A single bound alone
  cannot discharge the test. Failures retain the original clause order.
  [Checked entries](tests/spec/lang53.pruv), [outside the bounds](tests/must_reject/lang53_finite.pruv).
- R-6z1-3 **Arithmetic.** `+ - * /` on two `f64` round to nearest even and carry no obligation (an overflow gives
  infinity, `0.0 / 0.0` gives NaN, also in a contract). `%` on `f64` is `type/type_mismatch`. Arithmetic with a constant operand proves
  as usual. A contract whose proof needs arithmetic of two non-constant `f64` operands may exhaust the solver budget
  (rlimit 20M) unless the P18b facts of R-6z1-9 prove it; the failure is `verify/verify_unknown` with the hint that
  such a contract was not proved by the P18b facts or the exact query (give operand ranges, a clamp or an `f64_is_finite` branch); it is never
  retried with a larger budget and never weakened to a real-number model.
  Tests: [constant coefficients](tests/spec/r6z1_coeff.pruv), [P18b boundary](tests/spec/r6z1_p18b.pruv),
  [`%`](tests/spec/r6z1_rem.pruv), [division by zero in a contract](tests/spec/r6z1_contract_div.pruv).
- R-6z1-4 **Casts.** For any integer width, `f64(i)` rounds directly to the nearest binary64 value, with ties
  to even (Rust `as f64`). In code, `T(f)` truncates a finite binary64 value toward zero for any integer
  type T. The verifier requires `min(T) <= f < max(T)+1` (`verify/cast_range`), including nonnegativity
  for unsigned targets. With verification disabled, a failed check exits through the overflow path.
  In contracts floating-to-integer casts are `type/cast_range`, and the source of an integer-to-floating cast
  must fit its integer type (`verify/contract_domain`).
  Tests: [accept](tests/spec/r6z1_cast.pruv), [NaN or infinity](tests/spec/r6z1_cast_nan.pruv),
  [2^63](tests/spec/r6z1_cast_top.pruv), [in a contract](tests/spec/r6z1_cast_contract.pruv),
  [narrow target](tests/spec/r6z1_cast_narrow.pruv), [NaN operand](tests/spec/r6z1_cast_nan_direct.pruv),
  [wide operand in a contract](tests/spec/r6z1_cast_wide.pruv). The round trip `i64(f64(m))` with `m` an `i64`
  variable or literal (any `i64` expression, R-6z1-10) is `m` whenever `-2^53 <= m <= 2^53` (every such integer is an `f64`), and inside that range
  the `cast_range` obligation is discharged; outside it the ordinary `cast_range` obligation must still hold (so
  `i64(f64(m))` with `m` near `2^63` is `verify/cast_range`) and the value is the rounded one (`2^53 + 1` gives `2^53`).
  Tests: [round trip](tests/spec/r6z1_round.pruv), [2^53 + 1](tests/spec/r6z1_round_over.pruv),
  [`i64::MAX` round trip](tests/spec/r6z1_round_top.pruv).
- R-6z1-5 **Code.** The Rust back end prints `f64` as `f64`, literals with an `_f64` suffix, the operators as
  written, `f64_is_nan(x)` as `x.is_nan()` (likewise `is_infinite`, `is_finite`, `abs`, `fract`), `f64_min(a, b)` as
  `a.min(b)`, `f64_max` as `a.max(b)`, `f64_clamp(x, lo, hi)` as `x.clamp(lo, hi)`, `f64(i)` as `(i as f64)` and a
  proved `i64(f)` as `(f as i64)`. rustc does not contract `a * b + c` into a fused multiply-add and has no
  fast-math, so the program computes the modelled values. The LLVM back end (SD-LANG-33) lowers `f64` as `double`:
  `fadd`/`fsub`/`fmul`/`fdiv` with no fast-math flags and no `llvm.fmuladd` (so no contraction), `fcmp olt/ole/ogt/oge/oeq`
  and `une` for `!=`, `llvm.fabs`, `f64_min`/`f64_max` as `llvm.minimumnum`/`llvm.maximumnum`
  (a number wins even against a signaling NaN, and opposite zeros give −0 for min and +0 for max), `f64_clamp` with a runtime bounds check, `sitofp` for `f64(i)` and `fptosi` for `i64(f)` only after the
  proved range (in `--no-verify` code a runtime range check against `[-2^63, 2^63)` runs first and stops the program);
  a payload is the 8-byte bit pattern in the existing i64 slot. `str_parse_f64` and `string_push_f64` are the internal
  routines of pruvc-rs/crates/pruv-core/src/f64_text.ll (C reference f64_text.c): parse first matches Rust's `f64`
  grammar (sign, digits with an optional dot and exponent, `inf`/`infinity`/`nan` in any case) and then rounds with
  `strtod`; display prints the shortest round-trip digits without an exponent, as Rust `Display`. Both are checked
  byte-for-byte against the Rust back end on 4000 bit patterns (subnormals included) in
  [the runtime case](tests/runtime/sdl33_rt_f64_text.pruv). Parse and display call the C library's `strtod` and `snprintf`, so they assume the process runs in the C locale
  (pruv never calls `setlocale`; a host program that switches `LC_NUMERIC` is outside this row, carried to SD-LANG-34).
  The parse copy of an input of 256 bytes or more is heap allocated; an allocation failure ends the program with
  "allocation failed" (it is not a parse failure). Rejected positions of collections holding `f64`: a key or set
  element (`HashMap<f64, i64>`, `HashSet<Option<f64>>`) is `type/f64_key` on both back ends; `VecDeque<f64>` is
  `type/foreign_owned_type`, and so are a struct key with an `f64` field and `HashMap<String, f64>`; R-6z1-13 (SD-LANG-34): a map value of type exactly `f64`
  (`HashMap<i64, f64>`, `HashMap<bool, f64>`) runs on LLVM too: the value keeps its 8-byte bit pattern in the table's i64
  value slot, so `-0.0` and every NaN payload come back from `map_get` unchanged, as in Rust
  ([map](tests/spec/r6z1_map_llvm.pruv), [runtime](tests/runtime/sdl34_rt_f64_map.pruv)). R-6z1-13b (SD-LANG-36) extends LLVM map creation,
  insertion and lookup to `i64` and `bool` keys with `Option<f64>` values or flat records containing an `f64`
  and only `f64`, `i64` or `bool` fields. A struct may own such a map. The map preserves the payload bits and
  distinguishes a stored `None` from a missing key. [Record value](tests/spec/r6z1_map_record_llvm.pruv),
  [runtime](tests/runtime/sdl36_rt_f64_map_value.pruv),
  [record equality](tests/must_reject/sdl36_f64_map_record_eq.pruv). R-6z1-13c (SD-LANG-37): the map value may also be a
  nested flat record (fields `f64`, `i64`, `bool` or another such record, nested at most 16 deep); it uses the C layout of
  the record, so every `f64` field keeps its bits ([nested record](tests/spec/r6z1_map_nested_record_llvm.pruv),
  [runtime](tests/runtime/sdl37_rt_f64_nested.pruv), [nested equality](tests/must_reject/sdl37_f64_map_nested_eq.pruv),
  [16 deep](tests/spec/r6z1_map_nested16_llvm.pruv), [17 deep](tests/spec/r6z1_map_nested17_llvm.pruv) stays
  `codegen/unsupported_type`; [padded and bool-keyed values](tests/runtime/sdl38_rt_f64_map_cases.pruv)). A
  runtime contract may index a `Vec<f64>` payload ([runtime](tests/runtime/sdl33_rt_f64_contract_index.pruv)). Tests: [run](tests/spec/r6z1_run.pruv),
  [LLVM](tests/spec/r6z1_llvm.pruv), [LLVM contract](tests/spec/r6z1_llvm_contract.pruv),
  [LLVM text](tests/spec/r6z1_text_llvm.pruv),
  [LLVM unused field](tests/spec/r6z1_llvm_field.pruv), [LLVM nested parameter](tests/spec/r6z1_llvm_param.pruv),
  runtime on both back ends: [scalar](tests/runtime/sdl33_rt_f64_scalar.pruv),
  [compound](tests/runtime/sdl33_rt_f64_compound.pruv), [vectors and arrays](tests/runtime/sdl33_rt_f64_vec.pruv),
  [text](tests/runtime/sdl33_rt_f64_text.pruv).
  A type declaration's field or a signature is reported before any position in a contract or body.
- R-6z1-6 **Compound positions (P18a-2).** `f64` is a struct or enum field, an `Option`/`Result` payload, a tuple
  component, a `Vec` element (also `vec_get`, `.iter()`, `.iter().enumerate()`, `.iter().rev()`), the payload of a
  user generic type (the test declares its own `Box<T>`; there is no builtin `Box`) and a type argument of a generic
  function or type; the proof keeps every such `f64` as the same IEEE value, so a
  NaN field stays NaN. Rust prints the type as written (`Option<f64>`, `(f64, i64)`, `Vec<f64>`); a type holding
  an `f64` never derives `Eq` or `Hash`; its other derives follow the remaining fields as for any type (all-`Copy`
  fields give `Clone, Copy, PartialEq`, a `String` field only `Clone, Debug`).
  `==`/`!=` on a type other than `f64` that holds an `f64` (a struct, enum, `Option`, tuple, at any depth) is
  `type/eq_type` in code and in contracts, and so is a type argument holding an `f64` (including `f64` itself) of a
  generic callee that compares its type parameter with `==`, and a `map_updated` whose value type holds an `f64`
  (it compares the stored value with `==`, also through a generic callee): whole-value equality would be Rust `PartialEq` in code
  and structural identity in the proof, and the two differ on NaN and on the zeros; compare the `f64` fields
  instead. A map key or set element that is `f64` or a builtin type holding one (`Option<f64>`) is
  `type/f64_key`; a user type holding an `f64` is `type/foreign_owned_type` (no `Eq` or `Hash`). Tests: [accept](tests/spec/r6z1_compound.pruv),
  [key](tests/spec/r6z1_key.pruv), [nested key](tests/spec/r6z1_key_nested.pruv),
  [Option key](tests/spec/r6z1_key_option.pruv), [contract constructor](tests/spec/r6z1_ctor.pruv),
  [contract == on Option](tests/spec/r6z1_ceq_option.pruv), [contract == on a struct](tests/spec/r6z1_ceq_struct.pruv),
  [generic ==](tests/spec/r6z1_ceq_generic.pruv), [code ==](tests/spec/r6z1_eq_code.pruv),
  [tuple ==](tests/spec/r6z1_eq_tuple.pruv), [enum ==](tests/spec/r6z1_eq_enum.pruv),
  [Result ==](tests/spec/r6z1_eq_result.pruv), [nested ==](tests/spec/r6z1_eq_nested.pruv),
  [Option !=](tests/spec/r6z1_ne_option.pruv), [map_updated](tests/spec/r6z1_map_updated.pruv),
  [map_updated through a generic](tests/spec/r6z1_map_updated_generic.pruv),
  [map_updated on a struct holding f64](tests/spec/r6z1_map_updated_rec.pruv) (accept control with a non-f64 value:
  [generic put](tests/runtime/g6_m06_generic_put.pruv)), [NaN Result payload](tests/spec/r6z1_result_nan.pruv).
  **Arrays (P18a-3).** `[f64]` and `[f64; N]` hold `f64` (Rust `&[f64]` borrowed, `Vec<f64>` owned, `[f64; N]`): read
  `a[i]`, `len(a)`, `for x in a` and the loops of R-6q-2 and R-6q-4 (`iter`, `rev`, `enumerate`, `zip`, as for
  `[i64]`; the binder is the element's IEEE value, and the facts `x == P[k]` there are read as "x is the same IEEE
  value as `P[k]`", so a NaN element binds NaN), `alloc(n, v)`, fixed literals `[a, b, c]` and `[x; N]` (an `f64`
  element is 8 bytes under the R-6t-4 size limit), element writes `a[i] = x` (also through a struct field and in
  loops), with the usual index obligations (`verify/index_oob`). `alloc(n, v)` is `[f64]` when the expected type is
  `[f64]` (a `let` annotation or a parameter), else `[i64]` as before. A `[f64; N]` argument is borrowed as a `[f64]`
  parameter (R-6t-4). The proof keeps each element as the same IEEE value (a written NaN reads back as NaN). `==` and
  `!=` on a whole array are `type/eq_type` for `[f64]` and `type/fixed_array_operation` for `[f64; N]`;
  `arr_sort`, `arr_binary_search` and `sorted` on either are `type/sort_elem` (no total order, R-6z2). In
  `--no-verify` code a negative `alloc` length stops the program. Both back ends (LLVM since SD-LANG-33). Tests: [accept](tests/spec/r6z1_arr.pruv), [loops, fields, fixed borrow](tests/spec/r6z1_arr_more.pruv),
  [index](tests/spec/r6z1_arr_index.pruv), [arr_sort](tests/spec/r6z1_arr_sort.pruv),
  [sorted](tests/spec/r6z1_arr_sorted.pruv), [arr_binary_search on `[f64; N]`](tests/spec/r6z1_arr_search.pruv),
  [negative alloc, `--no-verify`](tests/spec/r6z1_arr_alloc_neg.pruv), [LLVM](tests/spec/r6z1_arr_llvm.pruv).
- R-6z1-7 **Host, trusted and foreign signatures (P18a-2).** LLVM typed entries with only read parameters
  may combine shared `[f64]` slices with native-layout arguments such as `Option<usize>`. A read entry
  with scalar `bool`, `i64`, `usize`, `f64` result and these scalar inputs, shared `[f64]` slices or
  `Option<usize>` / `Option<f64>` inputs passes each such option to its private typed twin as an i64
  presence tag and a value (zero for None). Raw callers retain descriptor checks.
  See [mixed slices and scalar options](tests/spec/lang54.pruv). A host entry takes and returns `f64`, records and enums
  holding `f64`, `Vec<f64>` (borrowed as `&Vec<f64>`, or `take` by value) and `inout` records with `f64` fields
  (`&mut`); the host ABI is the Rust type itself. A `trusted rust fn` and a foreign function may take and return
  `f64`. The Pruv form of req `turns_of`/`open_steps` (G6) takes the external tool count as `f64` and decides
  `tools > 0.0` in Pruv (docs/RUST_PARITY_SPEC.md section 9, G6). A host record (R-6d-4) field may be `f64` or
  `Option<f64>` (P18a-3, docs/RUST_PARITY_SPEC.md section 16.9): the Rust field is the same type, the proof keeps the
  payload as the same IEEE value (a `Some(NaN)` field reads back as NaN), and `Option` of any other payload in a
  host record is still `type/foreign_signature` (no optional-field row in P12). LLVM (SD-LANG-33): a host entry whose signature holds an
  `f64` runs when every parameter is `bool`, an integer, `f64` or a read-only `[f64]` and the return is `unit`, `bool`,
  an integer or `f64`. R-6z1-7b (SD-LANG-34): a read-only `str` parameter may sit next to `f64` too; the typed Rust
  binding takes `&str` and passes its pointer and length, and a length above 2^40 stops with `(str length)` like other
  host texts ([LLVM `str` next to `f64`](tests/spec/r6z1_host_mixed_llvm.pruv),
  [runtime](tests/runtime/sdl34_rt_f64_host_str.pruv)). R-6z1-7c (SD-LANG-36) extends typed LLVM entries to read-only `[u8]`
  and `Vec<f64>` inputs. Both borrow the original storage and use the `[f64]` length bound; a borrowed `Vec<f64>` passes
  its length only (its spare capacity is not part of the call, so a large capacity does not stop it). A flat record
  of `i64`, `bool` and `f64` fields may be returned or passed by value or `inout` in these floating-point entries.
  The binding uses the C layout of the record and updates `inout` fields in place. A `take Vec<f64>` parameter and a
  `Vec<f64>` result transfer the original allocation with its length and capacity ([owned vector](tests/spec/r6z1_host_take_f64_vec_llvm.pruv)). These entries also support
  the [`crate`](tests/spec/r6z1_host_raw_crate_llvm.pruv) and `unsafe` raw-entry modes. A trusted Rust call passes scalar `f64` arguments and results as `double` and preserves their IEEE bits in value tuples.
  It may also take integers, booleans, read-only `str` and supported borrowed slices, and may return `()`.
  [Byte slice](tests/spec/r6z1_host_mixed_vec_llvm.pruv), [record](tests/spec/r6z1_compound_llvm.pruv),
  [host runtime](tests/runtime/sdl36_rt_f64_host_bytes.pruv), [raw runtime](tests/runtime/sdl36_rt_f64_raw.pruv),
  [NaN postcondition](tests/must_reject/sdl36_f64_host_bytes_ensures.pruv),
  [trusted signature](tests/spec/r6z1_foreign_scalar_llvm.pruv), [trusted runtime](tests/runtime/sdl36_rt_f64_foreign.pruv),
  [trusted postcondition](tests/must_reject/sdl36_f64_foreign_ensures.pruv).
  R-6z1-7d (SD-LANG-37): a typed LLVM host entry may take, return or update (`inout`) a nested flat record (fields
  `f64`, `i64`, `bool` or another such record, at most 16 deep) in the C layout of the record, as the Rust back end does
  ([nested record](tests/spec/r6z1_host_nested_record_llvm.pruv), [runtime](tests/runtime/sdl37_rt_f64_nested.pruv),
  [nested postcondition](tests/must_reject/sdl37_f64_nested_host_ensures.pruv);
  SD-LANG-38: [16 deep](tests/spec/r6z1_host_nested16_llvm.pruv) builds and [runs](tests/runtime/sdl38_rt_f64_nested16.pruv), [17 deep](tests/spec/r6z1_host_nested17_llvm.pruv)
  is `codegen/unsupported_type`).
  R-6z1-7e (SD-LANG-37): a trusted Rust call with `f64` arguments may return `Option<i64>`, `Option<bool>`, `Result<i64>`
  or `Result<bool>` on LLVM; the adapter writes the tag and payload words and the caller rebuilds the value, so `None`,
  `Err(e)` and the payloads come back as in Rust ([optional foreign result](tests/spec/r6z1_foreign_mixed_llvm.pruv),
  [runtime](tests/runtime/sdl37_rt_f64_foreign_opt.pruv), [postcondition](tests/must_reject/sdl37_f64_foreign_opt_ensures.pruv)).

  R-6z1-7f (SD-LANG-38): trusted Rust functions may return `Option<f64>` or `Result<f64>` on either back end.
  The verifier models a present payload as an IEEE value. LLVM passes its exact bits alongside the tag, preserving
  signed zero and NaN payloads. An error carries its original i64 code
  ([runtime](tests/runtime/sdl38_rt_f64_foreign_optf.pruv), [exact bits, map value, error codes](tests/runtime/sdl38_rt_f64_foreign_bits.pruv),
  [postcondition](tests/must_reject/sdl38_f64_foreign_optf_ensures.pruv), [NaN Ok value](tests/must_reject/sdl38_f64_foreign_resf_ensures.pruv),
  [Option<f64> parameter](tests/must_reject/sdl38_f64_foreign_optf_param.pruv)).
  LLVM raw C entries accept scalar `f64` arguments and results. Handle entries take a C `double` by value and
  write the result through a checked, aligned `double *`. As for i64, only an entry with an initial state slice
  receives a handle wrapper ([runtime](tests/runtime/sdl38_rt_f64_raw_c.pruv), [stateless entry](tests/spec/r6z1_host_raw_c_llvm.pruv),
  [mixed arguments, unit and bool results, `[bool]` and `str` checks, batch](tests/runtime/sdl38_rt_f64_raw_c_mix.pruv),
  [NaN postcondition](tests/must_reject/sdl38_f64_raw_c_ident_ensures.pruv)).
  GAPFIX-33 (LMAPBT-G1): a host entry whose only `f64` positions are plain `f64` values (the result, read parameters)
  and that has a parameter the float adapter above has no form for (a read `Vec<String>`, an `[i64]` slice, ...) takes the
  typed entry of the native layout (GAPFIX-16), which carries the `f64` as a `double`; the other parameters keep their
  typed-entry ABI. Entries the adapter takes keep it ([runtime](tests/runtime/gapfix33_rt_entry_abi.pruv)).
  Other unsupported floating-point host signatures, including [raw C float slices](tests/spec/r6z1_host_raw_c_slice.pruv), keep the LLVM `codegen/unsupported_type`
  diagnostic (a raw C entry whose signature also fails the raw-entry integer check reports that earlier
  `codegen/small_int_unsupported` first; the `f64` check runs after it). A `[f64]` argument longer than 2^40 elements stops with `pruv: invalid representation: <len> (array length)` as other
  host arrays do ([runtime](tests/runtime/sdl33_rt_f64_host_len.pruv)). Tests:
  [LLVM record across the host ABI](tests/spec/r6z1_compound_llvm.pruv),
  [host and trusted](tests/spec/r6z1_host.pruv), [G6 turns](tests/spec/r6z1_g6_turns.pruv),
  [LLVM host entry](tests/spec/r6z1_host_llvm.pruv), [Option<f64> host field](tests/spec/r6z1_host_opt.pruv),
  [Option<i64> host field](tests/spec/r6z1_host_opt_field.pruv).
- R-6z1-8 **Parse and format (P18a-2).** `str_parse_f64(t)` is Rust `t.parse::<f64>().ok()`. The proof decides only
  `None` against `Some`: `None` for the empty text, a lone sign or a non-ASCII byte, `Some` for an optional sign and
  decimal digits; the value in `Some` is an opaque `f64` (rounding of the decimal text is not modelled), and other
  texts (`inf`, `NaN`, exponents, a dot) are unknown. `string_push_f64(take s, x)` is `write!(s, "{}", x)` (Rust
  `Display`, shortest round-trip digits, no exponent): requires `len(s) + 400 <= 2^40`, keeps `s` as a prefix and adds
  1 to 400 bytes, exactly 3 for NaN and `+inf` and 4 for `-inf`; effect `alloc`. `str_parse_f64` reads a text view
  (a `str` argument, never stored); `string_push_f64` takes the `String`. Tests: [accept](tests/spec/r6z1_text.pruv), [opaque value](tests/spec/r6z1_text_value.pruv),
  [NaN length](tests/spec/r6z1_text_nan.pruv), [decided tags](tests/spec/r6z1_text_tags.pruv),
  [`string_push_f64` length requirement](tests/spec/r6z1_text_requires.pruv). The value in `Some` and the digits
  written stay unspecified in the proof (the program still uses Rust `parse` and `Display`): a sound digit-text model measured past rlimit 20M (docs/RUST_PARITY_SPEC.md section 16.9).
  Must-reject copies of the reject tests are in tests/must_reject/r6z1_*.
- R-6z1-9 **Range facts (P18b).** Each `+ - * /` of two non-constant `f64` operands, each midpoint
  `(a + b) / 2.0` or `0.5 * (a + b)` (either side) of such a sum, and each `f64(i)` whose `i` is not a known constant adds facts that
  hold for every IEEE input (NaN, both infinities, both zeros, subnormals, ties to even): NaN propagates; finite
  operands (and a divisor that is not a zero) give no NaN. Addition and subtraction also give no NaN
  when one operand is finite and the other is not NaN. Finite operands of magnitude at most 2^1022 (`+ -`) or
  2^511 (`*`) give a finite result; a non-NaN `a + b` is on the side of `a` given by the sign of `b`, likewise
  `a - b`, and `a >= b` gives `a - b >= 0.0`; non-NaN products of non-negative operands and quotients of a
  non-negative by a positive operand are non-negative; `0.0 <= x <= 1.0` and `y >= 0.0` give `x * y <= y` for a non-NaN product; two non-NaN terms of
  the same operator over a shared operand term keep the order of the other operands (`*` needs the shared operand
  `>= 0.0`, `/` a divisor `> 0.0`, and `c - a` reverses it); the midpoint of finite `a`, `b` with a finite sum lies
  between them; `f64(i)` of an i64 is finite, keeps the sign of `i` and the order of two casts. A premise is read
  from the path condition (requires, branches, invariants, clamps); without it there is no fact. The proof first tries
  the obligation over these facts with each term abstracted (rlimit 4M); otherwise the R-6z1-3 query runs unchanged.
  For integers `0 <= n <= 2^53` and `0 < d <= 2^53`, the quotient `f64(n) / f64(d)` is non-negative.
  If `n >= d` the quotient is at least 1.0, and if `n <= d` it is at most 1.0. Both casts are exact and
  rounding the quotient preserves these weak inequalities. Test: [saturating ratio](tests/spec/lang40_attachratio.pruv).
  For finite nonnegative operands the absolute difference is at most the larger operand. Dividing a finite
  nonnegative value by a divisor of at least one cannot increase it. Division of a finite value by one
  preserves both zeros. A nonnegative numerator no larger than a positive finite divisor gives a quotient
  in [0, 1]. Equal i64 values give identical casts. An i64 cast preserves weak bounds at exactly representable
  nonnegative integer endpoints through 2^53. For nonnegative operands, comparisons with literals can
  suggest bounds for addition, multiplication and division. Each fact requires the operand bounds, uses
  a strictly positive lower bound for a divisor and rounds the endpoint operation to nearest, ties to even.
  The floor of a nonnegative value lies between zero and that value. Truncation of a nonnegative value
  within the target integer domain yields a nonnegative integer.
  At most 64 term pairs per function (shared by arithmetic and casts, up to three implications each). The lerp upper bound `a + t * (b - a) <= b` is false
  (`t = 1.0`, `a = 1.0436096431476471e-14`, `b = 3.2483178991742583`); only the lower bound `a <= a + t * (b - a)` follows, for finite `a`, `b` with `a <= b`,
  `0.0 <= t <= 1.0` and a finite `b - a`. Design:
  docs/RUST_PARITY_SPEC.md section 18. Tests: [order and range](tests/spec/r6z1_facts.pruv),
  [midpoint](tests/spec/r6z1_mid.pruv), [lerp](tests/spec/r6z1_lerp.pruv),
  [midpoint without a finite sum](tests/spec/r6z1_mid_range.pruv), [lerp upper bound](tests/spec/r6z1_lerp_hi.pruv),
  [divisor `>= 0.0`](tests/spec/r6z1_div_zero.pruv).
- R-6z1-10 **Round trip of an expression (P18b).** `i64(f64(e))` for any `i64` expression `e`, directly or through
  an `f64` value bound to the cast, is `e` whenever `-2^53 <= e <= 2^53` (with the R-6z1-4 rules outside); `e` is
  evaluated once. Tests: [round trip](tests/spec/r6z1_round_expr.pruv), [2^53 + 1](tests/spec/r6z1_round_expr_over.pruv).
- R-6z1-11 **Bits to f64 (SD-LANG-3).** `f64_from_bits(b: u64) -> f64` is Rust `f64::from_bits(b)`: total, the IEEE 754
  binary64 value of the 64 bits (`-0.0` and the infinities included). Every NaN bit pattern is the one NaN of the
  proof sort; no builtin reads a NaN payload; `f64_to_bits` (R-6z1-12) gives a NaN an unknown pattern. The argument is checked
  against `u64` (an `i64` value is `type/type_mismatch`). In a contract the argument is an unbounded integer and
  `f64_from_bits` reads its low 64 bits (the proof's `int2bv(64)`, the Rust `(x as u64)` of the runtime check), so
  `f64_from_bits(x + 1)` at `x == u64::MAX` is `0.0`. Both back ends, like every scalar `f64` (R-6z1-1, R-6z1-5); a struct invariant
  is proof-only (never compiled, R-6e LG16), so an `f64` there (`invariant f64_from_bits(0) == 0.0` over integer
  fields) is not an `f64` position and LLVM accepts the program. Tests:
  [accept](tests/spec/r6z1_from_bits.pruv), [wrong ensures](tests/spec/r6z1_from_bits_wrong.pruv),
  [NaN possible](tests/spec/r6z1_from_bits_nan.pruv), [i64 argument](tests/spec/r6z1_from_bits_i64.pruv),
  [runtime](tests/runtime/r6z1_from_bits.pruv).
- R-6z1-12 **f64 to bits (SD-LANG-4, 2026-12-01).** `f64_to_bits(x: f64) -> u64` is Rust `f64::to_bits(x)`. For a
  non-NaN `x` the proof value is the IEEE 754 binary64 pattern of `x` (`fp.to_ieee_bv`), so `-0.0` and `0.0` differ.
  For a NaN the proof value is an unknown `u64` that decodes to a NaN: the proof sort has one NaN while Rust keeps the
  payload, so no NaN payload is ever proved. Each such read has a fresh pattern strictly between
  the bits of positive infinity and 2^63 or strictly between the bits of negative infinity and 2^64. The argument must be one `f64` (`type/type_mismatch`, `type/arity`); a
  type argument is `type/type_arity` and a function named `f64_to_bits` is `type/reserved`. In a contract the
  result is an integer in `0..2^64`. Both back ends (R-6z1-1, R-6z1-5). Tests: [accept](tests/spec/r6z1_to_bits.pruv),
  [NaN payload](tests/spec/r6z1_to_bits_nan.pruv), [i64 argument](tests/spec/r6z1_to_bits_type.pruv),
  [two arguments](tests/spec/r6z1_to_bits_arity.pruv),
  [runtime](tests/runtime/sdl4_rt_to_bits.pruv).
- R-6z1-13 **Saturating float-to-integer conversion.** `f64_sat::<T>(x: f64) -> T` accepts any integer type
  from R-6p-5, including `usize` and `isize`, as well as `u8`, `u16` and `i64`. It returns zero for NaN,
  clamps values at or beyond either endpoint to that endpoint (including infinities), and otherwise truncates
  toward zero. The result is always in the range of `T`. Unlike the checked conversions in R-6z1-4, this pure
  builtin is total and may appear in contracts without a range proof. Rust emits `x as T`. LLVM uses
  `llvm.fptosi.sat` or `llvm.fptoui.sat`. It requires one integer type argument (`type/type_arity`) and one
  `f64` operand (`type/arity`, `type/type_mismatch`). The name is reserved (`type/reserved`).
  Tests: [proof and runtime](tests/spec/r6z1_sat.pruv), [missing type](tests/spec/r6z1_sat_missing.pruv),
  [reserved](tests/spec/r6z1_sat_reserved.pruv), [wrong type](tests/must_reject/r6z1_sat_type.pruv),
  [char](tests/spec/r6z1_sat_char.pruv), [borrowed target](tests/spec/r6z1_sat_borrow.pruv),
  [two types](tests/spec/r6z1_sat_types.pruv), [two operands](tests/spec/r6z1_sat_arity.pruv),
  [integer operand](tests/spec/r6z1_sat_operand.pruv), [false bound](tests/must_reject/r6z1_sat_range.pruv).
- R-6z1-14 **Floor, ceiling and round.** The pure, reserved builtin `f64_ceil(x: f64) -> f64` rounds toward positive infinity
  (`fp.roundToIntegral RTP` in contracts, Rust `f64::ceil`, LLVM `llvm.ceil.f64`). It preserves signed zeros
  and infinities, returns NaN for NaN, and maps `-0.5` to `-0.0`. `f64_floor(x: f64) -> f64` rounds toward negative infinity
  (`fp.roundToIntegral RTN` in the verifier). `f64_round(x: f64) -> f64` is JS `Math.round(x)`. It returns
  `floor(x)` plus one when `x - floor(x) >= 0.5`, so ties go toward positive infinity (`2.5` gives `3.0`,
  `-2.5` gives `-2.0`) and `0.49999999999999994` gives `0.0`. A zero result keeps the sign of `x` (`-0.4`
  gives `-0.0`). Both builtins pass through NaN and infinities. Each takes one `f64` (`type/arity`,
  `type/type_mismatch`), is pure and total, and is allowed in contracts. Both names are reserved (`type/reserved`).
  Rust and LLVM use `f64::floor` and `llvm.floor.f64` respectively, with `copysign` to preserve signed zero in `f64_round`.
  Inside `f64_max` with a positive literal, both can use native rounding because the bound hides negative half ties. Tests:
  [both back ends](tests/spec/r6z1_14_floor_round.pruv), [ties](tests/spec/r6z1_14_round_ties.pruv),
  [negative tie](tests/spec/r6z1_14_round_neg_tie.pruv), [LLVM intrinsics](tests/spec/r6z1_14_floor_round_llvm.pruv),
  [reserved name](tests/must_reject/r6z1_14_reserved_round.pruv),
  [reserved name in a module](tests/must_reject/g4_r6z1_14_reserved_round/root.pruv).
- R-6z1-15 **Power and square root.** The pure builtins `f64_pow(x: f64, y: f64) -> f64` and
  `f64_sqrt(x: f64) -> f64` are available in code and contracts. Rust emits `x.powf(y)` and `x.sqrt()`;
  LLVM emits `llvm.pow.f64` and `llvm.sqrt.f64`. Power follows the target's Rust `powf` precision.
  The prover treats power as one uninterpreted function of two FP64 values. Identical FP inputs give the
  same FP result, including its NaN classification. No numeric identity, finite range, sign or NaN
  propagation is assumed. IEEE equality still compares NaN unequal to itself and signed zeros equal.
  Square root uses IEEE binary64 square root rounded to nearest, ties to even. Tests:
  [proof and runtime](tests/spec/lang36_f64_math.pruv), [unproved power identity](tests/spec/lang36_pow_opaque.pruv).

  The pure `f64_ln(x: f64) -> f64` computes the natural logarithm in code and contracts
  (Rust `ln`, LLVM `llvm.log.f64`). Negative inputs and NaN produce NaN, either zero gives
  negative infinity, and positive infinity gives positive infinity. Precision follows the target.
  Like power, the proof treats it as an uninterpreted function, here with one FP64 argument.
  [Runtime comparison](tests/spec/lang53.pruv), [wrong type](tests/must_reject/lang53_ln.pruv).

## 6z2. Search and sort (P19)

Search and sort work on integer arrays `[i64]`, `[u8]` and `[u16]` (refined element ranges allowed) on the Rust
backend. Any other element type, `f64` included (it has no total order), is `type/sort_elem`. Design:
docs/RUST_PARITY_SPEC.md section 17.

- R-6z2-1 **sorted.** `sorted(a)` is a contract-only `bool`: `forall i, j: 0 <= i <= j < len(a) => a[i] <= a[j]`
  (non-decreasing). In code it is `type/contract_only`; a runtime check of it is `a.windows(2).all(..)`.
  `sorted`, `arr_binary_search` and `arr_sort` are reserved names (`type/reserved`). Tests:
  [accept](tests/spec/r6z2_sorted_accept.pruv), [in code](tests/spec/r6z2_sorted_code.pruv),
  [f64](tests/spec/r6z2_sorted_f64.pruv), [reserved](tests/spec/r6z2_reserved.pruv).
- R-6z2-2 **Binary search.** `arr_binary_search(a, x) -> Result<i64, i64>` requires `sorted(a)` at the call
  (`verify/call_requires`) and `x` in the range of the element type of `a` (0..=255 for `[u8]`, 0..=65535 for
  `[u16]`, any `i64` for an `[i64]`, also a refined one) (`verify/elem_range`). `Ok(i)` gives
  `0 <= i < len(a)` and `a[i] == x`; with duplicates any matching index may come back. `Err(i)` gives
  `0 <= i <= len(a)`, every element before `i` below `x` and every element from `i` on above `x` (`Err(0)` on an
  empty array). The Rust form is `a.binary_search(&x)` with the indices as `i64`. Code only (`effect_in_contract`
  in a contract). Tests: [run](tests/spec/r6z2_run.pruv), [Ok and Err facts](tests/spec/r6z2_search_ok.pruv),
  [unsorted](tests/spec/r6z2_search_unsorted.pruv), [value range](tests/spec/r6z2_search_range.pruv),
  [f64](tests/spec/r6z2_search_f64.pruv), [in a contract](tests/spec/r6z2_search_contract.pruv).
- R-6z2-3 **In-place sort.** `arr_sort(inout a);` is a statement on a mutable array. After it `len(a)` is
  unchanged, `sorted(a)` holds, and the new contents are a permutation of the old ones (each new element is an
  old element and each old element is a new one, through a bijection on the indices); element ranges of a refined
  array are kept. The order is non-decreasing, so equal elements stay equal and nothing is strict. The Rust form
  is `a.sort_unstable()`. Tests: [run](tests/spec/r6z2_run.pruv), [caller proof](tests/spec/r6z2_sort_caller.pruv), [Vec element](tests/spec/r6z2_sort_vec_elem.pruv),
  [not strict](tests/spec/r6z2_sort_wrong.pruv), [immutable](tests/spec/r6z2_sort_immut.pruv),
  [no inout](tests/spec/r6z2_sort_noinout.pruv), [f64](tests/spec/r6z2_sort_f64.pruv), [bool](tests/spec/r6z2_sort_bool.pruv).
  On the LLVM backend a program that uses `sorted`, `arr_binary_search` or `arr_sort` is
  `codegen/unsupported_type` ("search and sort (P19) needs the Rust backend"), also for `sorted` in a struct
  invariant: [LLVM](tests/spec/r6z2_llvm.pruv), [invariant](tests/spec/r6z2_llvm_inv.pruv).
  Must-reject copies of the reject tests are in tests/must_reject/r6z2_*. `partition_point`, `dedup`,
  comparator sorts on slices and an `Ord` generic form remain P19-2 (closure literals for comparator sorts: R-6z2-5).

- R-6z2-5 **Comparator sorts.** `vec_sort_by::<T>(inout v, cmp)` and `vec_sort_by_key::<T>(inout v, key)`
  are whole statements with method forms `v.sort_by(cmp)` and `v.sort_by_key(key)`. The destination
  is a mutable `Vec<T>` place under R-6e-10b. The callback is the name of a non-generic Pruv function
  outside the host entry boundary, or a closure literal (below). It has read parameters and an `i64` result. The comparator takes
  two `T` parameters and returns a negative, zero or positive value for less, equal or greater.
  The key function takes one `T`. Both have empty effects (`effect/missing_effect`) and allow every
  argument of their parameter types (`type/callback_contract` for a refinement, a `requires` other
  than literal `true`, or an element type with a struct invariant, which the sort does not prove per element). An invalid callback signature gives `type/closure_kind`, and a recursive
  cycle through a callback gives `type/recursive_decreases`.
  Local lists of `ref str`, `ref [u8]` and `ref R` (R-6g9-10/10a/11) use the explicit function
  form with a named callback taking read parameters of type `str`, `[u8]` or `R` respectively.
  Sorting reorders only the views and keeps all source loans live.
  Rust uses the stable `sort_by` and `sort_by_key` methods with borrowed elements and no clones.
  The comparator must define a total order. Rust may panic if it violates that duty, which the
  verifier does not establish. The comparator's arithmetic must also pass the usual overflow checks.
  Both sorts preserve length `n`. For every index in `0..n`, the verifier records inverse permutation
  witnesses `p` and `q` within `0..n`, with `new[i] == old[p(i)]` for whole elements.
  For keyed sort and every `0 <= i < j < n`, the key at `i` is at most the key at `j`, and equal keys
  imply `p(i) < p(j)`. Comparator sort supplies only length and permutation facts.
  LLVM emits a stable merge sort for each element type its native `Vec` supports. It calls the named callback directly, with no
  indirect call. Ties keep their order, as in Rust, and the keyed form computes both keys on every
  compare, as Rust `sort_by_key` does. Up to 20 elements use insertion sort and no scratch. Longer
  vectors insertion-sort runs of 16 elements, then merge them bottom-up, each pass from one buffer into the other
  (PERFDEBT-2, 2026-12-08: the scratch holds `len` elements, as Rust's sort does below 8 MB). A pair whose right run
  already follows its left run is copied; a pair of equal-length runs merges from both ends at once and, when the two ends
  do not meet exactly (a comparator that is not a consistent order), is merged again front to back, so the result is still
  a permutation of the input. The sorted data ends in the vector's own buffer. The scratch lives in a 4 KiB stack buffer
  (reserved in the function's frame) when it fits, and otherwise in one heap block that is freed before the sort returns.
  No other allocation takes place.
  The unstable forms `vec_sort_unstable_by::<T>(inout v, cmp)` and `vec_sort_unstable_by_key::<T>(inout v, key)`,
  also spelled `v.sort_unstable_by(cmp)` and `v.sort_unstable_by_key(key)`, follow the same reserved-name,
  place, statement, callback and capture rules. Both preserve length and permutation. Named keys are
  non-decreasing, with **no** order guaranteed for ties. Rust uses the corresponding unstable slice methods.
  LLVM uses insertion sort through 20 elements and max-heapsort above that, with one held element,
  no heap scratch and O(n log n) worst-case comparisons. See [both backends and allocation counts](tests/spec/bm25g_sort.pruv),
  [caller proof](tests/spec/r6z2_vec_sort_proof.pruv) and [unprovable tie order](tests/spec/bm25g_tie.pruv).
  Tests are [runtime](tests/runtime/r6z2_vec_sort_run.pruv), [merge path](tests/runtime/r6z2_vec_sort_merge_run.pruv),
  [enum elements](tests/runtime/r6z2_vec_sort_enum_run.pruv),
  [proof](tests/spec/r6z2_vec_sort_proof.pruv), [strict order](tests/spec/r6z2_vec_sort_strict.pruv),
  [reversed ties](tests/spec/r6z2_vec_sort_unstable.pruv), [callback precondition](tests/spec/r6z2_vec_sort_requires.pruv),
  [LLVM](tests/spec/r6z2_vec_sort_llvm.pruv) and [inconsistent comparator, LLVM only](tests/runtime/r6z2_vec_sort_cyclic_run.pruv);
  the LLVM, merge-path and enum tests run on both back ends.
  Closure literal callback (GAPFIX-32, LMAPKG-G1): `v.sort_by(|a: T, b: T| -> i64 { .. })` and
  `v.sort_by_key(|e: T| -> i64 { .. })` may read locals and parameters of the enclosing function (hand Rust
  `v.sort_by(|a, b| key(a, &ctx).cmp(&key(b, &ctx)))`). The literal is lifted to a function of the captures followed by
  the elements (so the callback argument, the partial call of the captures, maps onto the parameters by position in
  every analysis), each capture a read parameter of its declared type (a `ref S` capture stays `&S`, a fixed array is a
  copy), with empty effects and no contract; its body is verified like any function with no precondition, so a read such as `vec_get(keys, a)` by an
  element value needs its own bounds guard (`verify/call_requires`). Rust calls it inside the method closure,
  `(v).sort_by(|pruv_a, pruv_b| self::f(ctx, pruv_a, pruv_b).cmp(&0))` (reserved binder names, so a capture named
  `a`, `b` or `e` is never shadowed), with no clone; LLVM lowers the captures once before the sort and
  passes them to every direct call. Captured host record slices retain their element accessors
  in the lifted function ([runtime](tests/runtime/e4_nested_state.pruv), [bounds](tests/must_reject/e5_host_sort.pruv)).
  A keyed sort with captures gets only the length and permutation facts (no key order).
  Both back ends and a one-module program (R-6g) take it. Rejected: an element parameter that is `inout`/`take`, of
  another type or of the wrong count (`type/closure_kind`); a body that assigns, passes `inout` or moves a capture
  (`type/closure_kind`); a capture with no declared type such as a `for` binder, including the `enumerate` index and
  the second `zip` binder (`type/closure_capture`); a capture whose type holds a struct invariant, which the lifted
  body would assume while the sort does not prove it (`type/callback_contract`); capturing
  the vector being sorted (`type/inout_alias`); an effect in the body (`effect/missing_effect`); a capture moved
  before the sort (`type/foreign_move`). Tests: [runtime](tests/runtime/gf32_sort_capture.pruv),
  [mutating capture](tests/spec/r6z2_vec_sort_closure.pruv), [move](tests/spec/r6z2_sort_cap_move.pruv),
  [inout capture](tests/spec/r6z2_sort_cap_inout.pruv), [sorted vector](tests/spec/r6z2_sort_cap_self.pruv),
  [binder](tests/spec/r6z2_sort_cap_binder.pruv), [effect](tests/spec/r6z2_sort_cap_effect.pruv),
  [unguarded index](tests/spec/r6z2_sort_cap_index.pruv), [moved capture](tests/spec/r6z2_sort_cap_moved.pruv),
  [inout element](tests/spec/r6z2_sort_cap_param_inout.pruv), [element type](tests/spec/r6z2_sort_cap_param_type.pruv),
  [key arity](tests/spec/r6z2_sort_cap_arity.pruv), [invariant capture](tests/spec/r6z2_sort_cap_invariant.pruv),
  [enumerate index](tests/spec/r6z2_sort_cap_enumerate.pruv), [zip binder](tests/spec/r6z2_sort_cap_zip.pruv),
  [binder names, fixed array, key set, entry](tests/runtime/gf32_sort_audit.pruv).

## 7. What the compiler proves (all must succeed)
1. Every `a[i]` (read or write): `0 <= i < len(a)`.
2. Every `+ - * unary-` in code: result within i64 range.
3. `/ %`: nonzero divisor and representable quotient. `alloc(n, v)`: 0 <= n <= 2^40.
4. Callee `requires` at each call; `ensures` at each return; `assert`s.
5. Loop invariants hold on entry and are preserved on every back edge (the end of the body and each `continue`);
   `decreases` is >= 0 at each iteration start and strictly decreases on every back edge (R-6r-1).
   For a recursive call, the callee's `decreases` (evaluated on the arguments) is >= 0 and strictly below the caller's
   value at entry (section 6e).
6. Array parameters have `0 <= len(a) <= 2^40` and elements in i64 range (assumed; guaranteed for Pruv callers because every alloc is proven <= 2^40;
   for host callers every boundary checks the length at run time, see "Length bound at host boundaries" below; a read
   `Vec<i64>` / `Vec<bool>` passed through the LLVM `__typed` entry gets the bound from the binding's O(1) length check
   instead, R-6p-12; in verified output a read `Vec<String>` that meets R-6f-9's lazy conditions gets its
   string-length bound from a checked `requires` element bound `<= 2^40`, the `vec_get` check, or, for elements a
   function sees only through equality, R-6f-9a, which gives no real length bound but a renamed input that meets it;
   a sealed record's `Vec<String>` field on LLVM gets every representation fact from Pruv construction, R-6f-20).
Variables not assigned in a loop keep their values across it; assigned ones are only known through invariants.
A variable counts as assigned if the loop body assigns it, stores into its elements, or passes it as an `inout`
argument (section 6g); an `inout` array keeps only its length across the loop.
R-7-6 A `verify/ensures` diagnostic for an explicitly written `ensures` clause points to the `return` keyword on a path
that executes a `return`; on a path that reaches the end of a `()` body without one, it points to the function's `fn`
keyword. Tests:
[accept](tests/spec/r7_6_ensures_fallthrough_ok.pruv), [reject at `fn`](tests/spec/r7_6_ensures_fallthrough.pruv),
[reject at the return](tests/spec/r7_6_ensures_return.pruv).
R-7-8 The iteration VCs of a `while` loop (invariant preservation, `decreases`, every obligation in the body) leave
out each path fact from before the loop that contains a quantifier and shares no atom with any place the loop reads
or writes (in its condition, invariants including frame and inferred clauses, `decreases` and body). A place read only
through field selections (`h.pl`, `h.pl[i]`, a call argument `h.pl`) counts as that field path; any other use of a
variable (bare name, whole call argument, `inout h`, `old(h)`, an assignment to `h` or to a field or element of it, a
`let` of it) and a borrowed place's root count as the whole value. An atom is a symbolic constant or a field or buffer
projection of an atom (`h`, `h.pl`, `len(h.pl)`); a field path contributes the projection of its fields, a whole value
all of its atoms. A field read of a value built by a field update (`h` after `h.turns.reverse()`) has the atoms of the
selected field and of the update's conditions only. Two atoms are shared when one is a prefix of the other, so a loop
that reads only `h.pl` keeps facts about `h` and `h.pl` but not about `h.turns`, while a loop that passes `h` to a call
keeps all of them. A fact that is a conjunction is judged per conjunct, so the `h.turns` parts of a predicate over all of
`h` are left out while its `h.pl` parts stay. A place's atoms are taken from its value before the loop, at the start
of an iteration and at function entry (`old`). A fact without atoms is kept, and nothing is left out when one of
these values is a handle (file, process, socket, listener) or another shape whose atoms are not listed. Leaving out an assumption cannot make a wrong program
pass; it keeps large unrelated quantified facts (for example per-element bounds of an array the loop no longer touches)
from slowing the solver. The state after the loop is still built from the facts before it, and a `break` state gets the
left-out facts back, since the loop changed none of their variables. Tests:
[accept](tests/spec/r7_8_loop_unrelated_facts_ok.pruv), [reject](tests/spec/r7_8_loop_unrelated_facts.pruv),
[accept, field path](tests/spec/r7_8_loop_field_paths_ok.pruv), [accept, whole use keeps the fact](tests/spec/r7_8_loop_field_whole_ok.pruv),
[reject, field written](tests/spec/r7_8_loop_field_paths.pruv).

### Run-time `requires` and modes
A public function's `requires` are checked at run time, left to right with short-circuit evaluation; a violation
panics with `pruv: requires violated`. If evaluation reaches something outside the contract domain (index out of
range, division by zero, `max`/`min` over an empty range, `some_val(None)`, `variant_field` of another variant, ...), it panics with
`pruv: requires undefined`. So write domain conditions first, e.g. `0 <= i && i < len(a) && a[i] > 0`.
A verified program never reaches these (the verifier proves the contract domain), except two run-time resource limits
that also panic with `pruv: requires undefined`: contract arithmetic is evaluated in i128 (an intermediate value or
running sum beyond i128 stops the check), and one public call's `requires` checks share a budget of 2^30 quantifier and
aggregate iterations (`pruv: requires undefined: contract iteration budget exceeded`). Skipped short-circuit operands
and empty ranges cost nothing. These limits never make a false `requires` pass.
Number-range quantifiers and aggregates iterate once per element of the range, so their cost is the range length,
with one exception: the sortedness precondition `forall i in 0..len(a): forall j in i..len(a): a[i] <= a[j]` (or with
inner start `i + 1`; any bound names, same array `a`, exactly this shape) is checked as the equivalent
`forall k in 1..len(a): a[k-1] <= a[k]`, in O(len(a)). The verifier still uses the written form.

A run-time `requires` that passes an argument outside i64 to `band`/`bor`/`bxor` panics with
`pruv: requires undefined: argument outside i64 in band` (`bor`, `bxor` likewise). `--no-verify` gives the same
`band`/`bor`/`bxor` results as the verified build.
With `--no-verify`, a shift count outside `0..64` stops the program before shifting (exit 101, stderr
`pruv: arithmetic error: shift count outside 0..64`); a run-time `requires` that passes such a count or an argument
outside i64 to `wrapping_shl`/`ushr` panics with `pruv: requires undefined: shift count outside 0..64 in ushr`
(`wrapping_shl` likewise).
The operators `<<` and `>>` use the same safe-mode count check and runtime message. Safe-mode `<<` also
checks overflow after shifting (`pruv: arithmetic error: overflow in <<`, exit 101). A runtime `requires` with
bitwise operators reports `pruv: requires undefined: argument outside i64 in &` (using the actual operator),
`pruv: requires undefined: shift count outside 0..64 in <<` (or `>>`), or
`pruv: requires undefined: overflow in <<`, according to which domain check fails.

`--no-verify` emits safe mode: no proof exists, so indexing and arithmetic are checked (panic on out-of-range index
or i64 overflow), and `/` `%` use the verifier's domain (nonzero divisor and representable quotient, otherwise panic).
`--trust-callers` makes the public entry skip the `requires` checks (for benchmarking; callers must be trusted).
It never skips the length bound below.
`--contract-budget N` (`1..2**62`, default `2^30`) sets the per-call quantifier and aggregate iteration budget of the
run-time `requires` checks above; a larger value never makes a false `requires` pass.

- R-6rq-1 **Cheap entry checks (GAPFIX-14b S7).** The run-time `requires` of a host entry gives the same results,
  messages and stops as above on both back ends. For an ordinary scalar function with a range
  precondition, the public entry checks the range once. A verified Pruv caller proves the same bound
  and calls the body directly, without repeating the comparison or panic path. An unproved call fails
  with `verify/call_requires`. Under `--no-verify` internal calls retain the check. See
  [boundary and generated calls](tests/runtime/lang50_bound.pruv) and [past the bound](tests/must_reject/lang50_bound.pruv).
  Both emitters compare integer parameters, integer literals
  (including named and negated constants), and array or `str` parameter lengths in i64 or u64 when both sides fit
  the same width and signedness. Each side may also be a left-associated chain of additions and subtractions
  of these operands if all intermediates fit. A nested right operand such as `a + (b + c)` retains the general
  evaluation. For a chain of unsigned additions or subtractions on one side,
  a carry or borrow can also decide the comparison when every remaining operation preserves the direction
  of overflow and the other side fits u64. Otherwise the general i128 evaluation remains, including for bound
  variables and signed arithmetic that can overflow i64. In generated Rust, `is_some(o)`, `is_ok(o)` and the
  `String` payload of `some_val(o)` / `ok_val(o)` read an owned `Option<String>` / `Result<String, E>` parameter
  in place (no copy, any `E`). Rust emits the iteration budget only when a generated check reads it
  (quantifiers, aggregates, structural `==`, sizes). LLVM retains its own budget slot. Tests include
  [native comparisons and wide arithmetic](tests/runtime/gapfix40_entry.pruv),
  [i64 range](tests/runtime/g14b_rt_entry_i64_range.pruv), [Option<String>](tests/runtime/g14b_rt_entry_i64_checks.pruv).

### Length bound at host boundaries
The verifier assumes every array (and `Map`) parameter, every buffer field and every `str` has a length (byte length
for `str`) in `0..=2^40` (item 6 above). Every place where a host buffer first enters proved code checks that bound
before the representation checks, the `requires` and the body, in both compilers and in every mode, including
`--trust-callers` and `--no-verify`. Results cross outward and are not checked: their lengths are bounded by the proof
(for example a `Vec<String>` or `Vec<Vec<T>>` result, R-6f-12 / R-6f-12a). The Rust compiler checks owned inputs and reachable buffers for R-6p-8, including mutable resident state.
The exceptions are direct arrays and `str` under Rust manifest `raw_entries = "crate"` (below),
and collection fields of ordinary record parameters outside R-6p-8: those
lengths are not walked per call, so the caller keeps them at most 2^40 from the last entry call on (section 7 caller
obligations):
- Generated Rust (every output form): every public function that takes an array or `str` (including an `inout` array)
  starts with one check per such parameter (an `inout String` too, R-6g-14a), `pruv: invalid representation: n (array length)` / `(str length)`, exit
  101 when not caught. A public function without `requires` that has such a parameter is emitted like one with
  `requires`: a private body `f__pruv_body` and the public `f` that runs the checks and calls it. Verified Pruv callers
  call the body (the caller proved the bound), so the check runs once per host call and never on an internal call;
  under `--no-verify` internal calls go through `f` as they do for `requires`. A `raw_entries = "unsafe"` or `"c"`
  entry checks it in its `pub(crate)` item, so the `pruv_raw` forwarders get the same check. Under manifest
  `raw_entries = "crate"` (exactly that value) the Rust backend's `pub(crate)` entries do not check it: only code in
  the same crate can call them, and that host adapter takes over the obligation below. The check runs before
  the entry writes anything, so the no-unwind store rule below still holds (an entry panics only in its length or
  `requires` checks).
- Proven entries (`--proven-entries`, Rust backend only; rejected with `--backend llvm`): the generated file also
  holds `PruvArr<T>` (a `#[repr(transparent)]` wrapper of `[T]`) and, when a `str` entry needs it, `PruvStr` (of
  `str`), both with a private field, and a module `pruv_proven` with one twin per checked public entry (same name,
  each array parameter as `&PruvArr<T>` / `&mut PruvArr<T>`, each `str` as `&PruvStr`). The only way to make one is
  `PruvArr::new` / `new_mut` / `PruvStr::new`, which perform the same check with the same message and exit 101, so
  the bound is proved by the type: a twin skips the per-call check and runs the same representation checks,
  `requires` and body as its checked entry. A host that wraps resident state once pays the check once, not per
  call. The ordinary entries retain their checks. An entry with an owned length-checked parameter gets no twin. A user
  item whose generated Rust name is `PruvArr` or `PruvStr` is `codegen/proven_name_clash` (a private or
  specialized item gets a mangled name, such as `pruv_m_t_1_7_PruvArr`, and does not clash); the other generated names (`pruv_proven`,
  `pruv_proven_types`, `pruv_arr_slow`, `pruv_str_slow`) already carry the reserved `pruv_` prefix
  (`parse/reserved_name`). The guarantee covers every host style, a `#[path] mod` and a crate-root `include!` (see
  the next item).
- With `--proven-entries`, a verified Rust root entry with immutable inputs can also expose
  `pruv_bind_f(inputs) -> impl Fn() -> R`. Binding runs the ordinary entry checks in order,
  including the nested length walk and any explicit size limit. The returned closure keeps
  exactly those shared borrows and copied scalars for its lifetime. Each call invokes the
  private body directly. The closure takes no replacement arguments. Mutation requires the
  last use of the closure to have ended. Each invocation produces its own result.
  This form requires a shared slice or `str` and either a vector parameter or a precondition.
  Other parameters must be shared slices, `str`, or scalar `i64`, `usize`, `bool`, `u8`, `u16`,
  `f64` or `char`. Views containing references, borrowed results, `take`, `inout`, explicit `ref`,
  trusted functions, `--no-verify`, `--trust-callers` and raw entries are excluded.
  With proved collection operations, shared vector reads through length, indexing, iteration
  and forwarding to equivalent parameters use Rust slices throughout the call chain. A use
  requiring a vector retains the vector reference, including at callers. Ordinary Rust
  calls still validate inputs. An unproved Pruv call is [rejected](tests/must_reject/entry_bound_call.pruv).
- Private bodies (every Rust-backend output): the whole generated program sits in a private module, unindented,
  `mod pruv_impl {\n<forwarders><program>}\n#[allow(unused_imports)]\npub use self::pruv_impl::*;\n`. The glob
  re-export reaches the `pub` items (checked entries, `pruv_proven`, `PruvArr`/`PruvStr`) and, inside the host crate,
  the `pub(crate)` raw entries; private items, including the unchecked `f__pruv_body`, cannot be named from the host,
  neither unqualified after an `include!` (E0425) nor as `pruv_impl::f__pruv_body` (E0603, private function) nor
  through a `#[path] mod` (E0425 / E0603, private module). A host `macro_rules!` defined before the generated file is
  in textual scope inside it, so a host `panic!` that returns could let a failed `requires` run the body; the module
  therefore defines a forwarder for each macro name the generator calls unqualified (`assert`, `eprintln`,
  `format_args`, `matches`, `panic`, `println`, `unreachable`, `vec`), each `#[allow(unused_macros)] macro_rules! m
  { ($($t:tt)*) => { core::m!($($t)*) } }` (`std::` for `eprintln`, `println`, `vec`), which shadows any host
  definition. The path goes through the extern prelude, so a `no_std` host still compiles and edition 2015 works
  (a leading `::` there names the crate root). Trusted `rust` blocks that use other macros are the
  author's trust, as before. Because the module name is fixed, a crate root `include!`s at most one generated file
  (two would define `pruv_impl` twice, E0428); attach several as `#[path] mod`s. Host items in the same scope keep
  away from the `pruv_` prefix, as before. The wrap is applied last, after the R-7-3 inline policy, so it changes no
  inlining decision; a module boundary and a macro forwarder are not a codegen cost (budget M4: same `__text` size,
  overlapping instruction and RSS distributions, TIDY 4.13). The LLVM backend is unaffected: its bodies are
  `define internal`, the exported `pruv_abi_*` symbols call a checked entry or, where the caller is trusted or no
  check is needed, the internal body, and the `--rust-bindings` file names no body.
- By-value results (`--proven-entries`): a twin whose last parameter is `inout` of `[i64]` (the result buffer) also
  gets a by-value form `pruv_proven::val::f::<K>(..)`: the twin's parameters without the last one, returning
  `(r, [i64; K])`, where `r` is the entry's result and the array is the result buffer after the call. `K` is the
  host's chosen buffer length (the generated const parameter is named `PRUV__K`, a reserved name, so it cannot
  clash with a parameter named `K`). It runs the twin on a fresh zeroed `[i64; K]`, so it is exactly the twin
  called with a new length-`K` all-zero buffer: the same `requires`, status and words. A small `K` gives what the
  twin gives for that buffer: if it violates a declared `requires`, a checked build panics, and under
  `--trust-callers` the host must meet the twin's contract for that zero buffer, as for the twin itself; an entry
  that declares no length precondition just runs (for example it may return a status for a buffer too short). `K > 2^40` is a compile-time error (a
  `const` assertion, not a run-time check), so the length bound holds by construction. An entry whose last
  parameter is not `inout [i64]` (another element type, not `inout`, or not last) gets no `val` form. The form is
  `#[inline(always)]` and generic. This rule fixes the meaning only; where the words live after optimization
  (registers or a stack array) and how many stores the zeroing costs are up to the Rust compiler, so a host picks
  the form per call site by measurement (Appendix P18c of docs/L3_RESTRUCTURE_SPEC.md).
  Unused forms are never instantiated (no code). `val` is a module, so it does not clash with an entry named `val`.
- Fixed-prefix internal results (`--proven-entries`, Rust backend, both compilers): only in a verified build (not
  `--no-verify`) of a program without G10 runtime or `par` groups, a non-entry, non-foreign function (a generic
  function only through its concrete specializations) that cannot reach a foreign function, a G6 catalog operation (whose boundary helper panics on a failed check or an exhausted check budget) or `print` through calls and whose last parameter is `inout o: [i64]` and whose every use of `o` is a literal index
  (`o[c]` read or write), a comparison of `len(o)` with an integer literal, or `inout o` passed as the last argument
  to another such function, has a prefix length `K` (at least 1, at most 16) computed by the compiler: past every
  literal index, past every literal `len(o)` is compared against, and at least each callee's `K`. Recursive
  functions and any other use of `o` get no `K`. Such a function is emitted as a by-value core that takes and
  returns `[i64; K]` (a single `i64` when `K` is 1; with the logical length `min(len(o), K)`) plus an always-inlined adapter with the old
  signature that copies the first `min(len(o), K)` words in and back. The body sees a buffer of that length instead of
  `len(o)`; for the accepted uses both lengths give the same branches, reads and writes, and words past `K` are never
  touched, so the caller's buffer and status are the same as without the flag (the adapter copies back only when the
  core returns, which is why a function that could unwind after a write never gets the form). No new contract or proof
  obligation is involved; the shape is a syntactic property the code generator checks itself.
- LLVM ABI symbols (`pruv_abi_*` and `__typed`): section 6b, "Run time"; a negative length is rejected by the same
  unsigned compare.
- C adapter (`pruv_c`): an array or `str` length, a `pruv_handle_new` length and the `new_len` of `pruv_hr_*` are
  "oversized" above `min(2^40, isize::MAX / element size)`. `pruv_handle_new` returns null for such a length; a call
  or rebuild with one is status 2 and nothing runs, unless an earlier check fails first (a poisoned handle is status
  1 before any length is looked at). A failed rebuild keeps the old state. Every length of a call (or
  of a batch item) is checked before a UTF-8 or `[bool]` scan reads any of its buffers. Each slice inside a batch item
  is checked the same way when that item runs; the batch count `n` itself has no Pruv bound (it only has to be
  nonnegative and its tables valid).
Caller obligation under `raw_entries = "crate"` (Rust backend): the host adapter in the crate passes only arrays
(including `inout` arrays) whose element count, and `str` values whose byte length, is in `0..=2^40`. Resident
state can be checked once when it is created or replaced; every per-call input and output buffer must meet the bound
too. `--trust-callers` does not waive this obligation. Every other boundary (default and legacy `pub` entries, the
`"unsafe"` forwarders' target, `"c"`, C batch items, the LLVM ABI symbols) keeps its check. Breaking this
obligation is undefined behavior, not a panic: a verified body runs with its checks erased (`get_unchecked`,
unchecked arithmetic) and the no-unwind store has no poison flag, so nothing detects it. The adapter bounds every
length where it is fixed, before the buffer is passed: sizes from configuration or input, sizes an entry returns or
implies (a growth request can exceed 2^40), and every slice its own `pub` functions forward from outside the crate.
An adapter that cannot do this must not use `"crate"`; `"unsafe"`, `"c"` and default entries check on every call.
The generated `pruv_raw` module of a `"crate"` program repeats this obligation in its header comment.
Caller obligations that no check can cover remain the host's: a buffer passed as a Rust slice / `&str` is a valid Rust
value; a raw (pointer, length) pair with length > 0 names that many initialized elements in one live allocation that
nobody else touches during the call; outside R-6p-8, a record borrowed under R-6e-6 came from this program's entries, and the host did not grow its collection fields past 2^40 since the last entry call. Apart from
the `raw_entries = "crate"` adapter obligation above, no trusted path (`--trust-callers`, `raw_entries = "unsafe"` /
`"c"`, the `pruv_raw` forwarders, the C adapter) waives the length bound.

### Raw entries (manifest `raw_entries`)
A program package may set `raw_entries` in its manifest (docs/G4B_SPEC.md §3 rule 7). Missing: output is unchanged and
host entries are `pub fn`. `"crate"`: every host entry (and the safe wrapper of LLVM bindings) is `pub(crate) fn`, and
the output ends with `pub mod pruv_raw` holding `PruvStore<T>`: `with(f)` refuses with `PruvPoisoned` once poisoned,
otherwise sets the poison flag, runs `f` on the state and clears the flag only when `f` returns normally, so a caught
panic leaves the store poisoned and its state is never observed or reused; dropping a poisoned store is safe. A host
adapter in the same crate keeps resident state in a `PruvStore` and calls entries only inside `with`. `"unsafe"`: the
same, plus one documented `pub unsafe fn` forwarder per entry in `pruv_raw` (`# Safety`: the caller upholds the
`requires`, passes only state produced by this program and unchanged since, and never reuses state a panic interrupted).
No mode has a public safe entry taking an arbitrary array. `requires` are checked once, in the `pub(crate)` entry.
The crate is the trust boundary: code in the crate is the adapter and may call entries directly. The adapter keeps two
rules the types cannot enforce: `T` owns the state (no reference or shared handle to it outside the store), and the
closure given to `with` never catches a panic (`catch_unwind` inside it would clear the flag).
No-unwind store (L3 P13a.10): on the Rust backend, a verified build (not `--no-verify`) of a program with no foreign
code (G6), no `print` (`println!` panics when stdout fails), no G10 file / process / socket / event runtime and no
`par` group emits `PruvStore` without the poison flag:
same API, `with` always runs `f` and returns `Ok`, `is_poisoned` is always false. In such a program every check inside
a body is erased (callers proved `requires`, no cost counters) and every remaining operation is total on the proved
domain, so an entry panics only in its own entry `requires` check, before it writes; the state in the store is always
the result of complete entry calls (the length checks above also run before any write). Allocation failure and stack overflow abort, they do not unwind. `--no-verify`,
the LLVM backend and programs outside that rule keep the poisoning store. The store no longer catches a host panic
inside `with`, so the adapter rule becomes: the closure changes `T` only through the entries (it already had to, since
the entries' state must come from the entries).
`--trust-callers` does not require `raw_entries`; without it a trust-callers entry is safe only if every caller is
trusted, and `raw_entries` enforces that by visibility.
`"c"`: the Rust backend output is the `"crate"` output (it never contains `extern "C"`), except that the entries
keep their length checks (the host length bound above). LLVM bindings get the
`"crate"` output plus `pub mod pruv_c`, the C adapter. `PruvHandle` is opaque to C (one pointer) and owns the resident
state (`i64` words) in a `PruvStore`; C never sees the state buffer. Every global C symbol of `pruv_c` carries the
manifest package name as a prefix, `<pkg>__` (`pkg` = the manifest `name`): `<pkg>__pruv_handle_new`,
`<pkg>__pruv_handle_free`, `<pkg>__pruv_handle_poisoned`, `<pkg>__pruv_handle_probe_panic`, `<pkg>__pruv_h_NAME`,
`<pkg>__pruv_hr_NAME`, `<pkg>__pruv_hb_NAME`; Rust callers use the same names (`sol::pruv_c::<pkg>__pruv_...`). The
names below are written without the prefix. `pruv_handle_new(len)` returns a handle whose state
is `len` zero words (null for a negative or oversized length); call the program's init entry next.
`pruv_handle_free(h)` frees a handle, poisoned or not (null is ignored); `pruv_handle_poisoned(h)` returns 1/0 (2 for
null). Every entry whose first parameter is `[i64]` (`in` or `inout`), whose other parameters are `i64`, `bool`, `f64`, `str`
or arrays of `i64`/`u8`/`bool`, and whose result is `i64`, `bool`, `f64` or unit gets
`pruv_h_NAME(h, args..., ret) -> i32`: the handle's state is the first argument, an array is a (pointer, length) pair,
`bool` is an `i64` 0/1, `f64` is a C `double`, and a scalar result goes to `*ret` on success. An entry `(prev: [i64], inout next:
[i64]) -> i64` also gets `pruv_hr_NAME(h, new_len, ret)`: it runs the entry from the state into a fresh zeroed buffer
of `new_len` words and makes that buffer the state only when the entry returns 0. An entry whose state parameter is
`inout [i64]` and whose result is `i64` also gets the batch entry `pruv_hb_NAME(h, n, <per user parameter aK>, ret,
done) -> i32` (`n: i64`, `ret: *mut i64`, `done: *mut i64`). Each user parameter becomes a table of `n` items: an
`i64`/`bool` scalar is `aK: *const i64` (n values), an `f64` scalar is `aK: *const f64`, and an array is `aK: *const <pointer type of the single entry's
parameter>` (n pointers: `*const *const i64`, `*const *mut i64`, `*const *const u8`, `*const *mut u8`) plus
`aK_len: *const i64` (n lengths). `ret` is a table of `n` results. Items 0..n run in order inside ONE store access
(one poison set/clear, one `catch_unwind`), each as the single entry would, and the batch stops after the first item
whose result is nonzero (its result is stored; later `ret` slots and buffers are untouched and later items do not
run). `*done` is the number of items that ran, including the stopping one (written on status 0 and 2). Statuses are
those of the single entry: 0 ok (all items ran, or the batch stopped on a nonzero result: compare `*done` with `n`),
1 poisoned (checked before any argument), 2 bad arguments, 3 panicked. Status 2 is answered up front, before any item
runs, for a negative `n`, a null or misaligned table with `n > 0`, or overlap of the `ret` table, `done` and the
handle object; an up-front refusal writes `*done = 0` (no item ran) if `done` is itself usable, i.e. non-null,
8-aligned, its end address does not overflow, and its 8 bytes are clear of the handle object and of the `ret` table's
byte range (`ret` up to `ret + 8 * max(n, 0)`, even when that table is itself the bad argument); otherwise `done` is not
written. `*done` is never written for a null handle (status 2), a poisoned handle (status 1) or a panic (status 3). It is
answered per item `i` (with `*done = i`, items 0..i already ran and stay visible) for the
single-entry argument errors of that item (a `bool` other than 0/1, a bad span, overlap with that item's other
buffers, the `ret` table, `done` or the handle object). `n = 0` is status 0 with `*done = 0`. Every call runs inside
`catch_unwind` and `PruvStore::with` and returns a status: 0 ok, 1 poisoned (checked right after the null handle,
before any other argument; nothing ran), 2 bad arguments (null handle or `ret`; negative, oversized, null or
misaligned array; a range whose end address overflows; a `bool` byte other than 0/1; invalid UTF-8; overlapping
ranges where one is written, including `ret` and the handle object; refused, nothing ran), 3 a Rust panic unwound to
the adapter (inside the store it also poisoned the handle). No unwind crosses into C. Checked failures inside
LLVM-compiled code (range, arithmetic, `requires`) and G6 host-callback failures exit the process with 101 and never
return a status. C parameter names are positional (`a0`, `a1`/`a1_len`, ...), so user parameter names cannot collide
with the adapter's own. The `pruv_c` module docs state the caller contract (each `# Safety` section points to it):
`h` came from `pruv_handle_new` and is live, one handle is never used concurrently or reentrantly, and each
(pointer, length) with length > 0 names that many initialized elements in one live allocation that nobody else
touches during the call. Each function has a fixed parameter count; there is no registry, so a double free or a call
after free is undefined behaviour the adapter cannot detect. Symbol names are global; the package prefix keeps the
`pruv_c` symbols of `"c"` programs with different package names apart (the same package name twice still clashes).
LLVM symbol prefix: with a package name (the manifest `name`, `pkg`) every program-specific non-internal global symbol of
the LLVM build also carries `<pkg>__`: the `.ll` exports `<pkg>__pruv_abi_<entry>` and `<pkg>__pruv_abi_<entry>__typed`
(LG-LLVM-DEBT-5: every exported entry has both, except an entry with an `f64` in its signature, which keeps one plain
symbol that its binding calls; the plain one is the C entry with that mode's ABI checks and no inline attribute,
the `alwaysinline` `__typed` one drops only the checks the binding's Rust types already guarantee (none for a
scalar-only entry), its checked `__pruv_entry` is `alwaysinline` too, and the Rust bindings of those entries call only `__typed`, so an
LTO-linked host can inline every such entry. The direct typed returns of R-6p-9 match the target-specific
return type declared by rustc. LG4b: a legacy `Option<i64>` / `Result<i64, i64>` entry keeps its raw C entry's `{ i64, i64 }` return (or `sret` on Windows x64), but its `__typed` entry returns
`void` through a trailing `ptr %out` (tag `0`/`1` at offset 0, value at offset 8), one text on every target, because
rustc declares a 16-byte pair return as `[2 x i64]` on aarch64 and the type mismatch blocks the inline
([tagged inline](tests/runtime/lg4b_tagged_inline.pruv))), and the G6 bridge between the `.ll` and the Rust module uses
`<pkg>__pruv_g6_v1_<helper>` (including `drop__<C>`, `len__<C>`, `string_bytes`, `string_take`, `<f>__str`) and
`<pkg>__pruv_g6_bridge_v1`, defined `#[no_mangle]` in the Rust module and declared in the `.ll`. A program without a
package name (no manifest) keeps the unprefixed names (`pruv_abi_*`, `pruv_g6_v1_*`, `pruv_g6_bridge_v1`); it can be the
only such program in a link, and `raw_entries = "c"` always needs a package name. Internal (`internal`/`private`) LLVM
symbols are never prefixed. The shared runtime (`pruv_alloc`, `pruv_panic_*`, `pruv_check_*`, ...) and the allocator
hooks the runtime calls (`pruv_host_*`) are program-independent and unprefixed: link the runtime object once, and let only
one of the linked Rust modules define the `pruv_host_*` hooks (and `pruv_panic_cost` / `pruv_g7_v1_run`, which programs
using `cost` or `par` also define unprefixed). Two programs with different package names then link into one binary.
LLVMSLOW-C2: the generated Rust module puts its `#[no_mangle]` `pruv_host_*` hooks in a `mod pruv_host` and each behind
`#[cfg(not(pruv_shared_host = "<pkg>"))]` (`""` without a package name), so a crate that mounts two bindings passes
`--cfg pruv_shared_host="<pkg>"` for all but one of them and the crate defines the hooks once.

### Inline policy (generated Rust)
R-7-3 Each generated Rust fn that the code generator emits with an `#[inline]` hint (such as the `F__pruv_body`
functions) gets its final hint from one pass over the finished Rust text; fns emitted without
the hint keep none. The frozen Python compiler keeps the earlier rule with a copy budget (below); the Rust compiler
follows this rule:
- A fn is recursive if it can reach itself through calls (directly or through other fns). Recursive fns keep
  `#[inline]`.
- The size of a fn is its number of body lines (1 for a one-line fn). Its inclusive size `incl` is its size plus, for
  each call to another fn that gets `#[inline(always)]`, that fn's `incl`. Calls to fns that keep `#[inline]` add
  nothing.
- Call sites are counted textually over the whole output: a fn name followed by `(`, not after `.` and not in its own
  `fn name(` header. The by-value twin `f__pruv_fp` of the fixed-prefix form (`--proven-entries`, section 7) has one
  textual call site, its adapter `f`; when the generated triple `f`, `f__pruv_fp`, `f__pruv_fpb` is present, the twin
  is counted by the call sites of `f` instead (a user fn whose name merely ends in `__pruv_fp` is counted as itself).
- The call graph has a node only for each fn whose hint the pass evaluates (an automatic `#[inline]` fn or an
  explicit `#[inline(always)]` fn, see below). A fn emitted without a hint, an explicit `#[inline]` fn and a
  `#[cold]` fn are not nodes: calls to
  them add nothing, and a cycle that passes through one of them is not seen, so a fn on such a cycle is judged as
  non-recursive and may get `#[inline(always)]` (rustc then inlines it where it can, as for any fn).
  The pass reads a header only as `fn name(`: a fn whose header has a generic or lifetime parameter list
  (`fn name<'a>(..)`, e.g. a fn returning a borrow) is not evaluated, keeps the hint the code generator
  emits, and is not a node (open as 4.4zh-IL: such fns are never raised to `#[inline(always)]`).
- A non-recursive fn gets `#[inline(always)]` when `incl <= 8` or when it has exactly one call site. A fn with two or
  more call sites and `incl > 8` keeps `#[inline]`. Why: the earlier rule also forced it when
  `incl * (call sites - 1) <= 1500` (the extra copies inlining adds); on the claude a4 runner those copies were
  87 KB of `__text` in the harness `call` (376,380 B against 282,364 B for the hand Rust, which has no inline
  attributes). Without the copy budget it is 289,340 B and every claude time cell stays at or below its earlier
  ratio within run noise (4.4zg-CS in `bench/l3/pkgs/RESHAPE.md`). A fn with zero call
  sites in the output (any visibility; in practice a host entry such as `pub fn m11_load`, called only from the
  harness, whose calls the pass does not see) is therefore promoted only by `incl <= 8`. Every other fn keeps `#[inline]` and is left to rustc's heuristics. Why: host entries called from
  harness closures would otherwise be copied into every closure; measured on M11 in `docs/L3_RESTRUCTURE_SPEC.md`
  Appendix P33: `__text` -16%, rustc CPU 4.05-4.08 -> 2.84-2.85 s (about -30%); some cells 3-6% slower than base, recorded as debt D110 and D113.

Measured on the request-budget milestones (`bench/l3/budget/M8_NOTES.md`, "Inline policy"). This policy kept the M8
gains of `#[inline(always)]` on every fn and improved M7, M9, M4 and M11 too. Always-on-every-fn grew rustc time 3-4x
and binaries by up to 38%. Size thresholds and single-call-site rules alone did not reach the M8 gains.

R-7-7 The LLVM backend applies the same rule to its finished IR text: every `define internal ... @F__pruv_body(...) {`
header is a candidate, its size is its number of body lines up to the first line `}`, call sites are the textual
`@F__pruv_body(` tokens outside its own header, and recursion, inclusive size and the `INLINE_SMALL` threshold are as
in R-7-3. The LLVM rule keeps the copy budget that R-7-3 dropped for Rust in 4.4zg-CS: a body with two or more call
sites is also promoted when `incl * (sites - 1) <= INLINE_BUDGET` (1500). A promoted body gets `alwaysinline` before ` {`; the rest keep no
attribute and clang's heuristics. Runtime helpers that already carry `alwaysinline` and ABI wrappers are not
candidates; source attributes (section 6f) are not read. Why: clang -O2 kept calls to small Pruv bodies that the
Rust backend's `#[inline(always)]` removes (D-R10-1). The rule does not promote `put_cp` of
`bench/l3/supervisor/btail.pruv` (the supervisor uses `bench/l3/pkgs/tail` since reset step 4.2): its inclusive size is 353 lines and it has 6 call sites, 353 * 5 = 1765 > 1500. Tests: [accept](tests/spec/r7_7_llvm_inline.pruv),
[reject](tests/spec/r7_7_llvm_inline_recursive.pruv).

Tests: [accept](tests/spec/r7_3_inline.pruv) (a small fn called once gets `#[inline(always)]`),
[reject](tests/spec/r7_3_inline_recursive.pruv) (a recursive fn keeps `#[inline]`),
[accept](tests/spec/r7_3_inline_entry.pruv) (a large uncalled `pub fn` keeps `#[inline]`, a small one gets
`#[inline(always)]`),
[reject](tests/spec/r7_3_inline_entry_called.pruv) (calling the same large `pub fn` from `main` goes to its `__pruv_body`, and the body, with two sites and more than `INLINE_SMALL` lines, keeps `#[inline]`; the wrapper, whose inclusive size is
small once the body is not counted as always, gets `#[inline(always)]`; the frozen Python compiler keeps its budget
rule, so its expectation is the opposite, in the test's `py` key).

A source function attribute (section 6f) takes precedence over the automatic R-7-3 rule. The Rust body and checked
wrapper use the explicit `#[inline]` or `#[inline(always)]` directive, or `#[cold]` followed by `#[inline(never)]`
for a cold fn. This also applies to `F__pruv_chk` and `F__pruv_par_chk` where emitted, and `--proven-entries`
twins retain the directive. Variants without an inline hint (`F__pruv_cost`, `F__pruv_small`) keep none.
The pass never evaluates these fns for promotion. Each call to an explicit `#[inline(always)]` fn adds its
inclusive size just like a call to an automatically promoted fn. Calls to explicit `#[inline]` and `#[cold]`
fns add nothing. A recursive fn without a directive is still never evaluated and adds nothing. A recursive fn with
an explicit `#[inline(always)]` is evaluated, but its inclusive size counts only its calls to non-recursive fns:
calls from it to recursive fns are dropped, so the size stays finite. Both LLVM backends ignore these attributes.

Tests: [accept](tests/spec/r7_3_inline_explicit.pruv) (single-call `#[inline]` and large `#[inline(always)]` fns
retain their directives), [accept](tests/spec/r7_3_cold.pruv) (body and wrapper get `#[cold]` + `#[inline(never)]`,
never `#[inline(always)]`), [reject](tests/spec/r7_3_cold_unknown.pruv) (`#[hot]`),
[reject](tests/spec/r7_3_cold_pub.pruv) (`#[cold] pub fn`), [reject](tests/spec/r7_3_cold_struct.pruv)
(`#[cold] struct`), [reject](tests/spec/r7_3_cold_args.pruv) (`#[cold()]`),
[reject](tests/spec/r7_3_cold_twice.pruv) (`#[cold]` twice), [reject](tests/spec/r7_3_cold_body.pruv) (on a
statement), [reject](tests/spec/r7_3_inline_pub.pruv) (`#[inline(always)] pub fn`),
[reject](tests/spec/r7_3_inline_struct.pruv) (`#[inline] struct`), [reject](tests/spec/r7_3_inline_body.pruv) (on a
statement), [reject](tests/spec/r7_3_inline_unknown.pruv) (`#[inline(x)]`),
[reject](tests/spec/r7_3_inline_never.pruv) (`#[inline(never)]`), [reject](tests/spec/r7_3_inline_twice.pruv)
(`#[inline] #[inline]`), [reject](tests/spec/r7_3_inline_cold.pruv) (`#[cold] #[inline(always)]`). Cold keeps rare
fallback paths out of inlined hot code (M7 measurements in `docs/L3_RESTRUCTURE_SPEC.md` Appendix P13k).

### Stack arrays (generated code)
R-7-1 A local array `let [mut] a: [E] = alloc(N, v);` (`E` is `i64`, refined or not, `u8` or `bool`) with a literal
length `N` lives on the stack (`[i64; N]` in Rust, `alloca` in LLVM) when every use of `a` is `a[i]`, `a[i] = e`,
`len(a)` or a direct `a` / `inout a` argument of a user (not foreign, not `take`) array parameter, the array takes at
most 16384 bytes, and the function's stack arrays so far (in source order) total at most 65536 bytes. A function in
a recursive cycle has none. A larger or escaping array stays on the heap; this is not an error. The type syntax `[i64; N]` itself is not
Pruv (`parse/refinement_syntax`). Tests: [accept](tests/spec/r7_1_stack_array.pruv),
[reject](tests/spec/r7_1_stack_array_big.pruv) (2049 `i64`s stay on the heap). Full rule:
`tests/runtime/p3_s1_stack.pruv`.

### Short `[i64]` and `[u8]` results in a caller buffer (generated Rust)
R-7-2 A function whose top-level `ensures` includes `len(result) <= K` with a literal `K` in `1..=64`, that calls no
foreign function, and that returns one `let mut o: [T] = alloc(...)` (`T` is `i64` or `u8`, the result type) as its only final `return`, is also
emitted as `F__pruv_small(pruv_sb: &mut [T; K], ...) -> usize`. A non-recursive caller that binds the result with an
immutable `let` passes a stack buffer instead of allocating (at most 4096 bytes of such buffers per caller). Nothing
changes under `--trust-callers` or when any condition fails; this is not an error. Full rule:
`docs/SMALL_RESULT_SPEC.md`. Tests: [accept](tests/spec/r7_2_small_result.pruv), [accept `[u8]`](tests/spec/r7_2_small_result_u8.pruv),
[reject](tests/spec/r7_2_small_result_k65.pruv) (K = 65 gets no small form).

### Proof cache
R-7-4 `--proof-cache DIR` (off by default) stores each proved (unsat) solver query under `DIR/<2 hex>/<key>`, where
the key is a hash of the query and the compiler (the Python and Rust compilers never share entries), and answers a
later identical query from the file without calling the solver. Only unsat answers are stored; a failed or unknown
query is always asked again. `--trust-report FILE` reports `"proof_cache": {"hits", "misses", "stores"}`, and the
proof trace marks a reused query `"cached": true`. The std revalidation (section 6k) never uses the cache. Tests:
[accept](tests/spec/r7_4_cache_hit.pruv) (a second identical compile hits),
[reject](tests/spec/r7_4_cache_miss.pruv) (a different query after priming misses). Full rule:
`tests/g4b/check_cache.py`.

Module proof records: `--module-cache DIR` (off by default) records, per module, that all of the module's functions verified
with no error: file `DIR/<2 hex>/<key>` containing `pruv-module-proof 1\nproved\n`. The key hashes the compiler
(source files for `pruvc.py`; for `pruvc-rs` the executable on Linux and a build-time hash of its inputs elsewhere; if that hash cannot be made safely the flag records and
reuses nothing), the Z3 version, `--infer`, the G9 state, and the
content and name resolution of every module the module's proof can reach. A later compile of any root that loads
the module with the same key skips proving it; any change to those inputs gives a new key and a full proof. A
module with an error is never recorded. With the flag, `--trust-report FILE` adds `"flags": {"module_cache": true}`
and `"module_cache": {"hits", "misses", "stores"}`. Full rule: docs/G4B_SPEC.md section 7.8. Test:
`tests/g4b/check_module_cache.py`.

### Native output (`--emit`)
R-7-5 `--emit exe|obj|ll|rs` is a Rust-driver option: `pruvc-rs` builds a native object or executable itself.
`pruvc.py` accepts the option only to report a diagnostic found before code generation; otherwise it stops with a
command-line error ("unrecognized arguments: --emit ..."). Tests: [accept](tests/spec/r7_5_emit_obj.pruv),
[reject](tests/spec/r7_5_emit_exe_entry.pruv).

Other command-line options (both compilers unless noted): `--infer` turns on loop-invariant inference and
`--show-inferred` (needs `--infer`) prints the per-loop inference record to stderr; `--rust-search PATH` (repeatable,
not empty) is recorded with `--rust-extern` in the trust report and opens no file; `--also-llvm LL RS` (Rust source
output only, `-o`, `LL` and `RS` pairwise distinct) also writes the LLVM IR and its Rust bindings from the same program;
`--manifest PATH` names the program's own `pruv.json` (an existing file whose root is the input; not with `--lib`,
docs/G4B_SPEC.md).

### Node-API output (`--emit napi`)

R-7-9 The Rust driver wraps checked entries. In explicit mode it exports the root
entries from §6f. Repeat `--napi-entry crate::module::name` to add individual public
non-generic free functions from declared child modules in this package. Use the full
source path, including any intermediate modules. The compiler applies the same host
signature, representation and contract checks to each selected entry. A child that
forwards a fallible handle constructor must be selected (§6d). Repeating a path is
idempotent. A missing or ineligible path (including a root function, method, predicate,
private helper or package dependency) fails with `codegen/napi_glue`. The flag requires
`--emit napi`. Legacy files retain their usual implicit exports.

JS names share one flat namespace. Drop the module path, remove underscores and
uppercase the ASCII letter immediately following each run of underscores. Thus
`crate::tree_unix::signal_raw` exports `signalRaw`. Empty or duplicate names fail
with `codegen/napi_glue`, including collisions with root entries or the generated
`ProcessHandle` class. Rename a function
or select only one of the conflicting entries. The bare result `Option<[u8]>` is
also supported for Node-API entries and maps to Buffer or null.

For target-specific APIs the build selects a root file for the intended target.
Each root declares common modules and just its own platform module. Pass the
corresponding entry paths and repeat `--rust-extern NAME=PATH` for each adapter.
The [combined build](tests/napi/multi/check.py) uses one Cargo cdylib, one
`napi_build::setup()` and one dependency each on `pruv_sqlite` and `pruv_host`.
See the [Unix](tests/napi/multi/unix.pruv) and [Windows](tests/napi/multi/windows.pruv)
roots and the [Node test](tests/napi/multi/check.cjs).

Pure entries and entries with only `alloc` stay
synchronous. By default any other declared effect selects a napi-rs Task on the libuv pool, returning a Promise
of the same converted value. Arguments are converted on the JS thread before submission. Conversion
errors there can throw synchronously. Byte inputs are copied and asynchronous `inout [u8]` is rejected
(`codegen/napi_glue`). Checked call failures and outer Result errors reject the Promise.
An Option result resolves to the converted payload or JS null. Command failures in the
[fixture](tests/napi/entries.pruv) return None, so they resolve to null.

By default the `proc` effect also selects single-flight per exported entry on the calling Node thread. Tasks start
in submission order after argument conversion, one at a time, including after rejection. Different
entries are independent. Calls from inside Pruv remain ordinary calls. No separate queue annotation is
needed. Each active call occupies a libuv worker for its duration. Waiting calls hold their
converted arguments in memory and do not occupy pool threads. The queue has no built-in size limit.

With `--emit napi`, repeat `--napi-sync NAME` using the bare Pruv name for a root
entry or the exact `--napi-entry` path for a selected child, never the JS spelling.
This flag does not add exports. It accepts individual public Pruv functions that declare
`proc`, `fs`, or both, optionally with `alloc`. Any other effect (including `io`, `net` or `async`),
pure or allocation-only functions, and unknown names fail with `codegen/napi_glue`.
The checked call runs immediately on the JS thread, bypassing both queue and pool. It returns the
converted value directly and throws on checked failure or outer Err. Use this for short operations
such as a marker lookup followed by a signal in the same JS turn. It does not prevent PID reuse
between OS calls. The entire function can block the event loop, including any waits it performs.

Synchronous entries use the same buffer and outer Result conversions. Synchronous standalone
Rust handles (§6d) require `fs`. The separate `Process` return path is described in R-7-10.
For example, use `--napi-sync request --napi-sync open_store --napi-sync held_request --napi-sync close_store`
with the [SQLite example](tests/iod/request.pruv). A failed constructor throws instead of returning
a handle. A borrow leaves the handle live even on checked failure. A take consumes it before the
checked call, even if that call throws. Later synchronous calls throw `handle closed`.
A synchronous borrow or take throws `handle busy` without consuming the handle while an asynchronous
job still holds it, including in the submission queue. Await earlier operations on the same handle
before using it synchronously.

Tests [accept](tests/spec/r7_9_task.pruv), [reject](tests/spec/r7_9_inout.pruv),
[concurrency](tests/napi/check.cjs).

R-7-10 A checked public `! proc, alloc` entry under `--emit napi` can return a bare `Process`.
Its Promise transfers ownership to an opaque ProcessHandle or rejects on spawn failure.
A `--napi-sync` export returns the handle immediately or throws on spawn failure.
The transfer closes stdin and drains unexposed output in discard mode for piped children.
No new syntax or handle input conversion is needed. `pid()` returns the original number.
`poll()` tries to reap the leader without waiting and returns whether it exited. Poll while
waiting for group disappearance, since an unreaped Unix leader can keep its group present.
`close()` consumes immediately and returns a Promise for kill and reap on the worker pool.
`wait()` consumes immediately and returns a Promise for the exit code without first killing.
Each wait submits independently to the shared worker pool, subject to pool capacity.
Use a synchronous `proc_spawn_detached` export for immediate launch with null standard streams
and no collector threads, then wait separately. Further calls through any JS alias throw
synchronously, including while close or wait is pending.
The native destructor provides last-resort cleanup if JS loses the live object. Collection
has no deadline. Within Pruv the ordinary must-consume and move checks still apply.
Tests [accept](tests/spec/r7_10_process.pruv), [reject](tests/spec/r7_10_input.pruv),
[use after consumption](tests/must_reject/g10p_detached_after_close.pruv),
[Node](tests/napi/check.cjs).

A
`Vec<String>` input maps to a JavaScript `string[]`. Normally the wrapper converts
the entire array before calling the entry, preserving ownership, random access,
repeated reads, borrowed results and element-dependent preconditions.

A `HashMap<String, String>` input accepts a JavaScript object with string keys
and string values. The wrapper uses the napi-rs map conversion before entering
Pruv. A non-string value fails conversion.

A synchronous Node-API entry with `inout b: [u8]` borrows the calling Buffer or Uint8Array in place
for the checked call. Borrowed byte arguments must have ordinary ArrayBuffer backing and no nonempty
byte range may overlap a mutable one. Disjoint subarrays of the same buffer are supported. The caller
must not access the borrowed storage concurrently or reenter JS during the call.

For a verified entry with just one borrowed `Vec<String>` parameter and no Pruv
callers, the emitter can borrow a Node-API Array instead. It requires lazy element
checks (R-6f-9), no trusted functions, no raw entries and no `--foreign-checks all`.
Only the `alloc` effect is allowed, so a conversion failure cannot follow an
observable effect such as printing. The setup before `for i in 0..len(v)`
allows let, assignment and expression statements. After the first read, the body
also permits nested `if`/`else` and early returns. For `Result`, each early return
must explicitly construct `Err`. Plain return types can use sentinel values
such as an empty byte buffer. A streamed return ends conversion immediately,
so later getters and element checks do not run. Eager conversion reads the array
before entering Pruv and can observe a later error first. The first loop statement must bind an integer or `char`
from a user call or `len` with a direct `vec_get::<String>(v, i)` argument.
All other uses, including contracts, must be lengths of the vector. Other shapes
keep the eager conversion.

The proof still sees an immutable vector with the captured array length and the
sequence of strings observed in ascending index order. Length requirements run
before any element access. Each index is read once, its UTF-8 length checked at
the read and its temporary buffer dropped after the consuming statement. A hole
or non-string fails conversion. A throwing getter propagates its exception.
As with eager input, callers should supply ordinary arrays of strings. Getters
can observe the order of conversion and a failed check can stop later reads.
The Rust and LLVM targets outside Node-API keep their existing representations.
Tests: [entries](tests/napi/entries.pruv), [emission](tests/napi/check.py),
[Node](tests/napi/check.cjs).

### wasm32 output (`--wasm-glue`)
`pruvc-rs in.pruv -o out.rs --wasm-glue glue.mjs` (Rust source output only; not with `--also-llvm`; the path ends in
`.mjs` and differs from the other outputs) proves and generates the program as usual, then appends a module
`pruv_wasm` to `out.rs` and writes the ES module `glue.mjs`. The module is compiled only for `target_arch = "wasm32"`,
so the same file still builds natively. Build the wasm with
`rustc --edition 2021 --crate-type cdylib --target wasm32-unknown-unknown -C opt-level=3 out.rs -o glue.wasm`
(bridge/wasm/build.py does this for the bridge sources); `init()` loads the `.wasm` named after the glue file from
next to it (or the URL, Response, bytes or `WebAssembly.Module` given), `initSync(bytes|module)` is the synchronous
form, and `memoryBytes()` reports the linear memory size.

Exported: every host entry (explicit mode: a root `pub fn`; legacy: every public function) whose generated Rust
signature uses only these types, under its Pruv name (`ref` included); others are listed as "Not exported" in the
glue header. An entry named `init`, `initSync`, `memoryBytes` or `then` (a module with a `then` export is awaited as
a thenable by `import()`) is a build error, and so is a host entry with no public Rust function (manifest
`raw_entries: "crate"`). Typed arrays and buffers are recognized by their built-in type, so ones from another realm
(an iframe) are accepted; the glue reads each length once and uses it for the copy, the call and the free.

| Pruv type | JS argument | JS result | crosses as |
|---|---|---|---|
| `i64` | bigint, or a safe-integer number | bigint | wasm i64 |
| `f64` | number | number | wasm f64 |
| `bool` | boolean | boolean | i32 |
| `str` | string | string | UTF-8 (TextEncoder; a lone surrogate becomes U+FFFD) |
| `[u8]` | Uint8Array, Uint8ClampedArray, ArrayBuffer | Uint8Array | bytes |
| `[u16]` | string or Uint16Array | Uint16Array | the string's UTF-16 code units as they are (no transcoding) |
| `[i64]` | BigInt64Array or array of integers | BigInt64Array | 8-byte words |
| `[f64]` | Float64Array or array of numbers | Float64Array | 8-byte words |

Borrowed and `take` (owned) parameters and owned or borrowed results all cross; every argument is checked in JS
before any wasm allocation (TypeError / RangeError), copied once into wasm memory, and freed after the call (an owned
argument is moved into Rust); a vector or string result is copied out and freed. A failed call (a violated runtime
`requires`, an arithmetic stop, out of memory) traps; the glue throws an `Error` with the Pruv panic message (the
engine's trap message when none was recorded, as for an allocation failure) and replaces the instance, so no allocation of the failed call survives. The wasm exports (`pruv_alloc`, `pruv_free`,
`pruv_w_<name>`, ...) trust their caller and are meant for the glue only. Generated length stops compare in `u64`, so
the 2^40 limits are the same on a 32-bit `usize` target. Known limit: other generated conversions still assume a
64-bit `usize` (`alloc` / `resize` / `reserve` / `truncate` lengths, `floor_char_boundary` offsets, Pruv
`usize`/`isize` values, event-loop slots), so on wasm32 a length, offset or slot of 2^32 or more gives a wrong result
instead of a stop; programs whose sizes stay below 2^32 are unaffected. Tests: tests/wasm/check.mjs (results equal the Node-API
bridge and the TS ports), examples/wasm-mv3 (a Chrome MV3 extension page; its CSP needs `'wasm-unsafe-eval'`).

## 7a. Refinement types (STAGE 1, bundle A)
A refinement is an annotation on a type that the compiler expands into the contracts of section 6; it adds no new
type. `Type` and ABI stay `i64` / `[i64]`, and a program without annotations is compiled byte for byte as before.
```
x: i64 | 0..=100                                   scalar value range
a: [i64 | -1_000_000_000..=1_000_000_000; <=1_000_000]   element range and length bound
a: [i64 | -10..=10]      a: [i64; <=100]           either part alone
```
**Closed value range vs half-open loop range.** In an annotation `L..=U` includes both ends. The `lo..hi` of
`forall/exists/sum/count/max/min` still excludes `hi`. `; <=N` means `len(a) <= N`. Writing `L..U` in an annotation is
`parse/refinement_syntax`.

**Where.** Only the type of a parameter, a return type, and the type of `let` / `let mut`. Struct fields, enum payloads,
`Option<..>` / `Result<..>` contents and any other place give `parse/refinement_position`. A lone `|` anywhere else is the
old `parse/bad_char`.

**Bounds** are signed decimal integer literals (`_` allowed, sign applied first; `-9223372036854775808` is fine). Exponent
notation (`1e9`), other spellings (`0x10`), expressions (a binary operator `* + - / %` after a bound, e.g. `0..=2*3`)
and variables are `parse/refinement_syntax`; so is an array length written without `<=` (`[i64; 3]`, fix: `<=N`). After parsing:
`L > U`, a bound outside i64, or `N` outside `0..=2^40` is `type/refinement_bounds`; `|` on `bool` or a user type is
`type/refinement_base` (reported after the whole file parsed). These checks run before the type checker.

**Expansion** (done by `pruvc/refine.py` at the start of the checker; the synthesized nodes sit at the line/col of the
annotation and are type-checked like user code):
| written | becomes |
|---|---|
| parameter `p: i64\|L..=U` | `requires L <= p && p <= U`, before the user's `requires`, in parameter order |
| parameter `a: [i64\|L..=U; <=N]` | `requires len(a) <= N`, then `requires forall K in 0..len(a): L <= a[K] && a[K] <= U` |
| return `-> T\|R` | the same conditions on `result` as `ensures`, before the user's `ensures` |
| `let x: T\|R = e;` | an `assert` of the condition right after the binding (`verify/refinement_init`) |
| `x = e;` on a refined local | an `assert` right after (`verify/refinement_assign`) |
| `x[i] = e;` on an element-refined array | no assert: the store node carries `elem_refine = [L, U, origin]`, and the verifier proves `L <= v && v <= U` for the already evaluated stored value `v` right after the `index_oob` obligation (`verify/refinement_assign`; one query, no re-evaluation of `i`, no `forall`) |
| a `while` that assigns a refined local alive at the loop head, or passes it as an `inout` argument | that local's conditions are put first in the loop's `invariant` list |
| an `inout` call on a refined local | an `assert` of the local's condition right after the call (`verify/refinement_assign`), proved from the callee's `ensures`; an `inout` parameter's annotation is only an entry `requires` |
`K` is the first of `k`, `k_1`, `k_2`, ... that occurs nowhere in the function, so a user variable named `k` is never
captured. Obligations are also checked on the path where the function returns right after the statement.

**Current behaviour worth knowing.**
* The line/col of an error from a synthesized `requires` / `ensures` / `invariant` / `assert` is the annotation's position
  (the comment position), not the statement that broke it; the one exception is an element store, whose
  `refinement_assign` error sits at the store statement. A store into a refined array checks only the stored value: the
  rest of the array is covered by the elements' own earlier obligations, so an out-of-range index gives just `index_oob`
  and no follow-up error.
* Synthesized `requires` / `ensures` / `invariant` conditions do not yet carry a source phrase in their messages (they read
  like ordinary contract failures); only the synthesized `assert`s and element stores name their origin. A phrase for them
  is planned for stage 1 B.
* The proven store-value fact is not added to the path afterwards (it is already implied by the path).
* Expansion runs once per parsed program (a done-marker on the program); calling the checker twice does not expand twice.
  The marker and `elem_refine` are not part of the source language; `elem_refine` appears in the checked-AST dump only on
  a store into an element-refined array.

**Meaning and run-time policy.** A refinement is a proof obligation, not an enforced type. Proof mode checks every
obligation statically (callers prove parameter refinements as `call_requires`; a return refinement fails as
`ensures`; invariants as `invariant_entry` / `invariant_preserved`). An unrefined `i64` can be passed where a refinement
is expected when the path facts (an `if`, a `requires`) prove it. The parameter conditions are ordinary `requires`: they
are checked at a public entry before the user's `requires`, share its 2^30 iteration budget (length bound first, so a too
long array fails before any element is visited; each visited element costs 1), and are skipped by `--trust-callers`.
Return and local refinements, like `assert`, `ensures` and `invariant`, are erased from the generated code; `--no-verify`
therefore does not check them (it still keeps the entry `requires` checks and the safe indexing/arithmetic).
Do not read an annotation as a run-time guarantee of local variables or results under `--no-verify`.

## 8. Errors
Compiler prints JSON lines: `{"stage": "...", "line": n, "col": n,
"code": "...", "message": "...", "fix": "...", "counterexample": {...}}`. Exit code 1 on any error; a successful
compile prints `{"ok": true}` and exits 0.

R-8-1. The stage is one of `parse`, `type`, `effect`, `ghost`, `verify`, `pkg` (package manifests and the dependency graph,
section 6a), `codegen` (code generation and native emission) and `link` (`--emit exe`; Rust compiler only, since
`--emit exe|obj` is Rust only, section 7). A compiler defect prints one line with stage `internal` and code
`internal_error` and exits 3. No compiler runs rustc, so no diagnostic has the stage `rustc`. Every code a compiler can
print is a row of the table below; `tests/spec_trace.py` fails if a test expects or a compiler prints a code that is
not in it. Tests: [tests/spec/r8_1_ok.pruv](tests/spec/r8_1_ok.pruv),
[tests/spec/r8_1_codegen.pruv](tests/spec/r8_1_codegen.pruv).

### Diagnostic codes

| code | stage | meaning |
|---|---|---|
| `parse/attribute_position` | parse | a recognized attribute not directly before a private `fn` item, or a `#[` that does not start a top-level item |
| `parse/bad_char` | parse | a character that starts no token |
| `parse/bad_int` | parse | a malformed integer literal, such as a trailing `_` (R-1-2) |
| `parse/break_value` | parse | `break` followed by a value (not `;`, a label or `}`); P15-2 (R-6r-3) |
| `parse/char_literal` | parse | a malformed character or byte literal: empty, several characters, a surrogate or an out-of-range escape (R-6t-1) |
| `parse/const_name` | parse | a constant name that is not upper case (R-6t-3) |
| `parse/const_shadow` | parse | a name declared again where a constant of that name exists, or a constant declared twice (R-6t-3) |
| `parse/cost_syntax` | parse | `cost` needs one expression and must be the last header clause |
| `parse/decreases_syntax` | parse | a malformed, empty or repeated function `decreases` clause (a repeated loop `decreases` is `parse/syntax`) |
| `parse/element_storage_type` | parse | `u8` used outside an array element type |
| `parse/float_literal` | parse | an `f64` literal that rounds to infinity (R-6z1-1, P18a) |
| `parse/for_decreases` | parse | a `for` loop with a `decreases` clause; the measure is generated (R-6q-1) |
| `parse/for_iterable` | parse | a `for` head other than `a..b`, `(a..b).rev()`, a slice/fixed array/Vec place, a map (R-6e-13), an R-6q-4 iterator chain or an R-6q-5 `P.iter_mut()` head (alone, `.rev()`, `.enumerate()`, `.zip(Q.iter())`), such as `a..=b` or `a.iter().map(..)`, or a binder that does not match the adapter, or `Q.iter_mut()` as a `zip` partner (R-6q-3, R-6q-4, R-6q-5) |
| `parse/foreign_syntax` | parse | a malformed `trusted rust fn` or `trusted rust struct` declaration |
| `parse/generic_syntax` | parse | a malformed type parameter list or type argument list, or type arguments of an impl function path in the wrong place (R-6x-1) |
| `parse/impl_syntax` | parse | a malformed or unsupported impl block (a specialized generic impl, a repeated block type parameter, trait or path impl, a non-`fn` item, a function name starting with `_`, an unclosed block) or a typed receiver (R-6x-1, R-6x-2) |
| `parse/inout_syntax` | parse | a malformed `inout` parameter or argument |
| `parse/iter_mut_alias` | parse | inside a `P.iter_mut()` body, a mention of `P`, of a field path overlapping `P`, or a closure literal; a `zip` partner `Q` overlapping `P` (R-6q-5) |
| `parse/iter_mut_binder` | parse | inside a `P.iter_mut()` body, a use of the slot binder `x` other than `*x` and `*x = e` (R-6q-5) |
| `parse/let_else_syntax` | parse | a constructor pattern after `let` followed by `;` instead of `else { .. }` (R-6u-3) |
| `parse/or_pattern` | parse | alternatives of an or-pattern that bind different names (R-6u-10) |
| `parse/at_pattern` | parse | `name @` without a sub-pattern, or on the whole matched value (R-6u-12) |
| `parse/slice_pattern_rest` | parse | a slice pattern with a rest `..` that is not its last element, or more than one rest (R-6u-4) |
| `parse/lib_module_conflict` | parse | a module is found both in the program and in a library path |
| `parse/loop_jump_syntax` | parse | a `continue` followed by anything but an optional label and `;`, or a `break` whose `;` is missing before `}` (R-6r-3) |
| `parse/loop_label_name` | parse | a reserved loop label: `'static`, `'_` or a keyword such as `'fn` (R-6r-2) |
| `parse/loop_label_target` | parse | a loop label not followed by `while`, `loop` or `for` (R-6r-2) |
| `parse/loop_unsupported` | parse | `loop` as an expression, or a `loop` statement without `decreases` (R-6r-3, R-6r-4) |
| `parse/module_alias` | parse | one file is loaded as two modules |
| `parse/module_file` | parse | a module's file is missing, unreadable or not UTF-8 |
| `parse/module_syntax` | parse | a malformed `mod` declaration |
| `parse/parallel_syntax` | parse | a malformed `par { ... }` block |
| `parse/refinement_position` | parse | a refinement `\| L..=U` outside a parameter, return or `let` type |
| `parse/refinement_syntax` | parse | malformed refinement bounds |
| `parse/reserved_name` | parse | a name reserved for the compiler (`pruv_` prefix, `__`, a Rust keyword) |
| `parse/small_int_unsupported` | parse | a non-`i64` integer use that a later bundle adds: unsupported type argument, array of a P3 width (R-6p-3, R-6p-5, R-6p-6) |
| `parse/std_import_location` | parse | `mod std;` outside the program root |
| `parse/std_module_conflict` | parse | a local `std.pruv` conflicts with the bundled std module |
| `parse/std_source` | parse | the bundled std module cannot be read |
| `parse/string_character` | parse | a string literal spans lines or holds a control character |
| `parse/string_escape` | parse | an unsupported escape in a string literal |
| `parse/string_unterminated` | parse | a string literal without its closing quote |
| `parse/syntax` | parse | any other syntax error |
| `parse/unknown_attribute` | parse | an attribute other than `#[cold]`, `#[inline]` or `#[inline(always)]` |
| `parse/value_match_pattern` | parse | a tuple pattern inside a nested variant pattern (`Some(Ok((a, b)))`), in a statement or value `match` (R-6w-5) |
| `parse/tuple_arity` | parse | a tuple type with fewer than 2 or more than 8 components (R-6s-1) |
| `parse/tuple_component` | parse | `()` as a tuple component (R-6s-1) |
| `parse/tuple_generic` | parse | a tuple type inside a generic declaration (R-6s-5) |
| `parse/tuple_index` | parse | a tuple projection index that is not a plain decimal number, such as `t.01` (R-6s-1) |
| `parse/tuple_needs_type` | parse | a destructuring `let` without its tuple type (R-6s-2) |
| `parse/tuple_pattern_type` | parse | a destructuring pattern whose component count does not match its tuple type (R-6s-2) |
| `parse/tuple_struct` | parse | a tuple struct declaration `struct P(A, B);` (R-6s-5) |
| `parse/trait_syntax` | parse | a malformed trait or impl block (a missing receiver, a repeated item, a law without an expression or with a nested or second `==>`), a trait in a program of several modules, or a disallowed parameter mode in a trait method (R-6z-1) |
| `parse/dyn_trait` | parse | `dyn Trait`: traits have static dispatch only (R-6z-1) |
| `parse/unsupported_type` | parse | a type the parser knows but this compiler does not implement yet |
| `parse/visibility_syntax` | parse | a misplaced or malformed `pub` |
| `pkg/dependency_cycle` | pkg | the package dependencies form a cycle |
| `pkg/identity_conflict` | pkg | one package is loaded from two places |
| `pkg/manifest_invalid` | pkg | a package manifest is not valid |
| `pkg/mount_conflict` | pkg | a module name is both a local module and a mounted package |
| `pkg/std_in_dependency` | pkg | `mod std;` inside a dependency package |
| `pkg/unused_dependency` | pkg | a declared dependency is not mounted by `mod` in the package root |
| `pkg/version_unsatisfied` | pkg | a package version does not satisfy a requirement |
| `type/alias_cycle` | type | a type alias reaches itself (R-6v-1) |
| `type/arity` | type | a call or constructor with the wrong number of arguments |
| `type/array_alias` | type | a borrowed array or str is stored or returned without `copy` |
| `type/borrow_conflict` | type | a root of a live borrow is written, moved or lent `inout` (exclusive root: used) (R-6g-11) |
| `type/borrow_escape` | type | a returned borrow may borrow a local, not only its `from` parameters (R-6g-11), or a mutable borrowing struct is given data it does not already borrow (R-6g9-6) |
| `type/borrow_signature` | type | a `ref` type or borrowing struct outside its allowed positions, or a bad `from` list (R-6g-11); a temporary arm of a view value `if` (R-6w-9) |
| `type/cast_range` | type | a narrowing cast in a contract, other than between two 64-bit types (R-6p-2, R-6p-5) |
| `type/char_cast` | type | a conversion to char from a type other than `u32` or `u8`, or from char to a width that cannot hold it (R-6t-2) |
| `type/char_op` | type | arithmetic on a char (R-6t-1) |
| `type/const_div_zero` | type | a zero divisor while evaluating a constant (R-6t-3) |
| `type/const_expr` | type | a constant expression the compile-time evaluator cannot evaluate, or a constant cycle (R-6t-3) |
| `type/const_range` | type | a constant value or intermediate value outside its type (R-6t-3) |
| `type/const_type` | type | an unsupported constant type, an operand of another type, or a `bool`/`char` array length (R-6t-3, R-6t-4) |
| `type/place_binding` | type | a place binding `let d = inout P;` whose place is not allowed or overlaps another live place binding (R-6g9-5) |
| `type/async_unconsumed` | type | a temporary `Loop` is never consumed |
| `type/bad_trigger` | type | a quantifier trigger on an aggregate, not an array read, or not mentioning the binder (R-6-3) |
| `type/callback_contract` | type | a trusted fn or comparator sort callback has a parameter refinement or a `requires` other than `true` (R-6y-8, R-6z2-5) |
| `type/closure_capture` | type | a closure capture is not allowed: a trusted fn callback with captures, or a capture without a declared type (R-6y-2, R-6y-8) |
| `type/closure_kind` | type | a closure of a kind the parameter does not accept, or a callback whose signature differs (R-6y-2, R-6y-8) |
| `type/closure_once` | type | an `FnOnce` parameter called more than once on a path (R-6y-6) |
| `type/closure_param` | type | a `take` closure literal parameter, a `take` parameter in a closure kind (`Fn(take T)`), or an `inout`/`take` parameter of closure-kind type (R-6y-1) |
| `type/closure_position` | type | a closure-kind type or closure literal where it could escape, or a closure parameter used other than by a call (R-6y-3) |
| `type/trait_impl` | type | an impl with a missing, extra or repeated method, or a second impl of one trait for one type (R-6z-2) |
| `type/trait_signature` | type | an impl method whose signature differs from the trait's (R-6z-2), or type arguments on a trait method call (R-6z-4) |
| `type/trait_bound` | type | a type argument without an impl of the parameter's trait bound (R-6z-4) |
| `type/call_in_contract` | type | a contract calls a function that cannot be expanded there |
| `type/contract_only` | type | a contract-only operation (`==>`, collection indexing, ...) used in code |
| `type/cost_expr` | type | a `cost` expression uses `spent`, `result` or `old` |
| `type/cost_type` | type | a `cost` expression is not `i64` |
| `type/dup_field` | type | a struct or variant declares a field twice |
| `type/dup_fn` | type | a function is defined twice |
| `type/dup_method` | type | two impl functions of one type with one name (R-6x-1) |
| `type/dup_param` | type | a function declares a parameter twice |
| `type/dup_type` | type | a type is declared twice |
| `type/dup_variant` | type | an enum declares a variant twice |
| `type/duplicate_module` | type | a module is declared twice in one file |
| `type/effect_in_contract` | type | an effectful operation (alloc, store_be, ...) in a contract |
| `type/empty_enum` | type | an enum without variants |
| `type/entry_main` | type | the root `main` is not `pub fn main() -> ()` |
| `type/entry_signature` | type | a host entry has a parameter or result type the host cannot pass (Rust owned collections and state follow R-6p-8) |
| `type/eq_type` | type | `==` or `!=` on a type that does not support whole-value equality, including `map_updated` whose value type holds `f64` (R-6z1-6) |
| `type/f64_key` | type | an `f64` map key or set element, or a builtin type holding one such as `Option<f64>` (R-6z1-6) |
| `type/field_type` | type | a field type that is not allowed (unit, an array in a generic type, ...) |
| `type/field_name` | type | a field name does not start with a lower-case letter |
| `type/fixed_array_element` | type | an unsupported fixed-length array element or a nonliteral element of a fixed `str` array (R-6t-4, R-6t-5) |
| `type/fixed_array_length` | type | a negative or conflicting fixed-array length, or an array larger than 65536 bytes (R-6t-4, R-6t-5) |
| `type/fixed_array_operation` | type | `==`/`!=` on fixed-length arrays, a fixed-length array used as a view `[T]` outside a call-duration lend, a literal or call as a `[T; N]` field of a constructor inside a contract (R-6t-4) |
| `type/fixed_array_position` | type | `[T; N]` as a field of a generic struct or enum, tuple component, type argument other than the direct payload of `Option`, or nested array, or in the signature (struct fields included) of a host entry (non-generic root `pub` function, not `pred` or `impl`) or `trusted rust fn` (R-6t-4) |
| `type/for_enumerate` | type | `for (i, x) in` over an array, view or `Vec` without an adapter; write `.iter().enumerate()` (R-6q-3, R-6q-4) |
| `type/for_iterable` | type | a `for` range with non-integer bounds, or a `for` (or `.iter()`) over a value that is not a slice, a fixed array, a text-keyed map in the `for (k, v) in m` or `for (k, v) in move m` form (R-6e-13, R-6e-13a; `m.iter()` is rejected), or a `Vec` of scalars, tuples or plain non-generic struct/enum elements (R-6q-7; `Vec<Option<T>>` is rejected), or `iter_mut()` over a `Vec` (R-6q-3, R-6q-4, R-6q-5); a small-int element type fails earlier with its own code |
| `type/foreign_borrow` | type | one value is borrowed and moved in the same call |
| `type/foreign_contract` | type | a catalog or foreign operation used against its contract rules |
| `type/foreign_export` | type | `main` takes or returns a collection |
| `type/foreign_loop_move` | type | a value moved in a loop body is not live again at its end |
| `type/foreign_unconsumed` | type | an opaque foreign owner was discarded or left live at an exit |
| `type/foreign_move` | type | an invalid collection move, missing move, or use after move |
| `type/foreign_owned_type` | type | an owned collection in a position that cannot hold it |
| `type/foreign_path` | type | an invalid Rust path in a `trusted rust fn` or `trusted rust struct` |
| `type/foreign_signature` | type | a `trusted rust fn` signature the bridge does not support (R-6d-1, R-6p-18), or a `trusted rust struct` it does not support (R-6d-4) |
| `type/static_text` | type | a call of a static text fn used other than as the value of a borrow-only `let x: str`, or an entry of a program without `pub` items that would be one (R-6g9-19) |
| `type/generic_bound` | type | an unknown bound, or a missing `Element` bound |
| `type/generic_main` | type | `main` declares type parameters |
| `type/generic_operation` | type | a field, variant or other concrete operation on an abstract type parameter |
| `type/impl_type` | type | an impl block of a name that is not a struct or enum of the program, or whose type parameter count differs from the type's (R-6x-1) |
| `type/immutable` | type | an assignment to a binding that is not mutable |
| `type/immutable_string` | type | a byte store into a `str` |
| `type/inout_alias` | type | an `inout` argument also used elsewhere in the same call, or a shared capture moved by another argument of the same call (R-6y-4) |
| `type/inout_argument` | type | an `inout` marker where the parameter is not `inout` |
| `type/inout_context` | type | an `inout` call in a position forbidden by section 6g or by a builtin's statement-only rule |
| `type/inout_type` | type | an `inout` parameter of a type that cannot be `inout` |
| `type/int_text_width` | type | the width of `string_push_int_pad` is not an integer literal from 1 to 19 (R-6e-28, P17) |
| `type/int_range` | type | an integer literal outside the range of its type (R-6p-1, R-6p-5) |
| `type/internal` | type | an unknown statement or expression reached the checker |
| `type/sealed_field` | type | sealed struct has generic parameters or a field outside R-6f-20 |
| `type/invariant_decl` | type | a struct invariant clause that is not bool, uses `old()` or `result`, sits on a generic struct, or a parameter `result` of that struct type |
| `type/irrefutable_pattern` | type | an `if let` or `let else` pattern that matches every value, with a non-empty else block, or such a `while let` pattern (R-6u-3, R-6u-5, R-6u-9) |
| `type/match_guard` | type | a guard on a slice or top tuple arm (R-6u-11) |
| `type/loop_jump_map` | type | a `break`/`continue` that would leave a map iteration or a mutable collection `Some` arm (R-6r-1) |
| `type/loop_jump_outside` | type | a `break`/`continue` outside a `while` or `for` body (R-6r-1) |
| `type/loop_jump_unreachable` | type | statements after a `break`/`continue` in the same block (R-6r-1) |
| `type/loop_label_duplicate` | type | a loop label already used by an enclosing loop (R-6r-2) |
| `type/loop_label_unknown` | type | a `break`/`continue` label that no enclosing loop has (R-6r-2) |
| `type/match_arity` | type | a match arm binds the wrong number of fields |
| `type/match_arms` | type | match arms that are missing or repeated; a slice length no arm takes or a slice arm earlier arms cover (R-6u-4); a case no pattern arm takes (R-6u-6) |
| `type/match_type` | type | a match on a value that is not Option, Result or an enum (or an array place with slice arms); slice arms on a target that is not an array place, or mixed with other arms (R-6u-4); literal arms of a value `match` on a narrow-integer scrutinee that is not a place (R-6u-8); slice arms or an irrefutable tuple arm of a value `match` on a scrutinee that is not a place (R-6w-5); a constructor of another type in a payload pattern (R-6u-6); a value `match` that starts with a guard on a scrutinee that is not a place (R-6u-11) |
| `type/method_name_clash` | type | an impl function named like a variant of its enum (R-6x-1) |
| `type/method_receiver` | type | a method call whose receiver has no known static type, or an `inout self` method on a receiver that is not a place (R-6x-3) |
| `type/lemma_argument` | type | an argument of a `lemma fn` call that is not a place, integer or bool literal, operator or `len(..)` (R-6o-7) |
| `type/lemma_call` | type | a `lemma fn` called outside a whole expression statement (contract, `assert`, `par`, value) or passed as a callback to a `fn`-typed parameter (a closure-typed parameter gives `type/closure_position` first), or a lemma body calling a non-lemma function (R-6o-7) |
| `type/lemma_signature` | type | a `lemma fn` that does not return `()`, has effects, `inout`/`take` parameters, type parameters or a cost clause, or is `main` or a host entry (R-6o-7; the fix text then suggests a new lemma name) |
| `type/missing_return` | type | a function may reach its end without returning |
| `type/name_collision` | type | one name is both a type and a function |
| `type/net_unconsumed` | type | a temporary `Socket` or `Listener` is never consumed |
| `type/not_array` | type | indexing or storing into a value that is not an array |
| `type/not_enum` | type | an enum operation on a value that is not an enum |
| `type/not_struct` | type | a field access or field store on a value that is not a struct |
| `type/old_argument` | type | `old` applied to anything but one `inout` parameter |
| `type/old_context` | type | `old` outside `ensures`, invariants, asserts and ghost initializers |
| `type/opaque_signature` | type | an `opaque fn` that is not a bool-valued function (R-6o-1) |
| `type/or_pattern_type` | type | alternatives of an or-pattern that give a shared name different types (R-6u-10) |
| `type/parallel_alias` | type | one `par` branch writes a binding that another reads or writes |
| `type/parallel_argument` | type | a `par` branch argument of a form or type that cannot cross the branch |
| `type/parallel_arity` | type | a `par` group with fewer than two calls |
| `type/parallel_call` | type | a `par` branch that is not a call to a Pruv function |
| `type/parallel_foreign` | type | a `par` branch reaches a trusted or catalog operation |
| `type/parallel_nested` | type | a `par` branch reaches another `par` group |
| `type/pred_in_code` | type | code calls a `pred fn` (R-6-2) |
| `type/pred_signature` | type | a `pred fn` that is not one pure bool contract expression (R-6-2) |
| `type/print_type` | type | `print` of a value that is not i64 or bool |
| `type/private_item` | type | a path names a private item of another module, or a dot call names a method without `pub` of another module (R-6x-5) |
| `type/proc_unconsumed` | type | a temporary `Process` is never consumed |
| `type/public_interface` | type | a public item exposes a private type or function |
| `type/recursive_borrow` | type | a value is assigned or passed `inout` while a match on it is active |
| `type/recursive_decreases` | type | a recursive function without `decreases` (or a trusted one with it) |
| `type/recursive_generic_type` | type | a generic type that is recursive |
| `type/recursive_polymorphism` | type | a recursive call that changes the type parameters |
| `type/recursive_type` | type | a recursive type with no finite value, or recursion hidden in another type |
| `type/refinement_base` | type | a refinement on a type it cannot apply to |
| `type/refinement_bounds` | type | refinement bounds outside i64, or an empty range |
| `type/reserved` | type | a function named like a builtin |
| `type/result_error_type` | type | a `Result<T, E>` error type `E` that E1/E2 do not support (section 6c) |
| `type/small_int_op` | type | a bitwise operator, shift, unary `-` or `!` on an integer type other than `i64` (a `u64` bit operator or shift is R-6p-20) (R-6p-1, R-6p-5) |
| `type/small_int_unsupported` | type | a narrow enum payload (including direct `u8` or `u16` variant fields at an LLVM host entry), signature, signed index, or `Vec`/`str`/map index that a later bundle adds (R-6p-3, R-6p-5) |
| `type/try_position` | type | a `?` outside the value of a let, a local assignment, a return, an expression statement or an if condition, in a quantifier, in the right operand of `==>`, in the right operand of `&&` / `\|\|` when the statement passes `inout` or the operator has a quantifier or `subview`, moves a name used outside it, mentions one moved outside it or mentions a non-value binding used again (LG15) or a `pred fn` return, after an operand evaluated before it that cannot be bound to a temporary (it has a quantifier or `subview`, moves a name used again, mentions a non-value binding that the same call mentions again other than as a borrowed user-function argument, or is not of a value type other than an owned call result or `move` passed directly to a user function's `take` parameter of the same type, LG14/LG18, or whose arguments are not plain, LG19/LG20; in a statement that passes `inout`, also when it or any `?` operand mentions an inout root or has an effect call, or it passes `inout`, LG18), or with an `inout` argument in its operand while the statement reads a local outside it (section 6c) |
| `type/try_operand` | type | a `?` operand that is not a `Result` (section 6c) |
| `type/try_return` | type | a `?` in a function that does not return a `Result` (section 6c) |
| `type/try_error_type` | type | a `?` whose error type differs from the function's error type (section 6c) |
| `type/result_scope` | type | `result` used outside `ensures` where it is not a declared name (R-1-1) |
| `type/return_type` | type | a `return` that does not match the result type |
| `type/reveal_target` | type | `reveal` of something that is not an opaque function (R-6o-3, also a name of a `reveal .. in { }` block, R-6o-8) |
| `type/shadow` | type | a name that is already defined is bound again |
| `type/size_type` | type | `size` of a value that is not a non-generic struct or enum |
| `type/sort_elem` | type | `sorted`, `arr_binary_search` or `arr_sort` on an array whose elements are not `i64`, `u8` or `u16` (R-6z2-1, R-6z2-2, R-6z2-3) |
| `type/spent_context` | type | `spent` outside an invariant or assert of a cost function |
| `type/struct_fields` | type | a struct literal with missing, extra or repeated fields |
| `type/type_argument` | type | a type that cannot be a type argument or an array element |
| `type/type_arity` | type | the wrong number of type arguments |
| `type/type_mismatch` | type | an operand or argument of the wrong type |
| `type/type_name` | type | a type name does not start with an upper-case letter |
| `type/type_parameter` | type | a type parameter that is lower-case, repeated or shadows a type |
| `type/unit_let` | type | a `let` of a `()` value |
| `type/unit_param` | type | a parameter of type `()` |
| `type/unknown_field` | type | a field the type does not have |
| `type/unknown_fn` | type | a call to an unknown function |
| `type/unknown_method` | type | a method call of a name the receiver's type has no method of, or a dot call of a function without a receiver (R-6x-3) |
| `type/unknown_module` | type | a path through a module that is not declared |
| `type/unknown_name` | type | an unknown variable |
| `type/unknown_type` | type | an unknown type name |
| `type/unknown_variant` | type | a variant the enum does not have |
| `type/unreachable_arm` | type | a match arm that the arms above it already cover (R-6u-7) |
| `type/unused_value` | type | a non-unit value is dropped |
| `type/useless_expr` | type | an expression statement that is not a call |
| `type/value_branch_context` | type | a value `if` or `match` in a contract (R-6w-2, R-6w-6) |
| `type/value_branch_owned` | type | an arm of a value `if` or `match` of an owned type that is not a new value (R-6w-2, R-6w-6) |
| `type/value_branch_type` | type | a value `if` or `match` whose type or scrutinee is not supported (R-6w-2, R-6w-6) |
| `type/tuple_needs_type` | type | a tuple literal where no tuple type is expected; bind it with a typed `let` (R-6s-1) |
| `type/tuple_pattern_type` | type | a tuple pattern in a match arm whose payload is not a tuple or has another component count (R-6u-1) |
| `type/tuple_pattern_owned` | type | a tuple pattern in a match arm that binds a component other than an integer, `bool` or `char` (R-6u-1) |
| `type/let_else_fallthrough` | type | the else block of `let .. else` can reach its end (R-6u-3) |
| `type/variant_name` | type | a variant name does not start with an upper-case letter |
| `type/view_context` | type | A borrowed view outside a permitted view position or immediate consumer (R-6g-6, R-6b-7) |
| `effect/cost_callee` | effect | a cost function calls a function without `cost` |
| `effect/cost_unsupported` | effect | a cost function calls a foreign, catalog or file operation |
| `effect/missing_effect` | effect | a function uses an effect it does not declare |
| `effect/parallel_effect` | effect | a `par` branch reaches a function with an effect |
| `ghost/type` | ghost | a ghost local whose type is neither an integer nor bool (R-6-5a) |
| `ghost/effect` | ghost | allocation, a call with effects, an inout or take argument, a move, a trusted rust fn or closure parameter call, a closure literal writing a capture, a lemma call or early return in a ghost initializer (R-6-5b) |
| `ghost/runtime_use` | ghost | a ghost local read in a runtime position (R-6-5c) |
| `ghost/mut` | ghost | a mutable ghost declaration or an assignment to a ghost local (R-6-5d) |
| `verify/alloc_negative` | verify | an allocation length not proved in `0..=2^40` |
| `verify/assert` | verify | an `assert` not proved |
| `verify/call_requires` | verify | a callee's `requires` not proved at the call |
| `verify/cast_range` | verify | a narrowing cast not proved in the target range (R-6p-2) |
| `verify/contract_domain` | verify | a partial operation in a contract not guarded (index range, divisor, ...) |
| `verify/cost_bound` | verify | `spent <= cost` not proved |
| `verify/decreases_decrease` | verify | a loop's `decreases` not proved to shrink |
| `verify/decreases_nonneg` | verify | a loop's `decreases` not proved `>= 0` |
| `verify/div` | verify | a divisor not proved non-zero (or `i64::MIN / -1` not excluded) |
| `verify/elem_range` | verify | a `[u8]` store or fill not proved in `0..=255` |
| `verify/ensures` | verify | an `ensures` not proved |
| `verify/trait_contract` | verify | an impl method's contract does not meet the trait's (R-6z-3) |
| `verify/trait_law` | verify | an impl does not satisfy a law of its trait (R-6z-3) |
| `verify/index_oob` | verify | an index not proved in range |
| `verify/inference_timeout` | verify | `--infer` hit its time limit for a function |
| `verify/inout_alias` | verify | the two element places of a `swap(inout v[i], inout v[j])` not proved different |
| `verify/invariant_entry` | verify | a loop invariant not proved before the first iteration |
| `verify/invariant_preserved` | verify | a loop invariant not proved after one iteration |
| `verify/opaque_total` | verify | an `opaque fn` body not proved defined everywhere (R-6o-4) |
| `verify/overflow` | verify | an arithmetic result not proved in the range of its integer type (i64, or R-6p-1, R-6p-5) |
| `verify/recursive_decrease` | verify | a recursive call's measure not proved smaller |
| `verify/recursive_nonneg` | verify | a recursive measure not proved `>= 0` |
| `verify/refinement_assign` | verify | a value stored into a refined local not proved in its range |
| `verify/refinement_init` | verify | a refined local's initial value not proved in its range |
| `verify/shift_range` | verify | a shift count not proved in `0..64` |
| `verify/string_slice_range` | verify | `substr` bounds not proved in `0 <= lo <= hi <= len(s)` |
| `verify/struct_invariant` | verify | a struct invariant not proved for a call argument, a result or an `inout` value at exit |
| `verify/utf8_boundary` | verify | a `substr` cut not proved at a character boundary |
| `verify/utf8_invalid` | verify | bytes passed to `str_from_utf8` not proved valid UTF-8 |
| `verify/variant_domain` | verify | a `variant_field` lookup not guarded by its variant |
| `verify/verify_unknown` | verify | the solver gave up on one obligation (see below) |
| `codegen/foreign_target` | codegen | a program with foreign or file operations sent to native emission without the Rust host build |
| `codegen/tuple_host_unsupported` | codegen | a tuple with a component outside the value set (`char`, enum, `Option`, `Result`) in a host-facing signature sent to the LLVM backend (R-6p-7, R-6p-10) |
| `codegen/small_int_unsupported` | codegen | an integer type other than `i64`, or `[u16]`, in a type-checked signature outside the host positions supported by LLVM or its Rust bindings under R-6p-9 and R-6p-14 through R-6p-17 (R-6p-6, later P12 bundle) |
| `codegen/tuple_llvm_owned` | codegen | a tuple with a `String` or owned-collection component outside the supported LLVM positions (R-6s-3, R-6p-17) |
| `codegen/llvm_disabled` | codegen | `--emit obj` or `--emit exe` requested from pruvc built without the `llvm` feature (exit 1) |
| `codegen/llvm_emit` | codegen | LLVM could not emit the object file (Rust compiler) |
| `codegen/llvm_target` | codegen | LLVM has no target machine for the target (Rust compiler) |
| `codegen/parallel_target` | codegen | native `--emit obj/exe` of a program with `par` |
| `codegen/proven_name_clash` | codegen | `--proven-entries` with a user item named like a generated proven-entry item |
| `codegen/specialization_limit` | codegen | too many or too deeply nested generic instantiations |
| `codegen/target_mismatch` | codegen | the object does not match the requested target (Rust compiler) |
| `codegen/unsupported` | codegen | a native output this build cannot produce (Rust compiler) |
| `codegen/unsupported_target` | codegen | a target that is not one of the four public targets (Rust compiler) |
| `codegen/napi_glue` | codegen | unsupported or ambiguous Node-API entry signature |
| `codegen/unsupported_type` | codegen | a construct the chosen backend does not implement yet, including an R-6p-8 owned signature on LLVM outside R-6p-12 through R-6p-17, or such a signature under Rust `raw_entries = "c"` |
| `link/exe_entry` | link | `--emit exe` without `fn main() -> ()` |
| `link/link_failed` | link | the linker failed; the message holds its first error line |
| `link/linker_missing` | link | the linker could not be started |
| `link/target_runtime_missing` | link | no embedded runtime for the target |
| `link/unsupported` | link | linking for the target is not implemented (Windows) |
| `internal/internal_error` | internal | a compiler defect; exit 3 |

G3 added the error codes `generic_syntax`, `type_parameter`, `type_arity`, `type_argument`, `generic_operation`,
`generic_bound`, `generic_main` and `specialization_limit` (section 6c).

`verify_unknown` is not a counterexample: the solver gave up on that one obligation (the message usually ends in
`max. resource limit exceeded`). Each attempt gets a fixed z3 resource budget (20M; the first try in the shared
context gets 10M and, if it runs out, the query is retried alone with the full budget; a second attempt with aggregate
lemmas when aggregates are used), so the verdict does not depend on machine load. A 60 s wall clock per check is only a
safety net. The program may be correct; make the proof easier. What helps, in order:
- Keep each loop invariant to one simple fact, and state a fact about one position without a quantifier when you can:
  "`last` is the last negative index before `i`" is `-1 <= last && last < i`, `last == -1 || a[last] < 0` and
  `forall k in last + 1..i: a[k] >= 0`, not `forall s in 0..i: (exists k in s..i: a[k] < 0) ==> s <= last`.
- A quantifier on the left of `==>` (or under `!`) inside another quantifier is the most expensive shape; write such a
  fact once (in `ensures` and the one invariant that carries it) and support it with the simple facts above.
- Add the small facts the step needs as extra invariants (simple bounds between your variables), rather than `assert`s.
- Which shapes time out can differ slightly between the Python and Rust compilers; a proof meant to be kept should
  pass both.
- R-8-2 **A function's query does not depend on unrelated declarations (SD-LANG-21, SD25-G3).** The solver's search
  depends on symbol names, so a sort is named by its type only (`Doc`, a generic instance by its type text, a map by
  its key text; constructors carry the same name, so two instances never share a `None`), never by its position among
  the program's declarations: adding, removing or moving a type no function uses leaves every other function's query
  text, and so its verdict, unchanged (a type parameter's sort still carries its function's place; the guarantee is
  about type declarations). The retry of a query that ran out of its shared-context budget checks the query's printed
  SMT-LIB text in a fresh context (the same input the text-level checks see): an unsat or unknown answer there is the
  verdict; a sat answer is checked again on a translated copy, whose answer is the verdict (a model gives the
  counterexample; that check may also end unknown or unsat). A query that declares
  a name of the form `a!N` (a variable `a`) is not read back, because z3's printer gives its `let` aliases the same
  form and the text would mean another query; that retry checks a translated copy, as before
  ([tests/runtime/lgaps18_word_mask.pruv](tests/runtime/lgaps18_word_mask.pruv) is such a query). A constant the
  verifier makes fresh (the index of a shifted queue, a parsed value) is named `~prefix!N`; no declared name starts with
  `~`, so it never prints like a local's constant `base!k` (SD-LANG-27: a local `deque_index` and the fresh
  `deque_index!0` printed alike, and the read-back text merged them into one constant, a stronger query). The
  fresh-name spec files fix the verdicts of such a program; their small queries end in the first check, so the
  read-back itself is tested by the cargo test. Tests:
  [accept](tests/spec/r8_2_unrelated_decls.pruv), [reject](tests/spec/r8_2_unrelated_decls_reject.pruv),
  [accept: fresh names](tests/spec/r8_2_fresh_names.pruv), [reject: fresh names](tests/spec/r8_2_fresh_names_reject.pruv),
  the cargo test `pruvc-rs/crates/pruv-proof/tests/fresh_names.rs` (a fresh `x` and a declared `x!0` print apart), and the
  cargo test `pruvc-rs/crates/pruv-proof/tests/unrelated_decls.rs` (the same function's query text with an unrelated
  module before and after it; two instances of one generic type reading back; the R-8-3 retry's query text with an
  unrelated module before the function).
- R-8-3 **A query the solver gives up on is asked again with its `let` terms named (SD-LANG-21, SD25-G2).** An
  immutable integer `let` bound to arithmetic (`let v = j + 1;`) is the expanded term in every query, and the solver
  normalizes `tape[6 * (j + 1) + 3]` to `tape[9 + 6 * j]`, which no `tape[6 * t + 3]` trigger matches. When an
  obligation ends without a proof and without a counterexample, it is checked once more with each such term replaced by
  a constant named after the local and its place among the function's such lets (`v!let0`), and the defining equation
  (`v = j + 1`) added: the same formula as the first stage's query (without the lemmas later stages add, so a weaker
  premise), so only an unsat answer counts (it is a proof); otherwise the first verdict stands. Invariant inference
  search does not take this retry. Only the lets whose term occurs in the goal itself (the obligation or its goal
  facts) are named (SD-LANG-28); a let whose term reaches the goal only through a path fact (a loop havoc's
  invariant, a call summary, a branch condition, an assignment) stays expanded. Naming is an equivalence (the defining
  equation is added), and the retry is skipped when no let is selected. A solver with resource limits may still
  answer differently on the narrower query, so the scope is measured, not proved, to keep verdicts (65 spec
  programs: same verdicts, 115.8 s before vs 112.7 s after; the two retried tests 4.8 s to 2.9 s and 8.7 s to 6.2 s). The quantifier is then instantiated at `t = v`, so
  `forall t in 0..len(tape) / 6: t < tape[6 * t + 3]` gives `v < tape[6 * v + 3]` with no proof-only `assert`.
  Queries that prove (or fail with a counterexample) are unchanged. Tests: [accept](tests/spec/r8_3_let_trigger.pruv),
  [reject](tests/spec/r8_3_let_trigger_reject.pruv), [reject: two lets](tests/spec/r8_3_two_lets_reject.pruv) (rejected with a counterexample on the first check,
  before any retry), [reject: two lets, retried](tests/spec/r8_3_two_lets_retry_reject.pruv) (SD-LANG-22: the first check
  of `j <= stop` gives up with no model, the retry names `v!let` (in the goal) but not `w!let` (it reaches only `found`)
  and is not unsat, so `verify_unknown` stands), [reject: let through a loop havoc](tests/spec/r8_3_loop_havoc_let_reject.pruv)
  (SD-LANG-28: `w` reaches the path only through an inner loop's invariant and is not named);
  `pruv-proof/tests/unrelated_decls.rs` checks which lets each retry names.
  Note: the reject tests [r8_3_let_trigger_reject](tests/spec/r8_3_let_trigger_reject.pruv) and r8_3_two_lets_reject are
  rejected by a counterexample on the first check; only the retried test exercises the retry.

## 9. Example
```
fn sum(a: [i64]) -> i64
  requires len(a) <= 1_000_000
  requires forall k in 0..len(a): a[k] >= -1_000_000_000 && a[k] <= 1_000_000_000
{
  let mut s: i64 = 0;
  let mut i: i64 = 0;
  while i < len(a)
    invariant 0 <= i && i <= len(a)
    invariant s >= -1_000_000_000 * i && s <= 1_000_000_000 * i
    decreases len(a) - i
  {
    s = s + a[i];
    i = i + 1;
  }
  return s;
}
```
