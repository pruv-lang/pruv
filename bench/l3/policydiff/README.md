# Policy diff benchmark (LMAP-RH)

Lair commit `5f14b25bddaef67c6d212ff7c46532099523cb84` (`5f14b25b`).
The oracle uses the pinned slices of `src/renderer/role-policy-view.ts` listed
in `source-lines.json`. The ordered role and rule tables are from
`src/shared/role-policy.ts:9,81`. The engine labels are from
`src/shared/contracts.ts:469,471`.

`hand/policydiff.rs` is the Rust baseline. It uses borrowed strings, whose
byte walks use `u8` bytes and `usize` positions, never `i64`.
`root.pruv` contains the checked account and target-text entries.
`harness.rs` implements the hex-token protocol and allocation meter.
`judge.mjs` evaluates exact, line-hashed TypeScript with host fakes.
The policy diff cell is hand-only because the compiler rejects its result
shape. See [NOTES-GAPS.md](NOTES-GAPS.md).

With Node supporting `stripTypeScriptTypes`, Rust, clang and the rs compiler:

```sh
cd bench/l3/policydiff
export PRUVC_RS=/path/to/pruvc
python3 run.py --stage-lair .staged
python3 run.py --lair-copy .staged --only cases
python3 run.py --lair-copy .staged --only mutants
python3 run.py --only perf  # Linux with GNU /usr/bin/time
```

Staging uses the supplied renderer copy and reads the shared sources from
`LAIR_REPO` (default `~/Projects/lair`). Pass an absolute stage path to use
`--lair-copy` from a different working directory. Keep staged source files
and the supplied renderer copy out of commits.
