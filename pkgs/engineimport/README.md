# engineimport 0.4.0

Pure parser for importing AI coding tool sessions: Claude, Grok, Qwen, Codex and OpenCode histories, listings,
directories, session bindings and Grok copy policy. Callers pass bytes they have already read. The
package performs no file access, process start or RPC call. Those stay in the host. Every function is
proved by pruvc with no `assume`. The Rust adapter converts UTF-8 and polls the caller’s optional cancellation callback.

License: MIT or Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`).

## Contents

| Path | Role |
| --- | --- |
| `pruv.json`, `*.pruv` | The package (`root.pruv` holds the public entries) |
| `lib/` | Pruv dependencies: text, time, claudehead, tailtext, select (all 0.1.0) |
| `../json/` | The shared JSON package (json, jstr, lex, parse, access) and the `pruv_str` adapter crate used by the generated code. The bundle holds it as `json/` |
| `native/` | Node-API layer only: `build.rs` for napi-build and the `pruv_fs` adapter crate for PruvBytes |
| `build.py` | Builds the core crate (host or wasm32) or a Node-API addon from this directory |
| `bundle.py` | Packs the bundle and checks that an unpacked copy builds |

## Public entries

| Entry | Use |
| --- | --- |
| `effective_limits(asked) -> Effective` | `{applied, rejected}`. `rejected` names the first limit outside its range, `""` if all are accepted |
| `ranges(engine, size, lim) -> Ranges` | Bytes to read: `{prefix, suffix}` of a file of `size` bytes |
| `inspect(engine, b, meta, activity, live_pid, folder, thread, path, mtime, now, size, lim) -> Import` | Listing and history of one session. Claude, Grok and Qwen read the window and the listing edges. OpenCode takes the export. More than 32 MiB gives no turns and `omitted`. Codex takes the whole RPC document |
| `codex_start(head, folder, thread, lim)`, `codex_more(s)`, `codex_page(s, page)`, `codex_finish(s)` | Codex read one page at a time, newest first, with the same result as `inspect` |
| `codex_start_fields(cwd, name, model, folder, thread, lim) -> CodexState` | Use in place of `codex_start` only after a successful `thread/read` with a string `cwd` and no listing. Pass the original strings for `cwd`, `name` and `model` (or `model.id` for an object). Use `""` for missing or non-string name or model ID. Pruv checks the thread and folder, folds the title and discards models over 200 UTF-16 units before trimming. Continue with `codex_more`, pages and `codex_finish` as usual. The list is empty. |
| `codex_borrow_pair(inout s, promptBytes, replyBytes, start, end)` | Reserve a single nonblank, unmodified prompt and answer without copying either. Pass exact UTF-8 sizes, no tools or plan. A nonnegative result is the newest-first index to fill from immutable host strings after successful finish (output is oldest first). On -1 send the turn normally, on -2 stop. End each open page with codex_decoded, even for an empty remainder. |
| `codex_decoded(inout s, fields, more)` | Pass an already decoded page as field triples. Start each turn with an empty string, start time and end time. Follow with item type, phase and text for each item. |
| `window_read(b, engine, initial, initial_model, lim) -> Record` | Claude, Grok or Qwen history over the last `lim.window` bytes of `b`, starting from the given title and model. `omitted` is set when `b` is longer than the window |
| `window_edge(b, engine, tail, lim) -> Edge` | Listing fields from the first (`tail` false) or last `lim.head` bytes of `b` (Claude, Grok or Qwen) |
| `directory(input, folder, now, lim) -> [Listing]` | Ranks session files or Grok summaries (at most 50) |
| `bindings(input, temporary_prefix)` | Engine/thread keys with their owning session |
| `policies(input, home)` | Project names, home choice and Grok copy rules |

Rust and wasm32 callers of the core crate name the result types by their module paths, such as
`engineimport::catalog::Import`, `engineimport::catalog::Listing`, `engineimport::catalog::CodexState`,
`engineimport::data::Record` and `engineimport::window::Edge`. `Limits`, `Effective` and `Ranges` are at
the crate root. The same paths are under `engineimport::pruv_paths` (such as
`engineimport::pruv_paths::catalog::Import`); a crate item of your own with a module's name wins over the
root path.

`b` of `inspect`, `window_read` and `window_edge` is the same buffer: the `prefix` bytes of `ranges` from the start
of the file followed by its `suffix` bytes from the end, or the whole file when `suffix` is 0. Pass it whole, never
the suffix alone. The suffix is max(`head`, `window`) bytes, so both readers stay inside it for any accepted limits.

Byte fields such as prompt and reply stay bytes. Titles are folded to one line of at most 120
UTF-16 units. The 200-unit listing title cut is not in the package; the host applies it.

## Limits

The host passes all eight limits on every call. They are applied as given and never clamped.
A value outside the range below is rejected. `effective_limits` names it, and each entry that takes
`lim` fails its precondition check before reading. In Node-API this is an `InvalidArg` error. In Rust
it is a panic with `pruv: requires violated`. Call `effective_limits` once with the configured
values and refuse to import when `rejected` is not empty.

| Field | Range | Meaning |
| --- | --- | --- |
| `window` | 1..16777216 | Bytes read from the end of a history file |
| `line` | 8192..16777216 | Longest parsed line. Longer lines are skipped |
| `turns` | 1..100000 | Requests kept |
| `reply` | 1..16777216 | Bytes kept per prompt and per reply |
| `total` | 1..268435456 | Prompt and reply bytes kept over all requests |
| `head` | 1..16777216 | Bytes read from the start and end of a listed file |
| `items` | 1..100000 | Plan items kept |
| `text` | 1..100000 | UTF-16 units kept per plan item |

The ranges keep the proofs bounded. For example, `window` × the tool calls counted per history record must
stay below the tool-count bound. Fixed rules that are not limits stay as they are: the OpenCode export limit (32 MiB),
40 Codex pages, 50 listings, Grok summaries and metadata (64 KiB), and the 120-unit title.

JSON is parsed by `pkgs/json`: one document may be up to 300 MiB and nests without limit, so a Codex RPC document
or page above 32 MiB and a history line with more than 128 levels are read. The parsed records take 48 bytes per
value on top of the input. A history line with more than 33,554,432 values is skipped like a line that does not parse.

## Build

Requires pruvc, Python 3 and Rust stable. The Node-API addon also needs Node.js. Commands run from
the unpacked bundle. Output goes to `out/`.

```sh
# macOS and Linux
python3 build.py --pruvc /path/to/pruvc core --wasm --offline   # out/core: host rlib and wasm32 rlib
python3 build.py --pruvc /path/to/pruvc node                    # out/engineimport.node
python3 build.py --pruvc /path/to/pruvc node --async            # out/engineimport_async.node
```

```powershell
# Windows (PowerShell, MSVC Rust toolchain)
py -3 build.py --pruvc C:\path\to\pruvc.exe core --wasm --offline
py -3 build.py --pruvc C:\path\to\pruvc.exe node
py -3 build.py --pruvc C:\path\to\pruvc.exe node --async
```

`--wasm` needs `rustup target add wasm32-unknown-unknown`. The core crate (`out/core`, crate name
`engineimport`) depends only on `json/adapter/`, so it builds with `--offline`. The Node-API builds compile
the same Pruv source with `--emit napi` and need the pinned crates `napi =3.17.0`, `napi-derive =3.8.0`
and `napi-build =2.7.0`. The async build also needs `pruv_fs` from `native/fs` and its pinned crates.
For an offline build, fetch these crates into the cargo cache or a vendor directory first. The async
build exports `inspect` and `codex_page` as Promises that accept an `AbortSignal`, and it adds
`readPruvBytes` and `copyPruvBytes`.

## Bundle

```sh
python3 bundle.py --out DIR                        # DIR/engineimport-0.4.0.tar.gz and .sha256
python3 bundle.py --out DIR --check /path/to/pruvc --node
```

`FILES.sha256` in the bundle lists every file. `tree-sha256` in the `.sha256` file is the hash of that
list. A host can pin that hash. `--check` unpacks to a temporary directory. It
builds the core for the host and for wasm32 and, with `--node`, builds both addons and loads them,
with no access to the repository.
