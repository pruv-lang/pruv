# LMAP-AEZ — screen command wait time

The kernel ports `screenCommandWaitMs` from Lair
`fc77541762ba81e87b48a98e6652b2d1523e753c`, `src/logic/screen-command-wait-ms.ts:5–8`.
It returns either 10,000 or 110,000 milliseconds. Both timeout declarations are extracted
from `src/shared/app-action-wire.ts:86,88` after verifying both whole-file SHA-256 values.

The adapter sends the original command and separate JavaScript type tags and UTF-8 text for
media and asset ID. The tags distinguish undefined, null, Boolean, number, string and object
(in that order, beginning at zero). Nonstring inputs carry empty text, which the kernel ignores.
Fixed cases include missing and null arguments, missing properties, different command spellings,
wrong-typed values, empty and whitespace IDs, NUL bytes and multibyte IDs. The seeded mix uses
50% passing cases and 12.5% cases that fail each single guard. Text is hex-framed to preserve
tabs, newlines and NUL. JavaScript strings with unpaired UTF-16 surrogates are outside the
UTF-8 lane.

Run with Node 22.13+ (TypeScript stripping), Python 3, Rust, Z3 and clang:

```sh
python3 bench/l3/screenwaitms/run.py --lair-copy /path/to/pinned/lair
```

Without `--lair-copy`, the judge uses the pinned Git blobs from `LAIR_REPO` or
`~/Projects/lair`. Set `PRUVC_RS` to use a prebuilt compiler. Otherwise the driver builds
the selected profile. The default compares 861 fixed and 20,000 seeded cases in hand Rust,
proof-checked generated Rust and LLVM. The judge executes four mutations of the pinned
source against the same inputs, including the JavaScript trim and numeric truthiness rules.
For performance, add `--bench 5` on a quiet Unix machine with the release compiler.
The two cells group inputs by timeout. Allocation count and peak heap cover kernel calls
after input setup, while max RSS covers the child process.
