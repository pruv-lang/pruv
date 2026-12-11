# AGG completion tail

`completion_tail` judges exactly the text passed to `COMPLETION_TAIL.test` by Lair's editor. `line_breaks` reproduces the observable count returned by `GhostWidget.lineBreaks`. Each entry takes its own borrowed valid UTF-8 string. Cursor and document handling, asynchronous requests, newline normalization, editor decorations, the DOM and isolated UTF-16 surrogates are outside the benchmark.

The oracle reads the complete TypeScript file at Lair commit `fc77541762ba81e87b48a98e6652b2d1523e753c`, `src/renderer/code-view/index.ts`. Both source modes verify the raw blob SHA-256 `c6bf0f1a72e9d558248e9b4a08afd6419e0a2ce48362da3f53f8a1dafe9a385d` before extracting the regex at line 397 and getter at line 402. The getter is invoked with a text-only receiver.

## Run

Use the release compiler from the checkout, or set `PRUVC_RS` to the existing release binary. The runner compiles the hand and Pruv host entries with optimized Rust and links LLVM via `tests/llvm_lto.py` using ThinLTO or the matched `pruvc-ir-tool` object fallback.

```sh
python3 bench/l3/completiontail/run.py --oracle-only
python3 bench/l3/completiontail/run.py --lair-copy /path/to/pinned/index.ts
```

The first command defaults to the Git source in `~/Projects/lair`, configurable via `LAIR_REPO`. Omitting `--oracle-only` runs all lanes from that Git source. The second command also accepts a Lair source root containing the pinned path. Use `--artifacts /path/to/new-directory` to retain generated Rust, LLVM, bindings and logs. The PC gate command from the staging checkout is:

```sh
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- \
  'python3 bench/l3/completiontail/run.py --lair-copy lmapaggagh-briefs/completion-oracle.ts'
```

The default corpus is 88 fixed witnesses and 20,000 generated strings with xorshift32 seed `0xc0a66115`. The runner compares both complete outputs from JavaScript, hand Rust and each proof-checked Pruv backend for each string. Fixed cases cover all 25 ECMAScript whitespace scalars, all eight punctuation marks, neighboring disallowed scalars and newline distinctions. Generated families vary all-allowed text, the position of the first disallowed scalar, line-break density, arbitrary scalars, ASCII and mixed text. The runner prints the outcome and first differing witness for the four named mutants. It uses verified output when a mutant proves and a separate `--no-verify` mutant-only build when proof rejects, so oracle survival is checked independently. Baselines always require verification.

## Source and emitted structure

| Function | Shared structure | Difference |
| --- | --- | --- |
| `tail_width` | Read-only borrowed bytes, `usize` offset and width, `u8` byte values. Load the first byte, check ASCII, guard and load the second, check NBSP, then guard and load the third. Return the width of an allowed scalar or zero. The five three-byte groups appear in the same source order. | Hand Rust uses inclusive range and or-patterns. Pruv uses comparison chains. Verified Pruv removes the byte-index checks, while safe Rust indexing leaves their optimization to rustc. |
| `completion_tail` | Borrow a byte view of `&str` using `str_bytes` / `.as_bytes()`. Reuse one `usize` cursor, return false at the first rejected scalar, otherwise advance by its encoded width. Return true at the end. No copying or allocation. | Default Rust and typed LLVM host entries check the length before entering the scan. |
| `line_breaks` | Borrow the same byte view and visit every byte in order. Increment a `usize` count only on LF. No copying or allocation. | Both default host entries check the length. Verified Pruv elides byte-index checks. |

`tail_width` classifies the same whitespace set as `bench/l3/claude/text.pruv`. It uses a byte view and native positions with explicit early exits for this scan. R-6b-6 specifies the borrowed view and its byte correspondence. The verified Rust emits a `&[u8]` helper with `usize` positions and uses `as_bytes()` in both entry bodies. LLVM retains a read-only pointer/length pair, byte loads and fixed-size stack locals. The typed LLVM host binding uses the host's already valid `&str` and does not perform the raw ABI's additional UTF-8 scan. No success-path allocations occur in the generated bodies or typed wrappers.

The public predicate proves empty acceptance, acceptance when all bytes are permitted ASCII, and that acceptance excludes every disallowed ASCII byte. The pinned oracle checks the full predicate, including its non-ASCII branches. The public getter proves the exact LF count over the whole byte range, including zero for empty text and one for a single LF. Neither entry declares a caller precondition.

### Remaining structural differences

R-6u-8 specifies scalar literal match arms. R-6u-10 specifies or-patterns. The inclusive range below, used in the hand classification of U+0009 through U+000D and U+2000 through U+200A, is rejected by the current Pruv parser with `parse/syntax` at `..` and affects the predicate on both Pruv lanes.

```pruv
pub fn tab_to_cr(b: u8) -> bool {
  return match b { 9..=13 => true, _ => false };
}
```

SPEC §7, **Length bound at host boundaries**, requires the 2^40-byte guard for ordinary public entries taking `str`. The Rust entry emits the comparison before the private body. The LLVM typed host symbol emits the same guard before entering its scan. This affects both public entries on both release lanes, including the empty case. Valid judged inputs take the guard's passing branch. A minimal emitted-code witness is:

```pruv
pub fn empty(s: str) -> bool {
  return len(s) == 0;
}
```

The five optional perf cells cover long valid tails, early and late rejection, dense LF and LF-free text. The timing mode prepares identical decoded input outside measurement, consumes both output values in full on their respective cells, alternates hand and Pruv ordering across at least five runs, and records elapsed time, allocation count, additional peak heap and max RSS. The ordinary public wrappers and pattern lowering differ from the hand structure, so this bundle does not report performance measurements.
