# Step 0 redesign

- `chatAccount` -> `Option<&str>` / `Option<ref str>` over typed layer and session facts.
- `inheritedAccount` -> `AccountRef::Default` or `AccountRef::Named(String)`.
- `emptyAccountText` -> `EmptyAccountKind { Rep(name), Auto }`; the entry takes only the representative (empty = absent).
- `targetText` -> typed engine label match and one owned String builder on pre-resolved speed labels.
- `policyDiff` and ordered Sets -> `Diff { roles: Vec<RoleId>, rules: Vec<RuleKey>, count: usize }`, eight rule keys
  (`StartFallback` last), typed ordered pushes.
- `canon` -> host canonical JSON strings; `entryText` -> private `entry_text` applied to role strings only.
- `ROLE_IDS`, `RULE_KEYS` -> const arrays (hand), `role_at` / `rule_at` (Pruv, LMAPPLAN136-G1).
- `accountLabel`, `accountsOf`, `speedsFor` and `t` -> host lookup and translation, with fixture fakes in the oracle.
- DOM, `renderData` / `scopeData` and `resolvePolicy` -> host context supplies layer, representative and session facts.

## Intent, bug and accident

- Intent: inherit representative before eligible chat before engine default. The empty account choice shows the
  representative or "auto". Compare role entries after normalizing empty objects and missing entries; compare rule
  entries directly. Omit preset metadata from the diff.
- Bug: none found in the judged range.
- Accident: JS null / undefined representatives collapse to an empty borrow at the boundary (KD-1 in README).

## Gaps

- LMAPRH-G1 (`Diff` with `Vec<RoleId>` / `Vec<RuleKey>` fields rejected): lifted at PLAN-138; compiles and verifies on
  both back ends (repro work/lmapplan138/repro/r6). `policy_diff` is ported and gated.
