# Markdown draft fence

`fenced` ports lines 95–99 of `src/renderer/context-menu-surfaces.ts` at Lair `fc7754176`. The code-selection caller at line 384 supplies a language and the error-draft caller at line 516 omits it. The host supplies the original body and an empty language for the default argument. Translation, menu actions and composer writes stay in the host.

Both implementations borrow the body and language and return one owned string. They scan the body once, count the current and longest ASCII backtick runs, and use `max(3, longest + 1)` for the width. They allocate a string of exactly that width, fill it with backticks, and copy it twice into an exactly sized output buffer around the language, two LF separators and the original body. The language has no effect on width. ASCII backticks cannot appear in a UTF-8 continuation byte, so the scan preserves the oracle's run lengths for well-formed Unicode. Time is linear in the input and output byte lengths. Additional live heap consists of the temporary fence and the returned buffer.

The contract bounds the worst-case result with `3 * len(body) + len(language) + 8 <= 2^40`, in bytes. This fits the native string capacity rule in SPEC R-6g9-14 even when the body is a single run. Lone UTF-16 surrogates are outside the domain. All generated fixtures are in-domain and compared in full.

## Correctness

```sh
python3 bench/l3/draftfence/run.py --lair /path/to/lair
python3 bench/l3/draftfence/run.py --lair-copy /path/to/pinned-tree --emit-dir /path/to/new-build
```

Either oracle mode checks the same whole-file SHA-256 before extracting the five pinned lines. Node strips the type annotations and evaluates the original function. The default corpus uses 21 fixed cases and 20,000 seeded cases with seed `294240`. The fixed cases pin both default and explicit arguments, fence-width boundaries, independent runs, trailing LF, CRLF, non-BMP text, opaque language and multi-kilobyte selections. Separate seeded streams choose lengths, positions, widths and content. The oracle mutates minimum width, the width increment, the longest-run rule and preservation of the trailing LF, and fails if a mutant survives.

The driver builds proof-enabled Rust and LLVM with the release compiler and compares each native lane with the exact oracle output bytes. Use `PRUVC_RS` to select a prebuilt release compiler. Both native lanes return an owned Rust string to the harness. The LLVM binding adopts the returned buffer with `PruvText::into_string` without a copy or a UTF-8 rescan. Wire encoding and decoding stay in the benchmark harness.

## Performance

Inspect `rust/port.rs`, `llvm/port.ll` and `llvm/port.rs` in the retained build directory for the scan, the fence construction, the output allocation and the copies. Time the same artifacts only after confirming structural parity and a quiet machine.

```sh
python3 bench/l3/draftfence/run.py --lair-copy /path/to/pinned-tree --use-build /path/to/new-build --bench 9
```

Each backend alternates hand and generated runs, reversing the order on alternate pairs. The short cell uses up to 256 cases with bodies at most 256 bytes. The multi-kilobyte cell uses up to 24 cases with bodies at least 4,096 bytes. The two lanes in each cell receive identical decoded inputs. Output destruction is inside the timed loop and decoding and encoding are outside. The harness reports nanoseconds per call, allocation and reallocation events per run, peak additional live heap bytes and maximum process RSS in KiB, along with the fixture and call counts. Both backends use the Rust global allocator through the shared LLVM linking helper.
