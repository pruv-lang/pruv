# orgaudit (LMAP-SO)

This bench ports the pure organization settings and audit formatting decisions
from Lair 6e0d8b40. The host supplies the status snapshot and performs the DOM,
i18n, IPC, and date formatting work. Translated output is represented by kinds
with dynamic arguments (LMAPIW-P1). The hand Rust reference walks UTF-8 bytes
with `u8` and byte indices with `usize` (LMAPHE-S1).

## Pieces and pinned line map

| Lair source | Lines | Port |
| --- | --- | --- |
| `src/renderer/org-settings.ts` | 156 | ID suffix |
| | 160, 162–163 | Limit value and text |
| | 170–171, 182–188 | Provider form state, key, and dirty check |
| | 191–193 | Non-sign-in device count |
| | 369–370 | Role and result mappings |
| | 373–385 | Actor text and detail coercion |
| | 388–427 | Action dispatch and arguments |
| | 429, 432–436 | Detail key table and rendering |
| `src/remote/shared.ts` | 455–500 | Audit shapes and action corpus, with `AUDIT_ACTIONS` at 460–470 |

The pinned detail table has **26** keys. The corpus includes all 26 plus
unknown keys. It includes every pair in `AUDIT_ACTIONS`, including
`remote.view-outside-file`, which takes the fallback branch in the pinned
`actionText`.

`root.pruv` contains the decisions. `hand/orgaudit.rs` is the Rust performance
floor. `pruv.json` defines the package. `lair-lines.json` stores the exact
extracted renderer lines in order. `judge.mjs` asserts each line, uses Node
to strip TypeScript types, and compares the translated result using a stub
that returns each key followed by JSON of its parameters. `harness.rs` holds
the Rust ABI and hex UTF-8 wire adapters. `run.py` builds both back ends and
runs the case, mutant, and performance lanes.

## Entries and shapes

| Entry | Shape |
| --- | --- |
| `tail6` | `(&str) -> String` |
| `limit_value` | `(&str) -> LimitValue` with `Unset`, `Value(i64)`, or `Bad` |
| `limit_text` | `(Option<i64>) -> String`, with exact signed decimal output |
| `provider_key` | `(bool, &str, &str) -> String`, output `none` or issuer and revision joined by a colon |
| `provider_dirty` | `(ProviderIn) -> bool` |
| `non_sign_in_devices` | `(Vec<DeviceRow>) -> usize` |
| `actor_text` | `(ActorIn) -> ActorText` |
| `action_line` | `(&str, &str, AuditIn) -> ActionLine` |
| `detail_line` | `(&str, Vec<String>) -> Vec<Label>` |

- `ProviderIn` has the saved OIDC flag, issuer, revision, label and domains,
  the five form strings, and `form_for_matches`. The host computes the match
  using status presence and the provider key of the same snapshot. It
  stringifies the revision. Existing providers compare secret presence,
  label, and the comma-space domain list. The empty-provider branch checks
  all five form fields and treats any nonempty secret as input.
- `DeviceRow` holds three booleans. The host applies JavaScript truthiness to
  `revokedAt`, `personId`, and `signIn`.
- `ActorIn` contains `ActorKind` (OwnerWindow, OwnerDevice, Participant,
  System, Anonymous), the selected ID, `Via` (Web, Desktop), and the four
  optional actor/device/person/project names. The host flattens Names into
  this record to satisfy the single owned record entry shape.
- `AuditIn` contains optional person/device/project names and target IDs,
  plus optional pre-coerced `from`, `before`, `to`, `after`, `role`, `run`,
  `changed`, `reason`, and `result`. The host leaves null or missing detail
  absent, joins arrays with comma-space, and applies JavaScript `String`
  to other values. A present empty name survives nullish selection.
  Dispatch compares category and action separately.
- Output construction appends detail items to a fresh ordered vector
  (MAIN-RI1). Owned LLVM output wrappers are adapted to the same Debug text
  as Rust before judging. Value-only variants use direct Debug formatting.

## Host rendering contract

`ActorText::Name` renders its payload directly. The remaining variants use
`engines.org.actor.` with the suffixes below. DeviceId and ParticipantId
supply the `id` parameter.

| ActorText | Suffix |
| --- | --- |
| Window | window |
| DeviceId | device |
| ParticipantId | participant |
| App | app |
| UnknownBrowser | unknownBrowser |
| UnknownDevice | unknownDevice |

Render each ActionLine variant using `engines.org.act.` followed by its
variant name with the first character lowercased. Fallback renders its
complete string payload directly.

| Parameters in order | ActionLine variants |
| --- | --- |
| No payload | RemoteEnable, RemoteDisable, DeviceRevokeAll, InviteRevoke, InviteUse, PolicyChange, OidcConfigure, OidcUpdate, OidcRemove, SigninFail, ShareCreate, ShareRevoke, ShareExpire, ShareRemove |
| device | DeviceRegister, DeviceRevoke, DeviceRename, DevicePermission, DeviceExpire |
| person | InviteDevice, PersonRemove, IdentityBind, IdentityClear, SigninOk |
| project | InviteProject |
| person, project, from, to | RoleChange |
| person, project | RoleChangeShort, RunOn, RunOff, RunChanged, PersonRemoveProject, RunStart, RunEnd |
| changed | PolicyChangeWith |
| reason | SigninFailWith |
| person, project, result | RunEndWith |

Render person, device, project, from, and to via the Label contract below.
Use changed and reason directly. ResultLabel uses
`engines.org.result.completed`, `.failed`, `.stopped`, or `.unknown` for
Completed, Failed, Stopped, or Unknown. Both `interrupted` and `unknown`
select Unknown. Unrecognized selects the RunEnd variant in Pruv.

| Label kind | Rendering |
| --- | --- |
| Raw | Payload directly, including an empty string |
| PersonName | `engines.org.name.person` with `name` |
| PersonAnon | `engines.org.name.personAnon` |
| DeviceId | `engines.org.name.deviceId` with `id` |
| DeviceAnon | `engines.org.name.device` |
| ProjectId | `engines.org.name.projectId` with `id` |
| ProjectAnon | `engines.org.name.project` |
| Editor | `engines.org.role.editor` |
| Viewer | `engines.org.role.viewer` |
| Yes | `engines.org.audit.yes` |
| No | `engines.org.audit.no` |

`detail_line` returns a `Vec<Label>` (an owned Vec of an enum plus String
record; a payload enum as a Vec element, and a Vec inside an enum payload or
a struct, are rejected by the compiler, see GAPS LMAPSO-G1). The first label
has kind `Whole` (the complete line when an unknown key and its values need no
translation; it is then the only label), `KeyKnown` (host looks up
`engines.org.audit.key.<key>`) or `KeyUnknown` (the key is used directly);
every following label is one item. The host joins the item renderings with
`, ` after `: `. `Label.text` is a String that is empty for kinds that carry
no text (an `Option<String>` field in an enum payload record is rejected).
The host passes one `String(item)` for each array element or one for a scalar.
The port classifies exact `"true"` and `"false"` as booleans before looking up
editor/viewer for the role key. A scalar and a singleton array yield the
same line.

## Known differences (KD)

- **UTF-16 suffix.** The port takes the last six Unicode scalar values.
  JavaScript takes the last six UTF-16 code units and can return a lone
  surrogate. The judge retains the raw oracle value and checks the specified
  scalar suffix on non-ASCII fixtures. BMP-only examples can agree.
- **Whitespace (LMAPRB-P2).** The port trims ASCII whitespace (U+0009 through
  U+000D and U+0020). The judge checks ECMAScript-only whitespace in provider
  inputs, names, and numbers.
- **Numeric forms.** The port accepts safe signed decimal integers and
  integer mantissas with exponents from 0 through 15, provided the result
  stays in the JavaScript safe integer range. The empty string maps to
  Unset and ASCII whitespace alone maps to zero. NaN and unsupported forms
  map to Bad. The judge records the Lair display for radix prefixes,
  fractions, unsafe magnitudes, out-of-range exponents, and Infinity.
- **Boolean text.** The host coercion erases the distinction between
  a boolean and a string spelled `true` or `false`. The judge checks both
  the original TypeScript result and the specified post-coercion rendering.
- **Non-ASCII table inputs.** Exact string comparisons preserve unknown
  non-ASCII category/action/key spellings. These fixtures check parity with
  the pinned tables and fallback paths.

## Running

```sh
python3 bench/l3/orgaudit/run.py cases
python3 bench/l3/orgaudit/run.py mutants
python3 bench/l3/orgaudit/run.py perf --rss
```

Use Node with `stripTypeScriptTypes`, Python, a built `pruvc-rs`, Rust, and
Clang. Set `LAIR_REPO` for `git show 6e0d8b40:src/renderer/org-settings.ts`
or pass `--lair-copy DIR` with the pinned renderer file in the repository
layout or directly in DIR. The bench creates its scratch directories
inside its own folder. The case lane counts a mutant kill only when a
built mutant yields a wrong Pruv result and the hand result still agrees
with the judge. There are 40 targeted mutants.

The loaded smoke alternates hand and Pruv for seven rounds per back end
by default. It reports time and optionally maximum RSS for `action_line`
(S), `detail_line` (M, 0–64 items), `non_sign_in_devices` (M, selected
sizes through 4096), and `tail6` (tiny). The LLVM lane uses the shared
ThinLTO link helper where available. The device-count LLVM cell is
off-gate (GAPFIX-5c). Constant translation strings remain host lookups
for the action cell (LMAPIW-P1).
