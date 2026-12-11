# LMAP-AFN Custom dialog answer policy

The oracle executes Lair's `lairMessageBox` at `fc7754176` from
`src/desktop/message-box.ts`. The runner hashes the complete source before
extracting lines 9–173. A hidden-window event mock observes the actual
start payload, first resolution and state after each event. It triggers
timeouts explicitly, drains microtasks and distinguishes a pending
promise, a response with `checkboxChecked: false` and a fallback null.
Electron resources, IPC sender checks, display placement, timers,
localized button labels and native fallback stay in the host.

The hand Rust policy and Pruv both use native enums for the internal
event kind and settlement. The host exchanges by-value scalar fields.
Candidates preserve their number tag and IEEE bits, including NaN,
infinities, fractional values and signed zero.

| Function | Hand Rust and Pruv shape |
| --- | --- |
| `valid_index` | Type test, integrality test and bounds check return an optional f64. |
| `choices` | Normalize the button count, resolve default and cancel independently and return the value record. |
| `decide` | Return the existing settlement once resolved. Dispatch pending events to validated response, cancellation, main-frame failure or pending. |
| `verdict` | Match the internal enum and project scalar fields for the host. |
| `start` | Model pre-abort before any event processing. |
| `step` | Convert the scalar observations to value enums, call the decision once and project the result. |

The full Rust lane includes the choices entry. SPEC R-6z1-7c excludes the
mixed f64 return record with a usize field from the LLVM host ABI. The
LLVM lane retains the unchanged choices body as private and tests
settlement using choice values observed from the pinned JS. It excludes
the choices entry and does not count it as parity. Performance is gated
while the entry shape gap remains.

```sh
python3 bench/l3/dialoganswer/run.py
```

Use Node 26, release Pruv, Rust, Clang and Z3. `--lair-copy DIR` verifies
the whole source at its repository-relative path inside `DIR`.
`--oracle-only` runs the original event judge and its five named mutants.
