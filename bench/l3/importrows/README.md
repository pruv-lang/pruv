# LMAP-QB importrows

Ports the browser-import cookie row decisions of Lair `15d7f777` (`chromium-read.ts`, `firefox-read.ts`) to structurally identical hand Rust and Pruv.

## Pieces

| Lair file and lines | Port entry |
| --- | --- |
| `chromium-read.ts:27-37`, `firefox-read.ts:58` | `num_of`; string and byte conversion stays on the host |
| `chromium-read.ts:21,127`, `firefox-read.ts:60-62,89-90` | `same_site_code`, `firefox_same_site` |
| `chromium-read.ts:119-129` | `chromium_cookie_url`, `chromium_has_domain` |
| `chromium-read.ts:20,130-131` | `epoch_gap`, `chromium_expiry` |
| `chromium-read.ts:110-116` | `cookie_version` |
| `firefox-read.ts:67,79-80` | `firefox_expiry` |
| `firefox-read.ts:74,78-87,103,107-108` | `firefox_row_code`, internal `attr_name` and key scan |
| `firefox-read.ts:92-102` | `firefox_url`, `firefox_path_default`, `firefox_has_domain` |

## Step 0

- `num_of(kind, v)` takes the per-field SQLite integer. Kind 0 is number, 1 is bigint, anything else returns 0. `text` and `bytes` conversion belongs to the host; a string parameter receives an empty string instead of a non-string.
- `same_site_code(raw)` maps no_restriction/lax/strict/unspecified to 0/1/2/3 (the host maps to text). `firefox_same_site(has_raw, same_site, raw)` overrides lax combined with raw 0 to unspecified when the rawSameSite column exists.
- `chromium_cookie_url(host_key, path, secure, source_scheme)` strips every leading dot and adds a leading slash to the path; it is HTTPS when secure or source_scheme is 2. `chromium_has_domain(host_key)` tests the first dot of the original host.
- `chromium_expiry(expires_us)` returns 0 for a session cookie, otherwise `expires_us.div_euclid(1_000_000) - epoch_gap()` in whole seconds. `epoch_gap()` is 11644473600.
- `cookie_version(is_text, text, number)` reads an ASCII-space-skipped, optionally signed decimal prefix of the text and stops at the first non-digit; no digits gives 0; a numeric input is returned as is.
- `firefox_expiry(expiry, version)` floors milliseconds to seconds for version 16 and later, and returns seconds unchanged before that.
- `firefox_row_code(expiry, version, now_ms, origin, partitioned_flag)` decides expired (1), userContextId container (2), partitionKey or flag 1 partitioned (3), other container keys (2), keep (0), in that order. It compares whole seconds with the floored current second, which avoids a millisecond multiplication overflow.
- Firefox attributes are read only after a leading `^`. One `?` right after it is skipped; the key before the first `=` of each `&` separated pair is read. Empty pairs are skipped, `+` becomes a space, a valid `%XX` becomes one byte, and an invalid percent sequence is read as is. The key is compared with the five names of `attr_name(i)`.
- `firefox_url(host, secure, scheme_map)` drops one leading dot and appends a slash. It is HTTPS when secure is set or only the 2 bit of scheme_map is set. `firefox_has_domain(host)` tests the first dot of the original host; `firefox_path_default(is_text, path)` is true for a non-string or an empty string.
- The version 0 of a DB read exception is passed in by the host. Promise, sink, sqlite, keyring, openDbCopy and isFile stay on the host.

Hand Rust and Pruv walk strings as `u8` bytes with `usize` indexes (LMAPHE-S1). The version parser accumulates only digit values that passed the decimal check, in an `i64`. A URL is assembled with one owned builder per call.

## Running

Run from the repository root. DIR must hold the two TypeScript files under the original relative path `src/desktop/browser/import/`; the pinned reference directory of this port works too.

```sh
python3 bench/l3/importrows/run.py --lair-copy DIR --seed 1 --random 600 --bench 3
node --disable-warning=ExperimentalWarning judge.mjs DIR 1 600
```

`run.py` builds both the Rust and the LLVM backends by default. `PRUVC_RS` selects an existing compiler; the LLVM link needs `tests/llvm_lto.py` and `pruvc/runtime.c`. `--backend`, `--only` and `--no-mutants` narrow the run.

The oracle runs the pinned Lair source lines in Node; Firefox gets an injected test DB, clock and sink. Cases are written as `{input, expected}`: integers in decimal, strings as UTF-8 hex with `-` for the empty string. The harness prints `hand|pruv` per input line.

## KD and spec boundaries

| Item | Rule |
| --- | --- |
| Chromium expiry | TS keeps the fractional part of the seconds. The port floors to whole seconds, and the oracle floors the TS value for generated cases. The rounding from converting a bigint to Number can cross a second boundary for large values, so those boundaries are outside the compared range. |
| Version parsing | TS `parseInt` follows Number precision and can give results outside `i64`. The port accumulates an exact `i64` and returns 0 on overflow. Judged cases use values both sides represent exactly. Whitespace here is ASCII only, while JS also skips some other Unicode spaces. |
| Firefox attribute key | `^user%43ontextId=x` is a container key. `^user+ContextId=x` and `^user%20ContextId=x` name a key with a space and do not match. Node `URLSearchParams` and the byte scan are compared on these inputs. |

## Smoke

| Cell | Input |
| --- | --- |
| `chromium_cookie_url-M` | host with several leading dots and a UTF-8 path |
| `firefox_row_code-M` | several plain attributes, then partitionKey and an encoded userContextId at the end |
| `same_site_code-tiny` | repeated calls at the code boundaries; see LMAPJE-P1 for small cross-object calls on rs/llvm |

Each cell prints time and max RSS. Related gaps: LG-26, LMAPHS-G1, LMAPKO-G1, LMAPIW-P1, LMAPJE-P1, LMAPJW-P1/P2.
