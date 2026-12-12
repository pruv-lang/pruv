# Rust parity plan

Status: plan, 2026-11-25. Owner: main session.

## 1. Goal and rule

Pruv adds every hand-Rust feature that does not clash with proofs or with
"one way to do it", instead of waiting for Lair ports to expose each gap.
On the language track, Pruv adds proofs to hand-Rust shape (see docs/RUST_SHAPE_RESET.md).
Prioritize current job blockers and remeasured slow cells. Feature completion does not gate the porting track.

- The Python compiler `pruvc/` is frozen (bundle PF). Every bundle here changes
  `pruvc-rs/` only. "Rust-only" means the compiler implementation language;
  each feature still needs both the Rust and the LLVM backend before it counts as done.
- A bundle groups 2-3 related features and stays under the 2-hour cap.
  If a bundle cannot close in 2 hours, it is split before the next run, not marked done.
- An unfinished feature is rejected with a clear error; it never leaks into an accepted path.
- Every bundle ships accept, reject, and false-contract tests plus runtime value checks on both backends.
- Bundles that overlap a prioritized Lair gap bundle (U, V, ABI in RUST_SHAPE_RESET; G-B* rows) run together with it.
- Language bundles edit the same compiler files, so they run one at a time.

## 2. Already in Pruv (do not re-count)

i64/bool/unit, `[u8]`/`[i64]`/`[bool]` buffers, UTF-8 `str`, structs/enums with invariants,
explicit generics (bound `Element` only), Option, typed Result, `?`, Vec/HashMap/String with limited nesting,
recursive values with compiler boxing, recursion through non-generic Vec, `while` with `decreases`,
`for (k, v) in HashMap<String, V>` (read-only), `inout` and disjoint field borrows,
borrowed slices/structs with `from(...)` provenance (R-6g9-1..8), mutable place bindings,
borrowed Option/Result payloads, buffer growth/copy/search builtins, modules/effects/extern/IO,
static string literals, stack promotion of fixed `alloc`, 12 std helpers (no sort or binary search).

Check [language gaps](L3_RESTRUCTURE_SPEC.md#751-language-gap-list) against SPEC before queueing.
Older observations may already be resolved (collection fields, Vec return, inout expressions).

## 3. Excluded

| Feature | Reason |
|---|---|
| `unsafe`, macros, implicit conversions, operator overloading | User decision; break proofs or single interpretation |
| Explicit `Box<T>` | Recursive boxing is already the single way; revisit only if a non-recursive heap need appears |
| Shadowing | Kept forbidden; a new name or `mut` reassignment is the single way |
| Escaping closures, `dyn` traits, `async fn`/`await` | Deferred, not ruled out: need long-lived capture and suspension models. The readiness API stays |

## 4. Bundle order

The order follows what hand Rust in the repo already uses: JSON (`usize`, `const`, tuple errors, `impl`,
slice `for`) at bench/l3/json/hand/hand_json.rs, and M12 (`Vec<u16>`, `Vec<(Text, Value)>`, iterators,
mutable closures) at bench/l3/budget/m12_test/hand_life.rs. U's key order is `&[u16]` code-unit order
(bench/l3/budget/p01_keys/hand_keys.rs).

| # | Bundle | Features | Joins | Split risk |
|---|---|---|---|---|
| P1 | Small ints | width descriptor in one place; explicit casts (widening = equality, narrowing = checked or proven range); scalar `u8`/`u16` on Rust and LLVM | U | medium |
| P2 | UTF-16 buffers | owned `[u16]` with growth/copy; `ref [u16]`; key compare/hash with lone-surrogate tests | U, LB4 | medium |
| P3 | Index and other widths | `u32`/`i32`/`usize`/`isize`; `u64`/`i8`/`i16` | U, ABI | medium |
| P4 | Loops | half-open ranges and numeric `for` (bound evaluated once, measure generated); slice/Vec `for` with borrowed element binder | R03, R10, V | low |
| P5 | Loop control | `break`/`continue`; labels on nested loops (invariant, decreases, drop and borrow write-back on every exit edge) | G-B4-Q1 CFG work | medium |
| P6 | Tuples | value tuples with projection and destructuring; owned payloads incl. `Vec<(Text, Value)>` | V, ABI | medium |
| P7 | Constants and literals | `const` with a closed evaluator; `[T; N]` and array literals (scalar elements first); `char` plus char/byte literals | U, SX, SR | low |
| P8 | Patterns | `if let`/`let else`; `while let`; slice prefix/rest patterns (lowered to `match`) | R03, V | medium |
| P9 | Expressions and calls | P9a: type aliases done (2026-11-26, R-6v-1); value `if` done (P9a-3, 2026-11-26, R-6w-1); value `match` done on `Option`/`Result`/enum patterns (P9a-5, 2026-11-26, R-6w-5); `_` arms, literal and nested variant patterns done for statement and value `match` (P9a-6 part 1, 2026-11-26, R-6u-6, R-6u-7); integer/`bool` literal top arms (`match slot { 0 => .., _ => .. }`) as one `else if` chain done (P9a-6 row VP, 2026-11-26, R-6u-8); value-match tuple/slice arms and literal arms on an `i64`/`bool` call result done (P9a-6c, 2026-11-26, R-6w-5, R-6u-8); owned/borrowed and accessor scrutinees (extended enums, `Result<_, String>`, `map_get`/`vec_get`/`map_take` calls) done with the statement form's ownership (P9a-6 remaining, 2026-11-27, R-6w-6, R-6w-7); a type-parameter payload as the result type and `map_get_mut`/`vec_at_mut` scrutinees done (P9a-8, 2026-11-27, R-6w-2, R-6w-6); match patterns in `if let`/`let else`/`while let`, top-level or-patterns, match guards, payload `@` bindings, `Ok(_)` on a unit result and one code for a foreign payload constructor done (P9a-7, 2026-11-27, R-6u-9..12); payload or-patterns (`Err(A | B)`), one type per or-pattern name, arm-local renaming of owned binders and the slice irrefutable rule done (P9a-8, 2026-11-27, R-6u-9, R-6u-10, R-6u-12); source-form printing, shared wildcard bodies and the rest remain (see P9a-8 remaining). P9b-1: `impl` blocks and methods done on non-generic structs and enums of single-file programs (2026-11-26, R-6x-1..4: read/inout/take receivers, associated functions, dot calls on typed places, contracts); P9b-2: `pub` methods and impl blocks in programs with modules (`crate::m::Name::f`, dot calls on imported types, privacy), receivers of known static type that are not places (call results, chains `C::new(k).get()`, literals, array elements, match binders), `Self` in impl blocks and `Name::f` in messages done (2026-11-26, R-6x-1, R-6x-3, R-6x-5); P9b-3: generic impl blocks `impl<T> Name<T>` and generic methods (specialized and proved per application, `impl <type stem>` per application), receivers from value-match, nested and tuple binders, destructuring lets, `vec_get::<T>`, generic fields and generic calls, and `crate::m::Name::<A>::f(..)` done (2026-11-26, R-6x-1, R-6x-3..5); method host export and the diagnostics items are P9b-4 | R03, V | low |
| P10 | B leftovers | last read inside a statement; whole-array place on LLVM; owned-field move out, `replace`/`swap`. P10 (2026-11-27): a copied-scalar store's operands are a liveness point before its write (G-B4-Q1, R-6g9-4); LLVM whole-array place bindings of a local or a buffer field (G-B5-R10, R-6g9-5); `return move d.f;` from an owned root and partial-move emission `d.f` for owned roots (G-B2-L1, R-6e-16); `replace`/`swap` on locals, fields and `inout` parameters (L-gaps 5, R-6g9-12); P6-8 remains (see P10 remaining) | G-B4-Q1, G-B5-R10, G-B2-L1 | medium |
| P11 | Owned wrappers | `Option<owned>`, `Result<owned, E>` (types, proofs, layout, drop/move); recursive HashMap; limited generic recursion | V | high |
| P12 | Host boundary | owned collections and typed state across the Rust host; LLVM allocator/ownership ABI design, then implementation per type family. Bundle plan: pruv-internal/notes/docs/P12_HOST_SPEC.md. Done: P12a (Rust narrow ints and `[u16]`, R-6p-6), P12b (Rust module tuples, consts, aliases, R-6p-7), P12c (Rust owned `Vec<T>`, `String`, `str` and `&mut State` at a host entry, R-6p-8), P12d (LLVM narrow ints and `[u16]` at a host entry, R-6p-9), P12e (LLVM value tuples at a host entry, R-6p-10), P12f (LLVM owned-buffer ABI v1: `pruv_owned_alloc_v1`/`pruv_owned_free_v1`/`pruv_owned_check_v1`, `pruv_owned_abi_version`, header `pruvc/pruv_owned.h`, `PruvOwned<T>` in `--rust-bindings`, R-6p-11; no user-type rejection lifted), P12g-1a (LLVM scalar `Vec<i64>`/`Vec<bool>` read/`take`/result at a root host entry on the P12f descriptor, native vector lowering, `for` over them, R-6p-12), P12g-1b (LLVM `String` read/`take`/result at a root host entry, native `u8` buffer lowering, UTF-8 check before `requires`, R-6p-13). Done: P12g-2a (`Vec<struct>`, R-6p-14); P12g-2b (state). Done: P12g-2 (owned enums, R-6p-16); Done: P12g (owned tuple components, R-6p-17); P12h (trusted integers, u16 slices, value tuples and owned result transfer, R-6p-18); Rust host text views (R-6p-19, LLVM deferred to P17b/c) | ABI, V4, D83 | high |
| P13 | Closures | non-escaping closures: immutable capture, mutable capture, move/FnOnce (`edit_object` case); LG1 G4 design: callback argument of a trusted fn (section 9). Done (2026-11-30, Rust back end, single file, SPEC 6y R-6y-1..8, design section 10): shared, mutable and move captures, `Fn`/`FnMut`/`FnOnce` parameters, FnOnce single use, borrows for the call, opaque proof model, G4 `FnMut` callback of a trusted fn. Remaining: P13-1, P13-2, P13-3 | V, B | high |
| P13-1 | Closures on LLVM | lambda lifting with an environment pointer; LLVM rejects a closure today (`codegen/unsupported_type`, R-6y-7) | llvm_pending | medium |
| P13-2 | Closure leftovers | a named `fn` with a `str` parameter passed as a trusted-fn callback was seen in the req port (REQ-PORT-3) to make the generated Rust call `f` with only `f__pruv_body` emitted (rustc E0425); P15 did not reproduce it in a single file (private, `pub`, with `ensures`, one to three `str` parameters, every flag: all emit and call the right function), and P16 (2026-11-30) did not reproduce it in the req port itself either (bench/l3/req/port/port.pruv with the `rq_copy_grok` closure literal replaced by a named `fn grok_verify(home: str, f: str, t: str) -> i64 ! io`, private and `pub`: the closure shim calls the emitted function and the product main type-checks with rustc), so this item is closed unless a new repro appears; closures in module mode; passing a closure parameter on; a closure bound by a local `let`; captures of `match`/`for` binders; facts of shared captures and of the body at the creation point (inline proof) | V | medium |
| P13-3 | Closure body parity | hand Rust writes the closure body inline; generated code calls a lifted function from the closure (one extra call, usually inlined by rustc) | shape | low |
| P14 | Traits | trait contracts and impl conformance (static dispatch only); `Eq`/`Ord` with proven laws. Done (2026-11-30, both back ends, single file, SPEC 6z R-6z-1..5, design section 11): trait declarations, `impl Trait for Type` conformance (methods, signature, weaker `requires` / stronger `ensures` proved), laws proved from the impl contracts, `T: Trait` bounds with dispatch by monomorphization, built-in `Eq`/`Ord` declarations, `dyn` rejected; SD3-7 and P2-2 stay open (they need P11 type arguments, section 11.4) | V, std | done |
| P14-2 | Trait leftovers | built-in `Eq`/`Ord` impls for `i64`/`bool` (and `str`/`[u8]`/`[u16]` after P11, P2-2/SD3-7); laws assumed in generic proofs; `inout`/`take` receivers and parameters in trait methods (`parse/trait_syntax`; generics take no `inout T` and move no `T`); `dyn` followed by a comment is not `parse/dyn_trait`; a law of a trait without impls is not type-checked; traits in module mode; `Eq` supertrait for `Ord`; diagnostics name the internal stub (`pruv_trait_Ord__cmp`, a generic's `\x01fn:..` type name, `pruv_trait_..` in contract-call and precondition messages) instead of `Ord::cmp`; a user type named `PruvSelf` is `type/type_parameter`; one type implementing two traits with a method of one name is `type/dup_method` | V | medium |
| P14-3 | Trait impl parity | generated Rust prints impl methods as inherent methods (`impl Key { pub fn cmp }`) where hand Rust writes `impl Ord for Key` | shape | low |
| P15 | Iterators | slice/range iterators with `next`; `enumerate`/`zip`/`rev`; `map`/`filter`/`collect` (fused loops, allocation only in `collect`). Done (2026-11-30, both back ends, SPEC R-6q-4, design section 12): `for` over `P.iter()`, `P.iter().rev()`, `P.iter().enumerate()` and `P.iter().zip(Q.iter())` (slices, views, fixed arrays and scalar `Vec`s, labels, `break`/`continue`), one hidden counter in the proof, generated Rust is the hand chain without indexing. Remaining: P15-2 | V, U | done |
| P15-2 | Iterator leftovers | `map`/`filter`/`collect` as fused loops (closure body inlined into the loop, allocation only in `collect`); `any`/`all`/`position`/`find`/`take_while` (P5-3); `loop { .. }` and `break` with a value (P5-1); two adapters (`.enumerate().rev()`, `.zip(..).enumerate()`) and `zip` of a range; `chars()` and `encode_utf16()` (SD2-1, SD3-10, with P7-5 `char`); explicit `next()`; owned-component and non-scalar `Vec` elements (P4-2, P6-5, with P16) | V, U | high |
| P16 | Mutable traversal and collections | `iter_mut`/`split_at_mut`; `clone_from`/`retain`/`drain`; map `entry`. Done (2026-11-30, both back ends, SPEC R-6q-5, design section 13): `for x in P.iter_mut()`, `.iter_mut().rev()`, `.iter_mut().enumerate()` and `.iter_mut().zip(Q.iter())` over mutable slices, fixed arrays and their field paths (scalar elements), `*x` reads and `*x = e` stores rewritten to the element place, every other mention of `P` in the body rejected (`parse/iter_mut_alias`), stores keep their range obligations; generated Rust is the hand `iter_mut` chain with `*x` and no index. Remaining: P16-2 | B, C, V, P31 | done |
| P16-2 | Mutable traversal leftovers | `split_at_mut` (two disjoint mutable views); `retain`/`drain` on `Vec` (design 13.4); map `entry` (13.5); `clone_from` (no hand use, 13.6); `iter_mut` over a `Vec` (needs `v[i] = e` on `Vec`) and over non-scalar elements (P4-2, P6-5); closures in an `iter_mut` body; `*x` inside a loop invariant (invariants are outside the rewrite and may name `P`; `*x` there is not accepted); moves out of owned tuple components (P6-9) | B, C, V | high |
| P17 | Text | integer parse/format; typed formatting builder (no macros). Done (2026-11-30, section 14): `str_parse_i64`, `string_push_int`, `string_push_int_pad` on the Rust backend with a parse model exact up to 19 digits after the sign (longer: range of the `Some` value only) and length/prefix/digit-class facts (SPEC R-6e-28). Remaining: P17-1, P17-2 | P27 | medium |
| P17-1 | Text on LLVM | LLVM lowering of the three P17 functions (digit loop into the native `u8` buffer, parse loop over the view); `str_parse_i64` done (SD-LANG-5, R-6e-28b), the two builders are still `codegen/unsupported_type` | P17 | medium |
| P17-2 | Text, remaining forms | width-specific parse (`Option<u8>` etc., after P11), parse from `[u8]`, radix 16 parse and format, a `[u8]` buffer writer, digit values in the format proof; port of opencode `format_iso`/`format_ext` (SD2-5) in bench | P17, P11 | medium |
| P18a | f64 (exact FP) | FP64 sort (RNE, NaN kept), literals, IEEE compare, classify (`is_nan`/`is_finite`), selection (if, clamp, `min`/`max` encoded as ite), arithmetic with constant coefficients, explicit casts with range obligations (`i64(f)`: finite and in [-2^63, 2^63), truncate toward zero); no overflow obligation on f64 arithmetic; NaN payload and sign bit unobservable (no `to_bits`/`copysign`/`is_sign_negative`); Rust/LLVM codegen with no fast-math and no FMA contraction; f64 parse/format. Done (2026-11-30, Rust backend, single file, SPEC 6z1 R-6z1-1..5, design section 15): `f64` locals, parameters and results of untrusted fns, literals, IEEE compare, `f64_is_nan`/`f64_is_finite`/`f64_is_infinite`, `f64_min`/`f64_max`/`f64_clamp`, `f64_abs`/`f64_fract`, constant-coefficient arithmetic, `f64(i)` and `i64(f)` with the range obligation; a contract whose proof exhausts the 20M budget on two-variable f64 arithmetic fails with `verify/verify_unknown` and the P18b hint. Remaining: P18a-1, P18a-2 | V, P27, ABI | high |
| P18a-1 | f64 on LLVM | `double` lowering with plain IEEE ops, `fcmp`, `select`, `fptosi`/`sitofp` (15.7); today `codegen/unsupported_type` | llvm_pending | medium |
| P18a-2 | f64, remaining forms | done (R-6z1-4 round trip, R-6z1-6..8, section 16): f64 in fields, enums, `Option`, tuples, `Vec`, user generic types, type arguments; `==` on a type holding f64 is `type/eq_type`, f64 keys `type/f64_key`; f64 in trusted, foreign and host-entry signatures and host records; `str_parse_f64`, `string_push_f64`; `i64(f64(m)) == m` for an i64 variable or literal with `\|m\| <= 2^53`; Pruv form of req `turns_of` tools decision (G6, 16.6). Rust back end only. Leftovers done in P18a-3 (16.8, 16.9) | P18a, P12, P17 | medium |
| P18a-3 | f64, P18a-2 leftovers | done (R-6z1-6, R-6z1-7, 16.9): `Option<f64>` fields of trusted host records (R-6d-4); `[f64]` and `[f64; N]` arrays (read, index, `len`, `for`, P15 iterators, `inout` element write; proof `Elem::Abs` over FP64; `arr_sort`/`arr_binary_search`/`sorted` stay `type/sort_elem`, whole-array `==` `type/eq_type` for `[f64]` and `type/fixed_array_operation` for `[f64; N]`); `map_updated` on a value holding f64 is `type/eq_type`; audit-leftover tests. Parse value and Display digits stay unspecified (measured cost, 16.9). Rust back end only. Left as P18a-4: see 16.10 | P18a-2 | medium |
| P18b | f64 range contracts | done (2026-11-30, Rust back end, SPEC R-6z1-9, R-6z1-10, design section 18): front-end facts from rounding monotonicity (NaN propagation, finite results for bounded operands, order and sign of `+ - * /`, pairwise monotone facts over a shared operand, midpoint, `f64(i)` finite/sign/order) checked in an abstract attempt (rlimit 4M) before the unchanged exact query; lerp lower bound proved, upper bound false (counterexample); `i64(f64(e))` round trip for any i64 expression. Left in P18b-1 (18.10) | P18a | high |
| P18b-1 | f64, P18b leftovers | f64 sums of i64 values in a loop (exact-integer FP domain); see 18.10 | P18b | medium |
| P19 | Search and sort | `lower_bound`/`binary_search` with a sorted precondition; sort proven sorted and a permutation (one algorithm and type first, then `Ord` generic). Done (2026-11-30, Rust back end, SPEC R-6z2-1..3, design section 17): contract-only `sorted(a)` on `[i64]`/`[u8]`/`[u16]`; `arr_binary_search(a, x) -> Result<i64, i64>` with `sorted(a)` at the call, Ok/Err facts, Rust `binary_search`; `arr_sort(inout a)` proven sorted and a permutation (inverse index witnesses), Rust `sort_unstable`; f64 elements `type/sort_elem`; remaining in P19-1 and P19-2 | G8, std | high |
| P19-1 | Search and sort on LLVM | LLVM lowering of `sorted` (runtime check), `arr_binary_search` and `arr_sort`; today `codegen/unsupported_type` (R-6z2-3) | P19, llvm_pending | medium |
| P19-2 | Search and sort, remaining forms | `partition_point` with a predicate closure; `sort_by_key`/`sort_by` with a P13 closure (key and comparator typing, wrong-typed closure reject); `dedup`; `Vec<T>` and the other integer widths; an `Ord` generic form; a user-visible permutation predicate (design 17.5); audit follow-ups: tests for `[u16]` values above 255 in search and sort, duplicate counts after a sort, `sorted(old(a))`, `arr_sort` on a struct field and as a subexpression, and the unreached narrowed-layout branch of the search codegen (storage pins these arrays to i64) | P19, P13 | medium |

`i128`/`u128` are not scheduled until a Lair path needs them.

## 5. Risks

- **Integer widths are not just storage.** The proof model mixes Int arrays with 64-bit BV operations
  (pruvc-rs/crates/pruv-proof/src/model.rs, symbolic.rs). Bounds, signed shifts, contract arithmetic,
  and counterexample output must change together. Default to Int plus per-type range facts; use BV only for bit and
  wrapping operations, and measure proof time after P1.
- **`usize` is target dependent.** Keep the current `len` meaning and the `2^40` cap (TIDY_SPEC §4.2-3);
  state the 32/64-bit rule explicitly.
- **f64 in z3 is unmeasured.** No FP model exists. Modelling IEEE values as reals or silently excluding NaN is not allowed.
  Spike result (2026-11-25, z3 5.3.3, FP(11,53) RNE, rlimit 20M): clamp, compare, min/max, classify and constant-coefficient
  arithmetic prove in 0.4-470 ms; true contracts over variable-by-variable arithmetic and mixed Int/FP queries return unknown
  (over 60 s with no rlimit under default, qffp and bit-blast). FP queries cost 100-1000x integer ones. P18 is split into P18a
  (exact FP, those cheap forms) and P18b (redesign of range contracts).
- **Tuples, closures and iterators create new borrow provenance.** Borrow analysis is tied to names, branches, and the loop graph
  (pruvc-rs/crates/pruv-core/src/borrowed.rs). P5 should leave one core CFG that the later bundles reuse.
- **JSON objects stay `Vec` in V.** Hand Rust relies on order, duplicate keys and last-match updates;
  recursive HashMap support (P11) does not change that representation choice.

## 6. Measuring the plan

Record wall time per bundle and per feature under `~/Projects/pruv-internal/notes/<bundle>/`. After three bundles, compare against
the B-bundle average (about 80 minutes per feature) and adjust bundle size.

## 7. Open rows carried in

- PF-1: `check_bundle` rs path checks less than the old py path; bring it to parity (tidy).
- PF-2: closed in PF-2/PF-3: `bridge/node/regen.py` and `.github/workflows/node-bridge.yml` use pruvc-rs only (no pruvc/, no z3-solver). `gen/` was stale since the 2026-11-19 codegen changes and is regenerated; `test.mjs` output is identical before and after. `bench/l0/image_shrink.pruv` renames its helpers `u16`/`u32` (now reserved type names) to `read_u16`/`read_u32`.
- PF-3: closed in PF-2/PF-3: `tests/diff_compilers.py --input` saves a source that declares `mod x;` as a project (whole directory), so `--replay` finds its sibling modules; `tests/check_input_replay.py` (m3_all stage `input_replay`) captures, corrupts and replays examples/g4_geometry/root.pruv. It fails on the old lone-input.pruv save and on a saved case without geo.pruv.
- B8-1: closed in P8a: `type/foreign_borrow` for a value borrowed and moved in one `match`, `if let` or `let else` target (tests/must_reject/p8_borrow_target_{match,if,let}); `while let` joined in P8b (tests/must_reject/p8_borrow_target_while).
- B8-2: closed in P10: B8's verify/llvmgen/proof changes were audited with P10 (no required finding). The P10 audit found one: an LLVM whole-local-array place alias let a last-use move take the place's buffer; the alias now turns off last-use moves like a `ref` local (tests/spec/p10_place_array.pruv `m`).
- P10 remaining: `replace`/`swap` closed in L-gaps 5 (R-6g9-12); an array element place `v[i]` closed in L-gaps 8 (P10-M1: `v.swap(i, j)`, `mem::replace(unsafe { v.get_unchecked_mut(i) }, x)` verified); a `Vec<i64>` / `Vec<bool>` element place closed in L-gaps 14 (same hand forms; other `Vec<T>` elements stay `type/inout_argument`); P6-8 (per-type struct ownership); P6-11 (`move t.1` behind an `inout` tuple still lowers to `mem::take`; owned roots now use a partial move). Partial-move emission covers locals and `take` parameters; a field move behind an `inout` root keeps `mem::take` (the hand form there is `mem::replace` with the restored value, which needs the restore folded into the move). A field store while a view of a sibling field is live is still `type/borrow_conflict` (root masks are per name, not per path).
- P1-1: the type table is built twice when pub/host/foreign functions exist; build it once (tidy).
- P1-2: the LLVM harness accepts a function in proof mode if it has a single `nuw`; check every elided-check site.
- P1-3: closed in P3 (an unsigned index and any-width `decreases` measure, R-6p-5).
- P2-1: `[u8]` <-> `[u16]` transcoding (UTF-8 <-> UTF-16) is not built in; add it as builtins when a workload needs it.
- P2-2: built-in slice order and hash for `[u16]` (hand Rust `a.cmp(b)` / `Hash for [u16]`) and `[u16]` map keys; today they are Pruv loops over `ref [u16]` (P11/P14). P14 (2026-11-30) did not close it: `[u16]` cannot be a type argument, so a built-in `Ord for [u16]` waits for P11 (section 11.4).
- P2-3: `Vec<u16>`, `Option<[u16]>` and other `u16` type arguments stay rejected (P11).
- P2-4: `[u16]` in pub/extern/foreign signatures stays rejected (P12). Done: P12a (2026-11-29, R-6p-6): a borrowed `[u16]` in a `pub` signature runs on the Rust backend as `&[u16]`; trusted rust fn signatures and the LLVM host boundary keep `small_int_unsupported` (LLVM family (a) bundle, pruv-internal/notes/docs/P12_HOST_SPEC.md). Done: P12d (2026-11-29, R-6p-9): a read `[u16]` at an LLVM host entry is `const uint16_t *` plus an `int64_t` length (binding `&[u16]`) and an owned `[u16]` result uses the array return rule (`Vec<u16>`); `take`/`inout` `[u16]` and `[u16]` struct fields keep `small_int_unsupported`. P12h adds trusted read parameters (R-6p-18).
- P2-5: `find` (memchr) on `[u16]` stays rejected (`type_mismatch`); add a u16 search when a workload needs it.
- P2-6: closed in P3 (runtime p2_r_u16_paths, p2_r_u16_fill_oor, p2_r_u16_push_oor, p2_r_u16_field_oor on both backends).
- P2-7: closed in P3: neither showed in compile time (within run-to-run noise); the `[i64]` store proof no longer builds the string and the LLVM `[u16]` scan runs only when no cheaper check already needs DECLS_U8.
- P3-1: arrays of the P3 widths (`[u32]`, `[i32]`, `[usize]`, `[isize]`, `[u64]`, `[i8]`, `[i16]`) stay rejected (`small_int_unsupported`); add them through the element table when a workload needs one.
- P3-2: unary `-`, `!`, bitwise operators and shifts on non-`i64` widths stay `small_int_op`; add with a BV model per width (and wrapping ops) when a workload needs them.
- P3-3: a proven array store with a non-`i64` index converts it through `i64` before `get_unchecked_mut`; emit `as usize` directly (Rust shape only, no extra check).
- P3-4: `Vec`, `str` and hash map indexes, and signed non-`i64` array indexes, still need `i64`; the range-bound part is closed in P4 (`for i in a..b` takes any P3 width, R-6q-1).
- P3-5: non-`i64` widths at the host boundary (pub/extern/foreign signatures) stay P12. Done: P12a (2026-11-29, R-6p-6): every P3 width in a `pub` signature runs on the Rust backend with its Rust type and no range check; trusted rust fn signatures and the LLVM host boundary keep `small_int_unsupported` (pruv-internal/notes/docs/P12_HOST_SPEC.md). Done: P12d (2026-11-29, R-6p-9), LLVM part: every fixed-width integer is a C integer of its width in LLVM host parameters, results and public struct fields (SysV `zeroext`/`signext` on 8/16-bit values, none on WinX64), also in `--rust-bindings`; P12h adds trusted scalar parameters and results (R-6p-18).
- P3-6: a `u64` index above i64 max prints a negative value in the out-of-bounds message, and the overlap `uadd` declaration filter path has no test (P3 audit recommendations).
- P4-1: closed in P15 for `.iter()`, `.enumerate()`, `.zip(Q.iter())` and `.rev()` on slices and Vecs (R-6q-4); `map`, `filter` and longer chains stay `parse/for_iterable` (P15-2).
- P4-2: `for x in v` over `Vec<T>` with a non-scalar `T` (`Vec<str>`, `Vec<Vec<T>>`, structs) is rejected (`type/for_iterable`); the borrowed binder of an owned element joins P15-2/P16. P16 (2026-11-30) added mutable slots over scalar elements only (R-6q-5); a borrowed or mutable binder of a non-scalar element is P16-2.
- P4-3: inclusive ranges `a..=b` are rejected (`parse/for_iterable`); add them with an end-at-max rule when a workload needs one.
- P4-4: the binder of `for x in a` over `[u8]`/`[u16]` is `i64` (the type of an index read today), so the Rust loop is `for &x in a.iter() { let x = x as i64; ... }`; hand Rust keeps `x: u8`. Same machine code after the widen; change it when element reads keep their width.
- P4-5: `for x in v` over `Vec<T>` is Rust only until LLVM has `Vec` (`codegen/unsupported_type`, P12). Done for `Vec<i64>`/`Vec<bool>`: P12g-1a (2026-11-29, [R-6p-12](../SPEC.md)) lowers them to native vectors on LLVM and runs the loop there ([p4_rt_for_vec](../tests/runtime/p4_rt_for_vec.pruv) on both backends); loops over other element types stay Rust only (P4-2 `type/for_iterable` for non-scalar binders); `Vec<struct>` at a host entry is P12g-2, a separate question from the loop.
- P4-6: closed in P5 (`break`/`continue` in `for`, R-6r-1; Rust emits native jumps in the native `for`, so the hidden counter and bound stay unread).
- P4-7: an outer loop's `index(x)` is not in scope in an inner loop's invariant; state the outer position through the outer counter or a local copy.
- P4-8: an invariant ending in an uppercase name before `{` parses as a struct literal; parenthesize it until the invariant is parsed without struct literals.
- P4-9: `for x in a` over a generic `[T]` (T an integer or bool after monomorphization) is accepted but not yet stated in R-6q-2.
- P4-10: assigning the slice binder reports the `let mut` hint of an immutable local; a for-binder message is queued.
- P4-11: missing tests from the P4 audit: reverse range `a > b` at runtime, `u8` 255 / `i8` / `i64` max bounds, `Vec<u8>`/`Vec<bool>`/`Vec<u32>` runtime, nested for over the same collection, binder-assignment reject.
- P5-1: `break` with a value is `parse/break_value` and `loop { .. }` is `parse/loop_unsupported`; P15 decided to keep them out (section 12.5: a `loop` needs its own measure rule, not an iterator); carried to P15-2. Write a measured `while` with a result local.
- P5-2: a `break`/`continue` that would leave a map iteration `for (k, v) in m` or a mutable collection `Some` arm is `type/loop_jump_map`; lift it when map iteration and the `Some` arm write-back have per-edge exits.
- P5-3: `break`/`continue` work inside every R-6q-4 iterator loop; the adapters `take_while`, `position`, `find`, `any`, `all` stay `parse/for_iterable` (P15-2, section 12.5).
- P6-1: closed in P8a: tuple patterns in `match` arms, `Some((a, b))`, `E::V((a, b))` and a top-level `(a, b)` arm (R-6u-1); `parse/tuple_match_pattern` is retired.
- P6-2: tuple types in programs with `pub` or `mod` items were `parse/tuple_module` until P12b (the synthetic tuple structs had no module identity); tuples at the pub/extern/foreign boundary join P12. Done (Rust part): P12b (2026-11-29, [R-6p-7](../SPEC.md)): tuples are allowed in module programs, one synthetic struct per resolved component identity, native Rust tuples at a Rust host entry; the LLVM host boundary is `codegen/tuple_host_unsupported` until P12e. P12c (2026-11-29, [R-6p-8](../SPEC.md)) adds the owned part on Rust: `Vec<T>` (T `i64`, `bool` or an eligible public struct), `String` and `str` read/`take`/result and a first `inout` state; vectors of tuples and nested vectors stay rejected at the host entry. Done (LLVM value part): P12e (2026-11-29, [R-6p-10](../SPEC.md)): a value tuple (components `i64`, `bool`, fixed-width integers, eligible public structs, value tuples) is a host parameter (`const int64_t *`), result (`void` plus a last `int64_t *out`) or public struct field on LLVM, in the word serialization in component order, also in `--rust-bindings` (native Rust tuples); a `bool` word of a tuple other than 0/1 stops with exit 101 before the body. Owned components outside R-6p-17 keep `codegen/tuple_llvm_owned`; `char`, enum, `Option` and `Result` components keep `codegen/tuple_host_unsupported` (fixed arrays stay `type/fixed_array_position`); trusted value tuples follow R-6p-18.
- P6-3: tuples with a `String` (or another owned collection LLVM cannot store as a struct field) on LLVM are `codegen/tuple_llvm_owned` (P12); array, `Vec<i64>` and `Vec<bool>` components run on LLVM like struct fields.
- P6-4: tuple structs `struct P(A, B);` are `parse/tuple_struct`; add them when a workload needs one.
- P6-5: `for x in v` (and `v.iter()`) over `Vec<(A, B)>` with owned components stays `type/for_iterable`: P15 iterates scalar elements only; the borrowed binder is P15-2/P16 (same as P4-2). Not closed by P16 (scalar slots only, R-6q-5); carried to P16-2.
- P6-6: tuple types inside generic declarations are `parse/tuple_generic`; `str` components cannot be moved out (not a field-movable type), use `String`.
- P6-7: a projection move of a buffer component `let k = move t.0;` (t.0: String) emits `::std::mem::take(&mut t.0)` (the existing field-move shape) where hand Rust writes `let k = t.0;` (a tuple-typed component and destructuring temps use the partial move); a struct literal component prints with extra parentheses `((S { .. }), 4)`; counterexamples show the internal tuple struct name.
- P6-8: destructuring decides moves by the component spelling: a named struct with an owned field is read through a clone (needs `! alloc`, and the fold back to `let (a, b) = t;` is lost), and a user type named `String`/`Vec` counts as owned; move them by name once struct ownership is tracked per type. Not done in P8a (2 h cap); P8b kept to slice patterns and `while let`, so this row is carried to P10b (the move bundle).
- P6-9: components outside the field-move set cannot be moved out by destructuring: `Vec<String>`, `str` and array-holding tuples (`([i64], i64)`) are `type/foreign_move`, and such tuples as `Vec` elements are `type/foreign_owned_type`; not changed by P15 (no iterator needs a move out), carried to P16 with the owned-collection widening. P16 (2026-11-30) did not widen owned collections (no `drain`/`retain` landed, section 13.7); carried to P16-2.
- P6-10: a view origin path `from(t.0)` is `parse/syntax` (only named fields); `t.0x1` and `t.1_` give `parse/syntax` and `parse/bad_int` instead of `parse/tuple_index`; a component-count mismatch against a known tuple type reports `type/tuple_needs_type`; `for x in v` over `Vec<(i64, bool)>` is `type/for_iterable` (only integer and bool elements iterate).
- P6-11: `move t.1` of a tuple component behind an `inout` tuple parameter still lowers to `std::mem::take`, so generated Rust fails rustc (E0277) when the component type has no `Default` (e.g. a user enum or struct); a local tuple uses a partial move. Hand Rust would use `std::mem::replace` with the reassigned value; queued for the move-lowering bundle.
- P8a-1: a tuple pattern in a match arm binds only integer, `bool` and `char` components (`type/tuple_pattern_owned`); owned components go through a destructuring `let` (R-6s-3). Lift with P6-8's per-type ownership.
- P8a-2: `if let`/`let else` on a borrowed (non-Copy) enum or collection target, on a mutable collection target (`map_get_mut`, `vec_at_mut`) and on `str`/view-error arms print a full `match` in Rust (the match_ext/match_map paths), and tuple patterns on view or string-error arms print the binder plus component `let`s; same behaviour, not the hand-Rust shape.
- P8a-3: `else if let` prints as `else { if let .. }` in Rust (rustfmt-equivalent, one extra block).
- P8a-4: the checker clones the `if let`/`let else` else block into each complement arm (one copy per missing variant of a user enum); the continuation after `let else` is held once. A chain of `else if let` copies grows exponentially in the LLVM IR and the proof (audit: an 8-variant enum chained 5/6/7 deep gives 2.4 MB / 17 MB / 123 MB of IR, depth 7 verifies in 38 s); the Rust output stays the source form. Share the else block (one arm with a wildcard) before deep chains are common.
- P8a-5: the design's per-binder borrow provenance for tuple components (borrowed.rs `build` beyond the first binder) is not needed while components are scalars (P8a-1); revisit with P8a-1.
- P8b-1: a slice `match` prints in Rust as the checker's chain of `len(..)` tests with element `let`s and a `subview` rest, not the source slice pattern (same behaviour; the bounds checks are elided by proof).
- P8b-2: a slice pattern target must be an array place (`[i64]`, `[u8]`, `[u16]`, `[bool]` or a view of one); a call result needs a `let` first and `Vec<T>` targets are not accepted (`type/match_type`).
- P8b-3: slice patterns only appear as top-level `match` arms: not in `if let`/`let else`/`while let`, not nested in a constructor or tuple pattern, and with no suffix or middle rest (`[.., x]`, `[a, .., z]` are `parse/slice_pattern_rest`).
- P8b-4: `while let` prints the source form in Rust except in cost mode and on the full-`match` paths of P8a-2 (borrowed or mutable collection targets, `str`/view-error arms), where it prints `while true { match e { P => { .. } _ => break } }`. In cost mode the iteration unit is charged at the top of the pattern arm (a one-pass `while true { break; }`), not on the loop line, so a failed head costs no iteration in either backend (tests/runtime/p8_rt_while_let_cost.pruv).
- P8b-5: a `while let` pattern that matches every value (the only variant of an enum) is `type/irrefutable_pattern`, where Rust accepts it with a warning as an endless loop.
- P8a-6: `let crate::m::E::A(x) = e else { .. }` is rejected by the lexer (`crate` after `let` stays a reserved name,
  lexer.rs `g4_token`, mirrored from vparser.py), and so is `if let crate::..`; `match` arms accept the path. Open until
  the lexer rule and its Python mirror are changed together.
- P8a-7: a payload pattern with more binders than the variant has fields under `Some`/`Ok`/`Err` (`Some(a, b)`) is
  `parse/syntax` ("expected ')'") rather than `type/match_arity`; this predates P8 (same on main) and stays open.
- P7-1 A: done (2026-11-26). `[T; N]` is a local value (`let` annotation only) with scalar integer, `char` or `bool` elements, the literals `[a, b, c]` / `[x; N]` and indexing (R-6t-4). Rust emits `[T; N]` by value and `get_unchecked` for proven indexes (no widening of narrow reads); LLVM a `[N x E]` stack slot (bool `i8`, char `i32`, `memcpy` copies, the right side of a self-assignment fully evaluated first); the proof models an SMT array with the constant length `N`, so constant indexes drop their bounds checks. 64 KiB per array (`type/fixed_array_length`), `N = 0` allowed. Owned elements are `type/fixed_array_element`, whole-array `==` `type/fixed_array_operation`. A zero-length literal is `[x; 0]`: `[]` stays the static empty view, so `let e: [i32; 0] = []` is `type/type_mismatch`.
- P7-1 B: done (2026-11-26). Step 1 done (2026-11-26): `[T; N]` parameters and results by value, `inout a: [T; N]` (element range kept across the call, `old(a)`/`old(a)[i]`), the call-duration lend of a `[T; N]` as a read-only `[T]` (`[i64]`, `[u8]`, `[u16]`, `[bool]`) to a Pruv function's plain parameter (not `take`, `inout`, extern, a `from` function or a call in a contract: `type/fixed_array_operation`), and `type/fixed_array_position` for a fixed array in a `pub`/host entry/extern signature (legacy mode keeps such functions internal). Rust passes `[T; N]` by value and lends `&a[..]`; LLVM passes pointers (fresh caller copy, caller slot for `inout`, caller storage for the result) and lends the slot with the constant length. Step 2a done (2026-11-26): `[T; N]` fields of non-generic structs (by value; Rust a `[T; N]` field, LLVM `[N x E]` inline; proof through the `Buf(len, arr)` field encoding with `len == N` and the element range; field-path reads/writes, `inout` and nested struct paths, `old(s).f[i]`; the host-signature check looks through fields). Step 2b done (2026-11-26): `for x in a` over a `[T; N]` local, parameter or field (R-6q-2; mutating `a` in the body is `type/recursive_borrow`, a literal iterable `parse/for_iterable`). Step 2c done (2026-11-26): fixed-array literals `[a, b]` / `[x; N]` in requires, ensures, assert, invariant, decreases and quantifiers (Rust an `[i128; N]` contract array, LLVM the elements in contract form with a select on the index; the index must be proven in range, `contract_domain` in requires). Step 2d done (2026-11-26): `let d = inout if c { a } else { a }` and a choice between fixed fields of one struct on LLVM (it was an internal error), passing a place binding on as `inout d`, the lend to generic `[T]` functions, and the codes for `copy(a)` (`type/type_mismatch`), `move a` (`type/foreign_move`) and `par` arguments (`type/parallel_argument`); the extra LLVM copies are P7-7. Step 2e done (2026-11-26): slice patterns on a `[T; N]` place (prefix patterns of length `N`, or at most `N` with an unnamed `..`; other lengths and later arms `type/match_arms`, a named rest `type/fixed_array_operation`). Audit fixes (2026-11-26): `inout s.f` passes the field's storage on LLVM (it passed a copy), contracts read `s.f[i]`/`len(s.f)` on both backends, `==` on a struct holding a `[T; N]` field is `type/eq_type` (the proof compared array cells past `N`), and a struct field name is an identifier again. Step 3 done (2026-11-26): `==` in a contract on a type parameter instantiated (directly or through a chain of generic calls) with a type holding a `[T; N]` is `type/eq_type` (it compared array cells past `N` in the proof); `[T; N]` fields in variants of a non-generic enum (Rust a `[T; N]` variant field, LLVM `[N x E]` in the payload, `match` binders are read-only copies with length `N`, `==` on such an enum `type/eq_type`, the `pub` signature check looks through variant fields); the proof tests for negative and `u64 > i64::MAX` indexes, zero-length reads and writes, overflow in length expressions and literals in invariants/quantifiers are in `tests/must_reject/p7_fixed_*`. What stays rejected moved to P7-8.
- P7-8: `[T; N]` as a field of a generic struct or enum, a tuple component, a type argument (`Vec<[i64; 2]>`, `Option<[i64; 2]>`) and nested `[[T; M]; N]` are `type/fixed_array_position`, and a named rest `rest @ ..` in a slice pattern on a fixed array is `type/fixed_array_operation`. Hand Rust allows all of them. Each needs its own proof encoding (a generic field holds `Buf(len, arr)` only after instantiation; a nested array needs an array of arrays with per-row length facts) and LLVM layout work, so they are queued here instead of P7-1. A non-generic struct or enum holding a `[T; N]` field is already a valid type argument.
- P9a: type aliases done (2026-11-26). `[pub] type Name<P..> = T;` is transparent: the parser expands every use with the arguments in place (forward uses and alias chains allowed), so the checker, the proof and both backends see only `T` (R-6v-1). Cycles, also through growing arguments, are `type/alias_cycle`; a name shared with a struct/enum or another alias `type/dup_type`; a wrong argument count `type/type_arity`. Value `if`/`match` did not fit the 2-hour cap and moved to P9a-3; methods are P9b.
- P9b-1: methods done (2026-11-26, R-6x-1..4). The parser turns each `impl Name { fn f .. }` function into the free function `Name__f` whose receiver is the parameter `self` of type `Name` in the mode written (`self` read, `inout self`, `take self`), and `Name::f(..)` into a call of it; a dot call `x.m(..)` stays a reserved `@method|m` call until `methods::resolve`, the first pass of the checker, which reads the receiver's declared type and rewrites it to `Name__m(x | inout x | move x, ..)`. Every later rule (modes, moves, aliasing, contracts, proof, LLVM) is the free-function rule. The Rust backend and the LLVM backend's Rust bindings run `impl_shape` on the finished text (after the inline policy, so inlining decisions are those of the free functions): `Name__*` items move into `impl Name { .. }` blocks with `self` / `&self` / `&mut self` receivers, calls with a receiver print as `x.m(..)` and other uses as `Name::f`.
- P9b-2: done (2026-11-26). `pub fn` in impl blocks; impl blocks next to their type in any module; `crate::m::Name::f(..)` path calls and dot calls on values of imported types; a call of a method without `pub` from another module is `type/private_item` (R-6x-5). Receivers are typed statically before the checker: declared bindings, fields and array elements of known types, results of non-generic functions (so chains `C::new(k).get()` resolve), struct literals, variants of non-generic enums and binders of `match` arms on non-generic enums (R-6x-3); an `inout self` method on a non-place is `type/method_receiver`; a `take self` method takes a non-place as its value. `Self` inside an impl block names the owner type (types, struct literals, `Self::f(..)`; R-6x-1). Diagnostics and panic texts name a method `Name::f` (`crate::m::Name::f` with modules) on both back ends. The Rust shape prints `(*p).m()` as `p.m()` and a chain receiver without parentheses (`C::new(k).get()`). `impl_shape` has unit tests (single-file names, module stems and suffixes, receivers).
- P9b-3: done (2026-11-26). `impl<T, ..> Name<T, ..> { .. }` with the type's parameters in order (a specialized impl or a repeated parameter is `parse/impl_syntax`, a wrong count `type/impl_type`). The parser prepends the block's parameters to every function of the block (owner `fn:Name__f`), so a method is an ordinary generic function: `Name::<A>::f::<U>(..)` passes the owner's then the function's type arguments, and the method pass fills the owner's arguments of `x.f::<U>(..)` from the receiver's type. `Self` in a generic block splices `<T, ..>` (types) or `::<T, ..>` (expressions). mono gives the concrete program one `MethodItem` per specialization, owned by the type stem of the owner's application (associated functions whose application is never built keep an empty owner: printed as free functions, still named `Name::f` in messages), so `impl_shape` prints `impl <type stem> { .. }`; two specializations that land in one `impl` with one name (`with::<bool>`, `with::<i64>`) are printed under their function stems, since Rust has no overloading; panic texts use the written owner (`MethodItem.shown`): `Box2::new`. The method pass now types value-match binders (one scope per arm, the scrutinee first), nested `SubPat` and tuple-pattern binders, `Option`/`Result` payloads, generic enum payloads, destructuring lets, fields of generic structs, `Vec` elements (`v[i]` in contracts, `vec_get::<T>(v, i)` in code; a `for` over a `Vec` binds only integers and bool, so its binder never has methods) and results of generic calls at their written type arguments. Remaining untyped receivers: a value `if` / value `match` result. `crate::m::Name::<A>::f(..)` parses as a Call that the loader resolves to the method or to the variant `crate::m::Enum::<A>::V(..)` (whose type arguments it now keeps). After the audit: the type-argument count of an impl block is checked at the block header, also for an empty block (`type/impl_type`); `Self::V` patterns in a generic impl parse (the spliced `::<T>` is marked and skipped in patterns); written type arguments in the wrong place of the local path form (`Box2::count::<bool>(b)`) are `parse/generic_syntax`. Found while testing, not fixed (pre-existing, also without methods): a tuple type with a generic struct component (`(i64, Box2<bool>)`) prints `(i64, Box2)` in Rust (rustc fails); recorded for P9b-4.
- P9b-4: not done yet. Methods as host API: a `pub` method of a root `pub` type is still no host entry, so it has no `--proven-entries` twin and the LLVM bindings' impl wrappers are not called from a host test. Errors raised before the method pass (parse, load, module resolution) and `Display`/`GenError` texts still print the lowered name `crate::m::T__f`, and the name table (`diagnostic::set_method_names`) is process-global state. Also open: `let x = ..` without a type is not in the language; attributes on methods; method calls in `par`; `from(self ..)` borrow results and `ref` receivers; `inout self` in a generic impl (the inout rule rejects generic structs); private types with `pub` methods are `type/public_interface`; the tuple-with-generic-component Rust type bug above. Generated helpers that take the receiver after other parameters stay free functions with the parameter spelled `pruv_self`. From the P9b audits (diagnostics only, accept/reject unchanged): an undeclared or out-of-scope receiver reports `type/method_receiver` instead of `type/unknown_name`; `C::nope(..)` reports `type/not_enum`; `impl C fn ..` without `{` reports `parse/reserved_name`; a take method on a read or inout `self` suggests writing `move`, which the dot form cannot; `c.add(c.n)` on an inout receiver is `type/inout_alias` where Rust's two-phase borrows accept it; `impl<T> S<T>` for a non-generic `S` suggests `impl<T, ..> Name<T, ..>` instead of `impl S`; the crate-path form `crate::m::Name::f::<A>(..)` does not yet check where the type arguments are written (the local form does); a method named like a bindings runtime item of a type named `Pruv` (`impl Pruv { fn Array .. }`) would collide with `Pruv__Array`.
- P9a-1: type aliases existed only in a single-file program without `pub` or `mod` items (`parse/alias_module`); `pub type`, module paths `m::Alias` and resolution in the declaring module were not designed. Join P12 with P7-3 and P6-2. Done: P12b (2026-11-29, [R-6p-7](../SPEC.md)): `type`/`pub type` in module programs, `crate::m::Alias<..>` resolved in the declaring module, private aliases are `type/private_item`, public aliases are expanded before the `public_interface` check, cross-module cycles are `type/alias_cycle`.
- P9a-2: the Rust output keeps a `type Name = T;` item only for used non-generic aliases of scalars, fixed arrays of scalars and tuples of these whose name is not a std or `Pruv` runtime name (an item over a buffer, `str`, a `ref` view, `Option`/`Result` or a user type would either spell differently from the uses or need a lifetime, e.g. `type V = &[i64];` is rustc E0106). Every use prints the expanded type (the AST keeps type keys, not the alias spelling), so a hand-Rust signature `fn f() -> ParseResult<i64>` prints as `-> Result<i64, (usize, i64)>`; generic aliases print no item. An unused alias whose right side names an unknown type is accepted (Rust rejects it) and prints no item; an argument that a used alias drops (`type P<T> = i64;` with `P<Missing>`) is not checked either. Needs alias spellings in the AST and lifetime-aware items.
- P9a-4: a struct or enum named like a std prelude type (`struct Vec { .. }`) breaks the Rust output of an async program, whose runtime prelude in `mod pruv_impl` spells `Vec<..>`/`Option<..>` unqualified (found by the P9a audit; alias items skip every Rust 2021 prelude name, declared types do not). Qualify the prelude or reserve the names.
- P9a-3: value `if` done (2026-11-26, R-6w-1..4). `if c { e1 } else { e2 }` with a required `else` and one expression per arm; the expected type types every arm; each arm is proved under its path condition; ownership joins the arms (maybe-moved); an arm `inout` call is `type/inout_context`. Encoded as a reserved `@value_if` call like `inout if` (`PlaceIf`), so the generic `Expr` walkers need no new node. Rust prints its value `if` (proved arm indexes stay unchecked); LLVM uses `phi` for scalars and an entry-block slot otherwise. Not supported (`type/value_branch_type`): type parameters, fixed arrays, views, borrowing structs, handles, `Result<_, String>`; an owned result needs fresh arms (`type/value_branch_owned`, so `if c { a } else { b }` over two read array parameters needs `copy`); value `if` in contracts is `type/value_branch_context`. The storage analysis keeps the result and its arms in i64 layout (no narrowed buffer flows through a value `if`).
- P9a-5: value `match` done (2026-11-26, R-6w-5..8). `match v { P => { e }, P => e, .. }` with statement-match patterns on `Option`, `Result` and user enums, all arms required once (`type/match_arms`), one expression per arm. Encoded as a reserved `@value_match|Enum;Ctor;b1,b2|..` call whose arguments are the scrutinee and the arm values, so the generic `Expr` walkers see every arm; the checker and LLVM rebuild the statement `Match` (`ValueMatch::as_match`) whose arm k ends with an `@arm_value(ek)` marker, which reuses exhaustiveness, binder scoping and every statement-match lowering. The expected type types every arm and the R-6w-2 type limits apply; each arm is proved under its pattern test with its payload facts and the result is a nested `ite`; ownership joins the arms. Rust prints its own value `match`; LLVM stores the arm value into an entry-block result slot.
- P9a-6 part 1 (done 2026-11-26): `_ =>` arms and `_`, integer/bool literal and nested constructor sub-patterns in statement and value `match` (R-6u-6), arms tried in order with `type/unreachable_arm` for an arm the arms above cover (R-6u-7). The checker lowers such a match to a decision tree of plain matches and `if` tests (bodies are copied per path), so the verifier and both backends see only plain matches.
- P9a-6 row VP (done 2026-11-26, bench/l3/lib/RESHAPE.md row VP): literal top arms over an integer or `bool` scrutinee (`match slot { 0 => .., 1 => .., _ => .. }`) in statement and value `match` (R-6u-8). The checker lowers them to one `if k == l1 { .. } else if .. else { .. }` chain, so the verifier follows N + 1 paths, not the 2^N of independent `if`s (the row's reproducer with 24 arms verifies in about 0.3 s; `pruv-proof/tests/int_match_paths.rs` pins the obligation count and time). A statement match over a non-place scrutinee binds it to a fresh `pruv_patN` local spliced into the block; a value match needs a place scrutinee (`type/match_type`, bind with `let`), because a value position cannot hold the binding. The Rust backend prints the lowered chain (hand Rust prints `match`), parity row P9a-7 like the other lowered patterns.
- P9a-7 (done 2026-11-27, R-6u-9..12): `if let`, `let else` and `while let` take every `match` arm pattern (nested, literal, `_`, top tuple, slice) and `|` alternatives; the parser makes one arm per alternative and the checker (expand_match_forms) adds one last `_` arm (`[..]` for slice patterns) at the statement's position that runs the else block (`break` for `while let`), so the form is checked, proved and lowered as that match (an unreachable last arm is `type/irrefutable_pattern` when the else block is not empty, as for plain patterns). Top-level or-patterns in statement and value `match` (`parse/or_pattern` when the alternatives bind different names). Match guards `if c` on variant, literal and `_` arms: the parser puts a marker `@arm_guard(c)` in front of a statement arm body (`@arm_guard(c, e)` around a value arm), and the decision tree gets a `Guard(arm, binds, rest)` node lowered to `if c' { arm } else { rest }` with the arm's binders substituted, so the arms below are proved under `!c`; a guarded arm does not cover (`type/match_arms`), slice/top-tuple arms take none (`type/match_guard`), and a value `match` whose tree starts with a guard needs a place scrutinee (`type/match_type`). `name @ p` in a payload binds and tests (`parse/at_pattern` when `p` is missing or on the whole value). From the P9a-6 audit: `Ok(_)` on a `Result<(), E>` is `Ok(())`; a payload constructor of another enum or built-in type is `type/match_type` (top-level codes unchanged). The lexer makes `_` a pattern token before `if`/`|`, after `|`/`@` and after `if let`/`while let`. Tests: tests/spec/p9_pattern_{let,let_accept,guard_accept}, tests/runtime/p9_rt_pattern_let, tests/must_reject/p9_{or_pattern_names,at_pattern_top,at_pattern_empty,guard_slice,guard_missing,guard_proof,guard_value_computed,if_let_irrefutable,pattern_foreign_ctor,pattern_foreign_builtin} and the reworked p9_int_match_if_let, p9_int_match_let_else, p9_pattern_if_let (now proof rejections).
- P9a-8 (done 2026-11-27): (1) a value `match`/`if` whose result type holds a type parameter (`Option<T>` binder in a generic function) is accepted (R-6w-2, R-6w-6; `type/value_branch_type` dropped for owner-free type parameters). (2) A value `match` on a `map_get_mut`/`vec_at_mut` call matches the mutable accessor as is (the verifier reads the same entry as `map_get`/`vec_get`; a value arm cannot write, so there is no write-back), R-6w-6. (3) From the P9a-7 audit: an owned payload bound under different names by different arms is renamed inside each arm body (`pat_stmts` leaves, as `pat_value` does) instead of copied, so no `! alloc`, array payloads and `String` parameter scrutinees work (R-6u-12); an `if let`/`let else` slice pattern that matches every array follows the R-6u-9 irrefutable rule (`type/irrefutable_pattern` with a non-empty else, otherwise the else arm is dropped); or-pattern alternatives must give a shared name one type (`type/or_pattern_type`, statement, value and tree forms, R-6u-10). (4) `|` inside a payload (`Err(A | B)`, `Some(Some(1 | 2) | None)`) is distributed by the parser into top-level alternatives, outermost `|` first, at most 64 per arm (`parse/or_pattern`), R-6u-10. From the P9a-8 audit: a renamed binder declared again in its arm body (let, nested match binder, `for`/quantifier variable, a value match in the arm's guard, statement and value form) is `type/shadow` (renaming had made it read the payload), and the 64 limit counts alternatives, not rounds. Tests: tests/spec/p9_{value_if_generic,value_match_generic_result,value_match_scrutinee,pattern_rename_accept,or_pattern_type,slice_let_irrefutable,slice_let_all,or_pattern_payload}, tests/runtime/p9_rt_{pattern_rename,value_match_mut,value_generic,value_match_vec_mut,or_payload}, tests/must_reject/p9_{or_pattern_value_type,slice_let_else_irrefutable,or_payload_names,or_payload_limit,rename_shadow_let,rename_shadow_match,rename_shadow_guard,rename_shadow_guard_value}; tests/must_reject/p9_if_generic removed (now accepted).
- P9a-8 remaining (not reached within the bundle's time cap): moving an array binder out of a nested pattern (R-6e-12a rejects it); guards on slice/top-tuple arms (`type/match_guard`); `|` inside a slice pattern; `name @` on the whole value; the Rust backend printing the source patterns instead of the lowered tree (guards print as `if` inside the lowered arm); bodies shared instead of copied when a wildcard row or an or-pattern reaches several leaves (copies grow with alternatives; payload or-distribution multiplies them); a `while let` with a match pattern is the loop `while true` whose head is an ordinary statement, so its failing head needs `D >= 0` and counts as an iteration (stronger than R-6u-5's plain `while let`; documented in R-6u-9). From the P9a-8 audit (optional): a fixed-array `if let [x, _] = a` that matches every array is still `type/match_arms` (fixed_slice_match runs before the R-6u-9 irrefutable rule); or-pattern groups are found by equal bodies, so alternatives with an empty body skip the one-type check (`Ok(x) | Err(x) => { }`), a parser-recorded group would fix it; `Some(v @ (1 | 2))` is `parse/at_pattern` (the distributed `v @ (1)` keeps its parentheses); a shadow of a renamed binder is reported at the `match`, not at the inner declaration. The 64-alternative limit applies to payload distribution only (top-level alternatives written by hand are not counted). A value match on `map_get_mut`/`vec_at_mut` has no write-back by design (use the statement form to write). Guard/literal chains nest as `else { if .. }` (source size only).
- P9a-7 remaining (history, carried into P9a-8): a `while let` with a match pattern is the loop `while true` whose head is an ordinary statement, so its failing head needs `D >= 0` and counts as an iteration (stronger than R-6u-5's plain `while let`; documented in R-6u-9); or-patterns inside a payload (`Err(A | B)`, `parse/syntax`); `name @` on the whole value; guards on slice/tuple arms; or-pattern alternatives are not checked to give a shared name one type (each copy is checked on its own); the Rust backend printing the source patterns instead of the lowered tree (guards print as `if` inside the lowered arm); bodies shared instead of copied when a wildcard row or an or-pattern reaches several leaves (copies grow with alternatives); moving an array binder out of a nested pattern (R-6e-12a rejects it); and the P9a-6 leftovers: a type-parameter payload as a value-match result type (`Option<T>` binder, `type/value_branch_type`) and a value match on `map_get_mut`/`vec_at_mut`. From the P9a-7 audit: an owned payload bound under different names by different arms on the same variant (a guarded arm then a fallback arm, or the P9a-6 `Pair(s, 1)` / `Pair(t, n)` shape) is bound through a copy in `pat_stmts` (`let t = pruv_patN`, needs `! alloc`, and an array payload is `type/array_alias`, a `String` parameter scrutinee `type/foreign_borrow`); renaming the binder inside the arm body as `pat_value` does would remove it. An `if let`/`let else` with a slice pattern that matches every array is `type/match_arms` rather than the R-6u-9 irrefutable rule (it goes through `slice_match`). Or-pattern arms copy the body per alternative and guard/literal chains nest as `else { if .. }` (source size only; the optimizer merges the copies).
- P9a-7 history (split from P9a-6): the same patterns in `if let`, `let else` and `while let` (`parse/let_pattern` today); or-patterns (`Ok(true) | Err(Halt::Done)`), match guards and `@` bindings; the Rust backend printing the source patterns instead of the lowered tree (today a nested pattern prints as nested `match`/`if`); bodies shared instead of copied when a wildcard row reaches several leaves. From the P9a-6 audit: `Ok(_)` on a `Result<(), E>` (`type/match_arity` today); one code for a constructor of a foreign enum in a payload (`type/unknown_variant` or `type/match_arms` today); moving an array binder out of a nested pattern (R-6e-12a rejects it).
- P9a-6c (done 2026-11-26): value `match` arms with tuple patterns (`Some((a, b))`, nested `Ok((a, (c, _)))`, `E::V((_, h))`, one top `(a, b) =>` arm) and slice arms (`[]`, `[x, ..]`, `[_, rest @ ..]`, fixed arrays) (R-6w-5). The checker substitutes the binders in the arm value: a tuple binder becomes a component read of the payload binder (`pruv_tup_d0.1`), a slice binder `s[i]`, `len(rest)` becomes `len(s) - k`, `rest[i]` becomes `if 0 <= i && i < len(s) - k { s[k + i] } else { s[len(s)] }` (proved against the view; the else read is unreachable once proved, and stops at run time with --no-verify), and any other use of `rest` is `subview(s, k, len(s))` (an array argument); slice arms become a value `if` chain on `len(s)`. Slice and top-tuple scrutinees are places (`type/match_type`). A binder that a nested value `match` in its arm binds again is `type/shadow` (audit finding: substitution would read the outer value). A value `match` with literal arms over an `i64`/`bool` expression that is not a place is `match Some::<T>(e) { Some(k) => <chain>, None => <last arm> }` (R-6u-8); narrower integers still need a place (`Option<u8>` is P11). Rust prints the lowered forms (parity row P9a-7).
- P9a-6c leftovers (audit, optional): the `None` arm of the literal wrap copies the last arm, so literal matches nested in last arms double the code per level (a cheap unreachable value would fix it); `rest[i]` copies `i` three times (bounds test and read), so `rest[rest[..]]` grows 3x per level, and an index that calls a function is `type/match_type`; a binder is read at its use, so `eat(move a) + x` in a slice arm is `type/foreign_move` where the statement form accepts it; `move rest` is `type/view_context` (the statement form says `type/array_alias`); a nested value `match` on a rest binder is `type/match_type` (the statement form matches the `ref` local); a tuple pattern inside a nested variant pattern (`Some(Ok((a, b)))`) is still `parse/value_match_pattern` in both forms.
- P9a-6 remaining (done 2026-11-27, R-6w-6..8): a value `match` takes any statement `match` scrutinee with the statement form's ownership. The checker gates on copied/extended scrutinees and on accessor calls are gone (only `map_get_mut`/`vec_at_mut` stay `type/value_branch_type`: the verifier has no catalog entry for them in a value position). The ownership pass consumes a `Result<_, String>` scrutinee as the statement form does (a read parameter or a second read is `type/foreign_move`; this also fixed an LLVM crash on a second value match of the same owned local). Rust prints such a value match through the statement `match` emitter with the arm values as tail expressions (`(match &a { Msg::Data(b) => { let b: &[u8] = b; .. } .. })`); it views the scrutinee, so the local stays readable in the rest of the statement, except that the whole value of a `return` consumes a dead owned local as the statement form does (`match m { Msg::Data(b) => { let b: Vec<u8> = b; b } .. }`, no copy). A borrowed binder is no longer elided from `copy(b)`. LLVM already lowered a value match through the statement match. A generic `Option<T>` scrutinee whose arms yield another type is accepted. Tests: tests/runtime/p9_rt_match_scrutinee, tests/spec/p9_value_match_{owned_scrutinee,scrutinee,generic_result,take_llvm,string_param,string_reuse,payload_oob,move_binder}. Left: moving a binder in a value-match arm (`type/foreign_move`, the statement form allows it; use `copy(b)` or a statement); a value match on `map_get_mut`/`vec_at_mut`; a type-parameter payload as the result type (`type/value_branch_type`, part 3 not reached); a call-result scrutinee is still matched by reference (`match &(mk(5))`, as the statement form; consuming it would make `copy(b)` free); a dead owned local in a value match that is not the whole `return` value (a `let` initializer) is viewed, so `copy(b)` there copies; `map_take` stays Rust-only as in the statement form; LLVM `internal_error '@ref<array_u8>'` when returning `Some::<ref [u8]>(subview(src, 0, n))` from a parameter (predates this bundle, statement form too).
- P9a-6 remaining, history (split from P9a-5; not reached in the row-VP bundle nor in P9a-6c of 2026-11-26, which stopped at its time cap): scrutinees that hold owned or borrowed data (string/array payloads, extended enums, `Result<_, String>`) or are a direct `map_get`/`map_get_mut`/`map_take`/`vec_get`/`vec_at_mut` call (`type/value_branch_type`; the statement form borrows or consumes them through dedicated owner slots). Bind the scrutinee with `let` or use a statement `match` meanwhile. P9a-6c probe: with the copied-only check lifted, a value `match` on a read parameter `r: Result<i64, String>` passes the checker and compiles on Rust, while the statement form rejects the same program with `type/foreign_move` (moving a borrowed parameter) and LLVM reports that a borrowed `Result<_, String>` match needs the Rust backend, so this needs the ownership pass to treat a value `match` scrutinee as the statement form does, not just the type gate. Also queued from the P9a-5 audit: payloads of a type parameter (`Option<T>` in a generic function, `type/value_branch_type`). Done in P9a-6 (2026-11-26): a bare `None`/`Ok(..)`/`Err(..)` literal (legacy `Option<i64>`/`Result<i64, i64>`) prints its type arguments on the Rust backend, so a literal scrutinee no longer fails with E0282 in either `match` form; an empty value `match` is `type/match_arms`.
- P7-2: a constant is emitted with its evaluated value (`const HALF: i64 = 2048;`), not the source expression (`SIZE / 2`) hand Rust keeps; uses are spelled by name in code, by value in run-time contract checks.
- P7-3: `pub const` and constants in programs with `pub` or `mod` items were `parse/const_module` (module paths `m::NAME` and visibility of constants were not designed); join P12 with the tuple module row P6-2. Done: P12b (2026-11-29, [R-6p-7](../SPEC.md)): `const`/`pub const` in module programs, `crate::m::NAME` with per-module values and encoded Rust names, private constants are `type/private_item`; a module path in a constant initializer or a fixed length stays `type/const_expr`.
- P7-4: only integer-width and `char` constants exist; `bool`, tuple, struct and string constants are `type/const_type`, and calls (including future `const fn`) are `type/const_expr`. A constant `/` or `%` with a negative operand is `type/const_expr` (Rust's `const` truncates, e.g. `-7 / 2` is `-3`; Pruv keeps its run-time domain).
- P7-5: `char` is not yet a type argument (`Option<char>`, `Vec<char>`: `parse/small_int_unsupported`, P11), an array element (`[char]`, P3-1) or a match-literal pattern; `print(c)` prints the code point (`println!("{}", c as i64)` on Rust, `pruv_print_i64` on LLVM) where hand Rust prints the character; `string_push_char` still takes an `i64` code (R-6g8-2) instead of a `char`. A byte literal `b'a'` is `u8` while `[u8]` and `str` elements read as `i64`, so a comparison writes `i64(b'a')`.
- P7-6: `parse/const_shadow` is stricter than Rust: it also rejects a struct field, struct or enum name equal to a constant name, which Rust keeps in other namespaces. A constant name must be upper case (`parse/const_name`), where Rust only warns.
- P7-7 (perf debt): LLVM passes a by-value `[T; N]` argument as a pointer to a fresh caller copy and returns a result through caller storage that `let c = g(a)` then copies into `c`'s slot. After inlining `opt -O3` removes the caller copies (a 64-element probe keeps one 512-byte `memcpy`, the callee's own `let mut b = a`), but a call that is not inlined pays both. Skip the argument copy when the callee never writes the parameter and no `inout` argument of the same call aliases it, and write the result straight into the destination slot. Reading one element `s.f[i]` of a struct field loads the whole struct and spills the `[N x E]` field to a temporary before the GEP (O(N) per read before optimisation); a place base should GEP the field directly.
- CI-1: closed (2026-11-25). `tests/inference/inf_budget.pruv --infer` was load dependent: the 500 ms per-query and 5 s per-function wall-clock limits of inference turned queries `unknown`/`timeout` under load, so the trace hash and `errs` changed between runs (main CI 45560012284). Rule: in inference the z3 resource limit (`RLIMIT` 100000) decides each query and `MAX_QUERIES` (512, with the fallback round) decides each function; the wall clocks (`TIMEOUT_MS` 10000 per query, `MAX_SECONDS` 60 per function, `pruvc-rs/crates/pruv-proof/src/infer.rs`) are safety nets far above any test (inf_budget, 1024 queries, runs in about 3 s), so a test that hits them is a bug. Unloaded results are unchanged (all 41 inference cases equal modulo the recorded timeout); 3 runs under 6 busy processes plus background QoS give the same trace hash. The `LOAD_DEPENDENT` interim in `tests/diff_trace.py` is removed. The frozen Python `pruvc/` keeps 500 ms / 5 s. CI-1a and CI-1b: closed (2026-11-25). `tests/must_reject/lg4_agg_frame_changed.pruv` flaked because its third attempt (counterexample retry with aggregate definitions) hit the 8000 ms verification wall clock, and `tests/runtime/g10a_r21_backpressure.pruv --infer` printed varying counterexample values because the 2000 ms wall-clock cap of the shared-context first check in `sys::Solver::check` (LG21) decided which context, and so which model, answered. Rule: in verification the z3 resource limit (`symbolic::RLIMIT` 20M) decides each query, and the shared-context first check is capped by rlimit (`SHARED_FIRST_RL` 10M) instead of time; the wall clock (`symbolic::TIMEOUT_MS` 60000) is a safety net far above any test. 20M was measured: the largest decided verification query of the diff_trace groups (all 1989 inputs, with and without `--infer`, plus the l3/spec probes) uses about 7.8M (g10a_r21 `--infer`), so 2.5x headroom; inference keeps its rlimit (`infer::RLIMIT` 100000, below the cap), but its shared-context first check now gets the full 10 s wall-clock safety net instead of the 2 s cap. z3 reports an rlimit stop as `canceled` or a resource-limit reason (matched case-insensitively); `pruvc-rs/crates/pruv-proof/tests/rlimit_check.rs` pins the capped retry and full-rlimit exhaustion with a pigeonhole query. No verdict changes: old and new binaries give equal attempt results and error codes/lines/messages on all 1989 inputs, except lg4, whose third attempt now ends `unknown` by the rlimit (note reason `canceled`) instead of sat-or-timeout depending on load; same error. Every trace digest changes through the head `(set-option :timeout 60000)` / `(set-option :rlimit 20000000)` and `timeout_ms`; goldens refreshed with equal obligation counts. 3 runs each under 6 busy processes give one trace hash for lg4 and g10a_r21 `--infer` (the old binary gives two for g10a_r21). The frozen Python `pruvc/` keeps 8000 ms.

## 8. L-gaps from the reset

Language gaps found while reshaping the bench rows to the hand-Rust shape (AGENTS rule 4: what Rust writes and
Pruv cannot is fixed in the language). Bundle of 2026-11-27, capped at 2 hours.

- IW: done (R-6g-13). `c = e` on a struct `inout` parameter replaces the caller's value whole (Rust `*c = e`).
  Only the checker gate was missing: the verifier already writes the new value (`old(c)` keeps the entry value),
  the LG5 frame already treats a whole assignment as changing every array field, Rust already printed `*c = ..`
  and LLVM already drops the old value before the store. `*c = e` stays `type/type_mismatch`. A borrowing-struct
  `inout` follows the same rule (its views must outlive the caller's borrow). Still open: `move c.f` out of an
  `inout` struct (Rust `mem::take(&mut c.f)`) is "an array field cannot be moved"; the IW tests use `copy(c.f)`.
- 4.3d-M: done (R-6g8-5). A consuming field move takes only the path: the ownership pass keeps path keys
  (`s.f` Dead/Maybe) beside whole names, so other fields stay usable while `s.f` and `s` whole are refused until
  the field (or `s`) is reassigned; branch joins give Maybe, a loop body (and every `continue`) must restore
  the field; a match binder's moved fields end with its arm. An immutable `let` is a move source (Rust prints
  `let mut s` for `mem::take`). Tests that encoded the old whole-record consumption (lg4/lg8/lg9 field-move
  rejects, p6_partial_move, r6g8_4_binder_after) now read the moved field instead. Left: the Rust output
  declares every binding of the moved name `let mut` (name-based, allowed by `unused_mut`). Tuples were single-file
  only before P12b (P6-2); since [R-6p-7](../SPEC.md) a tuple local in a module program moves fields the same way.
- VL: done (R-6e-22). The LLVM backend already had the native `{ ptr, i64, i64 }` vector with per-element drop
  and push helpers, but only for elements of a recursive SCC (`recursive_vec_elements`). That set now also takes
  every declared user type that appears as `Vec<S>` in a type field, a signature, a `let` or a `vec_*` call, so a
  `Vec<S>` struct field, an `inout Vec<S>` parameter and `vec_at_mut` on it run on LLVM with the Rust output and
  allocation balance (tests r6e_22_vl_struct, r6e_22_vl_plain). Old rejects moved: r6e_7_vec_llvm now rejects
  `map_remove` on LLVM. Left: an element with a `String` field still needs the Rust backend (the
  existing LLVM limit on `String` struct fields, R-6e-3), and the checker's element rules are unchanged (`[i64]`
  fields and enums with buffers are not vector elements on either backend).
- 4.3d-H (design note only): map keys that borrow, `HashMap<&str, &Entry>`. Rust ties the map's lifetime to
  the key and value owners. Proposed Pruv shape: `map<ref str, ref Entry> from(names, entries)`, a borrowing
  map type whose `from(..)` owners follow R-6g9 (the map is a borrowing local: it cannot be returned past the
  owners, stored in an owning struct, or live across a write to an owner). Keys hash and compare by content as
  `str` keys do today; `map_get` gives `Option<ref Entry>` (a view, no copy). Rust prints
  `HashMap<&str, &Entry>`; LLVM stores `{ptr, len}` key views and element pointers, and the map's drop frees
  only its table. The verifier models it as today's map with view elements, plus the R-6g9 frame: a write to
  an owner while the map is live is `type/borrow_conflict`. Not designed: borrowed keys of a map that also owns
  values (mixed lifetimes), and `HashMap<&str, usize>` built from a loop over a slice of strings (needs the
  slice element view `ref str` from `[String]`).
- 4.3f-S: done (R-6b-4, 2026-11-27). `eq_range(a, i, b, j, n)` takes `str` operands and string literals mixed
  with `[u8]` and compares the UTF-8 bytes (hand Rust `a.as_bytes()[i..i + n] == b[j..j + n]`,
  `s.starts_with(p)`); the bounds and the exact result fact are the `[u8]` ones over the byte length (a literal's
  length counts escapes and multi-byte characters as bytes). Rust binds a `str` operand as `a.as_bytes()` (a
  temporary is bound first), a literal as its static bytes, and a `copy(x)` operand borrows `x`; LLVM already
  treated `str` as bytes. Tests: tests/spec/r6b_4_eq_range_str{,_lit,_oob,_type}, tests/runtime/r6b_4_rt_eq_range_str.
  Left: an owned `String` operand is `type/type_mismatch` (as for `find_byte`), and a `vec_get::<String>` element
  is `type/foreign_owned_type`.

Bundle L-gaps 2 (2026-11-27, capped at 2 hours):

- 4.4b-NV: minimal form done (R-6g9-10). A function-local `Vec<ref str>` (hand `Vec<&str>`): `vec_push`, `vec_get`
  (a view), `vec_clear`, `vec_reserve`, `len`; its provenance is the union of the pushed views (fixed point over the
  function), every root must be a parameter or a local declared before the list in the same or an enclosing block,
  and a write to a root while the list is live is `type/borrow_conflict`. Rust prints `Vec<&str>`, `parts.push(v)`
  and `*parts.get_unchecked(i)` with no `String`; LLVM is `codegen/unsupported_type`. The scope was chosen before
  the design (a debate with the opposing view, the smallest form that closes `path::normalize`): no generic
  allocation of view elements, only the `ref str` instance. Left: `Vec<ref [u8]>` (same rules, element type `ref
  [u8]`); `vec_pop` and `for` over a list; a list as a parameter (`ps: [ref str]` / `&[&str]`) or a `from(..)` result
  (`Vec<&'a str>` returned to the caller, needs the list's provenance in the signature); a list in a struct or a
  generic. L-gaps 3: the LLVM layout is done (a native vector of `{ptr, len, 0}` views, R-6g9-10). The proof models the list as a `Vec<String>`
  written in place (the verifier now stores an `inout` `vec_push`), so lengths and element bytes are known.
- 4.4b-NV (UTF-8 half): no language change. Hand `path::join` is `normalize(&format!("{a}/{b}"))`: a `String`
  built with `push_str` stays UTF-8 by type. Pruv has the same builder (R-6e-1, R-6g6-3): `string_new`,
  `string_push_str` (which takes `subview(t, lo, hi)` of a `str` directly) and `string_push_char`; the result is a
  `str` with no `utf8_valid` re-check. With R-6g9-10 the pieces are `ref str` views cut at `/` (an ASCII byte, so
  the cuts are boundaries by R-6b-5) and `normalize` can push them into a `String` instead of a `[u8]` buffer; the
  bench `RESHAPE.md` row 4.4b-NV can be closed by that rewrite (the bench is outside this bundle).
  L-gaps 3 (2026-11-27): the result needs no copy now (`string_into_str(move s)`, R-6e-23). The rewrite also needs
  either `vec_pop` on the list or a right-to-left pass (the `..` rule), and the byte caller in `export.pruv` needs
  `Vec<ref [u8]>` or a `str` root; bench row 4.4b-NV stays open. L-gaps 4: `vec_pop` and `Vec<ref [u8]>` exist
  (R-6g9-11).
- 4.4d-CB: done (R-6b-5). The verifier's boundary formula also accepts `0 < i < len(s)` with `s[i - 1] < 128`;
  every use is on a `str` or conjoined with `utf8_valid` of the base, where it implies the byte formula, so
  run-time `is_char_boundary` is unchanged. A range finder can `ensures is_char_boundary(..)` at ASCII delimiters
  and the receiver's `subview`/`substr` print `get_unchecked` with no boundary test. Left (completeness, not
  soundness; audit A3): a function that only calls `is_char_boundary`/`substr` does not turn on the UTF-8 facts
  (`uses_utf8`), so `ensures result == is_char_boundary(s, i)` over the old byte formula is no longer provable
  for an arbitrary `str`; adding the boundary operations to `uses_utf8` would restore it.
- 4.3g-BS: closed, no language change. `arr_append(inout a: [i64], s)` with `s: str` would be an implicit
  byte-to-`i64` widening that hand Rust does not write either (`v.extend(s.bytes().map(i64::from))`). The case
  is the test-harness packet builder (`packet::build_error`), which already takes `[u8]` (string literals pass as
  static views, R-6g9-1) and appends bytes to a `[u8]` buffer, the hand shape (`Vec<u8>::extend_from_slice`). A
  `[i64]` destination can copy with a loop over `s[k]`.

Bundle L-gaps 3 (2026-11-27, capped at 1 hour):

- 4.4f-NVL: done (R-6g9-10). LLVM lowers a view list to the native vector with element `str`: `vec_push` stores a
  `{ptr, len, 0}` view (capacity 0, so the list's drop frees only its buffer), `vec_get` loads a view, `vec_clear`
  sets the length to 0, `vec_reserve` grows the buffer with the `0 <= n <= 2^40` check. An owned `Vec<String>`
  stays `codegen/unsupported_type`. Left: `Vec<ref [u8]>` (both backends), `vec_pop`. L-gaps 4: both done (R-6g9-11).
- 4.4f-SS: done (R-6e-23). `string_into_str(move s) -> str` consumes the `String` (a `take` argument) and needs no
  `! alloc`; Rust passes the `String` itself, LLVM moves an unboxed local's buffer or takes the boxed buffer with
  its capacity through `pruv_g6_v1_string_take`. One way per cost: `string_to_str(s)` borrows and copies,
  `string_into_str(move s)` consumes and does not.
- 4.3f-S: recorded as done above (R-6b-4).
- VL: SPEC.md line 393 now says the LLVM backend runs a `Vec` of a plain struct (R-6e-22), after a both-backend
  runtime test (`tests/spec/lg3_vec_struct.pruv`).

## 9. LG1: req port language gaps (2026-11-30)

Bundle LG1 (cap 2 hours) for REQ-PORT-2.

- G5 `HashSet<K>`, `K` = `i64` / `String`: R-6e-27 (Rust; LLVM `codegen/unsupported_type`, "HashSet needs the
  Rust backend"). Proof model: a set is a map to `bool` whose value array is unused (`d`, `n`).
- G2 `String` place as a trusted `str` argument: done (R-6d-3), both backends, no copy.
- MI `m.insert(k, v)` in place for `P = map_insert::<K, V>(move P, k, v)`: done (R-6e-26), Rust only (LLVM lowering
  unchanged); checked builds keep the length precondition inline, `--foreign-checks all` keeps the catalog helper.
- G3 record `&T` argument of a trusted fn: done in LG1-2 (R-6d-4, `trusted rust struct`), Rust only; LLVM
  `codegen/unsupported_type`.
- G1 literal-only `str` result as `&'static str`: narrow step done in LG1-2 (R-6g9-19, borrow-only `let`) on Rust;
  LLVM done in L-1 (SD-LANG-39L): a `{ ptr, len }` view of the literal global, nothing freed. Same section.
- G4 callback argument of a trusted fn (P13). The hand importer passes
  `verify: &mut dyn FnMut(&mut Self, &str) -> Result<(), ImportError>` (bench/l3/req/hand/req.rs:388). Design: a
  trusted parameter `verify: fn(inout S, str) -> Result<(), E>` naming a Pruv fn (no captures, so no closure
  environment); Rust passes `&mut |s, t| pruv_fn(s, t)`; proof: the trusted `ensures` may not assume anything about
  the callback beyond its own contract, and every callback call is a call of the named Pruv fn (its `requires`
  must hold for any argument the host may pass, so the callback's `requires` must be `true` or a predicate the
  trusted fn's `requires` names). Mutable captures wait for P13. Not in LG1.
  Done in P13 (R-6y-8, section 10.7): an `FnMut` parameter of a trusted fn, the argument a Pruv fn name or a
  capture-free literal, the callback's `requires` must be `true`, Rust only.

LG1-2 (done): G3 host records (R-6d-4, Rust); G1 narrow step (R-6g9-19, Rust); B5 LLVM `inout` String parameter or field as a trusted `str`
argument does not reproduce at e8ef4ea4 (fixed with the LG1 A1 String-argument audit fix), now covered by a
both-backend runtime test; must_reject tests for a moved String binding or field passed as a trusted `str` (B4) and
for set iteration, nesting, sets as map values and sets in trusted signatures (B8); MI accept test for a path with a
boxed field (helper kept); deeper G2 contract tests (runtime both backends, two must_reject). Audit fixes in LG1:
LLVM unboxed-String-result `let` passes `{data, len}` for a String argument (was one `i64`); MI falls back to the
helper when any field on the path is boxed; contract `set_contains` with a String key borrows `.as_str()`.

LG1-3 (left): G1 owning-use split (static call results in fields, returns, collections; the borrow-only `let` runs on LLVM since L-1); G4 done in P13; HashSet on
LLVM (P17b: a set of `i64` could reuse the `i64`-key map; since L-2 the LLVM map lowering has `String` keys with `i64`/`bool`
values for insert/get/len/drop, so a `String` set could reuse it; remove, get_mut, take, iteration and other values stay Rust only); MI on LLVM as a native in-place insert (P17c: today the handle helper already updates in
place, so this is a code-size item, not a copy); host records on LLVM (needs a layout ABI with the Rust type);
`HashSet` iteration and sets in trusted signatures. A B5 test with two `str` arguments from mixed `inout` fields (catches a swapped
{data, len} order; audit B repro passed on both backends).

Gap rows from REQ-PORT-2 (bench/l3/req, hand bench/l3/req/hand/req.rs) and SHAPE-DIFF-2 (per-function shape tables),
added in P13 step 0, plus SHAPE-DIFF-3 new rows (SD3-7..13; its rows 1-6 are SD2-1..6). Each row: hand line, missing feature, bundle that should take it.

| Row | Hand line | Missing feature | Bundle |
|---|---|---|---|
| G6 | req.rs 759 `turns_of`, 537 `open_steps` | f64 (`tools > 0` is decided by the host); `Vec` of host records; `Field` / `Option<Plan>` fields in host records (turns are pushed to the host one by one, `completed_at` / plan copied by the host) | f64: closed by P18a-2 (R-6z1-7, 16.6: `tools: f64` crosses the host and `tools > 0.0` is decided in Pruv; port edits listed there); `Option<f64>` host field: P18a-3 (16.9); the req port edit is P18a-4 (16.10, needs scenario.rs); host record collections and optional fields: P12 (host records, R-6d-4 follow-up) |
| G7 | req.rs 537 `open_steps`, 482 `open` | a `String` place as a `str` argument of a user fn (R-6d-3 covers trusted fns only): `now` kept as `str` and copied once for `imported_at`, the account kept as a `str` local | P10 (borrow of an owned place as a read view; same rule as R-6d-3 for Pruv callees) |
| G8 | req.rs 537 `open_steps` | `[i64]` as a host record field, and moving an `[i64]` into a `Vec<i64>`: the title is a separate `[i64]` argument of `rq_create`, the host converts it (+1 alloc) | P12 (host record fields) and P11 (owned move `[T]` -> `Vec<T>`) |
| SD2-1 | claude/handrust/src/lib.rs 41 `one_line` | hand pushes `chars()` scalars; Pruv finds the next char boundary (`text.pruv` 150 `char_step`, 176) and `push_str`s a borrowed span | P15-2 (`chars()` iterator, decided in section 12.5) with P7-5 (`char` push) |
| SD2-2 | claude/handrust/src/lib.rs 645 `Collector` | `begun`/`used` are `i64` where hand has `usize`, so generated arithmetic is `checked_add`/`checked_sub` (`turns.pruv` 23 `Collector::new`) | P3 (usize fields and arithmetic in the bench rewrite; the language has `usize` since P3, decide whether the bench row adopts it) |
| SD2-3 | lib shared ops (bench/l3/lib) | out-of-range arithmetic checks, division domain checks and the `2^40` push/reserve/append limit stay in the generated runtime where hand Rust has none | decide (proof-side: range obligations proven at call sites would remove them; the `2^40` cap is TIDY_SPEC §4.2-3) |
| SD2-4 | opencode/hand/opencode.rs 264 `civil` | `pruv_div` needs a non-negative dividend; hand uses Euclidean division on negatives (Pruv shifts the date by 2000 years) | decide (Euclidean `div_euclid`/`rem_euclid` builtins, small; P10 or a std bundle) |
| SD2-5 | opencode/hand/opencode.rs 277 `format_iso`, 283 `format_ext` | hand uses `format!`; Pruv writes by index/push | P17 builder done (R-6e-28: `string_push_int_pad` after the sign); the bench port remains, P17-2 |
| SD2-6 | opencode/hand/opencode.rs 900 `finish(c: Collector)` | `take` of a plain struct parameter is rejected (`take is only for array, collection or aggregate parameters`); kept as `finish(inout c)` draining into an owned vector | P10 (owned-struct `take` parameter, with P6-8 per-type struct ownership) |
| SD3-7 | budget M12-11 (depends on M12-07) | `HashMap<[u16], i64\|bool>` local maps (create, move insert, borrowed lookup) work on Rust and LLVM (R-6e-5a). `struct S { m: HashMap<[u16], i64> }` is `type/foreign_owned_type`: `field m cannot have the collection type HashMap<[u16], i64>` (text updated SD-LANG-39F, 2026-12-04) | M12-07 (struct-field `[u16]`-key maps) |
| SD3-8 | codex `finish` prompt/reply replay (4.3f-F remainder) | hand keeps owned strings and the clipped flag per turn; the lane keeps offsets in `ht: [i64]` and a held byte arena `hb` across pages with no contract for offset bounds or UTF-8 validity; dropping the re-check gives `index_oob` (`held_prompt`) and `utf8_invalid` (`held_text`) | decide (a typed held-turn record across pages, P12, or a contract on the arena; not a workaround) |
| SD3-9 | jstr J1 `units` iterator | hand keeps a pending low surrogate `Option<u16>` and yields `Option<u16>`; both rejected: `parse/small_int_unsupported` "u16: ... require P11" (a borrowed cursor struct compiles; free decode helpers stay) | P11 (`u16` type arguments) |
| SD3-10 | access A3 non-ASCII key | hand compares against `text.encode_utf16()` without a buffer; Pruv has no UTF-16 encoder iterator (`type/unknown_fn` "encode_utf16"), builds one `[u16]` key buffer | P15-2 (`encode_utf16` with `chars()`, section 12.5) |
| SD3-11 | time Qwen `format_iso`/`put_digits` | the Grok caller assigns the shared function's result to `[u8]`: `type/fixed_array_operation` "a fixed-length array [u8; 24] is lent as [u8] only as a read argument of a Pruv function call" | P10 (lending a fixed array as `[u8]` beyond read arguments) |
| SD3-12 | time shared `Iso` return type | `copy_range` into `[u8; 24]` gives `type/type_mismatch` "expected [i64], [u8] or [u16], found [u8; 24]"; `String` in the enum gives `type/foreign_owned_type` "String cannot be a type argument" | P10 (fixed array `copy_range`) and P11 (owned `String` type arguments) |
| SD3-13 | OpenCode feed/export `Result<Option<String>,()>` | same `type/foreign_owned_type`; `str` gives `type/type_argument` "str is not a valid type argument" | P11 (owned `String` type arguments) |

## 10. P13 closures (design, 2026-11-30)

Smallest design that covers the two hand cases: `edit_object(&mut self, key, edit: impl FnOnce(&mut Self))`
(bench/l3/budget/m12_test/hand_life.rs 134, call sites 542 and 687) and the trusted callback
`verify: &mut dyn FnMut(&mut Self, &str) -> Result<(), ImportError>` (bench/l3/req/hand/req.rs 388, G4 in section 9).
Escaping closures, closure values in locals of other types, `dyn` and generic `F: FnMut` bounds stay deferred (section 3).

### 10.1 Syntax (one way)

- Closure literal: `|p1: T1, inout p2: T2| -> R { body }`. Every parameter has a type; parameter modes are read (default)
  and `inout` (`take` is `type/closure_param`). `-> R` is omitted only for unit. The body is a block with the function-body
  rules; `return e;` leaves the closure, as in Rust. No `move` keyword: the capture kind follows from the body (10.2).
- Callee parameter type: `Fn(T1, inout T2) -> R`, `FnMut(..) -> R`, `FnOnce(..) -> R` (`-> R` omitted for unit). The
  parameter itself is always a read parameter (`inout f: FnMut(..)` and `take f: ..` are `type/closure_param`). It is called
  as `f(a, inout b)`; any other use of `f` (a read, `move f`, a field, a contract) is `type/closure_position`, except passing
  it on as the whole argument for a closure parameter of a call (10.4).
- A closure kind is written in a Pruv `fn` parameter list or (G4) a `trusted rust fn` parameter list only; anywhere else
  (a `let` type, a field, a result, a type argument, a `pub` host entry signature) it is `type/closure_position`.

### 10.2 Captures

A closure body may read any local or parameter of the enclosing function that is in scope at the literal (not `result`,
not `old(..)`). Each captured name gets one kind, from its uses in the body:

| Use in the body | Capture | Closure is at most |
|---|---|---|
| only reads (scalars, `str`/array reads, read arguments) | shared | `Fn` |
| assigned, passed as `inout`, a mutating builtin on it | mutable (the name must be `let mut` or an `inout` parameter) | `FnMut` |
| `move x` (owned) | move | `FnOnce` |

A closure literal is accepted for a parameter of kind K when its strongest capture allows K (`Fn` < `FnMut` < `FnOnce`;
a `Fn` parameter rejects a mutating closure with `type/closure_kind`). A capture of a name declared inside an outer
closure is not supported (nested closures capture only the enclosing function's names; `type/closure_position`).

### 10.3 Non-escaping rule

A closure literal may appear only as a whole argument of a call whose parameter at that position is a closure kind
(`type/closure_position` everywhere else: a `let` initializer, a return, a field, a collection, an operand, a contract).
A closure parameter can only be called (passing it on whole is P13-2). So a closure never outlives the call it is passed to, and
there is no closure value to store, return or put in a collection. (A local `let f = |..| ..;` called in the same function
is the next step, P13-2; it needs the borrow of the captures to last until the local's last call.)

### 10.4 Borrows during the call

The captures are borrowed for the whole call that takes the closure, like extra arguments of that call: a mutable capture
is an `inout` argument, a shared capture a read argument, a move capture a `move` argument. So the existing argument
rules give the conflicts: a mutable capture passed again in the same call (as `inout`, read or captured by another
closure argument) is `type/inout_alias`; a moved capture is dead after the call. No other access exists while the closure
lives, because the closure lives only during the call. A moved argument (`move x`) of the same call that names a shared
capture is also `type/inout_alias`. Passing a closure parameter `f` on to a call `g(.., f)` is P13-2 (planned rule: the
receiving kind must accept it, `Fn` -> any, `FnMut` -> `FnMut`/`FnOnce`, `FnOnce` -> `FnOnce`, which consumes `f`).

### 10.5 Proof model

- Callee: a call `f(a, inout b)` of a closure parameter is an opaque call with contract `requires true` and no `ensures`:
  the result is any value of `R`, every `inout` argument any value of its type (type invariants kept), every other local
  unchanged. A callee contract that assumes more about the closure fails to verify. The callee is verified once, for every
  closure.
- `FnOnce`: the callee may call `f` at most once on every path (a second call, or a call inside a loop, is
  `type/closure_once`; a `match` guard's calls also count on every later arm, since a false guard falls through). `FnMut` and `Fn` may be called any number of times.
- Closure body: verified as its own function (lifted, 10.6) whose parameters are the closure parameters and the captures
  (shared capture = read parameter, mutable capture = `inout` parameter, move capture = `take` parameter), with
  `requires true`: no fact of the creation point is assumed. (Facts of shared captures at the creation point would be sound,
  since nothing writes them while the closure lives; that strengthening is P13-2.)
- Caller: after the call, every mutable capture is any value of its type (the closure may have run 0..n times); shared
  captures keep their facts; move captures are dead. The callee's own `ensures` are assumed as for every call.
- Effects: the effects of the closure body must be a subset of the callee's declared effects (`effect/missing_effect`),
  because the callee runs the body under its own effects.

### 10.6 Lowering and code generation

- Before checking, each closure literal is lifted to a private function `pruv_cl<N>_<fn>` (N counts literals per
  program) with the parameters of 10.5 in the order: closure parameters, then captures in name order. The call
  argument becomes a reserved closure argument that names the lifted function and its capture list; the checker and the
  verifier see only functions and arguments.
- Rust: real closures. The callee parameter prints as `f: impl Fn(T1, &mut T2) -> R` (`mut f: impl FnMut(..)`,
  `f: impl FnOnce(..)`; parameter types are the Rust types of user function parameters of the matching Pruv modes, so a
  read `i64` stays `i64` and a read record is `&T`), a call `f(a, &mut b)`, and the argument
  `|p1: T1, p2: &mut T2| pruv_cl3_f(p1, p2, cap, &mut cap2)` (a real closure whose body calls the lifted function;
  hand Rust writes the body inline, recorded as parity row P13-3).
- LLVM: rejected with `codegen/unsupported_type` ("a closure (P13) needs the Rust backend"); lambda lifting with an
  environment pointer is row P13-1 (llvm_pending).

### 10.7 G4: callback argument of a trusted fn

A `trusted rust fn` may take one or more parameters of kind `FnMut(..) -> R` whose parameter types are trusted parameter types
(R-6d, R-6p-18) plus `inout` of a host record (R-6d-4), and whose result is a trusted result type. The argument is the name
of a Pruv function (no captures) or a closure literal without captures (`type/closure_capture` otherwise). The callback's
`requires` must be `true` (`type/callback_contract`), since the host may call it with any arguments any number of times;
the trusted fn's `ensures` cannot name the callback (it is not a value), so they assume nothing about its results. The
callback's effects must be among the trusted fn's declared effects. Rust passes `&mut |s: &mut S, t: &str| f(s, t)` to the
host's `&mut dyn FnMut(&mut S, &str) -> R` parameter. LLVM: rejected like 10.6.

## 11. P14 traits (design, 2026-11-30)

Smallest form that covers the hand uses: hand Rust declares traits only as host or test interfaces (`impl Host for
FakeHost`), derives `PartialEq`/`Eq`, and compares keys with `cmp`. P14 gives user traits with contracts, static
dispatch through type-parameter bounds, and the built-in traits `Eq` and `Ord` whose laws are proved for every impl.
Single-file programs only (module mode is `parse/trait_syntax`, P14-2), like P13; a single file in explicit mode
(`pub` items) is accepted. A trait method has the receiver `self` and takes no `inout`/`take` receiver or parameter (`parse/trait_syntax`, P14-2).

### 11.1 Syntax (one way)

```
trait Ord {
  fn cmp(self, o: Self) -> i64 ensures -1 <= result && result <= 1;
  law refl(a: Self) { a.cmp(a) == 0 }
  law trans(a: Self, b: Self, c: Self) { a.cmp(b) <= 0 && b.cmp(c) <= 0 ==> a.cmp(c) <= 0 }
}
impl Ord for Key { fn cmp(self, o: Self) -> i64 ensures .. { .. } }
fn max_of<T: Ord>(a: T, b: T) -> T { if a.cmp(b) >= 0 { return a; } return b; }
```
- A trait holds method signatures (`fn` with a receiver, parameters, result, effects, `requires`, `ensures`, ended by
  `;`) and laws (`law name(params) { bool expression }`; one top-level `==>` is allowed in a law). `Self` is the
  implementing type. No associated types, no default bodies, no generic traits, no supertraits.
- `impl Trait for Type` names a non-generic struct or enum of the file. It defines every trait method, no other
  function, once per (trait, type) pair. Its functions are ordinary methods (`Type::m`, dot calls) as in 6x.
- A bound `T: Trait` on a function type parameter allows dot calls `a.m(..)` of the trait's methods on a value of type
  `T`. One bound per parameter (`Element` or one trait).
- `dyn Trait` is rejected (`parse/dyn_trait`): static dispatch only.

### 11.2 Conformance (checked)

- Missing, extra or duplicated methods and a second impl of the same pair: `type/trait_impl`. Unknown trait:
  `parse/impl_syntax` (as before P14). Signature (receiver mode, parameter modes and types with `Self` = Type, result, effects) must equal
  the trait's: `type/trait_signature`.
- Contracts: an impl may weaken `requires` and strengthen `ensures` only. For each method the compiler adds a proof
  obligation `trait requires ==> impl requires` and `trait requires && impl ensures ==> trait ensures`, discharged by
  a synthetic function with the trait's contract whose body calls the impl method (opaque call model, 6y style).
  A failure is `verify/trait_contract`.
- Laws: for each law the compiler proves, for all values of the law's parameters, that the law's expression holds,
  with every method call modelled by the impl's contract (the bodies are opaque). A failure is `verify/trait_law`.
  So an impl's `ensures` must say enough to prove the laws (`Ord` in practice needs `result` as a function of fields).
- The synthetic functions are removed after verification; they emit no code.

### 11.3 Bounds and dispatch

- In a generic function, a dot call on a `T: Trait` value checks and proves against the trait's contract (the impl is
  unknown). Laws are not assumed in generic proofs (P14-2).
- At a generic call `f::<A>(..)` a bounded parameter needs `impl Trait for A` (`type/trait_bound`), or, for `Eq`/`Ord`,
  a built-in impl (11.4). A bounded parameter passed on to another generic function needs the same bound.
- Monomorphization (mono.rs, as P9b-3) replaces the trait call by the impl method of the concrete type, so Rust and
  LLVM see only ordinary methods: no new back-end code, LLVM is free. The generated Rust prints the impl methods as
  inherent methods (`impl Key { pub fn cmp(&self, ..) }`) where hand Rust writes `impl Ord for Key` (parity row P14-3).

### 11.4 Built-in `Eq` and `Ord`

- `Eq { fn eq(self, o: Self) -> bool; laws refl, sym, trans }` and `Ord { fn cmp(self, o: Self) -> i64 ensures
  -1 <= result && result <= 1; laws refl (cmp(a,a) == 0), antisym (cmp(a,b) == -cmp(b,a)), trans (<= 0) }` are
  declared by the compiler when a program names them and declares no trait of that name. Together refl, antisym and
  trans make `cmp` a total preorder; `Ord` has no `Eq` supertrait, so `cmp == 0` is not tied to `eq` (P14-2).
- Built-in impls for `i64` and `bool` (`bool`: `false < true`) are P14-2: type parameters range over `i64`, `bool`,
  `Option`, `Result` and value structs/enums only (6c), and `str`, `[u8]`, `[u16]` cannot be type arguments (P11), so
  built-in impls for them (P2-2, code-unit order for `[u16]`) and `HashMap<[u16], i64>` keys (SD3-7) wait for P11.
  `HashMap`/sort lowering takes no key type parameter today, so there is no key-type hook to connect.

## 12. P15 iterators (design, 2026-11-30)

Hand Rust counts over the 58 handrust files (rough grep): `.iter()` 214, `map` 203, `collect` 185, `filter` 62,
`for .. in &` 66, `enumerate` 38, `copied` 38, `encode_utf16` 35, `any` 32, `all` 44, `loop {` 30, `next()` 25,
`position` 21, `find` 15, `rev` 15, `sum` 13, `zip` 11, `chars` 8. P15 takes the loop heads (`iter`, `enumerate`,
`zip`, `rev`), which are the plain shape most of those chains end in; the closure-taking adapters wait for P15-2.

### 12.1 Forms (one way each)

```
for x in P.iter() invariant .. { .. }                    // same as `for x in P` (R-6q-2)
for x in P.iter().rev() invariant .. { .. }
for (i, x) in P.iter().enumerate() invariant .. { .. }
for (x, y) in P.iter().zip(Q.iter()) invariant .. { .. }
```
- `P`, `Q` are places (binding or field path) of the R-6q-2 element types. One adapter only; `map`, `filter`, a second
  adapter and a binder that does not match the adapter are `parse/for_iterable`; `.iter()` on a non-collection is
  `type/for_iterable`; a `decreases` clause is `parse/for_decreases`. A label and `break`/`continue` work as in 6r.
- `for (i, x) in P` without an adapter stays `type/for_enumerate`, now with the `.iter().enumerate()` hint.

### 12.2 Proof model

The parser lowers every form to the R-6q-2 counted loop with one hidden counter `k` and lets `e = len(P)`
(`e2 = len(Q)`), so the verifier needs no new rule:
- condition `k < e` (`zip`: `k < e && k < e2`), measure `e - k`, step `k = k + 1`;
- element lets at the body start: `x = P[k]` (`rev`: `x = P[e - 1 - k]`), `i = k`, `y = Q[k]`;
- invariants `0 <= k && k <= e`, `len(P) == e` (`zip` adds `k <= e2`, `len(Q) == e2`); `index(x)`/`index(y)` = `k`.
So `rev` over an empty `P` runs no step (the guard is `0 < 0`), `rev` reads are in bounds from `k < e`, and `zip` knows
`k < min(len P, len Q)` but never `len P == len Q`. Both collections are held read-only (`type/recursive_borrow`).

### 12.3 Generated Rust (hand shape)

| Form | Generated Rust |
|---|---|
| `P.iter()` | `for &x in P.iter() {` |
| `.rev()` | `for &x in P.iter().rev() {` |
| `.enumerate()` | `for (i, &x) in P.iter().enumerate() { let i = i as i64;` |
| `.zip(Q.iter())` | `for (&x, &y) in P.iter().zip(Q.iter()) {` |

No index and no bound check in the body; the hidden counter and lets are not emitted. `[u8]`/`[u16]` and narrow
layouts add `let x = x as i64;` (P4-4); `enumerate` adds `let i = i as i64;` where hand Rust keeps `usize` (same
machine code after the widen; it goes with P4-4).

### 12.4 LLVM

LLVM emits the lowered counted loop (the generic while lowering with unchecked element reads, as R-6q-2), so every form
runs on both back ends with no new LLVM code; `Vec<i64>`/`Vec<bool>` use the R-6p-12 native vectors.

### 12.5 Decisions on the waiting rows

- `map`/`filter`/`collect`: P15-2. They take closures, and closures are Rust only (P13-1) and opaque in proofs (6y);
  the fused form needs the closure body inlined into the loop (P13-3) to keep both back ends and the element facts.
- P5-1 (`loop`, `break` value): not an iterator; a `loop` needs its own measure rule. P15-2.
- P5-3 (`take_while`, `position`, `find`, `any`, `all`): closure adapters, P15-2 with `map`/`filter`.
- SD2-1, SD3-10 (`chars()`, `encode_utf16()`): need a UTF-8 decoding step with a variable stride and `char` (P7-5);
  the counted-loop model above does not cover a variable stride. P15-2.
- P4-1 closed for the four forms; P6-5 and P4-2 (non-scalar elements) need borrowed binders (P15-2/P16); P6-9 is a
  move rule, carried to P16.

## 13. P16 mutable traversal and collections (design, 2026-11-30)

### 13.1 Forms and hand uses

| Form | Hand use | P16 |
|---|---|---|
| `for x in P.iter_mut()` | ent_state.rs:315/384 (`k.iter_mut().zip(ck)`), m10b hand_m10b.rs:342 | done |
| `.iter_mut().rev()` | budget/m6_test/hand.rs:19 (`out[start..].iter_mut().rev()`) | done (whole place; a sub-slice place is P16-2 with `split_at_mut`) |
| `.iter_mut().enumerate()` | m7 hand_m7_u16.rs:332 (`strs.iter_mut().enumerate()`, non-scalar) | done for scalar elements |
| `.iter_mut().zip(Q.iter())` | ent_state.rs:315/384 | done |
| `split_at_mut` | none in the hand sources read | P16-2 |
| `retain`, `drain` | ent_state.rs:445, m12 hand.rs:786, m9, m8 | P16-2 (13.4) |
| map `entry` | ent_bound.rs:283, hand_life:350, opencode host.rs | P16-2 (13.5) |
| `clone_from` | none | P16-2 (13.6) |

### 13.2 Model

The loop is the R-6q-4 counted loop. The parser rewrites the body before the loop is built: `*x` becomes the element
read `P[K]` (`rev`: `P[E - 1 - K]`) and `*x = e` becomes the element store `P[K] = e`. So the proof sees ordinary
indexed reads and stores: the index obligation holds from the loop invariant, the store keeps its range obligation
(`verify/elem_range` for narrow elements, `verify/overflow` for arithmetic), and there is no new proof rule. The binder
`x` is only usable as `*x`; any other use is `parse/iter_mut_binder` (a copy `let y = x` or an assignment `x = e`
would name the slot outside the rewrite). The element let `let x = P[K]` stays for the shared lowering and is not
read by the body after the rewrite.

Borrow rule: while the body runs, `P` is lent to the slot, so any mention of `P`, of a field path that is a prefix or
extension of `P`, or a closure literal (which could capture `P`) is `parse/iter_mut_alias`. Disjoint sibling fields
stay usable. This is what lets the generated Rust use `iter_mut()` (rustc's borrow check accepts exactly this shape)
and keeps `len(P) == E` true without a new invariant. Closures in the body are P16-2 (capture sets are not computed
at parse time).

Frame: the `while` loop havocs `P`, as for any loop that stores into `P`. Facts about the visited part and the frame
of the unvisited part are user invariants (`forall j in index(x)..len(P): P[j] == old(P)[j]`). A generated frame
would be a new proof rule; it is not needed for the hand uses, which state the visited part only.

### 13.3 Code shape

| Form | Generated Rust | Hand Rust |
|---|---|---|
| plain | `for x in a.iter_mut() { *x = ((*x) * 2i64); }` | `for x in a.iter_mut() { *x *= 2; }` |
| rev, `u8` | `for y in b.iter_mut().rev() { *y = ((((*y) as i64) + 1i64)) as u8; }` | `for byte in out.iter_mut().rev() { *byte += 1; }` |
| enumerate | `for (i, x) in a.iter_mut().enumerate() { let i = i as i64; .. }` | `for (i, x) in a.iter_mut().enumerate() { .. }` |
| zip | `for (d, &s) in e.k.iter_mut().zip(src.iter()) { *d = s; }` | `k.iter_mut().zip(ck).for_each(\|(d, &s)\| *d = s)` |

No index and no bound check is emitted. Narrow elements widen on read and narrow on store, as in P4-4. LLVM keeps the
counted loop with indexed loads and stores.

### 13.4 `retain` and `drain` (P16-2)

`vec_drain::<T>(inout v, a, b)` with `requires 0 <= a && a <= b && b <= len(v)`, `ensures len(v) == old(len(v)) - (b -
a)` and the element facts `v[j] == old(v)[j]` for `j < a` and `v[j] == old(v)[j + b - a]` for `j >= a`; Rust
`v.drain(a..b);`, LLVM a `memmove` and a length store. `retain` takes a closure and its result length is not a closed
form; it needs the closure body inlined (P13-3, P15-2 `filter`) and a count fact. Both wait for the owned-element
rules (P6-9).

### 13.5 map `entry` (P16-2)

`entry(k).or_insert(d)` is `map_get_mut` after `map_insert` when absent; the proof form is the existing
`map_contains`/`map_get` facts. It needs a mutable reference result that outlives a statement, which Pruv has only
as a `match` scrutinee today (R-6w-6); design with the P9a-8 accessor scrutinees.

### 13.6 `clone_from` (P16-2)

`a.clone_from(&b)` is `a = clone(b)` with buffer reuse; no hand use was found, so it waits for a workload.

### 13.7 Decisions on the waiting rows

- P4-2, P6-5 (non-scalar elements): not closed; the slot model above covers scalar elements, whose read is a value.
  A non-scalar slot needs a borrowed place binder in the proof; P16-2.
- P6-9 (moves out of owned components): not changed; no P16 form moves an element. P16-2 with `drain`.
- From P15-2: only the iterator head parsing was reused; `map`/`filter`/`collect` stay P15-2. From P14-2: nothing.

## 14. P17 text: integer parse/format and formatting builder (design, 2026-11-30)

### 14.1 Hand uses

A sweep of the hand Rust in bench/ (49 files) found these text forms in product code (bench drivers excluded):

| Form | Hand Rust | Where |
|---|---|---|
| parse decimal `i64` from a `&str` | `t.parse::<i64>().ok()` | claude/handrust lib.rs 175, 190; qwen lib.rs 457, 471; codex.rs 208; opencode.rs 305, 584; json hand_json.rs 410 |
| parse hex digits | `u32::from_str_radix(d, 16)`, `c.to_digit(16)` | claude lib.rs 357; json 356; qwen 569 |
| append decimal | `format!("{}", n)`, `write!(s, "{}", n)` | codex.rs (status lines), opencode.rs |
| append zero-padded | `format!("{:02}", m)`, `{:04}`, `{:06}` of non-negative values, sign written first | m11/m12 `format_iso`, codex.rs 193, opencode.rs 279, 285 |

`usize`/`u32` decimal parse and `{:08x}` appear only in bench drivers. Every formatted value is an integer, a string or
a literal; no hand use formats a user type through `Display`.

### 14.2 Forms

Three catalog functions (G6, SPEC R-6e-28):

- `str_parse_i64(t: str) -> Option<i64>`, no effect. Accepts what `str::parse::<i64>` accepts: an optional single `+`
  or `-`, then one or more ASCII digits, value in `[-2^63, 2^63)`. Empty input, a sign alone, any other byte
  (including a non-ASCII UTF-8 byte, a space, a second sign) and an out-of-range value give `None`. No panic, no
  allocation. `t` may be `subview(t, lo, hi)` (R-6g6-3).
- `string_push_int(s: String, x: i64) -> String ! alloc` appends the decimal text of `x` (`-` first when negative).
- `string_push_int_pad(s: String, x: i64, w: i64) -> String ! alloc` appends `x` zero-padded to at least `w` digits;
  `w` is an integer literal in `1..=19` (else `type/int_text_width`) and `0 <= x` is a call precondition (hand code
  writes the sign itself, then pads the magnitude, 14.1).

Other widths: parse to `i64`, then a range-checked cast of the `Some` value (`u8(v)` proves `0 <= v <= 255`,
`verify/cast_range` otherwise). A width-specific parse
needs narrow type arguments (`Option<u8>` is `parse/small_int_unsupported` until P11); one difference is recorded: hand
`"-0".parse::<u8>()` is an error while the narrowing gives `0`. Width-specific parse, `[u8]` parse, radix 16 and the
`[u8]` buffer writer are P17-2.

### 14.3 Builder

The formatting builder is the chain of string appends that already exists plus the two new ones:
`s = string_push_str(move s, "t="); s = string_push_int(move s, t); s = string_push_char(move s, 10);`. It is typed by
the catalog signatures: a wrong argument type is `type/type_mismatch`, there is no implicit conversion, and each step
appends to the same buffer (no temporary `String`, no hidden allocation besides the growth of `s`; with `--foreign-checks all` the helper also
copies the input and rebuilds the suffix with `format!` to check the postcondition). No macro and no
`Display` trait: the hand uses format only integers, strings and literals, which these functions cover, and a trait
would need P14-2 impls on built-in types and P11 for owned results. `bool` is a `push_str` of a literal.

### 14.4 Proof

`str_parse_i64`: with `n = len(t)`, `st = (n >= 1 && (t[0] == 43 || t[0] == 45)) ? 1 : 0`, `m = n - st` and
`ok = m >= 1 && forall k in st..n: 48 <= t[k] <= 57`, the magnitude is the Horner value of the digits
`p_j = 10 * p_(j-1) + (t[st + j - 1] - 48)`. For `m <= 19` the result is exactly
`ok && mag <= (neg ? 2^63 : 2^63 - 1) ? Some(neg ? -mag : mag) : None`. For `m >= 20` (leading zeros) the verifier
knows `Some(v) ==> ok` and the range of `v`, not its value. The model is a bounded `ite` chain of 19 terms, no
quantified recursion.

`string_push_int(_pad)`: requires `len(s) + 20 <= 2^40`; ensures `len(r) == len(s) + d` where `d` is the sign plus the
digit count (an `ite` over `10^k`, `max(w, digits)` for the padded form), `r[j] == s[j]` for `j < len(s)`, and every
appended byte is an ASCII digit except a leading `-` when `x < 0`. The digit values are not modelled (a division
chain per byte would cost more than the uses need); run tests check the text.

### 14.5 Code shape

| Form | Generated Rust | Hand Rust |
|---|---|---|
| parse | `pruv_g6_str_parse_i64(t)` = `t.parse::<i64>().ok()` (inline helper) | `t.parse::<i64>().ok()` |
| decimal | `pruv_g6_string_push_int(s, x)` = `write!(s, "{}", x)` | `write!(s, "{}", x)` / `format!` |
| padded | `pruv_g6_string_push_int_pad(s, x, 6)` = `write!(s, "{:0pruv_w$}", x, pruv_w = w as usize)` | `write!(s, "{:06}", x)` |

The helpers are `#[inline(always)]` with the catalog precondition check in front under `--foreign-checks` (SPEC run-time boundary checks), as for every G6
shim; `str_parse_i64` has no precondition.

LLVM: since LG-25 (2026-12-04) the two builders lower to `@pruv_i64_text` (digit loop into a stack buffer, then one
append), tested by tests/spec/r6e_28_llvm.pruv / r6e_28_llvm_pad.pruv; the run test tests/spec/r6e_28_text.pruv runs
on both backends. `str_parse_i64` is lowered since SD-LANG-5 (R-6e-28b, a parse loop over the view; runtime
tests/runtime/sdl5_rt_parse_i64.pruv on both backends). P17-1 holds the builders (digit loop into the `u8` buffer).

### 14.6 Decisions on the waiting rows

- SD2-5 (opencode `format_iso`/`format_ext`): the builder now covers the hand shape; the Pruv port in bench/ is
  unchanged (bench/ is read only here), so the row stays open pointing to a port change.
- SD3-11, SD3-12 point to P10/P11, not P17; unchanged.
- From P16-2, P15-2, P14-2, P13-2: nothing is needed by these forms; none taken.

## 15. P18a f64: exact FP (design, 2026-11-30)

### 15.1 Hand uses

The float uses in hand product code (bench drivers and timing prints excluded) are few: a JS Number carried as an
`f64` value or field (bench/l3/req/hand/req.rs 133, 152-153, 165-166, 180, 205; bench/l3/lib/hand/ent_value.rs 166),
a sign test `item.tools > 0.0` (req.rs 772, the G6 row), and an integer test
`x.fract() == 0.0 && x.abs() <= SAFE` followed by `x as i64` (ent_value.rs 235-237, opencode.rs 572 with
`f.is_finite()` in front). `f64::from_bits` appears twice (ent_value.rs 186, m12 hand_life.rs 174); it stayed out of
P18a and came in with SD-LANG-3 (R-6z1-11, section 19.6); `f64::to_bits` stays out (a NaN payload is not observable). No hand use parses or formats an `f64`, calls
`min`/`max`/`clamp`/`floor`/`ceil`/`round` on one, or passes an `f64` across a foreign boundary; bench drivers format
timings with `{:.1}`, which is not product code.

### 15.2 Type and literals

- `f64` is a scalar type (IEEE binary64). Proof sort `FloatingPoint(11, 53)`, one rounding mode RNE, NaN is a value.
  No real-number model and no NaN exclusion (section 5).
- Literal: digits `.` digits with an optional exponent (`1.5`, `0.0`, `2.5e-3`, `1.0E10`), or digits with an exponent
  (`1e3`). A literal is always `f64`; an integer literal is never `f64` (no implicit conversion). The value is the RNE
  rounding of the decimal text (Rust's literal rule); a literal that rounds to infinity is `parse/float_literal`.
  There is no NaN or infinity literal; `0.0 / 0.0` and `1.0 / 0.0` give them. `-x` is negation (`fp.neg`).
- Positions in P18a: locals, parameters, results, `let mut` and assignment, conditions and contracts of a function.
  P18a-2 adds compound positions and signatures (section 16); `type/f64_position` is gone.

### 15.3 Compare, classify, select

- `< <= > >=` are `fp.lt/leq/gt/geq` (false when either side is NaN). `==` is IEEE `fp.eq` (NaN is not equal to
  itself, `0.0 == -0.0`), `!=` is its negation, as in Rust. This is the only equality; z3's structural `=` never
  reaches the surface. `f64` has no `Eq`/`Ord` impl and is not a map key.
- `f64_is_nan(x)` = `fp.isNaN`, `f64_is_infinite(x)` = `fp.isInfinite`, `f64_is_finite(x)` = neither.
- `if` on an `f64` condition result selects exactly (`ite`).
- `f64_min(a, b)` / `f64_max(a, b)` follow Rust `f64::min`/`max`: NaN on one side gives the other, NaN on both gives
  NaN, otherwise the smaller (larger) value, and when `a == b` (only `+0.0`/`-0.0` differ) either one, modelled by a
  fresh boolean choice (the sign of a zero is observable through `1.0 / z`). Encoded as `ite`, never `fp.min/max`
  (z3 leaves those unspecified on zeros in a different way).
- `f64_clamp(x, lo, hi)` is Rust `f64::clamp`: the call obligation `lo <= hi` (false for a NaN bound, Rust panics
  there) is `verify/call_requires`; the value is `t = (x < lo) ? lo : x; (t > hi) ? hi : t`, so a NaN `x` stays NaN.
- `f64_abs(x)` = `fp.abs`, `f64_fract(x)` = `x - trunc(x)` (`fp.sub RNE x (fp.roundToIntegral RTZ x)`), Rust
  `x.fract()`. These two are in because 15.1 found them; `floor`/`ceil`/`round`/`trunc` are not added.

### 15.4 Arithmetic

`+ - * /` on two `f64` are `fp.add/sub/mul/div RNE` with no obligation (IEEE has no trap; infinity and NaN are
values). `%` on `f64` and any mix of `f64` with an integer or `bool` operand are `type/type_mismatch`. A
constant-coefficient form (`x * 0.5`, `v * 0.9 + 0.05`) proves cheaply (spike 80-220 ms). Variable-by-variable
arithmetic compiles and is modelled exactly, but a contract about its result (lerp, midpoint, monotonicity) is P18b:
z3 returns unknown within rlimit 20M and the compiler reports `verify/verify_unknown` with the hint "a contract over f64
arithmetic of two variables needs P18b: clamp the result or branch on f64_is_finite" (this was the P18a state; P18b
proves the forms of section 18 and the hint reads as in 18.7). The result is never modelled
as a real and never assumed non-NaN.

### 15.5 Casts

- `f64(i)` with `i: i64` is `fpSignedToFP(RNE, int2bv(i, 64))`, Rust `i as f64`. Other integer widths go through
  `i64(..)` first (`type/type_mismatch`).
- `i64(f)` with `f: f64` has the obligation `-2^63 <= f && f < 2^63` as FP comparisons with exact constants (false
  for NaN and both infinities), `verify/cast_range`; the value is `fp.to_sbv RTZ` (truncation toward zero). The Rust
  `as` saturation and NaN-to-0 are never relied on. In a contract `i64(f)` is `type/cast_range` (contracts do not
  carry an obligation), and narrow integer casts from `f64` are `type/type_mismatch`.

### 15.6 Parse and format

No hand use (15.1), so `str_parse_f64` and `string_push_f64` are P18a-2 with this design: `str_parse_f64(t: str) ->
Option<f64>` with the grammar of `str::parse::<f64>` (optional sign, decimal digits with optional `.` and exponent,
`inf`/`infinity`/`nan` case-insensitive) and an opaque `Some` value; `string_push_f64(s: String, x: f64) -> String`
appends Rust `Display` (shortest round trip; `NaN`, `inf`, `-inf`, `-0`) with length and prefix facts only. Both need
`Option<f64>` (15.2 positions), so they wait for P18a-2.

### 15.7 Code

- Rust: the type is `f64`, literals print as Rust literals with an `_f64` suffix (`1.5_f64`, `2.5e-3` prints `0.0025_f64`),
  operators print as written, `f64_is_nan(x)` prints `x.is_nan()`, `f64_min(a, b)` prints `a.min(b)`,
  `f64_clamp(x, lo, hi)` prints `x.clamp(lo, hi)`, `f64_abs`/`f64_fract` print `.abs()`/`.fract()`, `f64(i)` prints
  `(i as f64)` and `i64(f)` prints `(f as i64)` after its proof. rustc never contracts `a * b + c` into an FMA and has
  no fast-math, so the generated code computes the modelled IEEE result. Same shape as hand Rust (15.1 shows the
  `x.fract() == 0.0 && x.abs() <= SAFE` then `x as i64` chain).
- LLVM: P18a-1. Every `f64` program is `codegen/unsupported_type` ("f64 (P18a) needs the Rust backend") with an
  llvm_pending row. The lowering will be `double` with plain `fadd/fsub/fmul/fdiv/fneg` (no `fast`, `contract` or
  other fast-math flags, no `llvm.fmuladd`), `fcmp oeq/olt/ole/ogt/oge` and `une` for `!=`, `select` chains for
  min/max/clamp and `fptosi`/`sitofp` after the cast proof.

### 15.8 Proof cost

Every proved form is in the spike's cheap set (compare, classify, select, constant coefficients, cast range
0.4-470 ms, rlimit at most 2.3M except the cast with a division chain, 8M). The rlimit stays 20M. A query over
variable-by-variable arithmetic is reported as in 15.4 within that rlimit; it is never retried with a larger budget.

### 15.9 Decisions on the waiting rows

- G6 (req.rs `turns_of`/`open_steps`): `item.tools > 0.0` needed `f64` as a host record field; P18a-2 closes the
  f64 part (16.6).
- From P17-2, P16-2, P15-2: nothing is needed; none taken.

## 16. P18a-2 f64 remaining forms (design, 2026-11-30)

SPEC R-6z1-4 (round trip), R-6z1-6, R-6z1-7, R-6z1-8. Rust back end only; every new form is
`codegen/unsupported_type` on LLVM (P18a-1).

### 16.1 Compound positions

- Type rule: `f64` is a struct or enum field, an `Option`/`Result` payload, a tuple component, a `Vec` element, the
  payload of a user generic type (no builtin `Box`; the test declares `Box<T>`) and a type argument (generic specialization code `d`). Arrays `[f64]`/`[f64; N]` keep the earlier
  array element rules.
- Proof term: the same FP(11, 53) value inside the datatype; a `Vec<f64>` element is an abstract FP cell read back as
  an FP value, so a NaN stored in a field or a vector reads back as NaN.
- Rust shape: the type as written (`Option<f64>`, `(f64, i64)`, `Vec<f64>`); generic instances are
  `pruv_g6_vec_push__d(mut v: Vec<f64>, x: f64)`. A type holding f64 never derives `Eq`/`Hash`; the other
  derives follow the remaining fields (all-`Copy`: `Clone, Copy, PartialEq`, plus `Debug` when public; a `String`
  field: `Clone, Debug`). Under `--foreign-checks all` the G6 copy checks of `vec_push`, `vec_get`, `map_get` and
  `map_insert` with a payload holding f64 check presence only (a NaN copy is not `==` to itself); tested by the
  `--foreign-checks all` run of r6z1_compound. A contract constructor with an f64 field copies the value as is
  (r6z1_ctor). LLVM reports a nested f64 (an unused struct field, an `Option<f64>` parameter) as
  `codegen/unsupported_type` too (r6z1_llvm_field, r6z1_llvm_param).
- Reject codes: `==`/`!=` on a non-`f64` type holding an f64 (any depth), in code and in contracts, is `type/eq_type`
  (Rust `PartialEq` in code, z3 structural `=` in the proof: they differ on NaN and on the two zeros). A generic
  callee that compares its type parameter with `==` instantiated with a type holding f64 (f64 itself included) is
  `type/eq_type`. An f64 map key or set element, or a builtin holder of one (`Option<f64>`, r6z1_key_option), is `type/f64_key`;
  a user type holding an f64 is `type/foreign_owned_type`.

### 16.2 Trusted, foreign and host signatures, host records

- Type rule: host entries take and return f64, records and enums with f64 fields, `Vec<f64>` (read or `take`),
  `inout` records; trusted rust fns and structs carry f64 parameters, results and fields.
- Proof term: a trusted result is an unconstrained FP value beyond its `ensures` (NaN included).
- Rust shape and host ABI (Rust host): `f64` by value, `&Vec<f64>` for a read parameter, `Vec<f64>` for `take`,
  `&mut Rec` for `inout`; a record is the public Rust struct itself.
- Reject codes: none new; the C host ABI of P12 does not carry f64 (P18a-1 with LLVM).

### 16.3 Parse and format

- `str_parse_f64(t: str) -> Option<f64>`: Rust `t.parse::<f64>().ok()`. Proof: `None` for empty text, a lone sign
  or a non-ASCII byte; `Some(v)` with `v` opaque for an optional sign and one or more ASCII digits; anything else is
  unknown (Rust also accepts `inf`, `NaN`, `1e3`, `.5`). The decimal rounding is not modelled.
- `string_push_f64(take s: String, x: f64) -> String ! alloc`: `write!(s, "{}", x)`. Proof: requires
  `len(s) + 400 <= 2^40`, `s` is a prefix of the result, 1 to 400 bytes are added, exactly 3 for NaN and `+inf`
  and 4 for `-inf` (Display has no exponent: `1e21` prints 22 digits, the longest finite output is about 330 bytes).
- `str_parse_f64` reads a text view (`str`); `string_push_f64` takes the `String`.
- Reject codes: a verify failure (`verify/ensures`) for claims about the parsed value or a wrong length.

### 16.4 Round trip

- `i64(f64(m))` with `m` an i64 variable or literal folds to `m` under `-2^53 <= m <= 2^53` and to the old cast term
  otherwise; the `cast_range` obligation becomes `small || old`, so inside the range it is discharged and outside
  it the ordinary range check must still pass (`m` near `2^63` stays `verify/cast_range`). The plain query mixed int2bv/bv2int with FP and was
  `verify_unknown` at rlimit 20M (4.4 s); the fold proves in rlimit 56 (cast_range) and 89 (ensures). `2^53 + 1`
  keeps the rounded value (`2^53`) and refutes `result == n`.

### 16.5 Proof cost (z3 -st per obligation, rlimit 20M)

| Program | Max rlimit | Time |
|---|---|---|
| r6z1_compound (889 obligations) | 213 | <= 0.05 s each, 4.5 s total |
| r6z1_text | 1252 | <= 0.05 s each |
| r6z1_host | 62 | <= 0.02 s each |
| r6z1_round | 89 | 0.01 s |
| r6z1_g6_turns | (trace dump needs the rlib) | pruvc wall 0.06 s |

### 16.6 G6: req `turns_of` tools decision

Hand req.rs 772 `imported_tools: if item.tools > 0.0 { Some(item.tools) } else { None }` (ExternalTurn 175
`tools: f64`, Turn 198 `imported_tools: Option<f64>`). Pruv form (tests/spec/r6z1_g6_turns.pruv) generates

```rust
fn pruv_m_f_1_14_imported_tools(tools: f64) -> ::std::option::Option<f64> {
    if (tools > 0.0_f64) { return Some::<f64>(tools); }
    return None::<f64>;
}
```

the hand expression as a function; NaN, `0.0` and `-0.0` give `None` (tested). Port edits for the req port
(bench is read only in this bundle; apply with the next port run):

- bench/l3/req/port/port.pruv 735-738 `rq_ext_tools_pos(k) -> bool`: becomes `rq_ext_tools(k) -> f64`.
- port.pruv 770-774 `TurnRec { .. tools: bool }`: becomes `tools: f64, has_tools: bool`.
- port.pruv 852 `let tools: bool = rq_ext_tools_pos(k);`: becomes `let tools: f64 = rq_ext_tools(k);` with
  `has_tools: tools > 0.0` in the record.
- bench/l3/req/port/host.rs 113 `TurnRec`, 131 `rq_ext_tools_pos` (returns `x.tools > 0.0`): return `x.tools`.
- host.rs 151 `imported_tools: t.tools.then_some(x.tools)`: becomes `t.has_tools.then_some(t.tools)`.

An `Option<f64>` field of a trusted host record stays the P12 optional-field row, hence `has_tools`.

### 16.7 Generated against hand Rust

| Form | Hand | Generated |
|---|---|---|
| tools decision | `if item.tools>0.0 {Some(item.tools)} else {None}` | the same in a function (16.6) |
| parse | `s.parse::<f64>().ok()` | `t.parse::<f64>().ok()` |
| format | `write!(s, "{}", x)` | `{ use ::std::fmt::Write as _; let _ = ::std::write!(s, "{}", x); }` |
| host vector | `fn total(v: &Vec<f64>) -> f64` | `pub fn total(v: &::std::vec::Vec<f64>) -> f64` |
| round trip | `(n as f64) as i64` | `(((n) as f64) as i64)` |

### 16.8 Left (P18a-3)

- `Option<f64>` fields of trusted host records (with the P12 optional-field row) and applying 16.6 to the bench port.
- Proof of the parsed value (decimal rounding) and of the Display digits; `inf`/`NaN`/exponent texts in the parse model.
- Round trips through expressions other than a variable or literal (done in P18b, R-6z1-10).
- `[f64]` arrays and fixed arrays of f64 (done in P18a-3, 16.9).
- Audit leftovers (optional findings, not required): a `Result<f64>` NaN case in r6z1_compound; a test for
  `i64(f64(m))` near `2^63` (`verify/cast_range`); tests for the `str_parse_f64` Some/None tags and its
  `call_requires`; more `eq_type` reject shapes (tuple, enum, `Result`, nested, `!=`); a confirm audit of the
  P18a-2 audit fixes was not run (2 h cap). All done in P18a-3 (16.9), except the parse/Display proof, other
  round trips and the req port edit (16.10).

### 16.9 P18a-3 design (2026-11-30)

Rust back end only; every form below is `codegen/unsupported_type` on LLVM (P18a-1, unchanged).

**Option<f64> host record field (R-6z1-7, R-6d-4).**
- Type rule: a `trusted rust struct` field may be `Option<f64>` (also `f64`, P18a-2). `Option` of any other payload
  stays `type/foreign_signature` ("field n of type ..."): P12 has no optional-field row, and hand req only needs
  `Turn.imported_tools: Option<f64>` (req.rs 198).
- Proof term: the field is the ordinary `Option` datatype over the FP64 sort (as for any `Option<f64>`, 16.1), so a
  `Some(NaN)` field reads back as NaN; no new axiom.
- Rust shape and host ABI: the host type is used as is (`use ::crate::Path as Name;`), the field is
  `pub imported_tools: Option<f64>` in the host crate, the same layout as hand req.rs; construction is
  `Name { .., imported_tools: imported }` (tests/spec/r6z1_host_opt.pruv, `gen_contains`).
- Reject: `Option<i64>` field `type/foreign_signature` (tests/spec/r6z1_host_opt_field.pruv). A trusted rust fn
  still cannot return a host record (R-6d-4, unchanged).
- Port (16.6): the req port cannot take `imported_tools: Option<f64>` in this bundle: bench/l3/req/port/scenario.rs
  includes port/host.rs (line 8) and reads `TurnRec.tools` and the `ext_tools_pos` fact (lines 191, 212; fixture
  facts 643, 678), and scenario.rs is outside the paths of this bundle, so bench/l3/req/test_impl.py could not pass
  with the edit. The port edit moves to P18a-4 (16.10).

**f64 arrays `[f64]` and `[f64; N]` (R-6z1-6, implemented).**
- Type rule: `[f64]` is the generic array `array<f64>` (`mk_array`, as `[T]` for `T: Element`), `[f64; N]` a fixed
  array of `f64`; read `a[i]`, `len(a)`, `for x in a`, the P15 iterators as for `[i64]`, and `inout` element write
  `a[i] = x`, `alloc(n, v)`, fixed literals `[x, y, z]`. `==` on a whole array keeps its present reject
  (`type/eq_type` for `[f64]`, `type/fixed_array_operation` for `[f64; N]`); `arr_sort`, `arr_binary_search` and the
  contract `sorted` are `type/sort_elem` (R-6z2, no total order), so no sorted-array fact ever meets a NaN.
- Proof term: `Elem::Abs` with element type `f64`, an `Array Int FP64` with the usual `len` (the Vec<f64> path,
  16.1); index obligations unchanged (`0 <= i < len`); a written NaN stays NaN; no `Elem::I64` fallback (the
  present `GArray` branch with an owner-less element falls to `Int`, which would be a wrong model, so every
  `owner.is_some()` test that picks `Elem::Abs` must also take `f64`).
- Rust shape: `&[f64]` parameter, `::std::vec::Vec<f64>` owned, `[f64; N]` fixed, element write `a[i] = x` with the
  elided bounds check of the proved index as for `[i64]`; a `pub` entry takes `&[f64]` and its runtime `requires`
  reads elements as `f64`. The shared prelude is unchanged (the `--no-verify` `alloc` of `f64` is inlined).
  Generated (tests/spec/r6z1_arr.pruv): `for &x in a.iter() { s = (s + x); }` and
  `{ let pruv_i: usize = (0i64) as usize; let pruv_x: f64 = (z / z); unsafe { *a.get_unchecked_mut(pruv_i) = pruv_x; } }`.
- Tests: r6z1_arr (accept, three run modes, NaN write read back `!=` itself), r6z1_arr_index (`verify/index_oob`),
  r6z1_arr_sort (`type/sort_elem`), r6z1_arr_llvm (`codegen/unsupported_type`); after the end audit:
  r6z1_arr_more (`enumerate`, `zip`, `for` over `[f64; N]`, `[x; N]`, a loop that writes NaN under a quantified
  invariant, a struct field write, a `[f64; N]` argument to a `[f64]` parameter), r6z1_arr_sorted and
  r6z1_arr_search (`type/sort_elem`), r6z1_arr_alloc_neg (`--no-verify` negative length stops the program),
  r6z1_map_updated_rec (`type/eq_type` for a struct value holding f64).
- End audit fixes: the `[f64; N]` to `[f64]` borrow was `type/type_mismatch` (gtype.rs `key_is_fixed_borrow` took
  only element-less legacy arrays), now allowed; a checker special case named a builtin `arr_contains` that does
  not exist, removed (it is `type/unknown_fn` for every array).

**Parse value and Display digits (R-6z1-8): stay unspecified.** A sound model of the parsed value as
`to_fp RNE (to_real (str.to_int t))` over a symbolic digit text was measured with z3 at rlimit 20M: "the value
is >= 0 and not NaN" for any digit text was `unknown` (canceled) after 8.99 s, and "the value is < 10000" for
at most 4 digits was `unknown` after 26.65 s. Display digits would need the shortest round-trip digit search, a
larger model. Both exceed the budget, so the value in `Some` stays an opaque `f64` and `string_push_f64` keeps its
length facts only; `inf`, `NaN`, exponent and dot texts stay unknown.

**Confirm audit of the P18a-2 audit fixes.** A1..A8 closed except two: the error table row of `type/f64_key`
now names builtin types holding an `f64` (`Option<f64>`), and `map_updated` with a value type holding an `f64` is
`type/eq_type` (its proof is identity, its `--no-verify` requires check Rust `==`; NaN and `-0.0` differ), also
through a generic callee (tests r6z1_map_updated, r6z1_map_updated_generic).

**Audit leftovers (tests only, no rule change).** `Result<f64>` NaN payload (r6z1_result_nan), `i64(f64(m))` with
`m == i64::MAX` is `verify/cast_range` (r6z1_round_top), the decided `str_parse_f64` tags (r6z1_text_tags),
`string_push_f64` `verify/call_requires` (r6z1_text_requires), `type/eq_type` on a tuple, enum, `Result`, nested
struct and `!=` on `Option` (r6z1_eq_tuple, _enum, _result, _nested, r6z1_ne_option).

### 16.10 Left (P18a-4)

- f64 arrays on LLVM (P18a-1) and host-record fields of type `[f64]`.
- The req port edit of 16.6 with `imported_tools: Option<f64>` decided in Pruv: needs bench/l3/req/port/scenario.rs
  (lines 191, 212) and its fixture facts to change with port.pruv/host.rs, outside this bundle's paths.
- `Option` payloads other than `f64` in host records (with a P12 optional-field row).
- Parse value and Display digits (16.9 measured cost, unspecified, 18.6); round trips through other expressions are
  done in P18b (R-6z1-10).

## 17. P19 search and sort (design, 2026-11-30)

SPEC section 6z2, rows R-6z2-1..3. Rust back end only; every form is `codegen/unsupported_type` on LLVM (an
llvm_pending row, P19-1). Hand Rust (bench/l3) uses `binary_search(&x).is_ok()` once (a test harness), no
`partition_point`, `sort_unstable`/`sort` on integer vectors, `sort_by_key`/`sort_unstable_by_key` with a field or
lookup key, and no `dedup`; the first cut covers the integer array forms below.

### 17.1 `sorted(a)` (R-6z2-1)

- Type rule: contract-only `sorted(a) -> bool` for `a: [i64]`, `[u8]` or `[u16]` (a parameter, a local, a field
  place, `old(a)`). Any other operand, `Vec<f64>` included, is `type/sort_elem` (f64 has no total order: NaN). In code
  it is `type/contract_only`.
- Proof term: one quantifier with two bound integers and the multipattern `{a[i], a[j]}`:
  `forall i, j. 0 <= i && i <= j && j < len(a) ==> a[i] <= a[j]`. The bound names are fixed (`sorted!i`, `sorted!j`),
  so `sorted(a)` written in a `requires`, an `ensures`, an invariant and the built-in pre- and postconditions below
  is the same z3 term; a caller that knows `sorted(a)` proves a callee's `requires sorted(a)` by syntactic identity,
  without instantiation.
- Rust shape (runtime contract checks, `--no-verify` or kept contracts): `a.windows(2).all(|w| w[0] <= w[1])`.

### 17.2 `arr_binary_search(a, x)` (R-6z2-2)

- Type rule: `arr_binary_search(a, x) -> Result<i64, i64>` in code, `a: [i64]/[u8]/[u16]` read (not moved), `x` the
  element type (`i64` for a narrow array, with the element range obligation `verify/elem_range`).
- Call obligation (`verify/call_requires`): `sorted(a)`.
- Result facts: `is_ok(r) ==> 0 <= ok_val(r) < len(a) && a[ok_val(r)] == x`;
  `!is_ok(r) ==> 0 <= err_val(r) <= len(a) && (err_val(r) > 0 ==> a[err_val(r) - 1] < x) &&
  (err_val(r) < len(a) ==> x < a[err_val(r)])`. With duplicates any matching index may come back (as in Rust).
- Rust shape: `a.binary_search(&x).map(|i| i as i64).map_err(|i| i as i64)` (`&(x as u8)` for `[u8]`).
  `partition_point` has no hand use and moves to P19-2.

### 17.3 `arr_sort(inout a)` (R-6z2-3)

- Type rule: a whole statement; `a` is an `inout` place of type `[i64]/[u8]/[u16]` (the rules of `copy_within`:
  a `let mut` local, an inout parameter or a field place).
- Proof term: a fresh array `a'` with `len(a') == len(a)`, `sorted(a')`, the narrow element domain, and a
  permutation given by two fresh witness functions `p, q` (one pair per call):
  `forall k {a'[k]}. 0 <= k < n ==> 0 <= p(k) < n && a'[k] == a[p(k)] && q(p(k)) == k` and
  `forall k {a[k]}. 0 <= k < n ==> 0 <= q(k) < n && a[k] == a'[q(k)] && p(q(k)) == k`.
  `p` and `q` are inverse bijections of `0..n`, so this is exactly "a' is a permutation of a"; there is no
  multiset or count term. Every element fact over `a` reaches `a'` through `p`, and membership through `q`.
- Rust shape: `a.sort_unstable()` (an integer sort is stable up to equal values, so `sort` is never needed).
- Reject codes: as `copy_within` for the place; `type/sort_elem` for another element type.

### 17.4 LLVM (in R-6z2-3)

`sorted`, `arr_binary_search` and `arr_sort` anywhere in a program (code or contract) are `codegen/unsupported_type`
"search and sort (P19) needs the Rust backend" on LLVM (a scan like the f64 one, before lowering).

### 17.5 Left for P19-2

`partition_point`; `sort_by_key`/`sort_by` with a P13 closure and `dedup`; `Vec<T>` receivers; an `Ord` generic
form; a user-level permutation predicate in contracts. LLVM lowering of the three forms is P19-1.
Why not in P19: a closure literal is allowed only at a closure-kind parameter of a user function (R-6y-3), so a
builtin cannot take one yet, and under R-6y-5 a closure call returns an arbitrary value on each call, so "sorted by
key" has no stable key to state. `sort_by_key` needs either closure arguments at builtins plus a pure-key fact
(P13-2 inline facts) or a named key `fn`; `partition_point` needs the same for its predicate.

### 17.6 Result (2026-11-30)

- Storage: `sorted`, `arr_binary_search` and `arr_sort` pin their array argument to i64 storage (any builtin
  outside the storage plan's list does), so a refined `[i64 | 0..=255]` keeps `Vec<i64>`. The search codegen
  still handles a narrowed layout (an out-of-range value is `Err(0)` or `Err(len)` with no cast).
- Proof cost (z3 rlimit-count per obligation, worst of each test): `sorted` 160 (r6z2_sorted_accept, 24
  obligations, 0.16 s), search 242 (r6z2_search_ok, 0.08 s), sort 290 (r6z2_sort_caller, 0.05 s), the run sample
  1888 (163 obligations, 1.0 s).
- Generated Rust: `a.binary_search(&pruv_x).map(|pruv_i| pruv_i as i64).map_err(|pruv_i| pruv_i as i64)` and
  `a.sort_unstable();`; hand Rust uses `binary_search` once (bench/l3/budget/harness.rs) and `sort_unstable` on
  integer `Vec`s.

## 18. P18b f64 range contracts (design, 2026-11-30)

SPEC R-6z1-9 (front-end FP facts), R-6z1-10 (round trip of an i64 expression). Rust back end only; every f64 program
stays `codegen/unsupported_type` on LLVM (P18a-1, unchanged). Measured basis: work/p18_spike/REPORT.md (plain FP64
queries over variable-by-variable arithmetic exceed rlimit 20M and 60 s under every tactic).

### 18.1 Idea: abstract attempt with facts, then the exact query

- Every f64 `+ - * /` whose two operands are both non-constant (the P18a `fp_var_arith` shape) and every `f64(i)` cast
  whose evaluated integer term is not a z3 numeral is registered (a cast of a constant, including
  a `let` bound to a literal, stays the exact constant) as a term `t` with a fresh FP64 constant `v_t`; a midpoint `fl(s / 2.0)`, `fl(s * 0.5)` or `fl(0.5 * s)` of a
  registered sum `s` is registered too. The exact encoding is unchanged: values, path
  conditions and obligations still carry the bit-level term `t`.
- At each registration the front end adds facts about `t` (18.2). A fact is a closed implication over the term and its
  operands; it holds for every IEEE input (NaN, both infinities, both zeros, subnormals, ties-to-even), so it is
  implied by the exact definition of `t`.
- A proof obligation in a function with registered terms first runs one abstract attempt: path condition, guards,
  facts and `not ob`, with every registered `t` replaced by `v_t` (z3 `substitute`, outermost match first; nested terms
  become nested constants). The attempt has its own rlimit 4M. `unsat` is a proof: any model of the exact query gives
  a model of the abstract one (`v_t := t`, facts hold), so the abstraction only drops information.
- Anything else (sat, unknown) falls back to the existing exact stages (0, 1, 2) with rlimit 20M, byte-identical to
  P18a queries: a false contract still gets the exact counterexample or `verify/verify_unknown`; a model of the
  abstract attempt is never reported (it may be spurious, spike `lerp2_range_lemma`).
- Functions without registered terms run exactly as before (no extra attempt, same trace).

### 18.2 Fact rules (each premise missing: no fact)

Notation: `fin(x)` = not NaN and not infinite, `nn(x)` = not NaN, `<=`/`>=` are IEEE `fp.leq`/`fp.geq` (false on NaN,
`-0.0 == 0.0`), `v = fl(x op y)` RNE.

| Rule | Premise | Fact | Evidence |
|---|---|---|---|
| nan | `x` or `y` NaN | `v` NaN (+ - * /) | z3 Float64 unsat 0.01 s |
| notnan | `fin(x)`, `fin(y)` (and `y != 0` for `/`) | `nn(v)` | z3 Float64 unsat <= 2.1 s |
| range | `fin`, `abs <= 2^1022` both (+ -), `abs <= 2^511` both (*) | `fin(v)` | z3 Float64 (work/p18b/range_check.py) |
| add_order | `y >= 0` (resp. `y <= 0`), `nn(v)` | `v >= x` (resp. `v <= x`); same with `x`, `y` swapped | z3 Float64 unsat 0.2 s |
| sub_order | `y >= 0` (resp. `y <= 0`), `nn(v)` | `v <= x` (resp. `v >= x`); `x >= y`, `nn(v)` gives `v >= 0` | z3 Float64 unsat <= 0.7 s |
| mul_sign | `x >= 0`, `y >= 0`, `nn(v)` | `v >= 0` | z3 Float64 unsat 0.05 s |
| mul_unit | `0 <= x <= 1`, `y >= 0`, `nn(v)` | `v <= y` (and swapped) | z3 FP(3,4)/(4,6)/(5,11) unsat; Float64 > 60 s |
| div_sign | `x >= 0`, `y > 0`, `nn(v)` | `v >= 0` | z3 Float64 unsat 0.8 s |
| mono | two terms `v1 = fl(a op c)`, `v2 = fl(b op c)` with the same `c` term (or same left term `c` for `c - a`): `a <= b`, `nn(v1)`, `nn(v2)`; for `*` also `c >= 0`, for `/` `c > 0` (strict: `c = -0.0` reverses the order, z3 FP(3,4) cex `a = -inf`, `b = 0.1875`, `c = -0.0`) | `v1 <= v2` (`c - a` gives `v1 >= v2`); `+`, `*` also match the swapped operand | z3 FP(3,4)/(4,6) unsat, FP(5,11) unsat for + and -, `*`/`/` 120 s unknown at FP(5,11) |
| midpoint | `m = fl(fl(a + b) / 2.0)` or `* 0.5`: `fin(a)`, `fin(b)`, `fin(a + b)` | `a <= b` gives `a <= m <= b`, `b <= a` gives `b <= m <= a` | z3 Float64 unsat 41.9 s |
| cast | `f64(i)`, `i` in i64 range | `fin(v)`, `-2^63 <= v <= 2^63`, `i >= 0` gives `v >= 0`, `i <= 0` gives `v <= 0`; two casts with both `i`, `j` in i64 range and `i <= j` give `v_i <= v_j` | z3 Float64 unsat (fin, range, sign); monotone: Float64 60 s unknown, sbv8/16/24/32 into FP(3,4)/(4,6)/(5,11)/(8,24) unsat |

The order and monotone rules are rounding monotonicity (`x <= y` in the reals gives `fl(x) <= fl(y)`, and `fl(z) = z`
for a float `z`): the real result is on the claimed side of a float, so its rounding is too. Where z3 cannot finish on
Float64 the rule is checked by bit-blasting on three smaller IEEE formats (work/p18b/facts_check.py); the argument is
format-independent.

Not facts (false; given as counterexamples, tests must reject):
- midpoint without `fin(a + b)`: `a = b = -1.4222425261293931e308`, `a + b = -inf`, `(a + b) / 2.0 = -inf < a`.
- lerp upper bound `a + t * (b - a) <= b` for finite `a <= b`, `t` in [0, 1]: `t = 1.0`, `a = 1.0436096431476471e-14`,
  `b = 3.2483178991742583`: `b - a` rounds up and the result is `3.2483178991742587 > b`. Only the lower bound is
  promised: `a <= a + t * (b - a)` when `fin(a)`, `fin(b)`, `a <= b`, `0 <= t <= 1` and `fin(b - a)` (derived from
  sub_order, notnan, mul_sign, mul_unit, add_order; z3 Float64 checks the lower bound directly in 9.4 s). Users clamp
  the result (`f64_clamp(r, a, b)`) for the upper bound, as hand Rust does.
- `x / c` monotone for `c >= 0`: `c = -0.0` (counted as `>= 0`) flips the sign of both results.

### 18.3 Where premises come from

No separate analysis: premises are the path condition. `requires f64_is_finite(a)`, `requires 0.0 <= t && t <= 1.0`,
an `if f64_is_finite(x)` branch, a `f64_clamp` result (exact `ite` over its bounds), loop invariants and earlier facts
are all in the abstract query, so z3 chains implications over FP constants and comparisons only (no bit-level
arithmetic). A fact whose premise does not hold in the query is inert.

### 18.4 Query cost and limits

- Abstract attempt: rlimit 4M per obligation (target under 0.5 s); the exact stages keep rlimit 20M (15.8). A proved
  obligation costs one abstract attempt; an unproved one costs the abstract attempt plus the P18a exact stages.
- Facts are generated per registration; the pairwise mono rule only for terms with the same op and a shared operand
  term, at most 64 term pairs per function, shared by arithmetic and cast pairs, two implications each (later pairs are dropped; dropping facts is sound).
- Measured per form in 18.7.

### 18.5 Mixed Int/FP

- `i64(f64(e))` for any i64 expression `e` (not only a variable or literal): folds to `e` under `-2^53 <= e <= 2^53`
  (16.4 extended, R-6z1-10). The int term of `e` is taken from the `f64(..)` call that produced the FP value (no
  second evaluation of `e`, so a call in `e` is not evaluated twice).
- Cast facts (18.2 `cast`) let a contract compare an f64 of an i64 with other f64 values without `int2bv` in the
  abstract attempt.
- f64 sums of i64 values in a loop (`abs(s) <= f64(i) * max`, exact below 2^53): not provable from these facts (the
  step needs exact integer arithmetic in FP: `fl(f64(i) * m) + m == fl(f64(i + 1) * m)` with an exact-integer domain).
  P18b-1.

### 18.6 Parse value and Display digits

Stay unspecified (16.9 measured cost: 8.99 s and 26.65 s unknown at 20M). A fact form `parse(display(x)) == x` needs
both functions' texts linked through the string model (the appended bytes of `string_push_f64` as the input of
`str_parse_f64`), a new string-level axiom with no cheap check; the one-ulp interval of a parsed decimal needs the
decimal value as a real, the measured cost. No hand use (15.1). Kept out; no P18b-1 row unless a hand use appears.

### 18.7 Reject codes, hints, tests

- No new codes. A contract the facts cannot prove keeps the P18a outcome: `verify/<code>` with the exact
  counterexample when z3 finds one, else `verify/verify_unknown`. The hint becomes "a contract over f64 arithmetic of
  two variables was not proved by the P18b facts or the exact query (RUST_PARITY 18): require f64_is_finite and
  ranges of the operands, clamp the result or branch on f64_is_finite" (end audit: the earlier wording "proved from
  P18b facts only" contradicted the exact fallback).

### 18.8 Debate (Codex gpt-6.2-astra, high, 2026-11-30)

Opposing review of 18.1-18.7 (work/p18b/debate.md). No counterexample to a rule under its stated premises (21
boundary values: NaN, both infinities, both zeros, least subnormal, largest finite, rounding ties).

Accepted:
- `cast` pairwise rule: both integers must be in i64 range in the premise (`int2bv(64)` reads `2^63` as `-2^63`, so
  `0 <= 2^63` alone would give a false fact). Applied in 18.2.
- `notnan` for `/` excludes both zeros of the divisor (`not fp.isZero(y)`), not only `y != 0.0` by value.
- Substitution soundness: only closed terms are registered (operands built from free constants); a term inside a
  quantifier body carries bound variables and is not matched, so the `v_t := t` model extension argument holds.
  Operands are matched by AST identity, never by `fp.eq` (`+0`/`-0` and NaN differ).
- midpoint: the `* 0.5` form and the reversed end points (`b <= a`) are tested like `/ 2.0`.
- Premises from `Vec<f64>`/struct fields and loop accumulators are not assumed: tests read a field and branch, and a
  loop invariant restores the range each iteration; integer-exact sums stay P18b-1.
- Record measured abstract/exact times per form (18.9) instead of the 0.5 s target only.

Rejected:
- Selecting monotone pairs by back-tracing the goal instead of the first 64: hand forms have at most a few shared
  operands per function; the cap only drops facts (sound) and a back-trace pass is new machinery with no measured need.
- Skipping the abstract attempt for obligations independent of the registered terms: values bound by `let` are the
  terms themselves, so a syntactic independence test misses most uses; the cost is measured instead (18.9).

### 18.9 Measured (pruvc wall time, 2026-11-30, release build)

| Form | Test | Before (P18a) | After (P18b) |
|---|---|---|---|
| mono `+ - * /`, range, sign, field branch | r6z1_facts | unknown, 15.9 s | proved, 0.06-0.09 s |
| midpoint `/ 2.0`, `0.5 *`, bisection loop | r6z1_mid | unknown, 14.0 s | proved, 0.43 s |
| lerp lower bound + clamp | r6z1_lerp | unknown, 3.0 s | proved, 0.19 s |
| round trip of an expression, cast order | r6z1_round_expr | unknown, 11.3 s | proved, 0.05 s |
| lerp upper bound (false) | r6z1_lerp_hi | verify_unknown, 1.1 s | verify_unknown, 2.4-2.7 s |
| midpoint without finite sum (false) | r6z1_mid_range | - | `verify/ensures` with counterexample, 0.12 s |
| `/` with divisor `>= 0.0`, `a < 0 < b` (false) | r6z1_div_zero | - | `verify/ensures`, counterexample `c = -0.0`, 1.0 s |
| 2^53 + 1 round trip (false) | r6z1_round_expr_over | - | `verify/ensures`, 0.8 s |
| ratio contract (P18b boundary) | r6z1_p18b | verify_unknown, 5.1 s | verify_unknown, 5.9 s |

The 66 R-6z1 tests that existed before P18b: 9.70 s in total before, 9.65 s after; none slower by more than 20%
(r6z1_llvm was 0.42 -> 0.57 s until the cast range fact `-2^63 <= v <= 2^63` was added; now 0.04 s). A false
contract pays the abstract attempt (rlimit 4M) on top of the unchanged exact stages.

### 18.10 Left (P18b-1)

- f64 sums of i64 values in a loop (18.5): needs an exact-integer FP domain fact.
- Parse value and Display digits stay unspecified (18.6); no row unless a hand use appears.
- End audit optional findings: abstract constants are named `fp_term!N` per function (sound because one query only
  holds one function's assertions; switch to fresh constants if queries ever mix functions); the mono facts and the
  swapped mul_unit fact have no direct Float64 proof (small formats plus the format-independent argument, 18.2).


## 19. SD-LANG (2026-11-30)

Bundle SD-LANG closes language gaps that block the per-piece hand-Rust shape reset (SHAPE-DIFF-4 rows). Each item:
rule, reject codes, proof story, LLVM status.

| Item (rows) | SPEC row | Rule | Rejects kept | Proof story | LLVM |
|---|---|---|---|---|---|
| 1 (row 19) | R-6d-3b | a `String` place (local, field, field of a `Vec<T>` element) is lent to a Pruv `str` parameter like Rust `&s` | moving the place in the same call (`type/foreign_borrow`); any `inout` argument in the call, also of another place, keeps `type/type_mismatch` | a read borrow for the call; the callee sees the bytes and length | done: passes `{data, len}`, no copy |
| 5 (row 6b, SD2-6) | R-6e-12c | `take` of a non-generic, non-recursive struct whose fields are R-6e-1 owned fields (`String`, `Vec`/`VecDeque`/`HashMap` of plain value elements), `[i64]`/`[u8]`/`[u16]`, plain values, `Vec`/`VecDeque` of `i64`/`bool`/owned aggregates, owned aggregates, or such structs | use after `take`, moving a borrowed or read parameter, `return move c.f` (`type/foreign_move`; `let s = move c.f` moves the field as for an owned local); recursive structs, generic struct instances, structs with `HashSet` / `[bool]` / `str` / `Vec<recursive enum>` fields stay `type/foreign_move` (an R-6e-1 owned aggregate keeps its own `take` rule) | the callee owns an immutable value; the move is zero-cost and the source is dead afterwards | done (LG9 take path) |
| 6 (row 2b, SD2-2) | R-6p-5a | in contracts a comparison may mix `usize` and `i64` operands | in code, and arithmetic on mixed operands, `type/type_mismatch`; a `usize` pred parameter `type/pred_signature` | both are unbounded integers with range facts; runtime `requires` checks compare in `i128` (zext / sext) | done (same i128 path) |
| 4 (rows 12, part of 11/18, SD3-12) | R-6t-4a | `copy_range` writes into a mutable `[T; N]` place (`T` `i64`/`u8`/`u16`) | `[bool; N]`, `copy_within` / `arr_push` on a fixed local, other element types, const-generic `[T; N]` `type/type_mismatch`; `arr_sort` `type/sort_elem`; `copy_within` on a fixed field, immutable local `type/inout_argument` | `len(d) == N`; same obligations and post-state as a `[T]` destination | done (place address + constant `N`, memcpy / memmove) |

### 19.1 SD-LANG-1 (left)

- Rows 13/15 (SD3-13): owned `String` as a type argument (`Option<String>`, `Result<Option<String>, ()>`); research
  (Codex) mapped the payload move rules (`foreign.rs` consume_payload) and the LLVM `{i1, L(T), {ptr,i64,i64}}`
  layout; not implemented in the cap.
- Rows 7/9 (SD3-7, SD3-9): `u16` / `[u16]` type arguments (`Option<u16>` as `{i1, i16}` in LLVM with zext into
  contracts; `HashMap<[u16], i64>` keys); the verifier already carries `wf` of a `Some` payload.
- Rows 11/18 (SD3-11): lending a fixed `[u8; N]` place as a mutable `[u8]` parameter (only when the parameter is not
  in `resize_params`) and binding a fixed result to a `[u8]` local (an owned copy, `alloc` effect).
- Row 2b remainder: `usize` pred parameters (`type/pred_signature`).
- Rows 1/10: `for ch in s.chars()`, `for u in s.encode_utf16()`.
- Row 4 (SD2-4): `div_euclid` / `rem_euclid` on `i64` (divisor != 0, out-of-range arithmetic obligation for
  `i64::MIN` / -1).

### 19.2 SD-LANG-1 (2026-12-01)

| Item (rows) | SPEC row | Rule | Rejects kept | Proof story | LLVM |
|---|---|---|---|---|---|
| 1 (rows 13/15, SD3-13) | R-6e-29 | `Option<String>`, `Result<String, E>`, `Result<Option<String>, E>` as local, parameter and result types, and `Option<String>` as a non-generic struct field type (the record is then `Clone`, not `Copy`), built with explicit type arguments; owned like the LG11 E2 `Result<T, String>` (the constructor moves, `match` consumes and moves the payload into the binder) | use after a move, matching a read parameter (`type/foreign_move`); `Option<Option<String>>`, generic arguments, enum payloads (also named payload fields), `Result` struct fields, collection elements (`type/foreign_owned_type`); `Option<str>` (`type/type_argument`) | the verifier sees an Option / Result of a `String` value; the ownership pass rules out reuse | `codegen/unsupported_type` (llvm_pending) |
| 4 (row 2b remainder) | R-6p-5b | `usize` parameters of a pred / contract-expanded function | an `i64` argument and mixed arithmetic (`type/type_mismatch`); `inout` / `take` parameters stay `type/pred_signature` | expansion substitutes the argument as written; a variable argument brings its `usize` range fact, an expression argument (`k - 1`) brings none, so callers prove it | done (expanded on both backends) |
| 6 (row 4, SD2-4) | R-6p-5c | `div_euclid(a, b)` / `rem_euclid(a, b)` on `i64`, code only | `b == 0` or `i64::MIN / -1` (`verify/div`); in a contract `type/effect_in_contract`, in a pred body `type/pred_signature`; non-`i64` operands `type/type_mismatch`; the names are `type/reserved` | the verifier's integer `div` / `mod` are Euclidean, so the result is exact | done (`sdiv` / `srem` rounded with two selects; `--no-verify` domain guard) |
| 3 (r12d part) | R-6t-4c | a bare `[u8]` / `[u16]` element read stored into a `u8` / `u16` fixed array element or bound by a `let` declared `u8` / `u16` becomes the cast `u8(s[i])` / `u16(s[i])` | other expressions, an `[i64]` source, a field place (`type/type_mismatch`); r11 binding a fixed result as `[u8]` and lending a fixed place as mutable `[u8]` are SD-LANG-2 | the `verify/cast_range` obligation of the cast is discharged by the element facts | done (`trunc`; checked cast under `--no-verify`) |

### 19.3 SD-LANG-2 (left, as of SD-LANG-1; current state in 19.4 / 19.5)

- Rows 7/9 (SD3-7, SD3-9, probes r7 / r9): `u16` / `[u16]` type arguments (`Option<u16>`, `HashMap<[u16], i64>`
  keys); 19.1 notes the LLVM layout.
- Row 11 (probe r11): binding a fixed `[u8; N]` result as a `[u8]` local (`type/fixed_array_operation` today) and
  lending a fixed place as a mutable `[u8]` parameter.
- Rows 1/10 (probes r1, r1b, r1c, r10): `for ch in s.chars()`, `for u in s.encode_utf16()`.
- R-6e-29 on LLVM (`codegen/unsupported_type`, llvm_pending); untyped `Some(s)` / `Ok(s)` of a `String` still needs
  the explicit type arguments (probes r12c / r13); `Option<str>` (r13b) stays `type/type_argument`.
- R-6p-5c: the `verify/div` fix text for `div_euclid` / `rem_euclid` still names the `/` domain.
- End audit OPTIONAL: `some_val` in a contract over an `Option<String>` gives `internal/internal_error`; runtime cases
  for `div_euclid` / `rem_euclid` with an `i64::MIN` dividend and the `--no-verify` domain guard; narrowing runtime
  cases (`u16`, `let`, `inout` / `take` sources, nested index, `--no-verify`); `[u8]` read into a `u16` place
  (widening); a field place `p.d[i]`; spec tests for a `usize` literal argument and `inout` / `take` pred parameters.

### 19.4 SD-LANG-2 (2026-12-01)

| item | row | rule | reject codes | proof story | LLVM |
|---|---|---|---|---|---|
| 1 r9 | R-6p-5d | `u16` as a type argument of `Option` (fields, params, results, enum payloads); untyped `Some` / `None` take the expected `u16`; a literal outside 0..65535 is rejected | `type/small_int_unsupported` (`Vec<u16>`, `Result<u16, _>`; stage moved from `parse` to `type`), `type/type_argument` (generic args), `type/int_range` (literal range), `type/type_mismatch` (`i64` option); `Option<u8>` is admitted the same way by R-6p-5g (LG7-10; its rs/llvm host entry takes the `PruvOption<u8>` tag byte + payload byte layout since LG7-11) | the payload is 0..65535 under `is_some` (well-formedness fact) | supported, except an `Option<u16>` parameter of a root `pub` host entry (`codegen/small_int_unsupported`, R-6p-9; also a result) |
| 4 r12c / r13 | R-6e-29b | untyped `Some(s)` / `Ok(s)` of a `String` take their type arguments from the expected type (let annotation, parameter, return), like Rust inference; the move of `s` is the R-6e-29 move | `type/foreign_move` (use after the move), `type/type_mismatch` (no expected type) | the same as the typed constructor | `codegen/unsupported_type` + llvm_pending (R-6e-29 family) |
| 4 r13b | - | `Option<str>` stays `type/type_argument`: Rust needs a lifetime for `Option<&str>` in a result without a borrowed input (E0106), so there is no hand form with the same shape | - | - | - |
| 6 | R-6e-29c | `some_val` / `ok_val` of an `Option<String>` / `Result<String, E>` in a contract is a borrowed `&str` (was `internal/internal_error`) | `type/type_mismatch` (compared with an integer) | the contract reads the payload, no move | `codegen/unsupported_type` + llvm_pending |
| 3B r11 | R-6t-4d | a whole `let mut` `[T; N]` local or `inout [T; N]` parameter lent `inout` to an `inout [T]` parameter of a program function outside `resize_params` (checked after all bodies, forwarding followed) | `type/inout_argument` (resizing / reserving / forwarded callee, library callee, a callee whose closure writes the parameter, other element type, non-mut local, field / element / call place) | callee sees `len(d) == N`, caller keeps `N`; element facts only from `ensures` | supported (fixed address + constant `N`); a builtin called directly keeps its operand rule (`arr_push` on `[T; N]` is `type/type_mismatch`) |
| 5 | R-6p-5c | the `verify/div` fix text for `div_euclid` / `rem_euclid` names their own domain (divisor != 0, not `i64::MIN / -1`) | - | unchanged | - |

Rust shape: `Option<u16>`, `Some(s)` without turbofish, `&mut a` coerced to `&mut [u8]`, `o.as_ref().map(|s| s.as_str())`
in a contract check.

### 19.5 SD-LANG-3 (left)

- Row 7 (probe r7): `HashMap<[u16], i64>` keys (needs the LLVM map key ABI and a prover key index for `[u16]`).
- Rows 1/10 (probes r1, r1b, r1c, r10): `for ch in s.chars()` / `for u in s.encode_utf16()`: new decoder ops in both
  runtimes, proof contracts for the code points / units and a termination measure (bytes left); `string_push_char`
  takes an `i64` today (`i64(c)`).
- Row 11 part A (probe r11): binding a fixed `[u8; N]` result as a `[u8]` local (`type/fixed_array_operation`):
  needs an owned copy (`.to_vec()` / LLVM copy with an `alloc` effect) with `len(v) == N`, not a view of the temp slot.
- R-6e-29 family on LLVM (owned `Option<String>` / `Result<String, E>`, R-6e-29b / R-6e-29c rows in llvm_pending).
- Cheap cases from the SD-LANG-1 audit OPTIONAL list not done (the `--no-verify` `div_euclid` guard is done,
  `tests/runtime/r6p_5c_euclid_guard.pruv`, and `i64::MIN` dividends are in `tests/runtime/r6p_5c_euclid.pruv`): narrowing runtime cases; `[u8]` into a `u16` place; a field place
  `p.d[i]`; spec tests for a `usize` literal argument and `inout` / `take` pred parameters.
- SD-LANG-2 end audit test gaps: `Some::<u16>` / `None::<u16>` written in Pruv source; `some_val(o)` of an
  `Option<u16>` proving `0..=65535` under `is_some`; untyped `Option<String>` constructors as a struct field
  initializer and a field assignment; R-6e-29c in `ensures` and other string reads, and the `--no-verify` failure
  for `None` / `Err` payloads; R-6t-4d separate rejects for a non-`mut` local, a fixed field, an element, a call and a
  library callee, and an `ensures` pair (element facts kept vs assumed); rejects for an `Option<u16>` root LLVM host
  parameter and `HashMap<i64, Option<u16>>`; the `Vec<u16>` reject line in `r6p_3_reject.json`.
  End audit B cases (repros were in /tmp, rewrite as tests): R-6t-4d place binding of a field, aliasing push,
  mutual recursion, `swap`, closure forwarding, read-only parameter; R-6p-5d `v + 1` at 65535, `u16(n)`, out-of-range
  pattern literals, a tuple element; R-6e-29c nested `some_val(ok_val(r))`, a field `some_val(w.o)`, `some_val(o)[0]`.

### 19.6 SD-LANG-3 (2026-12-01)

| item | row | rule | reject codes | proof story | LLVM |
|---|---|---|---|---|---|
| 1 gap 34 | R-6e-30 | `==` / `!=` in code on a non-generic, non-recursive, non-borrowing, non-extended user enum whose payload fields are integers, `bool` or such enums (the Rust backend derives `PartialEq` on these, emit_common.rs) | `type/eq_type` (recursive, generic, `Option` / `Result` values, struct payload) | the contract structural equality (tag, then the payload of that variant), the same term as a contract `==` | supported: tag compare, then the variant payload read through the union layout |
| 1 gap 34 | R-6e-30b | untyped `Some` / `None` / `Ok` / `Err` take the type arguments of any expected typed `Option<X>` / `Result<X, E>` (generalizes R-6e-29b / R-6p-5d), so `Result<(), E>` with `Err(E::V)` / `Ok(())` reads like Rust | `type/type_mismatch` (payload of another type) | the same as the typed constructor | the same as the typed constructor |
| 3 fixed result as `[u8]` | R-6t-4e | `copy(a)` of a fixed `[T; N]` local or parameter (a bare name) is a new owned `[T]` of length `N`, `! alloc`; `a` stays usable | `type/type_mismatch` (call written as the argument, other element type) | `len == N` and every element of `a`; the copy does not alias `a` | supported for `i64`, `u8`, `u16`, `bool` elements: `pruv_copy` / `pruv_copy_v2` on the fixed storage with constant `N`; other elements `codegen` "needs the Rust backend" |
| 5 gap 36 | R-6z1-11 | `f64_from_bits(b: u64) -> f64` is `f64::from_bits` (total) | `type/type_mismatch` (`i64` argument) | `(_ to_fp 11 53)` of the 64-bit vector; every NaN pattern is the one NaN of the sort; `to_bits` stays out | `codegen/unsupported_type` like every `f64` (R-6z1-1) |

Rust shape: `#[derive(PartialEq)]` enum `==`, `Err(Reject::InvalidPacket)` into `Result<(), Reject>`,
`f64::from_bits(x)`. The hand form `(b as u64) << 32 | a as u64` needs `u64` shifts (`type/small_int_op`); Pruv
writes `hi * 4294967296 + lo`. A `[u8; N]` result held as an owned `Vec<u8>` (`fmt(x).to_vec()`) is written
`let f = fmt(x); let v: [u8] = copy(f);` (`a.to_vec()`).

### 19.7 SD-LANG-4 (left, as of SD-LANG-3)

| item | probe today | what it needs |
|---|---|---|
| `chars()` / `encode_utf16` iteration | not started | a `for` iterable over `str` code points / UTF-16 units on both backends with element facts |
| `HashMap<[u16], i64>` | not started | owned-array map keys (hash and equality of `[u16]`) |
| gap 35 `Option<[i64]>` struct field | `type/type_argument` | owned arrays as `Option` type arguments in the struct layout on both backends |
| gap 37 `[[u16]]` parameter | `parse/syntax` | nested arrays (P7-8) |
| gap 36 `f64` `to_bits`, `u64` `<<` / `\|` | `to_bits` absent; `type/small_int_op` | a bit-exact NaN story for `to_bits`; u64 shifts for the hand form `(b as u64) << 32 \| a as u64` |
| `copy(fmt(x))` with the call as the argument | `type/type_mismatch` | R-6t-4e for a call argument (today bind it to a local first) |
| `Option` / `Result` `==` in code (g34c) | `type/eq_type` | R-6e-30 extended to the generic library enums; R-6e-29 on LLVM |
| test gaps | open | the 19.5 list, end audit B repros, SD-LANG-1 OPTIONAL cases |
| library builtin args in contracts | `map_updated::<i64, Option<bool>>(m, m0, 1, None)` is `type/type_mismatch` | the R-6e-30b expected-type rule for builtin arguments (today write `None::<bool>`) |
| `f64` in a struct invariant on LLVM | accepted (invariants are proof-only, dropped before codegen) | nothing at runtime; reject it only if invariants ever get compiled |
| SD-LANG-3 audit OPTIONAL | open | the `eq_type` message names the old rule; R-6e-30b tests use only `return`; runtime cases for a `bool` field diff, `-0.0`, `inf`; reject codes table gaps |

### 19.8 SD-LANG-4 (2026-12-01)

| item | row | rule | reject codes | proof story | LLVM |
|---|---|---|---|---|---|
| 2 gap 39 | R-6r-4 | a statement `loop invariant .. decreases m { }` (optionally `'name: loop`) is `while true` with the same invariant, measure and `break` rules; a bare `loop` that no `break` leaves (an unlabeled `break` at its own depth or a `break 'name` to its label) ends the block like a `return` | `parse/loop_unsupported` (no `decreases`; `loop` as an expression), `type/missing_return` (a `break` leaves and nothing returns after), `verify/decreases_decrease` | the `while true` proof: the measure decreases each iteration, so a loop that never leaves is proved to return | supported: the same blocks as `while true`; after a loop with no leaving `break` the exit block is `unreachable` |
| 3 gap 36 | R-6p-20 | `&` `\|` `^` on two `u64`, `<<` / `>>` on a `u64` with an `i64` or `u64` count; `>>` is logical | `type/type_mismatch` (other right type), `type/small_int_op` (`u8` `u16` `u32` `usize`, or a narrower right operand), `verify/shift_range`, `verify/overflow` (`<<` drops a set bit), `verify/contract_domain` (a contract operand outside `0..2^64`) | 64-bit vectors read back as an unsigned integer in `0..2^64`; `<<` proves `(x << k) >> k == x`; order facts for `&` `\|` `^` `>>` | supported: `and`/`or`/`xor`/`shl`/`lshr`, same `--no-verify` guards as Rust |
| 3 gap 36 | R-6z1-12 | `f64_to_bits(x: f64) -> u64` is `f64::to_bits` | `type/type_mismatch` (non-`f64` argument), `type/arity`, `type/type_arity`, `type/reserved` | `fp.to_ieee_bv` for a non-NaN; for a NaN an unknown `u64` whose pattern decodes to NaN, so no NaN payload is proved | `codegen/unsupported_type` like every `f64` (R-6z1-1) |
| 5 `copy(fmt(x))` | R-6t-4e | `copy` of a call whose result is `[T; N]` is an owned `[T]`, as for a fixed local | `type/type_mismatch` (other element type) | the call result's facts (its `ensures`), `len == N` | supported: `pruv_copy` / `pruv_copy_v2` from the caller's result slot |

Rust shape: `loop { .. }` (rustc treats a `loop` with no `break` as diverging, which matches the checker),
`((b as u64) << 32) | (a as u64)`, `w >> 32`, `x.to_bits()`. Pruv still needs the measure: `loop decreases n - i { }`.

### 19.9 SD-LANG-5 (left, as of SD-LANG-4)

| item | probe today | what it needs |
|---|---|---|
| `chars()` / `encode_utf16()` iteration (r1, r10, r1d) | `type/for_iterable` | a `for` iterable over code points / UTF-16 units on both backends with element facts (research notes in the SD-LANG-4 work notes) |
| gap 35 `Option<[i64]>`, `Option<Vec<T>>`, `Option<StructWithArray>` (g35, g35b, g38d) | `type/type_argument`, `foreign_owned_type` | owned payloads in `Option` fields: layout, drop and move on both backends |
| `Option` / `Result` `==` in code (g34c) | `type/eq_type` | R-6e-30 for the generic library enums; R-6e-29 on LLVM |
| `HashMap<[u16], i64>` (r7) | `small_int_unsupported` | owned-array map keys |
| gap 37 `[[u16]]`, gap 40 closures | `parse/syntax` | design notes only |
| `--no-verify` lost-bit `<<` on LLVM at run time | no runtime test | a runtime sample that exits through `pruv_ovf` on both backends |
| audit OPTIONAL | open | `loop` invariant-entry / preserved and negative-measure tests; `f64_to_bits` in a contract; the `contract_domain` message lists only partial operations (not bit operations) |
| 19.7 leftovers | open | test gaps, builtin args in contracts (expected-type rule), SD-LANG-3 audit OPTIONAL |
| gap 42 `if` as an expression choosing a `Result<(), E>` | open (SHAPE-DIFF-11) | value `if` over `Result` payloads on both backends |
| gap 43 `str_parse_i64` on a borrowed `str` view | LLVM codegen cannot lower it | LLVM lowering of the parse builtin for a view argument |
| gap 19c a `String` field of a `Vec` element as a `str` argument (`turns::begin(turn.prompt)`) | `type/type_mismatch` "expected str, found String" | the field-place-to-`str` borrow of R-6e for an element of a `Vec` |
| gap 36b u64 shift / `f64_from_bits(u64)` | closed: u64 shifts by R-6p-20 (SD-LANG-4), `f64_from_bits` takes `u64` by R-6z1-11 (SD-LANG-3) | - |
| gap 11b `copy(stamp)` without `.to_vec()` when a struct with `[u8]` exists | closed in SD-LANG-4 (R-6t-4e, runtime `sdl4_rt_copy_moved`) | - |

### 19.10 SD-LANG-5 (2026-12-01)

| item | row | rule | reject codes | proof story | LLVM |
|---|---|---|---|---|---|
| 1 gap 19c | R-6d-3c | a `String` place (local, parameter, field path, `vec_get::<S>(v, i).f`) lent to a `str` parameter also in a call with `inout` arguments (`turns::begin(inout col, turn.prompt)`) | `type/inout_alias` (the lent place overlaps an `inout` place: prefix, or the same Vec), `type/type_mismatch` (a non-place `String`, R-6d-3) | the callee's `str` parameter is the lent text value (R-6d-3b); the call changes only the `inout` places, which are disjoint from it | supported: data and length of the String |
| 2 gap 42 | R-6r-5 | `()` is a value payload, so a value `if` / `match` chooses a `Result<(), E>` (and `Option<E>`, `Result<P, E>` of values) | `type/value_branch_type` (a bare `unit`, a `Result` with a `String` payload) | each arm under its path condition (R-6w-3) | supported: the chosen `{i1, payload}` pair |
| 4 g34c | R-6e-30c | `==` / `!=` in code on `Option` / `Result` of integers, `bool`, `()`, plain enums (nested too) | `type/eq_type` (struct, `f64`, array, `str` payload; String / collection payloads "collections cannot be compared") | the contract datatype equality (R-6e-30) | supported: tag, then the active payload (built-in `Option<i64>` pair and generic layout) |
| 3 gap 43 | R-6e-28b | `str_parse_i64` on LLVM, on a `str` parameter, a String place or a `subview` | none new (R-6e-28 codes) | unchanged (R-6e-28: `Some` of any i64 or `None`) | supported: `@pruv_parse_i64` helper over the bytes, Rust `str::parse::<i64>` text rule (sign, digits, i64 range via an i128 magnitude), no copy |

Rust shape: `begin(&mut col, t.prompt.as_str())`, `(if wire { env_check_wire(n) } else { env_check(n) })`,
`t.parse::<i64>().ok()`.

Also in SD-LANG-5: the `--no-verify` lost-bit `<<` stop on both backends (runtime `sdl5_rt_lost_bits`, R-6p-20) and the
SD-LANG-4 audit OPTIONAL `loop` tests (must_reject `sdl5_loop_entry` / `_kept` / `_neg`, R-6r-4); the `eq_type` message
and the `contract_domain` fix text name the current rules.

### 19.11 SD-LANG-6 (left, as of SD-LANG-5)

| item | probe today | what it needs |
|---|---|---|
| gap 35 `Option<[i64]>`, `Option<Vec<T>>`, `Option<StructWithArray>` fields (g35, g35b, g38d) | `type/type_argument`, `foreign_owned_type` | owned payloads in `Option` fields on both backends, following R-6e-29 (`Option<String>`): constructor moves the payload in, `match` / `take` moves it out, drop of the active payload only, `len` facts of the payload under `is_some`; LLVM layout `{i1, ptr, len}` like the `Option<String>` pair |
| `chars()` / `encode_utf16()` iteration (r1, r10, r1d) | `type/for_iterable` | a `for` iterable over code points / UTF-16 units with element facts (research notes in the SD-LANG-4 work notes) |
| `HashMap<[u16], i64>` (r7) | `small_int_unsupported` | owned-array map keys |
| gap 37 `[[u16]]` | `parse/syntax` | design note: a nested array is a `Vec` of owned `[u16]` rows; needs gap 35's owned-payload drop/move first, then `len(a[i])` facts per row (forall over rows); Rust `Vec<Vec<u16>>`, LLVM a buffer of `{ptr, len}` rows |
| gap 40 closures | `parse/syntax` | design note: start with non-capturing closures passed to a known higher-order builtin (`sort_by_key`, `map` over a slice) lowered to a named local function, with the callee contract as the closure's `ensures`; capturing closures wait for an ownership rule for captured places |
| SD-LANG-5 audit B OPTIONAL | open | `Result<i64, i64>` / `Result<T, i64>` `==` in code is `type/eq_type` (legacy integer-result key, R-6e-30c); a value `if` of `Result<(), E>` written directly as a call argument is `type/type_mismatch` (read as the legacy `Result<i64>`; works through `let`) |
| 19.7 leftovers | open | builtin args in contracts (expected-type rule), SD-LANG-3 audit OPTIONAL items; `f64_to_bits` in a contract |

### 19.12 SD-LANG-6 (2026-12-01)

| item | rule | rejects | proof story | LLVM |
|---|---|---|---|---|
| gap 35 `Option<[i64]>` / `Option<[u8]>` / `Option<Vec<i64>>` / `Option<Vec<bool>>` (g35, g35b) | R-6e-31: owned like the R-6e-29 `Option<String>` (constructor moves in, `match` moves the payload to the binder, `take` to match, struct not `Copy`) | `Option<Option<[i64]>>`, `Result<[i64], E>`, generic declaration argument `type/type_argument`; enum payload, collection element `type/foreign_owned_type`; read-parameter match, use after move `type/foreign_move` | the payload is the same buffer value (length, element array) as an array / `Vec` local, so `len(t)` / `t[i]` of the binder keep the moved-in facts | `codegen/unsupported_type` (llvm_pending) |
| `for c in s.chars()` (r1, r1d) | R-6q-6: `str` / `String` place, binder `char`, hidden byte offset with `index(c)` in invariants; Rust `for c in s.chars()` | adapter, pair binder, `zip` partner `parse/for_iterable`; non-text place `type/for_iterable`; mutating the place `type/recursive_borrow` | scalar value, width 1..=4 inside the text, ASCII lead byte iff ASCII char (then equal); a char count is not `len(s)` | `codegen/unsupported_type` (llvm_pending) |

### 19.13 SD-LANG-7 (left, as of SD-LANG-6)

| item | probe today | what it needs |
|---|---|---|
| g38d `Option<Plan>` (struct with an array / `Vec` / `String` field) | `type/type_argument` | R-6e-31 for owned structs: drop and move of every owned field of the active payload; not `Copy` |
| `Option<[u16]>`, `Option<[f64]>`, `Option<Vec<T>>` for non-`i64` / non-`bool` `T` | `type/type_argument` / `small_int_unsupported` | R-6e-31 for the other element types (buffer facts per element width) |
| LLVM for R-6e-31 and R-6q-6 | `codegen/unsupported_type` (llvm_pending) | the `{i1, ptr, len}` owned payload layout with drop of the active payload; a UTF-8 decode step (char at offset, width) in the LLVM runtime |
| `p.0.chars()` (tuple field place) | `parse/for_iterable` | the iterator place search takes numeric tuple fields like the field parser |
| a Rust-checked contract over an R-6e-31 option (`pub fn` with `requires is_some(o)` in the default mode; `len(some_val(o))` under `--no-verify`) | `internal/internal_error` "no contract representation" | Rust contract lowering of an owned buffer payload through `as_ref()` |
| copy effect of a struct with an R-6e-31 field (`struct S { src: ref [u8], o: Option<[i64]> } fn f(s: S) -> S from(s) { return s; }`) | accepted without `! alloc`; Rust clones the payload buffer | the copy effect walk counts `Option<[T]>` / `Option<Vec<T>>` fields as allocations (check.rs copy effect branch) |
| `Some` binder move rule: array binder `move t` is `type/array_alias`, `Vec` binder `move v` is accepted | accepted (spec text now says so) | decide one rule for both payload kinds |
| `encode_utf16()` iteration (r10) | `type/for_iterable` | R-6q-6 shape over UTF-16 units: unit at offset and step (a surrogate pair is two steps), element facts `0..=65535` |
| a `char` argument to `string_push_char` (r1 as written) | `type/type_mismatch` "expected i64, found char" | `string_push_char` taking `char` (hand Rust `s.push(c)`); today write `i64(c)` |
| `HashMap<[u16], i64>` (r7) | `small_int_unsupported` | owned-array map keys (hash and equality of `[u16]`, LLVM map key ABI, prover key index) |
| SD-LANG-5 audit B OPTIONAL | open | `Result<i64, i64>` `==` in code (legacy integer-result key); a value `if` of `Result<(), E>` written directly as a call argument |
| gap 37 `[[u16]]` | `parse/syntax` | design note: rows are owned `[u16]` buffers, so R-6e-31's move / drop of an owned buffer value is the base; `len(a[i])` facts per row need a forall over rows; Rust `Vec<Vec<u16>>`, LLVM a buffer of `{ptr, len}` rows |
| gap 40 closures | `parse/syntax` | design note: non-capturing closures passed to a known higher-order builtin, lowered to a named local function whose contract is the closure's `ensures`; capturing closures wait for an ownership rule for captured places |
| 19.7 leftovers | open | builtin args in contracts (expected-type rule), SD-LANG-3 audit OPTIONAL items; `f64_to_bits` in a contract |

### 19.14 SD-LANG-7 (2026-12-01)

| item | rule | rejects | proof story | LLVM |
|---|---|---|---|---|
| copy effect of a struct with an owned-payload option field | R-6e-31c: copying a borrowing struct that holds `Option<String>` / `Option<[T]>` / `Option<Vec<T>>` clones the payload, so it needs `! alloc` (the copy walk uses `owns_string()`, which counts owned values as well as `Result<T, String>`) | `effect/missing_effect` | no new facts; the effect walk only | no change |
| Rust-checked contracts over an R-6e-31 option | R-6e-31a: the contract mirror of `Option<[T]>` is `Option<&[T]>` (`as_deref()`), of `Option<Vec<T>>` is `Option<&Vec<T>>` (`as_ref()`); `some_val` of `None` stops with "some_val of None"; a root host entry with such an option as a parameter or result type is rejected; `Some::<[T]>` / `None::<[T]>` in a contract build the same mirror | `type/entry_signature` (root entry), `verify/call_requires` (unproved payload facts) | same buffer value as R-6e-31 | `codegen/unsupported_type` (llvm_pending) |
| `Some` binder move rule | R-6e-31b: one rule for both payload kinds; the `Some(t)` binder owns the payload and moves on with `move t` (no copy); the array binder stays read-only | `type/foreign_move` (use after the move), `type/immutable` (array binder write), `type/foreign_borrow` (match of a field) | the moved value carries the payload's buffer facts | as R-6e-31 |
| `Option<[u16]>` | R-6e-31d: `[u16]` only as the `Option` payload; all R-6e-31 / 31a / 31b rules; turbofish `Some::<[u16]>` / `None::<[u16]>`; Rust `Option<Vec<u16>>` | `Result<[u16], E>`, `Vec<[u16]>`, generics `parse/small_int_unsupported`; `Option<Option<[u16]>>` `type/type_argument`; `Vec<Option<[u16]>>` `type/foreign_owned_type`; trusted rust fn parameter `type/small_int_unsupported` (was stage parse) | buffer value whose elements carry `0..=65535` | as R-6e-31 |
| `p.0.chars()` | R-6q-6a: the place of `P.chars()` / `P.iter()` / `P.iter_mut()` may step through tuple indexes | `chars()` of a non-text component `type/for_iterable`; `iter_mut()` on a read root `type/immutable`; `p.00` (also in a `zip` partner) `parse/tuple_index` | the R-6q-6 offset over the same field path | as R-6q-6; an owned tuple is `codegen/tuple_llvm_owned` first |

### 19.15 SD-LANG-8 (left, as of SD-LANG-7)

("probe today" is the state at the end of SD-LANG-7; SD-LANG-8 results are in 19.16.)

| item | probe today | what it needs |
|---|---|---|
| g38d `Option<Plan>` (struct with an array / `Vec` / `String` field) | `type/type_argument` | R-6e-31 for owned structs: drop and move of every owned field of the active payload; not `Copy`; contract mirror `Option<&Plan>` |
| `Option<[f64]>`, `Option<Vec<T>>` for `T` other than `i64` / `bool` (`Vec<String>`, `Vec<f64>`) | `type/type_argument` / `type/foreign_owned_type` | R-6e-31 per element type: `[f64]` buffer facts, owned `String` elements need drop of each element |
| LLVM for R-6e-31 (31a/b/d) and R-6q-6 (6a) | `codegen/unsupported_type` (llvm_pending) | the `{i1, ptr, len}` owned payload layout with drop of the active payload; a UTF-8 decode step in the LLVM runtime |
| `encode_utf16()` iteration (r10) | `type/for_iterable` | R-6q-6 shape over UTF-16 units: unit at offset and step (a surrogate pair is two steps), element facts `0..=65535` |
| a `char` argument to `string_push_char` (r1 as written) | `type/type_mismatch` "expected i64, found char" | a `char` overload whose Rust is `s.push(c)` with no range check (a `char` is already a scalar value), in checker, shim, prover and LLVM |
| `HashMap<[u16], i64>` (r7) | `small_int_unsupported` | owned-array map keys (hash and equality of `[u16]`, LLVM map key ABI, prover key index) |
| SD-LANG-5 audit B OPTIONAL | open | `Result<i64, i64>` `==` in code (legacy integer-result key); a value `if` of `Result<(), E>` written directly as a call argument |
| gap 37 `[[u16]]` | `parse/syntax` | design note: rows are owned `[u16]` buffers (R-6e-31d gives the `[u16]` buffer as an owned value), so R-6e-31's move / drop is the base; `len(a[i])` facts per row need a forall over rows; Rust `Vec<Vec<u16>>`, LLVM a buffer of `{ptr, len}` rows |
| gap 40 closures | `parse/syntax` | design note: non-capturing closures passed to a known higher-order builtin, lowered to a named local function whose contract is the closure's `ensures`; capturing closures wait for an ownership rule for captured places |
| 19.7 leftovers | open | builtin args in contracts (expected-type rule), SD-LANG-3 audit OPTIONAL items; `f64_to_bits` in a contract |
| a root host entry whose parameter is a tuple or struct holding an R-6e-31 option (SD-LANG-7 audit B, older than SD-LANG-7) | accepted | the `type/entry_signature` walk descends into tuple and struct components |

### 19.16 SD-LANG-8 (2026-12-01)

| item | rule | rejects | proof story | LLVM |
|---|---|---|---|---|
| root host entry holding an owned-payload option inside a tuple or struct parameter | R-6e-31a amended: the `type/entry_signature` walk (`holds_owned_option`) descends into type arguments, tuple components and declaration fields (cycle-safe), for parameters and the result; an explicit first `inout` state struct stays exempt | `type/entry_signature` | no proof change; a signature check | no change |
| `match t.plan` / `let p = move t.plan` on an owned-payload option field of an owned record (g38d tail rows 12/13/15) | R-6e-31e: a partial move (R-6g8-5) of the field out of a local or `take` record; other fields stay readable; Rust `match t.plan { .. }` | `type/foreign_move` (field reuse, whole record after the move, `move` without restore), `type/foreign_borrow` (`match` on a read / `inout` parameter, tuple component), `type/foreign_loop_move` (move in a loop) | the field's option value is the one the verifier already tracks; ownership marks `t.plan` dead | as R-6e-29 (llvm_pending) |
| `Option<[f64]>`, `Option<Vec<f64>>`, `Option<Vec<String>>` | R-6e-31f: R-6e-31 owned buffers with every 31a/31b/31c rule; `Vec<String>` payload elements follow the existing rules (`v[i]` `type/contract_only`, contract `some_val(o)[i]` `type/foreign_owned_type`, borrowed `vec_get::<String>` accepted); contract mirrors `as_deref()` / `as_ref()` | nested option, `Result<[f64], E>`, generic argument `type/type_argument`; generic field `type/field_type`; enum payload, collection element `type/foreign_owned_type`; unbounded index `verify/index_oob`, contract index without a length `verify/contract_domain` | R-6e-31 buffer value with f64 elements (P18a) | `codegen/unsupported_type` (llvm_pending) |

### 19.17 SD-LANG-9 (left, as of SD-LANG-8)

| item | probe today | what it needs |
|---|---|---|
| g38d `Option<Plan>` (struct with an array / `Vec` / `String` field) | `type/type_argument` | R-6e-31 for owned structs: drop and move of every owned field of the active payload; not `Copy`; contract mirror `Option<&Plan>`; the R-6e-31e field move then extends to `Option<Plan>` fields |
| LLVM for R-6e-29 / 31 / 31a / 31b / 31d / 31e / 31f and R-6q-6 (6a) | `codegen/unsupported_type` (llvm_pending) | the `{i1, ptr, len}` owned payload layout with drop of the active payload; a UTF-8 decode step in the LLVM runtime; f64 payloads wait for f64 on LLVM (P18a is Rust-only) |
| `encode_utf16()` iteration (r10) | `type/for_iterable` | R-6q-6 shape over UTF-16 units: unit at offset and step (a surrogate pair is two steps), element facts `0..=65535` |
| a `char` argument to `string_push_char` (r1 as written) | `type/type_mismatch` "expected i64, found char" | a `char` overload whose Rust is `s.push(c)` with no range check, in checker, shim, prover and LLVM |
| `HashMap<[u16], i64>` (r7) | `small_int_unsupported` | owned-array map keys (hash and equality of `[u16]`, LLVM map key ABI, prover key index) |
| SD-LANG-5 audit B OPTIONAL | open | `Result<i64, i64>` `==` in code (legacy integer-result key); a value `if` of `Result<(), E>` written directly as a call argument |
| gap 37 `[[u16]]` | `parse/syntax` | design note as 19.15: rows are owned `[u16]` buffers (R-6e-31d), `len(a[i])` facts per row need a forall over rows; Rust `Vec<Vec<u16>>`, LLVM a buffer of `{ptr, len}` rows |
| gap 40 closures | `parse/syntax` | design note as 19.15: non-capturing closures passed to a known higher-order builtin, lowered to a named local function whose contract is the closure's `ensures`; capturing closures wait for an ownership rule for captured places |
| 19.7 leftovers | open | builtin args in contracts (expected-type rule), SD-LANG-3 audit OPTIONAL items; `f64_to_bits` in a contract |

### 19.18 SD-LANG-9 (2026-12-01)

| item | rule | rejects | proof story | LLVM |
|---|---|---|---|---|
| gap 50: `for e in &events` over `Vec<Ev>` with a plain (`Copy`) struct or enum element | R-6q-7: R-6q-2 / R-6q-4 loops (`for e in v`, `v.iter()`, `.rev()`, `.enumerate()`) accept `Vec<T>` for a plain struct or enum `T`; `e` is the element copy `vec_get::<T>` gives; Rust `for &e in v.iter() {` | owned element (a `String` / buffer field) `type/for_iterable`; body write of `v` `type/recursive_borrow` | the R-6q-2 `while k < len(v)` with `e == v[k]`; no new fact | runs (native vector, element read by value) |
| gap 51: proof-only helper functions (bench `packed_sizes` / `copied_payload`) | R-6o-7: `lemma fn .. -> ()` is verified, callers assert its `requires` and assume its `ensures`, then it and its call statements are removed (kept as ordinary checked calls under `--no-verify`); no effects, no `inout`/`take`, no type parameters / cost / `opaque`, not `main` or a host entry; body calls only lemmas and effect-free builtins; a call is a whole statement with place / literal / operator / `len` arguments; recursion needs `decreases` | `type/lemma_signature`, `type/lemma_call` (contract, `assert`, `par`, value use, callback, non-lemma call in a lemma body), `type/lemma_argument`, `effect/missing_effect` (allocation), `type/recursive_decreases`, `verify/ensures`, `verify/call_requires` | the ordinary call rule; sound because the body is proved for every argument meeting `requires` and terminates (loop `decreases`, recursive `decreases`) | no code in verified builds (removed before codegen) |

### 19.19 SD-LANG-10 (left, as of SD-LANG-9)

| item | probe today | what it needs |
|---|---|---|
| g38d `Option<Plan>` (struct with a `Vec` / `String` field) | `type/type_argument` | R-6e-31 for owned structs: drop and move of every owned field of the active payload; not `Copy`; contract mirror `Option<&Plan>`; the R-6e-31e field move then extends to `Option<Plan>` fields. The extended-type payload check (`ext_misuse`, inside `arg`) is the gate; the ownership walk must cover nested `Vec<Item>` with owned `Item` |
| LLVM for R-6e-29 / 31 / 31a / 31b / 31d / 31e / 31f and R-6q-6 (6a) | `codegen/unsupported_type` (llvm_pending) | the `{i1, ptr, len}` owned payload layout with drop of the active payload; a UTF-8 decode step in the LLVM runtime; f64 payloads wait for f64 on LLVM (P18a is Rust-only) |
| `encode_utf16()` iteration (r10) | `type/for_iterable` | R-6q-6 shape over UTF-16 units: unit at offset and step (a surrogate pair is two steps), element facts `0..=65535` |
| a `char` argument to `string_push_char` (r1 as written) | `type/type_mismatch` "expected i64, found char" | a `char` overload whose Rust is `s.push(c)` with no range check (the `i64` form calls the `pruv_g6_string_push_char` shim with a run-time scalar check, so only a direct `push` is hand shape), in checker, codegen, prover (scalar requires already holds for `char`) and LLVM |
| `HashMap<[u16], i64>` (r7) | `small_int_unsupported` | owned-array map keys (hash and equality of `[u16]`, LLVM map key ABI, prover key index) |
| R-6q-7 over owned elements (`Vec<Turn>` with a `String` field), `for e in &v` source spelling | `type/for_iterable`; `parse/syntax` for `&v` | owned elements need a borrowed binder (`for e in v.iter()` giving `&Turn`) with R-6e-31 read rules; `&v` as a head is a spelling of `v.iter()` |
| R-6o-7 lemma calls in a `par` block or with call arguments | `type/lemma_call` / `type/lemma_argument` | allowed arguments could include pure `pred`-free user calls once the removal keeps them; not needed by the bench rows |
| SD-LANG-9 audit OPTIONAL | open | the `type/lemma_signature` fix text for `lemma fn main` still suggests the name `main` (rename hint needed); tests for a child-module `pub lemma fn` (multi-file), lemma calls in `match` / map-loop bodies, per-position enum payload facts in R-6q-7 loops, `.enumerate()` / `.zip()` over records; the g51 probe's sum `ensures` fails the same way for a plain `fn` (a verifier limit, not the lemma rule) |
| gap 52: a `reveal F;` in a loop body loads every later obligation (pkgs parse `container` merged loop, grok / opencode roots `verify_unknown` after 58.7 s) | `verify/verify_unknown` | R-6o-7 `lemma fn` already scopes reveals whose facts the caller can name: the reveals sit in the lemma body and the caller assumes only its `ensures`. It does not cover this loop: the reveals carry `linked` / `tree_ok` / `ordered` / `starts_from` over the run before `record(..)` across that call's frame, and a lemma cannot name the tape before the call (no `old` at a call site, no snapshot). Design: a block-scoped reveal, `reveal F, G in { .. }`, whose equations hold only inside the block, while the facts its `assert`s prove stay after it; no code (Rust and LLVM emit the block's statements). Rule: the block holds statements as any block; the targets follow R-6o-3 (`type/reveal_target`). Proof: the verifier pushes the equations for the block and pops them at its end, like a path guard. Check on a probe copy of parse_container_merged.pruv |
| SD-LANG-5 audit B OPTIONAL | open | `Result<i64, i64>` `==` in code (legacy integer-result key); a value `if` of `Result<(), E>` written directly as a call argument |
| gap 37 `[[u16]]` | `parse/syntax` | design note as 19.15: rows are owned `[u16]` buffers (R-6e-31d), `len(a[i])` facts per row need a forall over rows; Rust `Vec<Vec<u16>>`, LLVM a buffer of `{ptr, len}` rows |
| gap 40 closures | `parse/syntax` | design note as 19.15: non-capturing closures passed to a known higher-order builtin, lowered to a named local function whose contract is the closure's `ensures`; capturing closures wait for an ownership rule for captured places |
| 19.7 leftovers | open | builtin args in contracts (expected-type rule), SD-LANG-3 audit OPTIONAL items; `f64_to_bits` in a contract |

### 19.20 SD-LANG-10 (2026-12-01)

| item | rule | rejects | proof story | LLVM |
|---|---|---|---|---|
| gap 52: block-scoped reveal (pkgs parse `container` merged loop, grok / opencode roots `verify_unknown` after 58.7 s) | R-6o-8: `reveal F, G in { .. }` reveals each opaque function up to the block's `}`; at the end, on every path, the equations the block added (and the facts their evaluation pushed) leave the path condition and the functions are opaque again; facts proved inside stay; a function revealed before the block stays revealed; no code (the block's statements are emitted in place) | `type/reveal_target` (a name that is not opaque), `parse/syntax` (a `let` directly in the block; `reveal F, G;` without a block), proofs after the block that need the body fail with the obligation's code (`verify/assert`, `verify/index_oob`, ..) | dropping hypotheses only weakens a path; each kept fact was proved while the true equations held (R-6o-4) | no code (proof-only); runtime test on both backends |
| `lemma fn main` hint (SD-LANG-9 audit OPTIONAL) | the `type/lemma_signature` fix text for `main` / a host entry suggests a new lemma name (`main_lemma`) and keeping the entry an ordinary fn | unchanged code | none | none |
| g38d `Option<Plan>` (Plan has array / Vec / String fields) | R-6e-31g: `Option<P>` of a plain collection struct (owned fields only, incl. `Option<P2>` fields) is an owned payload; `Some(p)` moves, `match` binds the owned record, copies clone and read params borrow like `P` (also fixes the pre-existing `let a = o; let b = o;` on `Option<ext struct>` that emitted Rust rustc rejected with E0382) | `type/type_argument` (`Result<P,E>`, struct with a view field), `type/foreign_owned_type` (`Vec<Option<P>>`), `type/foreign_move` (use after move; after the end audit also `Some(p)` reuse, a second `match` on an owned local, a field match then whole use), `type/foreign_loop_move` (`match` in a loop body), `type/foreign_owned_type` (enum payload), `effect/missing_effect` (clone without `! alloc`) | payload is the record value; field facts unchanged | runs (runtime test both backends) |
| item 2: LLVM layout for owned payloads (R-6e-29, R-6e-31, 31a, 31b, 31d, 31e, R-6q-6) | the option / `Ok` slot holds its tag followed by the inline owner (`String` or `i64` / `u16` buffer); clone and drop recurse into the owner, a constructor moves its argument, the owned `match` / `if let` moves the owner into the binder, contracts read `some_val`; `chars()` walks the bytes with the R-6q-6 offset and decodes each scalar by its UTF-8 width | unchanged; f64 / `Vec<f64>` / `Vec<String>` payloads (R-6e-31f) stay `codegen/unsupported_type` | unchanged (codegen only) | runs: 10 runtime rows left llvm_pending, new `sdl10_llvm_owned_if_let` both backends; `r6e_31f_more_elems` stays llvm_pending (f64 design row: same layout with a `double` buffer, SD-LANG-11) |


### 19.21 SD-LANG-11 (open, from SD-LANG-10)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| r1: a `char` argument to `string_push_char` (`for c in s.chars() { out = string_push_char(move out, c); }`) | accept `c: char` for the scalar parameter; Rust emits `s.push(c)` with no `char::from_u32` (the hand form); an `i64` argument keeps R-6g8-2 | `type/type_mismatch` "expected i64, found char" | a char is already a scalar value (R-6t-1), so the scalar requires holds by the type; only `len(s) + 4 <= 2^40` stays an obligation | the char is `i32`; zero-extend to the shim's i64 (`chars()` loops run on LLVM since SD-LANG-10) |
| r10: `for u in t.encode_utf16()` | a new `ForKind` beside R-6q-6 `chars()`: binder `u: u16`, hidden byte offset `k` and a hidden pending low surrogate; Rust `for u in t.encode_utf16() {` | `parse/for_iterable` | facts per step: `u` is a UTF-16 code unit, `k <= len(t)`; the unit count is not `len(t)` (same as R-6q-6); measure `2*(len(t)-k) + pending` | reuse the SD-LANG-10 `chars()` decode and split astral scalars into two units |
| r7: `HashMap<[u16], i64>` | an owned `[u16]` key (R-6e-31 owned buffer, Rust `Vec<u16>`), borrowed `map_get(m, &k[..])` lookups; keys hash by content | `type/small_int_unsupported` ("[u16] type arguments require P11") | map model keyed by sequence values (as `HashMap<String, V>`) | Rust only (llvm_pending) |
| optional items of SD-LANG-10 not reached | SD-LANG-9 audit OPTIONAL tests (child-module `pub lemma fn`, lemma call inside `match`, record `.enumerate()` / `.zip()`), SD-LANG-5 audit B OPTIONAL, gap 37 `[[u16]]`, gap 40 closures (design only), 19.7 leftovers | as before | as before | as before |
| R-6o-8 false rejects (end audit A) | a tail `return` inside a reveal block counts as the function's return (today `missing_return`); `break` / `continue` as a reveal block's last statement is a loop jump (today `loop_jump_unreachable`); the block end should drop only the hypotheses it added, not an equal fact asserted outside it, and keep an equation of a function revealed before the block | `type/missing_return`, `type/loop_jump_unreachable` (false rejects); lost facts give later `verify/*` failures (incomplete, not unsound) | unchanged | none |
| owned arm binder then field match (end audit B, pre-existing R-6e-31e) | `match o { Some(p) => { match p.inner { .. } rp(p) } }` must mark `p.inner` moved for an owned arm binder (also `Option<String>` fields); today accepted and rustc rejects E0382 | accepted (wrong) | ownership only | n/a |
| `take o: Option<P>` and passing an `Option<P>` binder on (end audit A/B O2, O3) | accept `take` for an `Option` over a tracked owned record; a binder moves like a local | `type/foreign_move` "take is only for array, collection or aggregate parameters" | unchanged | as R-6e-31g |
| stale texts (end audit B O4) | `Result<Option<Plan>, i64>` / `Option<Option<Plan>>` messages should name R-6e-31g | message only | none | none |
| f64 payload layout (item 2 design row) | `[f64]` / `Vec<f64>` payloads reuse the inline-owner layout with a `double` buffer; `Vec<String>` needs per-element drop | `codegen/unsupported_type` (llvm_pending, `r6e_31f_more_elems`) | unchanged | pending |

### 19.22 SD-LANG-11 (2026-12-01)

| item | rule | rejects | proof story | LLVM |
|---|---|---|---|---|
| item 0: wrong accepts of the SD-LANG-10 confirm audit (`Some(w.p)` reuse, `Some(read param)`, value-form `match h.o` twice / in a loop / then whole, `match t.1` twice, `Option<W>` enum payload, clone of an `Option<P>` holder) and the owned arm binder then `match p.inner` then reuse | R-6e-31g (SD-LANG-11 part): a field path of an owned local moves only that field (the emitted Rust partial move); the value form consumes like the statement form; the `Some(p)` binder of a consumed owned option owns its record; a tuple component stays a borrow (R-6e-31); the enum payload ban holds at any struct depth; copying an `Option<P>` holder clones | `type/foreign_move`, `type/foreign_loop_move`, `type/foreign_borrow` (tuple component), `type/foreign_owned_type`, `effect/missing_effect`; before the fix rustc rejected the emitted Rust (E0382 / E0308) or the SPEC was violated | ownership only, no new facts | unchanged (runtime test on both backends) |
| item 1: R-6o-8 false rejects and block-end facts | a `return` / `break` / `continue` may end a reveal block (the end marker runs no code); a jump that leaves the block hides its functions on that edge; the end drops one occurrence per fact the block pushed, so an equal earlier fact and the equation of a function revealed before the block stay | `type/loop_jump_unreachable` for a statement after a block ending in a jump; proofs after a `break` that need the body fail (`verify/assert`) | dropping hypotheses only weakens a path; a kept fact was either on the path before the block or is a true equation of a function revealed outside it | no code (proof-only); runtime test on both backends |
| stale texts (19.21 O4) | `Option<Plan>` inside another type argument or payload (`Result<Option<Plan>, i64>`, `Option<Option<Plan>>`) names R-6e-31g and says where the type argument is allowed | `type/type_argument` (message only; `sdl11_opt_nested_payload`) | none | none |
| end audit fixes (SD-LANG-11 audits A, B and confirm) | an `Option<P>` field of a borrowed record (read / inout parameter, binder of a borrowed option or enum, call-result binder, nested path, `if let`) cannot be matched or wrapped in `Some(..)` (Rust E0507); `Some(t.1)` of a tuple component is a borrow; the enum payload ban has no struct depth limit; facts a reveal block adds are tracked per path, so an earlier branch's `reveal` no longer leaks past a later block; a `let .. else` whose block ends in a reveal block ending in `return` diverges | `type/foreign_borrow`, `type/foreign_move`, `type/foreign_owned_type`, `verify/assert`; 7 must_reject tests `sdl11_opt_*`, `sdl11_reveal_block_branch_leak`, runtime `sdl11_reveal_let_else` | ownership only; per-path facts only drop hypotheses another path added | unchanged (runtime test on both backends) |
| item 2 (design only): grok gap 20, `Collector::feed` lends `e.content: [u8]` where the shared `text::trim_span` / `turns::begin` / `turns::answer` take `str` | the content is already proved valid UTF-8 at the call (`line::entry` ensures and `entry::feed` requires `utf8_valid_span(e.content, 0, len(e.content))`), so the gap is the emitted argument type (hand `&[u8]`, Pruv `&str` via `subview` and `from_utf8_unchecked`), not a check. Rule: a read-only text parameter may be declared in a byte form beside its `str` form (two functions, the caller picks by the argument's exact type); the byte form carries the UTF-8 / char-boundary facts it needs as `requires utf8_valid_span(..)` and takes `&[u8]` as is. No implicit `[u8]` to `str` conversion is added (that would hide a validity obligation at every call) | today accepted only through `subview` (R-6g-10, proved range plus UTF-8 span) | the byte form's requires states the same `utf8_valid_span` fact R-6g-10 proves today, so the caller's proof is unchanged | n/a (source shape) |

Item 2 status: closing grok row 20 needs byte forms of `text::trim_span`, `turns::begin` and `turns::answer` in `bench/l3/pkgs/` and the grok `feed` / `has_at` / `query_range` callers switched to them. Those paths are read only for SD-LANG-11 (the SHAPE-DIFF-17 bundle edits them), so the row moves to SD-LANG-12 / the next SHAPE-DIFF bundle as a source change; no compiler change is needed.

### 19.23 SD-LANG-12 (open, from SD-LANG-11)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| gap 53 (first; from SHAPE-DIFF-17): borrowed read of an `Option<String>` payload | a `match` / `if let` on a read `Option<String>` / `Option<[T]>` place (read parameter, field of a borrowed record or a `vec_get` element) binds the payload as `str` / `[T]` and moves nothing; Rust `o.as_deref()` / `match &o { Some(s) => .. }` (`map_or(0, \|s\| s.len())` shape); family of R-6e-29 / R-6e-31e; blocks codex row 63 (nearest zero) and pkgs 1820; probes `work/shapediff17/probes/r53a.pruv`, `r53b.pruv`, `r63b_borrowed_stamp.pruv` | `type/foreign_move` "moving a borrowed parameter" (fix `take s`); `is_some` / `some_val` in code `type/contract_only`; `let c: Option<String> = t.at` on a `vec_get` element `type/foreign_borrow` | the binder is a view of the payload; the arm facts are the same `is_some` / `some_val` facts the owned match gives | borrowed `{ptr, len}` view of the payload on both backends |
| grok gap 20 source change | add byte forms of `text::trim_span`, `turns::begin`, `turns::answer` (`[u8]` text with `requires utf8_valid_span(..)`) and switch grok `feed`, `has_at`, `query_range` to them (19.22 item 2) | none (shape gap only) | unchanged | n/a |
| qwen gap 32: `vec_drain(inout v, a, b)` (statement only, removes `[a, b)`) | catalog `CatFn` with `inout v: Vec<T>`, `a, b: i64`, no effect; `collection_catalog`, `vec_resize_builtin`, inout place and conflict lists, the `Vec<ref str>` view-list path (check.rs 9616-9768) and `borrowed.rs` non-escaping view ops; Rust `P.drain(a as usize..b as usize);` (`..b` for a literal 0); the real qwen row is a `VecDeque` (`self.turns.drain(..remove)` then `.into()`), so deque places must be accepted as for `vec_clear` | `type/unknown_fn` (probes r422a/b/c) | requires `0 <= a <= b <= len(v)`; after: `len(v) == old(len(v)) - (b - a)`, `v[i] == old(v)[i]` for `i < a`, `v[i] == old(v)[i + (b - a)]` otherwise | native scalar / view / owned-element paths drop the removed range once and move the tail; deque prefix drain moves the head; other element kinds `codegen/unsupported_type` (rust_only) at first |
| r1: a `char` argument to `string_push_char` | as 19.21; the hand shape also needs the statement `out = string_push_char(move out, c)` emitted as `out.push(c)` (today a call of the `pruv_g6_string_push_char` wrapper, also with `i64(c)`), so the rule is a type rule plus an assignment-form emission | `type/type_mismatch` | as 19.21 | as 19.21 |
| R-6o-8 incompleteness (SD-LANG-11 end audit A2, A3) | an inner reveal block's end drops an equation the outer block pushed for the same function; a fact proved through a nested evaluation of the revealed body is dropped with the block | none (later `verify/*` failures, incomplete, not unsound) | dropping facts only weakens a path | none |
| `Some(p)` of a read parameter (end audit A10) | report `type/foreign_move` (the ownership reason) before `effect/missing_effect` | `effect/missing_effect` (correct reject, wrong first reason) | none | n/a |
| conservative rejects of SD-LANG-11 (end audit b18) | `match h.o` on an owned local enum binder or on the `Some(h)` binder of a call result moves only `h.o` in Rust (accepted there); track such binders as owned instead of borrowed | `type/foreign_borrow` (false reject) | ownership only | n/a |
| enum payload wording (end audit B OPTIONAL) | `enum E { A(h: H) }` with `H` holding `Option<P>` passes rustc; decide whether R-6e-31g's enum payload ban is a design limit (say so in SPEC) or should lift | `type/foreign_owned_type` | none | as R-6e-31g |
| r10, r7, `take o: Option<P>`, f64 / `Vec<f64>` / `Vec<String>` payload layout, optional items | unchanged from 19.21 | as 19.21 | as 19.21 | as 19.21 |

### 19.24 SD-LANG-12 (2026-12-01)

| item | rule | rejects | proof story | LLVM |
|---|---|---|---|---|
| gap 53: borrowed read of an `Option<String>` / `Option<[T]>` payload | R-6e-31h: a statement `match` / `if let` / `let .. else` on a borrowed place (read parameter, ref local, map view, field of a `vec_get` element or of a borrowed record) binds the payload as a `str` / `[T]` view and moves nothing; Rust `o.as_deref()`; an owned `Option<String>` field of a `vec_get` element stays a place in Rust; end audit: the LLVM binder of a borrowed `String` payload is a `{ data, len }` `str` view (push_str source, index, copy, substr, `str` argument) | the view binder cannot be moved, written or kept past the source (`type/type_mismatch`, `type/recursive_borrow`, `type/array_alias`, `type/immutable`); the value-form `match` on a borrowed place stays `type/foreign_move`; `Option<Vec<T>>` stays consuming (`type/foreign_borrow`) | the arm facts are the owned match's `is_some` / `some_val` facts; the binder is the payload | in-place read of the payload without zeroing the source (runtime test on both backends) |
| r1: a `char` argument to `string_push_char` / `string_prepend_char` | R-6g8-2b: the scalar argument may be a `char` value; `x = string_push_char(move x, c)` on a local with a `char` `c` is hand `x.push(c);` in verified code (as LG1 MI; `--no-verify`, `--foreign-checks all`, a trusted function and cost mode keep the checking wrapper); other forms pass `(c as i64)` to the R-6g8-2 wrapper | an integer literal or other non-`char` type must be `i64` (`type/type_mismatch`, e.g. `u8`); `string_push_str` takes no `char` | a `char` is a scalar value by type, so only `len(s) + 4 <= 2^40` is proved | the `char` code point is widened to `i64` and the same encoder runs (runtime test on both backends) |

### 19.25 SD-LANG-13 (open, from SD-LANG-12)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| qwen gap 32: `vec_drain(inout v, a, b)` (first) | as 19.23 (catalog `CatFn`, `collection_catalog`, `vec_resize_builtin`, inout place and conflict lists, view-list path, `borrowed.rs` non-escaping view ops; Rust `P.drain(a as usize..b as usize);`, `..b` for a literal 0; the qwen row is a `VecDeque` prefix drain, so deque places are accepted as for `vec_clear`) | `type/unknown_fn` (probes r422a/b/c) | as 19.23 | as 19.23 (`codegen/unsupported_type` rust_only for other element kinds at first) |
| gap 53 leftovers | the value-form `match` on a borrowed `Option<String>` / `Option<[T]>` place (today `type/foreign_move`); an `Option<Vec<T>>` view (`Option<&[T]>` via `as_deref`); an owned `let c: Option<String> = t.at` from a read parameter (probe r63b_borrowed_stamp, `type/foreign_borrow`, needs a clone with `! alloc` or a view local) | `type/foreign_move`, `type/foreign_borrow` | as R-6e-31h | as R-6e-31h |
| r1 leftovers | a char literal argument outside the statement form emits `(('x') as i64)` to the wrapper; a field place `x.f = string_push_char(move x.f, c)` and `string_prepend_char` are not yet hand `push` / `insert(0, c)` | none (shape gap only) | unchanged | unchanged |
| `Some(p)` of a read parameter (SD-LANG-11 A10) | the effect stage runs before the ownership check, so `effect/missing_effect` is reported before `type/foreign_move`; report the ownership reason first (with `! alloc` declared the reject is `type/foreign_move`) | `effect/missing_effect` (correct reject, wrong first reason) | none | n/a |
| R-6o-8 incompleteness (SD-LANG-11 A2, A3), b18 conservative rejects, enum payload wording | unchanged from 19.23 | as 19.23 | as 19.23 | as 19.23 |
| grok gap 20 source change; r10, r7, `take o: Option<P>`, f64 / `Vec<f64>` / `Vec<String>` payload layout | unchanged from 19.23 / 19.21 | as 19.21 | as 19.21 | as 19.21 |

### 19.26 SD-LANG-13 (2026-12-02)

| item | rule | rejects | proof story | LLVM |
|---|---|---|---|---|
| qwen gap 32: `vec_drain::<T>(inout v, a, b)` | R-6e-32: statement-only catalog call on a `Vec` / `VecDeque` place (local, inout parameter, field); verified code is hand `P.drain(a as usize..b as usize);` (`..b` for a literal 0), other code a `pruv_g6_req` guard; probes r422a-c (r422a with the type argument, which is never inferred) | a read place (`type/inout_argument`), `a` / `b` naming the drained place (`type/inout_alias`), a value use (`type/inout_context`), no type argument (`type/type_arity`), a range outside `0..=len` (`verify/call_requires`), a view list `Vec<ref str>` (`type/borrow_signature`) | requires `0 <= a <= b <= len(v)`; after: a fresh array with the prefix kept, the tail shifted by `b - a`, `len(v) == old(len(v)) - (b - a)` | `codegen/unsupported_type` "vec_drain needs the Rust backend" (rust_only; runtime test `backends: [rust]`) |
| gap 53 leftovers: pkgs 1820 hand turns shape (`Draft.created: Option<String>`) | no new rule: probe r1820c's rejects were probe spelling (`old()` of a take parameter, `Vec` vs `VecDeque`, `is_some` in code, missing invariants); the hand shape compiles under R-6e-31h, locked in as `tests/runtime/sdl13_turns_shape` | unchanged | as R-6e-31h | both backends (runtime test) |
| r1 leftovers: field place and prepend | R-6g8-2c: `x.f = string_push_char(move x.f, c)` is hand `x.f.push(c);` and `string_prepend_char` is hand `insert(0, c)` on a local or field place in verified code (boxed field paths, `--no-verify`, `--foreign-checks all` keep the wrapper) | a non-`char` scalar stays `type/type_mismatch` | as R-6g8-2b | as R-6g8-2b (runtime test on both backends) |
| A10 reason order | R-6e-31g: `Some(p)` of a read struct parameter reports `type/foreign_move` also in a function without `! alloc` (the effect error is held until the ownership check ran) | `type/foreign_move` | none | n/a |
| enum payload wording | R-6e-31g states the `Option<P>` enum payload ban as a design limit; a payload record holding an `Option<P>` field is accepted (`match h.o` on the binder is `type/foreign_borrow`; the whole binder can be moved) | `type/foreign_owned_type` (unchanged); moving the binder's option field `type/foreign_borrow` | none | n/a |
| `take o: Option<P>` | R-6e-31i: a take parameter of type `Option<P>` (P an owned record) is hand `o: Option<P>`; the argument must be `Some(..)`, `None`, a call result or `move x` | a read parameter or plain place argument, a use after the match moved it (`type/foreign_move`) | ownership only | `codegen/unsupported_type` "a take Option<P> parameter needs the Rust backend" |

### 19.27 SD-LANG-14 (open, from SD-LANG-13; closed rows in 19.28)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| gap 53 leftovers | value-form `match` on a borrowed `Option<String>` / `Option<[T]>` place; `Option<Vec<T>>` view (`as_deref`); probe r63b_borrowed_stamp | `type/foreign_move`, `type/foreign_borrow` | as R-6e-31h | as R-6e-31h |
| r1 leftover | a char literal argument outside the statement form keeps the wrapper with `(('x') as i64)` (kept by design unless a row needs it) | none | unchanged | unchanged |
| R-6o-8 incompleteness (SD-LANG-11 A2, A3), b18 owned binders | unchanged from 19.23 | as 19.23 | as 19.23 | as 19.23 |
| old-row condition wording R-6e-29 / R-6e-31 / R-6e-31e (SD-LANG-12 audit A) | the audit text was not found in the SD-LANG-13 inputs; recover it from the SD-LANG-12 audit files and rewrite | none | none | n/a |
| r10 `encode_utf16()`, r7 `HashMap<[u16], i64>`, f64 / `Vec<f64>` / `Vec<String>` LLVM payload layout, LLVM `take o: Option<P>`, LLVM `vec_drain` | unchanged from 19.21 / new rust_only rows | as 19.21; `codegen/unsupported_type` | as 19.21 | rust_only today |
| `Some(p)` of a `take` / owned binding (SD-LANG-13 end audit A) | the effect check counts a bare owned binding in `Some(p)` as a copy, though Rust moves it (`Some(move p)` works); count it as a move when the ownership pass marks `p` moved | `effect/missing_effect` (false reject) | none | n/a |
| grok gap 20 source change | SHAPE-DIFF-18 work | none | unchanged | n/a |

### 19.28 SD-LANG-14 (2026-12-02)

| item | rule | rejects | proof story | LLVM |
|---|---|---|---|---|
| gap 53: value-form `match` on a borrowed place | R-6e-31h: a value-form `match` (an expression) on a borrowed `Option<String>` / `Option<[T]>` place (read parameter, its field, a `vec_get` element field, a map view) is a view (`@value_match@view`, Rust `x.as_deref()`); probe r63b_borrowed_stamp closes in that spelling (r63b_value), the `let c: Option<String> = t.at` copy stays rejected (it would be a hidden clone) | an arm that hands the view out as `String` (`type/type_mismatch`), moving the binder (`type/foreign_move` / `type/array_alias`), mutating the source (`type/recursive_borrow`) | as R-6e-31h | both backends (runtime tests `sdl14_opt_value_view`) |
| gap 53: `Option<Vec<T>>` view | R-6e-31h: a borrowed `Option<Vec<T>>` place is a view, Rust `x.as_ref()`, binder a borrowed `Vec<T>`; the old R-6e-31 / R-6e-31b reject tests now reject moving or returning the binder | `type/foreign_move`, `type/foreign_borrow`, `type/inout_argument`, `type/recursive_borrow` | as R-6e-31h | both backends (runtime test `sdl14_opt_vec_view`) |
| `Some(p)` of a take / owned binding (SD-LANG-13 audit A) | R-6e-31j: `Some::<P>(p)` of an owned local or `take` parameter moves `p` (no `alloc`), as Rust `Some(p)` does | a later use (`type/foreign_move` "use after move"), a read parameter (`type/foreign_move`) | none | both backends (runtime tests `sdl14_some_take`, `sdl14_some_take_content`; LLVM zeroes the source slot, SD-LANG-14 end audit) |
| SD-LANG-13 audit B missing tests | tests only: R-6g8-2c wrapper kept under `--no-verify` (covers cost mode), with a trusted function and on a boxed field path; R-6e-32 run-time stop under `--no-verify`; R-6e-31i argument shapes (call result, `Some(p)`, forwarded take) | unchanged | unchanged | unchanged |

### 19.29 SD-LANG-15 (from SD-LANG-14; done rows in 19.30, open rows in 19.31)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| b18 owned binders (SD-LANG-11 end audit) | `match h.o` on a user-enum arm binder of an owned scrutinee, or on the `Some(h)` binder of a call result: codegen emits `match e` (by value) only when `e` is not used later and `match &e` otherwise, so the ownership pass must follow the same choice before such binders can be owned | `type/foreign_borrow` "borrowed alias" (false reject) | ownership only | n/a |
| R-6o-8 incompleteness (SD-LANG-11 end audit A2, A3) | unchanged from 19.23 | as 19.23 | as 19.23 | as 19.23 |
| `return o` of an owned `Option<P>` local | the effect check counts it as a copy (`alloc`) though Rust moves it (`let q = o` does clone) | `effect/missing_effect` (false reject) | none | n/a |
| `Option<str>` view local | `let c: ref Option<String> = t.at` has no type form today (parse error); the value-form match on the place covers the r63b hand shape | parse error | as R-6e-31h | n/a |
| r10 `encode_utf16()`, r7 `HashMap<[u16], i64>`, f64 / `Vec<f64>` / `Vec<String>` LLVM payload layout, LLVM `take o: Option<P>`, LLVM `vec_drain` | unchanged from 19.27 (not started in SD-LANG-14, time) | `type/for_iterable`, `type/small_int_unsupported`, `codegen/unsupported_type` | as 19.21 | rust_only today |
| grok gap 20 source change | SHAPE-DIFF-18 work | none | unchanged | n/a |
| LLVM move of an `Option<P>` record binder (SD-LANG-14 end audit B, older than SD-LANG-14) | `match o { Some(q) => keepp(move q) }` on an owned `Option<P>` emits `load %P, ptr %tN` where `%tN` is an aggregate value; clang rejects the IR | none (pruvc ok, clang fails) | none | invalid IR |
| R-6e-31h direct tests (SD-LANG-14 end audit A, optional) | `while let` view, map view field scrutinee, nested `vec_get` exclusion, borrowed field plain copy: no direct test each | none | as R-6e-31h | as R-6e-31h |

### 19.30 SD-LANG-15 (2026-12-02)

| item | rule | rejects | proof story | LLVM |
|---|---|---|---|---|
| gap 54: `chars()` step width | R-6q-6b: the step width of `for c in s.chars()` is the push width of `c` (`str_char_at!(s, k)` names the char, so `string_push_char(out, c)` grows `out` by the same width); copy-by-chars loops prove `len(out) == len(s)` | a loop that pushes another char (`verify/invariant_preserved`) | an uninterpreted `str_char_at!` per string and index; width = ite on the code point | both backends (runtime test `sdl15_push_width`) |
| gap 55: owned `str` into `String` | R-6e-23b: `str_into_string(take s: str) -> String`, Rust a no-op move (`let u: String = s;`) | a literal, a bare name without `move`, a read parameter or borrowed binder (`type/foreign_move`, `type/array_alias`) | as `string_from` (same length and bytes) | both backends; LLVM hands the moved buffer over (end audit fix) |
| `return o` of an owned `Option<P>` local | R-6e-31k: `return move o` hands it back without a clone or `alloc`; a bare `return o` keeps the R-6e-31j copy rule (Rust elides that clone at a last use) and the `effect/missing_effect` fix now names `move o` | `effect/missing_effect` without `alloc` | none | both backends |
| LLVM move of an `Option<P>` record binder | R-6e-31k: `match o { Some(q) => keepp(move q) }` on an owned `Option<P>` local binds `q` to the payload storage of `o`, so the move loads and zeroes it (was invalid IR); `Some(P { .. })` no longer drops the payload temporary it just stored (the option kept freed buffers) | unchanged | none | both backends (runtime test `sdl15_opt_move_binder`) |
| SD-LANG-14 audit tests | tests only: whole reassignment after `Some(q)` (R-6e-31j), `match t.1` on a read tuple parameter (R-6e-31h view), R-6e-31h rejects `immutable_string` / `not_array` / `value_branch_owned`, runtime `Some(move q)` of an owned enum local's binder | unchanged | unchanged | both backends |
| SD-LANG-15 end audit fixes | `str_into_string` rejects a value `if`/`match` and a call whose result borrows an argument; a `move h.t` str field is a field move; LLVM hands the moved buffer over (it was copied and the source buffer leaked); LLVM `Some(q)` binder move in a function with a `cost` clause (invalid IR); `missing_effect` names `move o` only for a single clone; the read-parameter fix suggests `string_from` | `type/foreign_move` | unchanged | both backends |

### 19.31 SD-LANG-16 (open, from SD-LANG-15)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| `str_into_string` length requires under `--no-verify` (Rust) | LLVM checks `len(v) <= 2^40` at run time; the Rust backend emits the argument with no check (a `str` that long cannot be built, but the two backends differ) | none | as R-6e-23b | LLVM checks |
| SD-LANG-15 audit optional tests | an independent UTF-8 width proof for `chars()` (compare `i64(c)` with 128 / 2048 / 65536), a `str_into_string` accept checking the bytes, a `Some(call())` payload byte check; the LLVM `is_ext` vs checker `aggregates` range is unchecked | none | as R-6q-6b / R-6e-23b / R-6e-31k | tests only |
| LLVM `Option<P>` drop | an `Option<P>` local over an R-6e-31g record is not in the LLVM scope drop list (`is_ext_t` false), so its payload buffers are not freed at scope end (no wrong result, a leak) | none | none | leak |
| b18 owned binders | unchanged from 19.29; also a bare `Some::<P>(q)` of a binder of an owned enum local is `type/foreign_move` ("moving a borrowed parameter") though Rust moves it; `Some::<P>(move q)` works (runtime test `sdl15_some_binder_move`) | `type/foreign_move` (false reject) | ownership only | n/a |
| R-6o-8 A2/A3, `Option<str>` view local, remaining R-6e-31h direct tests (`while let` view, map view field scrutinee, nested `vec_get` exclusion) | unchanged from 19.29 (not started in SD-LANG-15, time); SD-LANG-14 audit tests done in 19.30 | as 19.29 | as 19.29 | as 19.29 |
| r10 `encode_utf16()`, r7 `HashMap<[u16], i64>`, f64 / `Vec<f64>` / `Vec<String>` LLVM payload layout, LLVM `take o: Option<P>`, LLVM `vec_drain` | unchanged from 19.29 | as 19.29 | as 19.29 | rust_only today |
| grok gap 20 source change | SHAPE-DIFF-18 work | none | unchanged | n/a |

### 19.32 SD-LANG-16 (2026-12-02)

| item | rule | rejects | proof story | LLVM |
|---|---|---|---|---|
| gaps 62/58: `ref S` of a user struct | R-6g9-21: `ref S` of a plain (non-generic, non-borrowing) user struct is a read parameter or an immutable local of a non-generic function; Rust passes and binds `&S`, the checker and verifier see `S` | `mut`, `inout`, `take`, generic, field assign, move of the borrow, whole `inout`/move/reassign of the owner while borrowed (`type/borrow_signature`, `type/borrow_conflict`, `type/immutable`, `type/foreign_move`) | as a read parameter | both backends; LLVM reads the record in place without owning it (runtime test `r6g9_21_ref_struct`) |
| gap 56: `Option` reads in a `pred` | R-6-2a: a pred body may call `is_some` and `some_val` (same `is_some` need of `some_val` as section 6) | a call whose argument does not meet the expanded pred (`verify/call_requires`) | the pred expands into the contract like a written `requires` | n/a (contracts) |
| gap 61: fixed array append source | R-6g4-6a: `arr_append` takes a `[T; N]` source of the same element type | another element type (`type/type_mismatch`), a count past the room (`verify/call_requires`) | as a slice source of length N | both backends (runtime test `r6g4_6a_fixed_src`) |
| gap 59: truncate a `String` | R-6g8-2d: `string_truncate(take s: String, m: i64) -> String` needs `0 <= m <= len(s)` and `is_char_boundary(s, m)`; `x = string_truncate(move x, m)` is `x.truncate(m)` in Rust; `is_char_boundary` takes a `String` | a bare name without `move` (`type/foreign_move`), a range or boundary miss (`verify/call_requires`) | same first m bytes | both backends (runtime tests `r6g8_2d_string_truncate`, `_nv`) |
| gap 60: resize into reserved room | R-6g4-4a: a `vec_resize`/`arr_resize` after `vec_reserve` on the same place in a function emits no second `reserve_exact` | a shrink below the length (`verify/index_oob`) | unchanged | both backends (Rust shape change; `p2_r_u16_buf` golden) |

### 19.33 SD-LANG-17 (open, from SD-LANG-16)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| gap 57: `Vec::from(deque)` | `vec_from_deque(take d: VecDeque<T>) -> Vec<T>` (Rust `Vec::from(d)`, same elements in order) | `type/unknown_fn` | same length and elements | not started |
| gap 32b LLVM `vec_drain` | as 19.27 | `codegen/unsupported_type` | as 19.27 | rust_only today |
| 19.31 rows | `str_into_string` --no-verify length check on Rust, SD-LANG-15 optional tests, LLVM `Option<P>` drop leak, b18 bare `Some(q)` binder false reject, R-6o-8 A2/A3, `Option<str>` view local, remaining R-6e-31h tests, r10/r7/f64 payload rows, grok gap 20 | unchanged (not started in SD-LANG-16, time) | as 19.31 | as 19.31 |
| SD-LANG-16 end audit, open | A5 LLVM `ref S` local copies the record shallowly (owns nothing, never released; check it against a field write of the source in scope); A7 `string_truncate` contract budget under `--foreign-checks all --contract-budget 1`; A8 const-generic `[T; N]` source of `arr_append` rejected; A9 LLVM copies a whole fixed field for `arr_append`; A10 a reserve on another branch skips `reserve_exact` (capacity only) | unchanged | as the rows | A5/A9 LLVM only |
| SD-LANG-16 missing tests | `[u16; 2]` append source, truncate wrapper reject under `--no-verify`, unguarded `some_val` in a predicate (reject), `Result` observers in a predicate | n/a | n/a | n/a |

### 19.34 SD-LANG-17 (2026-12-02)

| item | design | rejects | proof story | LLVM |
|---|---|---|---|---|
| SD-LANG-16 audit A5 | R-6g9-21: the LLVM shallow copy of a `ref S` local is sound because every write to the source while the borrow is live is rejected | field / nested field write, buffer push, `inout` of the source (`type/borrow_conflict`) | unchanged | tests `sdl17_ref_local_field_write`, `_buf_push`, runtime `sdl17_ref_local_buf` |
| SD-LANG-16 audit A7 | R-6g8-2d: the `string_truncate` wrapper charges the contract budget for its ensures prefix compare | a budget too small (`budget` stop) | unchanged | both: LLVM charges `len + m` in `string_truncate` when a budget is set (runtime `sdl17_truncate_budget`) |
| SD-LANG-16 audit A8/A9 | R-6g4-6a: a const-generic `[T; N]` source of `arr_append`; LLVM reads a fixed field source of a local record in place | another element type (`type/type_mismatch`) | as a slice of length N | both backends (runtime `sdl17_append_sources`) |
| SD-LANG-16 audit A10 | R-6g4-4a: a reserve inside a nested block does not skip the later resize's `reserve_exact` | n/a | unchanged | both (spec `r6g4_4a_resize_branch`) |
| SD-LANG-16 missing tests | `[u16; N]` append source, truncate under `--no-verify`, unguarded `some_val` in a pred (`verify/contract_domain`), `Result` observers in a pred (`type/pred_signature`) | as listed | n/a | n/a |
| b18 bare `Some(q)` | R-6e-31k: `o = Some(q)` of a record match binder moves the binder (the match consumes its scrutinee) | binder used after, scrutinee used after, a read parameter scrutinee (`type/foreign_move`) | unchanged | both (runtime `sdl17_some_binder_bare`) |
| LLVM `Option<P>` drop | R-6e-31k: an `Option<P>` local drops its payload at scope end, a whole move zeroes it, an assignment drops the old payload | n/a | n/a | runtime `sdl17_opt_drop` (alloc balance) |
| `str_into_string` --no-verify | R-6e-23b: the hand form only in verified code; the wrapper checks `len <= 2^40` | n/a | unchanged | runtime `sdl17_str_into_string_nv` |
| SD-LANG-15 optional tests | R-6q-6b explicit width, R-6e-23b bytes, R-6e-31k `Some(call())` payload facts | `verify/invariant_preserved`, `verify/ensures` | as the rows | n/a |
| gap 32b LLVM `vec_drain` | R-6e-32: native Vec one memmove of the tail, VecDeque moves its shorter side (prefix drain advances the head); same range check as Rust in unchecked modes | other element kinds stay `codegen/unsupported_type` | as 19.27 | both (runtime `sdl13_vec_drain`, `sdl14_drain_guard_stop`, `sdl17_drain_ring`; spec `r6e_32_drain_llvm` now accept) |
| gap 57 `vec_from_deque` | R-6e-32b: `vec_from_deque(take d: VecDeque<T>) -> Vec<T> ! alloc` keeps the front-to-back order | a borrowed / read deque (`type/foreign_move`), another argument type | `result` equals the deque's elements in order, same length | both: buffer handed over when the head is 0, else reordered into a new buffer (runtime `r6e_32b_from_deque`) |
| R-6e-31h direct tests | `while let Some(p) = t.plan.as_deref()`, a map view field read | moving out of the view (`type/type_mismatch`), a nested Vec of records (`type/foreign_owned_type`) | n/a | Rust (no LLVM HashMap) |
| end audit bug 1 (A and B) | R-6e-31k: a plain name of an `Option<P>` local in an owning position moves when no later statement names it, clones otherwise; LLVM shared the buffer (double free) | n/a | n/a | fixed (runtime `sdl17_opt_name_copy`) |
| end audit bug 2 (B) | R-6e-31k: an arm that reassigns its scrutinee moves the payload into the binder, dropped by the arm; LLVM freed the binder's buffer on the reassign | an arm read of the scrutinee before it (`type/foreign_move`, `sdl17_opt_arm_read`) | n/a | fixed (runtime `sdl17_opt_arm_reassign`) |
| confirm audit (bug 1 follow-up) | R-6e-31k: the move happens only when the name is the whole value of `let`, `=` or `return`; a struct literal `W { a: o, k: plen(o) }` read `o` after moving it (LLVM 40, not 44) | a take argument of a bare name stays `type/foreign_move` | n/a | fixed (runtime `sdl17_opt_name_stmt`, no alloc balance: the `Option<P>` field leak is 19.35) |
| end audit SPEC wording | R-6-2a: unguarded `some_val` is rejected only when the guard is not proved where the pred is expanded; R-6g9-21: LLVM copies the `ref S` record shallowly | n/a | n/a | n/a |

### 19.35 SD-LANG-18 (open, from SD-LANG-17)

| item | design | rejects | proof story | LLVM |
|---|---|---|---|---|
| LLVM `Option<P>` leaks (audit B) | an `Option<P>` struct field, a temporary, and a `take` parameter are not dropped on LLVM (pre-existing) | n/a | n/a | LLVM only |
| LLVM `Some(q)` hidden copy (audit A) | when the scrutinee is reassigned after the match, LLVM copies the payload instead of moving it (performance only) | n/a | n/a | LLVM only |
| LLVM `str_into_string` of an owned call result (audit A) | R-6e-23b says hand-off; LLVM copies with `pruv_copy_v2` | n/a | n/a | LLVM only |
| `string_reserve` budget | the wrapper's compare is not charged to the contract budget (same as the A7 truncate fix) | n/a | n/a | both |
| missing tests (audit A) | LLVM drain range guard present / absent by mode (IR check); R-6g4-6a field address IR check; R-6g4-4a reserve in a loop that runs zero times; R-6e-23b call-site wrapper under `--no-verify` / `--foreign-checks all` / trusted; R-6-2a per-observer rejects for `ok_val` / `err_val` | as listed | n/a | n/a |
| from 19.31, not started | R-6o-8 A2/A3, `Option<str>` view local, r10/r7/f64 payload rows, grok gap 20 | as 19.31 | as 19.31 | as 19.31 |

### 19.36 SD-LANG-18 (2026-12-02)

| item | design | rejects | proof story | LLVM |
|---|---|---|---|---|
| SD21-G1 / R32 `ev_proc_wait_for` | R-6n-1: the wait no longer half-closes stdin; a timeout leaves the handle open and writable | an ensures that the kept slot is write-closed after the wait (`verify/ensures`, must_reject `sdl18_wait_for_closes_stdin`) | the wait_for model keeps `ev_write_open` (symbolic.rs) | both (shared prelude; runtime `g10a_sdl18_wait_keeps_stdin`, `g10a_r23_wait_for`) |
| R27 quiet stderr | R-6l-3: a quiet spawn's stream 2 is an already ended stream with no reader thread (`pruv_proc_ended`) | n/a | unchanged | both (gen check in `g10a_sdl18_wait_keeps_stdin`) |
| R33 descendant holds the pipes | R-6l-5: finish reaps the direct child, then waits at most 50 ms for the output streams; a stream still open is held by a descendant and its reader is detached (counts as ended) | n/a | unchanged | both (runtime `g10p_sdl18_orphan`, `g10a_sdl18_orphan`) |
| LLVM `Option<P>` leaks (19.35, audit B) | R-6e-31k: an `Option<P>` record field is dropped / deep-cloned / freed on assign; `Option<P>` temporaries are freed after the statement (a matched one after the arm); R-6e-31i: a `take o: Option<P>` parameter is owned by the callee on LLVM (was `codegen/unsupported_type`) | n/a | n/a | runtime `sdl18_opt_field`, `_temp`, `_take`, `sdl13_take_opt_struct`, `sdl14_take_opt_shapes` (now both, alloc balance), `sdl17_opt_name_stmt` alloc balance; spec `r6e_31i_llvm` now accept |
| LLVM `Some(q)` hidden copy (19.35, audit A) | R-6e-31k: a top-level `match o` followed by `o = ..` (not reading `o`) moves the binder's last whole-value use | n/a | n/a | runtime `sdl18_opt_match_move` (no clone call) |
| LLVM `str_into_string(call())` (19.35, audit A) | R-6e-23b: an owned call result is handed over after the length check | n/a | n/a | runtime `sdl18_opt_str_handoff` (no `pruv_copy_v2`) |
| `string_reserve` budget (19.35) | R-6g9-14: the checking wrapper charges `len(s) + len(result)` as the truncate wrapper | a budget too small (`budget` stop) | unchanged | both (runtime `sdl18_reserve_budget`) |
| missing tests (19.35, audit A) | R-6e-32 drain guard by mode, R-6g4-6a field address, R-6g4-4a zero-trip reserve loop, R-6e-23b call-site wrapper by flag | R-6-2a: `ok_val` / `err_val` in a pred are `type/pred_signature` (must_reject `sdl18_mt_pred_*_val_unguarded`) | unchanged | runtime `sdl18_mt_drain_checked` / `_verified` / `append_field` / `resize_loop` / `str_into_string_flags` (both), `_trusted` (Rust, see 19.37) |
| end audit A: `ref` view of a moved binder | R-6e-31k: the overwritten-payload move is not used in a function with a `ref` / borrowing-struct local (the view kept reading the old payload: LLVM 9, Rust 1) | n/a | n/a | runtime `sdl18_opt_view_move` |
| end audit A: shared slot error on a failed stderr | R-6l-5: a stream that only sees the other stream's failure is joined only once it ended, else detached (was a 1.5 s wait on a grandchild) | n/a | n/a | both (runtime `g10a_sdl18_orphan_err`) |
| end audit B: `match w.a` arm reassigning `w.a` / `w` | R-6e-31k: the payload moves into the binder first (LLVM read the freed payload) | reading `w.a` in the arm before the write is `type/foreign_move` (must_reject `sdl18_opt_field_arm_read`) | n/a | runtime `sdl18_opt_field_arm_reassign` (both, alloc balance) |
| `string_reserve` budget edge | budget exactly `len(s) + len(result)` fits, one less stops | n/a | unchanged | both (runtime `sdl18_reserve_budget_edge`) |

### 19.37 SD-LANG-19 (open, from SD-LANG-18)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| R28 read into the caller buffer | the hand reads 64 KiB into its own buffer and moves whole lines; Pruv's reader thread copies 8 KiB reads into a byte `VecDeque` and `ev_proc_read_into` copies again. Design: (a) caller-thread reads over unix `poll` for process slots, or (b) the reader moves whole read buffers (`VecDeque<Vec<u8>>` chunks of 64 KiB) so the only copy is chunk to caller buffer; the byte queue is shared with net slots | n/a | unchanged | shared prelude |
| R29 in-flight cap | hand: 16 lines in flight; Pruv: 1 MiB byte cap. Falls out of R28 (b) as a chunk-count cap | n/a | unchanged | shared prelude |
| R30 write from the caller thread | `write_for` copies the data to a writer thread (4 KiB pieces) to keep the R31 deadline; a no-copy form keeping R31 is unix nonblocking stdin + `poll(POLLOUT)` on the caller thread (removes the writer thread; `g10a_r26_writer_panic` / `g10a_r25_write_hook` need new meanings) | n/a | unchanged | shared prelude |
| from 19.31, not started | R-6o-8 A2/A3, `Option<str>` view local, r10/r7/f64 payload rows, grok gap 20 | as 19.31 | as 19.31 | as 19.31 |
| docs | `docs/G10_ASYNC_SPEC.md` still says `ev_proc_wait_for` half-closes stdin, and its R-6l-5 / Windows `close_stdout` wording predates the 50 ms grace (not an allowed path of SD-LANG-18) | n/a | n/a | n/a |
| take owners on a failing body check (end audit A) | R-6e-31i: a `take` parameter (also `Option<P>`) is freed by `run_fail` only when a contract that reads it fails on entry; a body check (or cost check) that fails leaks it on LLVM | n/a | n/a | LLVM only |
| nested last use of a matched binder (end audit A) | R-6e-31k: a binder's last use inside an `if` / loop of the `Some` arm still clones before `o = ..` (performance only) | n/a | n/a | LLVM only |
| `ev_proc_wait_for(.., 0)` after a write timeout (end audit A) | a blocked writer thread is still granted the 50 ms finish grace | n/a | unchanged | shared prelude |
| trusted fn + `str_into_string` on LLVM | `internal_error` "foreign_shim: unsupported catalog operation str_into_string" (pre-existing; runtime `sdl18_mt_str_into_string_trusted` is Rust only) | n/a | n/a | LLVM only |

### 19.38 SD-LANG-19 (2026-12-02)

| item | design | rejects | proof story | LLVM |
|---|---|---|---|---|
| R28 / R29 read buffers (19.37) | R-6l-6: design (b). A loop reader thread (process stream, socket) reads into a 64 KiB buffer and queues the buffer itself (`PruvEvBuf`, a chunk queue with a front offset and a byte count; a read under 16 KiB is copied into a fitting buffer); reads copy from the chunks into the caller buffer (a short read is copied twice: into its fitting buffer, then out), a collector `recv` takes a whole chunk. The 1 MiB in-flight cap counts bytes per output stream (at most 16 full chunks); a queue filled before a collector attaches may exceed it | `ev_proc_read` max 0 (`verify/call_requires`, spec `r6l_6_read_zero`) | unchanged | shared prelude (runtime g10a / g10n / g10p groups, proc consumers' piece tests) |
| `ev_proc_wait_for(.., 0)` after a write timeout (19.37) | R-6l-5b: a writer that missed its `ev_proc_write_for` deadline is left at once, so a later end of the slot waits only for the output streams; a left writer that already ended is still joined and its panic reports code 8 (end audit A) | an ensures that the zero-time wait ended the slot (`verify/ensures`, spec `r6l_5b_wait_not_ended`) | unchanged | shared prelude (runtime `g10a_sdl19_write_timeout_wait`, both, < 70 ms; child mode `orphan_in`; `g10a_sdl19_left_writer_panic`, hook `writer_left_panic`) |
| docs (19.37) | `docs/G10_ASYNC_SPEC.md`: the "may block" bullet and DEADLINE rule 7 state the 50 ms grace (R-6l-5) and R-6l-5b (DEADLINE rule 7: a left writer's panic is still reported) | n/a | n/a | n/a |
| trusted fn + `str_into_string` (19.37) | R-6e-23b: `str_into_string` is not routed through the foreign shim; LLVM lowers it natively (length check, buffer hand-over) | n/a | unchanged | runtime `sdl18_mt_str_into_string_trusted` now both (IR: `2^40` check, no `pruv_copy_v2`) |
| take owners on a failing body / cost check (19.37) | R-6e-31i: on a failing body check or cost check LLVM frees every still-owned `take` parameter (owned descriptor, `Option<P>`, native vec of handoff records) through the scope slots (a move empties its slot, so a moved parameter is not freed again); the return cost check runs before the scopes are released and frees the pending result; a call's cost check runs before the moved arguments leave the temporaries | n/a | n/a | runtime `sdl19_take_fail_body`, `sdl19_take_fail_cost`, `sdl19_take_call_cost` (the call-site cost check of a cost-metered `relay` stops with moved `String` / `Vec` `take` arguments, end audit A; the moved owner also stays a pending temporary in callers without `take` parameters), `sdl19_take_fail_substr` (a `substr` boundary stop with a live `take`, end audit A) (alloc balance at the stop); string slice and `substr` guards report through `pruv_panic_slice` instead of re-entering `pruv_substr` on a freed base |
| nested last use of a matched binder (19.37) | R-6e-31k: the binder's last whole-value use inside an `if` branch of the `Some` arm (not a loop) also moves before `o = ..`; the other path leaves the payload in `o`, freed by the assignment | n/a | n/a | runtime `sdl19_opt_match_move_nested` (no clone call, both branches, alloc balance) |
| gap U8c / grok H11 | R-6b-5a: `is_char_boundary(s, i)` of a `s: str` assumes W(s) (valid UTF-8) on its call path in every function, so a scan-found ASCII index, a lead-byte mask and a clipped-length bound prove the boundary as the hand gets it from `str` | the ASCII test `s[i] < 128` taken as the boundary (a lead byte is one too) and `room - 2`, which does not hold even with the scan invariant (a 4-byte character) (`verify/ensures`, spec `r6b_5a_ascii_not_boundary`, `r6b_5a_clip_2`) | the W(s) assumption of R-6b-5 extended to the `is_char_boundary` call | n/a (proof only) |
| R-6o-8 A2 (19.31) | a nested reveal block keeps the equations of an enclosing block's function; the inner end drops only its own occurrences | a use of the inner function's equation after its block (`verify/assert`, spec `r6o_8_nested_drop`) | the unreveal drops one occurrence per id it recorded; an unscoped `reveal` keeps the equations a scoped block recorded in its body (end audit B, spec `r6o_8_unscoped_inner` reject) | n/a (proof only) |

- Status: SD-LANG-19: R28/R29 chunk queue (R-6l-6), write-timeout writer left without grace (R-6l-5b), G10_ASYNC_SPEC docs,
  LLVM trusted `str_into_string`, take owners freed on body / cost / slice stops, nested binder move, U8c / grok H11
  (R-6b-5a), R-6o-8 A2 and the unscoped-reveal fix closed; end audit A/B and one confirm audit each applied; R30,
  P18a-2 (LLVM f64), U8c without the scan invariant and the 19.31 rest move to SD-LANG-20 (19.39).

### 19.39 SD-LANG-20 (open, from SD-LANG-19)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| R30 write from the caller thread (19.37) | not started: the writer thread stays for the R31 deadline; the design of 19.37 (unix nonblocking stdin + `poll(POLLOUT)` on the caller thread) is unchanged | n/a | unchanged | shared prelude |
| P18a-2 `str_parse_f64` on LLVM | `f64` is wholly Rust-only on LLVM (`codegen/unsupported_type` "f64 (P18a)"), so the parse needs the f64 value type on LLVM first (probe `r35`) | n/a | unchanged | LLVM only |
| from 19.31, not started | R-6o-8 A3, `Option<str>` view local, r10/r7/f64 payload rows, grok gap 20 (needs `pkgs/`, read only in SD-LANG-19) | as 19.31 | as 19.31 | as 19.31 |
| U8c without the scan invariant | the hand calls `floor_char_boundary`; Pruv still needs the user loop invariant `forall j in k + 1..room + 1: !is_char_boundary(s, j)` (R-6b-5a). A library `floor_char_boundary` with that ensures would remove it | n/a | unchanged | n/a |
| observe facts after `unreveal` (end audit A/B) | a recorded observation of a function stays deduplicated after its block ends; no wrong accept: a later read re-adds nothing (weakening only). Since R-6b-5a this can drop a UTF-8 fact: an opaque body reading a `str` field of a struct parameter in `is_char_boundary` assumes W under its block, and after the block a new read of that field adds no W (end audit A/B confirm) | n/a | weakening only | n/a |
| optional audit tests | chunk attach-order (R-6l-6 queue filled before a collector), writer slot reuse after a left writer, `opt_match_move` with a move in both branches, `r6o_8` nested outer drop | n/a | n/a | runtime / spec |
| a failing non-cost check in a function without `take` parameters (confirm audit A) | `run_fail` frees temporaries and scopes only for cost / vec_get / freed-requires / foreign-string stops or when the function has `take` parameters, so `sink(move s, 1 / d)` with `d == 0` in such a caller leaves `s` to the process exit (pre-existing policy, not a regression) | n/a | n/a | LLVM only |
| writer panic after the slot end | a deterministic test of a left writer that panics after `ev_proc_wait_for` returned (today the panic is lost by design; only the already-ended case is tested) | n/a | n/a | shared prelude |
### 19.40 SD-LANG-20 (2026-12-02)

| item | rule | rejects | proof story | LLVM |
|---|---|---|---|---|
| a failing non-cost check without `take` parameters (19.39, SD-LANG-19 confirm audit A) | R-6e-31i: every failing check frees the pending temporaries (a moved owner waiting as a call argument) and the open scopes, whatever the stop and whether or not the function has `take` parameters; the failing function's own owners only (the rest is the 19.41 row "R-6e-31i owners outside the failing function's scopes") | n/a | n/a | runtime `sdl20_fail_moved_local` (`sink(move s, 1 / d)`), `sdl20_fail_scope_local` (an index stop inside a loop scope); alloc balance at the stop, both leaked before |
| U8c without the scan invariant (19.39) | R-6b-5b: code-only builtin `floor_char_boundary(s, i)` (hand `str::floor_char_boundary`); obligation `0 <= i`; result `r` with `0 <= r <= min(i, len(s))`, `is_char_boundary(s, r)`, no boundary above `r` up to `min(i, len(s))`, and on a `str` also W and `r + 3 >= min(i, len(s))` | `room - 2`, a negative index (`verify/index_oob`), a contract use (`type/effect_in_contract`), `r == i` below the end (spec `r6b_5b_floor_2` .. `_5`) | fresh value with the facts above | both: Rust emits the std call, LLVM an inline backward loop over continuation bytes (runtime `sdl20_floor_cb`, values equal to hand Rust, `sdl20_floor_cb_neg` under `--no-verify`) |
| observe facts after `unreveal` (19.39, end audit A/B) | R-6o-8: a fact the block's end drops leaves the per-path dedup set, so a later read of a `str` field adds W again | still rejected: two non-boundaries do not make the next index a boundary (spec `r6o_8_obs_after_block_2`) | a re-added fact is the same read's fact (weakening removed) | n/a (proof only; spec `r6o_8_obs_after_block` accept, rejected before) |
| P18a-2 `str_parse_f64` on LLVM (19.39) | design only (over the 40 minute cap): see 19.41 and the R-6z1-5 llvm_pending note | n/a | unchanged | not started |
| optional audit tests (19.39) | R-6o-8 outer block end drops its equation after a nested block (spec `r6o_8_nested_outer_drop` reject); R-6e-31k a move on each `if` branch into a different place (runtime `sdl20_opt_match_move_both`, no clone call, alloc balance) | as listed | unchanged | both |
| end audit fixes (A Codex, B Claude) | a temporary `String` argument of `floor_char_boundary` is bound in a match scrutinee on Rust (was E0716 risk; runtime `sdl20_floor_cb_tmp`); `unreveal` removes dropped facts in one mark pass and one retain (O(P + D), was O(D x P)); a `String` argument gets no W (spec `r6b_5b_floor_6` reject); SPEC wording of R-6e-31i scope, R-6o-8 term ids, the W list and the f64 note (select, not `minnum`) | `r6b_5b_floor_6` | unchanged | LLVM failure blocks share one pad per live-owner state and stop (the R-6e-31i releases had made a `--no-verify` function with 40 `String` locals and 2000 checks 2.6x slower to compile: 0.32 s -> 0.84 s; now 0.26 s, `.ll` 1.86 MB -> 1.80 MB against the base build); confirm audits: the pad key resets the spill-slot and quantifier counters too, and a pending temporary is released at the check site (its register differs per check, so it had split the pads: 2000 `sink(string_from("y"), v[i + k])` calls with 40 `String` locals gave 4042 pads, `.ll` 9.98 MB, clang -O2 18.4 s; now 42 pads, 2.55 MB, 3.5 s; the leaking base build 5.94 MB, 2.1 s) |

### 19.41 SD-LANG-21 (open, from SD-LANG-20)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| P18a-2 LLVM f64 (Codex estimate 180-260 minutes for the smallest complete path) | `double` scalars: `fadd`/`fsub`/`fmul`/`fdiv` with no fast-math flags (no contraction), `fcmp olt/ole/ogt/oge/oeq`, `une` for `!=`, `llvm.fabs`, `min`/`max`/`clamp` with Rust's NaN rules (not bare `minnum`), `sitofp` / proved `fptosi`; an `f64` payload or field stored as its 8-byte bit pattern in the existing i64 slot; host ABI `double`; `str_parse_f64` a runtime routine that first matches Rust's `f64` grammar (sign, digits with optional dot and exponent, `inf` / `infinity` / `nan` in any case; no hex, no leading space) and then rounds correctly; `string_push_f64` a shortest round-trip formatter equal to Rust `Display` (no exponent); every form checked byte-for-byte against the Rust backend | `codegen/unsupported_type` "f64 (P18a)" | unchanged | LLVM only |
| R30 write from the caller thread (19.39) | not started: design of 19.37 unchanged | n/a | unchanged | shared prelude |
| from 19.31, not started | R-6o-8 A3, `Option<str>` view local, r10/r7/f64 payload rows, grok gap 20 (needs `pkgs/`, read only) | as 19.31 | as 19.31 | as 19.31 |
| `floor_char_boundary` on a `String` | the value is right on both backends, but a `String` argument does not get W (as R-6b-5a), so `r + 3 >= m` is not known; extend W to `String` arguments of `is_char_boundary` / `floor_char_boundary` together | n/a (incomplete) | unchanged | n/a |
| writer panic after the slot end (19.39) | a deterministic test of a left writer that panics after `ev_proc_wait_for` returned | n/a | n/a | shared prelude |
| optional audit tests (19.39, rest) | chunk attach-order (R-6l-6 queue filled before a collector), writer slot reuse after a left writer | n/a | n/a | runtime |
| R-6e-31i owners outside the failing function's scopes (end audits A, B) | a caller's locals when a callee stops, a struct literal under construction, a `return` result being built (`return W { data: truncate(x, 2), n: 1 / d }` under `--no-verify` leaves `x`: it is recorded in `ret_moved`, not in temps) and contract-evaluation regions are left to the process exit on LLVM; Rust unwinding drops them | n/a | n/a | LLVM only |
| a string literal argument of `is_char_boundary` / `floor_char_boundary` | counts as an allocation (`missing_effect` without `! alloc`), as before SD-LANG-20 for `is_char_boundary`; pass it as a static `&str` like `str_parse_i64` (R-6e-28) on both backends | `effect/missing_effect` | unchanged | both |
| R-6o-8 recursive values after `unreveal` | the size / well-formedness facts of a recursive value first observed in a block keep their term id in the dedup set, so a later read does not repeat them (weakening only) | correct programs may be rejected | unchanged | n/a |
| R-6e-31i tests (end audit B) | only `String` locals are tested; add collection, extended record, `Option<P>` locals, a consuming `match` binder and scrutinee, and a value `if` at a failing check | n/a | n/a | runtime |

### 19.42 SD-LANG-21 (2026-12-02)

| item | rule | change | tests | LLVM |
|---|---|---|---|---|
| SD25-G3 prover stability (SHAPE-DIFF-25 gap; blocked json J1/A3 and gap rows 9, 10) | R-8-2 | a declaration no function uses changed other functions' queries: sorts were named by declaration position (`m1t13!` vs `m1t14!`) and generics by a program-wide first-use counter, and z3's search depends on names. Sorts are now named by type text only. The capped retry checks the query's printed SMT-LIB text in a fresh context (the translated copy gave up at 20M on a query the text form proves at 7.3M). mcp and codex with the J1/A3 `Units` patch verify | `tests/spec/r8_2_*`, cargo `pruv-proof/tests/unrelated_decls.rs` (fails before), `rlimit_check.rs` capped retry keeps the model | n/a (verifier) |
| SD25-G2 trigger at a let-bound index (mcp `field` / `fields4` hint) | R-8-3 | `let v = j + 1` stays the expanded term in every query (naming it in every query sent the mcp skip-link quantifiers into matching loops: 12 new verify_unknown); an obligation that ends Unknown with no model is asked once more with the let terms named and `v = j + 1` added; only unsat counts | `tests/spec/r8_3_let_trigger*` (accept is verify_unknown before) | n/a (verifier) |
| end audit (A Codex, B Claude) | R-8-2, R-8-3 | m3_all found the text read-back misreading a query that declares `a!N` (z3 names its `let` aliases `a!N`; runtime/lgaps18_word_mask aborted): such a query keeps the translated copy, and a parse error falls back instead of aborting. The audits found two instances of one generic type sharing constructor names (text not readable back), instance names dropping a type parameter's owner, and R-8-3 constants named by a context-wide term id: instances and constructors are now named by the structural key, constants `{local}!let{n}` by their place in the function; SPEC wording of both rows corrected | cargo `unrelated_decls.rs` two instances read back and the R-8-3 retry query unchanged by an unrelated module (both fail on the previous naming), sys.rs unit test of the `a!N` check, `tests/spec/r8_3_two_lets_reject` | n/a (verifier) |

### 19.43 SD-LANG-22 (open, from SD-LANG-21)

All 19.41 rows except SD25-G2 / SD25-G3 carry over unchanged (the 2-hour cap was spent on the two prover rows):
P18a-2 LLVM f64 (main runs it as its own bundle), R30, 19.31 rest, W for `String` arguments of `is_char_boundary` /
`floor_char_boundary`, the writer panic after the slot end test, optional audit tests, R-6e-31i owners outside the
failing function's scopes and its test gaps, the string literal argument as a static `&str`, R-6o-8 recursive values
after `unreveal`, and the `fail_args` `_ => vec![]` default arm (SD-LANG-20 confirm audit, not yet a row). New:

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| R-8-3 retry scope | the retry runs only after an Unknown verdict; a let whose term reaches the goal only through a loop havoc or a call summary is not named (the pair is per path); measure whether naming lets also in the first query is affordable once the matching-loop shapes in pkgs (`tape[6 * tape[6 * t + 4] + 3]`) carry explicit triggers | n/a | unchanged | n/a |
| fresh constant names in read-back text | not reproduced (end audit B): z3 fresh names (`parse_value!N`, `base!k`) could print alike in one query; a clash would now fall back to the translated copy (no abort), but the R-8-2 read-back would be lost for that query | n/a | R-8-2 | n/a |
| R-8-3 reject test that reaches the retry | confirm audit A: r8_3_two_lets_reject is rejected by a counterexample on the first check, so no reject test runs the retry with two `!let` constants | n/a | R-8-3 | n/a |
| mcp hint removal | without the proof-only `assert forall t in v..v+1` hints in bench/l3/mcp/packet.pruv the mcp build did not finish in 13 minutes (with them: ok); R-8-3 closes the reduced repro only, so the hints stay until the retry also covers that shape | n/a | R-8-3 | n/a |

### 19.44 SD-LANG-22 (2026-12-02)

| item | rule | change | tests | LLVM |
|---|---|---|---|---|
| R33 runtime join poll (codex perf FAIL, 34% of samples in `pruv_ev_end` sleep) | R-6l-5c | a process slot end waited for its stdin writer with a `thread::sleep(1 ms)` loop up to the grace; the writer now sets `done` and wakes the job condvar as its last step (a drop guard, so also on a panic), and the end waits on the condvar until `done` or the grace, then joins. Order, grace, left writers (R-6l-5b) and code 8 unchanged | `tests/runtime/g10a_sdl22_close_after_write` (hook `slow_writer_end`: the writer ends 300 us after the end starts waiting; the fastest of 60 kill-path rounds must be under 1 ms, the poll build takes 1.69 ms; no loop thread outlives the close, a build that leaves the writer at once fails it), `tests/runtime/g10a_sdl22_close_past_grace` (hook `writer_past_grace`: a writer past the 50 ms grace is left, not joined), `tests/spec/r6l_5c_*` (the loop keeps its exit code) | both (shared runtime through the shim) |
| R-8-3 reject test that reaches the retry (19.43) | R-8-3 | `tests/spec/r8_3_two_lets_retry_reject`: the first check of `j <= stop` after `j = tape[6 * v + 3]` gives up with no model, the retry names `v!let` and `w!let` and is not unsat, `verify_unknown` stands. The older reject tests (`r8_3_let_trigger_reject`, `r8_3_two_lets_reject`) are rejected with a counterexample before any retry | cargo `unrelated_decls.rs` `two_lets_reject_reaches_the_retry` (the line-18 obligation: first attempt unknown, a later attempt names both lets and stays unknown) | n/a (verifier) |
| end audit | - | A (spec check) found: R30 (the writer took the request bytes out of the job while it wrote a piece, so a request whose write timed out stayed whole in memory until the left writer ended; before, at most one 4 KiB piece) - reverted, R30 back to 19.45; the R33 test could not tell a poll or a detached writer from the join - hook synchronized with the wait and a thread count added; R-6l-5c did not state the grace exception - stated, past-grace test added; the cargo retry check and the r6l_5c accept test were loose - tightened. B (wrong accepted programs) found none required | the rows above | - |

### 19.45 SD-LANG-23 (open, from SD-LANG-22)

All 19.43 rows except the retry-reaching reject test carry over (R-8-3 retry scope, fresh constant names in read-back
text, mcp hint removal), and so do the 19.41 rows listed there (P18a-2 LLVM f64, 19.31 rest, W for `String` arguments of
`is_char_boundary` / `floor_char_boundary`, writer panic after the slot end test, optional audit tests, R-6e-31i owners
outside the failing function's scopes and its test gaps, the string literal argument as a static `&str`, R-6o-8, the
`fail_args` default arm). New:

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| R28/R29 receive path | a read under 16 KiB is copied into a fitting buffer for the queue and copied again into the caller buffer (the hand also copies twice: line split, then `extend_from_slice`). Reading into the caller buffer needs the reader thread to hand its stream back (or a non-blocking read on the caller thread when the caller waits and the queue is empty); the reader-thread design (one thread per socket / pipe, 1 MiB cap, chunk queue) has to change, which did not fit the cap | n/a | unchanged (runtime only) | both |
| R30/R31 send path | the writer copies each 4096-byte piece (`to_vec`) and `ev_proc_write_for` copies the request once into the job (`data.to_vec()`); a write waits on the writer thread. Writing from the job's bytes without the piece copy (SD-LANG-22 R30) was reverted: a write that timed out then kept the whole request alive until the left writer ended. The piece copy goes with the direct write below, not on its own. Hand shape: one direct write of the borrowed bytes on the caller thread; with the R31 deadline that is a non-blocking write plus `poll(POLLOUT)` until the deadline on unix (fcntl O_NONBLOCK, restored after), the writer thread kept for Windows. The writer test hooks (`write_for`, `writer_panic`, `writer_left_panic`, `slow_writer_end`) and their rows must move to the new path | n/a | unchanged | both |
| codex perf after R33 | not measured in SD-LANG-22: the machine load stayed at 9-23 for the whole bundle (the rule is load < 6); `work/sdlang22/perf_run.sh` measures before (main build) and after (this build) with 7 rounds | n/a | n/a | n/a |

### 19.46 SD-LANG-23 (2026-12-02)

| item | rule | change | tests | LLVM |
|---|---|---|---|---|
| R30/R31 send path (19.45) | R-6l-5d (R-6l-5b / R-6l-5c now apply only off unix) | on unix `ev_proc_write_for` writes the caller's borrowed bytes on the caller thread: the child stdin fd is set `O_NONBLOCK`, the loop writes, a `WouldBlock` polls `POLLOUT` until the deadline (ms rounded up), the fd flags are restored on every exit; an error or the deadline half-closes stdin as before (slot not failed). No `data.to_vec()`, no per-piece copy, no thread; the writer thread stays off unix. Hook `write_for` moved to the direct path; `writer_panic`, `writer_left_panic`, `slow_writer_end`, `writer_past_grace` stay on the writer path (no thread on unix), their unix test branches assert the direct-path result | `tests/runtime/g10a_sdl23_write_deadline_memory` (counting allocator: an 8 MiB request to a child that never reads, deadline 30 ms, three rounds; peak growth < 1 MiB, live growth after the call < 64 KiB, no loop thread, under 1 s), unix branches of `g10a_r26_writer_panic`, `g10a_sdl19_left_writer_panic`, `g10a_sdl22_close_past_grace`, `tests/spec/r6l_5d_write_for_then_wait` (accept), `tests/spec/r6l_5d_close_after_half` (reject `call_requires`) | both (shared runtime through the shim) |

### 19.47 SD-LANG-24 (open, from SD-LANG-23)

All 19.45 rows except R30/R31 carry over: R28/R29 receive path (unchanged design note), codex perf after R33 together
with the per-cell before/after of R30/R31 (see the SD-LANG-23 notes for what was measured), and the 19.43 / 19.41 rows
listed there (R-8-3 retry scope, fresh constant names in read-back text, mcp hint removal, P18a-2 LLVM f64, 19.31 rest,
W for `String` arguments of `is_char_boundary` / `floor_char_boundary`, writer panic after the slot end test (now off
unix only), optional audit tests, R-6e-31i owners outside the failing function's scopes and its test gaps, the string
literal argument as a static `&str`, R-6o-8, the `fail_args` default arm). The 2-hour cap was spent on R30/R31, its
tests and the codex perf setup.

### 19.48 SD-LANG-24 (2026-12-02)

| item | rule | change | tests | LLVM |
|---|---|---|---|---|
| R28/R29 receive path (19.45) | R-6l-5e | on unix a loop process slot has no reader threads: the child's stdout / stderr pipes are non-blocking, `ev_wait` polls them (no condvar wake), `ev_proc_read_into` reads the pipe straight into the caller's buffer when nothing is queued (no `to_vec`, no queue chunk, no second copy). The queue (1 MiB cap per stream, as before) is used only to classify a hang-up, for a stream reported ready twice with no read in between, and for bytes read while `ev_proc_wait_for` or a stdin write waits. Threads stay off unix, on a target with no claimed `O_NONBLOCK`, for hooked streams, for process ops outside a loop (started lazily) and in a loop that also has a socket / listener / threaded slot. `pruv_proc_drain` uses stack buffers (no 64 KiB heap buffer) | `tests/runtime/g10a_sdl24_direct_read` (args, a line split in two writes 300 ms apart, a deadline on a quiet child, 512 KiB and 1.5 MiB on both streams against the cap, no thread), `tests/runtime/g10a_sdl24_read_deadline_memory` (counting allocator: a child floods 8 MiB, reads until a 100 ms deadline, three rounds; peak growth < 112 KiB, live < 64 KiB, no thread; the reader-thread build grows 358-403 KiB), `tests/spec/r6l_5e_read_until_end` (accept), `tests/spec/r6l_5e_read_after_close` (reject `assert`), all g10a / g10p runtime rows | both (shared runtime through the shim) |
| O_NONBLOCK per target (19.41, SD-LANG-23 audit B) | R-6l-5e | the `fcntl` flag is a per-target constant (Linux / Android `0o4000`, MIPS `0o200`, SPARC `0x4000`, Apple / BSD `4`, Solaris / illumos `0x80`); any other unix target gets 0, which keeps the writer and reader threads, so no wrong flag is set | cargo `async_prelude_nonblock_targets` | both |
| end audit | R-6l-5e | A (Codex, spec check) and B (Claude, wrong programs) found: a queue at exactly the 1 MiB cap never read the pipe again, so a child that wrote exactly 1 MiB and exited kept its slot in `ev_proc_wait_for` (the reader thread reported end of file with a full queue) - one more byte is read at the cap; `pruv_ev_pipe_fill` kept a 64 KiB allocation per short read - `pruv_ev_chunk`; the end drain checked its 50 ms bound only on `WouldBlock`, so a descendant that kept writing held `ev_close` - bound checked after every read; `seen` was not reset by a read from the queue - reset; §6n / R-6l-5e text on the shared buffer and the empty queue - fixed; the memory test's heap bound now applies only where pipes are read directly. Confirm audits (both branches): the cap+1 read also needs the full stream polled (`ev_wait` probe, stdin write, `ev_proc_wait_for`: `<=` cap) - fixed; an interrupted drain read now checks the bound too; the first drain test could pass on the old code - replaced by a hooked one; `pruv_ev_pipe_fill` no longer allocates a replacement 64 KiB buffer. The rest went to 19.49 | `exact` in `tests/runtime/g10a_sdl24_direct_read` (old code: -5), `tests/runtime/g10a_sdl24_drain_busy` (hook `drain_busy`; old drain: 3.01 s, bound 1.5 s) | both |
| codex read cells, line-level difference (item 1) and perf | - | measured 7 rounds, load < 6: rust M time 1.099 -> 1.089, L 1.222 -> 1.159; llvm M 1.120 -> 1.069, L 1.167 -> 1.121; rss 1.033-1.058 -> 0.956-1.034, no cell worse. Still > 1.0x: see 19.49 | `work/sdlang24/perf_run.sh` (not committed) | both |
| final run after the last fix | - | full runtime group `--backend both` (rs + llvm) 4296/4296; must_reject 1846/1846; g8_frontend 39/39; spec_trace 1/1; m3_all quick goldens updated, no FAIL; diff_rust fuzz 45050/45050; l3_abi 3/3 (0 changed); bench req test_impl 160 runs, unexplained 0 | all runtime rows | both |

### 19.49 SD-LANG-25 (open, from SD-LANG-24)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| codex read cells still 1.06-1.16x time | hand: a reader thread reads and splits lines in parallel with the caller's JSON handling; the caller wakes once per line batch. Pruv after R-6l-5e: one thread does poll + read + line scan + handling in series, 2-3 syscalls per 64 KiB chunk (`begin`'s `ev_wait(q,0)` probe poll(0), then the read; with nothing ready a blocking poll and an EAGAIN read). Closing it needs either overlap (a reader that hands over whole lines) or one syscall per chunk (read first, poll only on EAGAIN); both change the transport `receive` shape in pkgs or the `ev_wait` contract | n/a | unchanged (runtime only) | both |
| R-6l-5e audit rest (19.48 end audit) | not fixed in SD-LANG-24: (1) a `poll` that keeps failing (not EINTR) is retried at once in `ev_wait`; (2) a process outside a loop has no threads until its first proc op (started lazily), so a child that fills a pipe before it is added or read is held, where a spawn-time reader drained it (docs/G10_PROC_SPEC.md "independent drain"); (3) `ev_proc_wait_for` and stdin writes drain only their own slot, so another direct slot's child is held at the pipe size while they wait (the threads drained every slot); (4) `ev_proc_read_into` with an empty `dst` cannot observe end of file on a direct pipe; (5) a failed thread spawn in `pruv_ev_direct_mixed` leaves read error 7 instead of setup error 2, and a failed discard thread in `pruv_proc_drain` is not reported; (6) tests: `gather` end reason and first piece, last event of the deadline test, `proc_read` outside a loop on both pipes and `read1` errors, the `proc_io` hook without stdin, the MIPS / SPARC pair in `async_prelude_nonblock_targets`; (7) illumos / Solaris `nfds_t` width for the direct `poll` | n/a | unchanged | both |

All 19.47 carry-over rows stay open except R28/R29 and O_NONBLOCK: R-8-3 retry scope, fresh constant names (`a!N`) in
read-back text, mcp hint removal, P18a-2 LLVM f64 (out of scope), 19.31 rest, W for `String` arguments of
`is_char_boundary` / `floor_char_boundary`, writer panic after the slot end test (off unix only), optional audit tests,
R-6e-31i owners outside the failing function's scopes and its test gaps, the string literal argument as a static `&str`,
R-6o-8, the `fail_args` default arm. The 2-hour cap went to R28/R29, its tests and three perf rounds.

### 19.50 SD-LANG-25 (2026-12-02)

| item | rule | change | tests | LLVM |
|---|---|---|---|---|
| codex read cells, one syscall per chunk (19.49) | transport `receive` (bench/l3/pkgs/transport, no language rule) | when the buffered bytes give no line, a live slot reads first (`ev_proc_read_into`, one `read`); a complete line is returned without looking at the overall / init timers, as the hand's `recv_timeout` returns a ready line before it looks at its deadline (bytes with no complete line look at the timers with `ev_wait(0)`, end audit); nothing read (`EAGAIN`) or end of file runs the timers and the 10 ms wait as before. Streaming: 1 syscall per 64 KiB chunk (was 2: probe `poll(0)` + read); waiting: 4 (was 5). Rules: ordering - data before timers (as the hand); EOF - unchanged path; deadline - looked at unless a complete line is ready (a child that writes without a newline past the deadline times out, as the hand); a chunk with no line adds that `poll(0)`; cap - `take` unchanged | codex `test_impl.py` 160/160 (ts, hand, rs/rust, rs/llvm), grok 254/254 both pairs, mcp 24/24 (main build and this build) | both (Pruv package) |
| R-6l-5e audit rest (19.49 (1)-(7)) | R-6l-5e, G10_PROC_SPEC 2.5 | (1) a failing `poll` (not EINTR) is not retried at once: `ev_wait` starts the direct slots' reader threads and waits on the condvar, `ev_proc_wait_for` waits out the slice; (2) docs: a process outside a loop drains from its first proc op (`proc_read`, `proc_read_all`, `proc_write`, `proc_wait`), not from spawn; (3) `ev_proc_wait_for` and stdin writes read every other live direct slot into its queue too; (4) an empty `dst` reads the pipe once into the queue, so end of file is still seen; (5) a reader thread that cannot start gives setup error 2 as a slot error event (kind 5), a discard thread that cannot start is reported; (6) cargo test checks the MIPS / SPARC pair; (7) `nfds_t` is `c_ulong` on Linux / Android / Solaris / illumos, `c_uint` elsewhere | `tests/runtime/g10a_sdl25_poll_fail` (hook `poll_fail`), `g10a_sdl25_direct_spawn_fail` (hook `direct_spawn_fail`), `g10a_sdl25_direct_more` (other slot >= 1 MiB at once after `ev_proc_wait_for` / a 300 ms stdin write on another slot; empty reads), cargo `async_prelude_nonblock_targets` | both (shared runtime through the shim) |
| ghost let (design) | SPEC §6 design note "Ghost locals" | design only: `ghost let` binds a proof-only local (pkgs/parse `container` `key_start` / `value_start`) that the code generators erase; effect-free initializer, contract-only uses, immutable; planned diagnostics `ghost/effect`, `ghost/runtime_use`, `ghost/mut`. Today `ghost` is a parse `syntax` error | none yet (planned in 19.51) | both would emit nothing |
| SD-LANG-25 end audit (A: Codex gpt-6.2-astra xhigh, B: Claude opus high) | R-6l-5e, transport `receive` | fixed: a real reader start failure reports 2, not the dropped sender's 7 (hook now fails the start the same way); `ev_add_process` reports a reader that cannot start as 2; `ev_proc_write` to a thread-read slot reads the other direct slots too; `ev_proc_wait_for` reads other slots once per stream per pass (the waited slot to empty); direct reads go to a stack buffer (no 64 KiB allocation per empty read); `ev_wait(0)` reaches the thread fallback on a failing poll; the `poll_fail` hook replaces the poll; `ev_proc_wait` on a running child starts the other direct slots' reader threads (B1); transport `fill` looks at the timers (no wait) after bytes with no complete line, so a child writing with no newline times out as hand `recv_timeout` does; G10_PROC_SPEC 2.5 scoped to the async runtime on unix; `direct_spawn_fail` asserts its result on unix only | [direct_more](../tests/runtime/g10a_sdl25_direct_more.pruv) (`queued` how 3: `ev_proc_wait`), [direct_spawn_fail](../tests/runtime/g10a_sdl25_direct_spawn_fail.pruv) (now gives 2 through the dropped sender path), [poll_fail](../tests/runtime/g10a_sdl25_poll_fail.pruv) | both |
| SD-LANG-25 confirm audit (Codex gpt-6.2-astra xhigh) | R-6l-5e | F2-F11 and B1 confirmed; fixed after it: the `direct_spawn_fail` hook fails only a slot that has a direct pipe (as `pruv_proc_start`); a later read error no longer replaces a slot's first error (setup 2 stays); the timing check of `direct_spawn_fail` is unix only; SPEC states that queued bytes come before the error event and that `ev_close` with no wait gives 8 | sdl25 runtime tests 36/36 both, `cargo test --release` | both |
| codex read perf (item 1, 7 rounds, `measure_r09.py`, load 5-7 from other sessions) | n/a | before (main build) / after (this build), Pruv/hand time: rs/rust M 1.075x / 1.093x, L 1.230x / 1.181x; rs/llvm M 1.109x / 1.078x, L 1.022x / 1.152x; rss: rust M 1.018x / 1.024x, L 1.019x / 1.027x, llvm M 0.996x / 1.005x, L 0.994x / 1.003x (absolute rss lower in every cell after, hand too). Not at 1.0x: carried to 19.51; with load above 5 the spread between runs is as large as the change | `tools/perf_gate.py` FAIL before (6 cells) and after (8 cells) | both |
| SD-LANG-25 final runs (after the last code change) | n/a | no code change; runs on this build | runtime group 4308/4308 (rust and llvm), must_reject 1846/1846, spec_trace 1/1, g8_frontend 39/39, l3_abi 3/3, `m3_all.py --quick` exit 0 after the golden update (new runtime files shift the mutate corpus, async prelude outputs changed), `diff_rust.py` 45098/45098, codex 160/160, req `test_impl` exit 0 | both |

### 19.51 SD-LANG-26 (open, from SD-LANG-25)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| codex read cells perf after the read-first receive | see 19.50 for the measured cells; a cell still above 1.0x needs overlap (a reader that hands over whole lines while the caller handles JSON), which changes the `ev_wait` / transport contract | n/a | unchanged | both |
| ghost let (19.50 design note) | implement `ghost let` per the SPEC §6 design note: parser, checker (`ghost/effect`, `ghost/runtime_use`, `ghost/mut`), verifier binding as `let`, both code generators emit nothing; then use it for pkgs/parse `container` `key_start` / `value_start` | parse `syntax` | the verifier sees the same SSA value as `let` | both emit nothing |
| SD-LANG-25 audit carry | after a poll the direct fds are matched by a scan of the poll array (O(n^2) in the pipe count); transport EOF and an expired timer within the same 10 ms give the timer, hand gives read-failed; test strength: the empty-destination test can pass with an `ev_wait` that already saw the hang-up, the discard thread start failure in `pruv_proc_drain` has no test, the 1 MiB checks count length only; `ev_add_process` / probe thread start failures and the thread-read write path have no hook test | R-6l-5e | n/a | unchanged | both |
| SD-LANG-25 confirm audit carry | `pruv_ev_pipe_fill` zero-fills a 64 KiB stack buffer per call and copies the bytes read (the old 16 KiB+ move is gone); measure it with the codex read cells at load below 6 and use an uninitialised buffer if it shows | R-6l-5e | n/a | unchanged | both |
| R-6l-5e test gaps (19.49 (6) rest) | `gather` end reason and first piece, last event of the deadline test, `proc_read` outside a loop on both pipes and `read1` errors, the `proc_io` hook without stdin | n/a | unchanged | both |

All 19.47 carry-over prover rows stay open (not reached in SD-LANG-25): R-8-3 retry scope, fresh constant names (`a!N`)
in read-back text, mcp hint removal (only if the build stays under its current time), P18a-2 LLVM f64 (out of scope),
19.31 rest, W for `String` arguments of `is_char_boundary` / `floor_char_boundary`, writer panic after the slot end
test (off unix only), optional audit tests, R-6e-31i owners outside the failing function's scopes and its test gaps,
the string literal argument as a static `&str`, R-6o-8, the `fail_args` default arm.

### 19.52 SD-LANG-26 (2026-12-03)

| item | rule | change | tests | LLVM |
|---|---|---|---|---|
| codex read cells, overlap decision (19.51 row 1) | transport `receive` (no language rule) | no overlap: the protocol is request / response, so the hand's reader thread never runs beside useful caller work; the gap is user CPU in bench code (+20% cycles, +41% instructions at L x200, equal sys time, fewer context switches), not syscalls or waiting. Left for SHAPE-DIFF-33: `output::put` (three compares per byte vs serde's ESCAPE table), `parse::record` / `jstr::decode_append` (byte scan vs SWAR `skip_to_escape`), `take` on the caller thread | `sample` / `time -l` measurements (work notes) | both |
| `pruv_ev_pipe_fill` buffer, poll cursor (19.51 rows 3-4) | R-6l-5e | the direct read uses an uninitialised stack buffer and a raw `read` (no 64 KiB zero-fill per call, unix); `pruv_ev_pipe_rd` walks the poll array with a cursor (O(1) per stream, was a scan) | runtime `g10a_sdl2*` both backends (the one `direct_more` how 3 miss also fails on the main build at load 45+; main 069229fd relaxed that bar) | both |
| transport EOF and timer in one wait (19.51 row 3, A10) | transport `fill` | after end of file an exit seen by the 10 ms `ev_proc_wait_for` gives -4 at once, before the timers (the hands look at the child before the deadline: read-failed) | codex 160/160, grok 254/254, mcp 24/24 on this build | both |
| codex read perf (7 rounds, `measure_r09.py`, load 5.5-6.9) | n/a | Pruv/hand time before (main) / after: rs/rust M 1.066x / 1.036x, L 1.094x / 1.184x; rs/llvm M 1.089x / 1.052x, L 1.102x / 1.119x. Pruv time fell in every cell (L 134 -> 122 ms rust, 134 -> 120 ms llvm), the hand baseline moved 13-16% between runs; Pruv rss fell in every cell. Not at 1.0x: bench code CPU (row 1) | `tools/perf_gate.py` FAIL before (4 cells) and after (5 cells) | both |
| ghost let (19.51 row 2) | R-6-5, R-6-5a..d | `ghost let x: T = e;` (integer or bool) binds a proof-only local: effect-free initializer, used only in contracts and other ghost initializers, immutable; erased by both code generators also under `--no-verify` (a lemma call that reads a ghost local is erased too); diagnostics `ghost/type`, `ghost/effect`, `ghost/runtime_use`, `ghost/mut`. Calls in an initializer add no `cost` and are not `par` branch callees. SD32-GL (pkgs/parse `container` key / value starts) compiles with it | `tests/spec/r6_5_ghost_*`, `tests/must_reject/sdl26_ghost_*`, `tests/runtime/r6_5_ghost` (no slot, no lemma call in LLVM) | both emit nothing |
| SD-LANG-26 end audit (A: Codex gpt-6.2-astra xhigh, B: Claude opus high) | R-6-5b | fixed: ghost calls in `cost` / `par`; `ghost let g = inout x` is `ghost/effect`; trusted rust fn, closure parameter calls and capture-writing closure literals in an initializer are `ghost/effect`; LLVM absent check names the real slot `%lN.k.a`; SPEC exceptions for `old` in ghost initializers, lemma bodies, `--no-verify` lemma calls. Not changed: MCP init timer and child exit in the same 10 ms wait (now exit first, -4; the node reference is itself a race there) | cost / par / index / effect spec files, four must_reject files | both |
| SD-LANG-26 confirm audit (Codex gpt-6.2-astra xhigh) | R-6-5b | par and LLVM slot confirmed; fixed after it: an arithmetic ghost int keeps the solver retry of `let`; `ghost let g: ref S = inout s` is `ghost/type`, not a borrow error; capture-free closure literals and effect-free trait method calls are allowed in an initializer; SPEC section 6 lists `old` in ghost initializers | `r6_5_ghost_retry_accept`, `r6_5_ghost_trait_accept`, `sdl26_ghost_ref_inout` | both |
| SD-LANG-26 final runs | n/a | runs after the last code change unless noted | must_reject + `cargo test --release --locked` on Windows 1854/1854 (f4461c84), g8_frontend 39/39, spec_trace 1/1, r6_5_ghost 2/2 both, `m3_all.py --quick` exit 0 after the golden update (mutate corpus shift, new rows), runtime group rust 2219/2219, llvm 2092/2093 (the one miss is `g10a_sdl25_direct_more` how 3 at 1044480, the known load flake; main 069229fd relaxed that bar), consumers codex 160/160, grok 254/254, mcp 24/24 | both |

### 19.53 SD-LANG-27 (open, from SD-LANG-26)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| codex read cells CPU | bench code: escape table in `output::put`, word-at-a-time scan in `parse::record` / `jstr::decode_append` (SHAPE-DIFF-33 shape first, then measure at load below 6) | n/a | unchanged | both |
| `g10a_sdl25_direct_more` how 3 | rerun at low load on a build with main 069229fd; if the last 4 KiB piece is still unread before slot 1 ends, find why | n/a | unchanged | both |
| transport timing tests | A10 (EOF exit before timers) and the MCP init timer / exit window have no deterministic test; a hook that orders the two events would make both testable | n/a | unchanged | both |
| ghost let tests | runtime tests for ghost lets in loops, match arms and closure bodies (B5 advice) | n/a | unchanged | both emit nothing |

The 19.47 carry-over prover rows listed under 19.51 stay open (not reached in SD-LANG-26).

### 19.54 SD-LANG-27 (2026-12-03)

| item | rule | change | tests | LLVM |
|---|---|---|---|---|
| `g10a_sdl25_direct_more` how 3 (19.53 row 2) | R-6l-5f | runtime fault, not load: `PruvEvTx::send` (a process reader thread attached to a slot queue) waited while `queue + batch > cap` and kept the whole batch, so the queue stopped one batch short of the 1 MiB cap (1044480 = cap - 4096) and a read with no wait after `ev_proc_wait` saw only the queue. The part that fits is queued now; the rest waits for room | `g10a_sdl25_direct_more` strict >= 1 MiB bar for all three hows (main 069229fd's half-cap bar removed) | both |
| transport timing tests (19.53 row 3) | R-6l-5f | test-only `//@hook exit_timer` in `pruv_ev_wait_for` (kept only under PRUV_ASYNC_TEST_HOOK, no code otherwise): the earliest timer expires and the child's exit is awaited, so the exit and the timer fall into one wait; `tests/run_all.py` runtime json key `manifest` | `tests/runtime/g10a_sdl27_transport_order` (overall timer and MCP init window both -4), `tests/must_reject/sdl27_wait_for_effect`, `tests/spec/r6l_5f_*` | both |
| ghost let tests (19.53 row 4) | R-6-5e | ghost lets in loop bodies, match arms and closure bodies: no code in either backend, the same rejects as at function level | `tests/runtime/r6_5_ghost_scopes` (both), `tests/runtime/r6_5_ghost_closure` (Rust only: closures are P13 llvm_pending, `codegen/unsupported_type`), `tests/must_reject/sdl27_ghost_*`, `tests/spec/r6_5e_*` | both emit nothing (closure: llvm_pending P13) |
| fresh constant names in read-back text (19.47 carry) | R-8-2 | reproduced: a fresh constant `x` (printed `x!0`) and a declared `x!0` printed alike and the text still read back, so the retry checked a stronger query. Fresh constants are named `~prefix!N`; no declared name starts with `~` | cargo `pruv-proof/tests/fresh_names.rs` (fails on the old naming), `tests/spec/r8_2_fresh_names{,_reject}` | n/a (verifier) |
| SD-LANG-27 end audit (A: Codex gpt-6.2-astra xhigh, B: Claude opus high) | R-6l-5f, R-6-5e, R-8-2 | B: no wrong accepted program (nested ghost lets, fresh names, hook absent without PRUV_ASYNC_TEST_HOOK). A, fixed: the wait_for effect rejects and the ghost arm effect reject failed for a second reason too (call preconditions, `arr_push` on a full array), now isolated; no `ghost/type` reject in a nested scope (added); R-6l-5f states the cap-split copy (exception to R-6l-6) and the hook's 1 s timer window, links its spec files; R-8-2 says the read-back is tested by the cargo test only; `fresh_names` checks the `~` prefix. Carried: `direct_more` counts bytes read after the wait (may include bytes queued during the reads), see 19.55 | `sdl27_ghost_loop_type`, edited `sdl27_wait_for_effect`, `sdl27_ghost_arm_effect`, `r6l_5f_wait_for_effect` | both |
| SD-LANG-27 confirm audit (Codex gpt-6.2-astra xhigh) | R-6l-5f, R-6-5e | all five required fixes of 3949ce99 confirmed; agrees with carrying the `direct_more` queue check (19.55) | n/a | both |
| SD-LANG-27 final runs (09b1472b; audit fix 3949ce99 changes tests and SPEC only) | n/a | runs after the last compiler change; after 3949ce99 must_reject 1861/1861, spec_trace 1/1, l3_abi 3/3, `m3_all.py --quick --update-golden` exit 0 (new rows only) | must_reject 1860/1860, g8_frontend 39/39 both, spec_trace 1/1, l3_abi 3/3, `cargo test --release` ok, diff_rust fuzz 20 and `m3_all.py --quick` exit 0 after the golden update (runtime prelude and trace digests, new rows, mutate corpus shift; no verdict change), runtime group rust 2225/2225, llvm 2097/2097, req `test_impl.py` 160 runs 0 unexplained, hostfact gates ok | both |

### 19.55 SD-LANG-28 (open, from SD-LANG-27)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| R-8-3 retry scope (19.47 carry) | the retry runs only after an Unknown verdict; a let whose term reaches the goal only through a loop havoc or a call summary is not named; measure naming lets in the first query once the pkgs matching-loop shapes carry explicit triggers | n/a | R-8-3 | n/a |
| `direct_more` queue check (SD-LANG-27 audit A) | the test sums bytes read after `ev_proc_wait`, which may include bytes the reader queued during the reads; check the queue length when the wait returns and the byte order after a cap-crossing batch (needs a test-only probe or content check) | n/a | unchanged | both |
| mcp hint removal (19.47 carry) | drop the proof-only `assert forall t in v..v+1` hints in bench/l3/mcp/packet.pruv only if the mcp build stays under its current time; needs a bundle that may change bench/l3/mcp | n/a | R-8-3 | n/a |

The other 19.47 carry-over rows (P18a-2 LLVM f64, 19.31 rest, W for `String` arguments) and the codex read cells CPU row (SHAPE-DIFF-34) stay open.

### 19.56 SD-LANG-28 (2026-12-03)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| `direct_more` queue check (19.55) | R-6l-5f: test-only hook `queue_len` (G10_ASYNC_SPEC 5.8) records the queue length the first read of a stream finds and makes the process reader threads read 3000 bytes, so a batch crosses the 1 MiB cap at any load; runtime `g10a_sdl25_direct_more` asserts the recorded length is at least 1 MiB for all three hows and checks every byte's value against its offset (the pre-SD-LANG-27 send fails it) | n/a (runtime) | unchanged | both (the shim re-exports the counter only under the hook) |
| R-8-3 retry scope (19.55) | the retry still runs only after Unknown with no model; it names only the lets whose term occurs in the obligation or the goal facts (`Ast::has_subterm`, by term id); a let reaching the goal only through a path fact (loop havoc invariant, call summary, branch, assignment) stays expanded. Naming is an equivalence and the retry is skipped when no let is selected; a resource-limited solver may still answer differently, so "same verdicts" is the measurement on 65 spec programs: 115.8 s -> 112.7 s, same verdicts, the two retried tests 4.8 -> 2.9 s and 8.7 -> 6.2 s | spec `r8_3_two_lets_retry_reject` (now `w` not named), `r8_3_loop_havoc_let_reject` (`verify_unknown`; `pruv-proof/tests/unrelated_decls.rs` checks the named lets) | R-8-3 | n/a (proof only) |
| W for `String` arguments (19.47 carry) | R-6b-5a / R-6b-5b: `is_char_boundary` / `floor_char_boundary` on a `String` argument assume W as on a `str` (hand Rust `&String` derefs to `&str`; a `String` is built only from `str` text and checked bytes), so `r + 3 >= m` and "one boundary in four positions" follow | spec `r6b_5b_floor_7` (clip within 2), `r6b_5a_string_three` (three positions) (`verify/ensures`); `r6b_5b_floor_6` is now an accept, `r6b_5a_string_four` and field path `r6b_5a_string_field` accept (end audit) | the W assumption of R-6b-5a extended to `String` | n/a (proof only) |
| f64 payload rows (19.31) | probe: `Option<[f64]>`, `Option<Vec<f64>>`, `Option<Vec<String>>` payloads already run on Rust (runtime `r6e_31f_more_elems`, 4/4 both rows); LLVM keeps `codegen/unsupported_type` with its `tests/llvm_pending.txt` row | n/a | unchanged | llvm_pending (unchanged) |

### 19.57 SD-LANG-29 (open, from SD-LANG-28)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| 19.31 rest (not started in SD-LANG-28, time) | R-6o-8 A3 (a fact proved through a nested evaluation of the revealed body is dropped with the block), `Option<str>` view local (parse error), r10 `for u in s.encode_utf16()` (`parse/for_iterable`), r7 `HashMap<[u16], i64>` (`parse/small_int_unsupported`) | R-6o-8 A3, `Option<str>` local: as 19.31; r10 `parse/for_iterable`; r7 `parse/small_int_unsupported` | as 19.31 | as 19.31 |
| direct_more test strength (SD-LANG-28 end audit A) | (1) 3000 is a read maximum: a 4096-byte write read as 3000+1096 reaches exactly 1 MiB in 256 reads, so assemble fixed-size batches in the hook and assert a real split; (2) record the queue length under the lock where wait/write returns, not at the first read; (3) after the 1 MiB read, wait for the split remainder and check its length and byte order | n/a (test only) | R-6l-5f | test hook in the shim |
| `Option<Vec<String>>` LLVM payload (19.31) | per-element String free | `codegen/unsupported_type` (llvm_pending) | n/a | open |
| mcp hint removal (19.55) | unchanged: needs a bundle that may change bench/l3/mcp | n/a | R-8-3 | n/a |

grok gap 20, P18a-2 LLVM f64 (separate from the `Option<Vec<String>>` row) and the codex read cells CPU row (SHAPE-DIFF-34) stay open.

### 19.58 SD-LANG-29 (2026-12-03)

| item | design | rejects today | proof story | LLVM |
|---|---|---|---|---|
| codex runtime perf debt (R33 / R28-R31, SHAPE-DIFF-34) | resampled with macOS `sample` (codex M x400, L x100 reads, rs/rust and hand): `pruv_ev_end` has no polling sleep (R33 closed by SD-LANG-22's condvar), and the runtime frames (`pruv_ev_*`, `pruv_g6_ev_*`) are under 1% of main-thread samples. The Pruv main thread waits for the child in `poll` as long as hand waits in `read` (M 357 vs 356 samples); the L gap is bench CPU (`codex_read_wire`, `output::put`, `parse::record`, `transport::take` about 70 samples vs hand `Rpc::call` + serde about 55). No runtime change: nothing in the runtime to remove the hand way. Measure (`measure_r09.py --rounds 7`, load 5.8): Pruv/hand time rust M 1.039x, L 1.145x; llvm M 1.051x, L 1.091x; rss rust M 1.014x, L 1.195x, llvm M 0.995x, L 0.990x | n/a | unchanged | both (same runtime) |
| direct_more test strength (19.57) | R-6l-5f / G10_ASYNC_SPEC queue_len hook: the queue length is recorded under the lock where `ev_proc_wait` / `ev_proc_write_for` return; the process reader threads send fixed 3000-byte batches, so the first cap split records its remainder (1576 queued, 1424 left); the test reads all 2 MiB of stdout in order (stderr drained) and checks the remainder. The old whole-batch wait fails it (queue 1047000) | n/a (test only) | R-6l-5f | both |
| `Option<Vec<String>>` LLVM payload (19.31) | probe: an owned `Vec<String>` alone is already `codegen/unsupported_type` ("this collection type needs the Rust backend") on LLVM, so the per-element String free belongs to an LLVM `Vec<String>` header first (SPEC R-6e-31f note); carried to 19.59 | `codegen/unsupported_type` (llvm_pending, unchanged) | n/a | open |
| gap SD34-PB (loop ended by a deadline) | design only: SPEC R-6r-4a (`ev_now_ms` stored in the `Loop` value, `ev_wait_until` contract, measure `max(d - ev_now_ms(l), 0) * (N + 1) + left` with `left` reset only when the reading grew; the deadline path breaks before `continue`); bench unchanged | `parse/loop_unsupported` (no `decreases`) | two runtime contracts, no new verifier rule | both when built |
| r10 `for u in s.encode_utf16()` (19.31) | design: a `ForKind` beside `Chars` with one `u16` binder; hidden state is the byte offset `k` and one pending low surrogate (BMP scalar gives one unit, a supplementary scalar gives the high unit and keeps the low one). Loop test `k < len(s) or pending`, invariant `0 <= k <= len(s)`, binder `0..=65535`, decreases `2*(len(s)-k) + pending`. Rust prints the head as is; LLVM splits in the existing UTF-8 decoder (no buffer). Too large for this bundle (about 150-250 lines, 7-10 files); carried to 19.59 | `parse/for_iterable` (method call is not a place) | needs a UTF-16 unit builtin next to the scalar/width one | open |
| r7 `HashMap<[u16], i64>` (19.31) | design: allow `[u16]` only in the key slot of map declarations and `map_*::<K,V>` calls (parser `type_arg_list` u16 gate, checker small-int and map key checks); stored key owned (`Vec<u16>`), lookup key a read-only slice (`m.get(k).copied()`). The proof key equality must be length plus units `0..len` (the String key's uninterpreted function over `(len, array)` is not enough). `HashMap<[u8], i64>` is also rejected today (`type/foreign_owned_type`), so no byte-key path to widen. Rust first, LLVM `llvm_pending`; carried to 19.59 | `parse/small_int_unsupported` (`[u16]` type argument) | content key equality | llvm_pending when built |
| `Option<str>` view local (19.31) | probe: `let o: Option<str> = t.at;` is `type/type_argument`, and even `let o: Option<ref str> = t.at;` (with `t.at: Option<String>`) is `type/type_mismatch`, so the projection from an owned option place does not exist yet. Design: normalize an immutable local `Option<str>` to `Option<ref str>`, initialized only from an allowed `Option<String>` place; tag and payload equal the source, the source is frozen by the existing provenance rule while `o` or its binder lives. Rust `t.at.as_deref()`, LLVM tag plus `{ptr,len}` from the slot, payload not read on `None`. `match t.at { Some(s) => .. }` (R-6e-31h) already covers the use; carried to 19.59 | `type/type_argument`, `type/type_mismatch` | provenance as R-6e-31h | open |
| R-6o-8 A3 (facts proved inside a nested reveal) | design: `opq_occ` drops every path entry added in `st.pc[n0..]` that no other reveal owns, so a fact proved inside the body is dropped with the local equations. Fix: tag each path-condition push with its origin (reveal equation or assumption vs proved conclusion), drop only the reveal-owned ones on normal end and on `break` / `continue`, keep the proved conclusion under its path guard, and drop one copy when the same SMT term was pushed by both. No minimal failing program yet (an explicit `assert` is kept on another path), so the first step is a repro; carried to 19.59 | expected `verify/*` after the block (no repro yet; `opq_occ` records the entries, `unreveal` drops them) | verifier only | both (markers erased) |

### 19.59 SD-LANG-30 (open; done rows in 19.60, rest in 19.61)

| item | state |
|---|---|
| `Option<Vec<String>>` LLVM payload | needs an LLVM `Vec<String>` header with a per-element String free first (SPEC R-6e-31f note, 19.58) |
| gap SD34-PB | implement SPEC R-6r-4a (`ev_now_ms`, `ev_wait_until`, measured loop); bench change in its own bundle |
| r10 `encode_utf16` for, r7 `HashMap<[u16], i64>`, `Option<str>` view local, R-6o-8 A3 | designs in 19.58; A3 starts with a failing repro |
| codex read cells CPU (L 1.09-1.15x time, rust L rss 1.195x) | bench code (`codex_read_wire`, `output::put`, `parse::record`, `transport::take`), not the runtime; bench bundle |
| P18a-2 (LLVM f64), grok gap 20 | unchanged, still open |

### 19.60 SD-LANG-30 (2026-12-03)

| item | done | rejects kept | proof story | LLVM |
|---|---|---|---|---|
| gap SD34-PB (loop ended by a deadline) | SPEC R-6r-4a built: `ev_now_ms(l)` stores the clock reading in the `Loop` value, `ev_wait_until(l, d)` contract, the measured loop ends only by the deadline (no step cap); spec test `r6r_4a_deadline_loop` accepts, `r6r_4a_deadline_reject` keeps the unsound forms; grok/transport loops unchanged (later SHAPE-DIFF) | `sdl30_deadline_*` (refilled measure, deadline path without `break`, time-only measure, day-scale deadline); spec reject `r6r_4a_deadline_reject` (bare loop) | two runtime contracts, no new verifier rule | both |
| r10 `for u in P.encode_utf16()` | SPEC R-6q-6c: `ForKind::Utf16` with hidden byte offset and pending low surrogate, binder `0..=65535`, decreases `2*(len-k)+pending`; Rust prints the head, LLVM splits in the UTF-8 decoder (no buffer) | `sdl30_utf16_*` (surrogate value claim, adapters, zip, non-text, `decreases`, mutation in the body); spec reject `r6q_6c_unit_count` | builtins `pruv_str_utf16`, `pruv_str_utf16_low` | both |
| `Option<str>` view local | SPEC R-6e-31l: an immutable `let o: Option<str> = P;` of an `Option<String>` place is an `Option<ref str>` view; the place is frozen while `o` lives (R-6e-31h provenance); Rust `P.as_deref()`, LLVM tag plus `{ptr,len}` | `sdl30_optview_*` (`let mut`, owned binder, bytes, call, escape, length claim); spec reject `r6e_31l_write_while_live` | provenance as R-6e-31h | both |

### 19.61 SD-LANG-31 (open, from SD-LANG-30)

| item | state |
|---|---|
| r7 `HashMap<[u16], i64>` | not started (time): design in 19.58 (`[u16]` only in the key slot, stored `Vec<u16>`, slice lookup, proof key equality = length plus units); Rust first, LLVM `llvm_pending`; today `parse/small_int_unsupported` |
| LLVM `Vec<String>` header, then `Option<Vec<String>>` payload | not started (time): per-element String free (SPEC R-6e-31f note); today `codegen/unsupported_type` |
| R-6o-8 A3 | not started (time): first a minimal failing program, fix only with a repro (19.58 design) |
| codex read cells CPU (SHAPE-DIFF-34), P18a-2 (LLVM f64), grok gap 20 | unchanged, still open |

### 19.62 SD-LANG-31 (2026-12-03)

| item | done | rejects kept | proof story | LLVM |
|---|---|---|---|---|
| r7 `HashMap<[u16], i64>` | SPEC R-6e-5a: `[u16]` only in the key slot of `HashMap<..>` and `map_*::<..>` (value `i64` or `bool`); Rust `HashMap<Vec<u16>, i64>`, the stored key is a `move` of an owned `[u16]` binding, lookups borrow `&[u16]` (`m.get(k).copied()`, `get_mut(&k)`, `remove(&k)`); runtime `sdl31_rt_u16_key_map`, spec `r6e_5a_u16_key_map`, `r6e_5a_u16_key_found`, `r6e_5a_u16_key_tail` (a key written unit by unit finds the entry) | `sdl31_u16key_*` (value `[u16]`/str, `Option`/`Vec` of the map, set, call type argument, field, iteration, `map_take`, no `move`, use after move, absent/length claims, `ref [u16]` move `type/array_alias`, `map_lookup` key `type/small_int_unsupported`, value `if` `type/value_branch_owned`, different-key and pushed-key `Some` claims, `map_updated`, generic user map fn, set of maps, `inout` map, value `if` of map bindings); spec rejects `r6e_5a_u16_key_diff_reject`, `_value_reject`, `_move_reject` | key term `u16key(len, units masked to 0..len)`: equal content gives one key, different content is unconstrained (lookups of a different key are not proved absent) | `codegen/unsupported_type`, `tests/llvm_pending.txt` |
| R-6o-8 A3 | closed as no repro: proved conclusions are pushed as their own path entries outside the reveal's recorded pushes, and dropping a fact only weakens the context (a completeness question, not a wrong accepted program); probes in `/Users/spica4345/Projects/pruv/work/sdlang31/a3` (main checkout notes) | n/a | unchanged | n/a |
| SD-LANG-30 optional findings | tests only: deadline post-check with `d` (`r6r_4a_post_check`, reject `sdl31_deadline_post_no_d`), single call early return runtime `sdl31_rt_deadline_single` (both backends), day-limit pair (`d = now + 86400000` accepted, `sdl31_deadline_day_single` rejects one more), R-6e-31l conflicts `sdl31_optview_{move_owner,whole_struct,copy_root}`, pair binder `sdl31_utf16_pair`, `index(u) == 0` on entry (`r6q_6c_index_zero`, reject `_reject`) | as listed | unchanged | both (runtime) |

### 19.63 SD-LANG-32 (from SD-LANG-31; rows 1 to 4 done in 19.64, last row carried to 19.65)

| item | state |
|---|---|
| LLVM `Vec<String>` header, then `Option<Vec<String>>` payload | not started (time): per-element String free (SPEC R-6e-31f note); today `codegen/unsupported_type` |
| r7 LLVM map | `HashMap<[u16], i64>` stays `llvm_pending`: the LLVM backend has `i64`/`bool`-keyed maps but no `[u16]` key encoding (hash and equality over length plus units) |
| LLVM `Vec<String>` design input (SD-LANG-31 research) | mostly `llvmgen.rs`: take `Vec<String>` out of the needs-Rust gate, add the `Option` branch of `owns_positive`, drop/clone elements with the `u8` vector helpers (`pruv_vdrop__u8`, `pruv_vclone__u8`) in `g9_vec_texts`, free elements on `clear`/`drain`, update the `r6g9_10_llvm` expectation |
| phantom alias of a map type | `type Drop<T> = i64; Drop<HashMap<[u16], String>>` (and `Drop<HashMap<i64, [u8]>>`; type arguments that fail the parser such as `[u16]` values stay rejected) is accepted as `i64`; no value or code, decide whether a dropped type argument must still be a valid type |
| codex read cells CPU (SHAPE-DIFF-34), P18a-2 (LLVM f64), grok gap 20, clock saturation at 2^62 ms (SD-LANG-30 optional) | unchanged, still open |

### 19.64 SD-LANG-32 (2026-12-03)

| item | done | rejects kept | proof story | LLVM |
|---|---|---|---|---|
| Rust `find_byte` shape (SHAPE-DIFF-37 codex rs/rust L time cell) | SPEC R-6g5-3a: the Rust backend calls C `memchr` on the `a[lo..hi]` slice (local `extern "C"` declaration, std already links libc; no new crate), as the LLVM backend and hand `read_until`; the slice is `get_unchecked` when the range is proved and `&a[lo..hi]` in a `--no-verify` build; empty range gives `hi`; spec `r6g5_3a_find_memchr`, runtime `sdl32_rt_find_byte` | spec `r6g5_3a_find_memchr_reject` (`verify/ensures`) | unchanged (R-6g5-3 result facts) | already memchr; runtime both |
| `trailing_zeros` (gap SD37-TZ) | SPEC R-6p-20b: `trailing_zeros(x) -> i64` on the ten fixed-width ints; Rust `((x as T).trailing_zeros() as i64)`; spec `r6p_20b_trailing_zeros`, runtime `sdl32_rt_trailing_zeros` (every width, zero, negatives) | `sdl32_tz_{bool,char,contract,u8_bound}`, spec `r6p_20b_trailing_zeros_reject` | result `r` with `0 <= r <= W` and `(x == 0) == (r == W)` | `llvm.cttz.iW` at the argument's width, zero defined, zero-extended; runtime both |
| LLVM `Vec<String>`, `Option<Vec<String>>` | SPEC R-6e-31f / R-6g9-10: native vector of String slots; drop, `vec_clear`, `vec_drain` free elements, clone deep-copies, `vec_get` is a `str` view; the option drop calls the vector drop; runtime `sdl32_rt_vec_string`, `sdl32_rt_opt_vec_string` (both, alloc balance) | a trusted Rust `Vec<String>` result stays `codegen/unsupported_type` (spec `r6g9_10_llvm`, now that case) | unchanged | runs |
| phantom alias of a map type | decided: a type alias parameter must appear on its right side (hand Rust E0091); an unused one is `type/type_parameter` at the alias, so `Drop<HashMap<[u16], String>>` no longer skips the map rules (SPEC R-6v-1, R-6e-5a) | `sdl32_alias_dropped_param` | n/a | n/a (parser) |
| LLVM `HashMap<[u16], i64 \| bool>` (r7 key, item 4) | SPEC R-6e-5a LLVM: native chained hash table; hash and equality over the key's `len` units (length compare, then `memcmp` of `2 * len` bytes); insert takes the moved key (a present key frees the new buffer), lookups borrow, remove and drop free stored keys; runtime `sdl31_rt_u16_key_map` (now with alloc balance) and `sdl32_rt_u16key_bool`; the `tests/llvm_pending.txt` entry is removed | `[u16]` map values and other key kinds keep their rejections | unchanged (R-6e-5a key term) | runs |
| end audit fixes | alias use judged on the parsed right side (a same-named const length or a `crate::` path segment is not a use; `sdl32_alias_const_len_param`, `g4_sdl32_alias_path_param`); LLVM `vec_reserve::<String>` (was rejected); R-6e-10 / R-6e-31f clear text; `trailing_zeros` arity rejects `sdl32_tz_arity{0,2}`; runtime `sdl32_rt_vec_string_more` (Vec<String> field clone and clear, value-if push, full and empty drain, reserve, const `u8` tz, byte 255 search) | as listed | unchanged | runs |

### 19.65 SD-LANG-33 (from SD-LANG-32; done rows in 19.66, the rest carried to 19.67)

| item | state |
|---|---|
| codex rs/rust L time cell after R-6g5-3a (SHAPE-DIFF-37, was 1.073x) | not measured: Mac load 6 to 13 during the bundle; rerun the codex L cell on a quiet Mac and record the ratio |
| mixed view and owned `Vec<String>` test (SD-LANG-32 end audit, optional) | not done: one runtime case that pushes owned Strings and reads `str` views of the same vector across clone, clear and drain on both backends |
| codex read cells CPU (SHAPE-DIFF-34), P18a-2 (LLVM f64, so `r6e_31f_more_elems` stays `llvm_pending` on `Option<[f64]>`), grok gap 20, clock saturation at 2^62 ms (SD-LANG-30 optional) | unchanged, still open |

### 19.66 SD-LANG-33 (2026-12-03)

| item | done | rejects kept | proof story | LLVM |
|---|---|---|---|---|
| P18a-2 LLVM `f64` (R-6z1-1..8) | SPEC R-6z1-5..8: `double` scalars, `fadd`/`fsub`/`fmul`/`fdiv` with no fast-math flags and no `llvm.fmuladd`, `fcmp` + `select` for `f64_min`/`f64_max`/`f64_clamp` with Rust's NaN rules, `llvm.fabs`, `sitofp`, `fptosi` only after the proved range (runtime range check in `--no-verify`); payloads as the 8-byte bit pattern in the i64 slot (structs, enums, tuples, `Option`/`Result`, generic fields, `Vec<f64>`, `[f64]`, `[f64; N]`, `Option<[f64]>`); `str_parse_f64`/`string_push_f64` in `f64_text.ll` (C reference `f64_text.c`, libc `strtod`/`snprintf`), equal to Rust `parse`/`Display` on 4000 bit patterns; runtime `sdl33_rt_f64_{scalar,compound,vec,text}`; spec tests `r6z1_*llvm` now accept; `tests/llvm_pending.txt` drops `r6e_31f_more_elems` | `f64_llvm_error`: `HashMap`/`HashSet`/`VecDeque` holding `f64` (spec `r6z1_map_llvm`, must_reject `sdl33_f64_map_llvm`), a host entry with an `f64` in its signature and a non-scalar parameter or result, `take`/`inout`, raw entries (spec `r6z1_compound_llvm`, `r6z1_host_mixed_llvm`, must_reject `sdl33_f64_host_str_llvm`), foreign functions with `f64` | unchanged (R-6z1 IEEE values) | runs (except the kept rejects) |
| mixed view and owned `Vec<String>` | SPEC R-6e-31f-1: runtime `sdl33_rt_vec_string_mixed` (owned pushes, `str` views of the same vector through user `str` helpers, clone, clear, drain, field in place) on both backends with alloc balance | must_reject `sdl33_vecstr_elem_owned_arg` (`type/foreign_owned_type`), `sdl33_vecstr_field_move_kept` (`type/foreign_move`) | unchanged | runs |
| clock saturation at 2^62 ms | SPEC R-6r-4b: `clock()` is `min(elapsed ms, 2^62)` (`pruv_ev_clock`), the prover assumes `0 <= now <= 2^62`; spec `r6r_4b_clock_cap` | spec `r6r_4b_clock_cap_reject`, must_reject `sdl33_clock_below_cap` (`verify/ensures`) | `0 <= clock() <= 2^62` | same runtime cap |
| codex rs/rust L time cell | measured once at 16:03 (`measure_r09.py`, 7 rounds alternating with hand/codex.rs, 20 reads per sample): rs/rust L time 0.969x, L rss 0.997x, M time 0.976x; rs/llvm L time 0.998x, M time 0.999x. 1-min load 3.21 before the runner build, 8.14 when the timing started (the build had just run); earlier checks 9.35 at 15:11 and 4.34 at 15:40 | n/a | n/a | n/a |
| end audit fixes (Codex A) | `[f64]` host entry arguments get the 2^40 length check of other host arrays (runtime `sdl33_rt_f64_host_len`); the `str_parse_f64` heap copy (input of 256 bytes or more) ends the program with "allocation failed" instead of returning `None`; a runtime contract may index a `Vec<f64>` payload on LLVM (runtime `sdl33_rt_f64_contract_index`); spec LLVM accept tests now carry `"backend": "llvm"`; runtime `r6z1_from_bits` and `sdl4_rt_to_bits` run on both backends; `sdl33_rt_f64_text` adds the edge parse forms and display edges of end audit B; SPEC wording (collection reject stages, host message order, alloc balance is LLVM only, f64 intro and bits rows) | n/a | unchanged | runs |

### 19.67 SD-LANG-34 (from SD-LANG-33; done rows in 19.68, the rest carried to 19.69)

| item | state |
|---|---|
| LLVM `f64` in `HashMap`/`HashSet`/`VecDeque` values | `codegen/unsupported_type` (spec `r6z1_map_llvm`): the native tables and deque have no 8-byte `double` slot path yet |
| LLVM host entries with `f64` next to non-scalar types | `codegen/unsupported_type` for records, `Vec<f64>`, `str`, `take`, `inout` and raw entries in an `f64` signature (spec `r6z1_compound_llvm`, `r6z1_host_mixed_llvm`); foreign functions with `f64` likewise |
| `f64` text and the process locale | `str_parse_f64`/`string_push_f64` on LLVM call `strtod`/`snprintf` and assume the C locale; a host that changes `LC_NUMERIC` is not covered (end audit A). Options: locale-free parse/format in `f64_text.ll`, or `strtod_l`/`newlocale` |
| end audit optional rows | `spec_trace` regex for `R-6e-31f-1`; cast edge runtime cases; a borrowed `Option<[f64]>` runtime case; stale diagnostic examples near `f64_llvm_error` |
| codex read cells CPU (SHAPE-DIFF-34), grok gap 20 | unchanged, still open |

### 19.68 SD-LANG-34 (2026-12-03)

| item | done | rejects kept | proof story | LLVM |
|---|---|---|---|---|
| SD39-TZ `trailing_zeros` lowest set bit | SPEC R-6p-20c: for `x != 0` the verifier assumes `P & (-P) == 1 << r` on the 64-bit pattern (on the recorded byte pattern of a `load_le`/`load_be` word), so serde `skip_to_escape` `pos + trailing_zeros(masked) / 8` proves; spec `r6p_20c_tz_lowbit`; probe `tz2` ok | must_reject `sdl34_tz_next_bit`, `sdl34_tz_zero_arg` (`verify/ensures`), `sdl34_tz_jump_past` (`verify/invariant_entry`) | one bit-vector fact, code only | no codegen change |
| SD28-G2 `Vec<T>::truncate(n)` / `reverse()` | SPEC R-6e-10b: methods rewrite to `vec_truncate::<T>(inout v, n)` / `vec_reverse::<T>(inout v)`; Rust emits hand `truncate`/`reverse`; spec `r6e_10b_vec_truncate`, runtime `sdl34_rt_vec_truncate` (i64 and String, alloc balance); probe `g2` ok on both back ends | must_reject `sdl34_vec_truncate_neg` (`verify/call_requires`), `sdl34_vec_truncate_len`, `sdl34_vec_reverse_elem` (`verify/ensures`), `sdl34_vec_truncate_readonly` (`type/inout_argument`), `sdl34_vec_truncate_deque` (`type/unknown_method`) | `n >= 0`; length `ite(n < len, n, len)`, prefix kept; reverse `P[i] == old(P)[len-1-i]` | runs (scalar and `String` elements; spec `r6e_10b_vec_truncate_llvm`) |
| SD28-G1 late field move | SPEC R-6g8-5b: a collection field (`Vec`/`VecDeque` on both back ends, `HashMap` Rust only; a record with a `HashSet` field cannot be `take`) of a `take` record or `let` local record may be moved out with no restore (Rust partial move); a plain read parameter still cannot give up a field; must_reject `sdl33_vecstr_field_move_kept` (move with no restore) now accepted, so it is rewritten to read the moved field again; spec `r6g8_5b_field_collection_move`, runtime `sdl34_rt_field_move_late` (alloc balance); probe `g1` ok | must_reject `sdl34_fm_reuse_moved_field`, `sdl34_fm_whole_after_move`, `sdl34_fm_inout_source`, `sdl34_fm_branch_maybe_moved`, scope `sdl34_fm_hashset_take`, `sdl34_fm_plain_param`, `sdl34_fm_map_field_llvm` | unchanged (type rule) | runs |
| row 55 / 13b `str` payload enum hop | SPEC R-6e-23b addition: `Text::Decoded(v) => Field::Value(move v)` then `Some::<String>(str_into_string(move v))` moves one buffer with no copy; spec `r6e_23b_enum_hop` | must_reject `sdl34_str_hop_read_param` (`type/array_alias`) | unchanged | runs |
| 19.67 LLVM `f64` map values | SPEC R-6z1-13: `HashMap<K, f64>` values keep the 8-byte bit pattern in the i64 value slot (`-0.0`, NaN payloads kept); spec `r6z1_map_llvm` now accepts; runtime `sdl34_rt_f64_map` | spec `r6z1_map_record_llvm`, must_reject `sdl34_f64_map_record_llvm` (`f64` inside a record value); must_reject `sdl33_f64_map_llvm` removed (now accepted) | unchanged | runs |
| 19.67 LLVM host `str` next to `f64` | SPEC R-6z1-7b: a read-only `str` parameter in an `f64` host signature passes pointer and length with the 2^40 `(str length)` stop; spec `r6z1_host_mixed_llvm` now accepts; runtime `sdl34_rt_f64_host_str` | spec `r6z1_host_mixed_vec_llvm`, must_reject `sdl34_f64_host_bytes_llvm` (`[u8]` next to `f64`); `r6z1_compound_llvm` kept; must_reject `sdl33_f64_host_str_llvm` removed (now accepted) | unchanged | runs |
| R35 on LLVM | `shapediff24/probes/r35.pruv` ok on both back ends | n/a | n/a | runs |
| SD26-END end event order | SPEC R-6n-2: the end event comes after both drained streams; decision: no test-only EOF hook; runtime `g10a_sdl34_end_order` on both back ends | n/a | n/a | runs |
| SD35-MH mcp hints timing | measured only (bench not edited): `mcp/packet.pruv` 76 s with the two `assert forall t in v..v+1: t < d.tape[6*t+3];` hints, 640 s without (1-min load about 20 both runs); no trigger change tried | n/a | n/a | n/a |

### 19.69 SD-LANG-35 (open, from SD-LANG-34)

| item | state |
|---|---|
| SD33-LB ent_bound `index_complete` (`verify/call_requires` at ent_bound.pruv:303:7) | open: the needed bound is not derivable. The fork count `cnt` comes from `ent_u16::rd` and is only clamped, not tied to `len(w)`, so the node total can reach 559240 x 33554434 > 2^40. Needs a run-time push length stop (abort past 2^40) or a bench reshape that bounds `cnt` by the input length |
| SD35-MH verifier trigger | open: try a quantifier trigger on `d.tape[6*t+3]` so `mcp/packet.pruv` proves without the two hints in about the hinted time (76 s vs 640 s) |
| LLVM `f64` inside collection values, records across the host ABI, `Vec<f64>`/`[u8]`/`take`/`inout`/raw host entries with `f64`, foreign `f64` | `codegen/unsupported_type` (spec `r6z1_map_record_llvm`, `r6z1_compound_llvm`, `r6z1_host_mixed_vec_llvm`); `HashSet<f64>` and `f64` keys stay `type/f64_key` and `VecDeque<f64>` stays `type/foreign_owned_type` on both back ends (by design, SPEC R-6z1-13 paragraph) |
| `f64` text and the process locale; 19.67 optional end-audit rows | unchanged from 19.67 |
| Negative count failure text (`vec_truncate`, `vec_drain` under `--no-verify`) | open: Rust prints "foreign requires violated", LLVM "requires violated" (`Fail::RequiresFreed`); align the family in one place |
| SD-LANG-34 end-audit optional rows | open: runtime `vec_reverse` on `Vec<bool>` both back ends; R-6g8-5b spec cases for shadowing and a sibling field read; `trailing_zeros` over a `load_be` word; LLVM enum copy check after a str hop; `HashMap<bool, f64>` runtime; host `str` length stop at 2^40 next to `f64`; `tests/llvm_pending.txt` comment refresh |
| codex read cells CPU (SHAPE-DIFF-34), grok gap 20 | unchanged, still open |

### 19.70 SD-LANG-35 (2026-12-03)

| item | done | rejects kept | proof story | LLVM |
|---|---|---|---|---|
| SD33-LB push length (ent_bound `index_complete`) | SPEC R-6g4-2a: `vec_push`/`arr_push` checks `len + k <= 2^40` at run time on both back ends, also in verified code (`pruv: arithmetic error: arr_push length exceeds 2^40`, exit 101); the verifier assumes the bound after the push instead of proving it; probe `lb` (ent_bound shape) ok, was `verify/call_requires`; spec `r6g4_2a_push_stop` (runs, alloc balance), `r6g4_2a_push_bound`; spec `r6g4_2_push_limit` removed (no longer a reject) | must_reject `sdl35_push_len_same` (`verify/ensures`), `sdl35_push_loop_past` (`verify/index_oob`), `sdl35_push_byte_range` (`verify/elem_range`) | assumed after the stop (R-6g5-5 text) | runs (`icmp ule` guard always emitted) |
| R-6e-10c native `Vec` stop text (19.69 negative count row) | `vec_truncate`, `vec_drain`, `vec_pop`, `vec_reserve`, `vec_join` stop with `pruv: foreign requires violated: <name>: <rule>` on both back ends (`Fail::RequiresFreed` through `pruv_string_stop`); runtime `sdl35_rt_neg_truncate`, `sdl35_rt_neg_drain` (both back ends, with and without `--foreign-checks all`); spec `r6e_10c_stop_text` | spec `r6e_10c_stop_neg` (`verify/call_requires`) | unchanged | runs |
| R-6r-4c fresh clock reading `ev_refresh` | `ev_refresh(take l: Loop) -> Loop` stores `max(old, Instant::now())` (hand `Instant::now() + ms` before a deadline) and keeps every other loop observer; spec `r6r_4c_refresh`; runtime `sdl35_rt_refresh` (both back ends) | must_reject `sdl35_refresh_same`, `sdl35_refresh_strict` (`verify/assert`); spec `r6r_4c_refresh_reject` | ensures `ev_now_ms(r) >= ev_now_ms(l)`, `<= 2^62`, frame equal | runs (async shim) |
| R28/R30 runtime copies (codex L RSS) | Rust runtime: the process writer writes from a 4096-byte stack piece (the job buffer is moved, not copied, when it fits) instead of a `to_vec` per piece; `pruv_ev_read_queue` hands over the front chunk with no copy when it is exactly the requested bytes. R29: on Unix the codex read already goes straight into the caller buffer (R-6l-5e direct path); R30: on Unix the write already runs on the caller thread; R31 kept (safer side) | n/a | n/a | unchanged (C runtime) |
| SD-LANG-34 optional row: `vec_reverse` on `Vec<bool>` | runtime `sdl35_rt_reverse_bool` (reverse and truncate, both back ends) | n/a | n/a | runs |
| codex L RSS after R28/R30 (measured) | `bench/l3/codex/measure_r09.py` on the Mac (31 rss samples, load 4.2-4.5): L rss Pruv/hand rs/rust 0.990x (4,866,048 / 4,915,200 bytes), rs/llvm 0.980x; M 0.934x both; L time 0.959x / 0.996x (was rss 1.007x-1.013x, SHAPE-DIFF-40) | n/a | n/a | n/a |
| SD35-MH verifier trigger (skip links) | SPEC R-6-3a: a `forall` fact read at a strided index `a[k*v+c]` on the path gets the instance `range(v) => v < a[k*v+c]` when code reads `a` at that index (skip-link reads), only for a fact already on `st.pc`; spec `r6_3a_skip_link`; spec `r8_3_let_trigger` now names its trigger; worker timing of a `sdlang35_` copy of `mcp/packet.pruv` (bench not edited): hinted 103 s -> 77 s, without the two hints 528 s -> 78 s | spec `r6_3a_other_slot`, must_reject `sdl35_trig_end` (`verify/assert`) | instance of a path fact only | unchanged |
| end-audit fixes | verified `arr_push` with two or more values binds the values (`let pruv_v{i}`) before the 2^40 stop, same order as unverified Rust and LLVM (spec `r6g4_2a_push_order`); SPEC 6n names `ev_refresh` as the `alloc`/`ev_ok` exception; R-6e-10c names `--foreign-checks all` and `trusted rust fn`; `lgaps12_view_checks*.json` absent texts use the joined stop text | n/a | n/a | n/a |

- Status: SD-LANG-35: push length stop R-6g4-2a (gap SD33-LB), native `Vec` stop text R-6e-10c, fresh clock reading
  `ev_refresh` R-6r-4c, runtime writer/read-queue copies (codex L rss now below hand), the `Vec<bool>` runtime row and
  SD35-MH (skip-link reads R-6-3a) closed; the LLVM `f64` remainders and the rest move to SD-LANG-36 (19.71).

### 19.71 SD-LANG-36 (open list from SD-LANG-35; done in 19.72, rest in 19.73)

| item | state |
|---|---|
| LLVM stop flush | `pruv_string_stop` (string failures and the R-6e-10c `Vec` stop) calls `fflush(NULL)` only, not `pruv_host_flush` under `PRUV_RUST_ALLOCATOR`; needs a change in the frozen C runtime `pruvc/runtime.c` |
| runtime `g10a_sdl25_poll_fail` LLVM `--no-verify --foreign-checks all` | failed once on the Linux lane under load (stderr read order assert), passed 3 reruns; timing, watch |
| LLVM `f64` inside collection values, records across the host ABI, `Vec<f64>`/`[u8]`/`take`/`inout`/raw host entries with `f64`, foreign `f64` | unchanged from 19.69 (cut for time) |
| `f64` text and the process locale; 19.67 optional end-audit rows | unchanged from 19.67 |
| SD-LANG-34 end-audit optional rows (rest) | open: R-6g8-5b spec cases for shadowing and a sibling field read; `trailing_zeros` over a `load_be` word; LLVM enum copy check after a str hop; `HashMap<bool, f64>` runtime; host `str` length stop at 2^40 next to `f64`; `tests/llvm_pending.txt` comment refresh |
| bench reshape after R-6g4-2a | bench side (SHAPE-DIFF-41): the ent_bound reshape exits and requires (ent_bound.pruv lines 11, 29, 306) are no longer needed; codex/grok `deadline = ev_now_ms(l) + ms` can take `ev_refresh` first |
| R29/R30 on Windows | the direct read (R-6l-5e) and caller-thread write are Unix only; Windows keeps the reader/writer threads |
| codex read cells CPU (SHAPE-DIFF-34), grok gap 20 | unchanged, still open |

### 19.72 SD-LANG-36 (2026-12-03)

| item | done | rejects kept | proof story | LLVM |
|---|---|---|---|---|
| LLVM stop flush (R-6e-10d) | `pruv_string_stop` calls `pruv_stop_flush_v1` in the C runtime, which flushes host output the same way as the Rust back end (`pruv_host_flush` under `PRUV_RUST_ALLOCATOR`); buffered stdout before a string or `Vec` stop is printed on both back ends (runtime test in SPEC R-6e-10d) | spec reject in R-6e-10d | unchanged (stop path only) | runs; `tests/abi/winci/out` regenerated |
| LLVM `f64` remainders (R-6z1-13b, R-6z1-7c) | LLVM maps with `i64`/`bool` keys and `Option<f64>` or flat `f64`/`i64`/`bool` record values (bits kept, stored `None` vs missing key); typed host entries with read-only `[u8]`, `Vec<f64>` borrow, `take Vec<f64>` / `Vec<f64>` result (allocation moved with length and capacity), flat records by value, result and `inout` (C layout), `crate`/`unsafe` raw entries; trusted rust fn scalar and value-tuple `f64`; runtime `sdl36_rt_f64_map_value`, `sdl36_rt_f64_host_bytes`, `sdl36_rt_f64_raw`, `sdl36_rt_f64_foreign` (both back ends) | must_reject `sdl36_f64_map_record_eq`, `sdl36_f64_host_bytes_ensures`, `sdl36_f64_foreign_ensures`; still LLVM `codegen/unsupported_type`: nested record values and parameters, raw C entries, trusted `f64` with an optional result (spec rejects) | unchanged (values cross as bits) | runs for the rows above |
| Windows R29/R30 (R-6l-5g) | hand Rust on Windows decides it: the read keeps its reader threads (the codex hand uses a reader thread too); `ev_proc_write_for` writes on the caller thread with one overlapped `WriteFile` per chunk, waits to the deadline, on a miss `CancelIoEx` + `GetOverlappedResult` and half-close; no writer thread, no request copy; spec `r6l_5g_write_for_then_write`; Windows lane runtime r24/r25/r26/sdl19_left/sdl22/sdl23/sdl25 pass | spec `r6l_5g_write_after_half`, must_reject `sdl36_write_for_then_write` (`verify/call_requires`) | unchanged | n/a (Windows lane runs the Rust back end) |
| `g10a_sdl25_poll_fail` flake | cause in the test: the cap check read a size before the child had written; the direct-read tests now wait up to 30 s for the lower bound (`cap(program,size,lo,want)`); no runtime ordering change | n/a | n/a | runs |
| SD-LANG-34 optional row: R-6g8-5b spec cases | spec `r6g8_5b_sibling_after_move` (sibling field read and moved after a partial move); Pruv has no shadowing, so the shadow case is a reject: spec `r6g8_5b_shadow_after_move`, must_reject `sdl36_fm_shadow_after_move` (`type/shadow`) | as listed | unchanged | n/a |

- Status: SD-LANG-36: LLVM stop flush R-6e-10d, LLVM `f64` maps / host entries / trusted calls (R-6z1-13b, R-6z1-7c),
  Windows caller-thread write R-6l-5g, the sdl25 direct-read flake and the R-6g8-5b spec cases closed; the rest moves to
  SD-LANG-37 (19.73).

### 19.73 SD-LANG-37 (open, from SD-LANG-36)

| item | state |
|---|---|
| LLVM `f64` rest | nested record map values and host parameters, raw C entries with `f64`, trusted `f64` calls with `Option` results keep `codegen/unsupported_type` |
| Windows `g10a_sdl19_write_timeout_wait` | fails on Windows (never run there before): the grandchild inherits the child's stdout handle, so the slot ends only when the grandchild exits; test or runtime decision open |
| `f64` text and the process locale; 19.67 optional end-audit rows | unchanged from 19.67 |
| SD-LANG-34 end-audit optional rows (rest) | `trailing_zeros` over a `load_be` word; LLVM enum copy check after a str hop; `HashMap<bool, f64>` runtime; host `str` length stop at 2^40 next to `f64`; `tests/llvm_pending.txt` comment refresh |
| bench reshape after R-6g4-2a | bench side (SHAPE-DIFF-41), unchanged from 19.71 |
| codex read cells CPU (SHAPE-DIFF-34), grok gap 20 | unchanged, still open |
| LLVM `Vec<struct>` truncate / reverse | R-6e-10b covers only scalar and `String` elements on LLVM; blocks codex R27-2 read.pruv 139-149 (`held.turns`). Added by main after the SD-LANG-36 cap, not started |
| truncate of an `inout` `[T]` array | mcp gap T; added after the SD-LANG-36 cap, not started |
| SD26-END end-event order hook | a test hook so a fixture can check the R-6n-2 end-event order; added after the SD-LANG-36 cap, not started |
| windows recheck of the SD-LANG-36 audit fixes | the R-6l-5g wait (recomputed deadline, `WAIT_TIMEOUT` 2 / failed wait 1, nanosecond round-up) was changed after the last windows lane run; rerun the windows lane once the home PC is back |
| SD-LANG-36 end-audit optional rows | windows `FILE_FLAG_OVERLAPPED` assumption untested; non-explicit `float_entry` with an `inout` record next to `Option<i64>` may fail to build instead of `codegen/unsupported_type`; runtime cases for a padded map record value, `HashMap<bool, Turn>`, a mixed `inout` record, a stop while another host thread holds the stdout lock; windows sdl23 write-only elapsed check; stop-flush stream order check |

### 19.74 SD-LANG-37 (2026-12-03)

| item | done | rejects kept | proof story | LLVM |
|---|---|---|---|---|
| LLVM `Vec<struct>` truncate / reverse (R-6e-10b) | every element type a `Vec` may hold truncates (each removed element dropped once) and reverses in place on LLVM, as hand Rust; runtime `sdl37_rt_vec_struct_truncate` (both back ends); unblocks codex R27-2 `held.turns` | must_reject `sdl37_vec_struct_truncate_len`, `sdl37_vec_struct_reverse_elem` | unchanged (same `vec_truncate` / `vec_reverse` facts) | runs |
| truncate of an `inout` `[T]` array (R-6g4-7, mcp gap T) | `arr_truncate(inout a, n)` and the method form `a.truncate(n)` on an array place; the length becomes `ite(n < len(old a), n, len(old a))` and kept elements are unchanged; unverified builds panic with `arr_truncate: n >= 0` on a negative count; spec `r6g4_7_arr_truncate`, runtime `sdl37_rt_arr_truncate` (both back ends, verified and `--no-verify`), `sdl37_rt_arr_truncate_neg` (exit 101) | spec `r6g4_7_arr_truncate_neg`; must_reject `sdl37_arr_truncate_neg` (`verify/call_requires`), `sdl37_arr_truncate_len` (`verify/ensures`), `sdl37_arr_truncate_readonly` (`type/inout_argument`) | new symbolic rule: precondition `n >= 0`, length as above, domain narrowed | runs (count guard and `select` min on LLVM) |
| SD26-END end-event order hook (R-6n-2a) | under `PRUV_ASYNC_TEST_HOOK=end_defer` the first empty process read of each stream after the end event returns zero bytes without publishing its end once; normal builds hold no hook line; runtime `g10a_sdl37_end_defer`, spec `r6n_2a_end_defer_not_program` | must_reject `sdl37_end_defer_not_program` | unchanged | n/a (async runtime is the Rust back end) |
| LLVM `f64` nested records and trusted optional results (R-6z1-13c, R-6z1-7d, R-6z1-7e) | nested flat records (`f64`, `i64`, `bool` or nested such records, at most 16 deep) use the C record layout on LLVM for map values and typed host parameters, results and `inout`; a trusted Rust call may return `Option<i64|bool>` or `Result<i64|bool>` on LLVM; runtime `sdl37_rt_f64_nested`, `sdl37_rt_f64_foreign_opt` (both back ends) | must_reject `sdl37_f64_map_nested_eq`, `sdl37_f64_nested_host_ensures`, `sdl37_f64_foreign_opt_ensures`, `sdl37_f64_foreign_opt_f64`; spec `r6z1_foreign_opt_f64` (trusted `Option<f64>` result still `codegen/unsupported_type`) | unchanged (values cross as bits) | runs for the rows above; raw C entries with `f64` stay `codegen/unsupported_type` |

- Status: SD-LANG-37: LLVM `Vec<struct>` truncate / reverse (R-6e-10b), `inout` array truncate (R-6g4-7), the end_defer
  test hook (R-6n-2a) and LLVM `f64` nested records / trusted optional results (R-6z1-13c, R-6z1-7d, R-6z1-7e) closed;
  the rest moves to SD-LANG-38 (19.75).

### 19.75 SD-LANG-38 (open, from SD-LANG-37)

| item | state |
|---|---|
| LLVM raw C entries with `f64` | still `codegen/unsupported_type`; trusted `Option<f64>` / `Result<f64>` results also stay rejected on LLVM |
| Windows `g10a_sdl19_write_timeout_wait` | needs PC: grandchild inherits the child's stdout handle; test or runtime decision open |
| windows recheck of the SD-LANG-36 audit fixes (R-6l-5g) | needs PC: rerun the windows lane |
| windows `FILE_FLAG_OVERLAPPED` assumption, sdl23 write-only elapsed check | needs PC |
| note on the three Windows rows above | the home PC came back near the SD-LANG-37 cap (winrun.sh / linuxrun.sh work again); not started for lack of time, first item of SD-LANG-38 |
| end_defer stream 1 bit independence | g10a_sdl37_end_defer_slots checks stream 2 only (stream 1 read first); add the reverse order |
| runtime group --backend both and m3_all --quick compilers/llvm/parse after the SD-LANG-37 last commit | not rerun in full at the cap (128 runtime rows passed, trace stages ok) |
| `f64` text and the process locale; 19.67 optional end-audit rows | unchanged from 19.67 |
| SD-LANG-34 / SD-LANG-36 end-audit optional rows | `trailing_zeros` over a `load_be` word; LLVM enum copy check after a str hop; `HashMap<bool, f64>` runtime; host `str` length stop at 2^40 next to `f64`; `tests/llvm_pending.txt` comment refresh; non-explicit `float_entry` with an `inout` record next to `Option<i64>`; runtime cases for a padded map record value, `HashMap<bool, Turn>`, a mixed `inout` record; stop-flush stream order check |
| SD-LANG-37 end-audit optional rows | 16-deep accept / 17-deep reject cases for nested `f64` records as map values and host parameters (only two levels tested); `Vec` of an enum with a `String` payload truncate on LLVM (such enums are not `Vec` elements today: `type/foreign_owned_type`) |
| bench reshape after R-6g4-2a | bench side (SHAPE-DIFF-41), unchanged |
| codex read cells CPU (SHAPE-DIFF-34), grok gap 20 | unchanged, still open |

### 19.76 SD-LANG-38 (2026-12-04)

| item | done | rejects kept | proof story | LLVM |
|---|---|---|---|---|
| Windows process write rows (R-6l-5h) | windows lane runs `g10a_sdl19_write_timeout_wait`, `g10a_sdl18_wait_keeps_stdin`, the R-6l-5g fixes and the sdl23 write-only elapsed check (now also on windows, tests the `FILE_FLAG_OVERLAPPED` assumption); the process test child clears the inherit flag of stdout/stderr in `orphan_in` and closes stdout in `close_stdout` on windows; no runtime change | spec `r6l_5g_write_after_half` (reject), must_reject `sdl36_write_for_then_write` | unchanged | n/a (async runtime is the Rust back end) |
| end_defer reverse order (R-6n-2a) | new runtime `g10a_sdl38_end_defer_rev` (both back ends) reads stream 2 first, then checks stream 1's first empty read still defers (bit independence both ways) | must_reject `sdl37_end_defer_not_program` | unchanged | n/a |
| 16 / 17 deep nested `f64` records (R-6z1-13c, R-6z1-7d) | 16 levels build on LLVM as map values and host parameters; runtime `sdl38_rt_f64_nested16` (16 levels by value, `inout`, `HashMap<bool, R15>`, both back ends), `sdl38_rt_f64_map_cases` (padded record value, `HashMap<bool, Turn>`, `HashMap<bool, f64>`, both back ends) | spec `r6z1_map_nested17_llvm`, `r6z1_host_nested17_llvm`; must_reject `sdl38_f64_nested17_llvm` (`codegen/unsupported_type`) | unchanged | runs up to 16 levels |
| LLVM raw C entries with `f64`, trusted `Option<f64>` / `Result<f64>` (R-6z1-7f) | raw C host entries take `f64` scalars next to i64, bool, `str`, `[i64]` and `[bool]` (also `inout`) arguments and return `f64`, a scalar or unit on LLVM (`[f64]` stays `codegen/unsupported_type`); trusted Rust calls may return `Option<f64>` and `Result<f64>` on both back ends; runtime `sdl38_rt_f64_foreign_optf` (both), `sdl38_rt_f64_foreign_bits` (signaling NaN, -inf, -0.0 bits, `HashMap<i64, Option<f64>>`, `Err(i64::MIN)`, both), `sdl38_rt_f64_raw_c`, `sdl38_rt_f64_raw_c_mix` (LLVM: raw C entries are LLVM bindings) | spec `r6z1_foreign_opt_param`, `r6z1_host_raw_c_slice`; must_reject `sdl38_f64_foreign_optf_ensures`, `sdl38_f64_foreign_resf_ensures`, `sdl38_f64_raw_c_ident_ensures` (`verify/ensures`), `sdl38_f64_foreign_optf_param`, `sdl37_f64_foreign_opt_f64` (`Option<Option<f64>>`, `type/foreign_signature`) | unchanged (values cross as bits) | runs |

- Status: SD-LANG-38: Windows rows (R-6l-5h), end_defer reverse order, 16/17-deep nested `f64` records, map value
  cases and LLVM raw C / trusted optional `f64` (R-6z1-7f) closed; the rest moves to SD-LANG-39 (19.77).

### 19.77 SD-LANG-39 (open, from SD-LANG-38)

| item | state |
|---|---|
| `f64` text and the process locale; 19.67 optional end-audit rows | not started |
| SD-LANG-34 / SD-LANG-36 end-audit optional rows | `trailing_zeros` over a `load_be` word; LLVM enum copy check after a str hop; host `str` length stop at 2^40 next to `f64`; `tests/llvm_pending.txt` comment refresh; non-explicit `float_entry` with an `inout` record next to `Option<i64>`; runtime case for a mixed `inout` record; stop-flush stream order check |
| SD-LANG-38 end-audit optional rows | raw C `inout [f64]` reject case and `out_contains` on `r6z1_host_raw_c_slice`; an LLVM raw C entry `requires` failure exits the process (101) instead of a poisoned handle (as for i64 entries; decide whether LLVM entries should report status 3) |
| `Vec` of an enum with a `String` payload truncate on LLVM | such enums are not `Vec` elements today (`type/foreign_owned_type`) |
| bench reshape after R-6g4-2a | bench side (SHAPE-DIFF-41), unchanged |
| codex read cells CPU (SHAPE-DIFF-34), grok gap 20 | unchanged, still open |

### 19.78 SD-LANG-39F (2026-12-04, front/proof lane: ORDER F-1, health HW2-3 / HW2-4 / R-6e-31f-1)

| item | done | rejects kept | proof story | LLVM |
|---|---|---|---|---|
| `FnOnce(inout Vec<Field>)` wrong error (BUDGET-1 Row C) | a closure-kind parameter is not a trusted fn: the `[u16]` boundary rule (R-6p-3) checks `f.trusted()` (closure and trait stubs excluded), so `edit(inout fs: Vec<Field>, f: FnOnce(inout Vec<Field>))` compiles (SPEC R-6y-7); runtime `p13_once_field_u16` | must_reject `p13_real_foreign_nested_u16` (a real trusted fn taking `Vec<Field>` stays `type/small_int_unsupported`) | unchanged | closures ride on Row A (runtime is Rust only until then) |
| `u64` enum payload (M12-09) | SPEC R-6e-33a: a direct `u64` payload is one word like `i64` (other narrow ints stay P11); runtime `m12_09_u64_enum` (0, 2^63, `u64::MAX`, contracts) | `m12_09_mixed` (type_mismatch), `m12_09_unguarded` (variant_domain), `m12_09_cast` (cast_range), `m12_09_u8_payload` (small_int_unsupported), spec `r6e_33_u64_payload_i64` | payload is a narrow int with wf `0..2^64-1`, as struct fields | works with no `llvmgen.rs` change; a host `pub enum` with a `u64` payload in an entry signature is `codegen/small_int_unsupported` on LLVM (LLVM lane row) |
| SD3-7 text | row in section 11 updated to today's `HashMap<[u16], i64\|bool>` / struct-field error | n/a | n/a | n/a |
| R-6e-31f-1 tracked | `tests/spec_trace.py` rule regex takes a sub-row number after the letter; spec `r6e_31f1_mixed_vec_string`, `r6e_31f1_elem_owned_arg` | | | |
| HW2-4 spec text | catalog observers named in full (§6h, §6l, §6m), `--contract-budget`, `--infer` / `--show-inferred`, `--rust-search`, `--also-llvm`, `--manifest` (§7), `f64` `_` separators (R-6z1-1), byte literals take no `\u{..}` (R-6t-1); `EXEMPT_SECTIONS` drops §6c and §6n | spec `r6z1_literal_trailing_underscore`, must_reject `p7_byte_u_escape` | | |
| HW2-3 front parts | a rebuild without G6 removes a stale `<out>.foreign.json`; a failed blocking-mode restore of a process pipe is read error 7 (the reader counts as started, so a loop slot does not turn it into setup error 2) instead of a silently non-blocking reader; any non-G6 build (rs, ll, obj, exe) removes the stale manifest and `--manifest` may not name `<out>.foreign.json`; `PRUV_NET_TEST_HOOK` needs `PRUV_TEST_HOOKS=1` (Rust compiler); struct literal with a fixed-array literal or repeat field under a quantifier: `type/fixed_array_operation` on both back ends | must_reject `p7_fixed_contract_struct_lit_forall`, `p7_fixed_contract_struct_rep_forall` | | same reject |

### 19.79 LGAP-ENTRY (2026-12-04, front/proof lane: host entry gaps LG-11, LG-13, LG-10; Rust backend half)

| item | done | rejects kept | proof story | LLVM |
|---|---|---|---|---|
| LG-11 owned String option results | SPEC R-6f-8: a Rust host entry returns `Option<String>`, `Result<String, E>`, `Result<Option<String>, E>` by value (E a plain host value); spec `r6f_8_string_results` (runtime, Rust) | `r6f_8_string_error` (spec), must_reject `r6f_8_string_error`, `r6f_8_option_param` | unchanged (R-6e-29 values) | `codegen/unsupported_type` (spec `r6f_8_llvm`); C ABI is a lane L row |
| LG-11 enum-with-Vec results | already R-6f-3 (enum with `Vec` payloads / record payloads returned by value); textout `Outcome` compiles as `pub fn parse_args` | | unchanged | R-6p-16 only |
| LG-13 `Vec<String>` parameters | SPEC R-6f-9: read `&Vec<String>` and `take` `Vec<String>`, lengths checked against 2^40 at entry; spec `r6f_9_vec_string_param` (runtime, Rust) | must_reject `r6f_9_inout_vec_string` | unchanged | `codegen/unsupported_type` (spec `r6f_9_llvm`); lane L row |
| LG-10 `Option<[u16]>` parameter | SPEC R-6f-11: a read parameter, Rust `&Option<Vec<u16>>` (R-6e-31d form; the hand shape `Option<&[u16]>` is a later row); spec `r6f_11_u16_option_param` (runtime, Rust) | spec `r6f_11_take`, must_reject `r6f_11_u16_option_result` | unchanged | `codegen/small_int_unsupported` (spec `r6f_11_llvm`); lane L row |
| LG-15 `inout String` | GAPFIX-25: SPEC R-6g-14, internal `inout s: String` (Rust `&mut String`, LLVM slot pointer); spec `r6g_14_inout_string`, runtime `gapfix25_rt_inout_string` (both backends) | LG7-9: a host entry takes it too (SPEC R-6g-14a, `out: &mut String`, LLVM typed entry only); runtime `gapfix25_rt_entry_string`, spec `r6p_13_string_inout`, must_reject `gapfix25_entry_growth` / `gapfix25_entry_old_len` | | |
| LG-3 borrowed entry result | design R-6f-7 in work/lgapentry/NOTES.md, not implemented | `ref` at a host entry stays `type/borrow_signature` | | |
