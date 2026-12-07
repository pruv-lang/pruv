# LMAP-TD web sources

Decision logic from Lair commit `6fc47362c`, in `src/shared/web-sources.ts`. The pinned limits are exported by `src/shared/contracts.ts` from `src/shared/evidence-types.ts`.

| Entry | Lair lines | Boundary |
| --- | --- | --- |
| `check_site`, `parse_sites` | 11–38 | Typed text in, structured verdict and ordered deduplicated sites out. The host classifies missing, non-list and non-text values and formats the error. |
| `is_local_host` | 72–87 | WHATWG hostname, including IPv6 brackets. |
| `web_key_tail` | 54, 66–68 | Parsed URL search and hash in, filtered suffix out. |
| `host_within` | 47–50 | Reused from [langhint](../langhint/README.md), along with its case-insensitive suffix helpers. |
| `judge_citations` | 229–235, 242–275 | Precomputed keys, aliases and hosts. Supply prior rows newest turn first, in source order within each turn, plus the combined trimmed flag. |
| `fit_counts`, `fit_pick`, `fit_next` | 296–306, 310–318, 330–364 | Count caps, stable victim selection and next byte-budget action. |

The host owns URL parsing and serialization (LMAPBE-G1), Markdown link extraction, event collection, text clipping, JSON serialization and rebuilding evidence or wire messages. Source URL lengths are JS UTF-16 lengths. For fitting, use the count caps and URL-length rule first, then apply each returned action and refresh the serialized byte length and current citation flags. Enable snippet removal for the initial byte pass and disable it after the first subsequent drop. Search and citation counts passed to `fit_next` are already capped, and its source rows already passed the URL-length filter. The stable sort visits reverse positions so equal ranks choose the last source.

The hand port walks bytes as `u8` with `usize` positions. The verbatim langhint comparator uses signed index arithmetic and converts to `usize` at the actual byte access. Pruv entry indices and lengths use `i64` and the harness adapts them to Rust `usize`. Hand uses optional references and positions, while the Pruv result records carry their presence flags or verdicts.

| Shape | Reproduction |
| --- | --- |
| Text to payload enum and list to verdict/list record | `td1_sites.pruv` |
| Record vectors to citation records | `td3_cites.pruv` |
| Record vector to found/position record | `td5_fit_pick.pruv` |
| Rejected `usize` enum payload (LMAPSB-G2) | `td2_sites_enum_vec.pruv`, `type/small_int_unsupported` |
| Rejected `Vec<String>` enum payload (R-6f-3, D74-1) | `td2b_sites_i64.pruv`, `type/foreign_owned_type` |
| Rejected entry `Option<usize>` (LMAPQN-G1 / LMAPQO-G1) | `td5b_fit_opt.pruv`, `parse/small_int_unsupported` |

**KD-1.** Site checks use ASCII lowercase and trim, and measure the total limit in UTF-8 bytes. Lair lowercases Unicode, trims ECMAScript whitespace and measures UTF-16 code units. The Node judge runs both the pinned implementation and the ASCII site specification. Canonical hostname inputs use ASCII/punycode. The key suffix entry expects WHATWG URL components.

```sh
python3 bench/l3/websources/run.py --only cases --lair-copy /path/to/pinned/lair
python3 bench/l3/websources/run.py --only mutants --lair-copy /path/to/pinned/lair
python3 bench/l3/websources/run.py --only structure
python3 bench/l3/websources/run.py --only perf --rounds 3 --lair-copy /path/to/pinned/lair
```

Omit `--lair-copy` to use `git show` from `LAIR_REPO` (defaults to the local Lair checkout). Set `PRUVC_RS` to a release compiler if it is outside the tree. Node must provide `stripTypeScriptTypes`. The runner checks the pinned file digest, asserts the source cuts line for line, and compares both generated back ends and hand Rust to the same judge. `--seed` and `--random` control randomized cases. The count oracle fixes the byte probe below the limit to isolate the count phase. The fit-action oracle exercises the original loop with a scripted byte length that fits after the first evidence change.

Smoke reports median elapsed time and process peak RSS as port/hand, with alternating lane order. Timed calls reuse prepared host inputs. RSS includes the process and prepared inputs. Linux uses `/usr/bin/time -v`; macOS uses `getrusage`.
