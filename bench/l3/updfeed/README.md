# bench/l3/updfeed (LMAP-EH): Lair signed update feed checks and the update pick

Lair source: /Users/spica4345/Projects/lair at commit **654d6c67**, file `src/desktop/update/feed.ts` (the decision
half), with the constant tables of `src/desktop/update/asset-keys.ts`, `keys.ts`, `types.ts` and
`src/shared/release-notes.ts`. The Lair repo is read only; `run.py` reads the files with `git show`.

## Pieces
| Lair (src/desktop/update/feed.ts) | Port (hand/updfeed.rs = root.pruv) |
|---|---|
| `allowedUrl` (line 14) | `allowed_url(protocol, has_user, has_pass, host)`: the host parses the URL (LMAPBE-G1) and passes a protocol code (1 `https:`, 2 `http:`, 0 other / unparsable), two flags and the `hostname` |
| `checkAsset` (66) | `asset_code(..)` 0 ok, 1..7 = assetShape, assetUrl, assetSha, assetSize, assetBuild, assetBundleId, assetExecutable; `sha_ok` is the `/^[0-9a-f]{64}$/` byte loop |
| `checkInfo` (78) | `info_code(..)` 0 ok, 11..17 = feedFormat, feedChannel, feedRelease, feedFields, feedStoreVersion, feedNoAssets, feedServerAssets; a failing asset is `100 * (key + 1) + asset code` in key order |
| `changeText` (103) / `checkChanges` (108) | `change_text_ok(text)` 1..300 UTF-16 units (`units`), `changes_ok(version_same, kinds, ko, en)` (false = `undefined`) |
| `parseSignedFeed` (121), decision half | `feed_code(json_ok, outer_ok, key_id, sig_good, payload_ok)` 1..5 = feedUnreadable, feedOuter, feedKeyUnknown, feedSignature, feedPayload; `key_known` is the `UPDATE_PUBLIC_KEYS` own-key test |
| `platformKey` (141), `linkKey` (150), `serverAssetKey` (164) | `platform_key` / `link_key` / `server_asset_key(platform, arch)`: platform 0 darwin, 1 win32, 2 linux, -1 other; arch 0 arm64, 1 x64, -1 other; key codes 0..8, -1 = `null` |
| `pickUpdate` (157), `pickServerUpdate` (172) | `pick_update(channel, has_asset, current_known, current, release)` (one decision for both; `is_update_channel`) |

- Constant tables are fns, cited in comments, not pieces: `desktop_key_count` 4, `link_key_count` 2,
  `server_key_count` 3, `note_kind_count` 4, `changes_max_items` 30, `changes_max_text` 300.
- Key codes: 0 darwin-arm64, 1 win32-x64, 2 linux-x64, 3 linux-arm64, 4 linux-x64-deb, 5 linux-arm64-deb,
  6 server-linux-x64, 7 server-linux-arm64, 8 server-darwin-arm64. Kind codes: 0 notice, 1 new, 2 improved, 3 fixed.
- Not ported (host): `fetch`, `createPublicKey` / `verify`, `JSON.parse`, `t()`, the object spreads that build
  `UpdateAsset` / `UpdateInfo`. The host passes `Number.isSafeInteger` as a flag plus an i64, and `current.release` as
  its floor (NaN / +Infinity as i64::MAX, -Infinity as i64::MIN), so there is no f64 here (LMAPBT-G1 / LG-26 not hit).
  A non-string text is passed as `""`.

## Known differences (spec judge `judge.mjs --spec`)
- **KD-1 (accident):** a lone surrogate in a text. The host's `str` holds U+FFFD for it. The UTF-16 unit count does
  not change, so no generated case differs (TS and spec judge agree on all of them).

## How to run
```
python3 bench/l3/updfeed/run.py --only cases       # Node judge vs hand and Pruv on rs/rust and rs/llvm
python3 bench/l3/updfeed/run.py --only mutants     # 21 string mutants of root.pruv (--mutant NAME for some)
python3 bench/l3/updfeed/run.py --only structure   # fn names / order and loops, ifs, returns per fn vs hand
python3 bench/l3/updfeed/run.py --only perf        # smoke: asset_code L, changes_ok M / L (30 items), pick_update L
```
- `--lair-copy DIR` is for lanes without the Lair repo. DIR must hold the five files at 654d6c67 under `src/`.
- On the PC Linux lane: `work/gate/linuxrun.sh -- 'python3 bench/l3/updfeed/run.py --only cases --lair-copy <copy>'`
  (exit 90-93 = no lane, run on the Mac). Perf runs on the Mac.
- `--seed` defaults to 1, `--random` to 800 random cases per piece on top of the boundary lists, `--rounds` to 7.
- Output goes to `work/`, which is ignored.
- `judge.mjs` runs the exact lines cut from the copies (LMAP-O form): 20 pieces, 116 lines; `run.py` checks that each
  cut is a run of lines of a copy. Types are stripped with `stripTypeScriptTypes`. The glue lines are not Lair code:
  `t` returns the message key's last part (plus `:name`), `createPublicKey` / `verify` come from node:crypto, and
  `checkAsset` / `checkChanges` are exported.
- Signed feeds use a fixed test Ed25519 key (`judge.mjs --sign`) given to `parseSignedFeed` as `preview-1`. The host
  facts (URL parse, signature check) come from `judge.mjs --host`.

## Results (2026-12-05)
- Cases (PC Linux lane): 4,091 cases (U 838, A 806, C 800, P 800, F 800, K 35, I 12), 0 unexplained differences on
  rs/rust and rs/llvm. TS and spec judge differ on 0 cases.
- Mutants: 21/21 killed (11 rejected by the contracts, 10 detected by the cases).
- Structure diff vs hand: 0 (21 fns).
- Perf (smoke, loaded Mac, load ~29, median of 7 rounds, ratio = Pruv / hand):

| cell | rs/rust | rs/llvm |
|---|---|---|
| asset_code L 100,000 | 1.69 | 4.25 |
| changes_ok M 1,000 (30 items) | 0.67 | 1.00 |
| changes_ok L 100,000 (30 items) | 1.13 | 0.87 |
| pick_update L 100,000 | 1.04 | 1.18 |

- asset_code is at least 1.5x hand on both back ends, filed as **LMAPEH-P1**. On rs/rust the emitted `sha_ok` loop is
  the hand loop with an i64 counter and `get_unchecked` (hand: a usize counter on a `[u8]` of known length 64), so the
  hand loop has more room for the optimizer. On rs/llvm the Pruv fn is a call into a separate object and is not inlined
  into the harness loop, while hand is; same family as LMAPBZ-P1. Cause not confirmed by a profile (smoke only). The
  other cells are smoke only, counted in REMEAS-n.

## Gaps cited
- **LMAPBE-G1:** no URL library; the host parses the URL.
- **LMAPBT-G1 / LG-26:** not hit (no f64).
- **LMAPBZ-C1:** `string_eq` is not usable in contracts, so `allowed_url`, `key_known` and `is_update_channel` pin
  lengths and flags, not the literal match (the cases and mutants cover the literal).
- A fn with a `str` param cannot be called in a contract: `asset_code` inlines the `sha_ok` forall in its ensures.
- **LMAPDK-C1:** `Vec<String>` elements are not readable in contracts, so `changes_ok` pins the count bound and kinds,
  not the text lengths.
- **LMAPBZ-P1 / LMAPEH-P1:** rs/llvm perf of string loops.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | asset_code_L | 0.970 (0.920-0.980) | at or under hand |
| rs/rust | changes_ok_M | 1.000 (1.000-1.040) | noise band (under median) |
| rs/rust | changes_ok_L | 1.000 (1.000-1.010) | noise band (under median) |
| rs/rust | pick_update_L | 1.030 (1.030-1.150) | over hand in every run |
| rs/llvm | asset_code_L | 0.890 (0.850-0.900) | at or under hand |
| rs/llvm | changes_ok_M | 1.010 (1.000-1.040) | noise band (over median) |
| rs/llvm | changes_ok_L | 1.000 (1.000-1.020) | noise band (under median) |
| rs/llvm | pick_update_L | 1.170 (1.140-1.200) | over hand in every run |

LG-USIZE: positions usize, bytes u8
