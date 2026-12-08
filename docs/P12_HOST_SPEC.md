# P12 host boundary: bundle plan and P12a design

P12 opens the host boundary (the Rust API a Pruv program exposes, and the LLVM C ABI) for the types that stopped at
`small_int_unsupported`, `tuple_module`/`const_module`/`alias_module` (lifted on the Rust backend by P12b, SPEC R-6p-7), `entry_signature`, `unsupported_type` and
`tuple_llvm_owned`. The Rust backend goes first; LLVM follows per type family.

P12a target: `pub fn reference(sid: [u16], ..)` compiles to a Rust wrapper a plain Rust caller calls as
`reference(&sid, ..)`, matching the hand form `pub fn reference(sid: &[u16], ..)` (bench/l3/budget/RESHAPE.md M12-11,
bench/l3/budget/m12_test/hand_life.rs:660). The same program on LLVM fails with a located
`codegen/small_int_unsupported`.

## Cost bound

Costs are per host boundary crossing, measured in the size of the data that crosses. Explicit `requires`, the body and
copies the caller asks for are counted separately. The target is zero copies. Each bundle states three numbers apart:
the descriptor handoff (O(1) when the layout is the same on both sides), the bytes copied into separate output storage
(0 unless the bundle row says otherwise), and the total pass cost including validation (O(n) in the data that crosses;
a UTF-8 check followed by one copy reads each byte twice and is still O(n)).

## Bundle order

| Order | Scope (rows closed) | Rejections lifted / kept | Acceptance tests and cost bound |
|---|---|---|---|
| P12a: Rust narrow ints and buffers | Every P3 width (`u8 u16 u32 u64 usize i8 i16 i32 isize`) as a parameter or result, directly or as a field of a public struct; borrowed `[u8]`/`[u16]` parameters. Rust-entry part of P2-4, P3-5; M12-11 `sid`. | Lift `small_int_unsupported` for Rust host entries only. Keep: LLVM host signatures, trusted rust fn signatures, fixed arrays `[T; N]` at a host entry. | Real Rust caller runs (R-6p-6 tests), LLVM and foreign negative tests. Scalars O(1), slice borrow plus one length check O(1), element copies 0. |
| P12b: Rust module tuples, consts, aliases | Tuple identity by resolved component types across modules; `pub const`, `pub type`, `m::NAME`, `m::Alias` resolved in the declaring module. P7-3, P9a-1, Rust part of P6-2. | Lift `parse/tuple_module`, `const_module`, `alias_module`. Public aliases are expanded before the boundary checks. A public tuple with no LLVM layout yet fails in LLVM codegen. | Tuple round trip across two modules, same-named consts in two modules, call through an alias; private-name leaks and alias cycles rejected. Const/alias cost 0; tuple linear in component size, O(1) for fixed scalars. |
| P12c: Rust owned collections and state | `Vec<T>`, `String`, `Vec<pub struct>` as read / `take` inputs and owned results; public state as `&mut State`. Rust side of the ABI row (docs/RUST_SHAPE_RESET.md) and Rust owned part of P6-2. | Lift the matching `type/entry_signature` cases. Keep invariant-carrying state the host can build, P11 type-argument limits, LLVM/raw C `unsupported_type`. | Empty values, non-ASCII strings, struct Vec round trip, single drop after `take`, state update and check failure. Move/borrow O(1); length checks over nested host-built buffers O(n) in total elements; copies 0. |
| P12d: LLVM narrow ints and buffers | P12a types on LLVM: fixed-width C integers, `[u16]` as aligned `const uint16_t *` plus `int64_t` count, owned results by the existing array return rule. LLVM part of P2-4, P3-5. | Lift the LLVM `small_int_unsupported` for these types. Keep owned general `Vec<T>`, unsupported aggregate fields, foreign limits. | SysV and WinX64 C callers and generated bindings: sign, surrogates, empty results, result free; negative and > 2^40 lengths rejected before the body. Scalars/borrows O(1), ownership handoff O(1), at most one O(output) pass if the array ABI needs separate output storage. |
| P12e: LLVM value tuples | P12b tuples on the existing aggregate word serialization, in component order. Consts and transparent aliases do not change layout. LLVM value part of P6-2. | Lift the value-tuple boundary rejection; keep `codegen/tuple_llvm_owned` for owned components. | Cross-module tuple results read through C bindings (order, sign, same-typed fields); `String` components still rejected. Linear in ABI words, O(1) for fixed size. |
| P12f: LLVM allocator and ownership ABI | Versioned owned-buffer contract (LB3/V4): per-element `data,len,cap`, element layout, canonical empty value, per-allocator create/free, handoff point. Keeps the array ABI and G6 handle free rules. | No user-type rejection is removed here; `unsupported_type` and `tuple_llvm_owned` still fire. | Free with the same allocator, size and alignment; `0 <= len <= cap`, `cap <= 2^40` and out-of-range byte-size arithmetic checked before handoff; callee cleans up after handoff on recoverable failure; result ownership published only on success. Descriptor check/handoff O(1), partial cleanup linear in initialized elements. |
| P12g: LLVM owned types | On P12f: (1) `String`, scalar `Vec<T>`, integer/bool Vec `for`; (2) `Vec<struct>`, state, owned enums; (3) tuples with owned components. P4-5, P6-3, owned part of P6-2, ABI/V4, D83. | Remove `unsupported_type`/`tuple_llvm_owned` per type only. P4-2 non-scalar loop binders stay `type/for_iterable`. | Empty/multi-element Vec, loop sum and order, `String` tuples, struct with `[u8]` field, owned enum payload, mid-way failure with single free. Same-layout handoff O(1); UTF-8 check, nested layout change and drop O(n) in total data. |
| P12h: remaining boundary positions (done, R-6p-18) | Leftovers of P2-4/P3-5: narrow enum payloads (with P11), narrow ints and `[u16]` in trusted rust fn signatures, value tuples in foreign signatures (foreign part of P6-2). | Lift `small_int_unsupported`/`foreign_signature` only where implemented. P11 payloads, `char` validity and a separate `extern` syntax (`extern` is reserved) are not part of this row. | Both call directions: width min/max, returned length and foreign check mode, rejection of unsupported declarations. Direct values/borrows O(1), aggregate/return representation checks at most O(n). |

## P12a Rust API

| Pruv position | Generated Rust public signature |
|---|---|
| `x: u8` / `-> u8` (likewise `u16 u32 u64 usize i8 i16 i32 isize`) | `pub fn f(x: u8) -> u8` |
| read `a: [u8]`, `sid: [u16]` | `pub fn f(a: &[u8], sid: &[u16])` |
| `take s: [u16]` / `inout s: [u16]` | `s: Vec<u16>` / `s: &mut [u16]` (the `[i64]` rules) |
| owned result `-> [u16]` (a `take` parameter returned with `move`, or `copy()`) | `-> Vec<u16>` (tests/spec/r6p_6_host_owned) |
| `inout x: u8` (any integer) | `type/entry_signature`, as for `i64` (R-6g-4) |

- Each parameter and the result use the table on their own. `[u16]` is 16-bit code units; `0xD800` passes unchanged. No
  borrowed result or `ref` marker is added.
- Order in the wrapper: representation check, then `requires`, then the body. Rust scalar and slice element types carry
  their own range, so the only representation check is one `.len()` check per buffer (element count, `2^40` allowed, the
  existing `pruv: invalid representation: ... (array length)` path). No element walk, no UTF-16 check, no copy into
  `Vec<i64>`.
- A public entry checks `requires` from outside callers in verified and `--no-verify` builds alike. Integers are lifted
  straight to `i128`; going through `i64` would change the truth of a contract on `u64::MAX`. A false contract stops
  with `pruv: requires violated: ...` before the body. `--trust-callers` keeps its rule (contracts may be skipped, the
  length check stays).
- The same table applies to a single-file `pub fn` and a module program's root host entry. Child-module `pub` functions,
  dependency package roots, methods and generic instances get no host symbol; P12a does not widen the implicit public set
  of legacy files without `pub` items (their narrow-signature functions stay private items). On LLVM a child-module
  `pub` function is internal too and keeps narrow types (tests/spec/r6p_6_host_module_llvm).
- A public struct with narrow fields crosses as the Rust struct with the same field types (no conversion;
  `pair_sum(p: Pair)` in tests/spec/r6p_6_host_accept). A narrow enum payload keeps the P11 rule. On LLVM a narrow
  field or a `[u16]` field is rejected like a direct one.
- Trusted rust fn signatures are the opposite call direction and keep the existing allowlist (`[u8]` reads stay valid).
- LLVM, standalone bindings and `raw_entries="c"`: the newly opened types fail with `codegen/small_int_unsupported`; the
  message names a later P12 bundle. Existing `[u8]` signatures and internal LLVM narrow-int and `[u16]` code are
  unchanged.

## P12a acceptance tests (R-6p-6)

1. Generated Rust compiled with a separate caller and run: `u8 u16 u32 u64 i8 i16 i32`, `u64::MAX` through
   `requires x > 0`, negative `i32`, `[u16]` with `0xD800`, `[u8]` indexing, a struct with `u8`/`u16` fields
   (tests/spec/r6p_6_host_accept), in verified and `--no-verify` builds.
2. Wrapper `requires` false stops before the body with exit 101 (tests/spec/r6p_6_host_requires).
3. Module program: root `pub fn reference(sid: &[u16], k: u8)` calls a child module's `[u16]` function
   (tests/spec/r6p_6_host_module).
4. LLVM host signature with a narrow int or `[u16]`: `codegen/small_int_unsupported` (tests/spec/r6p_6_host_reject_llvm,
   tests/must_reject/p1_pub_sig, p2_u16_pub_sig).
5. Trusted rust fn with `u64` or `[u16]`: `parse/small_int_unsupported` (tests/spec/r6p_6_host_reject_foreign,
   r6p_6_host_reject_foreign_u16, tests/must_reject/p3_pub_u64).

## P12b Rust module tuples, consts and aliases

Paths are the existing absolute item paths (`crate::m::NAME`, `crate::m::Alias<..>`); inside its own module an item is
used by its bare name.

- Constants. `const` and `pub const` are allowed in every file of a module program. A constant belongs to its declaring
  module and is evaluated there (its initializer names only constants of the same file). `crate::m::NAME` reads that
  module's constant; a non-`pub` one read from another module is `private_item`. Same-named constants of two modules
  are different items and do not collide in the generated Rust. Cost: 0 at run time (the value is a literal).
- Aliases. `type` and `pub type` are allowed in every file. The right side is resolved in the declaring module, so a
  bare name in it means the declaring module's item wherever the alias is used. `crate::m::Alias<..>` expands to the
  right side with the arguments substituted; a non-`pub` alias used from another module is `private_item`. Public
  aliases are expanded before the public-interface checks: a `pub type` or a `pub fn` signature that reaches a private
  type through an alias is `public_interface`. A cycle through module paths is `type/alias_cycle`. Cost: 0 (aliases
  are transparent and print expanded).
- Tuples. Tuple identity is the list of resolved component types: `(Pair, i64)` in module `a` and
  `(crate::a::Pair, i64)` in module `b` are one type, two modules' own `Pair` give two types. The Rust backend keeps
  native Rust tuples, so a root host entry `-> (i64, u8)` is that Rust tuple. Cost: a tuple crosses by value, linear in
  its component size, O(1) for fixed scalars; no conversion.
- LLVM. A root host signature with a tuple has no C layout until P12e and fails in LLVM codegen; tuples inside a module
  program on LLVM follow the single-file rules (owned components stay `codegen/tuple_llvm_owned`).

## P12c Rust owned collections and state (design)

| Pruv position | Generated Rust public signature |
|---|---|
| read `v: Vec<T>`, `T` = `i64`, `bool` or an eligible public struct | `v: &Vec<T>` |
| `take v: Vec<T>` / owned result `-> Vec<T>`, same `T` | `v: Vec<T>` / `-> Vec<T>` |
| `inout v: Vec<T>` | stays `type/entry_signature` at a host entry |
| `Vec<N>` for a non-`i64` integer `N` | no public signature (P11 type-argument limit; `[u8]`/`[u16]` are array types) |
| `Vec<Vec<T>>` | no public signature (`type/foreign_owned_type`) |
| read `s: String` / `take s: String` / `-> String` | `s: &String` / `s: String` / `-> String` |
| read `s: str` / owned result `-> str` | `s: &str` / `-> String`; `take s: str` and `inout` strings stay unavailable |
| first parameter `inout st: State`, public non-generic struct | `st: &mut State`, updated in place |

- Representation. The wrapper and body use the same Rust types: a public `&[T]` cannot feed the body's `&Vec<T>`, and
  `&str` cannot feed `&String`, without building an owner. Native read signatures avoid a host shim.
- What is lifted. Direct vector inputs (read and `take`) today hit `type/entry_signature`; lift those. Lift the result
  rejection for a vector of an otherwise admissible public struct, and the ordinary read `String` and owned `String`
  result. First-position `&mut State` already passes; the position rule and scalar `inout` rejection stay.
- Element eligibility. The existing element checks run first. Host-built state with an effective invariant, and vector
  inputs whose elements carry one, stay `type/entry_signature` (no runtime invariant checker in P12c). These entries stay
  unavailable to LLVM, standalone C bindings and `raw_entries="c"` (`codegen/unsupported_type`).
- Wrapper order. Validate the host representation, then evaluate `requires` against borrowed inputs, then call the body.
  Every reachable host-built buffer (vector elements, UTF-8 bytes, fields of state and of each vector element) is
  checked against the `2^40` length bound before any contract runs or state changes. `--trust-callers` may skip
  `requires` but keeps the representation checks.
- Ownership. A `take` argument is owned by the wrapper, borrowed for the checks, then moved once into the body; on a check
  panic it is dropped by unwinding. The original allocation is forwarded, never copied.
- Acceptance tests (R-6p-8, verified and `--no-verify`, Rust caller): empty `Vec<i64>`/`Vec<bool>`/`String`/`str`;
  UTF-8 `é🦀` through `&String` and `&str` (six bytes) and a taken `String` returned with the same allocation; a vector
  of public records with owned byte fields round-tripped with allocation identity; a counted drop of a taken allocation
  on consumption, on a caught `requires` failure and after the caller drops a result; `&mut State` mutation and an
  unchanged state after a false `requires`; rejections for invariant-bearing state and vectors, vector `inout`,
  non-first state, `Vec<u16>`, `Vec<Vec<i64>>`, and LLVM/raw C entries.
- Cost. Descriptor handoff O(1); 0 bytes copied into separate storage; the boundary pass is O(1) for flat scalar vectors
  and strings and O(n) worst case over nested elements visited for the length bound. Contracts, body work and copies the
  caller asks for are counted separately.

## P12d LLVM narrow ints and buffers (design)

| Pruv position | C prototype of the LLVM host entry | Generated Rust binding |
|---|---|---|
| parameter/result `u8`, `u16`, `u32`, `u64`, `usize` | `uint8_t`, `uint16_t`, `uint32_t`, `uint64_t`, `uint64_t` | the Rust integer of the same name |
| parameter/result `i8`, `i16`, `i32`, `isize` | `int8_t`, `int16_t`, `int32_t`, `int64_t` | the Rust integer of the same name |
| eligible public struct `S` with such fields | input `const int64_t *words`; result `void` plus a last `int64_t *out_words` | `s: S` / `-> S` |
| read `sid: [u16]` | `const uint16_t *sid, int64_t sid_len` | `sid: &[u16]` |
| owned result `-> [u16]` | `void` plus a last `PruvArrayU16 *out` (`uint16_t *data`, `int64_t len`) | `-> Vec<u16>` |

- Representation. Direct parameters and results use an LLVM integer of the declared width. On SysV (x86-64 Linux, aarch64 Apple) the 8- and
  16-bit values carry `zeroext` (unsigned) or `signext` (signed) on the `pruv_abi_*` definition, as Clang emits (the call
  side belongs to the host's C compiler; Pruv emits no call to these wrappers);
  on WinX64 no such attribute is set and only the low bits of the declared width are used. Neither side assumes the
  whole 64-bit register is extended.
- What is lifted. LLVM `codegen/small_int_unsupported` is lifted for the positions of the table only. A struct keeps the
  existing word serialization in field order, one 64-bit word per integer field: sign- or zero-extended on write,
  truncated to the declared width on read; 64-bit fields keep all bits.
- What stays rejected. Owned general `Vec<T>`, aggregate fields rejected today, fixed arrays `[T; N]`, scalar `inout`
  and the foreign signature limits. `[u16]` inputs gain the read form only; `take` and `inout` `[u16]` get no new C
  prototype.
- Wrapper order. A non-empty `[u16]` points at 2-byte aligned readable storage; the length is the element count.
  Every buffer length is checked before any memory read, `requires` or the body: `0` and `2^40` pass, negative and
  larger values stop through `pruv_panic_repr(len, "array length")` (exit 101). The check stays under
  `--trust-callers`. Next to an existing `inout` buffer the overlap check uses 2 bytes per element. Every `u16` value,
  surrogates included, passes unchanged.
- Ownership. A result whose capacity differs from its length is shrunk with `pruv_shrink_v2(data, cap, len, 2, 2)`
  before the handoff. The C caller frees a non-empty result exactly once with `pruv_free_v2(data, len, 2, 2)` and does
  not dereference an empty one.
- Bindings. `--rust-bindings` declares `extern "C"` functions with the same widths. A read slice passes pointer and
  length. A non-empty result is taken over with `Vec::from_raw_parts(data, len, len)` and freed by `Drop`; an empty
  one is `Vec::new()`.
- Acceptance tests. On x86-64 SysV and WinX64 (tests/abi/winci, new `.pruv` and `calls.json` entries, regenerated
  `out/`), through a direct C caller and through the generated Rust bindings: min/max of each width, negative values,
  unsigned values with the top bit set, a mixed-width struct round trip, `[0xD800, 0xFFFF]`, an empty result, a result
  with capacity above its length (values and a single free). Direct C calls with lengths `-1` and `2^40+1` stop with
  the representation error and exit 101 before the body, in a separate process.
- Cost. Scalars, slice borrows and the result handoff are O(1); 0 input elements copied. Struct conversion is linear
  in its word count; at most one O(output) copy when the result shrink reallocates.

## P12e LLVM value tuples (design)

A value tuple is a tuple whose components, after alias expansion, are all scalars admitted by P12d (`i64`, `bool`,
`u8 u16 u32 u64 usize i8 i16 i32 isize`; not `char`), eligible public structs, or value tuples. Tuple identity is the P12b rule (resolved component
types), so the same tuple named from two modules has one layout.

| Pruv position | C prototype of the LLVM host entry | Generated Rust binding |
|---|---|---|
| parameter `p: (A, B, ..)` | `const int64_t *p_words` | `p: (A, B, ..)` |
| result `-> (A, B, ..)` | `void` plus a last `int64_t *out_words` | `-> (A, B, ..)` |
| struct field `f: (A, B, ..)` | the field's words inlined in the struct words, in field order | `f: (A, B, ..)` |
| nested tuple / struct component | the component's words inlined, depth first | the Rust tuple / struct of that component, e.g. `(crate::a::Pair, i64)` |

- Representation. A tuple uses the existing aggregate word serialization of P12d structs: components in order, one
  64-bit word per scalar component (`bool` as 0/1, narrow integers sign- or zero-extended on write and truncated on
  read), struct and tuple components flattened depth first. The word count is fixed by the type; the unit tuple has no
  host form. A tuple is never passed or returned as an LLVM first-class aggregate, so no target-specific aggregate
  classification (SysV register pairs, WinX64 by-reference rule) applies; SysV `zeroext`/`signext` stays limited to
  direct narrow scalars of P12d.
- Bindings. `--rust-bindings` packs and unpacks the words into the native Rust tuple in the same order; the binding
  keeps the words in a local `[i64; N]` array sized by the type and passes its pointer (`*const i64` in,
  `*mut i64` out), so the word count cannot be wrong from safe Rust.
- Reading host words. A `bool` word of a tuple (at any depth, also a `bool` field of a struct inside a tuple) other
  than 0 or 1 stops with `pruv_panic_repr(word, "bool 0..=1")` (exit 101) before `requires` and the body, also under
  `--trust-callers`; integer words are truncated as for P12d struct fields. `bool` fields of a struct outside any
  tuple keep the P12d rule (nonzero is `true`).
- What is lifted. `codegen/tuple_host_unsupported` for value tuples in parameters, results and public struct fields of
  root host entries (and the implicit entries of legacy files). Consts and transparent aliases do not change layout.
- What stays rejected. An owned tuple outside R-6p-17 keeps `codegen/tuple_llvm_owned`; a `char`, enum, `Option` or `Result` component is
  `codegen/tuple_host_unsupported`; a struct or enum component that is not a host type by itself (an owned field or
  payload) is already `type/entry_signature`; a fixed-array component is `type/fixed_array_position`; an `inout`
  tuple keeps `codegen/unsupported_type` and R-6p-18 covers trusted value tuples. Standalone C bindings and `raw_entries="c"` gain the same
  word form only if they already accept structs.
- Acceptance tests (new SPEC row, verified and `--no-verify`, LLVM through a direct C caller and the generated
  bindings, plus tests/abi/winci for WinX64): a cross-module tuple result `(crate::a::Pair, i64)` read in component
  order; `(i8, u64, bool)` with min/max, negative values and the top bit set; two same-typed components that must not be
  swapped; a nested tuple inside a struct field; a bool word of 2 from C stopping with exit 101 before the body;
  words with bits above the declared width (`((i8, u16), i32)`) read truncated and written extended;
  rejections for `(String, i64)`, `([u8], i64)`, `(char, i64)` and a tuple in a trusted rust fn signature. The
  existing `p12b_host_tuple*_llvm` reject tests keep a `char` component (`tuple_host_unsupported`).
- Cost. O(words) per crossing, O(1) for a fixed-size tuple of scalars; no allocation and no host shim per tuple type.

## P12f LLVM allocator and ownership ABI (design)

P12f fixes the contract that the owned types of P12g use. It removes no user-type rejection: `unsupported_type` and
`tuple_llvm_owned` still fire after it. Its deliverable is the runtime and wrapper support plus tests that call it from C.

| Item | Contract (ABI version 1, `PRUV_OWNED_ABI_V1`) |
|---|---|
| owned buffer descriptor | `{ void *data; int64_t len; int64_t cap; }`, `len`/`cap` in elements; the existing array return rule (`{ data, len }`) stays for `[T]` results and is the `cap == len` case |
| element layout | each element type has one `(size, align)` pair fixed by the compiler: 1/2/4/8 for integers and `bool` (1 byte in a buffer), 8 for words; a struct element is its LLVM layout, never the host word serialization |
| canonical empty value | `data == NULL, len == 0, cap == 0`; a host never passes a dangling non-null pointer with `cap == 0`, and Pruv never returns one |
| allocate / free | one pair per allocator: `pruv_owned_alloc_v1(cap, size, align)` and `pruv_owned_free_v1(data, cap, size, align)`, exported by the runtime; a block is freed by the allocator that made it, with the same `cap`, `size` and `align` (under `PRUV_RUST_ALLOCATOR` both forward to `std::alloc`) |
| handoff | an input becomes owned by the callee when the wrapper has checked it (after the representation checks, before `requires`); a result becomes owned by the host when the wrapper returns normally, never on a stop |

- Representation checks, before `requires` and the body, also under `--trust-callers`: `0 <= len <= cap`,
  `cap <= 2^40`, `cap * size` within `int64_t` (out-of-range byte-size arithmetic is a check failure, not a
  wrap), `data` non-null and `align`-aligned when `cap > 0`, `data == NULL` when `cap == 0`. A failure stops with
  `pruv_panic_repr(value, "<field> of owned buffer")` (exit 101).
- Failure after handoff. A taken input is owned by the callee once the checks pass. On a later recoverable failure
  (a false `requires` under `--no-verify`, an allocation size failure in the body) the callee frees every taken
  input exactly once, as handed off, before it reports; it does not free inputs that the host still owns (read
  positions). Buffers allocated after handoff (growth of an empty taken input, a partly built result) may stay
  allocated until exit, as in SPEC R-6p-11 (open: track them per descriptor). Process aborts on a real allocator failure keep the V4 rule (no cleanup).
- G6 handles and native vectors keep the V4 rule: they never cross the C ABI, and the shim allocator and the runtime
  node allocator are never mixed. P12f adds no new shim.
- Bindings. `--rust-bindings` gets a `PruvOwned<T>` type (in module `pruv_owned`, a reserved prefix) that takes over a returned descriptor and frees it with
  `pruv_owned_free_v1` in `Drop`, and builds an input descriptor from a `Vec<T>` whose allocation came from
  `pruv_owned_alloc_v1` (a `Vec` from Rust's global allocator is copied once, the cost the caller asks for).
- Acceptance tests (new SPEC row, tests/abi C caller and winci, `-DPRUV_COUNT_ALLOCS`): allocate and free with the same
  size and alignment (balance equal); `len > cap`, `cap = 2^40 + 1`, `cap * size` out of range, misaligned and
  non-null-empty descriptors each stop with exit 101 before the body; a callee that fails after taking an input frees it
  once; a partly built result is freed on failure and not published; a successful result is freed once by the host.
- C declarations. `PRUV_OWNED_ABI_V1` is a macro (value 1) in the runtime header `pruvc/pruv_owned.h` and a linkable
  `const int64_t pruv_owned_abi_version` symbol in the runtime, so a host checks the version at link and at load:
  `void *pruv_owned_alloc_v1(int64_t cap, int64_t size, int64_t align)` returns `NULL` for `cap == 0` and never
  `NULL` otherwise (an allocator failure aborts); `void pruv_owned_free_v1(void *data, int64_t cap, int64_t size,
  int64_t align)` is a no-op for `data == NULL, cap == 0`.
- Several taken inputs. All inputs are checked first; ownership of all of them passes at once after the last check.
  A check failure on any input stops with every input still owned by the host (the callee frees nothing); after the
  handoff a failure frees every taken input once.
- Boundary tests add: negative `len`, `cap > 0` with `data == NULL`, a second taken input failing its check (no
  free), the canonical empty value and `cap = 2^40` accepted. Until P12g-1a no Pruv type used the descriptor, so P12f
  tests call the runtime check/handoff entry points from C directly (`pruv_owned_check_v1`).
- Cost. Descriptor checks and handoff O(1); partial cleanup linear in the initialized elements; a descriptor from
  `pruv_owned_alloc_v1` crosses with 0 bytes copied; a Rust `Vec` from the global allocator is copied once
  (O(len)) by the bindings.

## P12g LLVM owned types (design)

P12g puts the owned types of a root host entry on the P12f descriptor (R-6p-11). Each step lifts
`codegen/unsupported_type` or `codegen/tuple_llvm_owned` only for the types it implements; everything else keeps its
code. Every step uses `pruv_owned_check_v1` for each taken descriptor, checks all inputs before the handoff, frees taken
inputs once on a failure after the handoff (the R-6p-11 order) and never publishes a partly built result. No new host
shim; G6 handles and native vectors still never cross the C ABI.

| Step | Pruv position | C form | `--rust-bindings` | Rejections lifted / kept | Acceptance tests |
|---|---|---|---|---|---|
| P12g-1a: scalar `Vec<T>` (done, R-6p-12) | `Vec<T>` read / `take` / result for `T` in `i64`, `bool` (R-6p-23 adds `u64`, `usize`, `u32`, `i32`); `for x in v` over such a `Vec` (P4-5). No P3 widths: `Vec<u16>` and other narrow elements do not exist in the language (`type/small_int_unsupported`), so nothing is lifted for them | read: `const pruv_owned_v1 *` (borrowed, never freed by the callee); `take`: `pruv_owned_v1 *`, owned after the checks; result: void plus last `pruv_owned_v1 *out`, written only on success. A stop frees taken inputs as handed off; buffers allocated after handoff (growth of an empty `take`, a partial result) may stay allocated until exit (open: track them per descriptor with size and alignment, not by data pointer). Layout (8,8) for `i64`, (1,1) for `bool`; `bool` byte outside 0..=1 stops (exit 101) before `requires`. Scalar `Vec` lowers to the native `{ ptr, len, cap }` vector, not a G6 handle | `&PruvOwned<T>` for read, `PruvOwned<T>` for `take` and result | lift `unsupported_type` for these positions only; a program using only scalar `Vec` no longer needs the G6 foreign target. `String` (lifted in P12g-1b), `Vec<struct>` (lifted in P12g-2a), nested owned values (`Option<Vec<i64>>`), state, `inout` vectors keep their codes; P4-2 non-scalar loop binders stay `type/for_iterable` | empty and multi-element `Vec`, `bool` byte 2 stops (exit 101), loop fold and order, `take` then a false `requires` under `--no-verify` frees once, result freed once by the host; SysV C caller with `-DPRUV_COUNT_ALLOCS`, generated bindings, winci source (WinX64 run in CI) |
| P12g-1b: `String` (done, R-6p-13) | `String` read / `take` / result | `u8` elements in `pruv_owned_v1`, (1,1), with a UTF-8 check at the raw C entry before `requires` | `&PruvText`/`PruvText`, with an infallible `into_string()` | native LLVM byte vector; lifts `unsupported_type` for `String` only | non-ASCII and ill-formed `String`, take then false `requires` frees once, result freed once by the host; SysV, bindings, winci |
| P12g-2a: `Vec<struct>` (done, R-6p-14) | read, take, result | native struct layout with inline owned descriptors | `PruvOwned<pruv_elements::S>` | flat public records without invariants | C and Rust callers, nested validation, prefix cleanup |
| P12g-2b: state (done, R-6p-15) | first inout public flat record | pointer to native state | `&mut pruv_elements::State` | no effective invariant or nested vectors | field replacement, overlap and cleanup |
| P12g-2c: owned enums (done, R-6p-16) | read, take and result | int64 tag and native payload union with inline descriptors | borrowed or owned repr(C, i64) enum | flat records and eligible vectors; P11 scalar limits | per-variant C/Rust round trips, active payload checks, overlap and handoff cleanup |
| P12g-3: tuples with owned components (done, R-6p-17) | read, take and result with `String`, `[u8]`, `[i64]`, `[u16]` and eligible `Vec<T>` components | the value words of R-6p-10 with each owned component replaced by its descriptor, in component order | native Rust tuple with `PruvText` for String and `PruvOwned<T>` for the other owned components | lift `tuple_llvm_owned` for these components; `char`/enum/`Option`/`Result` components keep `tuple_host_unsupported`, trusted value tuples follow R-6p-18 | `(String, i64)` and `([u8], Vec<i64>)` round trip, a check failure in the second owned component frees nothing, a failure after the handoff frees every owned component once |

- Order inside a wrapper: descriptor checks of every input (O(1) each), element representation checks (`bool` 0/1, UTF-8:
  O(n) in the data), then inout overlap checks, then the handoff, then `requires`, then the body.
- Cost. Same-layout handoff O(1); UTF-8 and `bool` checks, a nested layout change and the drop are O(n) in the total
  data; a host value that already came from `pruv_owned_alloc_v1` crosses with 0 bytes copied.

## P12h trusted rust fn positions (R-6p-18)

P12h opens the remaining positions of the opposite call direction: Pruv calls a `trusted rust fn` (arguments flow
Pruv -> Rust, the result flows Rust -> Pruv). On the Rust backend the generated helper `fn NAME(..)` calls the Rust path
directly; on the LLVM backend Pruv calls the shim adapter `pruv_g6_v1_NAME` (an `extern "C"` function in the generated
Rust bindings) which calls the same helper. The helper keeps the contract checks of `--foreign-checks` (R-6d-2): with
`requires` (default) and `all` the `requires` are checked before the Rust call, with `all` the `ensures` after it;
contracts on narrow integers are evaluated as `i128`, as for host entries (P12a). No new host shim per type.

| Step | Pruv position | Rust backend | LLVM C form (adapter) | Rejections lifted / kept | Acceptance tests | Cost |
|---|---|---|---|---|---|---|
| P12h-1: narrow ints and `[u16]` (done, R-6p-18) | parameter/result `u8 u16 u32 u64 usize i8 i16 i32 isize`; read parameter `[u16]` | the Rust integer of the same name, `&[u16]` | integer of the declared width (`uN`/`iN`, `usize`/`isize` as 64-bit); SysV call sites put `zeroext`/`signext` on 8/16-bit arguments and results (Rust `extern "C"` follows the C rule), WinX64 none; `[u16]` as `*const u16` plus `i64` element count, like `[u8]` | lift `parse`/`type` `small_int_unsupported` for these positions; keep `Option`/`Result` of narrow ints, `take`/`inout`, narrow `char` | min/max of every width through `::std::cmp::{min,max}` and `::std::primitive::*::wrapping_*` both backends, verified and `--no-verify`, `--foreign-checks all`; `[u16]` with `0xD800` and an empty slice through an extern test crate; a false `requires` on `u64::MAX` (exit 101 `foreign requires violated`); WinX64 through tests/abi/winci | scalars O(1), slice borrow O(1), 0 elements copied |
| P12h-2: value tuples (done, R-6p-18) | parameter/result tuple whose components are `i64`, `bool`, P12h-1 integers or such tuples (2 to 8 components) | the native Rust tuple | parameter `*const i64` words, result `void` plus last `*mut i64` words (R-6p-10 word order); the adapter packs/unpacks, a `bool` component is written 0/1 and read `!= 0` (words come from compiled Pruv code) | lift `type/foreign_signature` for these tuples; struct, `char`, enum, `Option`/`Result` and owned components keep `foreign_signature` | `::std::primitive::u8::overflowing_add -> (u8, bool)` and `::std::primitive::i32::overflowing_sub` at min/max, a tuple argument through an extern test crate (two same-typed components not swapped), nested tuple, both backends, WinX64 through winci | O(words), O(1) per fixed tuple, no allocation |
| P12h-3: owned results without copy (done, R-6p-18) | `String`, `Vec<i64>` results (R-6d-1) on LLVM | unchanged (moves already) | adapter takes over the Rust `Vec` buffer `{ptr, len, cap}` as the `pruv_owned_v1` descriptor (0 bytes copied); `cap == 0` becomes the canonical empty value; `cap > 2^40` is shrunk once; the adapter references `pruv_runtime_rust_allocator_v2` so a malloc runtime fails to link (the P3 M5 rule) | none | existing R-6d-1 / P3 M5 tests plus an alloc-balance test with an empty, a non-empty and a spare-capacity result | O(1), 0 bytes copied (one O(n) shrink only above 2^40 capacity) |
| P12h-x: kept (later or other rows) | narrow `Option`/`Result`/enum payloads (P11), `char` validity, a separate `extern` syntax, structs and owned values as trusted parameters, `take`/`inout` trusted parameters | - | - | keep `small_int_unsupported`, `foreign_signature`, `foreign_owned_type`, `reserved_name` | existing reject tests plus one per kept position | - |

- Order inside the adapter: unpack arguments (O(1) or O(words)), helper call (contract checks per `--foreign-checks`,
  then the Rust call with the foreign panic guard), result checks (owned length `<= 2^40`, existing), result write.
- Returned lengths. Owned results keep the R-6d-1 bound (`len <= 2^40`, `pruv: invalid representation`); P12h adds no
  borrowed result (a trusted fn cannot return `[u16]` or `[T]`, `type/foreign_signature`).
- Side fix (recorded in P12g-2c/3): two separate `take` arguments of a root host entry naming the same buffer were
  freed twice (rc 133); the overlap check between arguments gains the take-take pair (`overlapping argument storage`,
  exit 101, nothing freed).

### P12h follow-up (test gaps, no known wrong result)

Both audit branches finished with no required finding. The codegen branch reproduced tuple ser/de word order on
both backends (asymmetric nested tuples at min/max through `identity`/`max`/`min`) and found no removed parse/type
rejection that lets a wrong program reach codegen.

Closed in P12i (both backends unless noted, `tests/runtime/p12i_*`, `tests/must_reject/p12i_*`):

- A false `ensures` that fails only in `--foreign-checks all` (`p12i_ensures_default`, `p12i_ensures_all`);
  `--foreign-checks off` skips `requires` (`p12i_requires_off`).
- Asymmetric nested tuple round trip `((i64,bool),u8)` / `(u8,(i16,(bool,u64)))` (`p12i_nested`); `[u16]` with
  several elements, element count not byte count (`p12i_units`); `wrapping_*` calls (`p12i_wrapping`).
- Allocation balance when a result with spare capacity is dropped or grown inside Pruv (`p12i_owned`, counting
  allocator). On LLVM the runtime free cache (runtime.c, 4 parked blocks per size class up to 1 KiB) keeps the first
  frees of a size class live, so the test warms it first; the count is bounded, not a leak.
- Take-take with distinct buffers and two take `[i64]` arguments (`p12i_take_arrays`, Rust only: LLVM rejects a take
  `[i64]` root entry with `codegen/unsupported_type`, `tests/spec/r6p_18_take_llvm`).
- Rejects: enum / `Option` / `Result` tuple components as parameter and result (`type/foreign_signature`), `ref [u16]`
  (`type/small_int_unsupported`), `extern` (`parse/reserved_name`).
- WinX64 cells: all widths, nested tuple argument, `[u16]` empty and `0xD800` (`tests/abi/winci/src/p12h_trusted.pruv`).
- Diagnostics: the `type/foreign_signature` fix texts list the post-P12h types; the `ref [u16]` message names the
  plain `xs: [u16]` form; SPEC R-6p-18 says `ref [u16]` is not the borrowed form.

Left (P12i-2):

- Returned length of exactly 2^40 and above it (`invalid representation`), and spare capacity above 2^40: needs a
  host that fakes the length without a 1 TiB allocation.
- LLVM take `[i64]` as a root entry parameter (`p12i_take_arrays` LLVM cell).
- Optional audit leftovers: `alloc_balance` on the r6p19 runtime tests, a non-identity host for `p12i_nested`, an
  empty-view test that observes the `(NULL, 0)` pair, `isize`/`usize` in the `type/foreign_signature` fix texts.
- WinX64 runs on a real Windows runner (cells are compiled and checked with `prepare.py --check --skip-run` only).
- Note: `let s: String = f()` goes through the `__str` adapter, whose `into_boxed_str()` drops spare capacity, so the
  zero-copy spare-capacity guarantee holds for the owned result path only (inherited P3 M5 behaviour).

## REQ-SNAP host views (R-6p-19)

REQ-SNAP removes the per-lookup copy of the P10H grid kernel. Before it, every fresh session observation was one
packed `String` (flag char plus length-prefixed fields, REQ-G6R) cloned out of the host world, O(S) per lookup even when
the first session matched; the nocopy control (`req_grid.rs` `list_nocopy` / `open_nocopy`) walks `&[Session]` in
place and stops at the match. Three shapes were compared:

| Option | Position | Rust shape | Generated binding | Lifetime / freshness rule | Proof obligations | Reject kept | Cost |
|---|---|---|---|---|---|---|---|
| (a) borrowed record list | trusted result `ref [Rec]` from the host | `&[Session]` with `String`, `Option<..>`, `Vec<(String,String)>` fields | none possible: the host crate cannot name a Pruv-generated `Rec`, and a Pruv record cannot hold `Option<String>` or nested tuple lists with the host layout | would need a host lifetime on a slice of records | layout equality of a host type and a Pruv record (new ABI) | - | O(1) observation, but a new record ABI per host type |
| (b) streamed cursor (chosen) | `rg_observe() -> i64 ! io` (count) plus per-index facts: scalars `-> i64 ! io`, text views `-> ref str from(host) ! io` | `fn(i: i64, ..) -> &'static str` reading the host world in place | Rust helper returns `&'static str`; the Pruv local is `&str`; `string_from(v)` copies only where the hand clones | a view is valid until the next call of any `io` function that is not itself a view fact; the checker treats such a call as an exclusive access of the pseudo-root `host` | no new proof rule: a view result is a fresh `str` value constrained by its `ensures` (R-6g-11); index bounds are the host's (out-of-range index returns `""` / `0`) | `ref [T]`, borrowing structs, `from(param)` and `from(host)` without `! io` on trusted fns; `from(host)` on user fns; LLVM | O(1) per fact, 0 bytes copied per lookup; walk stops at the match |
| (c) owned list | trusted result `Vec<Rec>` or packed `String` (today) | `Vec<Session>` clone | owned move (R-6d-1) | owned, no lifetime | none new | - | O(S) copy per lookup (the REQ-SNAP cost itself) |

Chosen: (b). It is the only shape whose generated Rust matches the nocopy lane (index the host list in place, stop at
the first match, copy only the returned id), and it keeps the fresh-query rule: each lookup starts with its own
`rg_observe()` call, and no view survives it.

- Declaration. `trusted rust fn NAME(p: i64, ..) -> ref str from(host) ! io ensures E = "::path";`. `host` is a
  reserved provenance name here: a parameter called `host` in such a declaration is `type/foreign_signature`. The
  parameters are integers or `bool` (no text, no aggregates), so a view never borrows a Pruv value.
- Checker (borrowed.rs, R-6g-11 machinery). A call of a view fact has provenance `{host: shared}`. Every other call
  of a function with the `io` effect (trusted or user, including a trusted fn returning a scalar) is a write access of
  `host`. The existing exclusivity rule then rejects a live view across such a call (`type/borrow_conflict`), and a
  view passed as an argument of an `io` call is rejected the same way, including a direct nested call
  `f(view_fact(i))`. A view cannot be returned or stored in a record (`type/borrow_escape`; no user fn may declare
  `from(host)`). Views may be read by non-`io` calls (`string_eq`, `str_len`, `map_get` keys, `string_from`). A
  non-`io` function cannot call an `io` function (effect check), so passing a view to it is safe.
- Host contract. The Rust path returns a `&str` into host-owned data that stays unchanged until the next non-view `io`
  call on the same thread (the bench host returns it through a thread-local raw pointer). The wrapper checks
  `len <= 2^40` (`pruv: invalid representation`), as for owned results.
- LLVM. Lowered in P12i (below); REQ-SNAP itself left it as `codegen/unsupported_type`.
- Python pruvc (frozen) does not accept the declaration.

## P12i LLVM host views (R-6p-19)

Design (written before the code):

- ABI. The LLVM program calls the G6 shim `pruv_g6_v1_<name>(params.., const uint8_t **data, int64_t *len)` with
  void return. Parameters keep the R-6p-18 encoding (integers width-matched, bool 0/1). The two out pointers are
  entry-block allocas, so a view fact inside a loop does not grow the stack.
- Adapter (foreign_shim.rs). It calls the same generated helper as the Rust backend, so the `&'static str` length
  check (`len <= 2^40`, `pruv: invalid representation`) and the `requires`/`ensures` checks of `--foreign-checks` run
  once, in one place. It writes `(as_ptr(), len)` without copying; an empty view writes `(NULL, 0)`, matching the
  LLVM empty `str`. A null out pointer is `invalid representation` (cannot happen from generated code). A Rust panic
  is caught by the usual `pruv_g6_guard`.
- Value. The result is an LLVM `str` value `{ ptr, i64 }` marked borrowed. It owns nothing: no descriptor, no free,
  no allocator call, and `let v: ref str` binds it through the borrowed-array slot that is never released.
- Lifetime. Unchanged and backend-independent: the checker (borrowed.rs pseudo-root `host`) rejects a view live
  across, or passed to, a non-view `io` call before codegen runs, so LLVM needs no runtime check that the host bytes
  are still valid. The host contract (bytes stay put until the next non-view `io` call on the thread) is the same.
- Cost. O(1) per fact, 0 bytes copied, like the Rust backend.
- Not changed. Other borrowed trusted results stay `type/foreign_signature` (`ref [u16]` results
  `type/small_int_unsupported`); the Python pruvc does not accept the
  declaration. WinX64: the winci runners only call `::std` trusted paths (no `--rust-extern` crate), so a view
  fact has no WinX64 cell yet (P12i-2).
- Tests. `tests/runtime/r6p19_view` (both backends), `tests/spec/r6p_19_llvm` (IR shape: void shim call, no copy),
  `tests/spec/r6p_19_llvm_live` (lifetime reject on LLVM). REQ-SNAP SHOULD tests: io call in a loop / `if` / `match`
  after a view (`type/borrow_conflict`), `from(host, i)` and a view fact without `ensures` (`type/foreign_signature`),
  a view assigned to a record field (`type/borrow_escape`), two live views, narrow-int and `bool` parameters, a view
  live across another view fact, and the empty view (rejects `tests/must_reject/r6p19_p12i_*`, runs
  `tests/runtime/r6p19_p12i_*`, both backends).

## Next bundle

req product port (REQ-PORT, `bench/l3/req/RESHAPE.md` §3). REQ-SNAP is done on the Rust backend (grid on R-6p-19
views: all gates, 0.006x-0.214x hand, L3 appendix P10H.6b). Remaining blockers:

1. LLVM: R-6p-19 views lower on LLVM since P12i, but `grid.pruv` still stops at `codegen/unsupported_type` on the
   `HashMap<String, Ttl>` titles map (`rg_list`, LLVM collections); the port must pass both backends (P17b / P17c).
2. Nocopy control cells above 1.0x at M/L after one fix (L3 §7.5 D116 `first` list cells 1.03-1.52x, D117 open
   S=20000 none / last): titles-map build through by-value `map_insert` and per-view bounds / length tests.
3. Language gap: a `String` field is not a `str` argument of a trusted fn, so the bound title row copies the title
   once more (`string_to_str`, `grid.pruv` `rg_list`). Closed by LG1 G2 (R-6d-3, below).
4. REQ-PFX (constant prefix not ported) and REQ-W (world / packet adapters to remove) are part of the port itself.

## LG1 host gaps (REQ-PORT-2)

| Gap | Position | Status | Rust | LLVM | Kept reject |
|---|---|---|---|---|---|
| G2 String place as `str` argument | argument of a user `trusted rust fn` `str` parameter | done (R-6d-3) | `s.as_str()` / `item.title.as_str()`, no copy | the String's `{ptr, len}` passed as the `str` pair, no copy | non-place `String` expressions (`type/type_mismatch`) |
| G3 record argument `&T` | trusted parameter of a `trusted rust struct` type | done (R-6d-4, LG1-2) | `use ::crate::T as Name;`, `&r` lent, `take r` moved, no copy | `codegen/unsupported_type` (layout owned by rustc) | other struct types (`type/foreign_signature`) |
| G1 literal-only `str` result | user fn result without `! alloc` | done (R-6g9-19, LG1-2, narrow step) | `-> &'static str`, call bound by a borrow-only `let x: str` | `{ ptr, len }` view of the read-only literal, no copy (L-1) | any other use of the call (`type/static_text`); host entry |

G3 design (LG1-2). The `--rust-extern` crate is compiled before the generated crate and cannot name a Pruv struct
(the same blocker as REQ-SNAP option (a)). Two shapes were compared:

- (a) host-declared record: `host struct Name { f: T, .. } = "::crate::Name";` in Pruv, field types limited to
  integers, `bool`, `String`, `Vec<i64>`; the generated code uses the host type itself (no Pruv-generated
  struct), so `&Name` is passed unchanged. Proof: the record is an ordinary Pruv struct value; a trusted `ensures`
  may read its fields. LLVM: needs a layout contract with the Rust type (new ABI), so `codegen/unsupported_type`
  plus an llvm_pending row first.
- (b) field spread: a trusted parameter `r: Rec` calls the Rust path with `(&r.f1, r.f2, r.title.as_str(), ..)`.
  No new type ABI, but the Rust signature no longer matches the declaration, which makes contracts harder to read.

Recommended: (a), Rust first. Cost O(1) per call, 0 bytes copied. `take` of a host record moves the value.
Implemented in LG1-2 as (a) with the spelling `trusted rust struct Name { .. } = "::crate::Path";` (R-6d-4). The
host type must have the same `pub` fields and derive `Clone`, `Debug` and `PartialEq`; those impls are trusted
like a trusted fn body (field-wise copy and compare are assumed, not checked). An `ensures` may not read a `take`
record (it is moved into the host call before the check runs).

G1 design (LG1-2). A user fn whose result is `str` and whose every `return` is a string literal returns
`&'static str` on Rust (no `! alloc`). A call result is then a static view: a `let x: str` read only in borrow
positions (R-6g8-3 rules), a borrowed `str` argument and `len` stay `&'static str`; any owning use (field,
`return` from a non-static fn, `move`, collection element) emits `.to_string()` and needs `! alloc` at that
use. The checker needs the per-call position split that R-6g9-3 already does for literal locals; LLVM keeps the
literal as a constant view with capacity 0 (no free). Not done in LG1 because the owning-use split touches every
`str` consumer in check.rs and codegen.rs. Implemented in LG1-2 as the narrow step (R-6g9-19): only a fn without
`! alloc` (before LG1-2 rejected with `effect/missing_effect`, so no accepted program changes) returns
`&'static str`; its call may only be the whole value of a `let x: str` that R-6g9-3 keeps static (borrow-only
reads), any other use is `type/static_text` with the fix to add `! alloc`. A host entry may not be one (the
entry ABI returns an owned String). The full owning-use split stays in LG1-3.
