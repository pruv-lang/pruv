# Step 0 redesign

- `chatAccount` → `Option<&str>` / `Option<ref str>` over typed layer and session facts; a present empty ID represents the chat default.
- `inheritedAccount` → `AccountRef::Default` or `AccountRef::Named(String)`.
- `emptyAccountText` → `EmptyAccountKind` with owned names on representative and named chat results.
- `targetText` → typed engine label match and one owned String builder on pre-resolved speed labels.
- `policyDiff` and ordered Sets → `Diff { roles: Vec<RoleId>, rules: Vec<RuleKey>, count: usize }` with typed ordered pushes in hand Rust.
- `canon` and `entryText` → host canonical JSON strings and role-only normalization in the diff implementation.
- `ROLE_IDS`, `RULE_KEYS`, `ENGINE_LABELS` → pinned tables with typed role, rule and engine identifiers.
- `accountLabel`, `accountsOf`, `speedsFor` and `t` → host lookup, presentation and translation, with fixture fakes in the oracle.
- DOM, `renderData` / `scopeData`, `app.snapshot` and `resolvePolicy` → host context supplies layer, representative and session facts.

## Intent, bug and accident

- Intent: inherit representative before eligible chat before engine default.
  Chat without a named account has its own display kind. Compare role entries
  after normalizing empty objects and missing entries; compare rule entries
  directly. Omit preset metadata from the diff. Join the engine, model and
  present target suffixes with the original separator.
- Bug: none found in the judged range.
- Accident: JS null and undefined representatives collapse to an absent
  borrow at the boundary. The pure display entry starts with a present target.
  The speed label, missing target, localization and names remain host work.
- Known differences within the judged range: none.

## Coverage and proposed gap

Default seed and random count produce 5,146 cases, including 1,084 inherited
account, 1,084 account display kind, 1,168 target text, and 1,810 policy diff
cases. The 1,810 diff cases run hand Rust against Node. The other 3,336 cases
run both Rust implementations against Node on each backend. Host operations
listed above have zero standalone port cases.

| ID | Scope | Proposed row |
|---|---|---|
| LMAPRH-G1 | rs/rust and rs/llvm, `policy_diff` | `Diff.roles: Vec<RoleId>` is rejected as `type/foreign_owned_type` on both backends. Permit typed enum vectors in owned entry records, including `rules: Vec<RuleKey>`, without flattening. Recheck the `usize` count field once the vector fields pass type checking. 1,810 cases and the Pruv policy_diff M cell are off-gate. Related to LMAPQL-G7, LGOWNOUT-L1 and GAPFIX-7. |

The rejected field shape was probed with
`pub struct Diff { roles: Vec<RoleId>, rules: Vec<RuleKey>, count: usize }`.
The compiler also rejected fixed enum arrays as `type/fixed_array_element`;
the hand table order remains visible in `ROLE_IDS` and `RULE_KEYS`.

The smoke cells are target_text M (one million model bytes), policy_diff M
(repeated full-table comparisons, hand only), and inherited_account tiny.
Allocator counts, peak heap and max RSS follow the alternating-round smoke
pattern in LMAPJE-P1, LMAPJP-P1 and LMAPJW-P1/P2. Perf was left unrun per the brief.
