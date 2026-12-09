# Engine view projections (engview)

Pinned Lair commit `dc75b4738`, files `src/remote/phone-shapes.ts` and `src/shared/i18n/wire.ts` (the judge checks both sha256 sums and asserts every cut line).

| Port | TypeScript lines |
| --- | --- |
| `engine_of(e)` | phone-shapes.ts 1639–1705 (`engineOf`) |
| `engines_of(es)` | phone-shapes.ts 1708–1710 (`enginesOf`) |
| private `put_logout_note` | phone-shapes.ts 1629–1633 (`putLogoutNote`) |
| private `put`, `put_i18n`, `scrub`, `scrub_args`, text helpers | phone-shapes.ts 44–52, 1187–1213; wire.ts 39–46; copied from `bench/l3/updview` |

Each entry writes the `JSON.stringify` text of the object the phone gets, keys in Lair's insertion order, in one pass into one reserved `String`. Enum fields are Rust enums (`EState`, `PKind`, `PAuth`, `PApi`, `SbCause`, `SrcKind`, `By`, `BinFrom`, `IPhase`) written through name writers. Sub-objects (`Account`, `Provider`, `Latest`, `UpdNote`, `Sandbox`, `Source`, `BinPath`, `Install`) are `Option<record>` fields.

| Shape | Reason |
| --- | --- |
| `Provider.models` is `Vec<ModelName>` in Pruv, `Vec<String>` in hand | A record holding `Vec<String>` inside `Option<_>` is refused (GAPFIX11-D1); the one-field wrapper is converted only at the harness boundary. |
| Accounts are read through a read-param helper (`push_account(move o, vec_get::<Account>(items, i))`) | LMAPWM-G1b; it matches hand `&items[i]`. |
| Object-valued clone keys (`account`, `models`, `capabilities`, `limits`, `login`) arrive as `*_json: Option<String>` text | The host clones them; they are written in place without re-escaping. |
| Writes stop at 2^39 bytes | Same guard as the other L3 ports; the judged range never reaches it. |

## Known behaviour

Per-account `detail` is written unscrubbed and its i18n is written with `scrub_args=false`. `source.label` and its i18n are unscrubbed too. Everything else is scrubbed with `scrub_args=true`. Both match Lair.

## Known differences

None. The scrub chain counts UTF-8 bytes where Lair counts UTF-16 units, but it never cuts text, so the spec lane and the Lair lane agree on every case.

```sh
cd bench/l3/engview
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf`. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Generated files go in `work/`. Smoke perf cells: `engine_of_S` (minimal, 1e6), `engine_of_M` (all sub-objects, 1e4), `engines_of_L` (100 entries, 100).

## Mutants

`run.py` carries 82 text mutants of `root.pruv`.
