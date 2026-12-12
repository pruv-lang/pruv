# Hand-Rust shape and the language track

The [porting track](LAIR_PORT_MAP.md) ships a whole job through C1 when it beats current Lair JS/TS
and the oracle establishes semantic equality. List known differences and check each against its specification.
Output encoding may differ unless the consumer depends on the exact format. Direct LLVM is off the ship path.
The language track continues independently after release. Compare with safe hand Rust using the same crates
and equivalent adapter boundaries. The 1.0x floor and the structure table below govern that comparison.

## 1. Principle

1. **Shape comes from hand Rust.** Every product module is written the way an experienced Rust programmer writes the same job: typed structs and enums, owned collections where Rust owns, borrowed slices where Rust borrows, `inout` where Rust takes `&mut`, ordinary loops. Pruv then adds proofs on top (requires/ensures, bounds and overflow facts that remove checks).
2. **TS defines observable intent.** It supplies the semantic oracle and the porting track timing baseline.
   Test the same inputs and effects. Record TS bugs and accidental behavior separately. TS does not dictate layout.
3. **Packets live only in test harnesses.** Word packets (`[i64]` frames, `words_array`/`unpack`), step-by-step begin/step wire calls and checksum adapters may exist in `*_test`/`perf` roots that talk to the oracle. Product modules take and return typed values.
4. **No workaround for a missing feature.** Leave the affected function unchanged and record the gap with
   a minimal example. Resume that function when the language supports its hand-Rust form.
5. **Check structure per function.** A proof removing a check is the only permitted difference.
6. **Performance follows from shape.** Each piece is still measured: time, peak RSS and allocation count at M/L against hand Rust, ≤1.0x. Gains below 1.0x come only from §5.

## 2. Boundary

Follow the complete call path. Include decoding, validation, effects, ownership transfers and result
construction on both sides. Keep external input checks even where proofs eliminate internal repetition.

## 3. Baseline

Choose the natural hand implementation first. Match crate choices, inputs, outputs and error semantics.
For shared changes, include the affected consumers. A partial adapter benchmark cannot establish job speed.

## 4. Language gaps

Use [§7.5.1](L3_RESTRUCTURE_SPEC.md#751-language-gap-list) for gaps. Prioritize current job blockers and remeasured slow cells.
Gap IDs describe the feature under comparison, not its current implementation status.

| ID | Feature |
|---|---|
| B | Borrowed input stored in a struct or returned (`Doc<'a> { src: &'a [u8], tape }`, `&str` field results) |
| V | Recursion through collections (`enum Value { Array(Vec<Value>), Object(Vec<(Text, Value)>) }`), order and duplicate keys preserved |
| U | Exact UTF-16 keys as a first-class view (`&[u16]`) next to UTF-8 `str` |
| U8 | `str` is UTF-8 in the verifier |
| ABI | Owned collections (`Vec<Turn>`, typed state) across the host boundary, for the Rust backend and the LLVM backend separately |
| S | Empty-string allocation (`string_new` effect) |
| C | Capacity-keeping clone, and clear without free (G-DB64-4, G-DB64-6) |
| B-LLVM | Borrowed fields and borrowed results on the LLVM backend |
| SR | Push a scalar or a borrowed sub-range into a builtin without a temporary |
| VC | Reserve without fill |
| FM | Mutable borrow of one of two fields chosen at run time |
| SL | String literal bound to a `str` local stays `&'static str` |
| TK | Move a buffer field out of an owned struct taken from a match binder |
| IF | A struct field as an `inout` argument of a builtin |
| SB | A `str` as the byte source of a bulk copy |
| RU | `Result<(), E>` |
| OS | `old(x)` of a scalar `inout` parameter in a contract |
| SX | Append a fixed list of scalars in one step without a heap temporary |
| MC | Byte search in a `[u8]` range |
| ZP | Bulk copy of a prefix of an `[i64]` that is not the whole array |

Check borrowed views for provenance, exclusivity and escaping locals. For recursive values, cover size measures,
ordered duplicates, mutation, move and drop on deep and wide inputs. Separate owned UTF-16 storage from
borrowed views. Specify allocator and failure ownership at the ABI.

## 5. Beyond hand Rust: where Pruv can win

Matching hand Rust gives parity. Going below 1.0x needs something that safe hand Rust cannot do. These are the sources, in expected order of payoff:

1. **Proven bounds and overflow.** Safe Rust keeps `[]` bounds checks and `checked_*`/panic paths that LLVM cannot remove. Pruv proves them and emits `get_unchecked` and wrapping ops. Biggest in tape access chains, ring/tail spans and per-unit decoding loops.
2. **Proven validity removes re-validation.** Once a parse proves the input is valid UTF-8 and well-formed JSON, later stages skip `from_utf8`, `unwrap` and re-checks that hand Rust repeats at module boundaries.
3. **Exact sizes from contracts.** A proven output length can justify a single reservation and writes without growth checks. This saves allocations and memory, not just time.
4. **No panic and unwind paths.** Code without reachable panics is smaller and inlines better.
5. **Effects in signatures.** A pure function is known pure, so calls can be hoisted, merged or memoised when their reads and writes permit it.

- Item 1 is the most promising, mainly in data-dependent tape indexing (`hand_json.rs:280` `record()`). Plain sequential loops may have no bounds branch left after LLVM.
- Items 2 and 3 are likely parity restores. Hand Rust already returns the tape directly and precomputes key sizes. `ensures` does not emit `reserve` today, and the proof model does not track capacity. Count only the scans and reallocations left after safe Rust uses the same reservation strategy.
- Items 4 and 5 are left out of performance budgets until measured. An earlier guard-versus-direct-call test differed by under 0.1 ns.
  - Calls without `!` can still write `inout` arguments. Moving or merging them needs read/write and alias evidence, not purity alone.

Each claimed win must show an assembly or instruction diff naming the check that survives in hand Rust and is gone in Pruv (`docs/L3_RESTRUCTURE_SPEC.md` §4.2). A hand Rust author can write the same `unsafe` code; the Pruv claim is that it is proven safe, so the comparison stays against safe hand Rust plus a labelled unsafe variant.

## 6. Correspondence

Use the [job queue](L3_RESTRUCTURE_SPEC.md) for scheduling. Existing correspondence IDs identify modules:
step 2 covers shared packages. Step 3 labels the hand implementations: 3.1 ent_u16 and ent_path,
3.2 ent_wire and ent_packet, 3.3 ent_value, 3.4 ent_state and ent_dispatch, 3.5 ent_bound and ent_canon,
3.6 ent_sources, 3.7 entry_api, 3.8 ent_accounts and entry/root. Step 4 labels pieces: 4.1 MCP,
4.2 supervisor, 4.3 Grok, 4.3d/e Qwen, 4.3f Codex, 4.3g OpenCode, 4.3h Claude and 4.4 entry/req.
In step 4.3h each hand function
names its Pruv counterpart with `// Pruv: module::fn`. These IDs impose no release order.

## 7. Done criteria for the language track

**Order (user decision, 2026-11-24): structure first, measurement last.** The premise of the reset is that Pruv is written the same as the hand Rust. So:

1. A piece is not finished while its structure table has any difference from the hand Rust (types, ownership, borrows, loops, allocation and copy sites, function by function). The only allowed difference is a proof that removes a check the hand Rust keeps.
2. If Pruv cannot express what the hand Rust does, leave that function unchanged and record only the language gap. Resume it after the missing feature lands. A gap row cannot count as structural parity.
3. Performance is measured only after the table shows zero differences, once, as a confirmation. Remeasure after compiler changes, without reshaping the piece to fit a timing. If a structurally identical piece is still over 1.0x, the cause is in the compiler's code generation; it is shown line by line and fixed in the compiler.

- Oracle match: 0 unexplained differences against the TS implementation on the existing differential suites, with fixed TS bugs listed as known differences.
- The structure table from §1.5 is filled in, with no unexplained shape difference.
- Time, peak RSS and allocation count ≤1.0x hand Rust at M and L, measured with interleaved runs on the same machine.
- No word packets or step wire in product modules; harness-only adapters are named `*_test` or live under `perf/`.
- Preserve applicable regression coverage on both backends, including existing compiler comparisons.

Measurement details:

- **What the structure table covers.** It follows the real call path from the product entry point to the owner of the result. It lists field accesses, bytes copied and allocation sites, not type names.
  - A named struct that still wraps word arrays fails the check. Inspect the actual storage and collector, including any staging buffers.
  - The allowed JSON tape and MCP packet state their use and their boundary.
  - An open gap row is not a pass.
- **Measure the complete operation.** The hand lane must build the same result. A checksum alone does not count. Cost moved outside the adapter must still show up.
- **Oracle semantics.** Where a hand lane diverges, compare the observable results and errors of TS, hand Rust and Pruv on that counterexample. Each intended TS fix cites the spec for its expected value. Applicable compiler/backend pairs, existing fixtures, rejection of bad external input and effect order are linked from the done table.
- **Measurement protocol.**
  - Fixed per piece: M/L inputs, build flags, the measured span and the repeat count.
  - Peak RSS is taken from a fresh process. Language-level allocation requests are reported separately from system `malloc` calls, since the LLVM cache makes them differ.
  - Where hand Rust allocates 0 times, the comparison uses absolute counts.
  - A paired result whose uncertainty crosses 1.0 is "undecided", not pass.
  - Fixed RSS cost is reported separately from the proportional part, as in AGENTS.md perf rule 3.
- e251 (2026-12-12): LANG-51, P1-MEM, P2-WIRE merged.
