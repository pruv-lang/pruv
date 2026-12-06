# Remote address and OIDC judgements

## Pinned source

Lair `330f069f`, `src/desktop/remote-host.ts`. The judge verifies `lair-lines.ts` against this source before executing the excerpts in a Node VM.

| Lines | Piece |
| --- | --- |
| 125, 127–128 | Address limit, loopback set, domain pattern |
| 161–164, 167–170 | `validPort`, `appOwnPorts` |
| 399–407 | `loadAddresses` keep, cap, and log prefix |
| 888–895 | `oidcIssuerProblem` |
| 935–945 | `setOidc` validation through the domain format check |

## Step 0

| Lair operation | Port boundary |
| --- | --- |
| `new URL(...)` | Host passes parse status, protocol code, search/hash/username/password flags, and hostname. |
| `Set.has` | Compare the three fixed loopback strings directly, byte by byte. |
| `DOMAIN_PATTERN.test` | One byte loop tracks label length, previous byte, and dot count. A matching string is ASCII, so its UTF-16 and byte lengths agree. |
| UTF-16 `.length` and `.slice(0, 200)` | Count units from UTF-8 once. Log slicing returns a UTF-8 byte offset (KD-PW-1). |
| `throw new Error(t(...))` | Return numeric codes. The host owns error construction and translation. |
| `typeof` and `Array.isArray` | The host tests shape and passes flags or the resulting normalized inputs. |
| `Number(value)` and `Number.isInteger` | The host passes an integer flag and an i64. Fractions, NaN, and infinities set the flag to false. Integers outside i64 saturate and still fail the port range checks. |
| Unicode `.trim()` and `.toLowerCase()` | The host normalizes the text (KD-PW-2). |
| `[...new Set(...)]` and `.filter(Boolean)` | The host removes empty domains and deduplicates normalized values. |
| `app.commandLine` and `app.isPackaged` | Host-supplied parameters. |
| `channelOrigin` and logging | The host passes the origin result as a flag and uses the returned prefix length when logging. |

hand Rust walks bytes as u8 / usize, never widened to i64 (LMAPHE-S1). Pruv uses the same byte and index types.

## Entries

All entries are public and return i64. Rust takes `&str` where Pruv takes `str`.

| Entry | Result |
| --- | --- |
| `max_addresses()` | 8 |
| `address_keep(is_string: bool, origin_ok: bool)` | 1 when both flags hold, otherwise 0 |
| `kept_count(kept: i64)` | Minimum of kept and 8 |
| `log_cut_len(text: str)` | UTF-8 prefix byte length for a 200 UTF-16-unit limit |
| `valid_port(is_integer: bool, port: i64, fallback: i64)` | Integral port in 1024–65535, otherwise fallback |
| `app_own_port(is_integer: bool, value: i64)` | Integral port in 1–65535, otherwise 0 for the empty list |
| `loopback_host(host: str)` | 1 for `127.0.0.1`, `localhost`, or `[::1]`, otherwise 0 |
| `domain_ok(item: str)` | 1 for an ASCII domain of at most 253 bytes with at least two labels of 1–63 bytes and alphanumeric label edges, otherwise 0 |
| `oidc_issuer_code(parse_ok: bool, issuer_units: i64, has_search: bool, has_hash: bool, has_username: bool, has_password: bool, protocol: i64, packaged: bool, hostname: str)` | Issuer code below. Protocol 0 is other, 1 is HTTPS, and 2 is HTTP. |
| `issuer_units(text: str)` | UTF-16 length saturated at 501 |
| `text_units_capped(text: str, cap: i64)` | Minimum of UTF-16 length and cap + 1 |
| `oidc_text_code(client_units: i64, label_units: i64, domain_count: i64)` | Text code below |

| Code | Issuer | Text and domains |
| --- | --- | --- |
| 0 | HTTPS, or HTTP on a loopback hostname in an unpackaged app | Accepted |
| 1 | `issuerCheck` on parse failure, more than 500 units, or search, hash, username, or password present | `clientIdLength` outside 1–200 units |
| 2 | `issuerHttps` for remaining protocols or disallowed HTTP | `labelLength` outside 1–40 units |
| 3 | — | `domainsMax` over 20 normalized distinct domains |
| 4 | — | Host `domainFormat` when `domain_ok` returns 0 |

Validation follows the source order. The host invokes `domain_ok` after the text and count checks.

## Known differences

- **KD-PW-1**. If the 200th UTF-16 unit is the high surrogate of a pair, the port ends the prefix before that character. The judge asserts that the next original unit is its low surrogate and drops the trailing high surrogate from the pinned JS output.
- **KD-PW-2**. The host owns Unicode trimming and lowercasing. The port compares the supplied URL hostname literally and validates domains after host normalization.

## How to run

From the repository root, with a Node version supporting `node:module.stripTypeScriptTypes` and a Rust toolchain:

```sh
python3 bench/l3/remoteaddr/run.py --lair-copy bench/l3/remoteaddr/_lair --hand-only
python3 bench/l3/remoteaddr/run.py --pruvc /path/to/pruvc --backend both --only cases
python3 bench/l3/remoteaddr/run.py --pruvc /path/to/pruvc --backend both --only mutants
python3 bench/l3/remoteaddr/run.py --pruvc /path/to/pruvc --backend both --only perf --rounds 5
```

Omit `--only` for all checks. The default compiler is the repository's release `pruvc-rs` binary, with `PRUVC_RS` as an override. LLVM linking uses Clang (`PRUV_CLANG` optionally overrides it). The mutation gate requires at least 8 of the 13 mutations to be rejected by verification or detected by the judge on each backend. The smoke timings alternate hand and Pruv order per round and compare checksums for generated 253-byte hosts and one million generated short hosts.

## Off-gate

- Hand Rust passed all 24,927 cases with zero unexplained differences.
- The judge detected all 13 equivalent mutations applied to hand Rust. Both performance cells completed with matching checksums when hand Rust ran on both sides of the harness.
- This copy has no `pruvc` binary. Pruv verification, rs/rust and rs/llvm comparisons, Pruv mutation results, and comparative smoke timings are pending. All entries remain in the gate.
