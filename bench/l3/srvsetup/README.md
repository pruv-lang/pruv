# LMAP-UA — server install verdicts and remote settings normalisation (Lair `server/install.ts`, `server/settings.ts`)

Lair commit `5144fa1c7`. From `src/server/install.ts`: `defaultInstallPrefix`, `defaultBinDir`, `absoluteFlag`, the verdict order of
`cmdInstall` (root user, build info, `FOLDER_PART`, package manifest / layout, the current link, in-place and existing version
folder, the copy, the current link, the bin link) and the `onPath` test. From `src/server/settings.ts`: `validPort`,
`defaultSettings`, `normalizeFields` (field defaults and the `addresses` filter), the two host id checks of `parseSettingsFile`
(`HOST_ID` shape, file id differs) and `defaultHostName`. Copied unchanged, with their private functions: the JS `trim()` tables
and `width` (`bench/l3/phonetext`, via `bench/l3/updcheck`), `is_sep` … `resolve_abs` (`bench/l3/relocrows`, via `updcheck`),
`is_absolute` (`updcheck`), `folder_part` (`bench/l3/updflow`; update.ts has the same regex). `absoluteFlag` is install.ts's own
function, so it is ported here and judged against install.ts, not against `updcheck`'s update.ts copy.

## Entries (`hand/srvsetup.rs`, `root.pruv`, same functions in the same order)

| Entry | Lair | Result |
|---|---|---|
| `absolute_flag(Flag, fallback)` | `absoluteFlag` | `FlagOut { Given(path), Bad }` |
| `default_prefix(xdg, home)` / `default_bin_dir(home)` | `defaultInstallPrefix` / `defaultBinDir` | `String` |
| `on_path(path_env, sep, bin_dir)` | the `onPath` line | `bool` |
| `install_plan(&InstIn)` | `cmdInstall` verdict order | `InstPlan { bad, copy_tree, link_current, link_bin, action }` |
| `valid_port(JVal, fallback)` | `validPort` | `u32` |
| `default_fields(host_name)` / `normalize_fields(&RawIn, host_name)` | `defaultSettings` / `normalizeFields` | `Fields` |
| `kept_addresses(is_array, &[JRow])` | `Array.isArray(..) ? ..filter(string) : []` | `Kept { rows }` (kept row indices) |
| `host_id_check(host_id, file_host_id)` | `HOST_ID.test` and the file id check | `Option<HostBad>` |
| `default_host_name(host)` | `defaultHostName` | `String` |

Not ported (host): `process.getuid` / `env` / `pid`, `homedir`, `hostname`, every `fs` call, `readBuildInfo` / `readCurrentTarget`
/ `describeInstall`, the async `verifyPackageManifest` / `verifyRequiredLayout`, the copy and the `JSON.stringify` output,
`numberWebOrigins`, `parseSettingsFile` file and JSON handling, `web`, every Korean text. Hand and Pruv read UTF-8 text as bytes
(`u8`, positions `usize`, never widened to `i64`: LMAPHE-S1).

How the host calls `install_plan`: Lair verifies lazily (a package check after each earlier verdict passed). The host fills `InstIn`
in two steps: flags and build info first, then the verify results it needs. A verify flag the host has not evaluated is passed `true`;
`install_plan` never reads it after an earlier verdict has refused. `prefix` is the resolved `--prefix` (the `Given` text of
`absolute_flag`), `cur` is `Target(folder)` only for a non-empty `readCurrentTarget` (an empty one is `NoTarget`, as in Lair).
`copy_tree` / `link_current` / `link_bin` say what Lair has done before it refuses: they stay set when the bin link is the refusal.

## Known differences

* KD-1 — a relative or empty `homedir()`: TS joins it as a relative path, the port (and the spec variant) treat it as `/`.
* KD-4 — a path over 1,000,000 bytes (`usable`) counts as not absolute: `absolute_flag` refuses it, `default_prefix` falls back to
  the home path, `on_path` skips the item. Lair resolves any length.
* `Number(value)` is the host's: a port field is `JVal::Int(n)` when `Number(value)` is an integer with |n| ≤ 2^53, `Other`
  otherwise (a larger integer is outside 1024..65535 either way). `typeof` of the other fields is `Bool` / `Text` / `Other`.
* `host_id_check` compares ASCII-folded text; JS `toLowerCase` of a non-ASCII id can never give hex text, so the verdict is the same.

The judge runs each case through the exact install.ts / settings.ts lines (fake fs and package checks around them) and a spec
variant for KD-1 / KD-4. A difference is a KD only if the case is flagged for it; anything else is UNEXPLAINED and fails the run.
The judge runs as linux with cwd `/`.

## Gaps this shape hits (not worked around)

* `Vec<JVal>` as a parameter is rejected: `JRow { v: JVal }` wrapper (GAPFIX7-B).
* One payload-enum kind per record (LMAPPLAN99-G1): `RawIn` holds eight `JVal`s, `InstIn` holds `Cur` and `Bin` (both `String`
  payloads), accepted on both back ends.
* An `Option<Vec<usize>>` / bare `Vec<usize>` result is rejected: `Kept { rows }`.
* Tiny rs/llvm cells carry the call and allocation cost of LMAPJE-P1 / LMAPTW-P7.

## Run

From this folder in the full Pruv worktree; `PRUVC_RS`, `RUSTC`, `CLANG`, `LAIR_REPO` override. Without the Lair repo pass
`--lair-copy DIR` (`DIR/src/server/{install.ts,settings.ts}` at the pin; the copy is never committed). `run.py` slices the blocks
out of both files, checks their sha256 and wraps each in a function with fake deps.

```sh
python3 run.py [--only cases|mutants|structure|perf] [--lair-copy DIR] [--rounds 9] [--random 1500] [--seed 1]
```

Smoke cells: `install_plan` for a new install, a finished install and a root refusal, `on_path` M (200 PATH items),
`default_prefix`, `absolute_flag`, `normalize_fields` tiny, `kept_addresses` M (2000 rows), `host_id_check`, `default_host_name`;
allocation count and peak heap come from a counting allocator in `harness.rs`.
