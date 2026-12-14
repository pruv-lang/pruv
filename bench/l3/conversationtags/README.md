# Conversation tag input readers

Shadow of Lair `src/backend/inputs/conversation-tags.ts` at
`83dad069e3e24d5f852730adfaa91eec2cee399d`. The four readers in `tags.pruv`
take a borrowed, parsed JSON value. They return a typed request, `Reject`
(JS undefined), or a wire error identified by `TagName(max)` or `TagChange`.
Reader selection is external. The object's own kind and extra keys are ignored.

## Run

From this directory with Python 3.9+, Node 26, npm, Git, tar, rustc, clang 22
and a built pruvc, run

```sh
python3 run.py --lair "$HOME/Projects/lair" --pruvc "$HOME/Projects/pruv/pruvc-rs/target/release/pruvc" --check-gaps --smoke
```

Both flags are optional. Set `CLANG` for a different compiler path. The runner
archives seven paths under ignored `work/`, gets Valibot 1.5.0 via npm pack
(prefer local cache, scripts disabled), checks the lockfile SHA-512, then runs
the archived readers and color normalizer with Node's type stripper. It loads
the original identifier, control expression, fits, idSchema, wire and WireError
declarations in isolation. Both errors supply explicit messages. No store,
account, network service or app startup is part of the test.

The verified `--emit rs --also-llvm` build uses one Rust harness with each
of hand Rust, generated Rust and LLVM bindings. Each JSON result or literal
undefined is compared by SHA-256 per case and by exact bytes for the full stream.
Expected SHA-256 including LF after each of 10,504 cases is
`93786390799de5be950e71d7312fe71ffbe9d728bced9dda8d31fd8d443ece23`.

| Reader | Cases | Accepted | Undefined | tagName | tagChange |
| --- | ---: | ---: | ---: | ---: | ---: |
| create-tag | 4,616 | 546 | 3,696 | 374 | 0 |
| update-tag | 4,616 | 549 | 3,692 | 374 | 1 |
| delete-tag | 396 | 109 | 287 | 0 | 0 |
| set-session-tag | 876 | 214 | 662 | 0 | 0 |
| Total | 10,504 | 1,418 | 8,337 | 748 | 1 |

Fixtures cover field presence and type combinations, unrelated nested keys,
the original 12-color requests at `b1682e8ca`, all 16 presets, mixed-case hex,
short hex, every ASCII byte in each color position, and edits at all 36 ID
positions. IDs follow 8-4-4-4-12 ASCII hex with no version or variant check.
Names include Korean, emoji, 22–26 UTF-16 units, long values, all JS trim
characters, all C0 and C1 controls, DEL and the two line separators. Shape
rejection precedes name errors. Controls are tested before trimming. Missing
and null names have distinct update variants. Missing tagId rejects a session
assignment while explicit null clears it.

## Boundary

Input strings are Unicode scalar UTF-8 within Pruv's length limit. Isolated
surrogates are outside this interface. There are no custom trusted functions.
The product uses recursive Json, including f64, arrays and ordered object
fields. Field values are boxed recursive children. Reverse search preserves
last-key semantics. The readers only borrow these trees.

Root Rust host entries cannot receive recursive Json directly
(SHADOW-TAGS1-G1). The readers are public Pruv module functions. Test-only
`root.pruv` and the hand harness rebuild identical trees from preorder fixture
rows, including every key, value and number bit pattern, before dispatch.
No decisions are made by this transport. The Rust serializer maps typed
variants to their wire keys and preserves every output field.
`--check-gaps` replays both diagnostic variants in `gaps/` on rs and ll.
The f64 message occurs on the recursive input with a numeric variant.
Removing that variant still fails with entry_signature.

## Shape and smoke, loaded

Four types and 15 functions match. The driver checks normalized declarations,
signatures, loops, calls and allocation counts before measurement. The table
records manual ownership and allocation review. Each row has zero differences.
The whitespace functions follow the paired implementation in ../lairlink.

| Function | Pruv / Rust line | Borrow, loop and allocation sites |
| --- | --- | --- |
| space_at | 18 / 31 | Borrow text, inspect up to three bytes, no allocation |
| space_before | 39 / 56 | Same from the end |
| trim_start | 60 / 80 | One forward while, return byte offset |
| trim_end | 75 / 91 | One reverse while, return byte offset |
| part | 91 / 102 | Checked borrowed substring |
| trim | 99 / 105 | Compose two offsets and a view |
| tag_name | 104 / 110 | Scalar loop, UTF-16 count, one accepted name copy |
| hex | 114 / 124 | Byte predicate |
| valid_id | 118 / 128 | One fixed 36-byte loop |
| normalize_color | 128 / 144 | One six-byte loop, lowercase or one preset copy |
| find | 145 / 186 | Borrow field slice and key, reverse while, optional index |
| create_tag | 159 / 197 | Borrow Json, optional session copy, move name and color |
| update_tag | 176 / 232 | Borrow Json, one ID copy, move name variant and optional color |
| delete_tag | 202 / 274 | Borrow Json, one ID copy |
| set_session_tag | 210 / 290 | Borrow Json, session copy on either success arm, tag copy on one |

On macOS arm64 with rustc 1.99.1 and clang 22.1.8, ten alternating pairs
per backend used the first full-field fixture per reader, 500 warm-up calls
and 20,000 timed calls. Each timed batch includes one fixture reconstruction
and excludes serialization. These are loaded smoke samples only. No paired
median reached the 1.5x flag threshold.

| Reader | Rust / hand | LLVM / hand |
| --- | ---: | ---: |
| create-tag | 0.853x | 1.119x |
| update-tag | 0.833x | 1.011x |
| delete-tag | 0.631x | 0.717x |
| set-session-tag | 0.734x | 0.743x |
