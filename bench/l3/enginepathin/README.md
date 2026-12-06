# Engine path probe (LMAP-MK)

Pure parts of Lair at commit `b7af0679`. The JavaScript judge asserts source lines against the pinned copy before stripping TypeScript types.

| Piece | Pins and result |
| --- | --- |
| `version_span` | `src/backend/engine-path-probe.ts:186`. First regex match as `found start end` in UTF-8 bytes. No match yields `0 0 0`. |
| `version_cmp`, `version_too_old` | `src/backend/engine-latest.ts:43–68` and `engine-path-probe.ts:191`. Comparison returns `-1`, `0`, `1`, or `2` for unreadable input. An empty minimum disables the age check. |
| `name_mark_ok`, `folder_warn` | `engine-path-probe.ts:36–41,47`. Engine codes 1–4 are Codex, Claude, Grok, and Kiro. Other codes require no mark. |
| `probe_verdict` | `engine-path-probe.ts:186–193`. Codes 0–3 mean OK, OK with a folder warning, wrong program, and too old. |
| `path_text` | `engine-path-probe.ts:200–222`. The Korean `.text` for reasons 0–11 in switch order. |

`root.pruv` and `hand/enginepathin.rs` contain the port and its hand-written Rust counterpart.
`judge.mjs` generates pinned edge and seeded random cases. `harness.rs` reads one case per stdin line and emits one result per line. Text uses hex-encoded UTF-8 with `-` for empty text. Boolean values use `0` and `1`.
`run.py` compares all hand and Pruv functions structurally, then compares outputs from hand Rust, Pruv Rust, and Pruv LLVM against the judge. Six hand mutants exercise the word boundary, mark case, Cellar prefix, prerelease, unreadable comparison, and reason 5 interpolation.

The judge isolates the pinned snippets from their host imports, passes the minimum as a case input, and stubs `wire` to return `{}`. The host owns `execFile`, `realpath`, and `stat`. Probe input is the already-sliced output text plus the exit status. Cases compare the Korean text field.

## Known differences inherited from enginever

| Row | Lair | Port and judge |
| --- | --- | --- |
| KD-1 | JavaScript Unicode trim | ASCII whitespace trim |
| KD-2 | Unbounded core digit runs parsed by JavaScript Number | Core components longer than 15 digits are unreadable. The version-span regex still matches these runs. |
| KD-3 | Numeric prerelease ordering via JavaScript Number | Exact numeric ordering. The judge uses BigInt for the numeric comparison. |

## Run

In this directory, `python3 run.py --only judge` prints the structure result and judge case count. Set `LAIR_REPO=<lair repo>` to read the pinned commit with `git show`, or pass `--lair-copy` with a directory holding the pinned `src/backend/` files.

From the repository root on PC Linux x86_64 with clang and Rust:

```sh
bash work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/enginepathin/run.py --lair-copy <dir>'
```

The runner looks for `pruvc-rs/target/release/pruvc`. Set `PRUVC_RS` to override it. When `rustc` is unavailable, the runner skips Rust execution after the structure and judge steps applicable to the requested mode.

Use `--only judge|hand|cases|mutants|perf` to select a step. The default seed is 1 and `--random 60` adds 60 random draws. A comparison draw covers both comparison and age checking.
Use `--smoke` for one timing round, or `--only perf --rounds 4` for repeated timings. The cells scan ~64 KiB with a version at the end (`version-L`), format all reasons with ~1 KiB variables (`path-M`), and compare two short versions one million times (`cmp-tiny`).
