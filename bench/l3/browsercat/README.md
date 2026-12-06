# L3 browser catalog

The output oracle is Lair's `src/desktop/browser/import/catalog.ts` at commit
`8bd72631`. The Node judge checks that each embedded span occurs exactly once at
the stated lines and executes the spans with Node's `posix` and `win32` path
implementations. It compares complete root texts and the ordered records
reconstructed from host ids and labels, brand codes, secret application codes,
account presence, and KWallet codes.

| Lair lines | Pieces | Port |
| --- | --- | --- |
| 20–29 | MAC | Directory, account presence |
| 31–41 | WIN | Directory, base selection |
| 43–54 | BRANDS | Brand codes and ordered, deduplicated secret application codes |
| 56–72 | LINUX | Directory, base selection, brand |
| 74–88 | nonEmpty, linuxConfigHome, winLocal, winRoaming | Empty-value handling and base paths |
| 91–117 | chromiumCandidates | Ordered roots and candidate count |
| 120–133 | firefoxRoots | Ordered roots and Firefox count |

Platform codes are `0` darwin, `1` linux, and `2` win32. Other codes return empty
roots and zero counts. The environment strings are ordinary parameters. An
empty value selects the joined default. Invalid brand and app indexes produce
`-1` for lookups and zero for the secret application count. Invalid Mac account
indexes return false.

The port omits platform and environment reads, disk checks, record construction,
and constant id, label, Keychain and KWallet text. The host supplies that text
by index. Linux brand codes are chrome, edge, brave, vivaldi, opera, chromium,
whale, numbered from zero. Secret application codes are chrome, edge,
microsoft-edge, brave, vivaldi, opera, chromium, whale, numbered from zero.

## Copied path functions

The following callees are unchanged from `bench/l3/enginepath/root.pruv` and
`bench/l3/enginepath/hand/enginepath.rs`:

`is_sep`, `seg_end`, `is_dotdot`, `norm_spans`, `push_spans`, `normalize`,
`is_letter`, `up`, `reserved_span`, `reserved_last`, `win_spans`,
`win_push_spans`, `win_tail`, `win_normalize`, `bs_end`, `win_join_rest`,
`win_join`, `add_part`, and `join_end`.

## Known differences

Entry contracts limit each string to 900,000 UTF-8 bytes so intermediate paths
fit the copied joins' length bounds. The reserved-device check uses ASCII
uppercase and preserves the explicit superscript digits. The port accepts
UTF-8 strings, so JavaScript strings containing unpaired UTF-16 surrogates are
outside its input domain. The compiler supports the vector length
postcondition but rejects reading an owned string element of the result in a
contract (`type/foreign_owned_type`, the LG-14 family). The entry contracts
alone therefore do not rule out a result of N empty strings. That is covered by
the `assert` before every push, the loop invariants and the Node judge.

## Running

```sh
python3 bench/l3/browsercat/run.py --lair-copy bench/l3/browsercat/lair_copy
```

The Lair copy is not committed. Before running, place
`src/desktop/browser/import/catalog.ts` from Lair `8bd72631` at the same
relative path under `lair_copy/`.

The driver looks for the prebuilt Rust compiler through the shared L3 helper.
Set `PRUVC_RS` to override the compiler path. Node with TypeScript stripping,
rustc, and an LLVM-compatible clang are needed for both backends. Generated files
are placed in `work/`. Use `--only cases`, `--only mutants`, or `--only perf` to
select a run. `--seed` and `--random` control generated paths. `--rounds` and
`--cells` control timing. By default the cells use one call (M) and 1,000 calls
(L) with varied homes for Linux Chromium, Windows Chromium, and Linux Firefox.
Hand and Pruv run in alternating order across rounds. Output lists median
nanoseconds, allocation operations including reallocations, and Pruv/hand ratios.
Use `--structure-only` to compare function names and order without compiling.

## Results

Measured on PC Linux against Lair `8bd72631`. Performance figures are a smoke
run only, with no gate; the real measurement is owed to REMEAS-n.

- Structure: 37/37 functions, 0 differences. The seven Lair spans match.
- Cases: 7,298, with 0 unexplained differences on rs/rust and rs/llvm.
- Mutants: 12, none surviving (3 caught by output differences, 9 rejected by
  `ensures`).

Smoke, PC Linux, Pruv/hand ratios (M = 1 call, L = 1,000 calls):

| Cell | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
| --- | --- | --- | --- | --- |
| chromium_linux | 1.013 | 1.003 | 1.166 | 1.038 |
| chromium_win32 | 1.023 | 0.935 | 1.203 | 1.135 |
| firefox_linux | 1.103 | 1.079 | 1.170 | 1.117 |

No cell reaches 1.5x. Cells above 1.0x are smoke only, owed to REMEAS-n.
Allocation counts match only for chromium_linux on rs/rust; Pruv allocates more
in the other cells (win32 L on rs/llvm: 164,731 against 139,464). The cause was
not isolated.
