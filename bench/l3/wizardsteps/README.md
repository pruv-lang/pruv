# wizardsteps (LMAP-SP)

Pure remote-wizard logic from Lair `6e0d8b40`, on Pruv base `87c188af`. The judge verifies consecutive pinned lines against the source and runs those lines with host inputs and translation-key stubs.

| Source | Lines | Port |
|---|---:|---|
| `src/renderer/remote-wizard.ts` | 83–86 | `auto_pair_needed` |
| same | 119–121 | `ssh_on`, `ssh_ready` |
| same | 124–127 | `blocked_networks` returns network rows in input order |
| same | 130–132 | `ssh_firewall_passed` returns the verdict |
| same | 162–163 | `ssh_route_saved`, `link_ready` |
| same | 188–200 | `tailscale_reason` returns a reason kind |
| same | 331–334 | Host address selection followed by `channel_origin` |
| same | 341–357 | `wizard_link` |
| same | 363–370 | `link_usable` |
| same | 372–395 | `steps_of` ports state lines 383–392. The host supplies rows and handles notes and extras |
| `src/remote/ssh-route.ts` | 36–37 | SSH query keys `s`, `k`, `sp`, `tp` |
| `src/remote/shared.ts` | 874 | Host `tunnelOfAddress` supplies one tunnel kind per literal `u=` pair in original order, including duplicates. A decode failure supplies `Neither` |
| same | 1146–1159 | `channel_origin` and its Pruv helpers copied verbatim from [origins](../origins/README.md), whose Lair pin is `657ef63e` |

The host owns state reads, DOM, i18n, the joined network labels, IPC, timers and asynchronous actions. It supplies a normalized optional origin, an SSH facts record and separate profile names, and typed step rows including Cloudflare rows. Hand Rust walks bytes as `u8` and positions as `usize` (LMAPHE-S1). The hand origin helpers use those widths and `Option` for absent positions and ports.

For link rewriting, the first decoded match leads. Identical raw copies of that lead collapse to one, while different encodings of the same value remain. Other addresses are stable within their route groups, followed by non-address parameters in input order. The rewrite retains the raw slices, including empty pairs and fragments treated as query text by the pinned TS. Strict decoding preserves literal `+` and yields absence on malformed escapes or UTF-8. Form lookup decodes keys, accepts a bare `u` as an empty value, converts literal `+` to space, and uses UTF-8 replacement for malformed bytes.

## Run

Build the release `pruvc-rs` compiler and use a Node version with `stripTypeScriptTypes`. Tool paths can be set with `PRUVC_RS`, `RUSTC`, and `CLANG`.

```sh
python3 bench/l3/wizardsteps/run.py cases
python3 bench/l3/wizardsteps/run.py mutants
python3 bench/l3/wizardsteps/run.py perf --rounds 5
```

The runner reads `git -C "$LAIR_REPO" show 6e0d8b40:<path>` by default. Set `--lair-copy bench/l3/wizardsteps/lair` to use local pinned copies. Cases use seed 1 and 500 generated fixtures by default. Use `--seed` and `--random` to vary them. Mutants are judged on rs/rust using proofs or output differences. The smoke includes the query grid up to 4096 bytes and 64 addresses, 12-step rows, a network-profile grid, and tiny pairing decisions. It reports per-call time and peak RSS medians. LLVM link and step cells are off-gate under GAPFIX-5c, GAPFIX-3C, LMAPRV-P1 and GAPFIX3C-N1.

[Measurements and known differences](NOTES.draft.md)
